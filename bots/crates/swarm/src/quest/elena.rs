//! Plague City (questlist:elena). Content: scripts/quests/quest_elena/scripts/*.rs2, areas/area_ardougne_west/scripts/
//! {clerk,doors,manhole}.rs2, areas/area_seers/scripts/mcgrubors_wood.rs2, skill_cooking/.../cakes.rs2 (the cure).
//!
//! Flow: Edmond (East Ardougne) → dwellberries from McGrubor's Wood (through the loose railing) → Alrena makes the gas
//! mask → Edmond again → 4 buckets of water on the mud patch in his garden → dig through with a spade (into the sewer) →
//! a rope on the sewer pipe's grill → Edmond (in the sewer) pulls it off → through the pipe, mask worn, into West
//! Ardougne → Jethick sees Elena's picture (from Edmond's house) and lends a book → the book opens the Rehnisons' door →
//! Ted or Martha → Milli upstairs → the plague house door (the mourner explains clearance) → the clerk, then Bravek
//! (hangover: the recipe) → the hangover cure (chocolate dust in a bucket of milk, then snape grass) → Bravek's warrant →
//! the plague house: the key in the barrel, the stairs down, the gate, Elena → back through the manhole, the sewer and the
//! mud pile → Edmond (complete).
//!
//! None of the quest's own ways in and out (the dig, the mud pile, the sewer pipe, the manhole, the railing, the
//! Rehnisons', Bravek's and the plague house's doors) is in web walking's transport graph (quest-gated scripts), so the
//! spec walks them itself: where the bot stands picks the next door.
use super::{Do, Link, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "elena", step };

// npcs (pack/npc.pack) and their map spawns (maps/*.jm2 NPC)
pub const EDMOND: u16 = 714;
pub const AT_EDMOND: (u8, i32, i32) = (0, 2568, 3334);
/// the same Edmond, down in the sewer after the dig ("Edmond follows you down the hole")
pub const AT_EDMOND_SEWER: (u8, i32, i32) = (0, 2535, 9719);
pub const ALRENA: u16 = 710;
pub const AT_ALRENA: (u8, i32, i32) = (0, 2573, 3333);
pub const JETHICK: u16 = 725;
pub const AT_JETHICK: (u8, i32, i32) = (0, 2540, 3305);
pub const MARTHA: u16 = 722;
pub const AT_MARTHA: (u8, i32, i32) = (0, 2531, 3333);
pub const MILLI: u16 = 724;
pub const AT_MILLI: (u8, i32, i32) = (1, 2531, 3330);
pub const CLERK: u16 = 713;
pub const AT_CLERK: (u8, i32, i32) = (0, 2528, 3317);
pub const BRAVEK: u16 = 711;
pub const AT_BRAVEK: (u8, i32, i32) = (0, 2536, 3314);
pub const ELENA: u16 = 715;
pub const AT_ELENA: (u8, i32, i32) = (0, 2541, 9672);
/// Jatix's herblore shop, Taverley (taverly.inv herbloreshop: stock2 pestle_and_mortar → slot 1)
pub const JATIX: u16 = 587;
pub const AT_JATIX: (u8, i32, i32) = (0, 2899, 3427);
const JATIX_PESTLE_SLOT: usize = 1;
/// Wydin's food store, Port Sarim (port_sarim.inv wydinstore: stock8 chocolate_bar → slot 7)
const WYDIN_CHOCOLATE_SLOT: usize = 7;

// objs (pack/obj.pack)
pub const DWELLBERRIES: u16 = 2126;
pub const GASMASK: u16 = 1506;
pub const PICTURE: u16 = 1510;
pub const BOOK: u16 = 1509;
pub const NOTE: u16 = 1508;
pub const CURE: u16 = 1504;
pub const WARRANT: u16 = 1503;
pub const KEY: u16 = 1507;
pub const CHOC_MILK: u16 = 1977;
pub const CHOC_DUST: u16 = 1975;
pub const CHOC_BAR: u16 = 1973;
pub const SNAPE: u16 = 231;
pub const MILK: u16 = 1927;
pub const BUCKET_WATER: u16 = 1929;
pub const BUCKET: u16 = 1925;
pub const SPADE: u16 = 952;
pub const ROPE: u16 = 954;
pub const PESTLE: u16 = 233;
pub const COINS: u16 = crate::ids::COINS;
pub const COW: u16 = 81;

// locs (pack/loc.pack) at their map tiles
pub const MUD_PATCH: u16 = 2531; // plaguemudpatch1, 2566,3331 (and 2566,3333; plaguemudpatch2 between)
pub const AT_MUD: (i32, i32) = (2566, 3331);
pub const MUD_PILE: u16 = 2533; // plaguemudpile in the sewer, 2561,9738
pub const SEWER_PIPE: u16 = 2541; // plaguesewerpipe, 2530,9701
pub const MANHOLE_CLOSED: u16 = 2543; // West Ardougne, 2529,3303
pub const MANHOLE_OPEN: u16 = 2544;
pub const AT_MANHOLE: (i32, i32) = (2529, 3303);
pub const RAILING: u16 = 51; // mcgruborlooserailing, 2662,3500 (west wall of the tile: outside 2661, inside 2662)
pub const REHNISON_DOOR: u16 = 2537; // 2531,3328, north wall of the tile: outside 2531,3328, inside 2531,3329
pub const BRAVEK_DOOR: u16 = 2528; // 2530,3314, west wall: outside 2529,3314, inside 2530,3314
pub const PLAGUE_DOOR: u16 = 2535; // loc_2535, 2533,3272, south wall: outside 2533,3272, inside 2533,3271
pub const BARREL: u16 = 2530; // plaguekeybarrel, 2534,3268
pub const GATE: u16 = 2526; // elenagateshut, 2539,9672, east wall: outside 2539,9672, inside 2540,9672
pub const CUPBOARD_SHUT: u16 = 2524; // alrenascupboardshut, 2574,3334 (Alrena's spare mask)
pub const CUPBOARD_OPEN: u16 = 2525;
pub const SINK: u16 = 874; // sink2, 2617,3325: the nearest water outside West Ardougne
pub const AT_SINK: (i32, i32) = (2617, 3325);

