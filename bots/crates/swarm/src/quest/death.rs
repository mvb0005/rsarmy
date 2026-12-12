//! Death Plateau (questlist:death), the prerequisite of Troll Stronghold (backlog item 6: Dunstan's law talisman).
//! Content: server/content/scripts/quests/quest_death/scripts/*.rs2, guide docs/guides/quests/death.md.
//!
//! Two independent progress chains, both server-only, read back from the journal (death_journal.rs2) rather than from
//! quests.json's stage index (its complete branch is index 0 and the two chains share one journal):
//! - the equipment room `%death_equiproom`: Denulth 10 → Eohric 20 → Harold won't talk 30 → Eohric 40 → an Asgarnian ale
//!   for Harold 50 → dice until Harold's purse runs out (his IOU) 55 → read it (the combination) 60 → the five stone
//!   balls on the mechanism 70;
//! - the secret way `~death_get_map`: Saba in his cave 1 → Tenzing 2 (his climbing boots) → Dunstan 3 → Denulth's
//!   certificate 4 → Dunstan 5 (+ an iron bar: the spiked boots) → Tenzing with 10 bread and 10 cooked trout 6/7 (his
//!   map) → the secret path past his back door and the stile 8.
//! Then Denulth takes the map and the combination: complete.
//!
//! Hidden state the bot tracks itself: Harold's purse (bits 9..23 of %death_bits, starts at 100). He writes the IOU only
//! when we win a bet bigger than what he has left, so each bet is his purse + 1 (max 1000), the purse followed from the
//! messages "You give Harold his winnings." (+bet) and "Harold has given you your winnings!" (−bet).
//!
//! Pockets (in web walking since gen 14, the ways in gated by `troll::learn`'s %death_map): Saba's cave (its entrance 2857,3578 and exit are quest teleports), Tenzing's hut (a
//! knock door, a back door that opens outward only once he gave us the map), the yard behind it and the stile, and
//! Harold's room upstairs in the Toad and Chicken (a knock door). The spec walks each transition itself.
use std::collections::HashMap;
use std::sync::LazyLock;
use parking_lot::Mutex;

use super::boxes::Area;
use super::{db, journal_text, Do, Done, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "death", step };

// npcs (npc.pack; spawns: maps NPC)
pub const DENULTH: u16 = 1060;
pub const AT_DENULTH: (u8, i32, i32) = (0, 2896, 3528);
pub const EOHRIC: u16 = 1080;
pub const AT_EOHRIC: (u8, i32, i32) = (1, 2902, 3565);
pub const HAROLD: u16 = 1078;
pub const AT_HAROLD: (u8, i32, i32) = (1, 2905, 3539);
pub const TENZING: u16 = 1071;
pub const AT_TENZING: (u8, i32, i32) = (0, 2820, 3556);
pub const SABA: u16 = 1070;
pub const AT_SABA: (u8, i32, i32) = (0, 2270, 4759);
pub const DUNSTAN: u16 = 1082;
pub const AT_DUNSTAN: (u8, i32, i32) = (0, 2919, 3574);

// objs (obj.pack)
pub const ALE: u16 = 1905;
/// the Toad and Chicken's ale spawn (m45_55 OBJ 0 26 18), beside the barman
pub const AT_ALE: (u8, i32, i32) = (0, 2906, 3538);
pub const BREAD: u16 = 2309;
pub const TROUT: u16 = 333;
pub const RAW_TROUT: u16 = 335;
pub const BURNT_FISH: u16 = 343;
pub const RAW_SALMON: u16 = 331;
pub const FLY_ROD: u16 = 309;
pub const FEATHER: u16 = 314;
pub const IRON_BAR: u16 = 2351;
pub const CLIMBING_BOOTS: u16 = 3105;
pub const SPIKED_BOOTS: u16 = 3107;
pub const COMBINATION: u16 = 3102;
pub const IOU: u16 = 3103;
pub const SECRET_MAP: u16 = 3104;
pub const CERT: u16 = 3114;
pub const BALL_RED: u16 = 3109;
pub const BALL_BLUE: u16 = 3110;
pub const BALL_YELLOW: u16 = 3111;
pub const BALL_PURPLE: u16 = 3112;
pub const BALL_GREEN: u16 = 3113;
const COINS: u16 = crate::ids::COINS;

// locs (loc.pack; tiles: maps LOC)
pub const CAVE_IN: u16 = 3735; // death_hermitcave_entrance 2857,3578 → p_teleport 2269,4752
pub const CAVE_OUT: u16 = 3736; // death_hermitcave_exit 2268,4750 → p_teleport 2858,3577
pub const HAROLD_DOOR: u16 = 3747; // 1,2906,3543 angle 3: the corridor is its tile, the room 2906,3542
pub const HUT_DOOR: u16 = 3745; // 2822,3555 angle 2: inside is its tile, outside 2823,3555
pub const BACK_DOOR: u16 = 3746; // 2820,3557 angle 1: inside is its tile, the yard 2820,3558
pub const STILE: u16 = 3730; // 2817,3562: south 2817,3561 ↔ north 2817,3564 (quest_death.rs2 oploc1,death_fullstyle)
pub const MECH_CORNER: u16 = 3676;
pub const MECH_SIDE: u16 = 3677;

