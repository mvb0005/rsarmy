//! `Gather`: the one gathering loop (docs/TOOLKIT.md slice 1). Every job that takes items from the world's trees,
//! rocks or fishing spots runs it: the fleet's Woodcutters, Diggers and Fishers, the Quartermaster's Gatherers, and
//! the bronze Smiths' own mining. Before this, each one hand-rolled the loop in `fleet::plan`, and the outcome handling
//! (refusals, a dead home rock, unreachable locs) sat in `fleet::think`, parsing exec's text.
//!
//! The loop's rules, each learned live:
//! - **Claim, don't crowd** (ADR 2026-11-20): a bot claims the nearest workable loc with room (`claims.rs`), keeps it
//!   while it stands, and web-walks to a claimed loc out of sight. Walking a site's list in order sent every cutter
//!   across Draynor Manor onto stumps (500–1,400 xp/h, half at 0).
//! - **Home rocks** (user 2026-11-17, "one bot per ore"): with `home`, the n-th worker owns the n-th loc of the list
//!   and waits beside it for the respawn (the 3 s resend clicks it the moment it's back). A home loc that times out
//!   `HOME_FAILS` times in a row, or is refused, is skipped for `HOME_SKIP`; meanwhile the bot works the locs nobody
//!   owns, else the others.
//! - **Refusals** ("I can't reach that!"): the bot leaves that loc for `claims::REFUSED_FOR`, and the claims table
//!   skips it fleet-wide once `claims::UNREACH_BOTS` bots were refused there. If every loc is marked, work them all
//!   anyway: ~20 willow workers once stood "thinking" on an empty list after false marks.
//! - **Fishing spots are not locs:** one op per inventory, until full. A re-click ends the server's fishing loop.
//! - **A full pack** is processed (`Full::Drop.process`, e.g. fletching) or dropped down to `keep`. `Full::Caller`
//!   means the role empties it (to a bank or a desk) before calling `step`.
//!
//! Measured: every finished step records its items and ticks (`task::yields`, the `YIELD` lines).
use crate::claims::{Cand, Claims, Key};
use crate::exec::{Action, Cond, Fail, FailKind};
use crate::webwalk::render::Goal;
use crate::world::World;
use std::time::{Duration, Instant};

/// home-loc timeouts in a row (30 s each; iron is back in ~12 s and the op resends every 3 s) that mean "unusable for
/// now": gone, contested, or refused without a word
pub const HOME_FAILS: u32 = 3;
/// timeouts in a row of home clicks sent while the rock was empty before the rock is given up on (a rock that never respawns)
pub const WAIT_FAILS: u32 = 6;
pub const HOME_SKIP: Duration = Duration::from_secs(600);
/// a claimed loc farther than this is out of sight: web-walk beside it first
const SIGHT: i32 = 14;
/// npcs are in view within this many tiles (a spot farther off is invisible)
const VIEW: i32 = 14;
/// how close to a spot's tile to walk (the tiles are in the water)
const SPOT_ARRIVE: i32 = 4;
/// A spot loop fails only when it ran this long without filling the pack. 600 s was too short for the guild's slow lobster/harpoon
/// catches: pack never full at 600 s, so every honest loop ended as "FAIL op1 npc 312: timed out" (22 bots, 2026-11-25).
const SPOT_TIMEOUT: u64 = 1800;
/// at most this many nearest locs go to the claims table (a tier catalog holds thousands)
const NEAREST: usize = 200;
/// picks per think whose walk from here is exposed (each is shunned for claims::REFUSED_FOR) before the think gives up
const EXPOSED_TRIES: usize = 8;

/// what the server paths a click on loc `l` to (its shape and size from the map data), else its tile
fn loc_target(l: &Key) -> crate::webwalk::pathfinder::Target {
    use crate::webwalk::pathfinder::Target;
    match crate::webwalk::graph().and_then(|g| g.loc_goal(l.0, 0, l.1, l.2)) {
        Some(Goal::Loc { x, z, w, h, angle, shape, block_access, .. }) => Target { x, z, w, h, angle, shape, block_access },
        _ => Target::tile(l.1, l.2),
    }
}

