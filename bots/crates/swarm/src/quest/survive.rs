//! Survival layer for quest steps that tank monsters (user 2026-11-18: "learn how to tick eat so lower level accounts can
//! live in the sections where we have to tank the monsters"). Generic: any quest stage opts in with one arm in `need`.
//!
//! **Engine facts** (engine World.ts tick order, content skill_combat / player/scripts/consumption):
//! - within a tick our packets are read first (processClientsIn: an eat heals right there), then npcs act
//!   (processNpcs: a melee hit queues `combat_damage_player`), then players' queues run (the damage lands that tick).
//!   So an eat *read* on tick T heals before a hit dealt on tick T. A packet sent on frame F is read on tick F+1.
//! - after each attack an npc's next is `attackrate` ticks later (`%npc_action_delay = map_clock + attackrate`). Seeing
//!   our hp drop on frame T means that attacker's next hit is on tick T + attackrate.
//! - npc melee max hit = ((strength + 9) × (strengthbonus + 64) + 320) / 640 (npc_combat_melee.rs2), exported per npc
//!   with its attackrate by bots/tools/gen-npc-combat.py → bots/data/npc_combat.json.
//! - normal food: `%eat_delay = map_clock + 2` (the next eat goes through from 3 ticks later) and +3 to our own
//!   %action_delay (eating delays our attack, so we eat only when a hit could kill or nearly kill us).
//!
//! **Rule**: per attacker (an npc facing us), predict its next hit tick H. When our hp ≤ the max hits that can land on
//! H, send the eat on frame H − 1 (read on H, healed before the hit), and while hp stays ≤ the attackers' max hits eat
//! on every frame the 3-tick cooldown allows (one piece of food can heal less than a max hit: trout 7 vs a fire giant's
//! 11). Above the threshold we don't eat at all (eating delays our attack by 3 ticks). No food left and hp ≤ the threshold with an
//! attacker on us: `Tick::Flee` (the caller drops the step, travels to the stage's safe spot, counts a failure).
//!
//! **Supply**: `supply` gets the food before the step: bank food → raw meat (bank or carried) cooked on the Lumbridge
//! castle range → cows killed for raw beef. No food shop is reachable for our accounts (West Ardougne's is behind
//! Plague City's wall).
//!
//! **Opting in** (any quest): add an arm to `need` for the stages that fight or get hit, with how many pieces of food
//! to carry, where to flee to, and the quest's pockets (no supply trip from inside one). The planner then keeps the
//! food (bank-first rule), fetches it before the step, and the session runs `tick` every frame for that stage.
use std::collections::HashMap;
use std::sync::OnceLock;

use super::{Do, Done};
use crate::net::Out;
use crate::world::World;

/// food, best heal first (the heals are checked against bots/data/edible.json, generated from content by
/// bots/tools/gen-edible.py: `edible_food_table` below). Never add an obj that has no opheld1 trigger: the banana has
/// `iop1=Eat` and a heal row but is not edible ("No trigger for [opheld1,banana]", 2026-11-26).
pub const FOOD: &[(u16, u8)] = &[(373, 14) /* swordfish */, (379, 12) /* lobster */, (361, 10) /* tuna */, (329, 9) /* salmon */,
    (333, 7) /* trout */, (2309, 4) /* bread */, (1891, 4) /* cake */, (2142, 3) /* cooked meat */, (2140, 3) /* cooked chicken */, (315, 3) /* shrimps */,
    (319, 3) /* anchovies: the combat shifts' training food (farm.rs) */];
/// the food a bot asks for or draws with no bank seen: the pantry's lobsters (FOOD[0], swordfish, is the preferred when held or banked)
pub const STAPLE: u16 = 379;
/// hitpoints a content-edible obj heals (bots/data/edible.json); None = no opheld1 eat trigger (a banana)
pub fn edible_heal(obj: u16) -> Option<u8> {
    static T: std::sync::OnceLock<std::collections::HashMap<u16, u8>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let m: std::collections::HashMap<String, u8> = serde_json::from_str(include_str!("../../../../data/edible.json")).expect("edible.json");
        m.into_iter().map(|(k, v)| (k.parse().expect("obj id"), v)).collect()
    }).get(&obj).copied()
}
/// raw meat we can cook on a range → its cooked obj
pub const RAW: &[(u16, u16)] = &[(2132, 2142) /* raw beef */, (2138, 2140) /* raw chicken */];
const RAW_BEEF: u16 = 2132;
/// under attack at half hp with this few pieces left: flee (Eater::tick)
pub const LOW_FOOD: u32 = 2;
/// after a Flee, this many ticks of walking out before another (eating goes on meanwhile)
const FLEE_HOLD: u64 = 50;
/// Hetty's range in Rimmington (a plain `range`: the Lumbridge kitchen's cooksquestrange silently refuses anyone
/// who hasn't finished Cook's Assistant, quest_cook.rs2 [oplocu,cooksquestrange]). 2x1 at rotation 2: approach from the west
const RANGE: u16 = 2728;
const AT_RANGE: (u8, i32, i32) = (0, 2970, 3209);
const STAND_RANGE: (u8, i32, i32) = (0, 2969, 3209);
const COW: u16 = 81;
/// the Falador farm cows (~100 tiles from the range)
const AT_COWS: (u8, i32, i32) = (0, 3027, 3307);
const BOOTH: (u16, i32, i32) = crate::ids::LOC_BANK_BOOTH_DRAYNOR;
/// the cows north of East Ardougne (maps m41_52: 81 spawns at 2657-2672,3341-3354) and the `range` at 2642,3355 (same
/// square): the west's kitchen. From Baxtorian Falls the Falador cows were "no safe path" without food (exposed 375 >
/// 330 for a Steel, qwf1 live 2026-11-18); Ardougne's are 96 ticks, risk 0
const AT_COWS_ARD: (u8, i32, i32) = (0, 2664, 3348);
const AT_RANGE_ARD: (u8, i32, i32) = (0, 2642, 3355);
const STAND_RANGE_ARD: (u8, i32, i32) = (0, 2643, 3355);
/// (cows, range, its stand tile) nearest the bot, by straight line
fn kitchen(w: &World) -> ((u8, i32, i32), (u8, i32, i32), (u8, i32, i32)) {
    let d = |a: (u8, i32, i32)| w.dist(a.1, a.2);
    if d(AT_COWS_ARD) < d(AT_COWS) { (AT_COWS_ARD, AT_RANGE_ARD, STAND_RANGE_ARD) } else { (AT_COWS, AT_RANGE, STAND_RANGE) }
}
pub const FACE_PLAYER: u16 = 32768;
/// next normal eat accepted this many ticks after one (eat_delay = clock + 2, refused while ≥ clock)
const EAT_COOLDOWN: u64 = 3;

