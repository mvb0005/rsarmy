//! Ernest the Chicken (questlist:haunted). Content: scripts/quests/quest_haunted/scripts/quest_haunted.rs2,
//! scripts/areas/area_draynor/scripts/{veronica,professor_oddenstein}.rs2; spawns from maps m48_52 / m48_152.
//!
//! Stages (quests.json): 0 not started, 1 spoken to Veronica, 2 spoken to Oddenstein (bring the parts), 3 complete.
//! The three parts:
//! - **pressure gauge**: poison + fish food → poisoned fish food → into the fountain (kills the piranhas, a perm
//!   varp) → search it. Re-runnable: if the gauge is still missing we gather and pour again (the varp stays set).
//! - **rubber tube**: spade on the compost heap → key → key on the closet door (it moves us inside) → the tube.
//! - **oil can**: the basement lever puzzle. `%ernestlever` (6 bits, levers A-F) gates nine doors; the path below is a
//!   BFS over (room, levers) with the door conditions of `[oploc1,_haunted_door]`. Climbing the ladder up resets the
//!   levers (`~reset_haunted_levers`), so every attempt starts with up + down: a half-run puzzle never poisons the next.
//!
//! Basement rooms (3×3 grid; doors teleport the player through): R3 west-top (levers E, F), R2 mid-top, R14 east
//! top+mid (C, D), R6 west-mid, R5 mid-mid, R9 west-bottom (the oil can), R7 = mid/east-bottom + the south hall +
//! the ladder (A, B).
use super::{Do, Done, LocOp, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "haunted", step };

pub const VERONICA: u16 = 285;
pub const ODDENSTEIN: u16 = 286;
pub const GAUGE: u16 = 271;
pub const FOOD: u16 = 272;
pub const POISON: u16 = 273;
pub const POISONED: u16 = 274;
pub const KEY: u16 = 275;
pub const TUBE: u16 = 276;
pub const OIL: u16 = 277;
pub const SPADE: u16 = 952;

pub const AT_VERONICA: (u8, i32, i32) = (0, 3110, 3330);
pub const AT_ODDENSTEIN: (u8, i32, i32) = (2, 3110, 3367);
/// ground spawns (OBJ sections)
pub const AT_POISON: (u8, i32, i32) = (0, 3097, 3366);
pub const AT_FOOD: (u8, i32, i32) = (1, 3108, 3356);
pub const AT_SPADE: (u8, i32, i32) = (0, 3120, 3359);
pub const AT_TUBE: (u8, i32, i32) = (0, 3111, 3367);
pub const AT_OIL: (u8, i32, i32) = (0, 3092, 9755);

const FOUNTAIN: (u16, i32, i32) = (153, 3087, 3334);
const COMPOST: (u16, i32, i32) = (152, 3084, 3360);
/// the closet door's wall is on the east edge of its tile: we stand on 3107 (outside), the closet is x ≥ 3108
const CLOSET_DOOR: (u16, i32, i32) = (131, 3107, 3367);

const fn pull(loc: u16, x: i32, z: i32) -> LocOp { LocOp { loc, x, z, op: 1, done: Done::Msg("You hear a clunk") } }
const fn door(loc: u16, x: i32, z: i32, room: (i32, i32, i32)) -> LocOp { LocOp { loc, x, z, op: 1, done: Done::Near(room.0, room.1, room.2) } }

// levers
const A: LocOp = pull(146, 3108, 9745);
const B: LocOp = pull(147, 3118, 9752);
const C: LocOp = pull(148, 3112, 9760);
const D: LocOp = pull(149, 3108, 9767);
const E: LocOp = pull(150, 3097, 9767);
const F: LocOp = pull(151, 3096, 9765);
// rooms as (centre x, centre z, radius): every tile of the room, no tile of the room we come from
const R2: (i32, i32, i32) = (3102, 9765, 2);
const R3: (i32, i32, i32) = (3097, 9765, 2);
const R5: (i32, i32, i32) = (3102, 9760, 2);
const R6: (i32, i32, i32) = (3097, 9760, 2);
const R7: (i32, i32, i32) = (3102, 9755, 2);
const R9: (i32, i32, i32) = (3096, 9755, 3);
const R14_FROM7: (i32, i32, i32) = (3108, 9761, 3);
const R14_FROM2: (i32, i32, i32) = (3108, 9765, 3);

