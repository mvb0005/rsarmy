//! Draynor Manor's lever basement (Ernest the Chicken, content quest_haunted.rs2): seven rooms joined by doors that open
//! only for some lever states (`[oploc1,_haunted_door]` on the six bits of the server-side varp %ernestlever, which the
//! client never sees). A bot left anywhere but the ladder room is stuck: web walking can't open those doors (Eli Steel in
//! room 5 at 3102,9758: "no path … (24 tiles searched)", "RECOVER HELP: no known way down", 2026-11-18).
//!
//! The way out is a belief-state search. The bot keeps the set of lever states (of 64) consistent with what it has
//! seen: a pull says the lever's old position ("You pull lever A down": bit was 0, now 1), an inspect (op2) its current
//! one ("The lever is down": bit 1), and a door either walks us through (its condition holds) or says "This door is
//! locked." (it doesn't). Each think: inspect any lever in this room the set disagrees on, then take the first step of
//! the shortest plan (BFS over room × bits) that most states in the set agree on. Levers only toggle, so every
//! observation narrows the set and the bot converges on the true state.
//!
//! Rooms (flood fill of the web walking collision with doors closed, tests/manor_pockets.rs): the ladder room S (rooms
//! 7 and 8 joined), the oil room 9, 5, 6, 14 (rooms 1 and 4 joined), 2 and 3.
use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex};

use crate::exec::{Action, Cond};
use crate::world::World;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Room { S, Oil, R5, R6, R14, R2, R3 }
use Room::*;

/// (room, x0, x1, z0, z1) on level 0
use super::boxes::Area;
const S_BOX: Area = Area::room("manor::S", &[(0, 3100, 3118, 9745, 9757)], &[(0, 3116, 9754)]);
const OIL_BOX: Area = Area::room("manor::Oil", &[(0, 3090, 3099, 9753, 9757)], &[(0, 3092, 9755)]);
const R5_BOX: Area = Area::room("manor::R5", &[(0, 3100, 3104, 9758, 9762)], &[(0, 3102, 9760)]);
const R6_BOX: Area = Area::room("manor::R6", &[(0, 3096, 3099, 9758, 9762)], &[(0, 3097, 9760)]);
const R14_BOX: Area = Area::room("manor::R14", &[(0, 3105, 3112, 9758, 9767)], &[(0, 3108, 9760)]);
const R2_BOX: Area = Area::room("manor::R2", &[(0, 3100, 3104, 9763, 9767)], &[(0, 3102, 9765)]);
const R3_BOX: Area = Area::room("manor::R3", &[(0, 3096, 3099, 9763, 9767)], &[(0, 3097, 9765)]);
/// the basement's rooms (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&S_BOX, &OIL_BOX, &R5_BOX, &R6_BOX, &R14_BOX, &R2_BOX, &R3_BOX];
/// each room's box on level 0 (one rect each)
const ROOMS: [(Room, &Area); 7] = [(S, &S_BOX), (Oil, &OIL_BOX), (R5, &R5_BOX), (R6, &R6_BOX), (R14, &R14_BOX), (R2, &R2_BOX), (R3, &R3_BOX)];
fn bbox(r: Room) -> (i32, i32, i32, i32) { let b = ROOMS.iter().find(|b| b.0 == r).unwrap().1.rects[0]; (b.1, b.2, b.3, b.4) }

pub fn room_at(x: i32, z: i32, level: u8) -> Option<Room> {
    if level != 0 { return None; }
    ROOMS.iter().find(|(_, a)| a.has(x, z, level)).map(|b| b.0)
}
pub fn room_of(w: &World) -> Option<Room> { let (x, z, l) = w.pos()?; room_at(x, z, l) }

