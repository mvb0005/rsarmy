//! Prince Ali Rescue (questlist:prince). Content: scripts/quests/quest_prince/scripts/quest_prince.rs2 and the NPC scripts
//! areas/area_alkharid/scripts/{hassan,osman}.rs2, areas/area_draynor/scripts/{leela,ned,aggie,lady_keli,joe_guard,
//! prince_ali}.rs2.
//!
//! Stages (quests.json index = progress order): 0 not started, 1 started (Osman), 2 spoken to Osman (gather), 3 prep
//! finished (Joe), 4 guard drunk (rope on Keli), 5 Keli tied (key on the cell door, the prince), 6 saved (Hassan), 7 done.
//!
//! Stage 2 gathers, all bought or made in-game:
//! - key: soft clay (Rimmington clay + Hassan's jug of water) pressed on Keli's key → imprint; imprint + a bronze bar
//!   (Rimmington copper + tin, smelted at Falador) to Osman; Leela hands the key over. Osman's key status is a hidden
//!   varp, so Leela is asked first whenever we have nothing for the key (`asked_leela`).
//! - blond wig: 3 balls of wool (shear, spin) → Ned's wig; 2 onions + 5 coins → Aggie's yellow dye; dye on the wig.
//! - skin paste: redberries + pot of flour (Wydin, Port Sarim) + ashes (imps, south of Falador) + a jug of water → Aggie.
//! - pink skirt: Thessalia, Varrock. Rope: Ned, 15 coins. 3 beers (Joe): the Jolly Boar, Varrock.
//! Coins: ~60 all told, plus Al Kharid's toll gate (webwalk pays it).
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use super::{Do, Done, Link, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "prince", step };

// npcs (pack/npc.pack) and their map spawns
pub const HASSAN: u16 = 923;
pub const OSMAN: u16 = 924;
pub const LEELA: u16 = 915;
pub const NED: u16 = 918;
pub const AGGIE: u16 = 922;
pub const KELI: u16 = 919;
pub const JOE: u16 = 916;
pub const PRINCE: u16 = 920;
pub const THESSALIA: u16 = 548;
pub const WYDIN: u16 = 557;
pub const BOB: u16 = crate::ids::NPC_BOB;
pub const AT_HASSAN: (u8, i32, i32) = (0, 3302, 3163);
pub const AT_OSMAN: (u8, i32, i32) = (0, 3286, 3180);
pub const AT_LEELA: (u8, i32, i32) = (0, 3113, 3263);
pub const AT_NED: (u8, i32, i32) = (0, 3100, 3258);
pub const AT_AGGIE: (u8, i32, i32) = (0, 3086, 3259);
pub const AT_KELI: (u8, i32, i32) = (0, 3128, 3244);
pub const AT_JOE: (u8, i32, i32) = (0, 3123, 3245);
pub const AT_PRINCE: (u8, i32, i32) = (0, 3123, 3242);
pub const AT_THESSALIA: (u8, i32, i32) = (0, 3204, 3417);
pub const AT_WYDIN: (u8, i32, i32) = (0, 3014, 3204);
pub const AT_BOB: (u8, i32, i32) = (0, 3232, 3203);

// objs (pack/obj.pack)
pub const COINS: u16 = crate::ids::COINS;
pub const JUG_WATER: u16 = 1937;
pub const JUG_EMPTY: u16 = 1935;
pub const CLAY: u16 = 434;
pub const SOFTCLAY: u16 = 1761;
pub const KEYPRINT: u16 = 2423;
pub const COPPER: u16 = 436;
pub const TIN: u16 = 438;
pub const BRONZE_BAR: u16 = 2349;
pub const KEY: u16 = 2418;
pub const PLAINWIG: u16 = 2421;
pub const BLONDWIG: u16 = 2419;
pub const YELLOWDYE: u16 = 1765;
pub const ONION: u16 = 1957;
pub const PINK_SKIRT: u16 = 1013;
pub const REDBERRIES: u16 = 1951;
pub const POT_FLOUR: u16 = 1933;
pub const ASHES: u16 = 592;
pub const SKINPASTE: u16 = 2424;
pub const ROPE: u16 = 954;
pub const BEER: u16 = 1917;
pub const PICKAXE: u16 = crate::ids::BRONZE_PICKAXE;