/// npc type → (max hit, attack rate in ticks)
pub fn combat() -> &'static HashMap<u16, (u32, u32)> {
    static C: OnceLock<HashMap<u16, (u32, u32)>> = OnceLock::new();
    C.get_or_init(|| {
        let here = std::path::PathBuf::from("bots/data/npc_combat.json");
        let p = if here.exists() { here } else { std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/npc_combat.json")) };
        let raw: HashMap<String, (u32, u32)> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        raw.into_iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect()
    })
}

/// A quest stage that tanks monsters: food to carry, where to flee, and the quest's pockets (no supply trip from inside).
#[derive(Clone, Copy)]
pub struct Need { pub food: u32, pub safe: (u8, i32, i32), pub pocket: fn(&World) -> bool }

/// The opt-in table: (quest, stage) → Need.
pub fn need(quest: &str, stage: usize) -> Option<Need> {
    match (quest, stage) {
        // Waterfall: Glarial's tomb is entered without weapons or armour (skeletons), the dungeon has fire giants (11 max,
        // every 5 ticks). Stage 3 = before the tomb, 4 = in it / on the way, 5-7 = the dungeon.
        // Priest in Peril: the temple guard dog (stage 2) and the evil monks (stages 4-5: the golden key's monk, but the
        // others join and heal), max 3 each. The temple and the mausoleum are pockets (no supply trip from inside). Flee:
        // the temple's top floor by the cell (no monks there; web walking reaches it inside the temple; from the
        // mausoleum it's out of range and survive::refuge takes the nearest bank). A flee to west of the temple was "no
        // path" from inside, and qpp1 died at the monks on 4 food (local run, 2026-11-19)
        ("priestperil", 2 | 4 | 5) => Some(Need { food: 8, safe: (2, 3414, 3489), pocket: super::priestperil::in_pocket }),
        ("waterfall", 3..=7) => Some(Need { food: 10, safe: (0, super::waterfall::FAIL.0, super::waterfall::FAIL.1), pocket: super::waterfall::in_pocket }),
        // The Knight's Sword: the blurite rocks in the ice dungeon under Thurgo's cliff are exposed 459 (ice giants and
        // warriors); web walking's sturdy budget 330·(hp + heal)/hp lets a 35-hp Steel in from ~16 heal carried (`webwalk
        // route 0,3001,3144 0,3050,9566,1 --hp 35 --combat 30 --food 18` routes, 9 doesn't). That was from Thurgo: from the
        // Rimmington range, where the beef is cooked, the trip is exposed 511 and 6 cooked meat (18 heal, budget 503 at hp
        // 38) were refused (qks1, 2026-11-18). 10 pieces: 30 heal, ~590 at hp 38, ~660 at hp 30.
        // 15, not 10: 7 deaths in the ice dungeon with "out of food at hp 2-6" (Ora, Bo, Wyn, Fen, Ned, 2026-11-19)
        ("squire", 6) => Some(Need { food: 15, safe: (0, super::squire::AT_THURGO.1, super::squire::AT_THURGO.2), pocket: super::squire::in_ice_dungeon }),
        // Demon Slayer: the stone circle's dark wizards (172, 174: max 4 each, five at once) and Delrith himself; a fresh
        // test account at hp 12 and a 35-hp one both died there (qdemon3). Flee to Varrock square.
        // 15, not 10: 22 deaths at the circle (Zed, Kit, Ivo, Ned, Gus, …, 2026-11-19)
        // Dwarf Cannon: the camp and the watchtower are exposed ~375 from Lumbridge for a Steel (330 without food), and a
        // failed railing repair cuts up to 3 hp (stat_random(crafting, 60, 150): ~25% success at Crafting 1, so ~20 cuts
        // for six railings): food on every stage, more for the railings
        ("mcannon", 1) => Some(Need { food: 10, safe: (0, super::mcannon::AT_LAWGOF.1, super::mcannon::AT_LAWGOF.2), pocket: |_| false }),
        ("mcannon", 0..=10) => Some(Need { food: 6, safe: (0, super::mcannon::AT_LAWGOF.1, super::mcannon::AT_LAWGOF.2), pocket: |w| super::mcannon::in_cave(w) || super::mcannon::in_shed(w) || super::mcannon::in_nul_room(w) }),
        ("demon", 3) => Some(Need { food: 15, safe: (0, 3213, 3428), pocket: |_| false }),
        // Plague City: no fights, but Ardougne is far from everything the quest sends us for (Ned's rope in Draynor, the
        // cure's bar in Port Sarim, its pestle in Taverley, the snape grass by Falador): "Lumbridge → Edmond: exposed 375
        // > 330" for a 38-hp Steel without food; 6 pieces (18 heal) route it. Not inside the city's pockets.
        // Stage 17's snape grass (its only spawns, 2906,3297 and around) is exposed 603: 6 pieces give 503, 12 (36 heal)
        // ~642 (qpc2 on foot: "no safe path to 0,2906,3297~6: exposed 603 > 503" ×14)
        ("elena", 17) => Some(Need { food: 12, safe: (0, 2568, 3334), pocket: super::elena::in_pocket }),
        // Biohazard: the same far trips (East Ardougne ↔ Rimmington ↔ Varrock) and the sick mourner upstairs in the HQ
        // (level 13); no supply trips from West Ardougne or the quest's pockets
        ("biohazard", 0..=15) => Some(Need { food: 6, safe: (0, 2592, 3336), pocket: |w| super::elena::in_pocket(w) || super::biohazard::in_pocket(w) }),
        ("elena", 0..=21) => Some(Need { food: 6, safe: (0, 2568, 3334), pocket: super::elena::in_pocket }),
        // Prince Ali Rescue: Joe (stage 3) and the cell door (stage 5) are in Draynor jail, whose jail guards (917,
        // level 26, max 3, aggressive, wander 11) killed Steels there 56 times by 2026-11-19 (each death lost the beers
        // and coins, then a livelock at the bartender). Food for the tick-eater; flee to Draynor bank. In the cell no
        // supply trip (its door is one-way, prince::in_cell).
        ("prince", 3) => Some(Need { food: 6, safe: (0, 3092, 3245), pocket: |_| false }),
        ("prince", 5) => Some(Need { food: 6, safe: (0, 3092, 3245), pocket: super::prince::in_cell }),
        // Witch's House: the shapeshifter's four forms back to back in the shed (levels 19-53, max hits 2-5, 144 hp in all).
        // Food from stage 1 on, bought before the house (no supply trips from behind its locked doors).
        ("ball", 1..=3) => Some(Need { food: super::ball::SHED_FOOD, safe: (0, super::ball::AT_BOY.1, super::ball::AT_BOY.2), pocket: super::ball::in_property }),
        // Death Plateau: the secret way runs along the plateau's foot (thrower trolls, death_troll_thrower*, max 9); the
        // journal's map stages read as index 14 (death.md: ~death_get_map >= given_supplies). Food bought before the hut
        // Troll Stronghold: Dad (max 27 every 8 ticks, 120 hp: he gives up below 20) from stage 1 on; Trollheim's mountain
        // trolls and the generals (max 38, Protect from Melee) on the way; no supply trips from troll country (troll::spot)
        ("troll", 1..=8) => Some(Need { food: 12, safe: (0, super::death::AT_DENULTH.1, super::death::AT_DENULTH.2), pocket: super::troll::in_pocket }),
        ("death", 14) => Some(Need { food: 4, safe: (0, super::death::AT_DENULTH.1, super::death::AT_DENULTH.2), pocket: super::death::in_pocket }),
        _ => None,
    }
}