pub enum Source {
    /// trees, rocks: claimed, at most `per` bots on one; `home` gives this bot its own loc
    Locs { locs: Vec<Key>, per: usize, home: Option<Home> },
    /// a fishing spot npc type: one op per inventory. `at`: every tile the spot can teleport to (content
    /// fishing_movement enums, gen-fleet-sites.py `spots`); with none in view the bot walks to the next one
    Spot { ntype: u16, at: Vec<(i32, i32)>, op: u8 },
}

/// this bot is worker `rank` of `count` on the source: it owns `locs[rank % len]`, and locs from `count` on are nobody's
#[derive(Clone, Copy, Debug)]
pub struct Home { pub rank: usize, pub count: usize }

pub enum Full {
    /// run `process` first if given (fletch the logs), then drop everything but `keep`
    Drop { keep: Vec<u16>, process: Option<Action> },
    /// the role empties the pack (bank, desk) before calling `step`
    Caller,
}

pub struct Gather {
    /// the metrics name (`YIELD <task> …`): wc, mine, fish, gather, smith
    pub task: &'static str,
    pub source: Source,
    pub full: Full,
}

/// per-bot loop state (in the session, survives re-plans)
#[derive(Default, Debug)]
pub struct State {
    /// rotation for the unclaimed fallback
    pub i: usize, pub seed: usize,
    /// the home loc while working it, its timeouts in a row, and the home loc given up on and when
    pub home: Option<Key>, pub home_fails: u32, pub home_dead: Option<(Key, Instant)>,
    /// the last home click went out while the rock was empty (awaiting its ~93-tick respawn): its timeout is expected, so it
    /// counts toward `home_waits` (a far higher bar) and not `home_fails` (BACKLOG 53)
    home_empty: bool, pub home_waits: u32,
    /// the last op sent: its source, the frame it started on and our free slots then (for the yield)
    started: Option<(u16, u64, usize)>,
    /// the loc of the last op sent (a refusal of it is ours), and the spec's metrics name
    last: Option<Key>, task: &'static str,
}

impl State {
    fn dead_home(&self) -> Option<Key> { self.home_dead.filter(|(_, t)| t.elapsed() < HOME_SKIP).map(|(k, _)| k) }
}

fn seed(who: &str) -> usize { who.bytes().fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize)) | 1 }

