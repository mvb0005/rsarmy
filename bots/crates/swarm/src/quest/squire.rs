//! The Knight's Sword (questlist:squire). Content: scripts/quests/quest_squire/scripts/quest_squire.rs2, the npcs in
//! areas/area_falador/scripts/squire.rs2, area_varrock/scripts/reldo.rs2, area_port_sarim/scripts/thurgo.rs2, Sir
//! Vyvin's cupboard in general_use/scripts/cupboards.rs2 (search_cupboard, case 2_46_52_40_8).
//!
//! Stages (quests.json index = %squire; no leading journal branch): 0 not started, 1 started (Reldo), 2 spoken to Reldo
//! (a redberry pie for Thurgo), 3 pie given, 4 spoken to Thurgo (the Squire tells of the portrait), 5 looking for the
//! portrait (Sir Vyvin's cupboard, upstairs in Falador castle: he must not be next to us), 6 looking for blurite (blurite
//! ore from the ice dungeon under Thurgo's cliff + 2 iron bars → Thurgo smiths the sword → the Squire). The complete
//! lines share stage 6's branch: done only on the journal's QUEST COMPLETE.
//!
//! Requirements (`missing`): Mining 10 for the blurite rock (mine.dbrow blurite_rock rock_level 10). The pie needs Cooking
//! 10 (cooking_generic_redberry_pie) unless one is banked. The iron bars need Mining 15 + Smithing 15 (iron ore, smelt)
//! unless two are banked: no shop holds iron bars (the Dwarven Mine store lists them at 0 stock) and the one spawn is in
//! the Wilderness. Steels (2026-11-18): Mining 1-2, Cooking 4, Smithing 1, so the quest waits for them (quest::role
//! skips it unmarked) until they train or someone banks the pie and bars.
use super::{Do, Done, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "squire", step };

// npcs (pack/npc.pack) at their map spawns
pub const SQUIRE: u16 = 606;
pub const RELDO: u16 = 647;
pub const THURGO: u16 = 604;
pub const SIR_VYVIN: u16 = 605;
pub const AT_SQUIRE: (u8, i32, i32) = (0, 2977, 3342);
pub const AT_RELDO: (u8, i32, i32) = (0, 3209, 3495);
pub const AT_THURGO: (u8, i32, i32) = (0, 3001, 3144);
// items (pack/obj.pack)
pub const PORTRAIT: u16 = 666;
pub const SWORD: u16 = 667;
pub const BLURITE: u16 = 668;
pub const IRON_BAR: u16 = 2351;
pub const IRON_ORE: u16 = 440;
pub const PIE: u16 = 2325;
pub const UNCOOKED_PIE: u16 = 2321;
pub const BURNT_PIE: u16 = 2329;
pub const PIE_SHELL: u16 = 2315;
pub const PIE_DISH: u16 = 2313;
pub const PASTRY: u16 = 1953;
pub const REDBERRIES: u16 = 1951;
pub const POT_FLOUR: u16 = 1933;
pub const JUG_WATER: u16 = 1937;
pub const JUG_EMPTY: u16 = 1935;
const COINS: u16 = crate::ids::COINS;
// Sir Vyvin's cupboard (map m46_52 L2 40,8): Open turns it into the open one for 300 ticks, whose op1 Search gives the
// portrait from stage 5 on, unless Sir Vyvin stands within 1 of us (vyvin_distracted)
pub const CUPBOARD_SHUT: u16 = 2271;
pub const CUPBOARD_OPEN: u16 = 2272;
pub const AT_CUPBOARD: (u8, i32, i32) = (2, 2984, 3336);
// blurite rocks in the ice dungeon under Thurgo's cliff (maps NPC/LOC: bluriterock)
pub const BLURITE_ROCK: u16 = 2110;
pub const BLURITE_ROCKS: &[(u8, i32, i32)] = &[(0, 3049, 9566), (0, 3059, 9564), (0, 3067, 9581), (0, 3067, 9582)];
// iron at the Rimmington mine (ironrock1/2), smelted one bar per ore at the Falador furnace (fleet.rs FAL_FURNACE)
/// ironrock1 (2092) tiles only: OpLocAny names one loc id, and an op on the wrong id at a tile is dropped silently
pub const IRON_ROCKS: &[(u8, i32, i32)] = &[(0, 2968, 3239), (0, 2969, 3240), (0, 2969, 3242), (0, 2982, 3234)];
pub const IRON_ROCK: u16 = 2092;
pub const FURNACE: u16 = 2781;
pub const AT_FURNACE: (u8, i32, i32) = (0, 2975, 3368);
// the pie: a pie dish spawn (m50_54 OBJ), Wydin's flour and redberries (Port Sarim food store), the Rimmington range
/// Catherby (m44_53 OBJ): Varrock's (3222,3494) and the level-1 one (3142,3447) have no path in; Catherby's is just over
/// the fragile exposure cap (332 > 330), fine for a bot with FRAGILE_HP
pub const PIE_DISH_SPOTS: &[(i32, i32)] = &[(2820, 3455)];
pub const RANGE: u16 = 2728;
pub const AT_RANGE: (u8, i32, i32) = (0, 2970, 3209);
/// the Lumbridge castle cook-o-matic (cooksquestrange, map 3212,3215): redberry pie succeeds 108-462 there vs 98-452 on a
/// range (cooking_generic successchance_cookomatic), but only after Cook's Assistant (quest_cook oplocu). The live test
/// burnt its first pie on the Rimmington range at Cooking 10 (2026-11-18).
pub const COOKOMATIC: u16 = 114;
pub const AT_COOKOMATIC: (u8, i32, i32) = (0, 3212, 3215);