/// levers A..F = bits 0..5 (levera..leverf, param lever_index): (loc, x, z, room)
const LEVERS: [(u16, i32, i32, Room); 6] = [
    (146, 3108, 9745, S), (147, 3118, 9752, S), (148, 3112, 9760, R14), (149, 3108, 9767, R14), (150, 3097, 9767, R3), (151, 3096, 9765, R3),
];
const fn b(s: u8, i: u8) -> bool { s >> i & 1 == 1 }
/// the doors (loc, x, z, the two rooms) with `[oploc1,_haunted_door]`'s condition, same from either side
const DOORS: [(u16, i32, i32, Room, Room, fn(u8) -> bool); 9] = [
    (137, 3105, 9765, R14, R2, |s| !b(s, 0) && !b(s, 1) && b(s, 3) && b(s, 4) && b(s, 5)), // 1to2
    (138, 3100, 9765, R2, R3, |s| !b(s, 1) && b(s, 3) && b(s, 5)),                          // 2to3
    (139, 3105, 9760, R14, R5, |s| b(s, 0) && b(s, 1) && b(s, 3)),                          // 4to5
    (140, 3100, 9760, R5, R6, |s| b(s, 3)),                                                 // 5to6
    (141, 3100, 9755, S, Oil, |s| !b(s, 4) && b(s, 5)),                                     // 8to9
    (142, 3102, 9763, R2, R5, |s| !b(s, 0) && !b(s, 1) && b(s, 2) && b(s, 3) && !b(s, 4) && b(s, 5)), // 2to5
    (143, 3097, 9763, R3, R6, |s| !b(s, 1) && b(s, 3) && !b(s, 5)),                         // 3to6
    (144, 3108, 9758, R14, S, |s| b(s, 0) && b(s, 1) && !b(s, 2) && !b(s, 3) && !b(s, 4) && !b(s, 5)), // 4to7
    (145, 3102, 9758, R5, S, |s| (!b(s, 2) && b(s, 3)) || (!b(s, 0) && !b(s, 1) && b(s, 2) && b(s, 3) && !b(s, 4) && b(s, 5))), // 5to8
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Step { Inspect(usize), Pull(usize), Door(usize) }

/// Shortest plan from (room, state) to `goal`: its first step, or None (already there, or no way at all).
pub fn first_step(room: Room, s: u8, goal: Room) -> Option<Step> {
    if room == goal { return None; }
    let mut prev: HashMap<(Room, u8), ((Room, u8), Step)> = HashMap::new();
    let mut q = VecDeque::from([(room, s)]);
    let start = (room, s);
    while let Some((r, st)) = q.pop_front() {
        let mut next: Vec<((Room, u8), Step)> = vec![];
        for (i, l) in LEVERS.iter().enumerate() { if l.3 == r { next.push(((r, st ^ (1 << i)), Step::Pull(i))); } }
        for (i, d) in DOORS.iter().enumerate() {
            if (d.3 == r || d.4 == r) && (d.5)(st) { next.push(((if d.3 == r { d.4 } else { d.3 }, st), Step::Door(i))); }
        }
        for (n, step) in next {
            if n == start || prev.contains_key(&n) { continue; }
            prev.insert(n, ((r, st), step));
            if n.0 == goal {
                // walk back to the first step
                let mut cur = n;
                loop { let (p, st) = prev[&cur]; if p == start { return Some(st); } cur = p; }
            }
            q.push_back(n);
        }
    }
    None
}

#[derive(Clone, Copy)]
struct Belief { mask: u64, pending: Option<(Step, Room, u64)> }
static BELIEF: LazyLock<Mutex<HashMap<String, Belief>>> = LazyLock::new(Default::default);

fn keep(mask: u64, f: impl Fn(u8) -> bool) -> u64 { (0..64u8).filter(|s| mask >> s & 1 == 1 && f(*s)).fold(0, |m, s| m | 1 << s) }
fn toggle(mask: u64, bit: usize) -> u64 { (0..64u8).filter(|s| mask >> s & 1 == 1).fold(0, |m, s| m | 1 << (s ^ (1 << bit))) }
/// the last message after `seq` containing `needle`
fn last_msg<'a>(w: &'a World, seq: u64, needle: &str) -> Option<&'a str> {
    w.recent.iter().rev().find(|(s, m)| *s > seq && m.contains(needle)).map(|(_, m)| m.as_str())
}

/// Narrow the belief by what the last step showed.
fn observe(bel: &mut Belief, w: &World, room: Room) {
    let Some((step, from, seq)) = bel.pending.take() else { return };
    match step {
        Step::Inspect(i) => match last_msg(w, seq, "The lever is") {
            Some(m) => { let down = m.contains("down"); bel.mask = keep(bel.mask, |s| b(s, i as u8) == down); }
            None => {}
        },
        Step::Pull(i) => match last_msg(w, seq, "You pull lever") {
            // "You pull lever A down": it was up (bit 0) and is now down (bit 1)
            Some(m) => { let now_down = m.contains("down"); bel.mask = keep(toggle(bel.mask, i), |s| b(s, i as u8) == now_down); }
            // no answer: it may or may not have toggled
            None => { bel.mask |= toggle(bel.mask, i); }
        },
        Step::Door(i) => {
            let d = &DOORS[i];
            let other = if d.3 == from { d.4 } else { d.3 };
            if room == other { bel.mask = keep(bel.mask, d.5); }
            else if last_msg(w, seq, "This door is locked").is_some() { bel.mask = keep(bel.mask, |s| !(d.5)(s)); }
        }
    }
}

fn action(step: Step, room: Room) -> Action {
    match step {
        Step::Inspect(i) => { let l = LEVERS[i]; Action::OpLoc { op: 2, id: l.0, x: l.1, z: l.2, until: Cond::Msg("The lever is"), timeout: 15, resend: 10 } }
        Step::Pull(i) => { let l = LEVERS[i]; Action::OpLoc { op: 1, id: l.0, x: l.1, z: l.2, until: Cond::Msg("You hear a clunk"), timeout: 15, resend: 10 } }
        Step::Door(i) => {
            let d = DOORS[i];
            let (x0, x1, z0, z1) = bbox(room);
            Action::OpLoc { op: 1, id: d.0, x: d.1, z: d.2, until: Cond::Any(vec![Cond::Msg("This door is locked"), Cond::OutsideBox(x0, x1, z0, z1)]), timeout: 15, resend: 10 }
        }
    }
}