/// A stage whose food is for a fight the bot can die in (the shed's four forms): the food fetch is never waived for it
/// (Kit and Ivo Steel entered the shed with 0-1 food after the 12-min cap / 3-empty-withdraw waivers, 2026-11-23).
pub fn fight_stage(quest: &str, stage: usize) -> bool { (quest == "ball" && (1..=3).contains(&stage)) || (quest == "troll" && (1..=8).contains(&stage)) }

/// food carried (pieces)
pub fn food_count(w: &World) -> u32 { FOOD.iter().map(|(o, _)| w.inv.count(*o)).sum() }
/// the objs the bank-first rule must keep for a stage that needs food
pub fn keep() -> impl Iterator<Item = u16> { FOOD.iter().map(|(o, _)| *o).chain(RAW.iter().map(|(r, _)| *r)) }

/// Get the food before the step (None = carrying enough, or inside a pocket where no supply trip is possible).
pub fn supply(w: &World, n: &Need) -> Option<Do> { supply_with(w, n, false) }
/// `no_bank`: the bank's food withdraws came back empty (`food_stall`), so go to the cows instead of planning them again.
pub fn supply_with(w: &World, n: &Need, no_bank: bool) -> Option<Do> {
    if food_count(w) >= n.food || (n.pocket)(w) { return None; }
    // cook what we carry once it covers the need (or the pack is full): one range trip, not one per cow
    let raw_count: u32 = RAW.iter().map(|(r, _)| w.inv.count(*r)).sum();
    // only what fits (one slot left over): a pack full of the quest's own items can't take the full ration, and asking
    // for it made room by banking the food just fetched. Mae Steel, Prince Ali 3: withdraw 3 → withdraw 1 → 28/28 →
    // MakeRoom banks the 4 meat → withdraw… (13× per STUCK, 2026-11-19, from the bank-trip log)
    let fits = food_count(w) + raw_count + (w.free_slots() as u32).saturating_sub(1);
    if fits < n.food && food_count(w) >= fits { return None; }
    let raw = RAW.iter().find(|(r, _)| w.has(*r)).map(|(r, _)| *r);
    let (cows, range, stand) = kitchen(w);
    if let Some(raw) = raw.filter(|_| food_count(w) + raw_count >= n.food || w.free_slots() == 0) {
        return Some(Do::UseOnLocAll { loc: RANGE, at: range, stand, obj: raw });
    }
    // exact counts (Do::WithdrawN): a withdraw-all overfilled the pack and the bank rule banked it again, for 2 h
    let short = n.food.saturating_sub(food_count(w));
    if !w.bank_seen && !no_bank { return Some(Do::WithdrawN { obj: STAPLE, n: w.inv.count(STAPLE) + short, booth: BOOTH }); }
    if no_bank {} else if let Some((o, _)) = FOOD.iter().find(|(o, _)| w.bank.count(*o) > 0) { return Some(Do::WithdrawN { obj: *o, n: w.inv.count(*o) + short, booth: BOOTH }); }
    if !no_bank { if let Some((r, _)) = RAW.iter().find(|(r, _)| w.bank.count(*r) > 0) { return Some(Do::WithdrawN { obj: *r, n: w.inv.count(*r) + short, booth: BOOTH }); } }
    // nothing in the bank: beef from the cows (cooked once there's enough)
    if w.free_slots() > 0 { return Some(Do::Kill { npc: COW, at: cows, drop: RAW_BEEF }); }
    None
}

// ---------- the low-hp gate (every quest) ----------
//
// Ula Steel (Waterfall, 2026-11-18) fled "out of food at hp 2", and the very next plan sent her back into a fight (the
// cows for food) at 2 hp. The gate runs on every quest's step: a step that fights, or any step on a stage that tanks
// (`need`), starts only above a safe hp. Below it, in order: eat carried food (out of combat it's free), bank food,
// rest when the deficit is small, else cows → beef → the range (a cow hits 1, so that fight's floor is low).
// hp regenerates 1 per 100 ticks (stat.rs2 [timer,health_regen], settimer 100): resting 5 hp is 5 minutes, already about
// what a cow run costs, so a larger deficit goes for food.

/// the most hp worth resting back (1 per minute) instead of fetching food
pub const REST_MAX: u8 = 5;
/// max hit assumed for an npc missing from npc_combat.json
const UNKNOWN_MAX: u32 = 4;

/// The npc a step fights, if it does.
fn fights(d: &Do) -> Option<u16> {
    match *d {
        Do::Kill { npc, .. } | Do::KillAny { npc, .. } | Do::Clear { npc, .. } | Do::Fight { npc, .. } => Some(npc),
        _ => None,
    }
}

/// The hp a step needs to start: a fight needs more than two of its target's max hits (one attacker expected; the
/// tick-eater covers the rest when we carry food); any other step on a stage that tanks needs half our base hp.
pub fn floor(w: &World, d: &Do, tanks: bool) -> Option<u8> {
    if let Some(npc) = fights(d) {
        let max = combat().get(&npc).map(|(m, _)| *m).unwrap_or(UNKNOWN_MAX);
        return Some((2 * max + 1).min(u8::MAX as u32) as u8);
    }
    tanks.then(|| (w.base_level(3) / 2).max(1))
}