const STAT_COOKING: u8 = 7;
const STAT_SMITHING: u8 = 13;
const STAT_MINING: u8 = crate::ids::STAT_MINING;

/// the items this quest holds across its steps (never banked, never dropped as junk)
pub const KEEP: &[u16] = &[PORTRAIT, SWORD, BLURITE, IRON_BAR, IRON_ORE, PIE, UNCOOKED_PIE, BURNT_PIE, PIE_SHELL, PIE_DISH, PASTRY,
    REDBERRIES, POT_FLOUR, JUG_WATER, JUG_EMPTY, COINS, crate::ids::BRONZE_PICKAXE];

fn held(w: &World, o: u16) -> u32 { w.inv.count(o) }
fn banked(w: &World, o: u16) -> u32 { if w.bank_seen { w.bank.count(o) } else { 0 } }

/// What this bot lacks to take the quest (see the module doc), None when it qualifies.
pub fn missing(w: &World) -> Option<String> {
    let (mining, cooking, smithing) = (w.level(STAT_MINING), w.level(STAT_COOKING), w.level(STAT_SMITHING));
    let mut why = vec![];
    if mining < 10 { why.push(format!("Mining 10 for blurite (have {mining})")); }
    if held(w, PIE) + banked(w, PIE) == 0 && cooking < 10 { why.push(format!("a redberry pie or Cooking 10 (have {cooking})")); }
    // the blurite rocks: web walking keeps a fragile bot (hitpoints < FRAGILE_HP, Caps::of) out of the ice dungeon under
    // Thurgo's cliff (exposed 451 > 330 then: ice giants and warriors)
    if crate::webwalk::graph::Caps::of(w).fragile {
        why.push(format!("Hitpoints {} (the ice dungeon is too dangerous below it)", crate::webwalk::graph::FRAGILE_HP));
    }
    if held(w, IRON_BAR) + banked(w, IRON_BAR) < 2 && (mining < 15 || smithing < 15) {
        why.push(format!("2 iron bars or Mining 15 + Smithing 15 (have {mining}/{smithing})"));
    }
    (!why.is_empty()).then(|| format!("The Knight's Sword needs {}", why.join(", ")))
}

// ---- training toward `missing` (quest::role runs it while nothing else is open; user 2026-11-18: "every steel does
// every quest"). The Steel closes the gaps it can itself: Mining 10 (the blurite rock) and Cooking 10 (the pie). The two
// iron bars come from the fleet's smiths (Smithing 15 is 2,411 xp of bronze per Steel; the fleet's smelt iron at 52).

