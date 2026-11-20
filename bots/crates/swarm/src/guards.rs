//! Guard pack: the combat family fights the multi-combat guards in north-west Falador together (docs/COMBAT.md).
//! Players don't block each other, so the whole pack stacks on one guard: it dies in a few seconds and lands at most a
//! hit or two. Kills are limited by respawns (~60 s, 11 multi-combat guards), not by fighting. Drops are private to
//! the killer for a while, so every bot loots what it can see: body talismans (3/128) and coins.
//!
//! Switched on with `"duel_mode": "guards"` in the control file (GUARDS_MODE). Duelists finish a running duel first.

use crate::duel::DuelCtl;
use crate::net::Out;
use crate::world::World;
use crate::army::Shared;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

/// guard1 (pack/npc.pack 9): level 21, 22 hp, not aggressive, respawnrate 100 ticks
pub const NPC_GUARD: u16 = 9;
pub const BODY_TALISMAN: u16 = 1446;
const COINS: u16 = 995;
const FOOD: [u16; 2] = [315, 2309]; // shrimp, bread (tutorial kit)
/// what a guard fighter carries (a body talisman is banked at once, user 2026-11-15); everything else is banked at the Falador west bank on arrival
pub fn keep(o: u16) -> bool { [315, 2309, COINS, crate::duel::WOODEN_SHIELD].contains(&o) || crate::duel::WEAPONS.contains(&o) || crate::body::keep(o) }
/// Falador west bank: stand tile and a booth (pack/loc.pack 2213 at 2945-2949,3367, m46_52.jm2)
pub const WEST_BANK: (i32, i32) = (2946, 3368);
pub const WEST_BOOTH: (u16, i32, i32) = (crate::ids::LOC_BANK_BOOTH, 2946, 3367);
/// the camp: middle of the 5-guard cluster (spawns 2950-2968, 3379-3384), routes end here
pub const CAMP: (i32, i32) = (2958, 3383);
/// NW Falador multi-combat guards incl. the 3 at the north gate (2964-2968, 3396-3398); all spawns in multiway zones
const ZONE: (i32, i32, i32, i32) = (2942, 3372, 2976, 3402);

/// fighters that have banked their kit since this process started (the first bank on arrival is unconditional)
pub static BANKED: std::sync::LazyLock<Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);
pub fn banked(name: &str) -> bool { BANKED.lock().unwrap().contains(name) }
pub static GUARDS_MODE: AtomicBool = AtomicBool::new(false);
pub fn on() -> bool { GUARDS_MODE.load(Ordering::Relaxed) }

pub fn in_camp(w: &World) -> bool {
    w.pos().is_some_and(|(x, z, l)| l == 0 && (ZONE.0..=ZONE.2).contains(&x) && (ZONE.1..=ZONE.3).contains(&z))
}
fn in_zone(x: i32, z: i32) -> bool { (ZONE.0..=ZONE.2).contains(&x) && (ZONE.1..=ZONE.3).contains(&z) }