/// The next actions for `who`. Empty: nothing to do here (no locs, or a full pack with `Full::Caller`).
pub fn step(g: &Gather, who: &str, w: &World, st: &mut State, claims: &mut Claims) -> Vec<Action> {
    if st.seed == 0 { st.seed = seed(who); }
    st.started = None; st.last = None; st.task = g.task;
    if w.free_slots() == 0 {
        return match &g.full {
            Full::Drop { keep, process } => process.clone().map(|a| vec![a]).unwrap_or_else(|| vec![Action::Drop { keep: keep.clone() }]),
            Full::Caller => vec![],
        };
    }
    match &g.source {
        Source::Spot { ntype, at, op } => {
            let Some((mx, mz, _)) = w.pos() else { return vec![] };
            if !w.npcs.list.iter().any(|n| n.ntype == *ntype) {
                // no spot in view: it moved. The nearest of its tiles we can't see from here, else any we don't stand by
                let mut far: Vec<&(i32, i32)> = at.iter().filter(|p| w.dist(p.0, p.1) > VIEW).collect();
                if far.is_empty() { far = at.iter().filter(|p| w.dist(p.0, p.1) > 3).collect(); }
                far.sort_by_key(|p| w.dist(p.0, p.1));
                return far.first().map(|p| vec![Action::Travel(Goal::near(0, p.0, p.1, SPOT_ARRIVE))]).unwrap_or_default();
            }
            st.started = Some((*ntype, w.frames, w.free_slots()));
            // ends with a full pack, or as soon as the spot leaves our view (it teleported: walk after it, don't wait out
            // the timeout)
            vec![Action::OpNpc { op: (*op).max(1), ntype: *ntype, until: Cond::Any(vec![Cond::FreeAtMost(0), Cond::NpcGone(*ntype, mx, mz, VIEW)]), timeout: SPOT_TIMEOUT }]
        }
        Source::Locs { locs: all, per, home } => {
            if all.is_empty() { return vec![]; }
            let bad = claims.unreachable();
            let mut locs: Vec<Key> = all.iter().filter(|l| !bad.contains(l)).copied().collect();
            if locs.is_empty() { locs = all.clone(); }
            // never work a tree inside a hostile spawn's reach (Ned Mason cut oaks at 2925,3262 in the Dark Wizards' reach and died,
            // 2026-11-23); if the whole site is in reach, work it anyway
            let calm: Vec<Key> = locs.iter().filter(|l| crate::nav::spawns_near((l.1, l.2), 2) == 0).copied().collect();
            // (and only then is a walk into reach worth avoiding, for a fragile bot: pick_and_op `wary`)
            let wary = !calm.is_empty() && w.base_level(3) < crate::webwalk::graph::FRAGILE_HP;
            if !calm.is_empty() { locs = calm; }
            // a fragile bot never picks a tree the exec's mountain guard would refuse (Kai Glazer relogged in a loop at 2873,3495)
            if let (true, Some(p)) = (crate::routes::guarded(w), w.pos()) {
                locs.retain(|l| !crate::routes::loc_blocked((p.0, p.1), (l.1, l.2)));
                if locs.is_empty() { return vec![]; }
            }
            let home_loc = home.map(|h| (all[h.rank % all.len()], h.count));
            let dead = st.dead_home();
            st.home = home_loc.map(|(k, _)| k).filter(|k| dead != Some(*k) && locs.contains(k));
            let free = w.free_slots();
            if let Some((id, x, z)) = st.home {
                let standing = |l: &Key| w.loc_changed(l.1, l.2).is_none_or(|i| i == l.0);
                // the home rock is empty (waiting on its respawn): work a live rock nobody holds meanwhile (BACKLOG 53). The owner
                // claims its rock while it works it, so a rock whose owner is beside it is never offered
                if !standing(&st.home.unwrap()) {
                    let cands: Vec<PoolCand> = locs.iter().filter(|l| **l != (id, x, z))
                        .map(|l| PoolCand { key: *l, dist: w.dist(l.1, l.2), up: standing(l), taken: claims.taken(*l, who) > 0 || claims.refused(who, *l) })
                        .collect();
                    if let Some(k) = pool_pick(&cands, POOL_REACH) {
                        claims.claim(who, k);
                        st.started = Some((k.0, w.frames, free)); st.last = Some(k);
                        return vec![Action::OpLoc { op: 1, id: k.0, x: k.1, z: k.2, until: Cond::FreeAtMost(free.saturating_sub(1)), timeout: POOL_TIMEOUT, resend: 3 }];
                    }
                }
                claims.claim(who, (id, x, z));
                st.home_empty = !standing(&(id, x, z));
                st.started = Some((id, w.frames, free)); st.last = st.home;
                return vec![Action::OpLoc { op: 1, id, x, z, until: Cond::FreeAtMost(free.saturating_sub(1)), timeout: 30, resend: 3 }];
            }
            let pool: Vec<Key> = match home_loc {
                Some((mine, n)) => {
                    let others: Vec<Key> = locs.iter().filter(|l| **l != mine).copied().collect();
                    let spare: Vec<Key> = others.iter().filter(|l| all.iter().position(|x| x == *l).is_some_and(|j| j >= n)).copied().collect();
                    if !spare.is_empty() { spare } else if !others.is_empty() { others } else { locs }
                }
                None => locs,
            };
            pick_and_op(who, w, &pool, *per, wary, st, claims)
        }
    }
}

/// a live rock this far (tiles) from a Digger is worth walking to while its own is empty (the respawn is ~93 ticks)
pub const POOL_REACH: i32 = 8;
/// seconds a pool click waits for its ore: short, so the owner is back at its rock soon after it respawns
const POOL_TIMEOUT: u64 = 12;