// shop slots (0-based stock index): wydinstore stock1 pot_flour, stock6 redberries; clotheshop stock6 pink_skirt;
// axeshop stock1 bronze_pickaxe; generalshop1 stock3 shears
pub const WYDIN_FLOUR_SLOT: usize = 0;
pub const WYDIN_REDBERRIES_SLOT: usize = 5;
pub const THESSALIA_SKIRT_SLOT: usize = 5;
pub const BOB_PICKAXE_SLOT: usize = 0;

// locs: the Rimmington mine (maps m46_50 LOC), Falador's furnace (fleet.rs FAL_FURNACE), the onion field (hetty.rs),
// the cell door (alidoor: unlocked from the north with the key)
pub const COPPER_ROCK: u16 = 2090;
pub const COPPER_AT: &[(u8, i32, i32)] = &[(0, 2976, 3247), (0, 2977, 3247), (0, 2978, 3248), (0, 2979, 3248)];
pub const TIN_ROCK: u16 = 2094;
pub const TIN_AT: &[(u8, i32, i32)] = &[(0, 2984, 3237), (0, 2986, 3235)];
pub const CLAY_ROCK: u16 = 2108;
pub const CLAY_AT: &[(u8, i32, i32)] = &[(0, 2986, 3239)];
pub const FURNACE: u16 = 2781;
pub const AT_FURNACE: (u8, i32, i32) = (0, 2975, 3368);
pub const ALIDOOR: u16 = 2881;
pub const AT_ALIDOOR: (i32, i32) = (3123, 3243);
pub const AT_DOOR_NORTH: (u8, i32, i32) = (0, 3123, 3244);
/// Lumbridge castle kitchen sink (water_sources.rs2 _watersource), next to the general store's empty jugs (stock2)
pub const SINK: u16 = 873;
pub const AT_SINK: (u8, i32, i32) = (0, 3205, 3215);
pub const GENERAL_JUG_SLOT: usize = 1;

/// Rimmington's onion field (maps LOC onion, op2 Pick; pickables.rs2 "You pick an onion.")
pub const ONION_PICKS: [[Link; 1]; 6] = {
    const fn pick(x: i32, z: i32) -> [Link; 1] {
        [Link::OpLoc { loc: super::hetty::LOC_ONION, op: 2, at: (0, x, z), until: Until::Msg("You pick an onion") }]
    }
    [pick(2950, 3249), pick(2950, 3251), pick(2950, 3253), pick(2952, 3249), pick(2952, 3251), pick(2952, 3253)]
};

/// coins carried for the shopping (Bob, Ned, Aggie, Thessalia, Wydin, beers) and Al Kharid's toll gate both ways
const COINS_NEEDED: u32 = 80;

/// Leela asked for the key on this frame (by player index): Osman's "key made" is a hidden varp, so with nothing for
/// the key we ask her once before pressing a new imprint; asked again after 10 minutes.
static ASKED_LEELA: LazyLock<Mutex<HashMap<u16, u64>>> = LazyLock::new(Default::default);
/// Osman offered an imprint + bar on this frame: still holding them afterwards = he made a key already (keystatus 1)
/// and kept nothing; a second imprint was pressed while Leela held the first key (qernest2, local world, 2026-11-18)
static OFFERED_OSMAN: LazyLock<Mutex<HashMap<u16, u64>>> = LazyLock::new(Default::default);
const LEELA_AGAIN_F: u64 = 1000;
fn asked_leela(w: &World) -> bool {
    let pid = w.pid.unwrap_or(0);
    ASKED_LEELA.lock().unwrap().get(&pid).is_some_and(|f| w.frames.saturating_sub(*f) < LEELA_AGAIN_F)
}
fn mark_leela(w: &World) { ASKED_LEELA.lock().unwrap().insert(w.pid.unwrap_or(0), w.frames); }
fn offered_osman(w: &World) -> bool {
    OFFERED_OSMAN.lock().unwrap().get(&w.pid.unwrap_or(0)).is_some_and(|f| w.frames.saturating_sub(*f) < LEELA_AGAIN_F)
}
fn mark_osman(w: &World) {
    let pid = w.pid.unwrap_or(0);
    OFFERED_OSMAN.lock().unwrap().insert(pid, w.frames);
    // whatever he did with them, the key (if any) is with Leela now
    ASKED_LEELA.lock().unwrap().remove(&pid);
}