/// One think in guard mode. Returns false when not at the camp (the planner walks us there).
pub fn tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, c: &mut DuelCtl, hp_now: u8, hp_max: u8) -> bool {
    let throttle = |t: &Option<Instant>, ms: u128| t.is_none_or(|t| t.elapsed().as_millis() >= ms);
    // a duel window left over from the switch: close it
    if w.main_if.is_some() { if throttle(&c.g_close, 1200) { out.close_modal(); c.g_close = Some(Instant::now()); } return true; }
    if !in_camp(w) { return false; }

    // talisman count: bin/rcarmy.rs (session loop; this tick doesn't run while the bank trip is busy)

    // eat below half (a guard hits up to 3; the pack rarely lets one live long, so this is a backstop)
    if hp_now * 2 < hp_max {
        if let Some((o, slot)) = FOOD.iter().find_map(|o| w.inv.first_slot(*o).map(|s| (*o, s))) {
            if throttle(&c.g_eat, 1800) { out.op_held1(o, slot); c.g_eat = Some(Instant::now()); return true; }
        }
    }

    // loot: anything we can see near us (drops are private to the killer at first)
    // everything (user: bones too, "pick up everything"), inside the camp only; full inventory → the planner banks
    if w.inv.slots.iter().flatten().all(|(o, _)| keep(*o)) { BANKED.lock().unwrap().insert(name.to_string()); }
    // an item we couldn't reach (behind a wall): skip that tile for 2 min
    if let Some(t) = c.g_loot_tile { if w.msg_since(c.g_op_seq, "I can't reach that") { c.g_bad_tiles.push((t, Instant::now())); c.g_loot_tile = None; c.g_op_seq = w.msg_seq; } }
    c.g_bad_tiles.retain(|(_, t)| t.elapsed() < Duration::from_secs(120));
    let bad = c.g_bad_tiles.clone();
    let loot = w.objs.iter().filter(|((x, z), _)| w.dist(*x, *z) <= 8 && in_zone(*x, *z) && !bad.iter().any(|(b, _)| *b == (*x, *z)))
        .flat_map(|((x, z), v)| v.iter().map(move |(o, _)| (*x, *z, *o)))
        .min_by_key(|(x, z, _)| w.dist(*x, *z));
    if let Some((x, z, o)) = loot {
        if (w.free_slots() > 0 || w.has(o)) && throttle(&c.g_loot, 1200) { out.take_obj(x, z, o); c.g_loot = Some(Instant::now()); c.g_loot_tile = Some((x, z)); c.g_op_seq = w.msg_seq; return true; }
    }

    // shared target: keep it while anyone can see it; else the guard nearest the camp that we can see.
    // "I can't reach that" (a guard behind a wall or a closed door, e.g. the house at 2955-2961,3384-3387) bars that
    // guard for the whole pack for 2 min; every bot spammed the message at one unreachable guard (2026-11-15).
    let visible = |nid: u16| w.npcs.list.iter().any(|n| n.nid == nid && n.ntype == NPC_GUARD);
    let unreachable = c.g_loot_tile.is_none() && c.last_op.is_some() && w.msg_since(c.g_op_seq, "I can't reach that");
    let target = {
        let mut s = sh.lock().unwrap();
        if unreachable {
            if let Some(t) = c.g_target {
                if !s.duel.unreachable.contains_key(&t) { s.event(format!("{name}: GUARDS can't reach guard #{t}; the pack skips it for 2 min")); }
                s.duel.unreachable.insert(t, Instant::now());
                if s.duel.guard_target.is_some_and(|g| g.0 == t) { s.duel.guard_target = None; }
            }
            c.g_op_seq = w.msg_seq;
        }
        s.duel.unreachable.retain(|_, t| t.elapsed() < Duration::from_secs(120));
        let keep = s.duel.guard_target.filter(|(nid, at)| visible(*nid) || at.elapsed() < Duration::from_secs(3));
        match keep {
            Some((nid, _)) => { if visible(nid) { s.duel.guard_target = Some((nid, Instant::now())); } Some(nid) }
            None => {
                // the old target is gone (dead, or out of everyone's sight): count a kill
                if s.duel.guard_target.is_some() {
                    s.duel.kills += 1; s.duel.kill_times.push_back(Instant::now());
                    while s.duel.kill_times.len() > 500 { s.duel.kill_times.pop_front(); }
                }
                let pick = w.npcs.list.iter().filter(|n| n.ntype == NPC_GUARD && in_zone(n.x, n.z) && !s.duel.unreachable.contains_key(&n.nid))
                    .min_by_key(|n| (n.x - CAMP.0).abs().max((n.z - CAMP.1).abs())).map(|n| n.nid);
                s.duel.guard_target = pick.map(|n| (n, Instant::now()));
                // everyone attacks on one tick: the first try waits for a shared moment one tick from now, by which
                // every session has seen the new target (each thinks on its frame, so all sends land in one tick)
                s.duel.attack_at = Some(Instant::now() + Duration::from_millis(600));
                pick
            }
        }
    };
    let attack_at = sh.lock().unwrap().duel.attack_at;
    let Some(nid) = target else {
        // nothing alive in sight: wait at the camp middle for respawns
        if w.dist(CAMP.0, CAMP.1) > 3 && throttle(&c.g_walk, 3000) { out.move_click(CAMP.0, CAMP.1, true); c.g_walk = Some(Instant::now()); }
        return true;
    };
    // first try on a new target at once; then re-attack only when nothing has happened for a while (slow, safe
    // fallback: an op while already fighting it is harmless, but never spam it)
    let fresh = c.g_target != Some(nid) && attack_at.is_none_or(|t| Instant::now() >= t);
    let quiet = c.xp_seen.1.is_none_or(|t| t.elapsed().as_millis() > 3600) && w.hurt_at.is_none_or(|t| t.elapsed().as_millis() > 3600);
    if visible(nid) && (fresh || (c.g_target == Some(nid) && quiet && throttle(&c.last_op, 2400))) {
        out.op_npc(2, nid); c.last_op = Some(Instant::now()); c.g_target = Some(nid); c.g_op_seq = w.msg_seq; c.g_loot_tile = None;
    }
    true
}