/// ladder up (resets the levers) and back down, then the BFS solution (bots: tmp/levers.py in the build notes)
pub const OIL_PUZZLE: &[LocOp] = &[
    LocOp { loc: 132, x: 3117, z: 9754, op: 1, done: Done::Near(3092, 3361, 1) }, // up: levers reset
    LocOp { loc: 133, x: 3092, z: 3362, op: 1, done: Done::Near(3116, 9754, 1) }, // back down
    A, B, door(144, 3108, 9758, R14_FROM7), // 4to7
    D, door(139, 3105, 9760, R5),           // 4to5
    door(145, 3102, 9758, R7),              // 5to8
    A, B, door(145, 3102, 9758, R5),        // 5to8
    door(140, 3100, 9760, R6),              // 5to6
    door(143, 3097, 9763, R3),              // 3to6
    E, F, door(138, 3100, 9765, R2),        // 2to3
    door(137, 3105, 9765, R14_FROM2),       // 1to2
    C, door(137, 3105, 9765, R2),           // 1to2
    door(138, 3100, 9765, R3),              // 2to3
    E, door(138, 3100, 9765, R2),           // 2to3
    door(142, 3102, 9763, R5),              // 2to5
    door(145, 3102, 9758, R7),              // 5to8
    door(141, 3100, 9755, R9),              // 8to9
];

fn inside(w: &World, level: u8, x0: i32, x1: i32, z0: i32, z1: i32) -> bool {
    w.pos().is_some_and(|(x, z, l)| l == level && (x0..=x1).contains(&x) && (z0..=z1).contains(&z))
}
pub fn in_closet(w: &World) -> bool { inside(w, 0, 3108, 3112, 3366, 3368) }
pub fn in_oil_room(w: &World) -> bool { inside(w, 0, 3090, 3099, 9753, 9757) }

fn step(stage: usize, w: &World) -> Do {
    let talk = |npc, at, choices| Do::Talk { npc, at, choices };
    match stage {
        0 => talk(VERONICA, AT_VERONICA, &["Aha, sounds like a quest"]),
        1 => talk(ODDENSTEIN, AT_ODDENSTEIN, &["looking for a guy called Ernest", "Change him back"]),
        2 if !w.has(GAUGE) => gauge(w),
        2 if !w.has(TUBE) => tube(w),
        2 if !w.has(OIL) => {
            if in_oil_room(w) { Do::TakeAt { obj: OIL, at: AT_OIL } } else { Do::Locs { at: (0, 3116, 9754), r: 2, steps: OIL_PUZZLE } }
        }
        2 => talk(ODDENSTEIN, AT_ODDENSTEIN, &[]),
        _ => Do::Done,
    }
}

fn gauge(w: &World) -> Do {
    let (fid, fx, fz) = FOUNTAIN;
    let near_fountain = (0, fx + 2, fz);
    if w.has(POISONED) {
        return Do::UseOnLocAt { obj: POISONED, loc: fid, x: fx, z: fz, at: near_fountain, r: 3, done: Done::Msg("float to the surface") };
    }
    if w.has(POISON) && w.has(FOOD) { return Do::UseOnHeld { obj: POISON, onto: FOOD, done: Done::Has(POISONED) }; }
    // the piranhas are dead (this session): search. A relog forgets it; we then pour again, harmlessly.
    if w.recent.iter().any(|(_, m)| m.contains("float to the surface")) {
        const SEARCH: &[LocOp] = &[LocOp { loc: FOUNTAIN.0, x: FOUNTAIN.1, z: FOUNTAIN.2, op: 1, done: Done::Chat }];
        return Do::Locs { at: near_fountain, r: 3, steps: SEARCH };
    }
    if !w.has(POISON) { Do::TakeAt { obj: POISON, at: AT_POISON } } else { Do::TakeAt { obj: FOOD, at: AT_FOOD } }
}