/// The next action toward `goal` for a bot in the basement, or None (not in a basement room, already in `goal`, or no
/// lever state it could be in leaves a way: then it holds).
pub fn toward(name: &str, w: &World, goal: Room) -> Option<Vec<Action>> {
    let room = room_of(w)?;
    let mut all = BELIEF.lock().unwrap();
    let bel = all.entry(name.to_string()).or_insert(Belief { mask: u64::MAX, pending: None });
    observe(bel, w, room);
    if room == goal { return None; }
    if bel.mask == 0 { bel.mask = u64::MAX; } // contradicted (a missed message): start over
    // states with a way to the goal from here
    let live = keep(bel.mask, |s| first_step(room, s, goal).is_some());
    let live = if live == 0 { bel.mask } else { live };
    // a lever in this room the belief disagrees on: look at it first (op2 changes nothing)
    let unknown = LEVERS.iter().enumerate().find(|(i, l)| l.3 == room && keep(live, |s| b(s, *i as u8)) != 0 && keep(live, |s| !b(s, *i as u8)) != 0);
    let step = if let Some((i, _)) = unknown { Step::Inspect(i) } else {
        let mut votes: HashMap<Step, u32> = HashMap::new();
        for s in (0..64u8).filter(|s| live >> s & 1 == 1) { if let Some(st) = first_step(room, s, goal) { *votes.entry(st).or_default() += 1; } }
        // no state leaves a way: try every door here in turn (a door's result still teaches us something)
        match votes.into_iter().max_by_key(|(st, n)| (*n, matches!(st, Step::Door(_)))) {
            Some((st, _)) => st,
            None => {
                let doors: Vec<usize> = DOORS.iter().enumerate().filter(|(_, d)| d.3 == room || d.4 == room).map(|(i, _)| i).collect();
                Step::Door(doors[(w.frames as usize / 30) % doors.len()])
            }
        }
    };
    bel.pending = Some((step, room, w.msg_seq));
    Some(vec![action(step, room)])
}

/// Out of the basement: to the ladder room, then up the ladder (it lands in the hidden room, whose own exit is the lever).
pub fn escape(name: &str, w: &World) -> Option<Vec<Action>> {
    match room_of(w)? {
        S => Some(vec![Action::OpLoc { op: 1, id: 132, x: 3117, z: 9754, until: Cond::Near(3092, 3361, 1), timeout: 30, resend: 10 }]),
        _ => toward(name, w, S),
    }
}

/// forget a bot's belief (it left the basement)
pub fn forget(name: &str) { BELIEF.lock().unwrap().remove(name); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_cover_eli() {
        assert_eq!(room_at(3102, 9758, 0), Some(R5));
        assert_eq!(room_at(3116, 9754, 0), Some(S));
        assert_eq!(room_at(3094, 9755, 0), Some(Oil));
    }

    #[test]
    fn plans_from_the_known_puzzle() {
        // from the ladder room with all levers up: the oil room is reachable (the puzzle exists)
        assert!(first_step(S, 0, Oil).is_some());
        // room 5 with D down (bit 3): 5to8 opens when C is up
        assert_eq!(first_step(R5, 0b001000, S), Some(Step::Door(8)));
        // room 5 with D up: every door of room 5 needs D down, no way out
        assert_eq!(first_step(R5, 0, S), None);
    }

    #[test]
    fn belief_narrows_on_door_results() {
        let m = keep(u64::MAX, |s| DOORS[3].5(s)); // 5to6 opened: D is down
        assert!((0..64u8).filter(|s| m >> s & 1 == 1).all(|s| b(s, 3)));
        // pull D from a known state 0b001000 ("up": it's now 0)
        let after = keep(toggle(1u64 << 0b001000, 3), |s| !b(s, 3));
        assert_eq!(after, 1u64 << 0);
    }

    #[test]
    fn every_state_in_every_room_converges_or_is_known_stuck() {
        // from any room and state with a way to S, following first_step reaches S within 40 steps
        for r in [Oil, R5, R6, R14, R2, R3] {
            for s in 0..64u8 {
                let (mut room, mut st, mut n) = (r, s, 0);
                while let Some(step) = first_step(room, st, S) {
                    match step {
                        Step::Pull(i) => st ^= 1 << i,
                        Step::Door(i) => { let d = DOORS[i]; room = if d.3 == room { d.4 } else { d.3 }; }
                        Step::Inspect(_) => unreachable!(),
                    }
                    n += 1;
                    assert!(n < 40, "{r:?} {s:06b} loops");
                }
                assert!(room == S || first_step(r, s, S).is_none());
            }
        }
    }
}
