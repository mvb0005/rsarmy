//! Priest in Peril (questlist:priestperil). Content: quest_priestperil (temple doors, the cell, the coffin, the monks)
//! + area_mausoleum (the trapdoor, the dog, the monuments, the well, Drezel downstairs) + area_varrock king_roald.rs2.
//!
//! The places are pockets web walking can't enter or leave: the temple's doors are locked until stage 4 and are quest
//! doors after ("special" in doors.json), the mausoleum is down a generic trapdoor (open, then climb: not a transport),
//! and its two metal gates open from stage 5 / 8. Inside each pocket web walking routes fine (the temple's stairs, the
//! mausoleum's rooms), so a step names the pocket it happens in and `toward` walks the gates in between:
//!
//!   Cell ─ cell door ─ Temple ─ temple door ─ Outside ─ trapdoor (down) / ladder (up) ─ North ─ gate 1 ─ Monuments ─ gate 2 ─ Drezel
//!
//! The iron key hides under one of seven monuments, chosen per player (monuments.rs2: a seed in %priestperilvar the
//! client never sees). The golden key on the wrong one: "Nothing interesting happens."; on the right one it is swapped.
//! So the step tries all seven in one chain, each link done on the key gone or that message.
use super::{Do, Done, Link, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "priestperil", step };

pub const KING_ROALD: u16 = 648;
pub const AT_ROALD: (u8, i32, i32) = (0, 3222, 3476);
/// Drezel in the temple's cell (floor 2), and Drezel downstairs by the well (area_mausoleum drezel.rs2)
pub const DREZEL: u16 = 1048;
pub const AT_DREZEL: (u8, i32, i32) = (2, 3417, 3489);
pub const DREZEL_DOWN: u16 = 1049;
pub const AT_DREZEL_DOWN: (u8, i32, i32) = (0, 3440, 9895);
pub const GUARD_DOG: u16 = 1047;
pub const AT_DOG: (u8, i32, i32) = (0, 3405, 9902);
/// priestperilevilmonk3: the one that drops the golden key for whoever fought it (evil_monks.rs2 ai_queue3)
pub const MONK_KEY: u16 = 1046;
pub const AT_MONKS: (u8, i32, i32) = (0, 3413, 3489);

pub const TEMPLE_DOOR: u16 = 3489; // priestperiltempledoorl at (3408,3489): its wall is on the east edge
pub const CELL_DOOR: u16 = 3463; // pip_prisondoor (2,3415,3489): wall on the east edge, the cell is x >= 3416
pub const COFFIN: u16 = 3480; // priestperil_coffin_noanim (2,3413,3486), 1x2
pub const GATE1: u16 = 3444; // pip_underground_door1 (3405,9895): wall on the south edge, open from stage 5
pub const GATE2: u16 = 3445; // pip_underground_door2 (3431,9897): wall on the east edge, open from stage 8
pub const WELL: u16 = 3485; // priestperil_well (3423,9890): bucket_empty → bucket_murkywater
pub const TRAPDOOR: u16 = 1568; // general_use trapdoors.rs2: op1 opens (→ 1570 for 500 ticks)
pub const TRAPDOOR_OPEN: u16 = 1570; // op1 climbs down: telejump to our tile + 6400 z
pub const AT_TRAPDOOR: (i32, i32) = (3405, 3507);
/// priestperil_grave_base1..7 and their tiles (webwalk locs.json)
pub const MONUMENTS: [(u16, i32, i32); 7] = [(3493, 3416, 9890), (3494, 3423, 9895), (3495, 3428, 9890), (3496, 3423, 9884),
    (3497, 3427, 9894), (3498, 3427, 9885), (3499, 3418, 9894)];

pub const GOLD_KEY: u16 = 2944;
pub const IRON_KEY: u16 = 2945;
pub const MURKY_WATER: u16 = 2953;
pub const BLESSED_WATER: u16 = 2954;
pub const BUCKET: u16 = 1925;
pub const ESSENCE: u16 = crate::ids::ESSENCE;
/// Lumbridge General Store's bucket (cook.rs: lumbridge.inv generalshop1, slot 3)
const LUMBRIDGE_BUCKET_SLOT: usize = 3;

pub const KEEP: &[u16] = &[crate::ids::COINS, GOLD_KEY, IRON_KEY, MURKY_WATER, BLESSED_WATER, BUCKET, ESSENCE, super::prince::PICKAXE];

/// The pockets along the one way through (see the module doc), in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Area { Cell, Temple, Outside, North, Monuments, Drezel }