/// a jug of water: Hassan's (stage 0), else an empty jug from the Lumbridge general store filled at the castle sink
pub(super) fn water(w: &World) -> Do {
    if w.has(JUG_EMPTY) { return Do::UseOnLoc { obj: JUG_EMPTY, loc: SINK, at: AT_SINK }; }
    Do::Buy { npc: super::vampire::LUMBRIDGE_SHOPKEEPER, at: super::vampire::AT_LUMBRIDGE_SHOP, obj: JUG_EMPTY, slot: GENERAL_JUG_SLOT }
}

/// the items this quest holds across its steps (never banked, never dropped as junk)
pub const KEEP: &[u16] = &[COINS, JUG_WATER, JUG_EMPTY, CLAY, SOFTCLAY, KEYPRINT, COPPER, TIN, BRONZE_BAR, KEY, PLAINWIG, BLONDWIG,
    YELLOWDYE, ONION, PINK_SKIRT, REDBERRIES, POT_FLOUR, ASHES, SKINPASTE, ROPE, BEER, PICKAXE,
    super::sheep::SHEARS, super::sheep::WOOL, super::sheep::BALL];
/// stage 2's leftovers, banked when stage 3 needs room for the beers (the key and disguise stay: Leela, the prince)
const GATHER_SPARE: &[u16] = &[JUG_WATER, JUG_EMPTY, CLAY, SOFTCLAY, KEYPRINT, COPPER, TIN, BRONZE_BAR, PLAINWIG, YELLOWDYE,
    ONION, REDBERRIES, POT_FLOUR, ASHES, PICKAXE, super::sheep::SHEARS, super::sheep::WOOL, super::sheep::BALL];

fn talk(npc: u16, at: (u8, i32, i32), choices: &'static [&'static str]) -> Do { Do::Talk { npc, at, choices } }

fn step(stage: usize, w: &World) -> Do {
    let has = |o: u16| w.has(o);
    let n = |o: u16| w.inv.count(o);
    match stage {
        // Hassan hands out a jug of water ("It's just too hot here") only before the quest starts: two jugs (soft clay,
        // skin paste), then start it
        0 if n(JUG_WATER) < 2 => talk(HASSAN, AT_HASSAN, &["It's just too hot here"]),
        0 => talk(HASSAN, AT_HASSAN, &["Can I help you? You must need some help"]),
        // Osman's first menu has no exit: "What is the first thing", whose menu ends the briefing (a Dialog fails on a
        // menu none of its choices match)
        1 => talk(OSMAN, AT_OSMAN, &["What is the first thing I must do?", "Okay, I better go find some things"]),
        2 => gather(w, &has, &n),
        // three beers: one, then two more (joe_beer). 2 coins each, and the bartender takes them even when the beer has
        // nowhere to go: a Steel back from a death by the jail (no coins: "Oh dear, I don't seem to have enough money")
        // or with a full pack (Lux, 28/28, "You buy a pint of beer" with none held) talked to him forever (livelock;
        // Ora, Wyn, Pip, Tam, Lux Steel, 2026-11-19). Coins first, room first.
        3 if n(BEER) < 3 && n(COINS) < 2 * (3 - n(BEER)) => Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR },
        3 if n(BEER) < 3 && w.free_slots() < (3 - n(BEER)) as usize => Do::MakeRoom { slots: (3 - n(BEER)) as usize, also: GATHER_SPARE },
        3 if n(BEER) < 3 => talk(super::vampire::JOLLYBOAR_BARTENDER, super::vampire::AT_JOLLY_BOAR, &["beer please"]),
        3 => talk(JOE, AT_JOE, &["I have some beer here, fancy one?"]),
        4 if !has(ROPE) => rope(w),
        4 => Do::UseOnNpcOnce { npc: KELI, obj: ROPE, at: AT_KELI, r: 2 },
        // from the north the key opens the cell and walks us in (open_and_close_metal_gate2), then the prince
        // inside the cell (south of the door): pos is (x, z, level)
        // the prince takes key, wig, skirt and paste together (prince_ali.rs2). A Steel that went STUCK here and did
        // another quest had them banked by that quest's bank-first rule, and walked to the door with no key ("use 2418:
        // not in inventory", Kit Steel ×2, 2026-11-18): from the bank first, a lost key from Leela, a lost disguise made again
        // in the cell: the prince if we carry everything, else out (the door opens from inside) to fetch it
        5 if in_cell(w) && RESCUE.iter().all(|o| has(*o)) => talk(PRINCE, AT_PRINCE, &[]),
        5 if in_cell(w) => cell_out(),
        5 if let Some(d) = rescue_kit(w, &has) => d,
        // Keli respawns ("she won't stay tied up long"), and the door refuses anyone while she's within 10 of it
        // (quest_prince.rs2 oplocu,alidoor). Tying her again works at this stage too: another rope (qpt1, live)
        5 if w.pos().is_some_and(|p| p.1 > AT_ALIDOOR.1) && keli_near_door(w) => {
            if !has(ROPE) { rope(w) } else { Do::UseOnNpcOnce { npc: KELI, obj: ROPE, at: AT_KELI, r: 2 } }
        }
        // done on the unlock, or at once on the door's refusal while Keli is within 10 of it ("You'd better get rid of
        // Lady Keli before trying to go through there."): the next plan sees her and ties her again. Waiting that out
        // under the jail guards' hits took qbeer1 from 25 to 14 hp (2026-11-19)
        5 => Do::UseOnLocAt { obj: KEY, loc: ALIDOOR, x: AT_ALIDOOR.0, z: AT_ALIDOOR.1, at: AT_DOOR_NORTH, r: 0,
            done: Done::AnyMsg(&["You unlock the door", "get rid of Lady Keli"]) },
        6 if in_cell(w) => cell_out(),
        6 => talk(HASSAN, AT_HASSAN, &[]),
        _ => Do::Done,
    }
}

