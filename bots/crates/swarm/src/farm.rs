//! Farm mode (user 2026-11-17): the combat family ("<Given> Steel", Job::Duelist) stops fighting the Falador guards
//! and splits over two Lumbridge pens: half kill cows (loot: cow hides), half kill chickens (loot: feathers, kept for
//! fishing later; they stack, so they never fill an inventory). Two **hide runners** (Job::HideRunner, taken from the
//! surplus RC Miners) hold a trade desk in the cow field (Desk::Hides) and walk full loads to the Draynor bank
//! (rev 274 has no Lumbridge bank).
//!
//! Switched on with `"duel_mode": "farm"` in the control file; `"hide_runners": N` (default 2) sets the runner count.
//!
//! Combat in both pens is single-way (content `player_combat.rs2`: "Someone else is fighting that." within 8 ticks of
//! another player's hit; neither pen is in maps/multiway.csv), so unlike the guard pack every fighter claims its own
//! npc. Cows respawn after 90 ticks, chickens after 50 (npc configs): kills are respawn-limited.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::army::{Job, Shared};
use crate::duel::DuelCtl;
use crate::exec::{Action, BankOp, Exec};
use crate::net::Out;
use crate::army::Routes;
use crate::world::{Region, World};

pub const COW_HIDE: u16 = 1739;
pub const FEATHER: u16 = 314;
const FOOD: [u16; 2] = [315, 2309]; // shrimp, bread (tutorial kit)

pub struct Pen {
    pub name: &'static str,
    pub npcs: &'static [u16],
    /// x0, z0, x1, z1 (level 0): the fenced field, with a tile of margin
    pub zone: (i32, i32, i32, i32),
    /// route end inside the field; fighters idle here when nothing is alive
    pub camp: (i32, i32),
    pub loot: u16,
    /// route names into the pen from: Lumbridge spawn, the tower ladder, the Falador west bank (the guard camp's bank)
    pub from_spawn: &'static str, pub from_tower: &'static str, pub from_fal: &'static str,
}
impl Pen {
    pub fn contains(&self, x: i32, z: i32) -> bool { (self.zone.0..=self.zone.2).contains(&x) && (self.zone.1..=self.zone.3).contains(&z) }
    pub fn here(&self, w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| l == 0 && self.contains(x, z)) }
}

/// Lumbridge east cow field: cow (81) / cow2 (397) spawns x 3243-3261, z 3258-3295 (content maps, 10 cows)
pub const COWS: Pen = Pen { name: "cows", npcs: &[81, 397], zone: (3240, 3254, 3266, 3300), camp: (3253, 3280), loot: COW_HIDE,
    from_spawn: "spawn_to_cows", from_tower: "tower_to_cows", from_fal: "fal_west_bank_to_cows" };
/// Lumbridge farm chickens (41): spawns x 3225-3235, z 3297-3300 (9 chickens)
pub const CHICKENS: Pen = Pen { name: "chickens", npcs: &[41], zone: (3222, 3293, 3238, 3303), camp: (3230, 3298), loot: FEATHER,
    from_spawn: "spawn_to_chickens", from_tower: "tower_to_chickens", from_fal: "fal_west_bank_to_chickens" };

/// Draynor bank: stand tile and a booth (pack/loc.pack 2213 at 3091,3242-3245)
pub const DRAYNOR_BANK: (i32, i32) = (3093, 3243);
pub const DRAYNOR_BOOTH: (u16, i32, i32) = crate::ids::LOC_BANK_BOOTH_DRAYNOR;
/// where the desk-holding runner stands in the cow field
pub const DESK: (i32, i32) = COWS.camp;

/// a cow fighter carries at most this many hides (it stops looting them), and hands them over from GIVE_AT. A runner
/// heads to the bank once it has fewer free slots than HIDE_CAP, so any fighter's load always fits.
pub const HIDE_CAP: u32 = 13;
pub const GIVE_AT: u32 = 10;

pub static FARM_MODE: AtomicBool = AtomicBool::new(false);
pub fn on() -> bool { FARM_MODE.load(Ordering::Relaxed) }
pub static RUNNERS: AtomicUsize = AtomicUsize::new(2);
pub fn runners_target() -> usize { if on() { RUNNERS.load(Ordering::Relaxed) } else { 0 } }