/// where the scripts teleport us (quest_elena.constant, coords decoded)
const SEWER_LANDING: (i32, i32) = (2562, 9737); // the dig: ^quest_elena_sewer_mud_pile_coord 0_40_152_2_9
const GARDEN_LANDING: (i32, i32) = (2566, 3331); // the mud pile: ^quest_elena_garden_coord 0_40_52_6_3
const WEST_LANDING: (i32, i32) = (2529, 3304); // the pipe: ^quest_elena_west_ardy_manhole_tele_coord 0_39_51_33_40
const PIPE_LANDING: (i32, i32) = (2530, 9703); // the manhole: ^quest_elena_sewer_sewerpipe_coord 0_39_151_34_39

/// ground spawns (maps/*.jm2 OBJ)
const BERRY_SPOTS: &[(i32, i32)] = &[(2664, 3476), (2667, 3494), (2645, 3498), (2633, 3496), (2638, 3479)];
const AT_PICTURE: (u8, i32, i32) = (0, 2576, 3334); // in Edmond's house
const AT_SPADE: (u8, i32, i32) = (0, 2574, 3331); // in his garden
const AT_BUCKET: (u8, i32, i32) = (0, 2616, 3255);
const SNAPE_SPOTS: &[(i32, i32)] = &[(2906, 3297), (2907, 3295), (2917, 3274)];
const AT_COWS: (u8, i32, i32) = (0, 2660, 3344); // north-east of East Ardougne

/// What the bank-first rule keeps: the quest's items, the cure's ingredients, coins
pub const KEEP: &[u16] = &[COINS, DWELLBERRIES, GASMASK, PICTURE, BOOK, NOTE, CURE, WARRANT, KEY, CHOC_MILK, CHOC_DUST, CHOC_BAR,
    SNAPE, MILK, BUCKET_WATER, BUCKET, SPADE, ROPE, PESTLE];

use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&WOOD, &SEWER, &CELLAR, &CELL, &PLAGUE_HOUSE, &BRAVEK_ROOM, &REHNISONS, &WEST];
/// McGrubor's Wood, inside its fence (the railing's outside tile 2661,3500 is a notch of the fence: not inside)
/// The wood's tiles inside its fence (quest::boxes `fit`, 2026-11-22: 829 tiles, as web walking searches from inside). The
/// old box (x 2628..2672, z 3466..3505) took in the house pocket north-east of it (x 2652..2661 z 3489..3505, open to
/// the north) and the strip outside its east fence (x 2669..2672 z 3466..3478), and cut off its rim (x 2624..2627, to
/// x 2676, z 3506..3507)
pub const WOOD: Area = Area::region("elena::in_wood", &[
    (0, 2662, 2662, 3468, 3468), (0, 2641, 2645, 3469, 3469), (0, 2660, 2663, 3469, 3469),
    (0, 2640, 2664, 3470, 3470), (0, 2639, 2665, 3471, 3471), (0, 2624, 2667, 3472, 3472),
    (0, 2624, 2665, 3473, 3474), (0, 2624, 2667, 3475, 3475), (0, 2627, 2670, 3476, 3478),
    (0, 2629, 2669, 3479, 3480), (0, 2628, 2669, 3481, 3482), (0, 2624, 2670, 3483, 3483),
    (0, 2628, 2670, 3484, 3484), (0, 2628, 2671, 3485, 3485), (0, 2626, 2671, 3486, 3486),
    (0, 2626, 2673, 3487, 3487), (0, 2627, 2676, 3488, 3488), (0, 2628, 2655, 3489, 3489),
    (0, 2660, 2675, 3489, 3489), (0, 2629, 2654, 3490, 3490), (0, 2661, 2675, 3490, 3490),
    (0, 2629, 2653, 3491, 3491), (0, 2664, 2675, 3491, 3491), (0, 2630, 2653, 3492, 3492),
    (0, 2631, 2653, 3493, 3494), (0, 2666, 2675, 3492, 3494), (0, 2635, 2653, 3495, 3495),
    (0, 2671, 2675, 3495, 3495), (0, 2634, 2653, 3496, 3496), (0, 2668, 2673, 3496, 3496),
    (0, 2632, 2653, 3497, 3497), (0, 2662, 2672, 3497, 3497), (0, 2630, 2653, 3498, 3498),
    (0, 2629, 2653, 3499, 3499), (0, 2662, 2671, 3498, 3499), (0, 2662, 2673, 3500, 3500),
    (0, 2629, 2651, 3500, 3501), (0, 2662, 2671, 3501, 3501), (0, 2663, 2671, 3502, 3502),
    (0, 2628, 2647, 3502, 3503), (0, 2666, 2675, 3503, 3503), (0, 2665, 2675, 3504, 3504),
    (0, 2629, 2647, 3504, 3505), (0, 2665, 2674, 3505, 3505), (0, 2630, 2645, 3506, 3506),
    (0, 2666, 2673, 3506, 3506), (0, 2638, 2645, 3507, 3507), (0, 2671, 2672, 3507, 3507),
], &[(0, 2644, 3484)], "the wood and the huts inside its fence");
pub fn in_wood(w: &World) -> bool { WOOD.at(w) }
/// the Ardougne sewer under Edmond's garden (the dig lands at 2562,9737; the pipe is at 2530,9701)
pub const SEWER: Area = Area::region("elena::in_sewer", &[(0, 2510, 2575, 9690, 9750)], &[(0, SEWER_LANDING.0, SEWER_LANDING.1), (0, PIPE_LANDING.0, PIPE_LANDING.1)],
    "the sewer's passages, split by its gates and grills")
    // x 2572..2575 z 9741..9750 is another passage, open to the east (quest::boxes, 2026-11-22)
    .minus(&[(0, 2572, 2575, 9741, 9750)]);