/// one rock a waiting Digger could use: its distance, whether it stands (not depleted), and whether another Digger holds
/// it (owner beside it, or a claim) or we were refused there
pub struct PoolCand { pub key: Key, pub dist: i32, pub up: bool, pub taken: bool }

/// The rock a Digger whose home is empty mines meanwhile: the nearest standing, unheld one within `reach`; ties go to the
/// lowest key, so two Diggers looking at the same pair of rocks agree on the order (the claims table then splits them).
pub fn pool_pick(cands: &[PoolCand], reach: i32) -> Option<Key> {
    cands.iter().filter(|c| c.up && !c.taken && c.dist <= reach).min_by_key(|c| (c.dist, c.key)).map(|c| c.key)
}

fn pick_and_op(who: &str, w: &World, locs: &[Key], per: usize, wary: bool, st: &mut State, claims: &mut Claims) -> Vec<Action> {
    // a felled tree or an empty rock is a different loc id (World::loc_changed)
    let standing = |l: &Key| w.loc_changed(l.1, l.2).is_none_or(|id| id == l.0);
    let mut cands: Vec<Cand> = locs.iter().map(|l| Cand { key: *l, dist: w.dist(l.1, l.2), up: standing(l) }).collect();
    if cands.len() > NEAREST { cands.select_nth_unstable_by_key(NEAREST, |c| c.dist); cands.truncate(NEAREST); }
    let mut tries = 0;
    let p = loop {
        let p = claims.pick(who, &cands, per).unwrap_or_else(|| {
            // every candidate full: one of the 3 nearest standing ones, unclaimed
            let mut up: Vec<&Key> = locs.iter().filter(|l| standing(l)).collect();
            if up.is_empty() { *locs.iter().min_by_key(|l| w.dist(l.1, l.2)).unwrap() }
            else { up.sort_by_key(|l| w.dist(l.1, l.2)); *up[(st.seed + st.i) % up.len().min(3)] }
        });
        // a loc in sight is clicked, and the server walks there by its own path, which knows no danger: a calm tree whose walk
        // from here crosses a hostile spawn's reach is skipped for a while (the trees north of White Wolf Mountain, reached from
        // 2872,3524 along the reach-22 band: Ivo Hewer and Hal Fisher stuck at 2848,3528, 2026-11-28). A far one is web-walked
        // (danger-aware) below.
        let near = wary && w.dist(p.1, p.2) <= SIGHT && w.pos().is_some_and(|q| q.2 == 0);
        if !near || !w.pos().is_some_and(|q| crate::nav::walk_exposed((q.0, q.1), loc_target(&p))) { break p; }
        claims.shun(who, p);
        tries += 1;
        if tries >= EXPOSED_TRIES { return vec![]; }
    };
    st.i += 1;
    // out of sight, or on another floor (the locs are all on level 0): web-walk beside it first. Four Varrock cutters
    // stood upstairs by the knife desk clicking the trees below, 1,300+ timeouts each (2026-11-21)
    if w.dist(p.1, p.2) > SIGHT || w.pos().is_some_and(|p| p.2 != 0) { return vec![Action::Travel(Goal::near(0, p.1, p.2, 1))]; }
    let free = w.free_slots();
    st.started = Some((p.0, w.frames, free)); st.last = Some(p);
    vec![Action::OpLoc { op: 1, id: p.0, x: p.1, z: p.2, until: Cond::FreeAtMost(free.saturating_sub(1)), timeout: 15, resend: 5 }]
}

/// What an executor failure means for the loop. Returns an event line worth logging, if any.
/// A loc timing out is expected (felled, depleted, contested); only the home loc counts its timeouts.
pub fn on_fail(who: &str, f: &Fail, st: &mut State) -> Option<String> {
    st.started = None;
    let (Some(h), Some(loc)) = (st.home, f.loc()) else { return None };
    if loc != h || f.kind != FailKind::Timeout { return None; }
    if st.home_empty {
        // clicked while the rock was empty: the 30 s timeout is shorter than its respawn, so this is no evidence the rock is bad
        st.home_waits += 1;
        if st.home_waits < WAIT_FAILS { return None; }
    } else {
        st.home_fails += 1;
        if st.home_fails < HOME_FAILS { return None; }
    }
    st.home_fails = 0; st.home_waits = 0;
    st.home_dead = Some((h, Instant::now()));
    Some(format!("{who}: home rock {h:?} timed out {HOME_FAILS}× in a row; working other rocks for {} min", HOME_SKIP.as_secs() / 60))
}