use super::boxes::Area as Box_;
const DREZEL_RECT: super::boxes::Rect = (0, 3432, 3446, 9875, 9912);
const NORTH_RECT: super::boxes::Rect = (0, 3395, 3408, 9895, 9912);
/// the top floor east of the cell door is all cell: qpp1 freed Drezel standing at (3416,3492), read as the temple, and
/// tried the temple door from inside the cell ("no path … 28 tiles searched")
const CELL_RECT: super::boxes::Rect = (2, 3416, 3421, 3480, 3496);
pub const DREZEL_BOX: Box_ = Box_::room("priestperil::Drezel", &[DREZEL_RECT], &[AT_DREZEL_DOWN]);
pub const NORTH_BOX: Box_ = Box_::room("priestperil::North", &[NORTH_RECT], &[AT_DOG]);
pub const MONUMENTS_BOX: Box_ = Box_::room("priestperil::Monuments", &[(0, 3395, 3446, 9875, 9912)], &[(0, 3419, 9889)]).minus(&[DREZEL_RECT, NORTH_RECT]);
pub const CELL_BOX: Box_ = Box_::room("priestperil::Cell", &[CELL_RECT], &[AT_DREZEL]);
pub const TEMPLE_BOX: Box_ = Box_::region("priestperil::Temple",
    // level 0: the hall x 3409..3420 z 3484..3493, its corners on z 3483 and 3494, and the nooks at x 3408 by the west
    // doors; not the entrance porches outside its north and south walls (x 3412..3415, and 3418,3483) (quest::boxes,
    // 2026-11-22; the old test took in z 3483..3494 whole)
    &[(0, 3409, 3420, 3484, 3493), (0, 3409, 3411, 3483, 3483), (0, 3416, 3417, 3483, 3483), (0, 3409, 3411, 3494, 3494),
      (0, 3416, 3420, 3494, 3494), (0, 3408, 3408, 3491, 3492), (0, 3408, 3408, 3485, 3486), (1, 3409, 3421, 3480, 3496),
      (1, 3408, 3408, 3491, 3492), (1, 3408, 3408, 3485, 3486), (2, 3408, 3408, 3491, 3492), (2, 3408, 3408, 3485, 3486), (2, 3409, 3421, 3480, 3496), (3, 3409, 3421, 3480, 3496)],
    &[AT_MONKS], "the temple's floors, joined by stairs").minus(&[CELL_RECT]);
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Box_] = &[&DREZEL_BOX, &NORTH_BOX, &MONUMENTS_BOX, &CELL_BOX, &TEMPLE_BOX];

pub fn area(w: &World) -> Area {
    for (b, a) in [(&DREZEL_BOX, Area::Drezel), (&NORTH_BOX, Area::North), (&MONUMENTS_BOX, Area::Monuments), (&CELL_BOX, Area::Cell), (&TEMPLE_BOX, Area::Temple)] {
        if b.at(w) { return a; }
    }
    Area::Outside
}

/// In a pocket web walking can't leave (not North: its ladder up is a transport). quest::mod's bank rules wait.
pub fn in_pocket(w: &World) -> bool { matches!(area(w), Area::Cell | Area::Temple | Area::Monuments | Area::Drezel) }

/// The next gate toward `to`, or None once there (the step then travels inside the pocket as usual).
pub fn toward(w: &World, to: Area) -> Option<Do> {
    let a = area(w);
    if a == to { return None; }
    Some(if a < to {
        match a {
            Area::Cell => Do::OpLocLand { loc: CELL_DOOR, op: 1, x: 3415, z: 3489, at: (2, 3416, 3489), land: (3415, 3489) },
            Area::Temple => Do::OpLocLand { loc: TEMPLE_DOOR, op: 1, x: 3408, z: 3489, at: (0, 3409, 3489), land: (3408, 3489) },
            Area::Outside => trapdoor(w),
            Area::North => Do::OpLocLand { loc: GATE1, op: 1, x: 3405, z: 9895, at: (0, 3405, 9895), land: (3405, 9894) },
            Area::Monuments | Area::Drezel => Do::OpLocLand { loc: GATE2, op: 1, x: 3431, z: 9897, at: (0, 3431, 9897), land: (3432, 9897) },
        }
    } else {
        match a {
            Area::Drezel => Do::OpLocLand { loc: GATE2, op: 1, x: 3431, z: 9897, at: (0, 3432, 9897), land: (3431, 9897) },
            Area::Monuments => Do::OpLocLand { loc: GATE1, op: 1, x: 3405, z: 9895, at: (0, 3405, 9894), land: (3405, 9895) },
            // up the ladder: web walking knows it (ladder_from_cellar)
            Area::North => Do::Travel { at: (0, 3405, 3505), r: 2 },
            Area::Outside => Do::OpLocLand { loc: TEMPLE_DOOR, op: 1, x: 3408, z: 3489, at: (0, 3408, 3489), land: (3409, 3489) },
            Area::Temple | Area::Cell => Do::OpLocLand { loc: CELL_DOOR, op: 1, x: 3415, z: 3489, at: (2, 3415, 3489), land: (3416, 3489) },
        }
    })
}

