//! Dwarf Cannon (questlist:mcannon). Content: quests/quest_mcannon/scripts/{npcs/lawgof2,npcs/nulodion,
//! npcs/dwarfchildtw1,locs/railings,locs/mcannon_broken_cannon,locs/mcannon_cave,locs/mcannon_crate,locs/mcannon_doors,
//! objs/dwarf_remains}.rs2, ladders+stairs/scripts/ladders.rs2 (the watchtower ladder, gated on stage 2).
//!
//! - 0: the Dwarf Commander (Lawgof) north-west of the Fishing Guild: "Yeah, I'd love to help." gives six railings.
//! - 1: six broken railings (mcannonrailing1..6) around the camp. Each repair is a crafting roll; a failure cuts us
//!   (up to 3 hp) and fixes nothing. Which ones are fixed is %mcannonmulti (bits 5-10), a varp we don't see, so the spec
//!   works them in a fixed order and World::mcannon_rails counts the results ("no problems" / "already fixed"). Then
//!   the Commander checks all six and sends us to the watchtower. Out of railings: he hands out another.
//! - 2: the watchtower south of the camp (ladder 0_40_53_10_49, opens from stage 2), two floors up: the dwarf remains
//!   (a ground spawn on level 2), back to the Commander.
//! - 3/4: the cave by the Fishing Guild (entering sets 4), the crate deep inside (2571,9850): the tied-up dwarf child,
//!   whose thanks sets 5. Out through the mud pile.
//! - 5: the Commander: "Ok, I'll see what I can do." (a tool kit).
//! - 6/7: the broken multicannon in the shed (its door opens from stage 6). The first inspect sets 7 (the journal reads
//!   the same for both); then each inspect may find the problem and offer Pipe/Barrel/Axle/Shaft, and each repair may
//!   fail (smithing/crafting rolls). %mcannonmulti bits 0-3 again: World::mcannon_parts counts in a fixed order. All
//!   four fixed: the next inspect sets 8.
//! - 8: the Commander: "Ok then, just for you!" sends us to Nulodion.
//! - 9: Nulodion, the cannon engineer, in his room south of Ice Mountain (door 3015,3453 opens from stage 9): the notes
//!   and the ammo mould.
//! - 10: both to the Commander: complete.
use super::{Do, Link, Quest, Until};
use crate::ids::COINS;
use crate::world::World;

pub const QUEST: Quest = Quest { id: "mcannon", step };

// npcs (pack/npc.pack; spawns: maps)
pub const LAWGOF: u16 = 208;
pub const AT_LAWGOF: (u8, i32, i32) = (0, 2571, 3463);
pub const NULODION: u16 = 209;
pub const AT_NULODION: (u8, i32, i32) = (0, 3011, 3453);
pub const DWARF_CHILD: u16 = 207;

// objs (pack/obj.pack)
pub const RAILING: u16 = 14; // mcannonrailing1_obj
pub const REMAINS: u16 = 0; // mcannonremains
pub const TOOLKIT: u16 = 1; // mcannontoolkit
pub const NOTES: u16 = 3; // nulodions_notes
pub const MOULD: u16 = 4; // ammo_mould