/// The server refused `loc` ("I can't reach that!"). Returns (drop the current op now, an event line). Only our own
/// last op is dropped at once (the next step takes another loc); anything else (a door, a ladder) is the role's.
pub fn on_refused(who: &str, loc: Key, st: &mut State, claims: &mut Claims) -> (bool, Option<String>) {
    let ev = claims.refuse(who, loc).then(|| format!("{who}: loc {} at {},{} unreachable for {} bots; skipped fleet-wide for {} min",
        loc.0, loc.1, loc.2, crate::claims::UNREACH_BOTS, crate::claims::UNREACH_FOR.as_secs() / 60));
    if st.home == Some(loc) { st.home_dead = Some((loc, Instant::now())); st.home_fails = 0; }
    let ours = st.last == Some(loc);
    if ours { st.started = None; }
    (ours, ev)
}

/// how near an attacker a loc is left alone after we fled it (the next tree over is still in its reach)
pub const DANGER_NEAR: i32 = 5;

/// We fled an npc attacking us at (x, z) (events: "flee (attacked by npc N)"). Refuse the loc we were working and every
/// one of `pool` within DANGER_NEAR of it, so the loop doesn't walk straight back: each stays ours to skip for
/// claims::REFUSED_FOR, and fleet-wide once UNREACH_BOTS bots fled there (a nasty tree on a site, 2026-11-21).
/// Returns the locs marked.
pub fn on_danger(who: &str, at: (i32, i32), pool: &[Key], st: &mut State, claims: &mut Claims) -> Vec<Key> {
    let near = |k: &Key| (k.1 - at.0).abs().max((k.2 - at.1).abs()) <= DANGER_NEAR;
    let mut bad: Vec<Key> = pool.iter().filter(|k| near(k)).copied().collect();
    if let Some(l) = st.last { if !bad.contains(&l) { bad.push(l); } }
    for k in &bad {
        claims.refuse(who, *k);
        if st.home == Some(*k) { st.home_dead = Some((*k, Instant::now())); st.home_fails = 0; }
    }
    st.started = None; st.last = None;
    bad
}