/// inside Prince Ali's cell (south of its door, Draynor jail)
use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&CELL];
pub const CELL: Area = Area::room("prince::in_cell", &[(0, 3121, 3125, 3240, AT_ALIDOOR.1)], &[(0, AT_PRINCE.1, AT_PRINCE.2)]);
pub fn in_cell(w: &World) -> bool {
    // x 3121..=3125: the cell is an 18-tile pocket reached from its door tile (webwalk route), and (3126,3243) is the
    // jail corridor just east of it. Counting that as the cell sent a bot whose key-on-door use had timed out straight
    // to the prince talk ("no path" to his side, the cell is locked; qbeer1, 2026-11-19). z 3239 is the corridor south of
    // its wall (quest::boxes, 2026-11-22)
    CELL.at(w)
}

/// Out of the cell: its door opens from inside with op1 (quest_prince.rs2 oploc1,alidoor) and web walking doesn't model
/// that one-way door: after the rescue qpt1 sat inside with "no path" to Hassan (live, 2026-11-18)
fn cell_out() -> Do {
    Do::Locs { at: (0, AT_ALIDOOR.0, AT_ALIDOOR.1), r: 1, steps: &[super::LocOp { loc: ALIDOOR, x: AT_ALIDOOR.0, z: AT_ALIDOOR.1, op: 1, done: Done::Near(AT_DOOR_NORTH.1, AT_DOOR_NORTH.2, 0) }] }
}

/// `cell_out` as executor actions, for a Steel in the cell on any other quest (quest::role)
pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
    if !in_cell(w) { return None; }
    super::escape_plan(w, cell_out())
}

/// Lady Keli within 10 tiles of the cell door (the door's own check), as far as we see npcs
fn keli_near_door(w: &World) -> bool {
    w.npcs.list.iter().any(|n| n.ntype == KELI && (n.x - AT_ALIDOOR.0).abs().max((n.z - AT_ALIDOOR.1).abs()) <= 10)
}

/// what the rescue carries: the key and the disguise (prince_ali.rs2 checks all four)
const RESCUE: [u16; 4] = [KEY, BLONDWIG, PINK_SKIRT, SKINPASTE];
/// cost of a replacement key from Leela (leela.rs2 leela_help: when none is held or banked)
const LEELA_KEY_COINS: u32 = 15;

