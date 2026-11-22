//! Sheep Herder (questlist:sheepherder). Content: scripts/quests/quest_sheepherder/ (councillor_halgrive.rs2,
//! doctor_orbon.rs2, diseased_sheep.rs2, sheepherder_furnace.rs2, sheepherder_gate.rs2, sheepherder_journal.rs2).
//!
//! `%sheepherderquest` 0 → 1 (Halgrive: the poisoned feed) → 2 (Orbon: 100 coins for the plague jacket and trousers)
//! → complete (Halgrive, once `%sheepherdervar` bits 0..12 = 7020: every sheep incinerated). The journal stages that
//! read as the highest match are 0 → 2 → 4 → 5 (stages 1 and 3 are lines that later states repeat).
//!
//! The disposal (stage 4), per sheep 1..4 (each journal line says where it stands):
//! - herd it into the pen: op1 (Prod) with the jacket and trousers worn and the cattle prod wielded moves the sheep one
//!   tile in the direction player → sheep (`coord_direction`: the dominant axis), and a prod of a sheep already standing
//!   in the gate zone (x 2592..=2594, z 3360..=3363, the zone checked *before* its move) jumps it into the pen;
//! - inside the pen: poisoned feed on it → it dies and drops its bones; the bones into the furnace.
//! The pen (x 2595..=2609, z 3351..=3364) is a pocket: its gate (a custom loc, not a webwalk door) teleports us across.
//! The cattle prod lies inside it (m40_52 OBJ). Each colour has three copies near its spawn; any one of them counts.
//! A prod sets the sheep's mode to none; its 10-30 tick ai timer puts it back into wander (towards its spawn), so the
//! herding re-reads the sheep every think and pushes again.
use super::{db, journal_text, Do, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "sheepherder", step };

pub const HALGRIVE: u16 = 289;
pub const ORBON: u16 = 290;
/// plaguesheep_1..4
pub const SHEEP: [u16; 4] = [292, 293, 294, 295];
/// sheepbonesa..d
pub const BONES: [u16; 4] = [280, 281, 282, 283];
pub const PROD: u16 = 278;
pub const FEED: u16 = 279;
pub const JACKET: u16 = 284;
pub const TROUSERS: u16 = 285;
pub const FURNACE: u16 = 165;
/// plaguesheep_gatel at (2594,3362) (plaguesheep_gater is at (2594,3361))
pub const GATE: u16 = 166;
pub const GATE_XZ: (i32, i32) = (2594, 3362);
pub const OUTSIDE_GATE: (u8, i32, i32) = (0, 2593, 3362);
pub const INSIDE_GATE: (u8, i32, i32) = (0, 2595, 3362);
/// map spawns (m40_51 / m40_52 NPC, LOC and OBJ sections)
pub const AT_HALGRIVE: (u8, i32, i32) = (0, 2617, 3299);
pub const AT_ORBON: (u8, i32, i32) = (0, 2614, 3306);
pub const AT_FURNACE: (u8, i32, i32) = (0, 2605, 3360);
pub const PROD_SPOTS: &[(i32, i32)] = &[(2604, 3357)];
pub const SPAWNS: [&[(i32, i32)]; 4] = [
    &[(2609, 3344), (2610, 3343), (2610, 3345)],
    &[(2621, 3367), (2622, 3366), (2623, 3367)],
    &[(2560, 3389), (2561, 3388), (2561, 3390)],
    &[(2610, 3391), (2611, 3390), (2612, 3391)],
];
pub const KEEP: &[u16] = &[crate::ids::COINS, FEED, PROD, JACKET, TROUSERS, 280, 281, 282, 283];
const ORD: [&str; 4] = ["first", "second", "third", "fourth"];