/// The executor finished an action. If it was our op, record the yield.
pub fn on_done(w: &World, st: &mut State) {
    st.home_fails = 0; st.home_waits = 0;
    if let Some((src, f0, free0)) = st.started.take() {
        let items = free0.saturating_sub(w.free_slots()) as u32;
        let ticks = w.frames.saturating_sub(f0);
        if ticks > 0 && ticks < 3000 { super::yields::record(st.task, src, items, ticks); }
    }
    for l in super::yields::take_due() { eprintln!("[rcarmy] {l}"); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot(at: (i32, i32), free: usize) -> World {
        let mut w = World::default();
        w.me.pos = Some((at.0, at.1, 0));
        w.inv.slots = vec![None; 28];
        for i in 0..(28 - free) { w.inv.slots[i] = Some((1511, 1)); }
        w
    }
    fn trees(locs: &[Key]) -> Gather { Gather { task: "wc", source: Source::Locs { locs: locs.to_vec(), per: 1, home: None }, full: Full::Drop { keep: vec![1351], process: None } } }
    fn op_at(v: &[Action]) -> Option<Key> { match v.first() { Some(Action::OpLoc { id, x, z, .. }) => Some((*id, *x, *z)), _ => None } }
    const A: Key = (1276, 3200, 3100);
    const B: Key = (1276, 3204, 3100);

    /// refused at the nearest tree: our click is dropped, the next step takes another, and the refused one stays ours to skip
    #[test]
    fn refused_tree_moves_on() {
        let (mut st, mut c) = (State::default(), Claims::default());
        let g = trees(&[A, B]);
        let w = bot((3200, 3101), 10);
        assert_eq!(op_at(&step(&g, "Ada", &w, &mut st, &mut c)), Some(A));
        let (ours, ev) = on_refused("Ada", A, &mut st, &mut c);
        assert!(ours && ev.is_none(), "one bot's refusal is not fleet-wide");
        assert_eq!(op_at(&step(&g, "Ada", &w, &mut st, &mut c)), Some(B));
        // a second bot refused there: skipped fleet-wide, and said so once
        assert!(on_refused("Bo", A, &mut State::default(), &mut c).1.is_some());
        assert_eq!(op_at(&step(&g, "Cy", &w, &mut State::default(), &mut c)), Some(B));
    }

    /// attacked at A (an npc beside it): A and B (4 tiles off) are left; the far tree C is worked next
    #[test]
    fn danger_skips_the_locs_near_the_attacker() {
        const C: Key = (1276, 3180, 3100);
        let (mut st, mut c) = (State::default(), Claims::default());
        let g = trees(&[A, B, C]);
        let w = bot((3200, 3101), 10);
        assert_eq!(op_at(&step(&g, "Ada", &w, &mut st, &mut c)), Some(A));
        let bad = on_danger("Ada", (3201, 3100), &[A, B, C], &mut st, &mut c);
        assert!(bad.contains(&A) && bad.contains(&B) && !bad.contains(&C), "{bad:?}");
        assert!(matches!(step(&g, "Ada", &w, &mut st, &mut c).first(), Some(Action::Travel(_))), "C is out of sight: walk there, not back to A");
    }

    /// a fragile bot east of the mountain box never picks the tree whose approach is in it (Kai Glazer, 2873,3495 -> 2870,3520)
    #[test]
    fn fragile_bot_skips_trees_the_mountain_guard_refuses() {
        const IN: Key = (1315, 2871, 3521);
        const OK: Key = (1315, 2880, 3490);
        let (mut st, mut c) = (State::default(), Claims::default());
        let g = trees(&[IN, OK]);
        let w = bot((2873, 3495), 10);
        assert_eq!(op_at(&step(&g, "Kai", &w, &mut st, &mut c)), Some(OK));
        let g = trees(&[IN]);
        assert!(step(&g, "Kai", &w, &mut st, &mut c).is_empty(), "no legal tree: hold, don't click into the box");
    }

    /// every loc marked unreachable: work them all rather than plan nothing
    #[test]
    fn all_marked_still_works() {
        let (mut st, mut c) = (State::default(), Claims::default());
        for who in ["X", "Y"] { c.refuse(who, A); }
        assert!(op_at(&step(&trees(&[A]), "Ada", &bot((3200, 3101), 10), &mut st, &mut c)).is_some());
    }

    /// a fishing spot: one op per inventory, until full (a re-click ends the server's fishing loop)
    #[test]
    fn fishing_is_one_op_per_load() {
        let g = Gather { task: "fish", source: Source::Spot { ntype: 316, at: vec![(3086, 3230)], op: 1 }, full: Full::Drop { keep: vec![303], process: None } };
        let mut w = bot((3086, 3228), 27);
        w.npcs.list.push(rs_proto::npc::Npc { nid: 7, ntype: 316, x: 3086, z: 3230, anim: 0, anim_n: 0, face: 0xffff });
        let v = step(&g, "Ada", &w, &mut State::default(), &mut Claims::default());
        assert!(matches!(v.as_slice(), [Action::OpNpc { op: 1, ntype: 316, until: Cond::Any(c), .. }] if matches!(c[0], Cond::FreeAtMost(0))), "{v:?}");
    }

    /// the spot teleported out of view (Rimmington's runs 23 tiles south of where the fishers stood): walk to the nearest
    /// of its tiles we can't see, never wait at the old one
    #[test]
    fn moved_spot_is_followed() {
        let g = Gather { task: "fish", source: Source::Spot { ntype: 325, at: vec![(2986, 3177), (2990, 3169), (2996, 3155)], op: 1 }, full: Full::Caller };
        let v = step(&g, "Ada", &bot((2987, 3178), 20), &mut State::default(), &mut Claims::default());
        assert!(matches!(v.as_slice(), [Action::Travel(Goal::Near { x: 2996, z: 3155, .. })]), "{v:?}");
    }

    /// a full pack: process first if given, else drop down to keep; `Full::Caller` leaves it to the role
    #[test]
    fn full_pack() {
        let w = bot((3200, 3201), 0);
        let v = step(&trees(&[A]), "Ada", &w, &mut State::default(), &mut Claims::default());
        assert!(matches!(v.as_slice(), [Action::Drop { keep }] if keep == &vec![1351]), "{v:?}");
        let g = Gather { full: Full::Caller, ..trees(&[A]) };
        assert!(step(&g, "Ada", &w, &mut State::default(), &mut Claims::default()).is_empty());
    }

    /// a Digger owns its rank's rock; with its home skipped it works the rocks past the Digger count (nobody's)
    fn pc(x: i32, dist: i32, up: bool, taken: bool) -> PoolCand { PoolCand { key: (2092, x, 100), dist, up, taken } }

    /// the pool pick: nearest standing unheld rock in reach; ties to the lowest key; never an empty, held or far one
    #[test]
    fn pool_pick_nearest_free_live_rock() {
        assert_eq!(pool_pick(&[pc(5, 4, true, false), pc(3, 2, true, false), pc(4, 1, true, true), pc(2, 1, false, false)], POOL_REACH), Some((2092, 3, 100)));
        assert_eq!(pool_pick(&[pc(9, 2, true, false), pc(7, 2, true, false)], POOL_REACH), Some((2092, 7, 100)), "tie: lowest key");
        assert_eq!(pool_pick(&[pc(9, 2, true, false), pc(7, 2, true, false)], POOL_REACH), pool_pick(&[pc(7, 2, true, false), pc(9, 2, true, false)], POOL_REACH), "order of the list doesn't matter");
        assert_eq!(pool_pick(&[pc(1, 9, true, false), pc(2, 3, false, false), pc(3, 1, true, true)], POOL_REACH), None, "far, empty, held");
        assert_eq!(pool_pick(&[], POOL_REACH), None);
    }

    /// a Digger whose home is empty mines the nearest free live rock and claims it, the next one takes another; the owner is
    /// back on its rock the moment it stands; a rock its owner holds is not offered
    #[test]
    fn digger_pools_while_home_is_empty() {
        const H: Key = (2092, 3000, 100);
        const R1: Key = (2092, 3003, 100);
        const R2: Key = (2092, 3005, 100);
        let g = Gather { task: "mine", source: Source::Locs { locs: vec![H, R1, R2], per: 1, home: Some(Home { rank: 0, count: 1 }) }, full: Full::Caller };
        let mut w = bot((3001, 101), 10);
        w.locs.insert((H.1, H.2), vec![(10, 9999)]); // home depleted
        let (mut a, mut b, mut c) = (State::default(), State::default(), Claims::default());
        assert_eq!(op_at(&step(&g, "Ada", &w, &mut a, &mut c)), Some(R1), "empty home: the nearest free rock");
        // a second Digger (own home elsewhere, here modelled with no home) finds R1 held and takes R2
        let g2 = Gather { task: "mine", source: Source::Locs { locs: vec![H, R1, R2], per: 1, home: Some(Home { rank: 0, count: 1 }) }, full: Full::Caller };
        assert_eq!(op_at(&step(&g2, "Bo", &w, &mut b, &mut c)), Some(R2), "R1 is Ada's");
        // home respawns: the owner goes back
        w.locs.clear();
        assert_eq!(op_at(&step(&g, "Ada", &w, &mut a, &mut c)), Some(H));
        assert_eq!(c.taken(H, "Bo"), 1, "and holds it");
        assert_eq!(c.taken(R1, "Bo"), 0, "R1 is free again");
    }

    /// timeouts of the home rock count toward the 10 min roam only when the rock stood at the click; a click on an empty rock
    /// (respawn longer than the 30 s timeout) needs WAIT_FAILS; a pool rock's timeout never counts
    #[test]
    fn empty_home_timeouts_barely_count() {
        const H: Key = (2092, 3000, 100);
        const R: Key = (2092, 3040, 100); // far: no pool pick, so the empty home is clicked
        let g = Gather { task: "mine", source: Source::Locs { locs: vec![H, R], per: 1, home: Some(Home { rank: 0, count: 1 }) }, full: Full::Caller };
        let fail = |k: Key| Fail::new("op_loc timed out".into(), Some(Action::OpLoc { op: 1, id: k.0, x: k.1, z: k.2, until: Cond::FreeAtMost(0), timeout: 30, resend: 3 }));
        let mut w = bot((3001, 101), 10);
        w.locs.insert((H.1, H.2), vec![(10, 9999)]);
        let (mut st, mut c) = (State::default(), Claims::default());
        for i in 1..WAIT_FAILS {
            assert_eq!(op_at(&step(&g, "Ada", &w, &mut st, &mut c)), Some(H));
            assert!(on_fail("Ada", &fail(H), &mut st).is_none(), "empty-home timeout {i} is silent");
        }
        assert_eq!(op_at(&step(&g, "Ada", &w, &mut st, &mut c)), Some(H));
        assert!(on_fail("Ada", &fail(H), &mut st).is_some(), "WAIT_FAILS empty timeouts: roam");
        // a standing home: HOME_FAILS timeouts roam; a pool rock's never count
        let (mut st, mut c) = (State::default(), Claims::default());
        w.locs.clear();
        for i in 1..=HOME_FAILS {
            assert_eq!(op_at(&step(&g, "Ada", &w, &mut st, &mut c)), Some(H));
            assert_eq!(on_fail("Ada", &fail(H), &mut st).is_some(), i == HOME_FAILS);
        }
        let mut st = State { home: Some(H), ..State::default() };
        for _ in 0..10 { assert!(on_fail("Ada", &fail(R), &mut st).is_none()); }
        assert_eq!(st.home_fails + st.home_waits, 0);
    }

    #[test]
    fn home_rock_then_spare() {
        let rocks: Vec<Key> = (0..4).map(|i| (2092, 3000 + i, 3000)).collect();
        let g = Gather { task: "mine", source: Source::Locs { locs: rocks.clone(), per: 1, home: Some(Home { rank: 1, count: 2 }) }, full: Full::Caller };
        let (mut st, mut c) = (State::default(), Claims::default());
        let w = bot((3001, 3001), 10);
        assert_eq!(op_at(&step(&g, "Ada", &w, &mut st, &mut c)), Some(rocks[1]));
        st.home_dead = Some((rocks[1], Instant::now()));
        let got = op_at(&step(&g, "Ada", &w, &mut st, &mut c)).unwrap();
        assert!(got == rocks[2] || got == rocks[3], "a spare rock, not another Digger's: {got:?}");
    }

    /// a claimed tree out of sight: web-walk beside it first
    #[test]
    fn far_tree_travels() {
        let v = step(&trees(&[A]), "Ada", &bot((3250, 3250), 10), &mut State::default(), &mut Claims::default());
        assert!(matches!(v.as_slice(), [Action::Travel(_)]), "{v:?}");
    }

    /// upstairs above the trees (the knife desk): travel down to one, never click it from the floor above
    #[test]
    fn other_floor_travels() {
        let mut w = bot((3200, 3101), 10);
        w.me.pos = Some((3200, 3101, 1));
        let v = step(&trees(&[A]), "Ada", &w, &mut State::default(), &mut Claims::default());
        assert!(matches!(v.as_slice(), [Action::Travel(_)]), "{v:?}");
    }

    /// a finished op records its yield: items gained over ticks
    #[test]
    fn done_records_yield() {
        let (mut st, mut c) = (State::default(), Claims::default());
        let mut w = bot((3200, 3101), 10);
        w.frames = 100;
        step(&trees(&[A]), "Ada", &w, &mut st, &mut c);
        w.inv.slots[27] = Some((1511, 1)); w.frames = 107;
        assert_eq!(st.started, Some((1276, 100, 10)));
        on_done(&w, &mut st);
        assert!(st.started.is_none());
    }
}