/// Down the trapdoor: open it, then climb (another bot may have left it open: World.locs shows the open one)
fn trapdoor(w: &World) -> Do {
    if w.loc_changed(AT_TRAPDOOR.0, AT_TRAPDOOR.1) == Some(TRAPDOOR_OPEN) {
        return Do::Chain(&[Link::OpLoc { loc: TRAPDOOR_OPEN, op: 1, at: (0, 3405, 3507), until: Until::Near(3405, 9906, 3) }]);
    }
    Do::Chain(&[
        Link::OpLoc { loc: TRAPDOOR, op: 1, at: (0, 3405, 3507), until: Until::Msg("The trapdoor opens") },
        Link::OpLoc { loc: TRAPDOOR_OPEN, op: 1, at: (0, 3405, 3507), until: Until::Near(3405, 9906, 3) },
    ])
}

/// Other quests' Steels stranded in a pocket (STUCK here, the next quest's trip fails "no path"): one gate out per plan.
pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
    use crate::exec::{Action, Cond};
    let op = |id: u16, x: i32, z: i32, land: (i32, i32)| Action::OpLoc { op: 1, id, x, z, until: Cond::Near(land.0, land.1, 0), timeout: 30, resend: 10 };
    Some(match area(w) {
        Area::Cell => vec![op(CELL_DOOR, 3415, 3489, (3415, 3489))],
        Area::Temple if w.pos().is_some_and(|p| p.2 > 0) => vec![Action::Travel(crate::webwalk::render::Goal::near(0, 3409, 3489, 0))],
        Area::Temple => vec![op(TEMPLE_DOOR, 3408, 3489, (3408, 3489))],
        Area::Monuments => vec![op(GATE1, 3405, 9895, (3405, 9895))],
        Area::Drezel => vec![op(GATE2, 3431, 9897, (3431, 9897))],
        Area::Outside | Area::North => return None,
    })
}

/// in `to` first, then `then`
fn at(w: &World, to: Area, then: Do) -> Do { toward(w, to).unwrap_or(then) }

/// an empty bucket: held, banked, or Lumbridge's general store
fn bucket(w: &World) -> Do {
    let booth = crate::ids::LOC_BANK_BOOTH_DRAYNOR;
    if !w.bank_seen || w.bank.count(BUCKET) > 0 { return Do::Withdraw { obj: BUCKET, booth }; }
    Do::Buy { npc: super::vampire::LUMBRIDGE_SHOPKEEPER, at: super::vampire::AT_LUMBRIDGE_SHOP, obj: BUCKET, slot: LUMBRIDGE_BUCKET_SLOT }
}

/// The golden key on each monument in turn: the right one swaps it (gone), a wrong one says so
fn monuments() -> Do {
    const fn link(i: usize) -> Link {
        Link::UseOnLoc { obj: GOLD_KEY, loc: MONUMENTS[i].0, at: (0, MONUMENTS[i].1, MONUMENTS[i].2), until: Until::LacksOrMsg(GOLD_KEY, "Nothing interesting happens") }
    }
    const ALL: [Link; 7] = [link(0), link(1), link(2), link(3), link(4), link(5), link(6)];
    Do::Chain(&ALL)
}