/// (ball, its mechanism tile, the loc there, its ground spawn west of the mechanism: m45_55 OBJ x 13). The order is the
/// combination's (opheld1,death_combination: red N of blue, yellow S of purple, green N of purple, blue W of yellow,
/// purple E of red), checked in quest_death.rs2 death_place_stone.
pub const BALLS: [(u16, (i32, i32), u16, (i32, i32)); 5] = [
    (BALL_BLUE, (2894, 3562), MECH_CORNER, (2893, 3564)),
    (BALL_YELLOW, (2895, 3562), MECH_CORNER, (2893, 3561)),
    (BALL_RED, (2894, 3563), MECH_SIDE, (2893, 3565)),
    (BALL_PURPLE, (2895, 3563), MECH_SIDE, (2893, 3563)),
    (BALL_GREEN, (2895, 3564), MECH_CORNER, (2893, 3562)),
];
const ALL_BALLS: [u16; 5] = [BALL_RED, BALL_BLUE, BALL_YELLOW, BALL_PURPLE, BALL_GREEN];

// bread: the Ardougne baker (bakery stock1 = bread, 10 in stock); trout: fly fished at Lumbridge (fishing.npc
// 0_50_50_freshfish, Lure = op1, Fishing 20) with a rod and feathers from Gerrant, cooked on the castle's range
pub const BAKER: u16 = 571;
pub const AT_BAKER: (u8, i32, i32) = (0, 2669, 3310);
const BAKER_BREAD_SLOT: usize = 0;
const GERRANT_ROD_SLOT: usize = 2; // fishingshop stock3
const GERRANT_FEATHER_SLOT: usize = 6; // fishingshop stock7
pub const LURE_SPOT: u16 = 329;
pub const LURE_TILES: &[(i32, i32)] = &[(3238, 3252)];
pub const RANGE: u16 = 114; // cooksquestrange, Lumbridge castle kitchen
pub const AT_RANGE: (u8, i32, i32) = (0, 3212, 3215);
const STAND_RANGE: (u8, i32, i32) = (0, 3211, 3215);

/// Harold's purse goes up by our lost bets: never bet more than this (the script's max is 1000)
const MAX_BET: u32 = 1000;
/// coins to hold before a bet (a few losses in a row)
const BET_COINS: u32 = 1100;

pub const KEEP: &[u16] = &[ALE, BREAD, TROUT, RAW_TROUT, FLY_ROD, FEATHER, IRON_BAR, super::squire::IRON_ORE, CLIMBING_BOOTS,
    SPIKED_BOOTS, COMBINATION, IOU, SECRET_MAP, CERT, BALL_RED, BALL_BLUE, BALL_YELLOW, BALL_PURPLE, BALL_GREEN, COINS, crate::ids::BRONZE_PICKAXE];

/// this quest's own items that may go to the bank to make room once the spiked boots are made (Tenzing's supplies): the
/// fishing kit and the boots' iron. The spec withdraws each itself when it needs it again (quest::fetched_by_spec), so the
/// bank-first rule never fetches them back into a full pack.
pub const SPARE: &[u16] = &[FLY_ROD, FEATHER, RAW_TROUT, IRON_BAR, super::squire::IRON_ORE];

// ---------- the pockets ----------

/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&HAROLD_ROOM, &HUT, &YARD, &SECRET_WAY, &SABA_CAVE];
pub const HAROLD_ROOM: Area = Area::room("death::in_harold_room", &[(1, 2905, 2905, 3536, 3537), (1, 2905, 2906, 3538, 3541), (1, 2905, 2907, 3542, 3542)], &[(1, 2906, 3542)]);
pub const HUT: Area = Area::room("death::in_hut", &[(0, 2819, 2821, 3554, 3554), (0, 2819, 2822, 3555, 3556), (0, 2820, 2821, 3557, 3557)], &[(0, 2822, 3555), (0, 2820, 3557)]);
/// between the hut's back door and the stile
pub const YARD: Area = Area::room("death::in_yard", &[(0, 2814, 2818, 3552, 3552), (0, 2814, 2817, 3553, 3557), (0, 2814, 2820, 3558, 3561), (0, 2814, 2819, 3562, 3562)], &[(0, 2820, 3558), (0, 2817, 3561)]);
/// fitted from the stile's north side (quest::boxes fit): it also takes in the top of the plateau's climbing rocks
/// (death_climbingrocks_top 2880,3595) and the foot of the troll rocks (2856,3611)
const SECRET_WAY_RECTS: &[super::boxes::Rect] = &[(0, 2816, 2816, 3563, 3563), (0, 2816, 2817, 3564, 3565), (0, 2817, 2817, 3566, 3583),
    (0, 2817, 2819, 3584, 3585), (0, 2817, 2820, 3586, 3588), (0, 2818, 2824, 3589, 3589), (0, 2821, 2826, 3590, 3590), (0, 2823, 2828, 3591, 3591),
    (0, 2824, 2829, 3592, 3592), (0, 2826, 2830, 3593, 3593), (0, 2828, 2831, 3594, 3594), (0, 2830, 2832, 3595, 3595), (0, 2830, 2833, 3596, 3597),
    (0, 2831, 2833, 3598, 3598), (0, 2832, 2834, 3599, 3599), (0, 2833, 2834, 3600, 3600), (0, 2834, 2838, 3601, 3601), (0, 2880, 2881, 3596, 3601),
    (0, 2835, 2840, 3602, 3602), (0, 2878, 2880, 3602, 3602), (0, 2836, 2841, 3603, 3603), (0, 2877, 2880, 3603, 3603), (0, 2839, 2842, 3604, 3604),
    (0, 2876, 2880, 3604, 3604), (0, 2840, 2843, 3605, 3605), (0, 2875, 2879, 3605, 3605), (0, 2841, 2843, 3606, 3606), (0, 2874, 2875, 3606, 3606),
    (0, 2843, 2874, 3607, 3607), (0, 2845, 2873, 3608, 3608), (0, 2846, 2869, 3609, 3609), (0, 2848, 2864, 3610, 3610), (0, 2856, 2857, 3611, 3611)];