/// Stage 5's missing rescue items, or None when all four are held. The bank first (unseen counts as maybe: the booth
/// opens and shows it); a key in neither from Leela; a wig, skirt or paste in neither made again as in stage 2.
fn rescue_kit(w: &World, has: &dyn Fn(u16) -> bool) -> Option<Do> {
    let missing: Vec<u16> = RESCUE.iter().copied().filter(|o| !has(*o)).collect();
    let &first = missing.first()?;
    let booth = crate::ids::LOC_BANK_BOOTH_DRAYNOR;
    if let Some(&o) = missing.iter().find(|o| !w.bank_seen || w.bank.count(**o) > 0) {
        // unseen: one look (Withdraw opens the bank); seen with it: fetch it
        if !w.bank_seen || w.bank.count(o) > 0 { return Some(Do::Withdraw { obj: o, booth }); }
    }
    if first == KEY {
        if w.inv.count(COINS) < LEELA_KEY_COINS {
            return Some(Do::Withdraw { obj: COINS, booth });
        }
        return Some(talk(LEELA, AT_LEELA, &[]));
    }
    // the disguise: stage 2's gatherer makes whatever is missing (it has the key, so it goes straight to the wig/skirt/paste)
    let n = |o: u16| w.inv.count(o);
    Some(gather(w, has, &n))
}

fn coins(w: &World) -> Option<Do> {
    let bank_empty = w.bank_seen && w.bank.count(COINS) == 0;
    (w.inv.count(COINS) < COINS_NEEDED && (!bank_empty || w.inv.count(COINS) < 20))
        .then_some(Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR })
}

fn rope(w: &World) -> Do {
    if let Some(d) = coins(w) { return d; }
    // Ned's menus put the rope after the wool options: only "Yes, I would like some rope" matches
    talk(NED, AT_NED, &["Yes, I would like some rope.", "Okay, please sell me some rope."])
}