/// copper/tin, one loc id per set (OpLocAny ops one id; a depleted rock's tile times out and the next think takes the
/// next tile). bots/data/webwalk/locs.json, every set routed with `webwalk route` at Steel stats (hp 35, risk 0): Varrock
/// west's tin, Rimmington's copper and tin, the rocks west of Falador, Al Kharid's copper. Not Varrock south-east (the
/// fleet's Diggers work it, mine_exam_centre) and not (3300,3015) (in the desert: no path)
const ORE_SETS: &[(u16, &[(u8, i32, i32)])] = &[
    (2095, &[(0, 3172, 3366), (0, 3173, 3365), (0, 3173, 3366), (0, 3176, 3369)]),
    (2090, &[(0, 2976, 3247), (0, 2977, 3247), (0, 2978, 3248), (0, 2979, 3248)]),
    (2095, &[(0, 3181, 3375), (0, 3181, 3376), (0, 3181, 3377), (0, 3183, 3376)]),
    (2095, &[(0, 2906, 3360), (0, 2908, 3360), (0, 2908, 3362)]),
    (2090, &[(0, 3296, 3314), (0, 3297, 3315), (0, 3301, 3318)]),
    (2094, &[(0, 2984, 3237), (0, 2986, 3235)]),
];
pub const COPPER_ORE: u16 = 436;
pub const TIN_ORE: u16 = 438;
const COW: u16 = 81;
const RAW_BEEF: u16 = 2132;
const COOKED_MEAT: u16 = 2142;
const BURNT_MEAT: u16 = 2146;
/// Lumbridge's cows (east of the river) for a Steel with Cook's Assistant done (the castle cook-o-matic then takes it),
/// Falador farm's for the rest (to Hetty's Rimmington range)
const AT_COWS_LUM: (u8, i32, i32) = (0, 3256, 3275);
const AT_COWS_FAL: (u8, i32, i32) = (0, 3027, 3307);
/// a trip's worth of beef before the range
const BEEF_LOAD: u32 = 12;

/// The level we train each skill to (the quest's own requirement)
pub const TRAIN_MINING: u8 = 10;
pub const TRAIN_COOKING: u8 = 10;

/// What the Steel trains next toward the quest: (label for the status / log, the step). None: nothing it can train
/// itself (only the iron bars are missing, or nothing is).
pub fn train(w: &World, seed: usize) -> Option<(String, Do)> {
    let (mining, cooking) = (w.level(STAT_MINING), w.level(STAT_COOKING));
    // no pickaxe and Bob is out of them (5 in stock, 20 Steels): Cooking meanwhile, Mining once he has restocked
    let pick = super::prince::pickaxe(w);
    let bob_out = matches!(pick, Some(Do::Buy { npc, .. }) if super::shop_out(npc));
    if mining > 0 && mining < TRAIN_MINING && !bob_out {
        let label = format!("training Mining {mining}/{TRAIN_MINING}");
        // a full pack: drop the ore (power-mining: 66 ores from 1 to 10, no bank trips)
        if w.free_slots() == 0 && (w.has(COPPER_ORE) || w.has(TIN_ORE)) { return Some((label, Do::DropAll { objs: &[COPPER_ORE, TIN_ORE] })); }
        if let Some(d) = pick { return Some((label, d)); }
        let (loc, at) = ORE_SETS[seed % ORE_SETS.len()];
        return Some((label, Do::OpLocAny { loc, op: 1, at, gives: if loc >= 2094 { TIN_ORE } else { COPPER_ORE } }));
    }
    let has_pie = held(w, PIE) + banked(w, PIE) > 0;
    if cooking > 0 && cooking < TRAIN_COOKING && !has_pie {
        let label = format!("training Cooking {cooking}/{TRAIN_COOKING}");
        let cook_done = super::db().and_then(|d| d.quests.get("cook")).and_then(|q| super::qstate(w, q.com)) == Some(super::QState::Done);
        let beef = w.inv.count(RAW_BEEF);
        if beef > 0 && (beef >= BEEF_LOAD || w.free_slots() == 0) {
            let d = if cook_done { Do::UseOnLocAll { loc: COOKOMATIC, at: AT_COOKOMATIC, stand: AT_COOKOMATIC, obj: RAW_BEEF } }
                    else { Do::UseOnLocAll { loc: RANGE, at: AT_RANGE, stand: (0, AT_RANGE.1 - 1, AT_RANGE.2), obj: RAW_BEEF } };
            return Some((label, d));
        }
        // cooked/burnt meat from the last trip, the cows' bones and hides, the mining's leftover ore: dropped (the xp is
        // what we came for; qtrain1 came off the rocks with 20 tin ore and had room for 3 beef). Cooked meat goes only
        // when the pack is full: what's left at Cooking 10 is the ice dungeon's food (quest::survive, squire stage 6)
        const JUNK: &[u16] = &[BURNT_MEAT, 526 /* bones */, 1739 /* cowhide */, COPPER_ORE, TIN_ORE];
        if w.free_slots() < BEEF_LOAD as usize && JUNK.iter().any(|o| w.has(*o)) { return Some((label, Do::DropAll { objs: JUNK })); }
        if w.free_slots() <= 2 && w.has(COOKED_MEAT) { return Some((label, Do::DropAll { objs: &[COOKED_MEAT] })); }
        return Some((label, Do::Kill { npc: COW, at: if cook_done { AT_COWS_LUM } else { AT_COWS_FAL }, drop: RAW_BEEF }));
    }
    // the bars are the fleet's (quest::wants), but banked ones count: look in the bank once before asking
    let bars_short = held(w, IRON_BAR) < 2 && (mining < 15 || w.level(STAT_SMITHING) < 15);
    if bars_short && !w.bank_seen { return Some(("checking the bank for iron bars".into(), Do::Withdraw { obj: IRON_BAR, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR })); }
    None
}