/// north of the stile: the secret path up to the troll rocks (2856,3611) and the trigger zone 0_44_56_48_24
pub const SECRET_WAY: Area = Area::region("death::on_secret_way", SECRET_WAY_RECTS, &[(0, 2817, 3564), (0, 2865, 3609)],
    "the path from the stile to the plateau's edge");
pub const SABA_CAVE: Area = Area::region("death::in_saba_cave", &[(0, 2268, 2270, 4752, 4752), (0, 2267, 2271, 4753, 4753), (0, 2268, 2271, 4754, 4755), (0, 2269, 2271, 4756, 4758), (0, 2267, 2271, 4759, 4760)], &[(0, 2269, 4752), (0, 2270, 4758)], "Saba's cave");
pub fn in_harold_room(w: &World) -> bool { HAROLD_ROOM.at(w) }
pub fn in_hut(w: &World) -> bool { HUT.at(w) }
pub fn in_yard(w: &World) -> bool { YARD.at(w) }
pub fn on_secret_way(w: &World) -> bool { SECRET_WAY.at(w) }
pub fn in_saba_cave(w: &World) -> bool { SABA_CAVE.at(w) }
/// no bank or supply trip from here (quest::plan's pocket rule)
pub fn in_pocket(w: &World) -> bool { in_harold_room(w) || in_hut(w) || in_yard(w) || on_secret_way(w) || in_saba_cave(w) }

/// the secret way's trigger zone (zone 0_44_56_48_24: x 2864..2871, z 3608..3615): a tile in it the stile reaches
pub const SCOUT_AT: (u8, i32, i32) = (0, 2865, 3609);

// the transitions (stand tile, then the op, done on the landing tile)
const INTO_CAVE: Do = Do::OpLocLand { loc: CAVE_IN, op: 1, x: 2857, z: 3578, at: (0, 2858, 3577), land: (2269, 4752) };
const OUT_OF_CAVE: Do = Do::OpLocLand { loc: CAVE_OUT, op: 1, x: 2268, z: 4750, at: (0, 2269, 4752), land: (2858, 3577) };
/// knock: Tenzing lets us in once Saba sent us ("I'm not the milkman"), and without knocking from then on
pub const INTO_HUT: Do = Do::OpLocChoose { loc: HUT_DOOR, op: 1, x: 2822, z: 3555, at: (0, 2823, 3555), choices: &[], land: (2822, 3555) };
pub const OUT_OF_HUT: Do = Do::OpLocLand { loc: HUT_DOOR, op: 1, x: 2822, z: 3555, at: (0, 2822, 3555), land: (2823, 3555) };
/// out of the back door only once Tenzing gave us his map (death_sherpa_backdoor); in from the yard always
pub const HUT_TO_YARD: Do = Do::OpLocLand { loc: BACK_DOOR, op: 1, x: 2820, z: 3557, at: (0, 2820, 3557), land: (2820, 3558) };
pub const YARD_TO_HUT: Do = Do::OpLocLand { loc: BACK_DOOR, op: 1, x: 2820, z: 3557, at: (0, 2820, 3558), land: (2820, 3557) };
pub const STILE_NORTH: Do = Do::OpLocLand { loc: STILE, op: 1, x: 2817, z: 3562, at: (0, 2817, 3561), land: (2817, 3564) };
pub const STILE_SOUTH: Do = Do::OpLocLand { loc: STILE, op: 1, x: 2817, z: 3562, at: (0, 2817, 3564), land: (2817, 3561) };
/// knock: Harold says "Come in!" (only from %death_equiproom 20 on)
const INTO_HAROLD: Do = Do::OpLocChoose { loc: HAROLD_DOOR, op: 1, x: 2906, z: 3543, at: (1, 2906, 3543), choices: &[], land: (2906, 3542) };
const OUT_OF_HAROLD: Do = Do::OpLocLand { loc: HAROLD_DOOR, op: 1, x: 2906, z: 3543, at: (1, 2906, 3542), land: (2906, 3543) };

/// Out of this quest's pockets toward the open map: for a Steel left in one on another quest, and for this quest's own
/// steps that lead elsewhere. None outside them.
pub fn leave(w: &World) -> Option<Do> {
    if in_saba_cave(w) { return Some(OUT_OF_CAVE); }
    if in_harold_room(w) { return Some(OUT_OF_HAROLD); }
    if in_hut(w) { return Some(OUT_OF_HUT); }
    if in_yard(w) { return Some(YARD_TO_HUT); }
    if on_secret_way(w) { return Some(STILE_SOUTH); }
    None
}

// ---------- the journal ----------

/// `%death_equiproom` from the journal (death_journal.rs2): 10, 20, 30, 40, 50, 55, 60 or 70
pub fn equip(j: &str) -> u32 {
    if j.contains("i have found the combination to the equipment room") { 70 }
    else if j.contains("it turned out the iou was written on the back") { 60 }
    else if j.contains("i gambled with the guard until he ran out of money") { 55 }
    else if j.contains("i bought the guard a drink and he seemed more helpful") { 50 }
    else if j.contains("eohric says to buy the guard a drink") { 40 }
    else if j.contains("the guard wouldn t talk to me") { 30 }
    else if j.contains("eohric said that the equipment room guard") { 20 }
    else { 10 }
}