pub fn in_sewer(w: &World) -> bool { SEWER.at(w) }
/// the plague house's cellar (the stairs land at 2537,9670); the cell beyond the gate is x >= 2540
pub const CELLAR: Area = Area::region("elena::in_cellar", &[(0, 2528, 2546, 9662, 9680)], &[(0, 2537, 9670), (0, AT_ELENA.1, AT_ELENA.2)],
    "the cellar and Elena's cell past its gate (in_cell)");
pub fn in_cellar(w: &World) -> bool { CELLAR.at(w) }
pub const CELL: Area = Area::room("elena::in_cell", &[(0, 2540, 2546, 9662, 9680)], &[(0, AT_ELENA.1, AT_ELENA.2)]);
pub fn in_cell(w: &World) -> bool { CELL.at(w) }
/// the plague house's ground floor (barrel 2534,3268, stairs 2536,3268; its door at 2533,3272)
/// (quest::boxes, 2026-11-22: the house is x 2532..2541 z 3268..3271 and 2540..2541,3272; the old box x 2532..2539 z 3264..
/// took in the alley south of its wall, z 3266..3267, and missed its east end)
pub const PLAGUE_HOUSE: Area = Area::room("elena::in_plague_house", &[(0, 2532, 2541, 3268, 3271), (0, 2540, 2541, 3272, 3272)], &[(0, 2533, 3271)]);
pub fn in_plague_house(w: &World) -> bool { PLAGUE_HOUSE.at(w) }
/// Bravek's office behind the clerk (its door at 2530,3314): x 2530..2539, z 3312..3316, its walkable tiles from the
/// webwalk graph. The old box (z 3309..3319) took in the building south of it (2530,3311, door 2548 at 2526,3311):
/// Rex Steel looped "op1 loc 2528 … timed out at 2530,3311" ("I can't reach that!") on biohazard (2026-11-21)
pub const BRAVEK_ROOM: Area = Area::room("elena::in_bravek_room", &[(0, 2530, 2539, 3312, 3316)], &[(0, AT_BRAVEK.1, AT_BRAVEK.2)]);
pub fn in_bravek_room(w: &World) -> bool { BRAVEK_ROOM.at(w) }
/// the Rehnisons' timber house (both floors; its door at 2531,3328). The ground floor is its walkable tiles from the
/// webwalk graph (reached from 2531,3329, not from the street): x 2530..2533 z 3329..3330 and x 2527..2533 z 3331..3333.
/// The old box (x 2525..2535, z 3329..3336) took in the street east and west of it, where biohazard's rotten apples lie
/// (2535,3333): Bo, Kit, Ned, Tam Steel planned the door from inside and failed "no path … to 0,2531,3329" (2026-11-22)
pub const REHNISONS: Area = Area::room("elena::in_rehnisons",
    &[(0, 2530, 2533, 3329, 3330), (0, 2527, 2533, 3331, 3333), (1, 2525, 2535, 3329, 3336)],
    &[(0, 2531, 3329), (0, AT_MARTHA.1, AT_MARTHA.2), (1, AT_MILLI.1, AT_MILLI.2)]);
pub fn in_rehnisons(w: &World) -> bool { REHNISONS.at(w) }
/// West Ardougne inside the wall (the city east of x 2557 is East Ardougne)
/// Inside the wall only (quest::boxes, 2026-11-22): the old box (x 2440..2557, z 3256..3345) took in the fields outside
/// the north-west wall (x <= 2461, z >= 3323), the south-west corner outside it (x <= 2460 z <= 3304, x <= 2508 z <= 3280)
/// and the strip under the south wall (z <= 3265), where a Steel walking past was "in West Ardougne" and sent to the
/// manhole from outside. The city reaches x 2435 at z 3307..3322.
pub const WEST: Area = Area::region("elena::in_west",
    &[(0, 2464, 2557, 3323, 3334), (0, 2430, 2557, 3307, 3322), (0, 2461, 2557, 3281, 3306), (0, 2511, 2557, 3266, 3280), (1, 2525, 2535, 3329, 3336)],
    &[(0, WEST_LANDING.0, WEST_LANDING.1)], "the city inside its wall, every house in it");
pub fn in_west(w: &World) -> bool { WEST.at(w) }
/// anywhere the bot can only leave by the quest's own ways out (web walking has none of them)
pub fn in_pocket(w: &World) -> bool { in_wood(w) || in_sewer(w) || in_cellar(w) || in_west(w) }