/// name → pen, refreshed from the roster (sorted duelist names alternate cows, chickens: stable across hot reloads)
static ASSIGN: LazyLock<Mutex<HashMap<String, &'static Pen>>> = LazyLock::new(Default::default);
pub fn refresh(s: &Shared) {
    let mut names: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Duelist && !m.retired).map(|m| m.name.as_str()).collect();
    names.sort();
    let mut a = ASSIGN.lock().unwrap();
    a.clear();
    for (i, n) in names.into_iter().enumerate() { a.insert(n.to_string(), if i % 2 == 0 { &COWS } else { &CHICKENS }); }
}
pub fn pen_of(name: &str) -> Option<&'static Pen> { ASSIGN.lock().unwrap().get(name).copied() }
/// in either pen (the stranded check counts both as work)
pub fn in_pen(w: &World) -> bool { COWS.here(w) || CHICKENS.here(w) }

/// npc nid → (fighter, last confirmed): one fighter per npc. A claim nobody refreshed for 5 s is free.
static CLAIMS: LazyLock<Mutex<HashMap<u16, (String, Instant)>>> = LazyLock::new(Default::default);
/// the hide runner holding the desk right now
pub static DESK_OWNER: LazyLock<Mutex<Option<String>>> = LazyLock::new(Default::default);
pub fn desk_owner() -> Option<String> { DESK_OWNER.lock().unwrap().clone() }
/// each runner's hide count on its last think (a drop to 0 at the bank = a banked load)
/// per fighter: the loot tile being tried, since when, and how many of the item we held then
static LOOT_TRY: LazyLock<Mutex<HashMap<String, ((i32, i32), Instant, u32)>>> = LazyLock::new(Default::default);
static DBG: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
static HIDES_SEEN: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);

/// counters for the status file
#[derive(Default)]
pub struct FarmStats { pub kills: HashMap<&'static str, u64>, pub kill_times: Vec<(Instant, &'static str)>, pub hides_banked: u64, pub trips: u64 }
pub static STATS: LazyLock<Mutex<FarmStats>> = LazyLock::new(Default::default);
pub fn json() -> serde_json::Value {
    let mut st = STATS.lock().unwrap();
    st.kill_times.retain(|(t, _)| t.elapsed() < Duration::from_secs(3600));
    let per = |p: &str, secs: u64| st.kill_times.iter().filter(|(t, n)| *n == p && t.elapsed().as_secs() < secs).count();
    serde_json::json!({ "on": on(), "kills": st.kills, "cows_10m": per("cows", 600), "chickens_10m": per("chickens", 600),
        "cows_60m": per("cows", 3600), "chickens_60m": per("chickens", 3600), "hides_banked": st.hides_banked, "runner_trips": st.trips,
        "desk": desk_owner() })
}