/// Replace a step that would start below its safe hp with what gets the hp back (None = go ahead). `reserved`: the
/// quest's own items (keep_items), never eaten or cooked here (Druidic Ritual's raw beef, Witch's Potion's cooked meat).
pub fn gate(w: &World, d: &Do, surv: Option<&Need>, reserved: &[u16]) -> Option<Do> {
    let hp = w.level(3);
    if hp == 0 { return None; } // stats not sent yet
    let need_hp = floor(w, d, surv.is_some())?;
    // a floor above our full hp (a fight we can never start safely): food is the only way; the tick-eater covers it
    let target = need_hp.min(w.base_level(3));
    if hp >= target { return None; }
    // 1. carried food: eat one piece (out of combat: no cost)
    if let Some((o, _)) = FOOD.iter().find(|(o, _)| w.has(*o) && !reserved.contains(o)) {
        return Some(Do::OpHeld { obj: *o, at: None, r: 0, done: Done::HpAtLeast(hp + 1) });
    }
    let pocket = surv.is_some_and(|n| (n.pocket)(w));
    // resting under attack is no rest: away first (the quest's safe spot when near, else the nearest bank)
    let rest = |to: u8| if attackers(w).is_empty() {
        Do::Wait { done: Done::HpAtLeast(to), timeout: to.saturating_sub(hp) as u64 * 60 + 30 }
    } else {
        Do::Travel { at: refuge(w, surv.map(|n| n.safe)), r: 3 }
    };
    if pocket { return Some(rest(target)); }
    // 2. food in the bank (one trip; the next think eats it)
    // a few pieces for the deficit (3): more would only ride along, and the bank rule banks food above 3 again
    if w.bank_seen {
        if let Some((o, _)) = FOOD.iter().find(|(o, _)| w.bank.count(*o) > 0) { return Some(Do::WithdrawN { obj: *o, n: w.inv.count(*o) + 3, booth: BOOTH }); }
        // raw meat (not the quest's own): cooked on the range, then eaten
        if let Some((r, _)) = RAW.iter().find(|(r, _)| w.has(*r) && !reserved.contains(r)) {
            let (_, range, stand) = kitchen(w);
            return Some(Do::UseOnLocAll { loc: RANGE, at: range, stand, obj: *r });
        }
    } else {
        return Some(Do::WithdrawN { obj: STAPLE, n: w.inv.count(STAPLE) + 3, booth: BOOTH });
    }
    // 3. a small deficit: rest
    if target - hp <= REST_MAX { return Some(rest(target)); }
    // 4. cows (only if even that fight is safe; else rest first), enough beef for the deficit (3 hp each)
    let n = Need { food: ((target - hp) as u32).div_ceil(3).min(10), safe: kitchen(w).0, pocket: |_| false };
    match supply(w, &n) {
        // the cows themselves need a little hp: rest only up to their floor (2 minutes at 1 hp, not 18)
        Some(s) => match floor(w, &s, false) { Some(f) if hp < f => Some(rest(f)), _ => Some(s) },
        None => Some(rest(target)),
    }
}

/// poisoned with hp at or below the poison still due plus this: stop and cure (poison_cure), else rest it out
pub const POISON_MARGIN: u32 = 2;
/// antipoison(3), (2), (1), (4) (pack/obj.pack): any of them cures (anti_poison.rs2: %poison = min(%poison, -5))
pub const ANTIPOISON: [u16; 4] = [175, 177, 179, 2446];

/// Poison can kill (poison.rs2 → applyDamage clamps to 0 → player_death): true when the poison still due
/// (World::poison_left) could take us within POISON_MARGIN of 0. Off while hp reads 0 (stats not sent yet).
pub fn poison_peril(w: &World) -> bool {
    let hp = w.level(3) as u32;
    let left = w.poison_left();
    hp > 0 && left > 0 && hp <= left + POISON_MARGIN
}

/// What to consume against a poison in peril, held only: an antipoison, else the strange fruit (strange_fruit.rs2 cures
/// it too), else food when it heals without waste or the next hits (2 + margin) could kill. None: nothing worth
/// eating now (or nothing held): rest it out away from new hits. One rule for gatherers (events::interrupt) and Steels
/// (role::survival_tick).
pub fn poison_cure(w: &World) -> Option<u16> {
    if !poison_peril(w) { return None; }
    if let Some(o) = ANTIPOISON.iter().find(|o| w.has(**o)) { return Some(*o); }
    if w.has(crate::events::OBJ_TRIFFID_FRUIT) { return Some(crate::events::OBJ_TRIFFID_FRUIT); }
    let (hp, base) = (w.level(3), w.base_level(3));
    let held = || FOOD.iter().filter(|(o, _)| w.has(*o));
    held().find(|(_, h)| hp.saturating_add(*h) <= base).or_else(|| if hp as u32 <= 2 + POISON_MARGIN { held().last() } else { None }).map(|(o, _)| *o)
}

/// A tool or job-essential item the death rule must keep (the engine keeps the 3 priciest items, worn included: death.rs2
/// player_death_lose_items): axes and pickaxes (gear table), net/rod/pot/harpoon, tinderbox, hammer, knife, chisel, needle,
/// a talisman (1438..=1462), and coins.
pub fn is_keeper(o: u16) -> bool {
    crate::gear::get(o).is_some_and(|g| g.tool.is_some())
        || matches!(o, 301 | 303 | 307 | 309 | 311 | 590 | 946 | 1733 | 1755 | 2347 | crate::ids::COINS) || (1438..=1462).contains(&o)
}

/// Poisoned with more due than hp (resting it out is death: Otto Barite, 10 hp, ~15 due, rested and died, 2026-11-23), holding no
/// cure and no food. Deaths are fine when recoverable, so no trek for food (user, 2026-11-25): when the bank snapshot holds food,
/// the way to a bank and a few of it (the next poison_cure eats); otherwise everything but the tools is deposited (a bank within 3
/// tiles) or dropped, so the death rule keeps the tools. Plan and its log line; None: not that case, or nothing left to shed.
/// Ticks until the poison has taken all the hp (regen ignored: 1 hp per 100 ticks): the hits come every POISON_HIT_TICKS, each
/// `poison_hit(%poison)` with %poison falling by one per hit; u64::MAX when it never kills.
pub fn poison_ticks_to_death(w: &World) -> u64 {
    let (hp, mut sev) = (w.level(3) as u32, w.poison_sev());
    let (mut taken, mut hits) = (0, 0u64);
    while sev > 0 {
        taken += crate::world::poison_hit(sev); hits += 1; sev -= 1;
        if taken >= hp { return hits * crate::world::POISON_HIT_TICKS; }
    }
    u64::MAX
}

/// Ticks to walk `d` tiles to a bank and withdraw: a tile a tick walking (running is faster), 1.5 x for detours and doors, plus the
/// booth's few ticks and the eat; by walk speed alone, no route render.
pub fn bank_trip_ticks(d: i32) -> u64 { d.max(0) as u64 * 3 / 2 + 10 }