/// The iron bars still to get from the fleet (quest::wants): only once the Steel's own training is done (Mining 10, the
/// pie or Cooking 10, not fragile) and the bank has been seen (banked bars count).
pub fn wants(w: &World) -> Option<(u16, u32)> {
    if train(w, 0).is_some() || !w.bank_seen || crate::webwalk::graph::Caps::of(w).fragile { return None; }
    // (training paused, e.g. no pickaxe in Bob's shop: the bars wait for the Mining)
    if w.level(STAT_MINING) < TRAIN_MINING || (w.level(STAT_COOKING) < TRAIN_COOKING && held(w, PIE) + banked(w, PIE) == 0) { return None; }
    if w.level(STAT_MINING) >= 15 && w.level(STAT_SMITHING) >= 15 { return None; }
    let have = held(w, IRON_BAR) + banked(w, IRON_BAR);
    (have < 2).then(|| (IRON_BAR, 2 - have))
}

/// under Thurgo's cliff (the blurite rocks' dungeon): no food trip from in here (quest::survive pocket)
use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&ICE_DUNGEON];
pub const ICE_DUNGEON: Area = Area::region("squire::in_ice_dungeon", &[(-1, 2984, 3080, 9540, 9600)], &[(0, 2995, 9575)],
    "the ice dungeon's caves");
pub fn in_ice_dungeon(w: &World) -> bool { ICE_DUNGEON.at(w) }

fn talk(npc: u16, at: (u8, i32, i32), choices: &'static [&'static str]) -> Do { Do::Talk { npc, at, choices } }

fn step(stage: usize, w: &World) -> Do {
    match stage {
        // squire_start: life as a squire → "I can make a new sword" → would the dwarves → "Ok, I'll give it a go."
        0 => talk(SQUIRE, AT_SQUIRE, &["And how is life as a squire?", "I can make a new sword if you like", "So would these dwarves make another one?", "Ok, I'll give it a go."]),
        1 => talk(RELDO, AT_RELDO, &["What do you know about the Imcando dwarves?"]),
        2 if !w.has(PIE) => pie(w),
        // thurgo_inquire: with a pie in the bag both menus offer it
        2 => talk(THURGO, AT_THURGO, &["redberry pie"]),
        3 => talk(THURGO, AT_THURGO, &[]),
        4 => talk(SQUIRE, AT_SQUIRE, &[]),
        5 if w.has(PORTRAIT) => talk(THURGO, AT_THURGO, &[]),
        5 => cupboard(w),
        6 if w.has(SWORD) => talk(SQUIRE, AT_SQUIRE, &[]),
        6 if !w.has(BLURITE) => blurite(w),
        6 if held(w, IRON_BAR) < 2 => bars(w),
        6 => talk(THURGO, AT_THURGO, &[]),
        _ => Do::Done,
    }
}