// locs (pack/loc.pack; positions: maps)
/// the six broken railings, in the order the spec fixes them (mcannonrailing1..6)
pub const RAILINGS: [(u16, (u8, i32, i32)); 6] = [
    (15, (0, 2556, 3475)), (16, (0, 2558, 3472)), (17, (0, 2557, 3464)),
    (18, (0, 2559, 3462)), (19, (0, 2564, 3460)), (20, (0, 2572, 3460)),
];
pub const CAVE: u16 = 2; // mcannoncave, by the Fishing Guild
pub const AT_CAVE: (u8, i32, i32) = (0, 2622, 3392);
/// where the cave entrance puts us (p_telejump 0_40_153_60_5)
pub const CAVE_IN: (i32, i32) = (2620, 9797);
pub const MUDPILE: u16 = 13; // mcanmudpile, the way out
pub const AT_MUDPILE: (u8, i32, i32) = (0, 2621, 9796);
/// where the mud pile puts us (p_telejump 0_40_52_63_63)
pub const CAVE_OUT: (i32, i32) = (2623, 3391);
pub const CRATE: u16 = 1; // mcannoncrateboy
pub const AT_CRATE: (u8, i32, i32) = (0, 2571, 9850);
pub const CANNON: u16 = 5; // broken_multicannon, 3x3 in the shed
pub const AT_CANNON: (u8, i32, i32) = (0, 2577, 3461);
pub const SHED_DOOR: u16 = 4; // mcannondoor1
pub const NUL_DOOR: u16 = 3; // mcannondoor
/// the watchtower's dwarf remains (m40_53 OBJ 2 7 52)
pub const AT_REMAINS: (u8, i32, i32) = (2, 2567, 3444);

const RAILING_RESULTS: &[&str] = &["replace the railing with no problems", "fail and cut yourself", "already fixed this railing"];
const PARTS: [&[&str]; 4] = [&["Pipe"], &["Barrel"], &["Axle"], &["Shaft"]];
const PART_RESULTS: &[&str] = &["manage to fix it", "already fixed this part", "too hard you fail", "quite find the problem"];

pub const KEEP: &[u16] = &[COINS, RAILING, REMAINS, TOOLKIT, NOTES, MOULD];

/// in the Goblin cave under the Fishing Guild (map square 40_153: x from 2560, z to 9855; past those are Glarial's tomb
/// and the Waterfall dungeon, other caves)
use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&CAVE_BOX, &SHED, &NUL_ROOM];
pub const CAVE_BOX: Area = Area::region("mcannon::in_cave", &[(0, 2560, 2650, 9780, 9855)], &[(0, CAVE_IN.0, CAVE_IN.1), (0, 2570, 9850)],
    "the goblin cave's passages")
    // x 2639..2650 z 9842..9855 is a cave open to the south and east, not the goblins' (quest::boxes, 2026-11-22)
    .minus(&[(0, 2639, 2650, 9842, 9855), (0, 2650, 2650, 9828, 9829)]);
pub fn in_cave(w: &World) -> bool { CAVE_BOX.at(w) }
/// in the cannon shed (the two tiles west of the cannon; webwalk_routes probe: closed by its quest door)
pub const SHED: Area = Area::room("mcannon::in_shed", &[(0, 2576, 2576, 3460, 3464)], &[(0, 2576, 3461)]);
pub fn in_shed(w: &World) -> bool { SHED.at(w) }
/// in Nulodion's room (x 3008..=3014, z 3449..=3454: the tiles reachable from inside its quest door)
/// (quest::boxes, 2026-11-22: x 3011..3014 z 3449..3451 is the yard outside, not the room)
pub const NUL_ROOM: Area = Area::room("mcannon::in_nul_room", &[(0, 3008, 3014, 3452, 3454), (0, 3008, 3010, 3449, 3451)], &[(0, AT_NULODION.1, AT_NULODION.2)]);
pub fn in_nul_room(w: &World) -> bool { NUL_ROOM.at(w) }

fn talk(choices: &'static [&'static str]) -> Do { Do::Talk { npc: LAWGOF, at: AT_LAWGOF, choices } }

