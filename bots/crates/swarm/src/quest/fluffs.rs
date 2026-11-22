//! Gertrude's Cat (questlist:fluffs). Content: scripts/areas/area_varrock/scripts/gertrude.rs2 (Gertrude: start and the
//! reward), quests/quest_fluffs/scripts/quest_fluffs.rs2 (Shilop/Wilough take 100 coins, the lumber mill's broken
//! fence, Fluffs takes a bucket of milk then a doogle sardine, six kitten crates — one per player, %fluffs_crate,
//! random — and the kitten back to Fluffs).
//! Stages (quests.json): 0 not started, 1 started, 2 paid the boy, 3 gave milk, 4 gave the sardine, 5 rescued,
//! 6 complete.
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use super::{Do, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "fluffs", step };

pub const GERTRUDE: u16 = 780;
pub const SHILOP: u16 = 781;
pub const FLUFFS: u16 = 759; // gertrudescat
pub const CRATE: u16 = 767; // kittens_mew: the crates are npcs
pub const FENCE: u16 = 2618; // gertrudefence
pub const MILK: u16 = 1927;
pub const BUCKET: u16 = 1925;
pub const SARDINE: u16 = 327; // raw_sardine
pub const DOOGLE: u16 = 1573; // doogleleaves
pub const SEASONED: u16 = 1552; // seasoned_sardine
pub const KITTENS: u16 = 1554; // gertrudekittens
pub const COW: u16 = super::cook::COW;
const GERRANT: u16 = crate::fleet::NPC_GERRANT;

/// map spawns (maps/*.jm2)
pub const AT_GERTRUDE: (u8, i32, i32) = (0, 3151, 3410); // m49_53 15,18
pub const AT_SHILOP: (u8, i32, i32) = (0, 3221, 3434); // m50_53 21,42 (Wilough 21,43)
pub const AT_FLUFFS: (u8, i32, i32) = (1, 3306, 3512); // m51_54 1 42,56: the mill's upper floor
pub const AT_GERRANT: (u8, i32, i32) = (0, 3013, 3225); // m47_50 5,25, Port Sarim
/// port_sarim.inv fishingshop: stock9 raw_sardine → slot 8
pub const GERRANT_SARDINE_SLOT: usize = 8;
pub const DOOGLE_SPOTS: &[(i32, i32)] = &[(3151, 3399), (3152, 3399), (3152, 3401), (3156, 3401), (3157, 3400)]; // m49_53 OBJ
/// the six kittens_mew crates (m51_54 NPC; the content's %fluffs_crate coords)
pub const CRATES: &[(u8, i32, i32)] = &[(0, 3305, 3500), (0, 3310, 3499), (0, 3307, 3507), (0, 3303, 3506), (0, 3298, 3514), (0, 3311, 3511)];
/// the broken fence (m51_54 LOC 41,37 shape 10): from the south it lands on the fence tile, inside the mill
pub const FENCE_AT: (i32, i32) = (3305, 3493);

/// carried through the quest
pub const KEEP: &[u16] = &[crate::ids::COINS, MILK, BUCKET, SARDINE, DOOGLE, SEASONED, KITTENS];

/// Inside the lumber mill's fenced yard (or its upper floor): the broken fence is the only way in or out.
use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&MILL];
/// The ground floor is the fenced yard's tiles (quest::boxes `fit`, 2026-11-22): the old box x 3290..3320 z 3493..3520
/// took in 159 tiles outside the fence at its corners and cut off the yard's east side (x 3321..3325)
pub const MILL: Area = Area::region("fluffs::in_mill", &[
    (0, 3300, 3313, 3493, 3493), (0, 3299, 3314, 3494, 3494), (0, 3298, 3315, 3495, 3495), (0, 3297, 3316, 3496, 3496),
    (0, 3296, 3317, 3497, 3497), (0, 3296, 3318, 3498, 3498), (0, 3296, 3319, 3499, 3499), (0, 3296, 3320, 3500, 3500),
    (0, 3296, 3321, 3501, 3501), (0, 3295, 3322, 3502, 3502), (0, 3294, 3323, 3503, 3503), (0, 3293, 3324, 3504, 3504),
    (0, 3293, 3325, 3505, 3512), (0, 3294, 3325, 3513, 3513), (0, 3295, 3324, 3514, 3514), (0, 3296, 3323, 3515, 3515),
    (0, 3297, 3322, 3516, 3516), (0, 3298, 3316, 3517, 3517),
    (1, 3290, 3325, 3493, 3520), (2, 3290, 3325, 3493, 3520), (3, 3290, 3325, 3493, 3520),
], &[(0, 3305, 3494), AT_FLUFFS], "the yard, the mill and its upper floor");
pub fn in_mill(w: &World) -> bool { MILL.at(w) }