/// One think for a fighter in farm mode. Returns false when not in its pen (the planner walks it there).
pub fn tick(name: &str, w: &World, out: &mut Out, c: &mut DuelCtl, hp_now: u8, hp_max: u8) -> bool {
    let Some(pen) = pen_of(name) else { return false };
    let throttle = |t: &Option<Instant>, ms: u128| t.is_none_or(|t| t.elapsed().as_millis() >= ms);
    if w.main_if.is_some() { if throttle(&c.g_close, 1200) { out.close_modal(); c.g_close = Some(Instant::now()); } return true; }
    if !pen.here(w) { release(name); return false; }

    if hp_now * 2 < hp_max {
        if let Some((o, slot)) = FOOD.iter().find_map(|o| w.inv.first_slot(*o).map(|s| (*o, s))) {
            if throttle(&c.g_eat, 1800) { out.op_held1(o, slot); c.g_eat = Some(Instant::now()); return true; }
        }
    }

    // refusals since our last op: "Someone else is fighting that." (single-way combat) or "I can't reach that!" (behind
    // a fence: the east field has inner fences; ~1,000 refusals in 10 min with a 10 s bar, 2026-11-17)
    let busy = c.last_op.is_some() && w.msg_since(c.g_op_seq, "Someone else is fighting that");
    let unreachable = w.msg_since(c.g_op_seq, "I can't reach that");
    let loot_unreachable = unreachable && c.g_loot_tile.is_some();
    let npc_unreachable = unreachable && c.g_loot_tile.is_none() && c.last_op.is_some();
    if loot_unreachable { if let Some(t) = c.g_loot_tile.take() { c.g_bad_tiles.push((t, Instant::now())); } c.g_op_seq = w.msg_seq; }
    // bad loot tiles for 2 min; npcs barred: (-1, nid) someone else's fight, 10 s; (-2, nid) unreachable, 60 s
    c.g_bad_tiles.retain(|(b, t)| t.elapsed() < Duration::from_secs(match b.0 { -1 => 10, -2 => 60, _ => 120 }));

    // our current target first (before looting: a cow's hide pickup outlasted the kill check, so no cow kill was counted)
    let visible = |nid: u16| w.npcs.list.iter().any(|n| n.nid == nid && pen.npcs.contains(&n.ntype));
    {
        let mut claims = CLAIMS.lock().unwrap();
        claims.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(5));
        if let Some(t) = c.g_target {
            let gone = !visible(t);
            if (busy || npc_unreachable) && !gone {
                c.g_bad_tiles.push(((if busy { -1 } else { -2 }, t as i32), Instant::now()));
                c.g_op_seq = w.msg_seq;
                claims.remove(&t); c.g_target = None;
            } else if gone {
                if c.last_op.is_some_and(|o| o.elapsed() < Duration::from_secs(30)) && c.xp_seen.1.is_some_and(|x| x.elapsed() < Duration::from_secs(8)) {
                    let mut st = STATS.lock().unwrap(); *st.kills.entry(pen.name).or_default() += 1; st.kill_times.push((Instant::now(), pen.name));
                }
                claims.remove(&t); c.g_target = None;
            } else { claims.insert(t, (name.to_string(), Instant::now())); }
        }
    }

    // loot only our pen's item (hides capped so a load always fits a runner; feathers stack)
    let room = if pen.loot == COW_HIDE { w.inv.count(COW_HIDE) < HIDE_CAP && w.free_slots() > 0 } else { w.free_slots() > 0 || w.has(FEATHER) };
    if room && c.g_target.is_none() {
        let bad = c.g_bad_tiles.clone();
        let loot = w.objs.iter().filter(|((x, z), _)| w.dist(*x, *z) <= 8 && pen.contains(*x, *z) && !bad.iter().any(|(b, _)| *b == (*x, *z)))
            .filter(|(_, v)| v.iter().any(|(o, _)| *o == pen.loot)).map(|((x, z), _)| (*x, *z)).min_by_key(|(x, z)| w.dist(*x, *z));
        if let Some((x, z)) = loot {
            // a pile we keep clicking that never lands (a stale obj, or one we can't path to without a message): skip it.
            // 2026-11-17: all 10 cow fighters stood still clicking hide tiles for 10+ min.
            let held = w.inv.count(pen.loot);
            let mut tries = LOOT_TRY.lock().unwrap();
            let e = tries.entry(name.to_string()).or_insert(((x, z), Instant::now(), held));
            if e.0 != (x, z) || held != e.2 { *e = ((x, z), Instant::now(), held); }
            if e.1.elapsed() > Duration::from_secs(10) { // 8 tiles of walking is ~5 s
                c.g_bad_tiles.push(((x, z), Instant::now()));
                tries.remove(name);
                return true;
            }
            drop(tries);
            if throttle(&c.g_loot, 1200) { out.take_obj(x, z, pen.loot); c.g_loot = Some(Instant::now()); c.g_loot_tile = Some((x, z)); c.g_op_seq = w.msg_seq; }
            return true;
        }
    }

    // debug (temporary): what this fighter sees, every 30 s
    {
        let mut d = DBG.lock().unwrap();
        if d.get(name).is_none_or(|t: &Instant| t.elapsed() > Duration::from_secs(30)) {
            d.insert(name.to_string(), Instant::now());
            let all: Vec<_> = w.npcs.list.iter().filter(|n| pen.npcs.contains(&n.ntype)).map(|n| (n.nid, n.x, n.z, pen.contains(n.x, n.z))).collect();
            let cl = CLAIMS.lock().unwrap().iter().map(|(k, v)| (*k, v.0.clone())).collect::<Vec<_>>();
            eprintln!("[rcarmy] {}", format!("{name}: FARMDBG pos {:?} target {:?} last_op {:?} npcs {:?} bars {:?} claims {:?} main_if {:?}",
                w.pos(), c.g_target, c.last_op.map(|t| t.elapsed().as_secs()), all, c.g_bad_tiles.iter().map(|(b, _)| *b).collect::<Vec<_>>(), cl, w.main_if));
        }
    }
    let mut claims = CLAIMS.lock().unwrap();
    if c.g_target.is_none() {
        let barred = |nid: u16| c.g_bad_tiles.iter().any(|(b, _)| b.0 < 0 && b.1 == nid as i32);
        let pick = w.npcs.list.iter().filter(|n| pen.npcs.contains(&n.ntype) && pen.contains(n.x, n.z) && !barred(n.nid)
                && claims.get(&n.nid).is_none_or(|(who, _)| who == name))
            .min_by_key(|n| w.dist(n.x, n.z)).map(|n| n.nid);
        match pick {
            Some(nid) => { claims.insert(nid, (name.to_string(), Instant::now())); drop(claims); c.g_target = Some(nid); c.last_op = None; }
            None => {
                drop(claims);
                if w.dist(pen.camp.0, pen.camp.1) > 4 && throttle(&c.g_walk, 3000) { out.move_click(pen.camp.0, pen.camp.1, true); c.g_walk = Some(Instant::now()); }
                return true;
            }
        }
    } else { drop(claims); }
    let Some(nid) = c.g_target else { return true };
    // first op at once; re-attack only when nothing has happened for a while
    let quiet = c.xp_seen.1.is_none_or(|t| t.elapsed().as_millis() > 3600) && w.hurt_at.is_none_or(|t| t.elapsed().as_millis() > 3600);
    if c.last_op.is_none() || (quiet && throttle(&c.last_op, 2400)) {
        out.op_npc(2, nid); c.last_op = Some(Instant::now()); c.g_op_seq = w.msg_seq; c.g_loot_tile = None;
    }
    true
}