/// the quest doors web walking doesn't open (quest-gated): stand outside, op, done once inside / outside
fn enter_shed() -> Do { Do::OpLocLand { loc: SHED_DOOR, op: 1, x: 2576, z: 3461, at: (0, 2575, 3461), land: (2576, 3461) } }
fn leave_shed() -> Do { Do::OpLocLand { loc: SHED_DOOR, op: 1, x: 2576, z: 3461, at: (0, 2576, 3461), land: (2575, 3461) } }
fn enter_nul() -> Do { Do::OpLocLand { loc: NUL_DOOR, op: 1, x: 3015, z: 3453, at: (0, 3016, 3453), land: (3014, 3453) } }
fn leave_nul() -> Do { Do::OpLocLand { loc: NUL_DOOR, op: 1, x: 3015, z: 3453, at: (0, 3014, 3453), land: (3016, 3453) } }
fn enter_cave() -> Do { Do::Chain(&[Link::OpLoc { loc: CAVE, op: 1, at: AT_CAVE, until: Until::Near(CAVE_IN.0, CAVE_IN.1, 6) }]) }
fn leave_cave() -> Do { Do::Chain(&[Link::OpLoc { loc: MUDPILE, op: 1, at: AT_MUDPILE, until: Until::Near(CAVE_OUT.0, CAVE_OUT.1, 6) }]) }

