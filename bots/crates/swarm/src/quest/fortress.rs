//! Black Knights' Fortress (questlist:fortress). Content: scripts/quests/quest_blackknight/scripts/quest_blackknight.rs2,
//! scripts/areas/area_falador/scripts/sir_amik_varze.rs2. Needs 12 quest points (Sir Amik checks %qp, varp 101, which the
//! server transmits).
//!
//! Stages (quests.json): 0 not started, 1 investigate (listen at the grill), 2 eavesdropped (a normal cabbage down the
//! hole), 3 sabotaged (Sir Amik; this branch also holds the QUEST COMPLETE lines).
//!
//! The fortress (Ice Mountain, 3007-3043 x 3490-3532) is web walking's black-knights no-go box, so only a *sturdy* bot
//! (an attack/strength/defence level ≥ 40: graph::Caps::fragile) can route inside, and `eligible` keeps the quest off the
//! others. Inside, web walking has the ladders and bkfortressdoor3, but not the quest's own links:
//! - the guard door (bkfortressdoor1, 3016,3514): from outside (south) only in the guard uniform, worn bronze med helm +
//!   iron chainbody; from inside it always opens;
//! - the secret walls (bksecretdoor 2341): 3016,3517 L0 (corridor → the ladder pocket) and 3030,3510 L1 (→ the hole room);
//! - the banquet door (bkfortressdoor2, 3020,3515): from the west the guard warns, "I don't care. I'm going in anyway."
//!   opens it (and the knights inside aggro).
//! So the bot finds which fortress pocket it stands in (`zone`: a flood of the collision map from its tile, doors closed)
//! and takes the next link toward where the stage needs it (`toward`), both ways: every pocket a bot can enter it can
//! leave (the hole room and the grill corridor have no other exit).
use super::{Do, Done, LocOp, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "fortress", step };

pub const AMIK: u16 = 608;
pub const AT_AMIK: (u8, i32, i32) = (2, 2960, 3336); // maps NPC: White Knights' Castle, 2nd floor
pub const PEKSA: u16 = 538; // helmetshop (Barbarian Village): stock1 bronze_med_helm → slot 0
pub const AT_PEKSA: (u8, i32, i32) = (0, 3076, 3429);
pub const WAYNE: u16 = 581; // chainmailshop (Falador): stock2 iron_chainbody → slot 1
pub const AT_WAYNE: (u8, i32, i32) = (0, 2973, 3312);
pub const BRONZE_MED_HELM: u16 = 1139;
pub const IRON_CHAINBODY: u16 = 1101;
pub const CABBAGE: u16 = 1965; // not magic_cabbage (1967, Draynor Manor): "This is the wrong sort of cabbage!"
const COINS: u16 = crate::ids::COINS;
/// enough for the helm and the chainbody at shop prices
const SHOP_COINS: u32 = 300;

pub const DOOR1: u16 = 2337; // bkfortressdoor1
pub const DOOR2: u16 = 2338; // bkfortressdoor2 (banquet)
pub const SECRET: u16 = 2341; // bksecretdoor
pub const GRILL: u16 = 2342; // witchgrill
pub const HOLE: u16 = 2336; // blackknighthole
pub const CABBAGE_PLANT: u16 = 1161; // op2 Pick (pickables.rs2), back in 70 ticks
/// the cabbage field just east of the fortress, outside the no-go box (maps LOC 1161)
pub const CABBAGE_AT: &[(u8, i32, i32)] = &[(0, 3050, 3503), (0, 3051, 3504), (0, 3052, 3505), (0, 3050, 3505), (0, 3052, 3503), (0, 3051, 3503)];

/// Where in the fortress a bot stands (see the module doc). Tiles verified with the collision map and live ops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone { Outside, AfterDoor1, BehindWall, Corridor, Banquet, L1Big, Hole, Chain }

const A_DOOR1_OUT: (i32, i32) = (3016, 3514); // outside, south of the guard door
const A_DOOR1_IN: (i32, i32) = (3016, 3515);
const A_WALL0_SOUTH: (i32, i32) = (3016, 3516);
const A_WALL0_NORTH: (i32, i32) = (3016, 3517);
const A_DOOR2_WEST: (i32, i32) = (3019, 3515);
const A_DOOR2_EAST: (i32, i32) = (3020, 3515);
const A_BANQUET: (u8, i32, i32) = (0, 3021, 3515);
const A_L1BIG: (u8, i32, i32) = (1, 3030, 3511);
const A_WALL1_NORTH: (i32, i32) = (3030, 3510);
const A_HOLE_ROOM: (i32, i32) = (3030, 3509);
const A_CORRIDOR: (u8, i32, i32) = (0, 3025, 3507); // the grill's tile, in the one-tile corridor behind the witch's lab
const A_BEHIND_WALL: (u8, i32, i32) = (0, 3016, 3518);