pub fn poison_lethal_plan(w: &World) -> Option<(Vec<crate::exec::Action>, String)> {
    use crate::exec::{Action, BankOp};
    let (hp, left) = (w.level(3) as u32, w.poison_left());
    if hp == 0 || left == 0 || left + 1 < hp { return None; }
    if FOOD.iter().any(|(f, _)| w.has(*f)) || ANTIPOISON.iter().any(|a| w.has(*a)) || w.has(crate::events::OBJ_TRIFFID_FRUIT) { return None; }
    let (x, z, l) = w.pos()?;
    let b = crate::fleet::BANKS.iter().copied().min_by_key(|(_, bx, bz)| (bx - x).abs().max((bz - z).abs()));
    let surface = l == 0 && z < 6400;
    // a bank trip only when the bank is reached before the poison kills (the death rule keeps tools anyway: shed at once otherwise)
    let reach = b.is_some_and(|b| bank_trip_ticks(w.dist(b.1, b.2)) < poison_ticks_to_death(w));
    if let (Some(b), true, true, Some((food, _))) = (b, surface, reach, FOOD.iter().find(|(o, _)| w.bank_seen && w.bank.count(*o) > 0)) {
        let mut v = vec![];
        if w.dist(b.1, b.2) > 3 { v.push(Action::Travel(crate::webwalk::render::Goal::near(0, b.1, b.2, 3))); }
        v.push(Action::BankOps { booth: b, ops: vec![BankOp::WithdrawN { obj: *food, n: 3 }], timeout: 40 });
        return Some((v, format!("to the nearest bank for food {food} (bank has {})", w.bank.count(*food))));
    }
    let mut keep: Vec<u16> = vec![];
    let mut shed: Vec<u16> = vec![];
    for (o, _) in w.inv.slots.iter().flatten() {
        let v = if is_keeper(*o) { &mut keep } else { &mut shed };
        if !v.contains(o) { v.push(*o); }
    }
    if shed.is_empty() { return None; }
    let n: u32 = w.inv.slots.iter().flatten().filter(|(o, _)| shed.contains(o)).count() as u32;
    let near_bank = b.filter(|b| surface && w.dist(b.1, b.2) <= 3);
    let (plan, verb) = match near_bank {
        Some(b) => (vec![Action::BankOps { booth: b, ops: shed.iter().map(|o| BankOp::DepositAll(*o)).collect(), timeout: 40 }], "depositing"),
        None => (vec![Action::Drop { keep: keep.clone() }], "dropping"),
    };
    Some((plan, format!("lethal poison: keeping tools {keep:?}, {verb} {n} items (hp {hp}, ~{left} due, bank_seen {}, coins {})", w.bank_seen, w.inv.count(crate::ids::COINS))))
}

/// Somewhere to flee to: the stage's safe spot when it's near, else the nearest bank (walking 500 tiles across the
/// map at 2 hp to the Waterfall's spot from the Falador cows was its own danger: Ula Steel, 2026-11-18).
pub fn refuge(w: &World, safe: Option<(u8, i32, i32)>) -> (u8, i32, i32) {
    const NEAR: i32 = 40;
    const BANKS: &[(i32, i32)] = &[(3222, 3218) /* Lumbridge castle */, (3092, 3245) /* Draynor */, (2946, 3368) /* Falador W */,
        (3013, 3355) /* Falador E */, (3185, 3436) /* Varrock W */, (3253, 3420) /* Varrock E */, (3269, 3167) /* Al Kharid */,
        (3094, 3492) /* Edgeville */, (2957, 3214) /* Rimmington */, (2809, 3440) /* Catherby */, (2725, 3491) /* Seers */,
        (2655, 3283) /* Ardougne */];
    let nearest = |x: i32, z: i32| -> (u8, i32, i32) {
        let (bx, bz) = BANKS.iter().copied().min_by_key(|(bx, bz)| (bx - x).abs().max((bz - z).abs())).unwrap();
        (0, bx, bz)
    };
    let Some((x, z, l)) = w.pos() else { return safe.unwrap_or((0, 3222, 3218)) };
    // Trollheim: its own side of the troll rocks (a walk to Burthorpe or a bank crossed the throwers' plateau: troll::refuge)
    if let Some(r) = super::troll::refuge(w) { return r; }
    let Some(safe) = safe else { return nearest(x, z) };
    if l == safe.0 && w.dist(safe.1, safe.2) <= NEAR { return safe; }
    if z >= 6400 || l != 0 { return safe; } // underground / upstairs: the quest's own way out
    let b = nearest(x, z);
    let d = |p: (u8, i32, i32)| (p.1 - x).abs().max((p.2 - z).abs());
    if d(b) < d(safe) { b } else { safe }
}

/// Per-bot eating state (frames are ticks: w.frames counts PLAYER_INFO).
#[derive(Default, Debug)]
pub struct Eater {
    last_hp: Option<u8>,
    /// the last frame our hp dropped (any source: magic from range, poison, an attacker we don't know)
    last_hit: Option<u64>,
    /// the frame we last said Flee: the caller starts the walk out once; re-saying it every frame restarted that walk
    /// each frame, so the bot never left (qdth1 stood at the circle "travel (0 s)" ×89 down to hp 8, 2026-11-19)
    fled: Option<u64>,
    /// attacker nid → predicted tick of its next hit
    next_hit: HashMap<u16, u64>,
    ate: Option<u64>,
    pub eaten: u32,
    pub flee_reason: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Tick { Idle, Ate, Flee(String) }

/// npcs attacking us (facing us, within reach of a size-2 npc) with their (max hit, rate)
fn attackers(w: &World) -> Vec<(u16, u32, u32)> {
    let Some(pid) = w.pid else { return vec![] };
    let mine = pid.wrapping_add(FACE_PLAYER);
    let (px, pz) = w.pos().map(|(x, z, _)| (x, z)).unwrap_or((0, 0));
    // within 10, not 3: casters attack from range (the dark wizards at Delrith's circle hit a test Steel from 35 to 5 hp
    // from 4-6 tiles away while it never counted them and never ate, qdth1 2026-11-19)
    w.npcs.list.iter().filter(|n| n.face == mine && (n.x - px).abs().max((n.z - pz).abs()) <= 10)
        .filter_map(|n| combat().get(&n.ntype).map(|(m, r)| (n.nid, *m, *r))).collect()
}

/// any npc attacking us (survive::attackers): role::survival_tick runs the flee rule for a Steel without food then too
pub fn under_attack(w: &World) -> bool { !attackers(w).is_empty() }

impl Eater {
    /// One frame: poisoned in peril (poison_cure), drink or eat on the eat cooldown. True when it sent one.
    pub fn cure(&mut self, w: &World, out: &mut Out) -> bool {
        let now = w.frames;
        if !self.ate.is_none_or(|a| now >= a + EAT_COOLDOWN - 1) { return false; }
        let Some(o) = poison_cure(w) else { return false };
        let Some(slot) = w.inv.first_slot(o) else { return false };
        out.op_held1(o, slot);
        self.ate = Some(now + 1);
        self.eaten += 1;
        true
    }