/// The mill's ladder (laddertop 1746 at 3310,3509 on the upper floor). Climbing down lands on the tile below wherever
/// we stood (ladders.rs2: movecoord(coord, 0, -1, 0)), so stand on 3309,3509 first: it's the tile we climbed up from.
/// From elsewhere web walking's own descent landed qgc1 on 3307,3508, boxed in by a kitten crate (kittens_mew
/// blockwalk=all, which web walking's static map can't see): "walk 16 → 3305,3494" never moved.
pub const LADDERTOP: u16 = 1746;
/// the ground-floor tile under the ladder (climbing up from it lands on AT_LADDER_UP)
pub const LADDER_FOOT: (i32, i32) = (3309, 3509);
const AT_LADDER_UP: (u8, i32, i32) = (1, 3309, 3509);
fn down() -> Do {
    Do::Locs { at: AT_LADDER_UP, r: 0, steps: &[super::LocOp { loc: LADDERTOP, x: 3310, z: 3509, op: 1, done: super::Done::Level(0) }] }
}
/// The yard's ground floor is crowded with the kitten crates, npcs with blockwalk=all. The server pathfinds a player
/// click ignoring npcs but each step is refused by one, so a click across the yard stops in front of a crate: qgc2 from
/// the ladder foot 3309,3509 toward the fence stopped on 3307,3508 (the crate on 3307,3507) every time. So: our own
/// breadth-first path over web walking's static map with the crate tiles blocked, clicked HOP tiles at a time (a short
/// click is walked as planned). Returns the tiles to click, in order, from `here` to within `r` of `to` (empty: already there).
pub fn yard_path(here: (i32, i32), to: (i32, i32), r: i32) -> Option<Vec<(i32, i32)>> {
    use std::collections::{HashMap, VecDeque};
    const HOP: usize = 3;
    let g = crate::webwalk::graph()?;
    let crate_at = |x: i32, z: i32| CRATES.iter().any(|(_, cx, cz)| (*cx, *cz) == (x, z));
    let inside = |x: i32, z: i32| MILL.has(x, z, 0);
    let goal = |x: i32, z: i32| (x - to.0).abs().max((z - to.1).abs()) <= r;
    let mut prev: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
    let mut q = VecDeque::from([here]);
    prev.insert(here, here);
    let mut end = None;
    while let Some((x, z)) = q.pop_front() {
        if goal(x, z) { end = Some((x, z)); break; }
        for (dx, dz) in [(0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let n = (x + dx, z + dz);
            if prev.contains_key(&n) || !inside(n.0, n.1) || crate_at(n.0, n.1) { continue; }
            // a diagonal cuts past both orthogonal tiles: neither may be a crate
            if dx != 0 && dz != 0 && (crate_at(x + dx, z) || crate_at(x, z + dz)) { continue; }
            if !crate::webwalk::render::step_ok(g, 0, x, z, dx, dz) { continue; }
            prev.insert(n, (x, z));
            q.push_back(n);
        }
    }
    let mut path = vec![end?];
    while let Some(&p) = prev.get(path.last()?) { if p == *path.last()? { break; } path.push(p); }
    path.reverse(); // here .. end
    // the server re-pathfinds every click with its own route (npcs ignored), so near a crate click one tile at a time:
    // a 3-tile click from 3307,3508 took the diagonal past the crate on 3307,3507 and never moved
    // every tile near a crate is a click of its own; elsewhere every HOP-th tile and the end
    let near_crate = |(x, z): (i32, i32)| CRATES.iter().any(|(_, cx, cz)| (cx - x).abs().max((cz - z).abs()) <= 2);
    let mut hops = vec![];
    let mut since = 0;
    for (i, p) in path.iter().enumerate().skip(1) {
        since += 1;
        if near_crate(*p) || near_crate(path[i - 1]) || since >= HOP || i == path.len() - 1 { hops.push(*p); since = 0; }
    }
    Some(hops)
}
/// upstairs in the mill (Fluffs' floor)
fn upstairs(w: &World) -> bool { in_mill(w) && w.pos().is_some_and(|p| p.2 == 1) }

/// Into the yard over the fence: from the tile south of it (the content teleports us to the start tile and walks).
fn over_fence_in() -> Do {
    Do::OpLocLand { loc: FENCE, op: 1, x: FENCE_AT.0, z: FENCE_AT.1, at: (0, FENCE_AT.0, FENCE_AT.1 - 1), land: FENCE_AT }
}

/// Out of the mill: down the ladder first if upstairs, then over the fence.
fn leave(w: &World) -> Do { if upstairs(w) { down() } else { over_fence_out() } }

/// Out of the yard over the fence (from inside: the content starts on the fence tile and lands south of it).
pub fn over_fence_out() -> Do {
    Do::OpLocLand { loc: FENCE, op: 1, x: FENCE_AT.0, z: FENCE_AT.1, at: (0, FENCE_AT.0, FENCE_AT.1 + 1), land: (FENCE_AT.0, FENCE_AT.1 - 1) }
}

/// Out of the yard as executor actions, whatever quest the bot is on (quest::role): web walking knows no way out of
/// the fenced yard, so a Steel left inside would fail every trip. To the fence's inside tile (the yard and the upper
/// floor route there), then over it.
pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
    use crate::exec::{Action, Cond};
    if !in_mill(w) { return None; }
    if upstairs(w) {
        return Some(vec![
            Action::Travel(crate::webwalk::render::Goal::near(AT_LADDER_UP.0, AT_LADDER_UP.1, AT_LADDER_UP.2, 0)),
            Action::OpLoc { op: 1, id: LADDERTOP, x: 3310, z: 3509, until: Cond::Level(0), timeout: 20, resend: 6 },
        ]);
    }
    Some(vec![
        Action::Travel(crate::webwalk::render::Goal::near(0, FENCE_AT.0, FENCE_AT.1 + 1, 0)),
        Action::OpLoc { op: 1, id: FENCE, x: FENCE_AT.0, z: FENCE_AT.1, until: Cond::Near(FENCE_AT.0, FENCE_AT.1 - 1, 0), timeout: 30, resend: 10 },
    ])
}