pub(super) fn pickaxe(w: &World) -> Option<Do> {
    if w.has(PICKAXE) || w.worn.count(PICKAXE) > 0 { return None; }
    // an unseen bank (after a relog) is looked in first: buying whenever the bank wasn't seen yet left Kit Steel carrying
    // 4 bronze pickaxes, and emptied Bob's 5 for the training Steels (2026-11-18). The look makes the bank seen; if it
    // has none, the next plan buys.
    if !w.bank_seen || w.bank.count(PICKAXE) > 0 { return Some(Do::Withdraw { obj: PICKAXE, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
    Some(Do::Buy { npc: BOB, at: AT_BOB, obj: PICKAXE, slot: BOB_PICKAXE_SLOT })
}

fn mine(w: &World, loc: u16, at: &'static [(u8, i32, i32)], gives: u16) -> Do {
    pickaxe(w).unwrap_or(Do::OpLocAny { loc, op: 1, at, gives })
}

/// stage 2: the key, the disguise (wig, skirt, paste), the rope; then Leela
fn gather(w: &World, has: &dyn Fn(u16) -> bool, n: &dyn Fn(u16) -> u32) -> Do {
    if let Some(d) = coins(w) { return d; }
    // the four Leela checks: she moves us on to the guard
    if has(KEY) && has(BLONDWIG) && has(PINK_SKIRT) && has(SKINPASTE) && has(ROPE) {
        return talk(LEELA, AT_LEELA, &["I will go and get the rest"]);
    }
    // ---- the key
    if !has(KEY) {
        if has(KEYPRINT) && has(BRONZE_BAR) {
            if offered_osman(w) { return talk(LEELA, AT_LEELA, &["I will go and get the rest"]); }
            mark_osman(w);
            return talk(OSMAN, AT_OSMAN, &["Thank you. I will try to find the other items."]);
        }
        if !has(KEYPRINT) && !has(SOFTCLAY) && !asked_leela(w) {
            // a key Osman already made waits with Leela
            mark_leela(w);
            return talk(LEELA, AT_LEELA, &["I will go and get the rest"]);
        }
        if !has(KEYPRINT) {
            if !has(SOFTCLAY) {
                if !has(CLAY) { return mine(w, CLAY_ROCK, CLAY_AT, CLAY); }
                // the paste needs a jug too: keep one if we have exactly one and no paste yet
                if has(JUG_WATER) { return Do::UseOnHeld { obj: JUG_WATER, onto: CLAY, done: Done::Has(SOFTCLAY) }; }
                return water(w);
            } else {
                // Keli's menus: famous → her plan → "can you be sure..." → see the key → touch it (lady_keli.rs2)
                return talk(KELI, AT_KELI, &["Heard of you? You are famous", "What is your latest plan then?", "Can you be sure they will not try to get him out?",
                    "Could I see the key please?", "Could I touch the key for a moment?"]);
            }
        }
        if has(KEYPRINT) && !has(BRONZE_BAR) {
            if n(COPPER) >= 1 && n(TIN) >= 1 { return Do::UseOnLoc { obj: COPPER, loc: FURNACE, at: AT_FURNACE }; }
            if !has(COPPER) { return mine(w, COPPER_ROCK, COPPER_AT, COPPER); }
            return mine(w, TIN_ROCK, TIN_AT, TIN);
        }
    }
    // ---- the wig
    if !has(BLONDWIG) {
        if has(PLAINWIG) && has(YELLOWDYE) { return Do::UseOnHeld { obj: YELLOWDYE, onto: PLAINWIG, done: Done::Has(BLONDWIG) }; }
        if !has(PLAINWIG) {
            use super::sheep::{AT_SHEEP, AT_WHEEL, BALL, SHEARS, SHEEP, SPINNING_WHEEL, STAND_WHEEL, WOOL};
            if n(BALL) >= 3 {
                return talk(NED, AT_NED, &["Ned, could you make other things from wool?", "How about some sort of wig?", "I have that now. Please, make me a wig."]);
            }
            if n(WOOL) + n(BALL) >= 3 { return Do::UseOnLocAll { loc: SPINNING_WHEEL, at: AT_WHEEL, stand: STAND_WHEEL, obj: WOOL }; }
            if !has(SHEARS) { return Do::Buy { npc: super::vampire::LUMBRIDGE_SHOPKEEPER, at: super::vampire::AT_LUMBRIDGE_SHOP, obj: SHEARS, slot: 2 }; }
            return Do::UseOnNpcOnce { npc: SHEEP, obj: SHEARS, at: AT_SHEEP, r: 10 };
        }
        if !has(YELLOWDYE) {
            if n(ONION) >= 2 {
                return talk(AGGIE, AT_AGGIE, &["Can you make dyes for me please?", "What do you need to make yellow dye?", "Okay, make me some yellow dye please."]);
            }
            // a plant just picked is gone for a while: each think tries the next one
            return Do::Chain(&ONION_PICKS[(w.frames as usize / 20) % ONION_PICKS.len()]);
        }
    }
    // ---- the skirt
    if !has(PINK_SKIRT) { return Do::Buy { npc: THESSALIA, at: AT_THESSALIA, obj: PINK_SKIRT, slot: THESSALIA_SKIRT_SLOT }; }
    // ---- the paste
    if !has(SKINPASTE) {
        if !has(REDBERRIES) { return Do::Buy { npc: WYDIN, at: AT_WYDIN, obj: REDBERRIES, slot: WYDIN_REDBERRIES_SLOT }; }
        if !has(POT_FLOUR) { return Do::Buy { npc: WYDIN, at: AT_WYDIN, obj: POT_FLOUR, slot: WYDIN_FLOUR_SLOT }; }
        // ash from imps: the same spread spots as Imp Catcher (imp::imp_spot), not all on the one 3-imp spot
        if !has(ASHES) { return Do::Kill { npc: super::imp::IMP, at: super::imp::imp_spot(w), drop: ASHES }; }
        if !has(JUG_WATER) { return water(w); }
        return talk(AGGIE, AT_AGGIE, &["Could you think of a way to make skin paste?", "Yes please. Mix me some skin paste."]);
    }
    // ---- the rope (the last missing item: the check at the top sends us to Leela once it's here)
    rope(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the cell door from off its stand tile: there first (cell_out's `at`, r 1)
    #[test]
    fn escape_walks_to_each_stand_tile() {
        let tiles = super::super::box_tiles(&[(0, AT_ALIDOOR.0 - 6, AT_ALIDOOR.0 + 6, AT_ALIDOOR.1 - 6, AT_ALIDOOR.1 + 6)]);
        let esc = |w: &World| in_cell(w).then(cell_out);
        let n = super::super::check_escape_stands(&tiles, &|x, z, l| { let mut w = inv(&[]); w.me.pos = Some((x, z, l)); w }, &esc, &escape_actions);
        assert!(n > 0, "no off-tile escape checked");
    }

    fn inv(items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, c)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *c)); }
        w
    }

    #[test]
    fn prince_start_collects_jugs() {
        assert!(matches!(step(0, &inv(&[])), Do::Talk { npc: HASSAN, choices: &["It's just too hot here"], .. }));
        assert!(matches!(step(0, &inv(&[(JUG_WATER, 1), (JUG_WATER, 1)])), Do::Talk { npc: HASSAN, .. }));
        assert!(matches!(step(1, &inv(&[])), Do::Talk { npc: OSMAN, .. }));
    }

    #[test]
    fn prince_gather_order() {
        // broke: coins first
        assert!(matches!(step(2, &inv(&[])), Do::Withdraw { obj: COINS, .. }));
        // nothing for the key: Leela first (once), then clay
        let mut w = inv(&[(COINS, 100), (JUG_WATER, 1), (JUG_WATER, 1)]); w.pid = Some(4001);
        assert!(matches!(step(2, &w), Do::Talk { npc: LEELA, .. }));
        assert!(matches!(step(2, &w), Do::Withdraw { obj: PICKAXE, .. }), "no pickaxe, bank unseen: look in the bank first");
        w.bank_seen = true;
        assert!(matches!(step(2, &w), Do::Buy { obj: PICKAXE, .. }), "no pickaxe in the bank either: Bob's");
        // (the same bot: Leela already asked)
        let mut w = inv(&[(COINS, 100), (JUG_WATER, 1), (CLAY, 1), (PICKAXE, 1)]); w.pid = Some(4001);
        assert!(matches!(step(2, &w), Do::UseOnHeld { obj: JUG_WATER, onto: CLAY, .. }));
        let w = inv(&[(COINS, 100), (SOFTCLAY, 1)]);
        assert!(matches!(step(2, &w), Do::Talk { npc: KELI, .. }));
        let w = inv(&[(COINS, 100), (KEYPRINT, 1), (COPPER, 1), (TIN, 1)]);
        assert!(matches!(step(2, &w), Do::UseOnLoc { obj: COPPER, loc: FURNACE, .. }));
        let mut w = inv(&[(COINS, 100), (KEYPRINT, 1), (BRONZE_BAR, 1)]); w.pid = Some(4002);
        assert!(matches!(step(2, &w), Do::Talk { npc: OSMAN, .. }));
        assert!(matches!(step(2, &w), Do::Talk { npc: LEELA, .. }), "Osman kept them: the key is with Leela");
        let mut w = inv(&[(COINS, 100), (CLAY, 1), (PICKAXE, 1)]); w.pid = Some(4001);
        assert!(matches!(step(2, &w), Do::Buy { obj: JUG_EMPTY, .. }), "no water: an empty jug");
        // everything: Leela
        let w = inv(&[(COINS, 100), (KEY, 1), (BLONDWIG, 1), (PINK_SKIRT, 1), (SKINPASTE, 1), (ROPE, 1)]);
        assert!(matches!(step(2, &w), Do::Talk { npc: LEELA, .. }));
    }

    #[test]
    fn cell_is_south_of_its_door() {
        let at = |x: i32, z: i32| { let mut w = inv(&[]); w.me.pos = Some((x, z, 0)); w };
        assert!(in_cell(&at(3123, 3242)), "the prince's side of the door");
        assert!(in_cell(&at(3123, 3243)), "the door tile itself is inside (qpt1)");
        assert!(!in_cell(&at(3126, 3243)), "the corridor east of the door (qbeer1)");
        assert!(!in_cell(&at(AT_DOOR_NORTH.1, AT_DOOR_NORTH.2)), "north of the door");
    }

    #[test]
    fn prince_endgame() {
        assert!(matches!(step(3, &inv(&[(BEER, 1), (COINS, 10)])), Do::Talk { npc: super::super::vampire::JOLLYBOAR_BARTENDER, .. }));
        // back from a death by the jail: no coins for the beers, coins first (the bartender loop, 2026-11-19)
        assert!(matches!(step(3, &inv(&[(BEER, 1), (COINS, 3)])), Do::Withdraw { obj: COINS, .. }), "2 beers need 4 coins");
        // a full pack: room first (stage 2's leftovers), never a beer bought into a full pack
        let mut full = vec![(COINS, 10)];
        full.extend(std::iter::repeat_n((CLAY, 1), 27));
        assert!(matches!(step(3, &inv(&full)), Do::MakeRoom { slots: 3, .. }));
        assert!(matches!(step(3, &inv(&[(BEER, 1), (BEER, 1), (BEER, 1)])), Do::Talk { npc: JOE, .. }));
        assert!(matches!(step(4, &inv(&[(ROPE, 1)])), Do::UseOnNpcOnce { npc: KELI, obj: ROPE, .. }));
        let kit = [(KEY, 1), (BLONDWIG, 1), (PINK_SKIRT, 1), (SKINPASTE, 1)];
        assert!(matches!(step(5, &inv(&kit)), Do::UseOnLocAt { obj: KEY, loc: ALIDOOR, .. }));
    }

    #[test]
    fn prince_keli_back_is_tied_again() {
        let kit = [(KEY, 1), (BLONDWIG, 1), (PINK_SKIRT, 1), (SKINPASTE, 1), (COINS, 100)];
        let mut w = inv(&kit);
        w.me.pos = Some((AT_DOOR_NORTH.1, AT_DOOR_NORTH.2, 0));
        w.npcs.list.push(rs_proto::npc::Npc { nid: 9, ntype: KELI, x: AT_ALIDOOR.0 + 3, z: AT_ALIDOOR.1 + 4, anim: 0, anim_n: 0, face: 0 });
        assert!(matches!(step(5, &w), Do::Talk { npc: NED, .. }), "Keli back, no rope: Ned's");
        w.inv.slots[5] = Some((ROPE, 1));
        assert!(matches!(step(5, &w), Do::UseOnNpcOnce { npc: KELI, obj: ROPE, .. }));
        w.npcs.list.clear();
        assert!(matches!(step(5, &w), Do::UseOnLocAt { obj: KEY, loc: ALIDOOR, .. }));
    }

    #[test]
    fn prince_rescue_fetches_its_kit() {
        // Kit Steel: the rescue items banked by another quest's bank-first rule
        let mut w = inv(&[(COINS, 100), (BLONDWIG, 1), (PINK_SKIRT, 1), (SKINPASTE, 1)]);
        assert!(matches!(step(5, &w), Do::Withdraw { obj: KEY, .. }), "bank unseen: look there first");
        w.bank_seen = true;
        w.bank.slots = vec![Some((KEY, 1))];
        assert!(matches!(step(5, &w), Do::Withdraw { obj: KEY, .. }), "banked: fetch it");
        // lost: Leela sells another for 15
        w.bank.slots = vec![];
        assert!(matches!(step(5, &w), Do::Talk { npc: LEELA, .. }));
        let mut w = inv(&[(COINS, 3), (BLONDWIG, 1), (PINK_SKIRT, 1), (SKINPASTE, 1)]);
        w.bank_seen = true;
        assert!(matches!(step(5, &w), Do::Withdraw { obj: COINS, .. }), "not 15 coins: the bank first");
        // the skirt lost: Thessalia's again (stage 2's gatherer)
        let mut w = inv(&[(COINS, 100), (KEY, 1), (BLONDWIG, 1), (SKINPASTE, 1)]);
        w.bank_seen = true;
        assert!(matches!(step(5, &w), Do::Buy { obj: PINK_SKIRT, .. }));
        assert!(matches!(step(6, &inv(&[])), Do::Talk { npc: HASSAN, .. }));
        // after the rescue, shut in the cell (qpt1 live): out through the door first
        let mut w = inv(&[]); w.me.pos = Some((3123, 3243, 0));
        assert!(matches!(step(6, &w), Do::Locs { .. }));
        assert!(escape_actions(&w).is_some());
        let mut kit = inv(&[(KEY, 1), (BLONDWIG, 1), (PINK_SKIRT, 1), (SKINPASTE, 1)]); kit.me.pos = Some((3123, 3243, 0));
        assert!(matches!(step(5, &kit), Do::Talk { npc: PRINCE, .. }));
        assert_eq!(step(7, &inv(&[])), Do::Done);
    }
}