    /// One frame. Eats when a predicted hit could kill (or, unpredicted, when hp ≤ the attackers' max hits).
    pub fn tick(&mut self, w: &World, out: &mut Out) -> Tick {
        let hp = w.level(3);
        if hp == 0 { self.last_hp = None; return Tick::Idle; }
        let now = w.frames;
        let atk = attackers(w);
        self.next_hit.retain(|nid, _| atk.iter().any(|(a, _, _)| a == nid));
        // a hit landed this tick: those attackers' next hits are `rate` ticks on
        let hit = self.last_hp.is_some_and(|l| hp < l);
        self.last_hp = Some(hp);
        if hit { self.last_hit = Some(now); }
        if hit {
            for (nid, _, rate) in &atk {
                let due = self.next_hit.get(nid).copied();
                if due.is_none_or(|d| d <= now + 1) { self.next_hit.insert(*nid, now + *rate as u64); }
            }
        }
        // the hits that can land on the soonest predicted tick, and the worst case if we can't eat before then
        let soonest = self.next_hit.values().copied().min();
        let on_soonest: u32 = atk.iter().filter(|(nid, _, _)| self.next_hit.get(nid).copied() == soonest).map(|(_, m, _)| *m).sum();
        let all_max: u32 = atk.iter().map(|(_, m, _)| *m).sum();
        let ready = self.ate.is_none_or(|a| now >= a + EAT_COOLDOWN - 1); // sent on now, read on now+1 ≥ a+1+3-1
        let food = FOOD.iter().find_map(|(o, h)| w.inv.first_slot(*o).map(|s| (*o, s, *h)));
        let danger = |dmg: u32| dmg > 0 && hp as u32 <= dmg;
        // predicted: send on H-1 so the read lands on H, before the hit
        let timed = soonest.is_some_and(|h| now + 1 == h) && danger(on_soonest);
        // low enough that the next hits could kill: eat on every frame the cooldown allows, not just H-1. One trout (7)
        // doesn't cover a fire giant's 11, and a 3-tick eat cooldown fits two eats into its 5-tick swing (measured:
        // eating only on H-1 left fed bots at 2-3 hp; survivebot, 2026-11-18). The H-1 slot still lands before the hit.
        let fallback = danger(all_max) || danger(on_soonest);
        // nearly out of food at half hp under attack: leave now, with the last pieces to eat on the way out. Fleeing only at
        // zero food left Steels walking out of the ice dungeon at hp 2-6 with the warriors chasing (Ora, Bo, Wyn: 7 deaths)
        // and dying at Delrith's circle among five wizards (22 deaths, 2026-11-19)
        let fleeing = self.fled.is_some_and(|t| now <= t + FLEE_HOLD);
        if !fleeing && !atk.is_empty() && food_count(w) <= LOW_FOOD && (hp as u32) * 2 <= w.base_level(3) as u32 && all_max > 0 {
            let why = format!("{} food left at hp {hp} with {} attacker(s), max {all_max}: leaving while it can still eat", food_count(w), atk.len());
            self.flee_reason = Some(why.clone());
            self.fled = Some(now);
            return Tick::Flee(why);
        }
        // no food and a max hit could kill: leave now (not on the hit tick: walking away takes ticks)
        if !fleeing && food.is_none() && danger(all_max) && !atk.is_empty() {
            let why = format!("out of food at hp {hp} with {} attacker(s), max {all_max}", atk.len());
            self.flee_reason = Some(why.clone());
            self.fled = Some(now);
            return Tick::Flee(why);
        }
        // damage we can't predict (a spell's max over the table's melee max, an unknown npc): at half hp or below and hit
        // in the last 10 ticks, eat whenever the cooldown allows
        let base = w.base_level(3) as u32;
        let hurt = (hp as u32) * 2 <= base && self.last_hit.is_some_and(|t| now <= t + 10);
        if !(timed || fallback || hurt) { return Tick::Idle; }
        match food {
            Some((o, slot, _)) if ready => {
                out.op_held1(o, slot);
                self.ate = Some(now + 1);
                self.eaten += 1;
                Tick::Ate
            }
            Some(_) => Tick::Idle,
            None if !atk.is_empty() && !fleeing => {
                let why = format!("out of food at hp {hp} with {} attacker(s), max {all_max}", atk.len());
                self.flee_reason = Some(why.clone());
                self.fled = Some(now);
                Tick::Flee(why)
            }
            None => Tick::Idle,
        }
    }
}

#[cfg(test)]
mod supply_fit_tests {
    use super::*;
    #[test]
    fn fight_stage_never_waives_and_skips_a_dry_bank() {
        assert!(fight_stage("ball", 3) && !fight_stage("ball", 4) && !fight_stage("squire", 3));
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.bank_seen = true;
        w.bank.slots = vec![Some((2142, 10))];
        let n = Need { food: 14, safe: (0, 0, 0), pocket: |_| false };
        assert!(matches!(supply_with(&w, &n, false), Some(Do::WithdrawN { obj: 2142, .. })));
        assert!(matches!(supply_with(&w, &n, true), Some(Do::Kill { npc: COW, .. })), "bank came up empty: the cows");
    }