/// Stages (quests.json): 0 start (Roald), 1 knock (the fake Drezel), 2 the dog, 3 back to Roald, 4 the real Drezel,
/// 5 the key, 6 the vampire, 7 Drezel freed, 8 meet downstairs, 9 the fifty essence, 10 complete.
fn step(stage: usize, w: &World) -> Do {
    let has = |o: u16| w.has(o);
    match stage {
        0 => at(w, Area::Outside, Do::Talk { npc: KING_ROALD, at: AT_ROALD, choices: &["Sure."] }),
        // knock-at talks only from the door's own tile (temple_doors.rs2 check_axis) and moves nobody: OpLocTalk, done when
        // the chat closes. An OpLocChoose with land == at was done before the knock was sent, so it never knocked: Ada, Gus,
        // Kit, Vic Steel stood on (3408,3489) re-reading the journal into a LIVELOCK (2026-11-22)
        1 => at(w, Area::Outside, Do::OpLocTalk { loc: TEMPLE_DOOR, op: 2, x: 3408, z: 3489, at: (0, 3408, 3489),
            choices: &["Roald sent me", "Sure."] }),
        2 => at(w, Area::North, Do::Clear { npc: GUARD_DOG, at: AT_DOG, r: 8 }),
        3 => at(w, Area::Outside, Do::Talk { npc: KING_ROALD, at: AT_ROALD, choices: &[] }),
        // talk to Drezel through the cell door (trapped_drezel.rs2 oploc2): the same stand-still chat as the knock
        4 => at(w, Area::Temple, Do::OpLocTalk { loc: CELL_DOOR, op: 2, x: 3415, z: 3489, at: (2, 3415, 3489),
            choices: &["Tell me anyway", "Yes."] }),
        5 => {
            // the iron key in hand: into the temple, onto the cell door
            if has(IRON_KEY) {
                return at(w, Area::Temple, Do::UseOnLocAt { obj: IRON_KEY, loc: CELL_DOOR, x: 3415, z: 3489, at: (2, 3415, 3489), r: 0, done: Done::Lacks(IRON_KEY) });
            }
            // the golden key: down to the monuments
            if has(GOLD_KEY) { return at(w, Area::Monuments, monuments()); }
            // neither: a monk in the temple drops it for whoever fights him
            at(w, Area::Temple, Do::Kill { npc: MONK_KEY, at: AT_MONKS, drop: GOLD_KEY })
        }
        6 => {
            // blessed water on the coffin (outside the cell)
            if has(BLESSED_WATER) {
                return at(w, Area::Temple, Do::UseOnLocAt { obj: BLESSED_WATER, loc: COFFIN, x: 3413, z: 3486, at: (2, 3414, 3487), r: 2, done: Done::Lacks(BLESSED_WATER) });
            }
            // the Salve's murky water from the well: Drezel blesses it when we talk to him with it
            if has(MURKY_WATER) { return at(w, Area::Cell, Do::Talk { npc: DREZEL, at: AT_DREZEL, choices: &[] }); }
            if has(BUCKET) {
                return at(w, Area::Monuments, Do::UseOnLocAt { obj: BUCKET, loc: WELL, x: 3423, z: 9890, at: (0, 3423, 9891), r: 1, done: Done::Has(MURKY_WATER) });
            }
            at(w, Area::Outside, bucket(w))
        }
        7 => at(w, Area::Cell, Do::Talk { npc: DREZEL, at: AT_DREZEL, choices: &[] }),
        8 => at(w, Area::Drezel, Do::Talk { npc: DREZEL_DOWN, at: AT_DREZEL_DOWN, choices: &[] }),
        9 => {
            // essence out of the mine: to Drezel downstairs, who takes all of it (drezel.rs2, 50 in all)
            if w.inv.count(ESSENCE) > 0 && w.region() != crate::world::Region::Mine {
                return at(w, Area::Drezel, Do::Talk { npc: DREZEL_DOWN, at: AT_DREZEL_DOWN, choices: &[] });
            }
            // none (or still mining): a pickaxe, then Aubury's mine (every Steel did Rune Mysteries)
            if let Some(t) = toward(w, Area::Outside).filter(|_| area(w) != Area::North) { return t; }
            if let Some(d) = super::prince::pickaxe(w) { return d; }
            Do::Essence { keep: 0 }
        }
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_pos(l: u8, x: i32, z: i32, items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.me.pos = Some((x, z, l));
        w
    }

    #[test]
    fn areas_and_gates() {
        assert_eq!(area(&at_pos(0, 3407, 3489, &[])), Area::Outside);
        assert_eq!(area(&at_pos(0, 3410, 3489, &[])), Area::Temple);
        assert_eq!(area(&at_pos(2, 3414, 3489, &[])), Area::Temple);
        assert_eq!(area(&at_pos(2, 3417, 3489, &[])), Area::Cell);
        assert_eq!(area(&at_pos(2, 3416, 3492, &[])), Area::Cell);
        assert_eq!(area(&at_pos(0, 3405, 9902, &[])), Area::North);
        assert_eq!(area(&at_pos(0, 3416, 9891, &[])), Area::Monuments);
        assert_eq!(area(&at_pos(0, 3440, 9895, &[])), Area::Drezel);
        // outside → the dog: down the trapdoor; the dog's room → Roald: up the ladder (web walking)
        assert!(matches!(toward(&at_pos(0, 3407, 3500, &[]), Area::North), Some(Do::Chain(_))));
        assert!(matches!(toward(&at_pos(0, 3405, 9902, &[]), Area::Outside), Some(Do::Travel { .. })));
        // Drezel downstairs from the cell: out of the cell first
        assert!(matches!(toward(&at_pos(2, 3417, 3489, &[]), Area::Drezel), Some(Do::OpLocLand { loc: CELL_DOOR, .. })));
        assert!(toward(&at_pos(0, 3416, 9891, &[]), Area::Monuments).is_none());
        assert!(in_pocket(&at_pos(0, 3416, 9891, &[])) && !in_pocket(&at_pos(0, 3405, 9902, &[])));
    }

    #[test]
    fn knocks_are_talks_not_lands() {
        // standing on the knock tile, the step must still knock: OpLocChoose's land == at finished before the op (LIVELOCK)
        assert!(matches!(step(1, &at_pos(0, 3408, 3489, &[])), Do::OpLocTalk { loc: TEMPLE_DOOR, op: 2, x: 3408, z: 3489, at: (0, 3408, 3489), .. }));
        assert!(matches!(step(4, &at_pos(2, 3415, 3489, &[])), Do::OpLocTalk { loc: CELL_DOOR, op: 2, x: 3415, z: 3489, .. }));
    }

    #[test]
    fn key_then_monuments_then_cell() {
        // stage 5 in the temple with nothing: kill the key monk
        assert!(matches!(step(5, &at_pos(0, 3410, 3489, &[])), Do::Kill { npc: MONK_KEY, drop: GOLD_KEY, .. }));
        // golden key, in the monument room: try the monuments
        assert!(matches!(step(5, &at_pos(0, 3416, 9891, &[(GOLD_KEY, 1)])), Do::Chain(ls) if ls.len() == 7));
        // iron key, upstairs in the temple: onto the cell door
        assert!(matches!(step(5, &at_pos(2, 3414, 3489, &[(IRON_KEY, 1)])), Do::UseOnLocAt { obj: IRON_KEY, loc: CELL_DOOR, .. }));
    }

    #[test]
    fn essence_loop() {
        // essence held outside the mine: back down to Drezel (the first gate from outside is the trapdoor)
        assert!(matches!(step(9, &at_pos(0, 3253, 3401, &[(ESSENCE, 1)])), Do::Chain(_)));
        // none, in Drezel's room: out toward the mine
        assert!(matches!(step(9, &at_pos(0, 3440, 9895, &[])), Do::OpLocLand { loc: GATE2, .. }));
    }

    #[test]
    fn essence_in_the_mine() {
        use crate::exec::{Action, Cond};
        use crate::ids::{ESSENCE_ROCKS, LOC_ESSENCE_ROCK, LOC_MINE_PORTAL};
        let pick = super::super::prince::PICKAXE;
        // in the mine with a pickaxe: the essence step
        let w = at_pos(0, ESSENCE_ROCKS[0].0 + 3, ESSENCE_ROCKS[0].1, &[(pick, 1)]);
        assert_eq!(step(9, &w), Do::Essence { keep: 0 });
        // room left: the nearest rock until full; a full pack: the portal out
        let act = |w: &World| super::super::act(&mut super::super::Run::new(&QUEST), w, &std::collections::HashMap::new(), "Priest in Peril", Do::Essence { keep: 0 });
        let p = act(&w);
        assert!(matches!(p, super::super::Plan::Act(ref v) if matches!(v[..], [Action::OpLoc { id: LOC_ESSENCE_ROCK, until: Cond::Any(_), .. }])), "{p:?}");
        let full: Vec<(u16, u32)> = std::iter::once((pick, 1)).chain(std::iter::repeat((ESSENCE, 1)).take(27)).collect();
        let p = act(&at_pos(0, ESSENCE_ROCKS[0].0 + 3, ESSENCE_ROCKS[0].1, &full));
        assert!(matches!(p, super::super::Plan::Act(ref v) if matches!(v[..], [Action::OpLoc { id: LOC_MINE_PORTAL, .. }])), "{p:?}");
    }
}