/// player id → (crate index being searched, message seq when it was chosen). "You find nothing." after the choice
/// moves on to the next crate; the right one gives the kittens.
static SEARCH: LazyLock<Mutex<HashMap<u16, (usize, u64)>>> = LazyLock::new(Default::default);

fn next_crate(w: &World) -> Do {
    let key = w.pid.unwrap_or(0);
    let mut m = SEARCH.lock().unwrap();
    let e = m.entry(key).or_insert((0, w.msg_seq));
    if w.msg_since(e.1, "You find nothing") { *e = ((e.0 + 1) % CRATES.len(), w.msg_seq); }
    Do::OpNpcNear { npc: CRATE, op: 1, at: CRATES[e.0], gives: KITTENS, msg: "You find nothing" }
}

/// A bucket of milk: a held bucket on a cow; a bucket from the Lumbridge general store first.
fn milk(w: &World) -> Do {
    if w.has(BUCKET) { return Do::UseOnNpc { obj: BUCKET, npc: COW, at: super::cook::AT_COWS, gives: MILK }; }
    Do::Buy { npc: super::vampire::LUMBRIDGE_SHOPKEEPER, at: super::vampire::AT_LUMBRIDGE_SHOP, obj: BUCKET, slot: super::cook::LUMBRIDGE_BUCKET_SLOT }
}

/// The doogle sardine: a raw sardine from Gerrant, doogle leaves from behind Gertrude's house, rubbed together.
fn sardine(w: &World) -> Do {
    if w.has(SEASONED) { return Do::Done; }
    if !w.has(SARDINE) { return Do::Buy { npc: GERRANT, at: AT_GERRANT, obj: SARDINE, slot: GERRANT_SARDINE_SLOT }; }
    if !w.has(DOOGLE) { return Do::Take { obj: DOOGLE, spots: DOOGLE_SPOTS }; }
    Do::Combine { obj: DOOGLE, onto: SARDINE, choices: &[], gives: SEASONED }
}