    #[test]
    fn supply_takes_only_what_fits() {
        // Mae Steel: 24 quest items + 3 cooked meat, 1 slot free, a stage wanting 6: carry the 3, don't loop on 6
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for i in 0..24 { w.inv.slots[i] = Some((1, 1)); }
        for i in 24..27 { w.inv.slots[i] = Some((2142, 1)); }
        w.bank_seen = true;
        let n = Need { food: 6, safe: (0, 0, 0), pocket: |_| false };
        assert!(supply(&w, &n).is_none(), "{:?}", supply(&w, &n));
        // with room it still fetches the rest
        w.inv.slots[0] = None; w.inv.slots[1] = None; w.inv.slots[2] = None;
        w.bank.slots = vec![Some((2142, 10))];
        assert!(matches!(supply(&w, &n), Some(Do::WithdrawN { obj: 2142, .. })));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn edible_food_table() {
        assert_eq!(edible_heal(1963), None, "a banana has no eat trigger");
        for (o, n) in [(379, "lobster"), (315, "shrimps"), (319, "anchovies"), (333, "trout"), (373, "swordfish")] { assert!(edible_heal(o).is_some(), "{n}"); }
        for (o, h) in FOOD { assert_eq!(edible_heal(*o), Some(*h), "FOOD {o} heals as content says"); }
        assert!(FOOD.windows(2).all(|p| p[0].1 >= p[1].1), "best heal first");
        assert!(edible_heal(STAPLE).is_some());
    }

    use super::*;

    #[test]
    fn fire_giant_is_eleven_every_five() {
        let pk = std::fs::read_to_string(format!("{}/server/content/pack/npc.pack", crate::rsarmy_home())).ok();
        let id = pk.as_deref().and_then(|s| s.lines().find_map(|l| l.strip_suffix("=firegiant").and_then(|k| k.parse::<u16>().ok())));
        if let Some(id) = id { assert_eq!(combat().get(&id), Some(&(11, 5))); }
        assert!(combat().len() > 400);
    }

    #[test]
    fn nearest_kitchen() {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.bank_seen = true;
        let n = Need { food: 6, safe: (0, 0, 0), pocket: |_| false };
        w.me.pos = Some((2530, 3432, 0)); // Baxtorian Falls
        assert!(matches!(supply(&w, &n), Some(Do::Kill { at: AT_COWS_ARD, .. })), "the west: Ardougne's cows");
        w.inv.slots[0] = Some((RAW_BEEF, 1)); for i in 1..6 { w.inv.slots[i] = Some((RAW_BEEF, 1)); }
        assert!(matches!(supply(&w, &n), Some(Do::UseOnLocAll { at: AT_RANGE_ARD, .. })), "and its range");
        w.me.pos = Some((3222, 3218, 0)); // Lumbridge
        assert!(matches!(supply(&w, &n), Some(Do::UseOnLocAll { at: AT_RANGE, .. })), "the east: Rimmington");
    }

    #[test]
    fn low_hp_gate() {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((3027, 3307, 0));
        w.bank_seen = true;
        w.stats.insert(3, (30500, 2)); // base 38, at 2 hp (Ula Steel)
        let cows = Do::Kill { npc: COW, at: AT_COWS, drop: RAW_BEEF };
        assert_eq!(floor(&w, &cows, false), Some(3), "a cow hits 1: start above 2");
        assert!(matches!(gate(&w, &cows, None, &[]), Some(Do::Wait { done: Done::HpAtLeast(3), .. })), "2 hp, no food: rest a minute");
        w.stats.insert(3, (30500, 3));
        assert!(gate(&w, &cows, None, &[]).is_none(), "3 hp: the cows are safe");
        // a stage that tanks: half of base hp; carried food is eaten first, bank food next, then the cows
        let n = need("waterfall", 5).unwrap();
        let walk = Do::Travel { at: (0, 2527, 3413), r: 3 };
        assert!(matches!(gate(&w, &walk, Some(&n), &[]), Some(Do::Kill { npc: COW, .. })), "16 short: beef, not 16 minutes of rest");
        w.stats.insert(3, (30500, 1));
        assert!(matches!(gate(&w, &walk, Some(&n), &[]), Some(Do::Wait { done: Done::HpAtLeast(3), .. })), "1 hp: rest to the cows' floor only");
        w.stats.insert(3, (30500, 3));
        w.bank.slots = vec![Some((333, 5))];
        assert!(matches!(gate(&w, &walk, Some(&n), &[]), Some(Do::WithdrawN { obj: 333, n: 3, .. })), "trout in the bank");
        w.inv.slots[0] = Some((333, 1));
        assert!(matches!(gate(&w, &walk, Some(&n), &[]), Some(Do::OpHeld { obj: 333, .. })), "carried: eat");
        assert!(!matches!(gate(&w, &walk, Some(&n), &[333]), Some(Do::OpHeld { .. })), "the quest's own food is not eaten");
        w.stats.insert(3, (30500, 19));
        assert!(gate(&w, &walk, Some(&n), &[]).is_none(), "half of base: go");
        assert!(gate(&w, &walk, None, &[]).is_none(), "no tanking stage, no fight: never gated");
        // the flee goes to the nearest bank when the stage's spot is across the map
        assert_eq!(refuge(&w, Some((0, 2527, 3413))), (0, 3013, 3355));
        w.me.pos = Some((2530, 3410, 0));
        assert_eq!(refuge(&w, Some((0, 2527, 3413))), (0, 2527, 3413));
    }

    #[test]
    fn opt_in_and_supply_order() {
        let n = need("waterfall", 5).unwrap();
        assert!(need("cook", 1).is_none());
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((3222, 3218, 0));
        assert!(matches!(supply(&w, &n), Some(Do::WithdrawN { .. })), "look in the bank first");
        w.bank_seen = true;
        assert!(matches!(supply(&w, &n), Some(Do::Kill { npc: COW, .. })), "empty bank: beef from the cows");
        w.inv.slots[0] = Some((RAW_BEEF, 1));
        assert!(matches!(supply(&w, &n), Some(Do::Kill { npc: COW, .. })), "one beef: keep killing, one range trip");
        for i in 0..n.food as usize { w.inv.slots[i] = Some((RAW_BEEF, 1)); }
        assert!(matches!(supply(&w, &n), Some(Do::UseOnLocAll { loc: RANGE, .. })), "enough raw: cook it all");
        for i in 0..10 { w.inv.slots[i] = Some((2142, 1)); }
        assert!(supply(&w, &n).is_none(), "carrying enough");
    }

    fn giant_world(hp: u8, frames: u64, food: bool) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        if food { w.inv.slots[0] = Some((333, 1)); }
        w.me.pos = Some((2580, 9870, 0));
        w.pid = Some(7);
        w.stats.insert(3, (0, hp));
        w.frames = frames;
        let fg = combat().iter().find(|(_, v)| **v == (11, 5)).map(|(k, _)| *k).unwrap_or(1);
        w.npcs.list.push(rs_proto::npc::Npc { nid: 40, ntype: fg, x: 2581, z: 9870, anim: 0, anim_n: 0, face: 7 + FACE_PLAYER });
        w
    }

    #[test]
    fn low_hp_eats_every_cooldown_and_lands_before_the_hit() {
        let mut e = Eater::default();
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        // a hit on frame 10 takes us to 9 (≤ the giant's 11): eat at once (read on 11), the next hit is predicted on 15
        assert_eq!(e.tick(&giant_world(30, 9, true), &mut out), Tick::Idle);
        assert_eq!(e.tick(&giant_world(9, 10, true), &mut out), Tick::Ate);
        // eat_delay: the next eat is accepted 3 ticks after the last (read on 11 → 14): sent on 13, read on 14, before 15
        assert_eq!(e.tick(&giant_world(9, 11, true), &mut out), Tick::Idle);
        assert_eq!(e.tick(&giant_world(9, 12, true), &mut out), Tick::Idle);
        assert_eq!(e.tick(&giant_world(9, 13, true), &mut out), Tick::Ate);
        assert_eq!(e.eaten, 2);
    }

    #[test]
    fn under_attack_reads_the_attacker() {
        // role::survival_tick skips a food-less Steel only when nobody attacks it: Bo Steel (food 0) died idle by
        // Trufitus among the jungle spiders without fleeing (2026-11-22)
        assert!(under_attack(&giant_world(20, 9, false)));
        let mut w = giant_world(20, 9, false);
        w.npcs.list.clear();
        assert!(!under_attack(&w));
    }

    #[test]
    fn healthy_bots_dont_eat_and_starving_bots_flee() {
        let mut e = Eater::default();
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        e.tick(&giant_world(38, 9, true), &mut out);
        assert_eq!(e.tick(&giant_world(30, 10, true), &mut out), Tick::Idle, "30 > 11: no eat (it would delay our attack)");
        let mut e = Eater::default();
        e.tick(&giant_world(20, 9, false), &mut out);
        assert!(matches!(e.tick(&giant_world(8, 10, false), &mut out), Tick::Flee(_)), "no food, 8 ≤ 11: leave");
    }

    #[test]
    fn nearly_out_of_food_at_half_hp_leaves_early() {
        let xp38 = (0..14_000_000u32).step_by(25).find(|x| crate::world::level_for_xp(*x) >= 38).unwrap();
        let with = |hp: u8, pieces: usize| {
            let mut w = giant_world(hp, 9, false);
            w.stats.insert(3, (xp38, hp));
            for i in 0..pieces { w.inv.slots[i] = Some((333, 1)); }
            w
        };
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        // half hp (19 of 38) with 2 pieces under a giant: leave now, eating on the way, not at 0 food and hp 2
        let mut e = Eater::default();
        assert!(matches!(e.tick(&with(19, 2), &mut out), Tick::Flee(_)));
        // once: the next frames walk out (re-fleeing every frame restarted the walk and the bot never left)
        let mut w = with(19, 2);
        w.frames = 10;
        assert!(!matches!(e.tick(&w, &mut out), Tick::Flee(_)), "no second Flee while the walk out runs");
        // plenty of food, or above half hp: stay and fight
        assert!(!matches!(Eater::default().tick(&with(19, 5), &mut out), Tick::Flee(_)));
        assert!(!matches!(Eater::default().tick(&with(25, 2), &mut out), Tick::Flee(_)));
    }