/// `~death_get_map` from the journal: 0..=8 (5 covers the spiked boots made or not)
pub fn map(j: &str) -> u32 {
    if j.contains("i have found another way up death plateau for denulth") { 8 }
    else if j.contains("i need to check that the secret way is safe") { 7 }
    else if j.contains("i gave tenzing the ten loaves") { 6 }
    else if j.contains("i have given dunstan the certificate") { 5 }
    else if j.contains("denulth gave me a certificate") { 4 }
    else if j.contains("dunstan will help me if i get his son signed up") { 3 }
    else if j.contains("tenzing will show me a secret way") { 2 }
    else if j.contains("saba says that there is a sherpa") { 1 }
    else { 0 }
}

// ---------- Harold's purse ----------

/// bot (player index) → (Harold's purse as we believe it, message seq read up to)
static PURSE: LazyLock<Mutex<HashMap<u16, (u32, u64)>>> = LazyLock::new(Default::default);

/// The next bet: his purse + 1, so a win empties it (the IOU), at most MAX_BET. The purse follows the dice messages
/// since the last call; a win that paid out (no IOU) means it held more than we thought.
pub fn bet(w: &World) -> u32 {
    let mut m = PURSE.lock();
    let e = m.entry(w.pid.unwrap_or(0)).or_insert((100, 0));
    for (seq, msg) in w.recent.iter() {
        if *seq <= e.1 { continue; }
        // the bet of that round (the purse moved by it)
        let last = e.0.saturating_add(1).min(MAX_BET);
        if msg.contains("You give Harold his winnings.") { e.0 = e.0.saturating_add(last).min(10_000); }
        else if msg.contains("Harold has given you your winnings!") { e.0 = e.0.saturating_sub(last).max(last); }
        e.1 = *seq;
    }
    e.0.saturating_add(1).min(MAX_BET)
}

// ---------- supplies ----------

fn banked(w: &World, o: u16) -> u32 { if w.bank_seen { w.bank.count(o) } else { 0 } }