/// free this fighter's claims (left the pen, died, mode switched)
pub fn release(name: &str) { CLAIMS.lock().unwrap().retain(|_, (who, _)| who != name); }

/// A cow fighter hands its hides to the runner: enough to be worth a trade, or a trade already under way.
pub fn giving(name: &str, w: &World, s: &Shared) -> bool {
    if w.inv.count(COW_HIDE) >= GIVE_AT {
        let mut d = DBG.lock().unwrap();
        let k = format!("give:{name}");
        if d.get(&k).is_none_or(|t: &Instant| t.elapsed() > Duration::from_secs(20)) {
            d.insert(k, Instant::now());
            let owner = desk_owner();
            eprintln!("[rcarmy] {name}: FARMDBG give: on {} pen {:?} here {} owner {:?} owner_live {:?} cur {:?} queued {}", on(), pen_of(name).map(|p| p.name), COWS.here(w),
                owner, owner.as_ref().and_then(|o| s.live.get(o)).map(|l| (l.online, l.pos)), s.hides_q.current, s.hides_q.queue.iter().any(|n| n == name));
        }
    }
    if !on() || !pen_of(name).is_some_and(|p| std::ptr::eq(p, &COWS)) || !COWS.here(w) { return false; }
    let Some(owner) = desk_owner() else { return false };
    if !s.live.get(&owner).is_some_and(|l| l.online && l.pos.is_some_and(|(x, z, _)| COWS.contains(x, z))) { return false; }
    let queued = s.hides_q.current.as_deref() == Some(name) || s.hides_q.queue.iter().any(|n| n == name);
    crate::army::in_trade(w) || (queued && w.has(COW_HIDE)) || w.inv.count(COW_HIDE) >= GIVE_AT || (w.has(COW_HIDE) && w.free_slots() == 0)
}

/// Fighter planner in farm mode (army::plan, Job::Duelist). Before leaving the guard camp the fighter banks its guard
/// loot at the Falador west bank (iron daggers, bones: up to 23 slots, 2026-11-17); after that, only its pen's item is
/// ever picked up.
pub fn fighter_plan(name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    let Some(pen) = pen_of(name) else { return vec![] };
    if pen.here(w) || w.region() != Region::Surface { return vec![]; }
    let keep = |o: u16| FOOD.contains(&o) || o == crate::ids::COINS || o == COW_HIDE || o == FEATHER || o == crate::duel::WOODEN_SHIELD || crate::body::keep(o);
    let near_fal = w.dist(crate::guards::WEST_BANK.0, crate::guards::WEST_BANK.1) <= 25 || crate::guards::in_camp(w);
    if near_fal {
        let mut junk: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keep(*o)).collect();
        junk.sort(); junk.dedup();
        if !junk.is_empty() {
            return vec![Action::WalkNear(crate::guards::WEST_BANK.0, crate::guards::WEST_BANK.1, 1),
                Action::BankOps { booth: crate::guards::WEST_BOOTH, ops: junk.into_iter().map(BankOp::DepositAll).collect(), timeout: 45 }];
        }
        return vec![Action::Route(pen.from_fal.into())];
    }
    // (spawn_* only from the spawn itself: inside Lumbridge castle its first leg is behind walls; to_tower handles the castle)
    if w.dist(crate::army::SPAWN.0, crate::army::SPAWN.1) <= 12 && on_route(rt, pen.from_spawn, w, 25) { return vec![Action::Route(pen.from_spawn.into())]; }
    for r in [pen.from_fal, pen.from_tower] { if on_route(rt, r, w, 25) { return vec![Action::Route(r.into())]; } }
    let mut v = crate::army::to_tower(w, rt);
    v.push(Action::Route(pen.from_tower.into()));
    v
}
fn on_route(rt: &Routes, name: &str, w: &World, d: i32) -> bool {
    use crate::routes::Step;
    rt.get(name).is_some_and(|r| w.dist(r.from.0, r.from.1) <= d || r.steps.iter().any(|s| matches!(s, Step::Walk(x, z) if w.dist(*x, *z) <= d)))
}