    #[test]
    fn unpredicted_damage_at_half_hp_eats() {
        // a caster out of the table's reach (or a spell over its melee max): no attacker we model, but our hp keeps
        // falling. At half hp or below, hit in the last 10 ticks: eat
        let xp38 = (0..14_000_000u32).step_by(25).find(|x| crate::world::level_for_xp(*x) >= 38).unwrap();
        let at = |hp: u8, frames: u64| {
            let mut w = World::default();
            w.inv.slots = vec![None; 28];
            for i in 0..6 { w.inv.slots[i] = Some((333, 1)); }
            w.me.pos = Some((3225, 3370, 0));
            w.pid = Some(7);
            w.stats.insert(3, (xp38, hp));
            w.frames = frames;
            w
        };
        let mut e = Eater::default();
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        assert_eq!(e.tick(&at(24, 9), &mut out), Tick::Idle, "above half: no eat");
        assert_eq!(e.tick(&at(15, 10), &mut out), Tick::Ate, "hit to 15 of 38 by something unmodelled: eat");
        let mut e = Eater::default();
        assert_eq!(e.tick(&at(15, 9), &mut out), Tick::Idle, "low but not hit lately: no eat (the gate rests or eats)");
    }

    /// poison.rs2 → 15 damage over 180 s and it kills (no 1-hp floor): shed everything but the tools
    #[test]
    fn lethal_poison_keeps_tools() {
        use crate::exec::{Action, BankOp};
        use crate::world::Poison;
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.inv.slots[0] = Some((1265, 1)); // bronze pickaxe
        w.inv.slots[1] = Some((436, 9)); // copper ore
        w.inv.slots[2] = Some((995, 50));
        w.stats.insert(3, (1154, 10));
        w.poison = Some(Poison { sev: crate::world::POISON_PRIOR, at: 0, hits: 0 });
        w.me.pos = Some((3086, 3464, 0));
        assert_eq!(w.poison_left(), 15);
        let (p, msg) = poison_lethal_plan(&w).expect("hp 10, due 15, no food: shed");
        assert!(matches!(&p[..], [Action::Drop { keep }] if keep.contains(&1265) && keep.contains(&995) && !keep.contains(&436)), "{p:?}");
        assert!(msg.starts_with("lethal poison: keeping tools [1265, 995], dropping 1 items"), "{msg}");
        w.me.pos = Some((3095, 3490, 0)); // Edgeville bank
        let (p, msg) = poison_lethal_plan(&w).unwrap();
        assert!(matches!(&p[..], [Action::BankOps { ops, .. }] if matches!(ops[..], [BankOp::DepositAll(436)])), "{p:?}");
        assert!(msg.contains("depositing 1 items"), "{msg}");
        w.inv.slots[1] = None;
        assert!(poison_lethal_plan(&w).is_none(), "only tools left");
        w.inv.slots[1] = Some((436, 9));
        w.bank_seen = true; w.bank.slots = vec![Some((315, 5))];
        let (p, _) = poison_lethal_plan(&w).unwrap();
        assert!(matches!(p.last(), Some(Action::BankOps { ops, .. }) if matches!(ops[..], [BankOp::WithdrawN { obj: 315, n: 3 }])), "bank food known: fetch it");
        // hp 10, ~15 due: dead after 5 hits = 150 ticks; a bank 200 tiles away (310 ticks) is out of reach: shed at once
        assert_eq!(poison_ticks_to_death(&w), 150);
        w.me.pos = Some((3095, 3690, 0));
        let (p, msg) = poison_lethal_plan(&w).unwrap();
        assert!(matches!(&p[..], [Action::Drop { .. }]), "bank unreachable in time: drop {p:?}");
        assert!(msg.starts_with("lethal poison"), "{msg}");
        w.me.pos = Some((3095, 3490, 0));
        w.inv.slots[3] = Some((315, 1));
        assert!(poison_lethal_plan(&w).is_none(), "food held: eat");
        w.inv.slots[3] = None;
        w.stats.insert(3, (1154, 20));
        assert!(poison_lethal_plan(&w).is_none(), "hp well over due: rest");
    }

    #[test]
    fn poison_peril_and_cure() {
        use crate::world::{poison_due, Poison};
        assert_eq!(poison_due(10), 15);
        assert_eq!(poison_due(5), 5);
        assert_eq!(poison_due(55), 330, "a tribesman's");
        assert_eq!(poison_due(0), 0);
        let at = |hp: u8, secs: u64, held: &[u16]| {
            let mut w = World::default();
            w.inv.slots = vec![None; 28];
            for (i, o) in held.iter().enumerate() { w.inv.slots[i] = Some((*o, 1)); }
            w.stats.insert(3, (1154, hp)); // base 10
            w.poison = Some(Poison { sev: crate::world::POISON_PRIOR, at: 0, hits: 0 });
            w.frames = secs * 10 / 6;
            w
        };
        // a full 10-hp bot freshly poisoned is in peril (15 due): poison alone kills it, so it must eat or cure
        assert!(poison_peril(&at(10, 0, &[])));
        assert!(!poison_peril(&at(10, 162, &[])), "2 due");
        assert!(!poison_peril(&at(0, 0, &[])), "stats not sent yet");
        let mut w = at(10, 0, &[]); w.poison = None;
        assert!(!poison_peril(&w) && poison_cure(&w).is_none(), "not poisoned");
        // antipoison first, then the fruit, then food that fits or the last hits
        assert_eq!(poison_cure(&at(9, 0, &[315, crate::events::OBJ_TRIFFID_FRUIT, 177])), Some(177));
        assert_eq!(poison_cure(&at(9, 0, &[315, crate::events::OBJ_TRIFFID_FRUIT])), Some(crate::events::OBJ_TRIFFID_FRUIT));
        assert_eq!(poison_cure(&at(9, 0, &[315])), None, "a shrimp at hp 9 of 10 wastes 2: wait");
        assert_eq!(poison_cure(&at(7, 0, &[315])), Some(315));
        assert_eq!(poison_cure(&at(4, 0, &[379])), Some(379), "a lobster wastes hp, but the next hits could kill");
        assert_eq!(poison_cure(&at(7, 0, &[379])), None);
        // the Steel path: Eater::cure sends it on the eat cooldown only
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        let mut e = Eater::default();
        let w = at(5, 0, &[315, 315]);
        assert!(e.cure(&w, &mut out) && !out.buf.is_empty());
        assert!(!e.cure(&w, &mut out), "cooldown");
    }
}