/// The portrait from Sir Vyvin's cupboard.
///
/// The game's check (cupboards.rs2 `search_cupboard` → `~vyvin_distracted`) is `npc_find(coord, sir_vyvin, 1, 0)`: Vyvin
/// within 1 of the *player*. The cupboard is searched from (2984,3335) only (the server walks a search from the tile
/// east of it there), and Vyvin spawns right beside that, at (2983,3335) (m46_52 NPC `2 39 7`). The old step polled
/// with a 5 s wait while he was within 2 of the cupboard: 20 such waits in 300 s are a livelock (Ula Steel, 3 in a row).
/// It also opened with `until: Msg("You open the cupboard")`, which this cupboard never prints (`cupboards_use_message`
/// is only true for the garlic/Alrena ones), so the open always timed out.
/// Vyvin wanders rarely (1/8 a tick a random spot within 5 of his spawn, walked straight at, and most of those are
/// behind the room's walls), and a bot on the search tile blocks his steps east and south-east: qks1 saw him parked
/// beside it for 7 minutes. So: while he's next to the search tile, wait at the room's west side, out of his way, until
/// he isn't; then step on (2 ticks) and open once (the loc change shows it: entering the zone sends its changed locs, so
/// no change seen means shut), and search the open one.
fn cupboard(w: &World) -> Do {
    let (sx, sz) = CUPBOARD_STAND;
    let lvl = AT_CUPBOARD.0;
    if w.npcs.list.iter().any(|n| n.ntype == SIR_VYVIN && (n.x - sx).abs().max((n.z - sz).abs()) <= 1) {
        let (wx, wz) = CUPBOARD_WAIT;
        if w.pos() != Some((wx, wz, lvl)) { return Do::Travel { at: (lvl, wx, wz), r: 0 }; }
        return Do::Wait { done: Done::NpcGone(SIR_VYVIN, sx, sz, 1), timeout: 120 };
    }
    if w.pos() != Some((sx, sz, lvl)) { return Do::Travel { at: (lvl, sx, sz), r: 0 }; }
    match w.loc_changed(AT_CUPBOARD.1, AT_CUPBOARD.2) {
        // the search answers with a mesbox, and the portrait is only added once it's clicked through (cupboards.rs2:
        // `~mesbox(...)` then `inv_add`): `gets: None` waits for the chat and continues it; the next plan sees the portrait
        Some(CUPBOARD_OPEN) => Do::OpLoc { loc: CUPBOARD_OPEN, op: 1, at: AT_CUPBOARD, gets: None },
        _ => Do::OpLocOnce { loc: CUPBOARD_SHUT, op: 1, at: AT_CUPBOARD, timeout: 4 },
    }
}
/// where the cupboard is searched from (the server's own path for an op on it ends here)
const CUPBOARD_STAND: (i32, i32) = (2984, 3335);
/// where to wait while Vyvin stands by the search tile: the room is x 2981..=2983, z 3334..=3339 plus the cupboard nook
/// (2984,3334) (2984,3335) (2985,3335); this is 2 from his spawn and out of his path north
const CUPBOARD_WAIT: (i32, i32) = (2981, 3335);

/// Blurite ore: a pickaxe, then the blurite rocks under Thurgo's cliff.
fn blurite(w: &World) -> Do {
    if let Some(d) = super::prince::pickaxe(w) { return d; }
    Do::OpLocAny { loc: BLURITE_ROCK, op: 1, at: BLURITE_ROCKS, gives: BLURITE }
}