/// inside the fortress no-go box (any floor)
fn in_fortress(x: i32, z: i32) -> bool { (3007..=3043).contains(&x) && (3490..=3532).contains(&z) }

pub fn zone(w: &World) -> Zone {
    let Some((x, z, l)) = w.pos() else { return Zone::Outside };
    if !in_fortress(x, z) { return Zone::Outside; }
    let Some(g) = crate::webwalk::graph() else { return Zone::Outside };
    // the pocket we stand in (doors closed); the outdoor region is far bigger than any fortress room
    let mut seen = std::collections::HashSet::from([(x, z)]);
    let mut q = std::collections::VecDeque::from([(x, z)]);
    while let Some((cx, cz)) = q.pop_front() {
        if seen.len() > 300 { return Zone::Outside; }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if crate::webwalk::pathfinder::can_travel(&g.map, l, cx, cz, dx, dz, 0) && seen.insert((cx + dx, cz + dz)) { q.push_back((cx + dx, cz + dz)); }
        }
    }
    let has = |t: (i32, i32)| seen.contains(&t);
    match l {
        0 if has(A_DOOR1_IN) => Zone::AfterDoor1,
        0 if has((A_BEHIND_WALL.1, A_BEHIND_WALL.2)) => Zone::BehindWall,
        0 if has((A_CORRIDOR.1, A_CORRIDOR.2)) => Zone::Corridor,
        0 if has((A_BANQUET.1, A_BANQUET.2)) => Zone::Banquet,
        0 => Zone::Outside,
        1 if has(A_HOLE_ROOM) => Zone::Hole,
        1 if has((A_L1BIG.1, A_L1BIG.2)) => Zone::L1Big,
        _ => Zone::Chain,
    }
}

/// Only for a bot web walking lets into the black knights' box, with Sir Amik's 12 quest points.
pub fn eligible(w: &World) -> bool {
    !crate::webwalk::graph::Caps::of(w).fragile && w.varps.get(&101).copied().unwrap_or(0) >= 12
}

fn op(loc: u16, (x, z): (i32, i32), stand: (u8, i32, i32), land: (i32, i32)) -> Do {
    // one link: stand on its tile, op it, done once we stand where it puts us
    Do::OpLocLand { loc, op: 1, x, z, at: stand, land }
}

/// The next move from `z` toward `want` (Outside, Corridor or Hole); None = already there.
pub fn toward(z: Zone, want: Zone) -> Option<Do> {
    use Zone::*;
    if z == want { return None; }
    Some(match (z, want) {
        // in: the guard door (the uniform is worn by the caller), then the wall or the banquet door
        (Outside, _) => op(DOOR1, (3016, 3514), (0, A_DOOR1_OUT.0, A_DOOR1_OUT.1), A_DOOR1_IN),
        (AfterDoor1, Corridor) => op(SECRET, (3016, 3517), (0, A_WALL0_SOUTH.0, A_WALL0_SOUTH.1), A_WALL0_NORTH),
        (AfterDoor1, Hole) => Do::OpLocChoose { loc: DOOR2, op: 1, x: 3020, z: 3515, at: (0, A_DOOR2_WEST.0, A_DOOR2_WEST.1), choices: &["going in anyway"], land: A_DOOR2_EAST },
        (AfterDoor1, _) => op(DOOR1, (3016, 3514), (0, A_DOOR1_IN.0, A_DOOR1_IN.1), A_DOOR1_OUT),
        // the ladder side: web walking has its ladders and doors
        (BehindWall | Chain, Corridor) => Do::Travel { at: A_CORRIDOR, r: 0 },
        (BehindWall, _) => op(SECRET, (3016, 3517), (0, A_WALL0_NORTH.0, A_WALL0_NORTH.1), A_WALL0_SOUTH),
        (Chain | Corridor, _) => Do::Travel { at: A_BEHIND_WALL, r: 0 },
        // the banquet side
        (Banquet, Hole) => Do::Travel { at: A_L1BIG, r: 0 },
        (Banquet, _) => op(DOOR2, (3020, 3515), (0, A_DOOR2_EAST.0, A_DOOR2_EAST.1), A_DOOR2_WEST),
        (L1Big, Hole) => op(SECRET, (3030, 3510), A_L1BIG, A_HOLE_ROOM),
        (L1Big, _) => Do::Travel { at: A_BANQUET, r: 0 },
        (Hole, _) => op(SECRET, (3030, 3510), (1, A_HOLE_ROOM.0, A_HOLE_ROOM.1), A_WALL1_NORTH),
    })
}

fn wearing(w: &World, o: u16) -> bool { w.worn.count(o) > 0 }