// ---- travel as a pack: everyone follows one leader to the camp ----------------------------------------------------

/// bots whose planner must stay idle this think: following the leader (the server walks them), or the leader
/// waiting in the lobby for the pack
pub static HOLD: std::sync::LazyLock<Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);
pub fn hold_off(name: &str) { hold(name, false); }
/// the planner may route this bot out of the duel lobby (travel_tick decided: we lead and stopped waiting, or the
/// leader is out of sight). The planner runs before travel_tick in a think, so in the lobby it waits for this.
pub static RELEASED: std::sync::LazyLock<Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);
pub fn released(name: &str) -> bool { RELEASED.lock().unwrap().contains(name) }
fn release(name: &str, on: bool) { let mut h = RELEASED.lock().unwrap(); if on { h.insert(name.to_string()); } else { h.remove(name); } }
pub fn holding(name: &str) -> bool { HOLD.lock().unwrap().contains(name) }
fn hold(name: &str, on: bool) { let mut h = HOLD.lock().unwrap(); if on { h.insert(name.to_string()); } else { h.remove(name); } }

/// the pack leader: the alphabetically first duelist that is online
fn leader(s: &Shared) -> Option<String> {
    s.roster.iter().filter(|m| m.job == crate::army::Job::Duelist).map(|m| m.name.clone())
        .filter(|n| s.live.get(n).is_some_and(|l| l.online)).min()
}

/// On the way to the camp (guard mode, not there yet). The leader walks the route (after waiting up to 60 s in the
/// duel lobby for the pack); the rest follow it with the server's own Follow (OPPLAYER3: the follower steps onto the
/// leader's previous tile, so it takes the same doors). Fallback, slower and safe: a follower that can't see the
/// leader (> 12 tiles) walks the route itself.
pub fn travel_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, c: &mut DuelCtl) {
    let (lead, lead_live) = {
        let s = sh.lock().unwrap();
        let l = leader(&s);
        let live = l.as_ref().and_then(|l| s.live.get(l)).and_then(|l| l.pid.zip(l.pos));
        (l, live)
    };
    if lead.as_deref() == Some(name) {
        // wait in the lobby until the pack is here (every other duelist out of the fight arenas and within 15 tiles)
        let waiting = crate::duel::in_duel_area(w) && c.g_wait.get_or_insert_with(Instant::now).elapsed() < Duration::from_secs(60) && {
            let s = sh.lock().unwrap();
            let me = w.pos();
            s.roster.iter().filter(|m| m.job == crate::army::Job::Duelist && m.name != name).filter_map(|m| s.live.get(&m.name)).filter(|l| l.online)
                .any(|l| l.pos.zip(me).is_none_or(|((x, z, _), (mx, mz, _))| (x - mx).abs().max((z - mz).abs()) > 15))
        };
        hold(name, waiting); release(name, !waiting);
        return;
    }
    c.g_wait = None;
    // both in the duel lobby but apart (it's ~25 tiles across): walk to the leader first, then follow
    if let Some((_, (x, z, _))) = lead_live {
        let lead_in_lobby = (3328..=3393).contains(&x) && (3203..=3325).contains(&z);
        if lead_in_lobby && crate::duel::in_duel_area(w) && w.dist(x, z) > 12 {
            hold(name, true); release(name, false);
            if c.g_walk.is_none_or(|t| t.elapsed().as_millis() > 2400) { out.move_click(x, z, true); c.g_walk = Some(Instant::now()); }
            return;
        }
    }
    let near = lead_live.and_then(|(pid, (x, z, _))| (w.dist(x, z) <= 12).then_some((pid, x, z)));
    let Some((pid, lx, lz)) = near else { hold(name, false); release(name, true); return }; // fallback: our own route
    hold(name, true); release(name, false);
    // first follow at once; re-send only when it plainly isn't working (still > 3 tiles behind 4.8 s later)
    let fresh = c.g_follow.is_none();
    if fresh || (w.dist(lx, lz) > 3 && c.g_follow.is_some_and(|t| t.elapsed().as_millis() > 4800)) {
        out.op_player(3, pid); c.g_follow = Some(Instant::now());
    }
}


/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, HOLD);
    crate::held!(v, BANKED);
    crate::held!(v, RELEASED);
}