fn tube(w: &World) -> Do {
    if in_closet(w) { return Do::TakeAt { obj: TUBE, at: AT_TUBE }; }
    if w.has(KEY) {
        let (id, x, z) = CLOSET_DOOR;
        return Do::UseOnLocAt { obj: KEY, loc: id, x, z, at: (0, x - 1, z), r: 1, done: Done::Near(3110, 3367, 2) };
    }
    if w.has(SPADE) {
        let (id, x, z) = COMPOST;
        return Do::UseOnLocAt { obj: SPADE, loc: id, x, z, at: (0, x + 2, z), r: 2, done: Done::Has(KEY) };
    }
    Do::TakeAt { obj: SPADE, at: AT_SPADE }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(objs: &[u16], pos: (i32, i32, u8)) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, o) in objs.iter().enumerate() { w.inv.slots[i] = Some((*o, 1)); }
        w.me.pos = Some(pos);
        w
    }

    #[test]
    fn gauge_chain() {
        let w = with(&[], (3100, 3340, 0));
        assert_eq!(step(2, &w), Do::TakeAt { obj: POISON, at: AT_POISON });
        assert!(matches!(step(2, &with(&[POISON], (3100, 3340, 0))), Do::TakeAt { obj: FOOD, .. }));
        assert!(matches!(step(2, &with(&[POISON, FOOD], (3100, 3340, 0))), Do::UseOnHeld { obj: POISON, onto: FOOD, .. }));
        assert!(matches!(step(2, &with(&[POISONED], (3100, 3340, 0))), Do::UseOnLocAt { obj: POISONED, loc: 153, .. }));
        let mut w = with(&[], (3089, 3334, 0));
        w.recent.push_back((1, "... then die and float to the surface.".into()));
        assert!(matches!(step(2, &w), Do::Locs { steps, .. } if steps[0].done == Done::Chat));
    }

    #[test]
    fn tube_then_oil_then_handin() {
        assert!(matches!(step(2, &with(&[GAUGE], (3100, 3340, 0))), Do::TakeAt { obj: SPADE, .. }));
        assert!(matches!(step(2, &with(&[GAUGE, SPADE], (3100, 3340, 0))), Do::UseOnLocAt { obj: SPADE, loc: 152, .. }));
        assert!(matches!(step(2, &with(&[GAUGE, KEY], (3100, 3340, 0))), Do::UseOnLocAt { obj: KEY, loc: 131, .. }));
        assert!(matches!(step(2, &with(&[GAUGE, KEY], (3110, 3367, 0))), Do::TakeAt { obj: TUBE, .. }));
        assert!(matches!(step(2, &with(&[GAUGE, TUBE], (3100, 3340, 0))), Do::Locs { .. }));
        assert!(matches!(step(2, &with(&[GAUGE, TUBE], (3093, 9755, 0))), Do::TakeAt { obj: OIL, .. }));
        assert!(matches!(step(2, &with(&[GAUGE, TUBE, OIL], (3093, 9755, 0))), Do::Talk { npc: ODDENSTEIN, .. }));
        assert_eq!(step(3, &with(&[], (0, 0, 0))), Do::Done);
    }

    /// replay the puzzle against the door conditions of `[oploc1,_haunted_door]`: every door opens when we use it
    #[test]
    fn oil_puzzle_solves() {
        let t = |b: u8, i: u8| b >> i & 1 == 1;
        let open = |id: u16, b: u8| match id {
            137 => !t(b, 0) && !t(b, 1) && t(b, 3) && t(b, 4) && t(b, 5),
            138 => !t(b, 1) && t(b, 3) && t(b, 5),
            139 => t(b, 0) && t(b, 1) && t(b, 3),
            140 => t(b, 3),
            141 => !t(b, 4) && t(b, 5),
            142 => !t(b, 0) && !t(b, 1) && t(b, 2) && t(b, 3) && !t(b, 4) && t(b, 5),
            143 => !t(b, 1) && t(b, 3) && !t(b, 5),
            144 => t(b, 0) && t(b, 1) && !t(b, 2) && !t(b, 3) && !t(b, 4) && !t(b, 5),
            145 => (!t(b, 2) && t(b, 3)) || (!t(b, 0) && !t(b, 1) && t(b, 2) && t(b, 3) && !t(b, 4) && t(b, 5)),
            _ => unreachable!(),
        };
        let mut b = 0u8;
        for s in &OIL_PUZZLE[2..] {
            match s.loc { 146..=151 => b ^= 1 << (s.loc - 146), d => assert!(open(d, b), "door {d} shut with levers {b:06b}") }
        }
        assert_eq!(OIL_PUZZLE.last().unwrap().done, Done::Near(R9.0, R9.1, R9.2));
    }
}