/// the guard uniform, worn: from the bag, else bought (Peksa's helm, Wayne's chainbody), coins from the bank first
fn uniform(w: &World) -> Option<Do> {
    for (o, npc, at, slot) in [(BRONZE_MED_HELM, PEKSA, AT_PEKSA, 0), (IRON_CHAINBODY, WAYNE, AT_WAYNE, 1)] {
        if wearing(w, o) { continue; }
        if w.has(o) { return Some(Do::Wear { obj: o }); }
        if w.bank_seen && w.bank.count(o) > 0 { return Some(Do::Withdraw { obj: o, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
        if w.inv.count(COINS) < SHOP_COINS && !(w.bank_seen && w.bank.count(COINS) == 0) {
            return Some(Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR });
        }
        return Some(Do::Buy { npc, at, obj: o, slot });
    }
    None
}

fn step(stage: usize, w: &World) -> Do {
    let z = zone(w);
    match stage {
        // Sir Amik in Falador (out of the fortress first)
        0 | 3 => {
            if let Some(d) = toward(z, Zone::Outside) { return d; }
            Do::Talk { npc: AMIK, at: AT_AMIK, choices: &["I seek a quest!", "I laugh in the face of danger!"] }
        }
        // listen at the grill (the corridor), in uniform past the guard
        1 => {
            if z == Zone::Corridor { return op_grill(); }
            if z == Zone::Outside { if let Some(d) = uniform(w) { return d; } }
            toward(z, Zone::Corridor).unwrap_or_else(op_grill)
        }
        // a normal cabbage down the hole (picked outside, east of the fortress)
        2 => {
            if !w.has(CABBAGE) {
                if let Some(d) = toward(z, Zone::Outside) { return d; }
                return Do::OpLocAny { loc: CABBAGE_PLANT, op: 2, at: CABBAGE_AT, gives: CABBAGE };
            }
            if z == Zone::Hole {
                return Do::UseOnLocAt { obj: CABBAGE, loc: HOLE, x: 3031, z: 3507, at: (1, A_HOLE_ROOM.0, A_HOLE_ROOM.1), r: 1, done: Done::Lacks(CABBAGE) };
            }
            if z == Zone::Outside { if let Some(d) = uniform(w) { return d; } }
            toward(z, Zone::Hole).unwrap_or(Do::Done)
        }
        _ => Do::Done,
    }
}

fn op_grill() -> Do {
    // the grill is a wall decoration on the corridor's east wall: op it from its own tile; the witch's talk is a chat
    let steps: &'static [LocOp] = &[LocOp { loc: GRILL, x: 3025, z: 3507, op: 1, done: Done::Chat }];
    Do::Locs { at: A_CORRIDOR, r: 0, steps }
}

/// what the planner must not bank
pub const KEEP: &[u16] = &[BRONZE_MED_HELM, IRON_CHAINBODY, CABBAGE, COINS];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_both_ways() {
        use Zone::*;
        // every pocket has a move toward Outside, Corridor and Hole (or is there): nobody is stranded
        for z in [Outside, AfterDoor1, BehindWall, Corridor, Banquet, L1Big, Hole, Chain] {
            for want in [Outside, Corridor, Hole] {
                assert!(z == want || toward(z, want).is_some(), "{z:?} → {want:?}");
            }
        }
        assert!(matches!(toward(Outside, Hole), Some(Do::OpLocLand { loc: DOOR1, at: (0, 3016, 3514), land: (3016, 3515), .. })));
        assert!(matches!(toward(AfterDoor1, Hole), Some(Do::OpLocChoose { loc: DOOR2, .. })));
        assert!(matches!(toward(Hole, Outside), Some(Do::OpLocLand { loc: SECRET, at: (1, 3030, 3509), land: (3030, 3510), .. })));
        assert!(matches!(toward(Corridor, Outside), Some(Do::Travel { .. })));
    }

    #[test]
    fn stages_outside() {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.worn.slots = vec![None; 14];
        assert!(matches!(step(0, &w), Do::Talk { npc: AMIK, .. }));
        // no uniform, no coins in a bank never opened: coins first
        assert!(matches!(step(1, &w), Do::Withdraw { obj: COINS, .. }));
        w.inv.slots[0] = Some((COINS, 500));
        assert!(matches!(step(1, &w), Do::Buy { npc: PEKSA, obj: BRONZE_MED_HELM, .. }));
        w.inv.slots[1] = Some((BRONZE_MED_HELM, 1));
        assert!(matches!(step(1, &w), Do::Wear { obj: BRONZE_MED_HELM }));
        // stage 2 without a cabbage: pick one outside
        assert!(matches!(step(2, &w), Do::OpLocAny { loc: CABBAGE_PLANT, gives: CABBAGE, .. }));
        assert_eq!(step(4, &w), Do::Done);
    }
}