fn step(stage: usize, w: &World) -> Do {
    let coins = w.inv.count(crate::ids::COINS);
    match stage {
        0 => Do::Talk { npc: GERTRUDE, at: AT_GERTRUDE, choices: &["Well, I suppose I could."] },
        // 100 coins for the boys: the bank's, else the treasury's (Withdraw plans NeedCoins once the bank has none)
        1 if coins < 100 => Do::Withdraw { obj: crate::ids::COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR },
        1 => Do::Talk { npc: SHILOP, at: AT_SHILOP, choices: &["What will make you tell me?", "Okay then, I'll pay."] },
        // milk first, then into the yard and up to Fluffs
        2 if !w.has(MILK) && in_mill(w) => leave(w),
        2 if !w.has(MILK) => milk(w),
        2 if !in_mill(w) => over_fence_in(),
        2 => Do::UseOnNpcOnce { npc: FLUFFS, obj: MILK, at: AT_FLUFFS, r: 6 },
        3 if !w.has(SEASONED) && in_mill(w) => leave(w),
        3 if !w.has(SEASONED) => sardine(w),
        3 if !in_mill(w) => over_fence_in(),
        3 => Do::UseOnNpcOnce { npc: FLUFFS, obj: SEASONED, at: AT_FLUFFS, r: 6 },
        // the kitten: search the crates (ground floor), then hand it to Fluffs upstairs
        4 if !in_mill(w) => over_fence_in(),
        4 if !w.has(KITTENS) && upstairs(w) => down(),
        4 if !w.has(KITTENS) => next_crate(w),
        4 => Do::UseOnNpcOnce { npc: FLUFFS, obj: KITTENS, at: AT_FLUFFS, r: 6 },
        5 if in_mill(w) => leave(w),
        5 => Do::Talk { npc: GERTRUDE, at: AT_GERTRUDE, choices: &[] },
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, z: i32, items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.me.pos = Some((x, z, 0));
        w.bank_seen = true;
        w
    }

    #[test]
    fn fluffs_order() {
        assert!(matches!(step(0, &at(3200, 3400, &[])), Do::Talk { npc: GERTRUDE, .. }));
        assert!(matches!(step(1, &at(3200, 3400, &[(crate::ids::COINS, 150)])), Do::Talk { npc: SHILOP, .. }));
        assert!(matches!(step(1, &at(3200, 3400, &[(crate::ids::COINS, 5)])), Do::Withdraw { obj: crate::ids::COINS, .. }));
        // milk: a bucket, then the cow, then over the fence, then Fluffs
        assert!(matches!(step(2, &at(3200, 3400, &[])), Do::Buy { obj: BUCKET, .. }));
        assert!(matches!(step(2, &at(3200, 3400, &[(BUCKET, 1)])), Do::UseOnNpc { npc: COW, .. }));
        assert!(matches!(step(2, &at(3305, 3480, &[(MILK, 1)])), Do::OpLocLand { loc: FENCE, .. }));
        assert!(matches!(step(2, &at(3305, 3500, &[(MILK, 1)])), Do::UseOnNpcOnce { npc: FLUFFS, obj: MILK, .. }));
        // inside without milk: out first
        assert!(matches!(step(2, &at(3305, 3500, &[])), Do::OpLocLand { land: (3305, 3492), .. }));
        // the sardine
        assert!(matches!(step(3, &at(3200, 3400, &[])), Do::Buy { obj: SARDINE, .. }));
        assert!(matches!(step(3, &at(3200, 3400, &[(SARDINE, 1)])), Do::Take { obj: DOOGLE, .. }));
        assert!(matches!(step(3, &at(3200, 3400, &[(SARDINE, 1), (DOOGLE, 1)])), Do::Combine { gives: SEASONED, .. }));
        // the crates in turn
        let w = at(3305, 3500, &[]);
        assert!(matches!(step(4, &w), Do::OpNpcNear { npc: CRATE, .. }));
        assert!(matches!(step(4, &at(3305, 3500, &[(KITTENS, 1)])), Do::UseOnNpcOnce { obj: KITTENS, .. }));
        assert!(matches!(step(5, &at(3305, 3500, &[])), Do::OpLocLand { .. }));
        assert!(matches!(step(5, &at(3200, 3400, &[])), Do::Talk { npc: GERTRUDE, .. }));
        // upstairs: down by the ladder we came up, never web walking's own descent
        let mut up = at(3306, 3512, &[]);
        up.me.pos = Some((3306, 3512, 1));
        assert!(matches!(step(5, &up), Do::Locs { steps: [super::super::LocOp { loc: LADDERTOP, .. }], .. }));
        assert!(matches!(step(4, &up), Do::Locs { .. }));
    }
}