fn worn(w: &World, o: u16) -> bool { w.worn.count(o) > 0 }
fn has(w: &World, o: u16) -> bool { w.has(o) || worn(w, o) }
/// held, or (an unseen bank is looked in first) banked: the withdraw
fn fetch(w: &World, o: u16) -> Option<Do> {
    if has(w, o) { return None; }
    if !w.bank_seen || w.bank.count(o) > 0 { return Some(Do::Withdraw { obj: o, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
    None
}

/// Ned's rope price (area_draynor/ned.rs2 ned_rope: `inv_total(inv, coins) < 15` → mesbox "You don't have enough coins
/// to buy any rope!" and the dialogue ends with no rope)
const ROPE_COINS: u32 = 15;

/// A rope for the grill: the bank's, else Ned's for 15 coins, coins first. Zed Steel talked to Ned 20 times with 0
/// coins (livelock at stage 5, 2026-11-20). Withdraw coins plans the treasury (Plan::NeedCoins) once the bank has none.
fn rope(w: &World) -> Do {
    if let Some(d) = fetch(w, ROPE) { return d; }
    if w.inv.count(COINS) < ROPE_COINS { return Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
    Do::Talk { npc: super::prince::NED, at: super::prince::AT_NED, choices: &["Yes, I would like some rope.", "Okay, please sell me some rope."] }
}

/// One step out of the pockets towards East Ardougne (None: already out). Order: the innermost first.
pub fn leave(w: &World) -> Option<Do> {
    if in_cell(w) { return Some(Do::OpLocLand { loc: GATE, op: 1, x: 2539, z: 9672, at: (0, 2540, 9672), land: (2539, 9672) }); }
    // the stairs up are in web walking (plaguehousestairsup)
    if in_cellar(w) { return Some(Do::Travel { at: (0, 2535, 3269), r: 1 }); }
    if in_plague_house(w) { return Some(Do::OpLocLand { loc: PLAGUE_DOOR, op: 1, x: 2533, z: 3272, at: (0, 2533, 3271), land: (2533, 3272) }); }
    if in_bravek_room(w) { return Some(Do::OpLocLand { loc: BRAVEK_DOOR, op: 1, x: 2530, z: 3314, at: (0, 2530, 3314), land: (2529, 3314) }); }
    if in_rehnisons(w) {
        if w.pos().is_some_and(|p| p.2 == 1) { return Some(Do::Travel { at: (0, 2528, 3331), r: 1 }); }
        return Some(Do::OpLocLand { loc: REHNISON_DOOR, op: 1, x: 2531, z: 3328, at: (0, 2531, 3329), land: (2531, 3328) });
    }
    if in_west(w) {
        // the manhole: open it (it shuts again after 500 ticks), then climb down
        if w.loc_changed(AT_MANHOLE.0, AT_MANHOLE.1) == Some(MANHOLE_OPEN) {
            return Some(Do::OpLocLand { loc: MANHOLE_OPEN, op: 1, x: AT_MANHOLE.0, z: AT_MANHOLE.1, at: (0, AT_MANHOLE.0, AT_MANHOLE.1 + 1), land: PIPE_LANDING });
        }
        return Some(Do::OpLocOnce { loc: MANHOLE_CLOSED, op: 1, at: (0, AT_MANHOLE.0, AT_MANHOLE.1), timeout: 4 });
    }
    if in_sewer(w) { return Some(Do::OpLocLand { loc: MUD_PILE, op: 1, x: 2561, z: 9738, at: (0, 2562, 9737), land: GARDEN_LANDING }); }
    if in_wood(w) { return Some(Do::OpLocLand { loc: RAILING, op: 1, x: 2662, z: 3500, at: (0, 2662, 3500), land: (2661, 3500) }); }
    None
}

/// Into the sewer from the east: a spade on the soft mud patch (varp >= mud_patch4)
fn dig(w: &World) -> Do {
    if let Some(d) = spade(w) { return d; }
    Do::UseOnLocAt { obj: SPADE, loc: MUD_PATCH, x: AT_MUD.0, z: AT_MUD.1, at: (0, AT_MUD.0, AT_MUD.1 - 1), r: 1, done: super::Done::Near(SEWER_LANDING.0, SEWER_LANDING.1, 4) }
}
fn spade(w: &World) -> Option<Do> {
    if has(w, SPADE) { return None; }
    if let Some(d) = fetch(w, SPADE) { return Some(d); }
    Some(Do::TakeAt { obj: SPADE, at: AT_SPADE })
}

/// Into West Ardougne (pipe opened): the mask on, then dig into the sewer and squeeze through the pipe
fn enter_west(w: &World) -> Do {
    if !worn(w, GASMASK) {
        if w.has(GASMASK) { return Do::Wear { obj: GASMASK }; }
        return mask(w);
    }
    if in_sewer(w) {
        // the pipe (width 2) covers 2530,9702 itself: the script force-walks us onto it. Stand north of it (the manhole's
        // landing): qpc2 on foot got "no path … to 0,2530,9702~0" ×12 (teleport mode had landed on it)
        return Do::OpLocLand { loc: SEWER_PIPE, op: 1, x: 2530, z: 9701, at: (0, PIPE_LANDING.0, PIPE_LANDING.1), land: WEST_LANDING };
    }
    dig(w)
}
/// a lost mask: the bank, else Alrena's spare in the cupboard (search: open, then search)
fn mask(w: &World) -> Do {
    if let Some(d) = fetch(w, GASMASK) { return d; }
    // the cupboard (2574,3334): open it (alrenascupboardshut → open), then search the open one
    if w.loc_changed(2574, 3334) == Some(CUPBOARD_OPEN) { return Do::OpLoc { loc: CUPBOARD_OPEN, op: 1, at: (0, 2574, 3334), gets: Some(GASMASK) }; }
    Do::OpLocOnce { loc: CUPBOARD_SHUT, op: 1, at: (0, 2574, 3334), timeout: 4 }
}

/// The hangover cure from what we hold (East side errands): chocolate dust (a pestle on a bar) into a bucket of milk,
/// then snape grass. Each missing piece: held, banked, else where it comes from.
fn cure(w: &World) -> Do {
    if w.has(CHOC_MILK) {
        if w.has(SNAPE) { return Do::Combine { obj: SNAPE, onto: CHOC_MILK, choices: &[], gives: CURE }; }
        if let Some(d) = fetch(w, SNAPE) { return d; }
        return Do::Take { obj: SNAPE, spots: SNAPE_SPOTS };
    }
    if w.has(CHOC_DUST) && w.has(MILK) { return Do::Combine { obj: CHOC_DUST, onto: MILK, choices: &[], gives: CHOC_MILK }; }
    if !w.has(CHOC_DUST) {
        if let Some(d) = fetch(w, CHOC_DUST) { return d; }
        if w.has(CHOC_BAR) && w.has(PESTLE) { return Do::Combine { obj: PESTLE, onto: CHOC_BAR, choices: &[], gives: CHOC_DUST }; }
        if !w.has(CHOC_BAR) {
            if let Some(d) = fetch(w, CHOC_BAR) { return d; }
            return Do::Buy { npc: super::hunt::WYDIN, at: super::hunt::AT_WYDIN, obj: CHOC_BAR, slot: WYDIN_CHOCOLATE_SLOT };
        }
        if let Some(d) = fetch(w, PESTLE) { return d; }
        return Do::Buy { npc: JATIX, at: AT_JATIX, obj: PESTLE, slot: JATIX_PESTLE_SLOT };
    }
    // the milk: a bucket on a cow
    if let Some(d) = fetch(w, MILK) { return d; }
    if w.has(BUCKET) { return Do::UseOnNpc { obj: BUCKET, npc: COW, at: AT_COWS, gives: MILK }; }
    bucket(w)
}
fn bucket(w: &World) -> Do {
    if let Some(d) = fetch(w, BUCKET) { return d; }
    Do::TakeAt { obj: BUCKET, at: AT_BUCKET }
}

/// Stages (quests.json index = the highest journal block shown; the progress varp in brackets):
/// 0 not started, 1 dwellberries [1], 3 back to Edmond [2], 6 water on the mud patch [3-6], 5 dig [7], 7 in the sewer:
/// the rope on the grill [8], 9 Edmond pulls [9], 8 Jethick [10], 10 the Rehnisons (book held [20] / given [21]),
/// 12 Milli [22], 14 the plague house door [23], 15 the clerk and Bravek [24, 25], 17 the cure [26], 19 the warrant, the
/// key, Elena [27], 21 back to Edmond [28], 22 complete.
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => {
            if let Some(d) = leave(w) { return d; }
            Do::Talk { npc: EDMOND, at: AT_EDMOND, choices: &["What's happened to her?", "Can I help find her?"] }
        }
        1 => {
            if !w.has(DWELLBERRIES) {
                if in_wood(w) { return Do::Take { obj: DWELLBERRIES, spots: BERRY_SPOTS }; }
                if let Some(d) = fetch(w, DWELLBERRIES) { return d; }
                return Do::OpLocLand { loc: RAILING, op: 1, x: 2662, z: 3500, at: (0, 2661, 3500), land: (2662, 3500) };
            }
            if let Some(d) = leave(w) { return d; }
            Do::Talk { npc: ALRENA, at: AT_ALRENA, choices: &[] }
        }
        2 | 3 | 4 => {
            if let Some(d) = leave(w) { return d; }
            Do::Talk { npc: EDMOND, at: AT_EDMOND, choices: &[] }
        }
        6 => {
            if let Some(d) = leave(w) { return d; }
            // one bucket, refilled at the sink: pour, fill, pour (4 pours)
            if w.has(BUCKET_WATER) {
                return Do::UseOnLocAt { obj: BUCKET_WATER, loc: MUD_PATCH, x: AT_MUD.0, z: AT_MUD.1, at: (0, AT_MUD.0, AT_MUD.1 - 1), r: 1, done: super::Done::Lacks(BUCKET_WATER) };
            }
            if w.has(BUCKET) {
                return Do::UseOnLocAt { obj: BUCKET, loc: SINK, x: AT_SINK.0, z: AT_SINK.1, at: (0, AT_SINK.0, AT_SINK.1 + 1), r: 1, done: super::Done::Has(BUCKET_WATER) };
            }
            if let Some(d) = fetch(w, BUCKET_WATER) { return d; }
            bucket(w)
        }
        5 => {
            if in_sewer(w) { return step(7, w); }
            if let Some(d) = leave(w) { return d; }
            // the rope for the grill before going down (Ned, Draynor)
            if !has(w, ROPE) { return rope(w); }
            // and Elena's picture for Jethick (in Edmond's house): saves a climb out of the sewer at stage 8
            if !has(w, PICTURE) {
                if let Some(d) = fetch(w, PICTURE) { return d; }
                return Do::TakeAt { obj: PICTURE, at: AT_PICTURE };
            }
            dig(w)
        }
        7 => {
            if !in_sewer(w) {
                if let Some(d) = leave(w) { return d; }
                if !has(w, ROPE) { return rope(w); }
                return dig(w);
            }
            if !w.has(ROPE) { return leave(w).unwrap_or(Do::Done); }
            Do::UseOnLocAt { obj: ROPE, loc: SEWER_PIPE, x: 2530, z: 9701, at: (0, 2530, 9702), r: 1, done: super::Done::Lacks(ROPE) }
        }
        9 => {
            if in_sewer(w) { return Do::Talk { npc: EDMOND, at: AT_EDMOND_SEWER, choices: &[] }; }
            if let Some(d) = leave(w) { return d; }
            dig(w)
        }
        8 => {
            if !has(w, PICTURE) {
                if let Some(d) = leave(w) { return d; }
                if let Some(d) = fetch(w, PICTURE) { return d; }
                return Do::TakeAt { obj: PICTURE, at: AT_PICTURE };
            }
            if !in_west(w) { return enter_west(w); }
            Do::Talk { npc: JETHICK, at: AT_JETHICK, choices: &["I'm looking for a woman from East Ardougne."] }
        }
        10 => {
            if !in_west(w) { return enter_west(w); }
            if in_rehnisons(w) {
                if w.pos().is_some_and(|p| p.2 == 1) { return Do::Travel { at: (0, 2528, 3331), r: 1 }; }
                return Do::Talk { npc: MARTHA, at: AT_MARTHA, choices: &[] };
            }
            if let Some(d) = leave_building(w) { return d; }
            // the book opens the door (Ted's chat, then he lets us in); without it the door is open to us (book given)
            if w.has(BOOK) {
                return Do::OpLocChoose { loc: REHNISON_DOOR, op: 1, x: 2531, z: 3328, at: (0, 2531, 3328), choices: &[], land: (2531, 3329) };
            }
            Do::OpLocLand { loc: REHNISON_DOOR, op: 1, x: 2531, z: 3328, at: (0, 2531, 3328), land: (2531, 3329) }
        }
        12 => {
            if !in_west(w) { return enter_west(w); }
            if in_rehnisons(w) { return Do::Talk { npc: MILLI, at: AT_MILLI, choices: &[] }; }
            if let Some(d) = leave_building(w) { return d; }
            Do::OpLocLand { loc: REHNISON_DOOR, op: 1, x: 2531, z: 3328, at: (0, 2531, 3328), land: (2531, 3329) }
        }
        14 => {
            if !in_west(w) { return enter_west(w); }
            if let Some(d) = leave_building(w) { return d; }
            Do::OpLocTalk { loc: PLAGUE_DOOR, op: 1, x: 2533, z: 3272, at: (0, 2533, 3272), choices: &["But I think a kidnap victim is in here.", "I want to check anyway."] }
        }
        15 => {
            if !in_west(w) { return enter_west(w); }
            if in_bravek_room(w) { return Do::Talk { npc: BRAVEK, at: AT_BRAVEK, choices: &["This is really important though!", "Do you know what is in the cure?"] }; }
            if let Some(d) = leave_building(w) { return d; }
            // the clerk lets us in only while Bravek is within 7 of us (clerk.rs2 .npc_find(coord, bravek, 7)): from her
            // west side (2527,3317) he's 9 away and nothing happens. Her east side, then the talk (no walk) and the door
            if w.dist(2529, 3317) > 0 { return Do::Travel { at: (0, 2529, 3317), r: 0 }; }
            Do::Chain(&[
                Link::Talk { npc: CLERK, at: AT_CLERK, choices: &["I need permission to enter a plague house.", "This is urgent though!"] },
                Link::OpLoc { loc: BRAVEK_DOOR, op: 1, at: (0, 2530, 3314), until: Until::Near(2530, 3314, 0) },
            ])
        }
        17 => {
            if !w.has(CURE) {
                if let Some(d) = leave(w) { return d; }
                return cure(w);
            }
            to_bravek(w, &["They won't listen to me!"])
        }
        19 => {
            if in_cell(w) { return Do::Talk { npc: ELENA, at: AT_ELENA, choices: &[] }; }
            if in_cellar(w) {
                if !w.has(KEY) { return Do::Travel { at: (0, 2535, 3269), r: 1 }; }
                // "You unlock the door." is a mesbox the script waits on before it opens: click it through (OpLocLand
                // timed out ×8 at the gate, qpc2 on foot)
                return Do::OpLocChoose { loc: GATE, op: 1, x: 2539, z: 9672, at: (0, 2539, 9672), choices: &[], land: (2540, 9672) };
            }
            if in_plague_house(w) {
                if !w.has(KEY) { return Do::OpLoc { loc: BARREL, op: 1, at: (0, 2534, 3268), gets: Some(KEY) }; }
                // down the stairs to the gate's outside, not Elena: she's behind the locked gate (qpc2 on foot: "no path
                // … to 0,2541,9672~3" ×10; teleport mode had jumped past it)
                return Do::Travel { at: (0, 2539, 9672), r: 1 };
            }
            if !w.has(WARRANT) { return to_bravek(w, &["They won't listen to me!"]); }
            if !in_west(w) { return enter_west(w); }
            if let Some(d) = leave_building(w) { return d; }
            Do::OpLocChoose { loc: PLAGUE_DOOR, op: 1, x: 2533, z: 3272, at: (0, 2533, 3272), choices: &[], land: (2533, 3271) }
        }
        21 => {
            if let Some(d) = leave(w) { return d; }
            Do::Talk { npc: EDMOND, at: AT_EDMOND, choices: &[] }
        }
        _ => Do::Done,
    }
}

/// Bravek, in his office (the door opens to us from the clerk's word on)
fn to_bravek(w: &World, choices: &'static [&'static str]) -> Do {
    if !in_west(w) { return enter_west(w); }
    if in_bravek_room(w) { return Do::Talk { npc: BRAVEK, at: AT_BRAVEK, choices }; }
    if let Some(d) = leave_building(w) { return d; }
    Do::OpLocLand { loc: BRAVEK_DOOR, op: 1, x: 2530, z: 3314, at: (0, 2529, 3314), land: (2530, 3314) }
}

/// Out of any West Ardougne building to its street (not out of the city)
fn leave_building(w: &World) -> Option<Do> {
    if in_cell(w) || in_cellar(w) || in_plague_house(w) || in_bravek_room(w) || in_rehnisons(w) { return leave(w); }
    None
}

/// For quest::role: a Steel on another quest still in one of these pockets (a STUCK mid-quest) leaves first
pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
    if !in_pocket(w) { return None; }
    super::escape_plan(w, leave(w)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// every way out from off its stand tile walks there before the op (the cell gate, the plague house, Bravek's and the
    /// Rehnisons' doors, the mud pile, the railing)
    #[test]
    fn escape_walks_to_each_stand_tile() {
        let tiles = super::super::box_tiles(&[(0, 2440, 2560, 3255, 3345), (0, 2505, 2580, 9685, 9755), (0, 2525, 2550, 9660, 9682),
            (0, 2640, 2680, 3480, 3520), (1, 2525, 2535, 3325, 3337)]);
        // inside the cell, a walk the server's own move click makes: a WalkTo to the gate's tile, no web-walking trip
        if crate::webwalk::graph().is_some() {
            let v = escape_actions(&at(2542, 9672, 0, &[]));
            assert!(matches!(v.as_deref(), Some([crate::exec::Action::WalkTo(2540, 9672), crate::exec::Action::OpLoc { id: GATE, .. }])), "{v:?}");
        }
        let esc = |w: &World| if in_pocket(w) { leave(w) } else { None };
        let n = super::super::check_escape_stands(&tiles, &|x, z, l| at(x, z, l, &[]), &esc, &escape_actions);
        assert!(n > 0, "no off-tile escape checked");
    }

    fn at(x: i32, z: i32, l: u8, items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.me.pos = Some((x, z, l));
        w.bank_seen = true;
        w
    }

    #[test]
    fn rehnisons_house_is_only_its_rooms() {
        // the street by the rotten apples (biohazard) is West Ardougne, not the house
        for (x, z) in [(2535, 3333), (2534, 3333), (2526, 3329), (2529, 3330), (2530, 3334)] {
            assert!(!in_rehnisons(&at(x, z, 0, &[])), "{x},{z}");
            assert!(in_west(&at(x, z, 0, &[])));
        }
        for (x, z) in [(2531, 3329), (2530, 3330), (2531, 3333), (AT_MARTHA.1, AT_MARTHA.2), (2527, 3331)] {
            assert!(in_rehnisons(&at(x, z, 0, &[])), "{x},{z}");
        }
        assert!(in_rehnisons(&at(AT_MILLI.1, AT_MILLI.2, 1, &[])));
    }

    #[test]
    fn bravek_office_is_only_the_office() {
        // Rex Steel on biohazard at 2530,3311 (the building south, door 2548): not the office, so no door op from there
        assert!(!in_bravek_room(&at(2530, 3311, 0, &[])));
        assert!(!matches!(leave(&at(2530, 3311, 0, &[])), Some(Do::OpLocLand { loc: BRAVEK_DOOR, .. })));
        assert!(!in_bravek_room(&at(2534, 3317, 0, &[])));
        // inside: the door's inside tile, Bravek's tile, the far corner
        for (x, z) in [(2530, 3314), (2536, 3314), (2539, 3313), (2531, 3312), (2532, 3316)] {
            assert!(in_bravek_room(&at(x, z, 0, &[])), "{x},{z}");
        }
        assert!(matches!(leave(&at(2530, 3314, 0, &[])), Some(Do::OpLocLand { loc: BRAVEK_DOOR, land: (2529, 3314), .. })));
    }

    #[test]
    fn plague_city_walks_its_own_ways() {
        // berries: into the wood by the railing, take them, out again, Alrena
        assert!(matches!(step(1, &at(2610, 3330, 0, &[])), Do::OpLocLand { loc: RAILING, land: (2662, 3500), .. }));
        assert!(matches!(step(1, &at(2650, 3490, 0, &[])), Do::Take { obj: DWELLBERRIES, .. }));
        assert!(matches!(step(1, &at(2650, 3490, 0, &[(DWELLBERRIES, 1)])), Do::OpLocLand { loc: RAILING, land: (2661, 3500), .. }));
        assert!(matches!(step(1, &at(2580, 3330, 0, &[(DWELLBERRIES, 1)])), Do::Talk { npc: ALRENA, .. }));
        // water: pour, refill, bucket
        assert!(matches!(step(6, &at(2580, 3330, 0, &[(BUCKET_WATER, 1)])), Do::UseOnLocAt { loc: MUD_PATCH, .. }));
        assert!(matches!(step(6, &at(2580, 3330, 0, &[(BUCKET, 1)])), Do::UseOnLocAt { loc: SINK, .. }));
        assert!(matches!(step(6, &at(2580, 3330, 0, &[])), Do::TakeAt { obj: BUCKET, .. }));
        // the dig wants the rope first, then the spade
        // no rope and under 15 coins: coins first (Zed Steel, 2026-11-20), then Ned
        assert!(matches!(step(5, &at(2580, 3330, 0, &[])), Do::Withdraw { obj: COINS, .. }));
        assert!(matches!(step(5, &at(2580, 3330, 0, &[(COINS, 14)])), Do::Withdraw { obj: COINS, .. }));
        assert!(matches!(step(5, &at(2580, 3330, 0, &[(COINS, 15)])), Do::Talk { npc: super::super::prince::NED, .. }));
        assert!(matches!(step(7, &at(2580, 3330, 0, &[])), Do::Withdraw { obj: COINS, .. }), "stage 7 above ground too");
        assert!(matches!(step(5, &at(2580, 3330, 0, &[(ROPE, 1)])), Do::TakeAt { obj: PICTURE, .. }), "the picture before going down");
        assert!(matches!(step(5, &at(2580, 3330, 0, &[(ROPE, 1), (PICTURE, 1)])), Do::TakeAt { obj: SPADE, .. }));
        assert!(matches!(step(5, &at(2580, 3330, 0, &[(ROPE, 1), (PICTURE, 1), (SPADE, 1)])), Do::UseOnLocAt { obj: SPADE, .. }));
        // in the sewer: the rope on the grill, then Edmond
        assert!(matches!(step(7, &at(2540, 9720, 0, &[(ROPE, 1)])), Do::UseOnLocAt { obj: ROPE, loc: SEWER_PIPE, .. }));
        assert!(matches!(step(9, &at(2540, 9720, 0, &[])), Do::Talk { npc: EDMOND, at: AT_EDMOND_SEWER, .. }));
        // West Ardougne: the mask on, the pipe; from the street the manhole is the way out
        let mut w = at(2540, 9720, 0, &[(GASMASK, 1), (PICTURE, 1)]);
        assert!(matches!(step(8, &w), Do::Wear { obj: GASMASK }));
        w.worn.slots = vec![None; 14]; w.worn.slots[0] = Some((GASMASK, 1)); w.inv.slots[0] = None;
        assert!(matches!(step(8, &w), Do::OpLocLand { loc: SEWER_PIPE, .. }));
        w.me.pos = Some((2530, 3305, 0));
        assert!(matches!(step(8, &w), Do::Talk { npc: JETHICK, .. }));
        assert!(matches!(leave(&w), Some(Do::OpLocOnce { loc: MANHOLE_CLOSED, .. })));
        // the plague house: barrel, cellar, gate, Elena; then out the same way
        w.inv.slots[1] = Some((WARRANT, 1));
        w.me.pos = Some((2535, 3269, 0));
        assert!(matches!(step(19, &w), Do::OpLoc { loc: BARREL, gets: Some(KEY), .. }));
        w.inv.slots[2] = Some((KEY, 1));
        w.me.pos = Some((2537, 9670, 0));
        assert!(matches!(step(19, &w), Do::OpLocChoose { loc: GATE, land: (2540, 9672), .. }));
        w.me.pos = Some((2540, 9672, 0));
        assert!(matches!(step(19, &w), Do::Talk { npc: ELENA, .. }));
        assert!(matches!(step(21, &w), Do::OpLocLand { loc: GATE, land: (2539, 9672), .. }));
        w.me.pos = Some((2562, 9737, 0));
        assert!(matches!(step(21, &w), Do::OpLocLand { loc: MUD_PILE, .. }));
        w.me.pos = Some((2566, 3331, 0));
        assert!(matches!(step(21, &w), Do::Talk { npc: EDMOND, at: AT_EDMOND, .. }));
        // the cure: bar, pestle, dust, milk, snape
        let w = at(2580, 3330, 0, &[]);
        assert!(matches!(cure(&w), Do::Buy { obj: CHOC_BAR, .. }));
        assert!(matches!(cure(&at(2580, 3330, 0, &[(CHOC_BAR, 1)])), Do::Buy { obj: PESTLE, .. }));
        assert!(matches!(cure(&at(2580, 3330, 0, &[(CHOC_BAR, 1), (PESTLE, 1)])), Do::Combine { gives: CHOC_DUST, .. }));
        assert!(matches!(cure(&at(2580, 3330, 0, &[(CHOC_DUST, 1)])), Do::TakeAt { obj: BUCKET, .. }));
        assert!(matches!(cure(&at(2580, 3330, 0, &[(CHOC_DUST, 1), (BUCKET, 1)])), Do::UseOnNpc { gives: MILK, .. }));
        assert!(matches!(cure(&at(2580, 3330, 0, &[(CHOC_DUST, 1), (MILK, 1)])), Do::Combine { gives: CHOC_MILK, .. }));
        assert!(matches!(cure(&at(2580, 3330, 0, &[(CHOC_MILK, 1)])), Do::Take { obj: SNAPE, .. }));
        assert!(matches!(cure(&at(2580, 3330, 0, &[(CHOC_MILK, 1), (SNAPE, 1)])), Do::Combine { gives: CURE, .. }));
    }
}