/// Hide runner planner: in the cow field with room → stand at the desk (hide_runner_tick trades); short of room → bank
/// everything but the pickaxe at Draynor; anywhere else → walk to the cow field.
pub fn runner_plan(w: &World, rt: &Routes) -> Vec<Action> {
    // recruited miners can be in the essence mine (Aubury's teleport): portal out first (2026-11-17: both were)
    if let Some(v) = crate::army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let keep = |o: u16| o == crate::ids::BRONZE_PICKAXE;
    let mut dep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keep(*o)).collect();
    dep.sort(); dep.dedup();
    let full = (w.free_slots() as u32) < HIDE_CAP && !dep.is_empty();
    if w.dist(DRAYNOR_BANK.0, DRAYNOR_BANK.1) <= 6 {
        if !dep.is_empty() {
            return vec![Action::WalkNear(DRAYNOR_BANK.0, DRAYNOR_BANK.1, 1), Action::BankOps { booth: DRAYNOR_BOOTH, ops: dep.into_iter().map(BankOp::DepositAll).collect(), timeout: 45 }];
        }
        return vec![Action::Route("draynor_bank_to_cows".into())];
    }
    if COWS.here(w) {
        if full { return vec![Action::Route("cows_to_draynor_bank".into()), Action::WalkNear(DRAYNOR_BANK.0, DRAYNOR_BANK.1, 1)]; }
        if w.dist(DESK.0, DESK.1) > 2 { return vec![Action::WalkNear(DESK.0, DESK.1, 1)]; }
        return vec![];
    }
    if full && on_route(rt, "cows_to_draynor_bank", w, 25) { return vec![Action::Route("cows_to_draynor_bank".into())]; }
    for r in ["draynor_bank_to_cows", "varrock_bank_to_cows", "spawn_to_cows", "tower_to_cows"] {
        if on_route(rt, r, w, 25) { return vec![Action::Route(r.into())]; }
    }
    let mut v = crate::army::to_tower(w, rt);
    v.push(Action::Route("tower_to_cows".into()));
    v
}

/// Hide runner role loop: hold the desk while standing in the cow field with room; let go when leaving.
pub fn runner_tick(name: &str, w: &World, out: &mut Out, exec: &Exec, sh: &Arc<Mutex<Shared>>, tc: &mut crate::army::TradeCtl) {
    let at_desk = COWS.here(w) && w.dist(DESK.0, DESK.1) <= 3 && (w.free_slots() as u32) >= HIDE_CAP;
    // banked: the hides we carried vanished at the Draynor bank
    {
        let hides = w.inv.count(COW_HIDE);
        let mut seen = HIDES_SEEN.lock().unwrap();
        let prev = seen.insert(name.to_string(), hides).unwrap_or(hides);
        if hides == 0 && prev > 0 && w.dist(DRAYNOR_BANK.0, DRAYNOR_BANK.1) <= 6 { let mut st = STATS.lock().unwrap(); st.hides_banked += prev as u64; st.trips += 1; }
    }
    {
        let s = sh.lock().unwrap();
        let mut o = DESK_OWNER.lock().unwrap();
        let mine = o.as_deref() == Some(name);
        if mine && !at_desk && !crate::army::in_trade(w) { *o = None; }
        // claim a free desk, or one whose holder left the field / went offline
        let stale = o.as_ref().is_some_and(|n| n != name && !s.live.get(n).is_some_and(|l| l.online && l.pos.is_some_and(|(x, z, _)| COWS.contains(x, z))));
        if at_desk && !exec.busy() && (o.is_none() || stale) { *o = Some(name.to_string()); }
    }
    if desk_owner().as_deref() == Some(name) && !exec.busy() { crate::army::desk_tick_pub(w, out, sh, tc, crate::army::Desk::Hides); }
}