fn step(stage: usize, w: &World) -> Do {
    // the closed pockets first: their doors are the only way out
    if stage != 9 && in_nul_room(w) { return leave_nul(); }
    if !(6..=7).contains(&stage) && in_shed(w) { return leave_shed(); }
    if stage != 4 && in_cave(w) { return leave_cave(); }
    match stage {
        0 => talk(&["love to help"]),
        1 => {
            let done = w.mcannon_rails as usize;
            // all six counted fixed (or none in hand to fix with): the Commander checks, and hands out a railing
            if done >= RAILINGS.len() || !w.has(RAILING) { return talk(&[]); }
            let (loc, at) = RAILINGS[done];
            Do::OpLocTry { loc, op: 1, at, choices: &["Try to replace"], results: RAILING_RESULTS }
        }
        2 => if w.has(REMAINS) { talk(&[]) } else { Do::TakeAt { obj: REMAINS, at: AT_REMAINS } },
        3 => enter_cave(),
        4 => {
            if !in_cave(w) { return enter_cave(); }
            // already untied (a reload after the search): thank him in person
            if w.npcs.list.iter().any(|n| n.ntype == DWARF_CHILD) { return Do::Talk { npc: DWARF_CHILD, at: AT_CRATE, choices: &[] }; }
            Do::Chain(&[Link::OpLocTalk { loc: CRATE, op: 1, at: AT_CRATE, choices: &[] }])
        }
        5 => talk(&["see what I can do"]),
        6 | 7 => {
            if !w.has(TOOLKIT) { return if in_shed(w) { leave_shed() } else { talk(&[]) }; }
            if !in_shed(w) { return enter_shed(); }
            let done = w.mcannon_parts as usize;
            if done >= PARTS.len() { return Do::OpLoc { loc: CANNON, op: 1, at: AT_CANNON, gets: None }; }
            Do::OpLocTry { loc: CANNON, op: 1, at: AT_CANNON, choices: PARTS[done], results: PART_RESULTS }
        }
        8 => talk(&["just for you"]),
        9 => if in_nul_room(w) { Do::Talk { npc: NULODION, at: AT_NULODION, choices: &[] } } else { enter_nul() },
        10 => {
            // the mould or the notes lost: Nulodion hands out another (his room's door stays open to us now)
            if !w.has(MOULD) || !w.has(NOTES) {
                return if in_nul_room(w) { Do::Talk { npc: NULODION, at: AT_NULODION, choices: &[] } } else { enter_nul() };
            }
            if in_nul_room(w) { return leave_nul(); }
            talk(&[])
        }
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inv(items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w
    }

    #[test]
    fn railings_in_order_then_the_commander() {
        let mut w = inv(&[(RAILING, 1), (RAILING, 1)]);
        assert!(matches!(step(1, &w), Do::OpLocTry { loc: 15, .. }));
        w.mcannon_rails = 3;
        assert!(matches!(step(1, &w), Do::OpLocTry { loc: 18, .. }));
        w.mcannon_rails = 6;
        assert!(matches!(step(1, &w), Do::Talk { npc: LAWGOF, .. }), "all six: report back");
        let w = inv(&[]);
        assert!(matches!(step(1, &w), Do::Talk { npc: LAWGOF, .. }), "out of railings: he hands out another");
    }

    #[test]
    fn cannon_parts_then_the_final_inspect() {
        let mut w = inv(&[(TOOLKIT, 1)]);
        w.me.pos = Some((2576, 3461, 0));
        assert!(matches!(step(7, &w), Do::OpLocTry { loc: CANNON, choices: &["Pipe"], .. }));
        w.mcannon_parts = 2;
        assert!(matches!(step(6, &w), Do::OpLocTry { choices: &["Axle"], .. }));
        w.mcannon_parts = 4;
        assert!(matches!(step(7, &w), Do::OpLoc { loc: CANNON, gets: None, .. }));
        // outside the shed: in through its door first
        w.me.pos = Some((2571, 3463, 0));
        assert!(matches!(step(7, &w), Do::OpLocLand { loc: SHED_DOOR, land: (2576, 3461), .. }));
        // later stages leave the shed first
        w.me.pos = Some((2576, 3462, 0));
        assert!(matches!(step(8, &w), Do::OpLocLand { loc: SHED_DOOR, land: (2575, 3461), .. }));
    }

    #[test]
    fn the_cave_and_nulodions_room_are_left_through_their_ways_out() {
        let mut w = inv(&[]);
        w.me.pos = Some((2571, 9849, 0));
        assert!(matches!(step(4, &w), Do::Chain(_)), "in the cave at stage 4: the crate");
        assert!(matches!(step(5, &w), Do::Chain(_)), "stage 5 in the cave: out through the mud pile");
        w.me.pos = Some((3012, 3453, 0));
        assert!(matches!(step(9, &w), Do::Talk { npc: NULODION, .. }));
        let mut w = inv(&[(MOULD, 1), (NOTES, 1)]);
        w.me.pos = Some((3012, 3453, 0));
        assert!(matches!(step(10, &w), Do::OpLocLand { loc: NUL_DOOR, land: (3016, 3453), .. }));
        w.me.pos = Some((2571, 3463, 0));
        assert!(matches!(step(10, &w), Do::Talk { npc: LAWGOF, .. }));
    }

    // Do::OpLocTry (added for mcannon): op, answer the choice, then wait for a result printed after the plan's seq
    #[test]
    fn oploctry_waits_for_a_result_after_the_plan() {
        use crate::exec::{Action, Cond};
        let mut w = inv(&[(RAILING, 1)]);
        w.me.pos = Some((2556, 3474, 0));
        w.msg_seq = 7;
        let mut run = super::super::Run::new(&QUEST);
        run.teleport = true; // no web walking graph in tests; we're beside the railing anyway
        let d = step(1, &w);
        let super::super::Plan::Act(v) = super::super::act(&mut run, &w, &Default::default(), "t", d) else { panic!("not Act") };
        assert_eq!(v.len(), 3, "{v:?}");
        let Action::OpLoc { id: 15, x: 2556, z: 3475, until: Cond::Any(first), .. } = &v[0] else { panic!("{:?}", v[0]) };
        assert!(first.iter().any(|c| matches!(c, Cond::ChatOpen)) && first.iter().any(|c| matches!(c, Cond::MsgAfter(7, "fail and cut yourself"))));
        assert!(matches!(&v[1], Action::Dialog { choices, .. } if choices == &vec!["Try to replace"]));
        let Action::Wait { until: Cond::Any(res), .. } = &v[2] else { panic!("{:?}", v[2]) };
        assert_eq!(res.len(), RAILING_RESULTS.len());
        assert!(res.iter().all(|c| matches!(c, Cond::MsgAfter(7, _))));
    }

    #[test]
    fn remains_then_the_commander() {
        assert!(matches!(step(2, &inv(&[])), Do::TakeAt { obj: REMAINS, at: AT_REMAINS }));
        assert!(matches!(step(2, &inv(&[(REMAINS, 1)])), Do::Talk { npc: LAWGOF, .. }));
    }
}