/// one iron bar: banked, else mined at Rimmington and smelted at Falador (quest::squire's mine and furnace)
fn iron_bar(w: &World) -> Do {
    if banked(w, IRON_BAR) > 0 { return Do::Withdraw { obj: IRON_BAR, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
    if w.has(super::squire::IRON_ORE) { return Do::UseOnLoc { obj: super::squire::IRON_ORE, loc: super::squire::FURNACE, at: super::squire::AT_FURNACE }; }
    if let Some(d) = super::prince::pickaxe(w) { return d; }
    Do::OpLocAny { loc: super::squire::IRON_ROCK, op: 1, at: super::squire::IRON_ROCKS, gives: super::squire::IRON_ORE }
}

/// What Tenzing's step still lacks (quest::needs, for the quest-supply path: crate::questsupply trades the trout and the bread): ten
/// cooked trout and ten loaves, each less what we hold and bank. Only from the spiked boots on (map 5 with them, or 6) and
/// never in a pocket, where `map_step` runs `supplies`. A Steel that fished before the switch and whose raw catch cooks to
/// the rest lacks no trout: `supplies` finishes it on the range.
pub fn needs(w: &World) -> Vec<(u16, u32)> {
    if in_pocket(w) { return vec![]; }
    let j = db().map(|d| journal_text(w, d)).unwrap_or_default();
    needs_at(map(&j), w)
}
fn needs_at(m: u32, w: &World) -> Vec<(u16, u32)> {
    if !(m == 6 || (m == 5 && w.has(SPIKED_BOOTS))) { return vec![]; }
    let (trout, raw) = (w.inv.count(TROUT) + banked(w, TROUT), w.inv.count(RAW_TROUT));
    let bread = w.inv.count(BREAD) + banked(w, BREAD);
    let mut v = vec![];
    if trout < 10 && w.inv.count(TROUT) + raw < 10 { v.push((TROUT, 10 - trout)); }
    if bread < 10 { v.push((BREAD, 10 - bread)); }
    v
}

/// Ten loaves and ten cooked trout (and the spiked boots) for Tenzing: None once all are held. Both come by trade
/// (quest::needs → crate::questsupply) ahead of this step; the fishing and cooking below are the fallback, when no producer
/// serves them in time (the bread: the bread Baker).
fn supplies(w: &World) -> Option<Do> {
    let (bread, trout, raw) = (w.inv.count(BREAD), w.inv.count(TROUT), w.inv.count(RAW_TROUT));
    // leftovers of the fishing: burnt fish and salmon (Fishing 30 lures them too) go overboard
    if w.has(BURNT_FISH) || w.has(RAW_SALMON) { return Some(Do::DropAll { objs: &[BURNT_FISH, RAW_SALMON] }); }
    if trout < 10 {
        // cook what we caught once it covers the rest, or the pack is full
        if raw > 0 && (raw + trout >= 10 || w.free_slots() == 0) {
            return Some(Do::UseOnLocAll { loc: RANGE, at: AT_RANGE, stand: STAND_RANGE, obj: RAW_TROUT });
        }
        if banked(w, TROUT) > 0 { return Some(Do::WithdrawN { obj: TROUT, n: 10, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
        // the rest of the pack is for the catch: bread waits (20 slots in all, Tenzing takes both at once)
        if w.free_slots() < (10 - trout - raw) as usize + 1 && bread > 0 && bread < 10 {
            return Some(Do::MakeRoom { slots: (10 - trout - raw) as usize + 1, also: &[] });
        }
        if !w.has(FLY_ROD) {
            if banked(w, FLY_ROD) > 0 { return Some(Do::Withdraw { obj: FLY_ROD, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
            return Some(Do::BuyN { npc: super::train::GERRANT, at: super::train::AT_GERRANT, obj: FLY_ROD, slot: GERRANT_ROD_SLOT, n: 1 });
        }
        if w.inv.count(FEATHER) < 5 {
            if banked(w, FEATHER) > 0 { return Some(Do::Withdraw { obj: FEATHER, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
            return Some(Do::BuyN { npc: super::train::GERRANT, at: super::train::AT_GERRANT, obj: FEATHER, slot: GERRANT_FEATHER_SLOT, n: 30 });
        }
        return Some(Do::FishSpot { ntype: LURE_SPOT, at: LURE_TILES });
    }
    if bread < 10 {
        // ten loaves need ten slots: the fishing kit and the boots' leftovers go to the bank first (SPARE; Ivo Steel held 14
        // trout, the rod, feathers, a bar and 3 ore, and the baker said "no inventory space": STUCK, 2026-11-26)
        if w.free_slots() < (10 - bread) as usize && SPARE.iter().any(|o| w.has(*o)) {
            return Some(Do::MakeRoom { slots: (10 - bread) as usize, also: SPARE });
        }
        if banked(w, BREAD) > 0 { return Some(Do::WithdrawN { obj: BREAD, n: 10, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
        return Some(Do::BuyN { npc: BAKER, at: AT_BAKER, obj: BREAD, slot: BAKER_BREAD_SLOT, n: 10 });
    }
    None
}

// ---------- the steps ----------

fn talk(npc: u16, at: (u8, i32, i32), choices: &'static [&'static str]) -> Do { Do::Talk { npc, at, choices } }

/// A step on the secret-way chain (`m` = ~death_get_map), from wherever we stand.
fn map_step(m: u32, w: &World) -> Option<Do> {
    // out of Saba's cave once he has talked
    if in_saba_cave(w) {
        return Some(if m == 0 { talk(SABA, AT_SABA, &["Do you know of another way up Death Plateau?"]) } else { OUT_OF_CAVE });
    }
    match m {
        0 => Some(INTO_CAVE),
        // Tenzing: in his hut (knock), "OK, I'll get those for you." (his climbing boots)
        1 => Some(if in_hut(w) { talk(TENZING, AT_TENZING, &["OK, I'll get those for you."]) } else { INTO_HUT }),
        // Dunstan (asks for his son's place in the Imperial Guard), then Denulth (the certificate), then Dunstan again
        2 | 3 | 4 if in_hut(w) => Some(OUT_OF_HUT),
        2 => Some(talk(DUNSTAN, AT_DUNSTAN, &[])),
        3 => Some(talk(DENULTH, AT_DENULTH, &[])),
        // lost the certificate: Denulth has a duplicate (denulth_cert)
        4 if !w.has(CERT) => Some(talk(DENULTH, AT_DENULTH, &[])),
        4 => Some(talk(DUNSTAN, AT_DUNSTAN, &[])),
        5 if !w.has(SPIKED_BOOTS) => {
            // lost Tenzing's boots: he gives another pair at this stage ("I've lost the climbing boots.")
            if !w.has(CLIMBING_BOOTS) { return Some(if in_hut(w) { talk(TENZING, AT_TENZING, &[]) } else { INTO_HUT }); }
            if in_hut(w) { return Some(OUT_OF_HUT); }
            if !w.has(IRON_BAR) { return Some(iron_bar(w)); }
            Some(talk(DUNSTAN, AT_DUNSTAN, &[]))
        }
        5 | 6 => {
            if !in_hut(w) { if let Some(d) = supplies(w) { return Some(d); } }
            Some(if in_hut(w) { talk(TENZING, AT_TENZING, &[]) } else { INTO_HUT })
        }
        // the map in hand: out of the back door, over the stile, up to where the plateau shows
        7 => {
            if !w.has(SECRET_MAP) { return Some(if in_hut(w) { talk(TENZING, AT_TENZING, &[]) } else { INTO_HUT }); }
            if in_hut(w) { return Some(HUT_TO_YARD); }
            if in_yard(w) { return Some(STILE_NORTH); }
            if on_secret_way(w) { return Some(Do::Travel { at: SCOUT_AT, r: 0 }); }
            Some(INTO_HUT)
        }
        _ => None,
    }
}

/// A step on the equipment-room chain (`e` = %death_equiproom); None when it's done (70) and the map chain goes on.
fn equip_step(e: u32, w: &World) -> Option<Do> {
    // Harold's room: everything with him happens in it; leave it for anything else
    let harold = |d: Do| if in_harold_room(w) { d } else { INTO_HAROLD };
    match e {
        10 => Some(talk(EOHRIC, AT_EOHRIC, &["I'm looking for the guard that was on last night."])),
        20 => Some(harold(talk(HAROLD, AT_HAROLD, &["You're the guard that was on duty last night?"]))),
        30 => Some(talk(EOHRIC, AT_EOHRIC, &[])),
        // an Asgarnian ale: the inn's own spawn downstairs (or the barman)
        40 if !w.has(ALE) => Some(if in_harold_room(w) { OUT_OF_HAROLD } else { Do::TakeAt { obj: ALE, at: AT_ALE } }),
        40 => Some(harold(talk(HAROLD, AT_HAROLD, &[]))),
        50 => {
            let b = bet(w);
            if w.inv.count(COINS) < b.max(BET_COINS.min(b * 2)) {
                if in_harold_room(w) { return Some(OUT_OF_HAROLD); }
                return Some(Do::WithdrawN { obj: COINS, n: BET_COINS.max(b + 100), booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR });
            }
            Some(harold(Do::Dice { npc: HAROLD, at: AT_HAROLD, bet: b }))
        }
        // the IOU is the combination (opheld1,death_iou); lost it: Harold writes another (harold_reclaim_iou)
        55 if w.has(IOU) => Some(Do::OpHeldTalk { obj: IOU, gives: COMBINATION }),
        55 | 60 if !w.has(IOU) && !w.has(COMBINATION) => Some(harold(talk(HAROLD, AT_HAROLD, &[]))),
        55 => Some(Do::OpHeldTalk { obj: IOU, gives: COMBINATION }),
        60 if in_harold_room(w) => Some(OUT_OF_HAROLD),
        60 => Some(balls(w)),
        _ => None,
    }
}

/// The five stone balls onto the mechanism, each on its own tile (death_place_stone). A ball someone else left on the
/// wrong tile is picked up; all five placed without the door unlocking (placed before we found the combination, or by
/// another Steel) means one comes off again so that our own placing checks the set.
fn balls(w: &World) -> Do {
    let on = |t: (i32, i32)| -> Option<u16> { w.objs.get(&t).and_then(|s| s.iter().map(|(o, _)| *o).find(|o| ALL_BALLS.contains(o))) };
    for (ball, tile, _, _) in BALLS {
        if let Some(o) = on(tile) { if o != ball { return Do::TakeAt { obj: o, at: (0, tile.0, tile.1) }; } }
    }
    if let Some((ball, tile, loc, _)) = BALLS.iter().find(|(b, t, _, _)| on(*t).is_none() && w.has(*b)) {
        return Do::UseOnLocAt { obj: *ball, loc: *loc, x: tile.0, z: tile.1, at: (0, tile.0, tile.1), r: 1, done: Done::Lacks(*ball) };
    }
    if let Some((ball, _, _, spawn)) = BALLS.iter().find(|(b, t, _, _)| on(*t).is_none() && !w.has(*b)) {
        return Do::TakeAt { obj: *ball, at: (0, spawn.0, spawn.1) };
    }
    // all five on, still locked: the first one off again (re-placed next, which checks the set)
    let (ball, tile, _, _) = BALLS[0];
    Do::TakeAt { obj: ball, at: (0, tile.0, tile.1) }
}

fn step(stage: usize, w: &World) -> Do {
    let j = db().map(|d| journal_text(w, d)).unwrap_or_default();
    // stage 0 here is "not started" (quest::plan: a red quest list entry); stage 1 is the journal's not-started branch
    if stage <= 1 || j.contains("i can start this quest by speaking to denulth") {
        if let Some(d) = leave(w) { return d; }
        return talk(DENULTH, AT_DENULTH, &["Do you have any quests for me?", "No but perhaps I could try and find one?"]);
    }
    let (e, m) = (equip(&j), map(&j));
    // both done: Denulth takes the map and the combination (denulth_has_map); a lost map is redrawn by Tenzing, a lost
    // combination re-written by Harold
    if e >= 70 && m >= 8 {
        if !w.has(COMBINATION) {
            if in_harold_room(w) { return talk(HAROLD, AT_HAROLD, &[]); }
            return leave(w).unwrap_or(INTO_HAROLD);
        }
        if !w.has(SECRET_MAP) {
            if in_hut(w) { return talk(TENZING, AT_TENZING, &[]); }
            if in_yard(w) { return YARD_TO_HUT; }
            return leave(w).unwrap_or(INTO_HUT);
        }
        if let Some(d) = leave(w) { return d; }
        return talk(DENULTH, AT_DENULTH, &[]);
    }
    // in Saba's cave, the hut, the yard or on the secret way: the map chain is what brought us there
    let away = in_saba_cave(w) || in_hut(w) || in_yard(w) || on_secret_way(w);
    if e < 70 && !away {
        if let Some(d) = equip_step(e, w) { return d; }
    }
    if m < 8 {
        if let Some(d) = map_step(m, w) { return d; }
    }
    if let Some(d) = leave(w) { return d; }
    if e < 70 { if let Some(d) = equip_step(e, w) { return d; } }
    Do::Wait { done: Done::Chat, timeout: 5 }
}

/// Only the strongest few Steels do Death Plateau and Troll Stronghold (backlog item 6: the law talisman; Prayer 43 for
/// Protect from Melee against the trolls), the rest keep farming.
/// (+ Mae Steel, 2026-11-26: the second-strongest Steel, a fourth law talisman and the first Steel to reach Tenzing on the
/// quest-supply path: its trout by trade)
pub const PICKED: &[&str] = &["Ivo Steel", "Ned Steel", "Wyn Steel", "Mae Steel"];

#[cfg(test)]
mod tests {
    use super::*;

    fn world(inv: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in inv.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w
    }

    #[test]
    fn journal_reads_both_chains() {
        let n = super::super::norm;
        assert_eq!(equip(&n("Eohric said that the equipment room guard is staying at the local inn")), 20);
        assert_eq!(equip(&n("The equipment room guard is staying at the local inn, the Toad and Chicken. The guard wouldn't talk to me!")), 30);
        assert_eq!(equip(&n("The guard wouldn't talk to me! Eohric says to buy the guard a drink")), 40);
        assert_eq!(equip(&n("I bought the guard a drink and he seemed more helpful. I gambled with the guard until he ran out of money. He wrote me an IOU.")), 55);
        assert_eq!(equip(&n("I have found the combination to the equipment room and unlocked the door.")), 70);
        assert_eq!(map(&n("Saba says that there is a sherpa living nearby")), 1);
        assert_eq!(map(&n("Tenzing will show me a secret way up Death Plateau if I get him some items: Dunstan will help me if I get his son signed up")), 3);
        assert_eq!(map(&n("Dunstan will help me if I get his son signed up. Denulth gave me a certificate to prove")), 4);
        assert_eq!(map(&n("I have given Dunstan the certificate to prove that his son has been signed up")), 5);
        assert_eq!(map(&n("Tenzing has given me a map of the secret way. I need to check that the secret way is safe for the Imperial Guard")), 7);
        assert_eq!(map(&n("I have found another way up Death Plateau for Denulth.")), 8);
    }

    #[test]
    fn harold_bets_his_purse_plus_one() {
        let mut w = world(&[]);
        w.pid = Some(9001);
        assert_eq!(bet(&w), 101);
        w.recent.push_back((5, "You give Harold his winnings.".into()));
        assert_eq!(bet(&w), 202, "lost 101: purse 201");
        for k in 6..9 { w.recent.push_back((k, "You give Harold his winnings.".into())); }
        assert_eq!(bet(&w), 1000, "201 + 202 + 404 + 808: capped");
        w.recent.push_back((9, "Harold has given you your winnings!".into()));
        assert_eq!(bet(&w), 1000, "a win that paid: still at least the bet");
    }

    #[test]
    fn balls_go_on_their_own_tiles() {
        let w = world(&[]);
        assert_eq!(balls(&w), Do::TakeAt { obj: BALL_BLUE, at: (0, 2893, 3564) });
        let w = world(&[(BALL_BLUE, 1)]);
        assert!(matches!(balls(&w), Do::UseOnLocAt { obj: BALL_BLUE, loc: MECH_CORNER, x: 2894, z: 3562, .. }));
        let mut w = world(&[]);
        w.objs.insert((2894, 3562), vec![(BALL_RED, 1)]);
        assert_eq!(balls(&w), Do::TakeAt { obj: BALL_RED, at: (0, 2894, 3562) }, "a wrong ball comes off");
    }

    #[test]
    fn supplies_fish_cook_then_bread() {
        let w = world(&[(FLY_ROD, 1), (FEATHER, 50)]);
        assert!(matches!(supplies(&w), Some(Do::FishSpot { ntype: LURE_SPOT, .. })));
        let w = world(&[(FLY_ROD, 1), (FEATHER, 50), (RAW_TROUT, 10)]);
        assert!(matches!(supplies(&w), Some(Do::UseOnLocAll { obj: RAW_TROUT, .. })));
        let w = world(&[(TROUT, 10)]);
        assert!(matches!(supplies(&w), Some(Do::BuyN { npc: BAKER, obj: BREAD, n: 10, .. })));
        let w = world(&[(TROUT, 10), (BREAD, 10)]);
        assert_eq!(supplies(&w), None);
        let w = world(&[(TROUT, 3), (BURNT_FISH, 1)]);
        assert!(matches!(supplies(&w), Some(Do::DropAll { .. })));
        let w = world(&[]);
        assert!(matches!(supplies(&w), Some(Do::BuyN { obj: FLY_ROD, .. })));
    }

    #[test]
    fn map_chain_walks_its_pockets() {
        let mut w = world(&[]);
        assert_eq!(map_step(0, &w), Some(INTO_CAVE));
        w.me.pos = Some((2269, 4752, 0));
        assert!(matches!(map_step(0, &w), Some(Do::Talk { npc: SABA, .. })));
        assert_eq!(map_step(1, &w), Some(OUT_OF_CAVE));
        w.me.pos = Some((2900, 3540, 0));
        assert_eq!(map_step(1, &w), Some(INTO_HUT));
        w.me.pos = Some((2821, 3556, 0));
        assert!(matches!(map_step(1, &w), Some(Do::Talk { npc: TENZING, .. })));
        assert_eq!(map_step(2, &w), Some(OUT_OF_HUT));
        let mut w = world(&[(SECRET_MAP, 1)]);
        w.me.pos = Some((2821, 3556, 0));
        assert_eq!(map_step(7, &w), Some(HUT_TO_YARD));
        w.me.pos = Some((2818, 3560, 0));
        assert_eq!(map_step(7, &w), Some(STILE_NORTH));
        w.me.pos = Some((2817, 3570, 0));
        assert_eq!(map_step(7, &w), Some(Do::Travel { at: SCOUT_AT, r: 0 }));
        assert_eq!(leave(&w), Some(STILE_SOUTH));
        // spiked boots made: supplies, then Tenzing
        let mut w = world(&[(SPIKED_BOOTS, 1)]);
        w.me.pos = Some((2900, 3540, 0));
        assert!(matches!(map_step(5, &w), Some(Do::BuyN { obj: FLY_ROD, .. })));
        let mut w = world(&[(CLIMBING_BOOTS, 1)]);
        w.me.pos = Some((2900, 3540, 0));
        assert!(matches!(map_step(5, &w), Some(Do::OpLocAny { .. }) | Some(Do::Withdraw { .. }) | Some(Do::Buy { .. })), "{:?}", map_step(5, &w));
    }

    #[test]
    fn equip_chain() {
        let mut w = world(&[]);
        w.me.pos = Some((2900, 3540, 0));
        assert!(matches!(equip_step(10, &w), Some(Do::Talk { npc: EOHRIC, .. })));
        assert_eq!(equip_step(20, &w), Some(INTO_HAROLD));
        assert!(matches!(equip_step(40, &w), Some(Do::TakeAt { obj: ALE, .. })));
        w.me.pos = Some((2905, 3540, 1));
        assert!(matches!(equip_step(20, &w), Some(Do::Talk { npc: HAROLD, .. })));
        assert_eq!(equip_step(40, &w), Some(OUT_OF_HAROLD), "no ale: out for one");
        let mut w = world(&[(COINS, 2000)]);
        w.me.pos = Some((2905, 3540, 1)); w.pid = Some(9002);
        assert!(matches!(equip_step(50, &w), Some(Do::Dice { npc: HAROLD, bet: 101, .. })));
        let w = world(&[(IOU, 1)]);
        assert_eq!(equip_step(55, &w), Some(Do::OpHeldTalk { obj: IOU, gives: COMBINATION }));
    }

    #[test]
    fn needs_declare_tenzings_trout_and_bread_from_the_spiked_boots_on() {
        // before the boots: nothing yet
        assert_eq!(needs_at(4, &world(&[])), vec![]);
        assert_eq!(needs_at(5, &world(&[(CLIMBING_BOOTS, 1)])), vec![], "boots not made yet");
        // a fresh Steel with the boots: both, all ten
        assert_eq!(needs_at(5, &world(&[(SPIKED_BOOTS, 1)])), vec![(TROUT, 10), (BREAD, 10)]);
        assert_eq!(needs_at(6, &world(&[])), vec![(TROUT, 10), (BREAD, 10)]);
        // Ivo Steel, live 2026-11-26: 14 cooked trout, the rod and feathers, on his way to the baker: only the bread
        let ivo: Vec<(u16, u32)> = [(FEATHER, 54_667), (SPIKED_BOOTS, 1), (COINS, 8205), (IRON_BAR, 1), (COMBINATION, 1), (FLY_ROD, 1)].into_iter()
            .chain(std::iter::repeat_n((TROUT, 1), 14)).collect();
        assert_eq!(needs_at(5, &world(&ivo)), vec![(BREAD, 10)]);
        // part cooked: the rest by trade; banked trout count (the spec withdraws them)
        let mut w = world(&[(SPIKED_BOOTS, 1), (TROUT, 1), (TROUT, 1), (TROUT, 1), (TROUT, 1), (BREAD, 1)]);
        assert_eq!(needs_at(5, &w), vec![(TROUT, 6), (BREAD, 9)]);
        w.bank_seen = true; w.bank.slots = vec![Some((TROUT, 6)), Some((BREAD, 9))];
        assert_eq!(needs_at(5, &w), vec![]);
        // mid-fishing before the switch: a raw catch that cooks to ten is finished on the old path
        let mid: Vec<(u16, u32)> = [(SPIKED_BOOTS, 1)].into_iter().chain(std::iter::repeat_n((TROUT, 1), 4)).chain(std::iter::repeat_n((RAW_TROUT, 1), 6)).collect();
        assert_eq!(needs_at(5, &world(&mid)), vec![(BREAD, 10)]);
        let few: Vec<(u16, u32)> = [(SPIKED_BOOTS, 1)].into_iter().chain(std::iter::repeat_n((TROUT, 1), 4)).chain(std::iter::repeat_n((RAW_TROUT, 1), 3)).collect();
        assert_eq!(needs_at(5, &world(&few)), vec![(TROUT, 6), (BREAD, 10)], "too few raw: the rest by trade");
        // in a pocket (Tenzing's hut): nothing from here
        let mut w = world(&[(SPIKED_BOOTS, 1)]);
        w.me.pos = Some((2820, 3555, 0));
        assert_eq!(needs(&w), vec![]);
    }

    #[test]
    fn bread_makes_room_from_the_fishing_kit_first() {
        // Ivo Steel's pack at the baker (live, 2026-11-26): 23 slots, 5 free, 10 loaves to buy
        let ivo: Vec<(u16, u32)> = [(FEATHER, 54_667), (SPIKED_BOOTS, 1), (COINS, 8205), (IRON_BAR, 1), (super::super::squire::IRON_ORE, 1),
            (super::super::squire::IRON_ORE, 1), (super::super::squire::IRON_ORE, 1), (COMBINATION, 1), (FLY_ROD, 1)].into_iter()
            .chain(std::iter::repeat_n((TROUT, 1), 14)).collect();
        let mut w = world(&ivo);
        w.me.pos = Some((2669, 3312, 0));
        assert_eq!(supplies(&w), Some(Do::MakeRoom { slots: 10, also: SPARE }));
        // room made (the kit banked): the baker
        let mut w = world(&[(SPIKED_BOOTS, 1), (COINS, 8205), (COMBINATION, 1)].into_iter().chain(std::iter::repeat_n((TROUT, 1), 14)).collect::<Vec<_>>());
        w.me.pos = Some((2669, 3312, 0));
        assert!(matches!(supplies(&w), Some(Do::BuyN { obj: BREAD, .. })), "{:?}", supplies(&w));
        // the bank-first rule leaves the spare kit in the bank (the spec fetches it itself)
        assert!(SPARE.iter().all(|o| super::super::fetched_by_spec("death").contains(o)));
    }

    #[test]
    fn keeps_the_pickaxe_for_the_iron_rock() {
        // Mae Steel looped at the Edgeville bank: bank-first deposited the pickaxe the iron-mining step withdrew (2026-12-11)
        assert!(KEEP.contains(&crate::ids::BRONZE_PICKAXE));
        assert!(super::super::keep_items("death").contains(&crate::ids::BRONZE_PICKAXE));
    }
}