/// Two iron bars: banked ones, else mined at Rimmington and smelted at the Falador furnace (iron fails half the time at
/// Smithing 15, so ore is smelted as it comes: each failure costs one ore).
fn bars(w: &World) -> Do {
    if banked(w, IRON_BAR) > 0 { return Do::Withdraw { obj: IRON_BAR, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
    if w.has(IRON_ORE) && (held(w, IRON_ORE) + held(w, IRON_BAR) >= 2 || w.free_slots() == 0) {
        return Do::UseOnLoc { obj: IRON_ORE, loc: FURNACE, at: AT_FURNACE };
    }
    if let Some(d) = super::prince::pickaxe(w) { return d; }
    Do::OpLocAny { loc: IRON_ROCK, op: 1, at: IRON_ROCKS, gives: IRON_ORE }
}

/// coins for the shop steps: from the bank, if there are any
fn coins(w: &World) -> Option<Do> {
    (held(w, COINS) < 30 && banked(w, COINS) > 0).then_some(Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR })
}

/// A redberry pie: banked, else baked (Cooking 10): pastry dough (Wydin's flour + a jug of water) in a pie dish,
/// redberries (Wydin), cooked on the Rimmington range; a burnt one goes back to an empty dish.
fn pie(w: &World) -> Do {
    if banked(w, PIE) > 0 { return Do::Withdraw { obj: PIE, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
    if w.has(BURNT_PIE) { return Do::OpHeld { obj: BURNT_PIE, at: None, r: 0, done: Done::Lacks(BURNT_PIE) }; }
    if w.has(UNCOOKED_PIE) {
        let cook_done = super::db().and_then(|d| d.quests.get("cook")).and_then(|q| super::qstate(w, q.com)) == Some(super::QState::Done);
        return if cook_done { Do::UseOnLoc { obj: UNCOOKED_PIE, loc: COOKOMATIC, at: AT_COOKOMATIC } }
               else { Do::UseOnLoc { obj: UNCOOKED_PIE, loc: RANGE, at: AT_RANGE } };
    }
    if w.has(PIE_SHELL) {
        if w.has(REDBERRIES) { return Do::UseOnHeld { obj: REDBERRIES, onto: PIE_SHELL, done: Done::Has(UNCOOKED_PIE) }; }
        if let Some(d) = coins(w) { return d; }
        return Do::Buy { npc: super::prince::WYDIN, at: super::prince::AT_WYDIN, obj: REDBERRIES, slot: super::prince::WYDIN_REDBERRIES_SLOT };
    }
    if w.has(PASTRY) {
        if w.has(PIE_DISH) { return Do::UseOnHeld { obj: PASTRY, onto: PIE_DISH, done: Done::Has(PIE_SHELL) }; }
        return Do::Take { obj: PIE_DISH, spots: PIE_DISH_SPOTS };
    }
    if w.has(POT_FLOUR) {
        if w.has(JUG_WATER) { return Do::Combine { obj: POT_FLOUR, onto: JUG_WATER, choices: &["Pastry dough."], gives: PASTRY }; }
        if let Some(d) = coins(w) { return d; }
        return super::prince::water(w);
    }
    if let Some(d) = coins(w) { return d; }
    Do::Buy { npc: super::prince::WYDIN, at: super::prince::AT_WYDIN, obj: POT_FLOUR, slot: super::prince::WYDIN_FLOUR_SLOT }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(items: &[(u16, u32)], stats: &[(u8, u8)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        // xp too: web walking's fragile rule reads the *base* level from xp (World::base_level)
        let xp_for = |l: u8| (0..14_000_000u32).step_by(25).find(|x| crate::world::level_for_xp(*x) >= l).unwrap_or(0);
        for (s, l) in stats { w.stats.insert(*s, (xp_for(*l), *l)); }
        w
    }

    #[test]
    fn steel_stats_wait() {
        // Steels today: Mining 2, Cooking 4, Smithing 1
        let w = with(&[], &[(STAT_MINING, 2), (STAT_COOKING, 4), (STAT_SMITHING, 1)]);
        let why = missing(&w).expect("not ready");
        assert!(why.contains("Mining 10") && why.contains("Cooking 10") && why.contains("iron bars"), "{why}");
        // trained
        let w = with(&[], &[(STAT_MINING, 15), (STAT_COOKING, 10), (STAT_SMITHING, 15), (3, 31)]);
        assert_eq!(missing(&w), None);
        // fragile (hitpoints 10): the ice dungeon is out
        let w = with(&[], &[(STAT_MINING, 15), (STAT_COOKING, 10), (STAT_SMITHING, 15), (3, 10)]);
        assert!(missing(&w).is_some_and(|m| m.contains("Hitpoints")));
        // Mining 10 plus the pie and bars in hand
        let w = with(&[(PIE, 1), (IRON_BAR, 2)], &[(STAT_MINING, 10), (3, 31)]);
        assert_eq!(missing(&w), None);
        assert!(super::super::missing("squire", &with(&[], &[])).is_some());
        assert_eq!(super::super::missing("cook", &with(&[], &[])), None);
    }

    #[test]
    fn steel_trains_toward_the_quest() {
        let _g = super::super::SHOP_OUT_TEST.lock().unwrap_or_else(|e| e.into_inner());
        // Mining first: a pickaxe, then copper/tin (the seed picks the rock set), a full pack drops only the ore
        let mut w = with(&[], &[(STAT_MINING, 2), (STAT_COOKING, 4), (STAT_SMITHING, 1)]);
        let (l, d) = train(&w, 0).expect("trains");
        assert!(l.contains("Mining 2/10"), "{l}");
        assert!(matches!(d, Do::Withdraw { obj: crate::ids::BRONZE_PICKAXE, .. }), "bank unseen: look first {d:?}");
        w.bank_seen = true;
        let (_, d) = train(&w, 0).expect("trains");
        assert!(matches!(d, Do::Buy { obj: crate::ids::BRONZE_PICKAXE, .. }), "{d:?}");
        let w = with(&[(crate::ids::BRONZE_PICKAXE, 1)], &[(STAT_MINING, 2), (STAT_COOKING, 4)]);
        assert!(matches!(train(&w, 1).unwrap().1, Do::OpLocAny { loc: 2090, gives: COPPER_ORE, .. }));
        assert!(matches!(train(&w, 0).unwrap().1, Do::OpLocAny { loc: 2095, gives: TIN_ORE, .. }));
        let mut full = vec![(crate::ids::BRONZE_PICKAXE, 1)];
        full.extend(std::iter::repeat((COPPER_ORE, 1)).take(27));
        let w = with(&full, &[(STAT_MINING, 5), (STAT_COOKING, 4)]);
        assert!(matches!(train(&w, 0).unwrap().1, Do::DropAll { .. }));
        // Mining 10: Cooking next. Cows for beef, a load of it to the range (no Cook's Assistant: Rimmington)
        let w = with(&[], &[(STAT_MINING, 10), (STAT_COOKING, 4)]);
        let (l, d) = train(&w, 0).unwrap();
        assert!(l.contains("Cooking 4/10"), "{l}");
        assert!(matches!(d, Do::Kill { npc: COW, drop: RAW_BEEF, .. }));
        let beef: Vec<(u16, u32)> = std::iter::repeat((RAW_BEEF, 1)).take(BEEF_LOAD as usize).collect();
        let w = with(&beef, &[(STAT_MINING, 10), (STAT_COOKING, 4)]);
        assert!(matches!(train(&w, 0).unwrap().1, Do::UseOnLocAll { loc: RANGE, obj: RAW_BEEF, .. }));
        // a banked pie: no Cooking needed. Both trained: nothing left the Steel can train (the bars come from the fleet)
        let mut w = with(&[(PIE, 1)], &[(STAT_MINING, 10), (STAT_COOKING, 4)]);
        w.bank_seen = true;
        assert!(train(&w, 0).is_none());
        let mut w = with(&[], &[(STAT_MINING, 10), (STAT_COOKING, 10), (3, 35)]);
        assert!(matches!(train(&w, 0).unwrap().1, Do::Withdraw { obj: IRON_BAR, .. }), "an unseen bank is looked in first");
        assert_eq!(wants(&w), None);
        w.bank_seen = true;
        assert!(train(&w, 0).is_none());
        assert_eq!(wants(&w), Some((IRON_BAR, 2)), "the bars come from the fleet");
        w.bank.slots = vec![Some((IRON_BAR, 1))];
        assert_eq!(wants(&w), Some((IRON_BAR, 1)));
        w.inv.slots[0] = Some((IRON_BAR, 1));
        assert_eq!(wants(&w), None);
        assert_eq!(missing(&w), None, "trained, two bars: the quest opens");
    }

    #[test]
    fn squire_steps() {
        assert!(matches!(step(0, &World::default()), Do::Talk { npc: SQUIRE, .. }));
        assert!(matches!(step(1, &World::default()), Do::Talk { npc: RELDO, .. }));
        // no pie: buy flour first (no coins, nothing banked: still the buy)
        assert!(matches!(step(2, &with(&[], &[])), Do::Buy { obj: POT_FLOUR, .. }));
        assert!(matches!(step(2, &with(&[(POT_FLOUR, 1), (JUG_WATER, 1)], &[])), Do::Combine { gives: PASTRY, .. }));
        assert!(matches!(step(2, &with(&[(PASTRY, 1)], &[])), Do::Take { obj: PIE_DISH, .. }));
        assert!(matches!(step(2, &with(&[(PASTRY, 1), (PIE_DISH, 1)], &[])), Do::UseOnHeld { onto: PIE_DISH, .. }));
        assert!(matches!(step(2, &with(&[(PIE_SHELL, 1), (REDBERRIES, 1)], &[])), Do::UseOnHeld { onto: PIE_SHELL, .. }));
        assert!(matches!(step(2, &with(&[(UNCOOKED_PIE, 1)], &[])), Do::UseOnLoc { loc: RANGE, .. }));
        assert!(matches!(step(2, &with(&[(BURNT_PIE, 1)], &[])), Do::OpHeld { obj: BURNT_PIE, .. }));
        assert!(matches!(step(2, &with(&[(PIE, 1)], &[])), Do::Talk { npc: THURGO, .. }));
        assert!(matches!(step(3, &World::default()), Do::Talk { npc: THURGO, .. }));
        assert!(matches!(step(4, &World::default()), Do::Talk { npc: SQUIRE, .. }));
        // the cupboard: to the search tile; Vyvin next to it → wait him off; shut → open; open → search
        assert!(matches!(step(5, &with(&[], &[])), Do::Travel { at: (2, 2984, 3335), r: 0 }));
        let mut w = with(&[], &[]);
        w.me.pos = Some((2984, 3335, 2));
        assert!(matches!(step(5, &w), Do::OpLocOnce { loc: CUPBOARD_SHUT, .. }), "unchanged: the map's shut cupboard");
        w.locs.insert((AT_CUPBOARD.1, AT_CUPBOARD.2), vec![(10, CUPBOARD_OPEN)]);
        assert!(matches!(step(5, &w), Do::OpLoc { loc: CUPBOARD_OPEN, gets: None, .. }), "search: click the mesbox through");
        w.npcs.list.push(rs_proto::npc::Npc { nid: 7, ntype: SIR_VYVIN, x: 2983, z: 3335, anim: 0, anim_n: 0, face: 0 });
        assert!(matches!(step(5, &w), Do::Travel { at: (2, 2981, 3335), r: 0 }), "Vyvin beside the search tile: out of his way");
        w.me.pos = Some((2981, 3335, 2));
        assert!(matches!(step(5, &w), Do::Wait { done: Done::NpcGone(SIR_VYVIN, 2984, 3335, 1), .. }), "and wait for him to leave it");
        assert!(matches!(step(5, &with(&[(PORTRAIT, 1)], &[])), Do::Talk { npc: THURGO, .. }));
        let pick = with(&[(crate::ids::BRONZE_PICKAXE, 1)], &[]);
        assert!(matches!(step(6, &pick), Do::OpLocAny { loc: BLURITE_ROCK, .. }));
        let w = with(&[(crate::ids::BRONZE_PICKAXE, 1), (BLURITE, 1)], &[]);
        assert!(matches!(step(6, &w), Do::OpLocAny { gives: IRON_ORE, .. }));
        let w = with(&[(crate::ids::BRONZE_PICKAXE, 1), (BLURITE, 1), (IRON_ORE, 2)], &[]);
        assert!(matches!(step(6, &w), Do::UseOnLoc { loc: FURNACE, .. }));
        let w = with(&[(BLURITE, 1), (IRON_BAR, 2)], &[]);
        assert!(matches!(step(6, &w), Do::Talk { npc: THURGO, .. }));
        assert!(matches!(step(6, &with(&[(SWORD, 1)], &[])), Do::Talk { npc: SQUIRE, .. }));
        assert_eq!(step(7, &World::default()), Do::Done);
    }

    #[test]
    fn squire_journal_stages() {
        let q = &super::super::db().unwrap().quests["squire"];
        assert_eq!(q.stages.len(), 7);
        assert!(super::super::is_complete(q, 6));
    }
}