/// inside the pen (sheepherder_in_pen)
use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&PEN];
pub const PEN: Area = Area::room("sheepherder::in_pen", &[(0, 2595, 2609, 3351, 3364)], &[INSIDE_GATE, (0, 2604, 3359)]);
pub fn in_pen(x: i32, z: i32) -> bool { PEN.has(x, z, 0) }
/// a prod of a sheep standing here jumps it into the pen (sheepherder_pen_gate)
pub fn in_gate_zone(x: i32, z: i32) -> bool { (2592..=2594).contains(&x) && (3360..=3363).contains(&z) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheepState { Free, Penned, Bones, Done }

/// Each sheep's state from the (normalised) journal.
pub fn states(t: &str) -> [SheepState; 4] {
    let all = t.contains("i should return to councillor halgrive");
    let mut s = [SheepState::Free; 4];
    for (i, o) in ORD.iter().enumerate() {
        s[i] = if all || t.contains(&format!("i have killed the {o} sheep and incinerated its bones")) { SheepState::Done }
            else if t.contains(&format!("i have killed the {o} sheep now i must incinerate its bones")) { SheepState::Bones }
            else if t.contains(&format!("i have herded the {o} sheep to the pen")) { SheepState::Penned }
            else { SheepState::Free };
    }
    s
}

fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => outside(w, Do::Talk { npc: HALGRIVE, at: AT_HALGRIVE, choices: &["What's wrong?", "I can do that for you."] }),
        1 | 2 => outside(w, orbon(w)),
        3 | 4 => dispose(w),
        _ => Do::Done,
    }
}

/// Dr Orbon's suit: 100 coins
fn orbon(w: &World) -> Do {
    if w.inv.count(crate::ids::COINS) < 100 { return Do::Withdraw { obj: crate::ids::COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
    Do::Talk { npc: ORBON, at: AT_ORBON, choices: &["Ok, I'll take it."] }
}

fn dispose(w: &World) -> Do {
    let t = db().map(|d| journal_text(w, d)).unwrap_or_default();
    let st = states(&t);
    if st.iter().all(|s| *s == SheepState::Done) { return outside(w, Do::Talk { npc: HALGRIVE, at: AT_HALGRIVE, choices: &[] }); }
    // the feed (Halgrive gives another), the suit (worn: the gate and the sheep refuse us without it), the prod (wielded)
    if !w.has(FEED) { return outside(w, Do::Talk { npc: HALGRIVE, at: AT_HALGRIVE, choices: &[] }); }
    for o in [JACKET, TROUSERS] {
        if w.worn.count(o) == 0 { return if w.has(o) { Do::Wear { obj: o } } else { outside(w, orbon(w)) }; }
    }
    if w.worn.count(PROD) == 0 {
        return if w.has(PROD) { Do::Wear { obj: PROD } } else { inside(w, Do::Take { obj: PROD, spots: PROD_SPOTS }) };
    }
    // bones in hand go into the furnace first (one sheep of a colour at a time: the sheep refuses a second set)
    if let Some(i) = (0..4).find(|i| st[*i] != SheepState::Done && w.has(BONES[*i])) {
        return inside(w, Do::UseOnLoc { obj: BONES[i], loc: FURNACE, at: AT_FURNACE });
    }
    let i = (0..4).find(|i| st[*i] != SheepState::Done).unwrap_or(0);
    let d = Do::Sheep { npc: SHEEP[i], bones: BONES[i], spawns: SPAWNS[i] };
    match st[i] {
        SheepState::Free => outside(w, d),
        _ if lost(w, i) || free_in_view(w, i) => outside(w, d),
        _ => inside(w, d),
    }
}

/// Penned (or killed) by the journal, but at the pen there is neither that sheep in it nor its bones on the ground: the
/// penned copy is temporary (`npc_add(.., 150)`: 90 s) and any Steel's feed kills any penned sheep of its colour, while
/// the varp bit stays set. Herd another one (the prod only refuses a disposed colour). Waiting in the pen for it was a
/// livelock: Pip Steel 600 s at 2595,3362, Tam Steel "20 actions in 300 s" (2026-11-22). Decided only at the pen (inside,
/// or at the gate outside, both in view of the pen's sheep spots) so the two sides of the gate agree.
fn lost(w: &World, i: usize) -> bool {
    let Some((x, z)) = me(w) else { return false };
    near_pen(x, z) && !w.npcs.list.iter().any(|n| n.ntype == SHEEP[i] && in_pen(n.x, n.z)) && w.nearest_obj(&[BONES[i]]).is_none()
}

/// Away from the pen, a sheep of this colour in view outside it is the one to herd, whatever the journal says. `lost` can
/// only be decided at the pen, so at the sheep's spawn (not near the pen) a Penned colour sent us back to the gate, and
/// the gate (lost) sent us to the spawn again: Ivo Steel walked 2593,3362 <-> 2613,3348 for 23 min (2026-11-22).
fn free_in_view(w: &World, i: usize) -> bool {
    let Some((x, z)) = me(w) else { return false };
    !near_pen(x, z) && w.npcs.list.iter().any(|n| n.ntype == SHEEP[i] && !in_pen(n.x, n.z))
}

fn near_pen(x: i32, z: i32) -> bool { in_pen(x, z) || (x - OUTSIDE_GATE.1).abs().max((z - OUTSIDE_GATE.2).abs()) <= 3 }

fn me(w: &World) -> Option<(i32, i32)> { w.pos().filter(|p| p.2 == 0).map(|p| (p.0, p.1)) }

/// `d` from inside the pen: across the gate first
fn inside(w: &World, d: Do) -> Do {
    match me(w) {
        Some((x, z)) if in_pen(x, z) => d,
        _ => Do::OpLocLand { loc: GATE, op: 1, x: GATE_XZ.0, z: GATE_XZ.1, at: OUTSIDE_GATE, land: (INSIDE_GATE.1, INSIDE_GATE.2) },
    }
}

/// `d` from outside the pen: out through the gate first
fn outside(w: &World, d: Do) -> Do {
    match me(w) {
        Some((x, z)) if in_pen(x, z) => Do::OpLocLand { loc: GATE, op: 1, x: GATE_XZ.0, z: GATE_XZ.1, at: INSIDE_GATE, land: GATE_XZ },
        _ => d,
    }
}

// ---- herding: a push field over the farmland north of Ardougne
const BOX: (i32, i32, i32, i32) = (2540, 3320, 2650, 3420);
const DIRS: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

/// a tile something can stand on: entered from one of its neighbours. `ok(x, z, dx, dz)` only checks the move *out of*
/// (x, z), so a blocked tile (a fence post, a tree) passed as the spot behind a sheep: qsh6 walked at (2612,3348) for
/// minutes, a tile no path reaches (2026-11-19)
fn stand_ok(x: i32, z: i32, ok: &dyn Fn(i32, i32, i32, i32) -> bool) -> bool { DIRS.iter().any(|(dx, dz)| ok(x - dx, z - dz, *dx, *dz)) }

/// Push distance to the gate zone for every tile in BOX: the prods a sheep standing there needs (cardinal pushes only;
/// each needs the tile behind the sheep free for us, with no wall between us and it). u16::MAX = unreachable.
fn field(ok: &dyn Fn(i32, i32, i32, i32) -> bool) -> Vec<u16> {
    let (x0, z0, x1, z1) = BOX;
    let (wd, ht) = ((x1 - x0 + 1) as usize, (z1 - z0 + 1) as usize);
    let idx = |x: i32, z: i32| -> Option<usize> {
        ((x0..=x1).contains(&x) && (z0..=z1).contains(&z)).then(|| (z - z0) as usize * wd + (x - x0) as usize)
    };
    let mut dist = vec![u16::MAX; wd * ht];
    let mut q = std::collections::VecDeque::new();
    for x in 2592..=2594 { for z in 3360..=3363 { if let Some(i) = idx(x, z) { dist[i] = 0; q.push_back((x, z)); } } }
    while let Some((tx, tz)) = q.pop_front() {
        let dt = dist[idx(tx, tz).unwrap()];
        for (dx, dz) in DIRS {
            // the sheep was at n and a push by (dx, dz) moved it to t; we stood at p, behind it
            let (nx, nz) = (tx - dx, tz - dz);
            let (px, pz) = (nx - dx, nz - dz);
            let Some(ni) = idx(nx, nz) else { continue };
            if dist[ni] != u16::MAX || in_pen(nx, nz) { continue; }
            if !ok(nx, nz, dx, dz) || !ok(px, pz, dx, dz) || !stand_ok(px, pz, ok) || !stand_ok(nx, nz, ok) { continue; }
            dist[ni] = dt + 1;
            q.push_back((nx, nz));
        }
    }
    dist
}

/// Where to stand to push the sheep at `s` one tile towards the gate zone (or, standing in it, over the gate): the tile
/// behind it. None: no way from here (a pocket, or outside BOX).
pub fn push_from(s: (i32, i32), ok: &dyn Fn(i32, i32, i32, i32) -> bool) -> Option<(i32, i32)> {
    let (x0, z0, x1, _) = BOX;
    let wd = (x1 - x0 + 1) as i32;
    let f = field(ok);
    let at = |x: i32, z: i32| -> u16 {
        if !(BOX.0..=BOX.2).contains(&x) || !(BOX.1..=BOX.3).contains(&z) { return u16::MAX; }
        f[((z - z0) * wd + (x - x0)) as usize]
    };
    if in_gate_zone(s.0, s.1) {
        // any push will do: the zone is checked before the sheep moves
        return DIRS.iter().map(|(dx, dz)| (s.0 - dx, s.1 - dz, *dx, *dz)).find(|(px, pz, dx, dz)| ok(*px, *pz, *dx, *dz) && stand_ok(*px, *pz, ok)).map(|(px, pz, _, _)| (px, pz));
    }
    let here = at(s.0, s.1);
    if here == u16::MAX { return None; }
    DIRS.iter()
        .filter(|(dx, dz)| at(s.0 + dx, s.1 + dz) < here && ok(s.0, s.1, *dx, *dz) && ok(s.0 - dx, s.1 - dz, *dx, *dz) && stand_ok(s.0 - dx, s.1 - dz, ok))
        .min_by_key(|(dx, dz)| at(s.0 + dx, s.1 + dz))
        .map(|(dx, dz)| (s.0 - dx, s.1 - dz))
}

/// the live map's step check (level 0)
pub fn step_ok(x: i32, z: i32, dx: i32, dz: i32) -> bool {
    crate::webwalk::graph().is_some_and(|g| crate::webwalk::render::step_ok(g, 0, x, z, dx, dz))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_states() {
        let t = "i have killed the first sheep and incinerated its bones i have killed the second sheep now i must incinerate its bones \
                 i have herded the third sheep to the pen now i must kill it safely i must find the fourth sheep and herd it to the pen";
        assert_eq!(states(t), [SheepState::Done, SheepState::Bones, SheepState::Penned, SheepState::Free]);
        assert_eq!(states("i should return to councillor halgrive to collect the reward"), [SheepState::Done; 4]);
    }

    #[test]
    fn open_field_pushes_toward_the_gate() {
        // no walls: a sheep east of the zone is pushed west (we stand east of it)
        let open = |_: i32, _: i32, _: i32, _: i32| true;
        assert_eq!(push_from((2600, 3340), &open).map(|p| p.0 > 2600 || p.1 < 3340), Some(true));
        // in the zone: any push jumps it
        assert!(push_from((2593, 3361), &open).is_some());
    }

    fn at(x: i32, z: i32, items: &[(u16, u32)], worn: &[u16]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.worn.slots = vec![None; 14];
        for (i, o) in worn.iter().enumerate() { w.worn.slots[i] = Some((*o, 1)); }
        w.me.pos = Some((x, z, 0));
        w
    }
    const TOWN: (i32, i32) = (2615, 3302);
    const PEN: (i32, i32) = (2600, 3358);

    #[test]
    fn sheepherder_steps() {
        let coins = (crate::ids::COINS, 200);
        assert!(matches!(step(0, &at(TOWN.0, TOWN.1, &[], &[])), Do::Talk { npc: HALGRIVE, .. }));
        // in the pen: out through the gate first
        assert!(matches!(step(0, &at(PEN.0, PEN.1, &[], &[])), Do::OpLocLand { loc: GATE, .. }));
        // Orbon's suit costs 100: coins first
        assert!(matches!(step(2, &at(TOWN.0, TOWN.1, &[], &[])), Do::Withdraw { obj: crate::ids::COINS, .. }));
        assert!(matches!(step(2, &at(TOWN.0, TOWN.1, &[coins], &[])), Do::Talk { npc: ORBON, .. }));
        // disposal: lost the feed → Halgrive again; the suit worn; the prod from inside the pen, wielded
        assert!(matches!(step(4, &at(TOWN.0, TOWN.1, &[], &[])), Do::Talk { npc: HALGRIVE, .. }));
        assert!(matches!(step(4, &at(TOWN.0, TOWN.1, &[(FEED, 1), (JACKET, 1), (TROUSERS, 1)], &[])), Do::Wear { obj: JACKET }));
        assert!(matches!(step(4, &at(TOWN.0, TOWN.1, &[(FEED, 1), coins], &[])), Do::Talk { npc: ORBON, .. }), "lost the suit: buy another");
        let suit = [JACKET, TROUSERS];
        assert!(matches!(step(4, &at(TOWN.0, TOWN.1, &[(FEED, 1)], &suit)), Do::OpLocLand { loc: GATE, .. }), "prod: into the pen");
        assert!(matches!(step(4, &at(PEN.0, PEN.1, &[(FEED, 1)], &suit)), Do::Take { obj: PROD, .. }));
        assert!(matches!(step(4, &at(PEN.0, PEN.1, &[(FEED, 1), (PROD, 1)], &suit)), Do::Wear { obj: PROD }));
        let kit = [JACKET, TROUSERS, PROD];
        // bones in hand: the furnace (inside); else herd the first sheep (outside)
        assert!(matches!(step(4, &at(PEN.0, PEN.1, &[(FEED, 1), (BONES[0], 1)], &kit)), Do::UseOnLoc { obj: 280, loc: FURNACE, .. }));
        assert!(matches!(step(4, &at(PEN.0, PEN.1, &[(FEED, 1)], &kit)), Do::OpLocLand { loc: GATE, .. }), "herding: out of the pen");
        assert!(matches!(step(4, &at(TOWN.0, TOWN.1, &[(FEED, 1)], &kit)), Do::Sheep { npc: 292, bones: 280, .. }));
        assert_eq!(step(5, &at(TOWN.0, TOWN.1, &[], &[])), Do::Done);
    }

    fn sheep(w: &mut World, ntype: u16, x: i32, z: i32) {
        w.npcs.list.push(rs_proto::npc::Npc { nid: 9, ntype, x, z, anim: 0, anim_n: 0, face: 0xffff });
    }

    #[test]
    fn a_penned_sheep_gone_is_herded_again() {
        let kit = [JACKET, TROUSERS, PROD];
        let penned = "i have herded the first sheep to the pen now i must kill it safely";
        assert_eq!(states(penned)[0], SheepState::Penned);
        let pick = |w: &World| {
            let st = states(penned);
            let i = (0..4).find(|i| st[*i] != SheepState::Done).unwrap();
            if st[i] != SheepState::Free && lost(w, i) { outside(w, Do::Sheep { npc: SHEEP[i], bones: BONES[i], spawns: SPAWNS[i] }) }
            else { inside(w, Do::Sheep { npc: SHEEP[i], bones: BONES[i], spawns: SPAWNS[i] }) }
        };
        // in the pen, no sheep of ours in it: out through the gate to herd another
        let w = at(INSIDE_GATE.1, INSIDE_GATE.2, &[(FEED, 1)], &kit);
        assert!(lost(&w, 0));
        assert!(matches!(pick(&w), Do::OpLocLand { loc: GATE, land: GATE_XZ, .. }));
        // at the gate outside, none in the pen: herd (not back in)
        let w = at(OUTSIDE_GATE.1, OUTSIDE_GATE.2, &[(FEED, 1)], &kit);
        assert!(matches!(pick(&w), Do::Sheep { npc: 292, .. }));
        // our sheep in the pen: in to feed it, from either side
        let mut w = at(OUTSIDE_GATE.1, OUTSIDE_GATE.2, &[(FEED, 1)], &kit);
        sheep(&mut w, SHEEP[0], 2596, 3362);
        assert!(!lost(&w, 0));
        assert!(matches!(pick(&w), Do::OpLocLand { loc: GATE, land: (2595, 3362), .. }));
        // another colour's sheep in the pen doesn't count; a sheep of ours outside the pen doesn't either
        let mut w = at(INSIDE_GATE.1, INSIDE_GATE.2, &[(FEED, 1)], &kit);
        sheep(&mut w, SHEEP[1], 2596, 3362);
        sheep(&mut w, SHEEP[0], 2590, 3366);
        assert!(lost(&w, 0));
        // far from the pen: walk to it first (the sheep there can't be seen from here)
        let w = at(TOWN.0, TOWN.1, &[(FEED, 1)], &kit);
        assert!(!lost(&w, 0));
    }

    #[test]
    fn a_penned_colour_seen_at_its_spawn_is_herded_not_left() {
        // Ivo Steel: the gate said lost -> walk to the spawn; at the spawn (far from the pen) the journal's Penned sent
        // him back to the gate: a 23 min ping-pong. A sheep of the colour in view outside the pen is herded.
        let kit = [JACKET, TROUSERS, PROD];
        let mut w = at(2613, 3348, &[(FEED, 1)], &kit);
        assert!(!lost(&w, 0) && !free_in_view(&w, 0));
        sheep(&mut w, SHEEP[0], 2610, 3345);
        assert!(free_in_view(&w, 0));
        // at the gate, the same sheep outside is not "in view": the pen decides
        let mut g = at(OUTSIDE_GATE.1, OUTSIDE_GATE.2, &[(FEED, 1)], &kit);
        sheep(&mut g, SHEEP[0], 2600, 3340);
        assert!(!free_in_view(&g, 0));
    }

    #[test]
    fn a_vanished_herded_sheep_waits_for_the_jump() {
        // the sheep we pushed jumped the gate (deleted outside, re-added in the pen): wait for the message, don't walk
        // back to its spawn for another copy (qsh6, twice)
        let w = at(2593, 3362, &[(FEED, 1)], &[JACKET, TROUSERS, PROD]);
        let mut run = super::super::Run::new(&QUEST);
        run.herd = Some(77);
        let d = Do::Sheep { npc: SHEEP[0], bones: BONES[0], spawns: SPAWNS[0] };
        let p = super::super::act(&mut run, &w, &std::collections::HashMap::new(), "Sheep Herder", d);
        assert!(matches!(p, super::super::Plan::Act(ref v) if matches!(v[..], [crate::exec::Action::Wait { until: crate::exec::Cond::Msg("jumps over the gate"), .. }])), "{p:?}");
        assert_eq!(run.herd, None);
    }

    #[test]
    fn a_prod_that_moved_nothing_avoids_its_target() {
        // we prodded the sheep at 2600,3366 from 2601,3366 (towards 2599,3366); next think it's still there: that tile is
        // taken (a Steel on it), so it's avoided, with a log note, instead of the same prod again
        let mut w = at(2601, 3366, &[(FEED, 1)], &[JACKET, TROUSERS, PROD]);
        sheep(&mut w, SHEEP[0], 2600, 3366);
        let mut run = super::super::Run::new(&QUEST);
        run.herd = Some(9);
        run.pushed = Some((9, (2600, 3366), (2599, 3366)));
        let d = Do::Sheep { npc: SHEEP[0], bones: BONES[0], spawns: SPAWNS[0] };
        let _ = super::super::act(&mut run, &w, &std::collections::HashMap::new(), "Sheep Herder", d);
        assert!(run.herd_block.iter().any(|(p, _)| *p == (2599, 3366)));
        assert_eq!(run.notes.len(), 1);
        if crate::webwalk::graph().is_some() {
            assert!(run.pushed.is_none_or(|(_, _, tg)| tg != (2599, 3366)), "{:?}", run.pushed);
        }
        // it moved: nothing blocked
        let mut run2 = super::super::Run::new(&QUEST);
        run2.pushed = Some((9, (2601, 3366), (2600, 3366)));
        let d = Do::Sheep { npc: SHEEP[0], bones: BONES[0], spawns: SPAWNS[0] };
        let _ = super::super::act(&mut run2, &w, &std::collections::HashMap::new(), "Sheep Herder", d);
        assert!(run2.herd_block.is_empty() && run2.notes.is_empty());
    }

    /// Every spawn has a push path into the gate zone on the real map (skipped without map data)
    #[test]
    fn spawns_herd_to_the_gate() {
        if crate::webwalk::graph().is_none() { return; }
        for (i, sp) in SPAWNS.iter().enumerate() {
            let mut s = sp[0];
            let mut n = 0;
            while !in_gate_zone(s.0, s.1) {
                let p = push_from(s, &step_ok).unwrap_or_else(|| panic!("sheep {} stuck at {s:?} after {n} pushes", i + 1));
                s = (s.0 + (s.0 - p.0), s.1 + (s.1 - p.1));
                n += 1;
                assert!(n < 400, "sheep {} loops", i + 1);
            }
            eprintln!("sheep {}: {n} pushes", i + 1);
        }
    }
}
