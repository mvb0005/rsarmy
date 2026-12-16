//! One trade engine for every desk (docs/AUDIT-2026-11-17.md step 5). A desk is an *owner* account standing at a spot
//! that partners queue up at; each trade moves a load of items one way: to the owner (thieves hand coins in) or to the
//! partner (the Quartermaster hands a smelter iron-ore notes). The fleet's desks run here; the army's (army.rs
//! `desk_tick` / `runner_trade`, whose guards this ports) can move onto it one by one.
//!
//! The rules, each learned on the army desks:
//! - **One op per side.** The partner asks once (re-asks after 4 s with nothing open, or 1.2 s after "busy"); the owner
//!   answers that request exactly once. A second op landing after the window opened restarts the interaction and
//!   closes the trade ("Other player declined trade").
//! - **The window gap.** Between the trade and confirm screens `main_if` is None for a frame: no op within 1.5 s of a
//!   window, or it closes the trade.
//! - **Success is the items, not the window.** At the pick the owner notes how many of each load item it holds; the
//!   trade is done when those counts moved by the load (to the owner: up; to the partner: down). A window that closed
//!   without that, 2 s on (the inventory update can trail the close), is a failed trade.
//! - **Benching.** 3 failed trades in a row with one partner bench it for 60 s; 5 desk-wide reset the desk.
//! - **Timeout and requeue.** No progress (window, offer) for `timeout` and the partner goes back in line or out of it,
//!   per the desk's `Requeue` rule.
//! - **Measured.** Every trade logs a RATE line in the owner's frames (World.frames): pick → request heard → window →
//!   confirm screen → done, the format the army's crafter desk uses, so desks compare against its 8-tick cycle.
//!
//! State lives in `Shared.desks` (by desk name), never in a module static: a hot reload rebuilds `Shared`, and the
//! owner is resolved by the caller from the roster every think.
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use crate::army::{in_trade, Live, Shared};
use crate::ids::*;
use crate::net::Out;
use crate::world::World;

/// which way the load moves
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flow { /** the partner gives, the owner takes */ ToOwner, /** the owner gives, the partner takes */ ToPartner }

/// what happens to a partner whose trade timed out (no progress for `timeout`)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Requeue { /** back of the line */ Always, /** back of the line if it still holds the load (to-owner desks) */ IfHolding, /** out of the line */ Never }

pub struct DeskSpec {
    pub name: &'static str,
    pub flow: Flow,
    /// where the owner stands; partners within `radius` of it are served
    pub at: (i32, i32),
    /// the floor it's on (0 for every desk but the Cutler's knife desk, upstairs in Varrock)
    pub level: u8,
    pub radius: i32,
    pub timeout: Duration,
    pub requeue: Requeue,
}

/// a load: (obj, count); count 0 = everything the giver holds of it
pub type Load = Vec<(u16, u32)>;

/// A load of `[(ANY, 0)]` is "whatever the partner offers" (the Architect's desk, architect.rs): the owner is ready when
/// the partner's offer is not empty, and success is any item of the owner's inventory rising after "Accepted trade."
pub const ANY: u16 = u16::MAX - 1;
fn is_any(l: &Load) -> bool { l.iter().any(|(o, _)| *o == ANY) }
/// the owner's inventory (and its trade offer: it is ours until the trade completes) summed by obj
fn inv_totals(w: &World) -> Vec<(u16, u32)> {
    let mut m: std::collections::BTreeMap<u16, u32> = Default::default();
    for (o, n) in w.inv.slots.iter().flatten().chain(w.trade_mine.slots.iter().flatten()) { *m.entry(*o).or_default() += *n; }
    m.into_iter().collect()
}
/// what rose between two inventory totals: (obj, count)
pub fn rose(before: &[(u16, u32)], now: &[(u16, u32)]) -> Vec<(u16, u32)> {
    now.iter().filter_map(|(o, n)| { let b = before.iter().find(|(x, _)| x == o).map_or(0, |(_, b)| *b); (*n > b).then_some((*o, n - b)) }).collect()
}

/// one completed trade of an ANY desk, as the owner saw it (the Architect's tally source)
#[derive(Clone, Debug, PartialEq)]
pub struct Delivered { pub partner: String, pub items: Vec<(u16, u32)>, pub ticks: u64, pub at: u64 }

#[derive(Default)]
pub struct DeskState {
    /// partner -> (when it last sent the owner a trade request, the pick_id it believed was its turn); read by the stranger-window event
    pub asked: std::collections::HashMap<String, (Instant, u64)>,
    /// diagnostics (BACKLOG 37): partner -> (s after the pick of its first ask this pick, pick_id); and the giver's tiles from the owner at the pick
    pub first_ask: std::collections::HashMap<String, (f32, u64)>,
    pub pick_dist: Option<i32>,
    pub queue: VecDeque<String>,
    pub current: Option<String>,
    /// a desk that several accounts can hold (the farm's hide runners): who holds it now. The caller resolves and
    /// stores it (it lives here, in `Shared`, so a hot reload re-resolves it); the engine never reads it.
    pub owner: Option<String>,
    /// the load agreed with the current partner at the pick
    pub load: Load,
    /// the owner's counts of the load's objs at the pick (success = the delta)
    before: Vec<u32>,
    /// ANY loads: the owner's inventory totals at the pick
    before_inv: Vec<(u16, u32)>,
    /// completed ANY trades not yet drained by the tally writer
    pub delivered: VecDeque<Delivered>,
    picked: Option<Instant>,
    progress: Option<Instant>,
    was_open: bool,
    closed_at: Option<Instant>,
    pub fails_row: u32,
    partner_fails: HashMap<String, u32>,
    benched: HashMap<String, Instant>,
    /// latest "<name>:tradereq:" the owner heard: (name, when, owner frame)
    req: Option<(String, Instant, u64)>,
    // the owner's frames at each step of the current trade (RATE line)
    f_pick: u64, f_req: Option<u64>, f_open: Option<u64>, f_confirm: Option<u64>,
    /// partners still waiting when this one was picked (None: adopted from an open window)
    q_pick: Option<usize>,
    /// every main_if change the owner saw during the trade: (frames since the pick, main_if), for the RATE line
    trace: Vec<(u64, Option<u16>)>,
    peek: String,
    /// bumped at every pick: a partner re-picked before it saw the last turn end starts its turn afresh
    pub pick_id: u64,
    /// the owner's message seq at the pick: "Accepted trade." after it is the server's word that the trade completed
    msg_pick: u64,

    /// trades done, and items moved
    pub done: u64, pub moved: u64,
    /// per-trade ticks, newest last: (partner, items, total ticks)
    pub rates: VecDeque<(String, u32, u64)>,
}

/// Turns in a row a partner may time out before the desk benches it. Only a trade that completes clears the count, so one partner
/// that never opens its window can no longer hold the desk by being re-queued every 20 s (Oli Forger at pantry_out: 280 timeouts
/// in 100 min while 21 givers waited at pantry_in, 2026-12-13).
pub const TIMEOUT_BENCH_AFTER: u32 = 3;
/// how long such a partner sits out (the 60 s of the plain bench check, plus this much)
pub const TIMEOUT_BENCH_EXTRA: Duration = Duration::from_secs(120);

impl DeskState {
    /// A partner's turn timed out: count it, and after TIMEOUT_BENCH_AFTER in a row bench it (every bench check reads `elapsed() < 60 s`,
    /// so a stamp in the future holds it that much longer) and drop it from the line. Returns whether it was benched.
    pub fn note_timeout(&mut self, partner: &str) -> bool {
        let pf = { let e = self.partner_fails.entry(partner.to_string()).or_insert(0); *e += 1; *e };
        if pf < TIMEOUT_BENCH_AFTER { return false; }
        self.partner_fails.remove(partner);
        self.benched.insert(partner.to_string(), Instant::now() + TIMEOUT_BENCH_EXTRA);
        self.queue.retain(|n| n != partner);
        true
    }
}

/// per-session trade control (owner or partner)
#[derive(Default)]
pub struct DeskCtl {
    requested: Option<Instant>,
    answered: Option<Instant>,
    /// last think a trade window was up
    seen: Option<Instant>,
    acc_main: Option<Instant>,
    acc_conf: Option<Instant>,
    offered: Option<Instant>,
    /// offer-X pressed: (the count-dialog seq at that moment, the amount to answer)
    x: Option<(u64, u32)>,
    req_seq: u64,
    /// the desk's pick_id of our current turn (partner side)
    turn: Option<u64>,
    /// owner: the frame the window's "Trading With" name first disagreed with our partner (the text arrives a frame
    /// after the window opens: the first frame still names the last trade's partner)
    mismatch_since: Option<u64>,
    /// partner: last move click toward the owner (it walks over before asking)
    walked: Option<Instant>,
    /// partner: (when, our tile, distance to the owner) at the first far-walk click of this stretch; see `walk_stuck`
    walk_ref: Option<(Instant, (i32, i32), i32)>,
    /// partner: the owner's tile when the walk made no progress: the caller hands the bot to the web walker (doors) with `take_travel`
    travel: Option<(i32, i32)>,
}

/// how long a partner's click-walk toward the owner may leave it where it was before the web walker takes over
const WALK_STUCK_AFTER: Duration = Duration::from_secs(6);
/// true when a far partner's walk has made no progress for WALK_STUCK_AFTER: still within 1 tile of where the stretch began
/// and no closer to the owner. (A wall or shut door in between: the click-walk never gets closer, 2026-12-14.) Re-arms itself.
fn walk_stuck(r: &mut Option<(Instant, (i32, i32), i32)>, now: Instant, pos: (i32, i32), dist: i32) -> bool {
    match *r {
        Some((t, p, d)) if (p.0 - pos.0).abs().max((p.1 - pos.1).abs()) < 2 && dist >= d => {
            if now.duration_since(t) >= WALK_STUCK_AFTER { *r = None; true } else { false }
        }
        _ => { *r = Some((now, pos, dist)); false }
    }
}

impl DeskCtl {
    /// the owner's tile to Travel to when the partner's walk got stuck (once per detection)
    pub fn take_travel(&mut self) -> Option<(i32, i32)> { self.travel.take() }
    /// the last think a trade window was up (the caller's own "no other op within 3 s of a window" guards read it)
    pub fn seen(&self) -> Option<Instant> { self.seen }
    /// a trade window was up within `d`: the caller's planner and ops wait (between the two trade screens `main_if` is
    /// None for a frame and the offered load reads as gone from the pack; a step planned there closes the confirm screen)
    pub fn recent(&self, d: Duration) -> bool { self.seen.is_some_and(|t| t.elapsed() < d) }
}

fn state<'a>(s: &'a mut Shared, spec: &DeskSpec) -> &'a mut DeskState { s.desks.entry(spec.name).or_default() }

/// trademain's "Trading With: <name>" (the window says who the trade is with; it outlives the screen gap)
pub const COM_TRADE_OTHERPLAYER: u16 = 3417;
pub fn window_partner(w: &World) -> Option<String> { w.texts.get(&COM_TRADE_OTHERPLAYER).and_then(|t| t.split_once(": ").map(|(_, n)| n.trim().to_string())) }

/// frame of the last GIVER line (a timeout burst logs one per ~3 s, not one per timeout)
static GIVER_NOTE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn near(l: &Live, spec: &DeskSpec) -> bool {
    l.online && l.pos.is_some_and(|(x, z, lv)| lv == spec.level && (x - spec.at.0).abs().max((z - spec.at.1).abs()) <= spec.radius)
}

/// A queued pantry partner whose exec moved on (its live state is a bank, a travel, a walk: not "at the desk", which only a think that
/// ran its desk code publishes) never asks: picking it cost the desk the 20 s timeout, ~10 per 30 min at pantry_in/pantry_out
/// (BACKLOG 47, 2026-12-14). It leaves the line and re-queues itself when its desk code runs again. Pantry desks only.
fn left_the_desk(spec: &DeskSpec, l: &Live) -> bool { spec.name.starts_with("pantry_") && l.state != "at the desk" }

/// the partner being served at this desk
pub fn current(sh: &Arc<Mutex<Shared>>, spec: &DeskSpec) -> Option<String> { sh.lock().desks.get(spec.name).and_then(|d| d.current.clone()) }
/// anyone waiting or being served
pub fn has_work(sh: &Arc<Mutex<Shared>>, spec: &DeskSpec) -> bool { sh.lock().desks.get(spec.name).is_some_and(|d| d.current.is_some() || !d.queue.is_empty()) }
/// in line or being served
pub fn in_line(sh: &Arc<Mutex<Shared>>, spec: &DeskSpec, name: &str) -> bool { in_line_locked(&sh.lock(), spec, name) }
/// `name` has a turn at any desk: it is a desk's partner now, in a desk's line, or the recorded holder of a desk with a partner
/// (deliver/handover start only outside every desk turn)
pub fn turn_of(s: &Shared, name: &str) -> bool {
    s.desks.values().any(|d| d.current.as_deref() == Some(name) || d.queue.iter().any(|n| n == name) || (d.owner.as_deref() == Some(name) && d.current.is_some()))
}
/// `in_line` for a caller already holding Shared
pub fn in_line_locked(s: &Shared, spec: &DeskSpec, name: &str) -> bool {
    s.desks.get(spec.name).is_some_and(|d| d.current.as_deref() == Some(name) || d.queue.iter().any(|n| n == name))
}
/// paid: leave the line but NOT the counter. The owner books the trade (RATE line, done, CHAT served) on its own think
/// once the window closed and "Accepted trade." arrived; clearing `current` from our side first (we see the coins a
/// moment before it does) made it skip the booking: Mae Steel's answered ask, 2026-11-22
pub fn leave_paid(sh: &Arc<Mutex<Shared>>, spec: &DeskSpec, name: &str) {
    let mut s = sh.lock();
    state(&mut s, spec).queue.retain(|n| n != name);
}
/// leave the line (and the counter): a partner that walked off or no longer needs the trade
pub fn leave(sh: &Arc<Mutex<Shared>>, spec: &DeskSpec, name: &str) {
    let mut s = sh.lock();
    let d = state(&mut s, spec);
    d.queue.retain(|n| n != name);
    if d.current.as_deref() == Some(name) { d.current = None; }
}
/// the owner heard "<who>:tradereq:" (every desk it owns gets it; each answers only its own current partner)
pub fn heard_request(sh: &Arc<Mutex<Shared>>, specs: &[&DeskSpec], who: &str, frame: u64) {
    let mut s = sh.lock();
    for spec in specs { state(&mut s, spec).req = Some((who.to_string(), Instant::now(), frame)); }
}

/// put `name` at the back of the line (chat answered it: chatmarket)
/// the partner is inside its 60 s bench at this desk (failed 3 trades in a row): it must not open windows meanwhile
pub fn is_benched(sh: &Arc<Mutex<Shared>>, desk: &str, who: &str) -> bool {
    sh.lock().desks.get(desk).is_some_and(|d| d.benched.iter().any(|(n, t)| n.eq_ignore_ascii_case(who) && t.elapsed() < Duration::from_secs(60)))
}
/// `is_benched` for a caller already holding Shared
pub fn is_benched_locked(s: &Shared, desk: &str, who: &str) -> bool {
    s.desks.get(desk).is_some_and(|d| d.benched.iter().any(|(n, t)| n.eq_ignore_ascii_case(who) && t.elapsed() < Duration::from_secs(60)))
}
pub fn enqueue(s: &mut Shared, spec: &DeskSpec, name: &str) {
    let d = state(s, spec);
    if d.current.as_deref() != Some(name) && !d.queue.iter().any(|n| n == name) { d.queue.push_back(name.to_string()); }
}

/// the owner answers a heard request at most this often (the partner asks again every 4 s)
const ANSWER_EVERY: Duration = Duration::from_millis(3500);

fn counts(w: &World, load: &Load) -> Vec<u32> { load.iter().map(|(o, _)| w.inv.count(*o)).collect() }

/// Offer `want` of `obj` (0 = all we hold) into the trade: offer-all when that's everything we hold, offer-1, else
/// offer-X answered on the count dialog. One op per 900 ms; true once the offer is complete.
fn offer(w: &World, out: &mut Out, ctl: &mut DeskCtl, obj: u16, want: u32) -> bool {
    let have = w.inv.count(obj);
    let offered = w.trade_mine.count(obj);
    let goal = if want == 0 { offered + have } else { want };
    if offered >= goal { return true; }
    if let Some((seq, n)) = ctl.x { if w.count_dialog_seq > seq { out.resume_count(n as i32); ctl.x = None; ctl.offered = Some(Instant::now()); } return false; }
    if ctl.offered.is_some_and(|t| t.elapsed() < Duration::from_millis(900)) { return false; }
    let Some(slot) = w.inv.first_slot(obj) else { return false };
    let need = goal - offered;
    if need >= have { out.trade_offer_all(obj, slot); }
    else if need == 1 { out.inv_button(1, obj, slot, COM_TRADESIDE_INV); }
    else { out.inv_button(5, obj, slot, COM_TRADESIDE_INV); ctl.x = Some((w.count_dialog_seq, need)); }
    ctl.offered = Some(Instant::now());
    false
}

/// the other side's offer shows the whole load
fn other_has(w: &World, load: &Load) -> bool { if is_any(load) { return w.trade_other.used() > 0; } load.iter().all(|(o, n)| { let c = w.trade_other.count(*o); if *n == 0 { c > 0 } else { c >= *n } }) }

/// The owner's think at its desk spot. `specs` in priority order (one owner can run several desks, one partner at a
/// time across all of them); `load_for` says what the trade with a picked partner moves, or None to skip that partner
/// (nothing to give it, it no longer qualifies). Returns whether a trade is in progress.
pub fn owner_tick(owner: &str, specs: &[&DeskSpec], w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl,
                  load_for: &dyn Fn(&Shared, &DeskSpec, &str) -> Option<Load>) -> bool {
    let mut s = sh.lock();
    // the desk with a partner, else pick the next partner from the first desk (in priority order) that has one here
    let mut active = specs.iter().find(|spec| s.desks.get(spec.name).is_some_and(|d| d.current.is_some())).copied();
    // Believe the window: an open trade whose partner isn't the current one
    // is a turn that ended while its window was still opening (a 12 s timeout on a thief walking in from its mark).
    // Unowned, its confirm screen sat 20 s until a watchdog closed it, and the desk picked the next partner into it
    // (2026-11-17, the coin desks). Adopt the window's partner if it's in one of our lines; close a stranger's window.
    // (only once the name has disagreed for 3 frames: on a window's first frame the text is still the last trade's,
    // and acting on that closed 238 fresh windows in 7 minutes as "strangers", 2026-11-17)
    if !in_trade(w) { ctl.mismatch_since = None; }
    if in_trade(w) {
        if let Some(who) = window_partner(w) {
            let is = |n: &str| n.eq_ignore_ascii_case(&who);
            // a partner whose 60 s bench has run out and that still trades (its ask was answered once; the bench dropped its queue
            // entry): back in line, instead of its window closed as a stranger's every 300 s (Cy Steel, 2026-11-26)
            for sp in specs {
                if let Some(d) = s.desks.get_mut(sp.name) {
                    let key = d.benched.keys().find(|n| is(n)).cloned();
                    if let Some(k) = key {
                        if d.benched[&k].elapsed() >= Duration::from_secs(60) && d.current.is_none() { d.benched.remove(&k); d.queue.push_back(k); }
                    }
                }
            }
            let cur_ok = active.is_some_and(|sp| s.desks.get(sp.name).and_then(|d| d.current.as_deref()).is_some_and(is));
            if cur_ok { ctl.mismatch_since = None; }
            let settled = !cur_ok && w.frames.saturating_sub(*ctl.mismatch_since.get_or_insert(w.frames)) >= 3;
            if settled {
                let found = specs.iter().copied().find(|sp| s.desks.get(sp.name).is_some_and(|d| d.queue.iter().any(|n| is(n)) || d.current.as_deref().is_some_and(is)));
                let name = found.and_then(|sp| s.desks.get(sp.name).and_then(|d| d.queue.iter().chain(d.current.iter()).find(|n| is(n)).cloned()));
                let load = match (found, &name) { (Some(sp), Some(n)) => load_for(&s, sp, n), _ => None };
                match (found, name, load) {
                    (Some(sp), Some(n), Some(load)) => {
                        let was = active.and_then(|a| s.desks.get(a.name).and_then(|d| d.current.clone()));
                        for other in specs { if let Some(d) = s.desks.get_mut(other.name) { if let Some(c) = d.current.take() { if !is(&c) { d.queue.push_front(c); } } } }
                        // what we hold of the load, counting what's already in our offer (it's ours until the trade completes)
                        let before: Vec<u32> = load.iter().map(|(o, _)| w.inv.count(*o) + w.trade_mine.count(*o)).collect();
                        let before_inv = inv_totals(w);
                        let d = state(&mut s, sp);
                        d.queue.retain(|q| !is(q));
                        d.current = Some(n.clone()); d.load = load; d.before = before; d.before_inv = before_inv; d.picked = Some(Instant::now()); d.progress = d.picked; d.pick_dist = None;
                        d.was_open = true; d.closed_at = None; d.f_pick = w.frames; d.f_req = None; d.f_open = Some(w.frames); d.f_confirm = None; d.q_pick = None;
                        d.req = None; d.pick_id += 1; d.trace = vec![(0, w.main_if)]; d.msg_pick = w.msg_seq.saturating_sub(1);
                        *ctl = DeskCtl { seen: Some(Instant::now()), ..Default::default() };
                        s.event(format!("desk {}: the open window is with {n}, not {was:?}; following the window", sp.name));
                        active = Some(sp);
                    }
                    _ => {
                        let st: Vec<String> = specs.iter().map(|sp| s.desks.get(sp.name).map_or(format!("{}: none", sp.name), |d| format!("{}: cur {:?} queued {} benched {} load {} asked {:?} pick_id {} mismatch {}f", sp.name, d.current, d.queue.iter().any(|n| is(n)), d.benched.keys().any(|n| is(n)), load_for(&s, sp, &who).is_some(), d.asked.iter().find(|(k, _)| is(k)).map(|(_, (t, p))| (t.elapsed().as_millis() as u64, *p)), d.pick_id, w.frames.saturating_sub(ctl.mismatch_since.unwrap_or(w.frames))))).collect();
                        s.event(format!("desk: a trade window with {who} no line of ours holds; closing it (owner {owner}; {})", st.join(" | ")));
                        drop(s); out.close_modal(); return false;
                    }
                }
            }
        }
    }
    // (never pick in the gap between the two trade screens: main_if is None there for a frame, mid-trade)
    let gap = ctl.seen.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
    if active.is_none() && !in_trade(w) && !gap {
        'pick: for spec in specs {
            loop {
                let Some(n) = state(&mut s, spec).queue.pop_front() else { break };
                if state(&mut s, spec).benched.get(&n).is_some_and(|t| t.elapsed() < Duration::from_secs(60)) { continue; }
                if !s.live.get(&n).is_some_and(|l| near(l, spec)) { continue; } // walked off: it requeues when back
                if s.live.get(&n).is_some_and(|l| left_the_desk(spec, l)) { continue; } // its exec is elsewhere (bank, travel): it requeues itself
                let Some(mut load) = load_for(&s, spec, &n) else { continue };
                // a giver is picked only if its live inventory holds the load (coin_in thieves were picked empty-handed after a trade, a death or a stale queue entry, 2026-11-22)
                if spec.flow == Flow::ToOwner && !s.live.get(&n).is_some_and(|l| d_holds(l, &load)) { continue; }
                // ...and not one about to die: coin_in thieves are hit by the men they pickpocket, and a death mid-window closes it (Ike Thatch, Pia Wright at hp 0-2, 2026-11-22); it re-queues itself via partner_tick once it has healed
                if spec.flow == Flow::ToOwner && s.live.get(&n).is_some_and(|l| l.hp.1 > 0 && l.hp.0 <= 2) { continue; }
                // what the owner gives can't exceed what it really holds: load_for sizes from Live, which can trail
                // World (a stale bigger count made offer() give everything, the delta never reached the load, and a
                // completed trade counted as failed: rsarmy-3f's review, 2026-11-17)
                if spec.flow == Flow::ToPartner {
                    for (o, c) in load.iter_mut() { if *c > 0 { *c = (*c).min(w.inv.count(*o)); } }
                    if load.iter().any(|(o, c)| *c == 0 && w.inv.count(*o) == 0) { continue; }
                }
                let pick_dist = s.live.get(&n).and_then(|l| l.pos).map(|(x, z, _)| w.dist(x, z));
                let q_pick = state(&mut s, spec).queue.len();
                let before = counts(w, &load);
                let before_inv = inv_totals(w);
                let d = state(&mut s, spec);
                d.current = Some(n); d.load = load; d.before = before; d.before_inv = before_inv; d.picked = Some(Instant::now()); d.progress = d.picked; d.pick_dist = pick_dist;
                d.was_open = false; d.closed_at = None; d.f_pick = w.frames; d.f_req = None; d.f_open = None; d.f_confirm = None; d.q_pick = Some(q_pick);
                // a request heard before this pick is not this turn's (answering it would be a second op)
                d.req = None; d.pick_id += 1; d.trace = vec![(0, w.main_if)]; d.msg_pick = w.msg_seq;
                *ctl = DeskCtl::default();
                active = Some(*spec);
                break 'pick;
            }
        }
    }
    let Some(spec) = active else { return false };
    let holds = { let cur = state(&mut s, spec).current.clone().unwrap_or_default(); let ld = s.desks[spec.name].load.clone(); s.live.get(&cur).is_some_and(|l| d_holds(l, &ld)) };
    let d = state(&mut s, spec);
    let partner = d.current.clone().unwrap_or_default();
    let open = in_trade(w);
    // success: the load moved
    let now_c = counts(w, &d.load);
    let any = is_any(&d.load);
    let gained = if any { rose(&d.before_inv, &inv_totals(w)) } else { vec![] };
    let moved: u32 = if any { gained.iter().map(|(_, n)| *n).sum() } else { d.load.iter().zip(now_c.iter().zip(&d.before)).map(|((_, _), (n, b))| n.abs_diff(*b)).sum() };
    // done = the load moved AND the server said "Accepted trade." since the pick: a declined trade's window closes a
    // tick before the offered items come back, and the delta alone read that gap as a success (2026-11-17: a buyer
    // "paid" 8 times, and the returned coins then booked as a deposit on the next pick)
    let accepted = w.msg_since(d.msg_pick, "Accepted trade");
    let done = !open && accepted && if any { moved > 0 } else { true } && d.load.iter().zip(now_c.iter().zip(&d.before)).all(|((_, want), (n, b))| any || match spec.flow {
        Flow::ToOwner => if *want == 0 { n > b } else { *n >= b + want },
        Flow::ToPartner => if *want == 0 { *n == 0 && *b > 0 } else { n + want <= *b },
    });
    if done {
        let f = w.frames;
        let step = |x: Option<u64>, from: u64| x.map(|v| format!("{}t", v.saturating_sub(from))).unwrap_or_else(|| "-".into());
        let trace: Vec<String> = d.trace.iter().map(|(f, m)| format!("{f}:{}", m.map(|m| m.to_string()).unwrap_or_else(|| "-".into()))).collect();
        let line = format!("RATE desk {} {owner} ↔ {partner}: {moved} items · answer {} · open {} · confirm {} · done {} · trade {}t [{}]",
            spec.name, step(d.f_req, d.f_pick), step(d.f_open, d.f_req.unwrap_or(d.f_pick)), step(d.f_confirm, d.f_open.unwrap_or(d.f_pick)),
            step(Some(f), d.f_confirm.unwrap_or(d.f_pick)), f.saturating_sub(d.f_pick), trace.join(" "));
        append_trade(&trade_record(spec.name, owner, &partner, "ok", moved as u64, (d.f_pick, d.f_req, d.f_open, d.f_confirm), f, d.q_pick, ""));
        d.done += 1; d.moved += moved as u64; d.fails_row = 0; d.partner_fails.remove(&partner);
        // BACKLOG 56: the bar chain's per-hop counters (barflow.rs), by bar type
        if matches!(spec.name, "bar_note" | "bar_anvil" | "bar_out") {
            let per: Vec<(u16, u32)> = if any { gained.clone() } else { d.load.iter().zip(now_c.iter().zip(&d.before)).map(|((o, _), (n, b))| (*o, n.abs_diff(*b))).collect() };
            for (o, n) in per { if let Some(b) = crate::fleet::bar_type(o) { crate::barflow::desk_done(spec.name, b, n as u64, f.saturating_sub(d.f_pick)); } }
        }
        d.rates.push_back((partner.clone(), moved, f.saturating_sub(d.f_pick))); if d.rates.len() > 100 { d.rates.pop_front(); }
        if any {
            let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|x| x.as_secs()).unwrap_or(0);
            d.delivered.push_back(Delivered { partner: partner.clone(), items: gained, ticks: f.saturating_sub(d.f_pick), at });
        }
        d.current = None; d.load.clear();
        *ctl = DeskCtl::default();
        s.event(line);
        return false;
    }
    // a window with this partner closed without the load: give the inventory 2 s to catch up, then it failed
    if d.was_open && !open { d.closed_at = Some(Instant::now()); }
    d.was_open = open;
    if let Some(t) = d.closed_at {
        if open { d.closed_at = None; }
        else if t.elapsed() > Duration::from_secs(2) {
            let (asked_ago, req_now, ppos) = {
                let dd = &s.desks[spec.name];
                (dd.asked.iter().find(|(k, _)| k.eq_ignore_ascii_case(&partner)).map(|(_, (t, _))| t.elapsed().as_millis()),
                 dd.req.as_ref().map(|(who, at, _)| format!("{who} {} ms ago", at.elapsed().as_millis())),
                 s.live.get(&partner).map(|l| format!("{:?} online {} hp {:?}", l.pos, l.online, l.hp)))
            };
            // (instrument 2026-12-09: who closed a 1-frame window? partner pos, how long ago it asked, the last request heard)
            let d = state(&mut s, spec);
            d.closed_at = None; d.fails_row += 1;
            let pf = { let e = d.partner_fails.entry(partner.clone()).or_insert(0); *e += 1; *e };
            let desk_fails = d.fails_row;
            let why = format!("owner held {:?} at the pick, {:?} now; last window {}; trace [{}]; at frame {} (pick {}); partner asked {:?} ms ago, partner {:?}, last req heard {:?}", d.before, now_c, d.peek,
                d.trace.iter().map(|(f, m)| format!("{f}:{}", m.map(|m| m.to_string()).unwrap_or_else(|| "-".into()))).collect::<Vec<_>>().join(" "), w.frames, d.f_pick, asked_ago, ppos, req_now);
            append_trade(&trade_record(spec.name, owner, &partner, "declined", 0, (d.f_pick, d.f_req, d.f_open, d.f_confirm), w.frames, d.q_pick, &format!("trade with {partner} closed without the load ({pf} in a row; {why})")));
            d.current = None;
            if pf >= 3 { d.partner_fails.remove(&partner); d.benched.insert(partner.clone(), Instant::now()); d.queue.retain(|n| n != &partner); }
            else if spec.flow != Flow::ToOwner || holds { d.queue.push_back(partner.clone()); }
            if desk_fails >= 5 { d.fails_row = 0; d.queue.clear(); }
            let pstate = s.live.get(&partner).map(|l| l.state.clone()).unwrap_or_default();
            s.event(format!("desk {}: trade with {partner} closed without the load ({pf} in a row{}{}; holds {holds}; {why}; partner '{pstate}')", spec.name,
                if pf >= 3 { "; benched 60 s" } else { "" }, if desk_fails >= 5 { "; 5 desk-wide: desk reset" } else { "" }));
            *ctl = DeskCtl::default();
            return false;
        }
    }
    if open { d.progress = Some(Instant::now()); }
    // no progress: requeue per the desk's rule
    // (a far partner walks first: picked 23-28 tiles out it first asked 11 s in and the 12 s ran out at its first ask, 27 timeouts to
    // 33 hand-ins in 30 min at coin_in, 2026-12-13. The walk gets its own time: 450 ms a tile beyond the asking range)
    let walk = Duration::from_millis(450 * d.pick_dist.map_or(0, |x| (x - 4).clamp(0, 40)) as u64);
    if d.progress.is_some_and(|t| t.elapsed() > spec.timeout + walk) {
        let holding = s.live.get(&partner).is_some_and(|l| d_holds(l, &s.desks[spec.name].load));
        let back = match spec.requeue { Requeue::Always => true, Requeue::IfHolding => holding, Requeue::Never => false };
        let d = state(&mut s, spec);
        append_trade(&trade_record(spec.name, owner, &partner, "timeout", 0, (d.f_pick, d.f_req, d.f_open, d.f_confirm), w.frames, d.q_pick, &format!("{partner} timed out ({} s)", spec.timeout.as_secs())));
        let (pick_id, pick_ago, asked) = (d.pick_id, d.picked.map(|t| t.elapsed().as_secs_f32()), d.asked.get(&partner).map(|(t, p)| (t.elapsed().as_millis(), *p)));
        let (first_ask, pick_dist) = (d.first_ask.get(&partner).copied(), d.pick_dist);
        // the owner's side: the request it heard (who, ms ago, frame; None = none since the pick), its last answer, an open chat, the giver's pid
        let (heard, my_pid) = (d.req.as_ref().map(|(n, t, f)| (n.clone(), t.elapsed().as_millis(), *f)), s.live.get(&partner).and_then(|l| l.pid));
        let d = state(&mut s, spec);
        d.current = None;
        let benched = d.note_timeout(&partner);
        if back && !benched { d.queue.push_back(partner.clone()); }
        // (the partner's side, whatever the flow: a ToPartner turn that never opens was invisible, Oli Forger 2026-12-13)
        let pnote = s.live.get(&partner).map(|l| format!("state '{}', pos {:?}, main_if {:?}, online {}, pid {:?}, msgs {:?}", l.state, l.pos, l.main_if, l.online, l.pid, l.last_msgs.iter().rev().take(2).collect::<Vec<_>>())).unwrap_or_else(|| "no live".into());
        s.event(format!("desk {}: {partner} timed out ({} s){}{}; asked {:?} (ms ago, pick), owner heard {:?}, owner window open {open}, chat {:?}, partner {pnote}", spec.name, spec.timeout.as_secs(),
            if back && !benched { "; back in line" } else { "" }, if benched { format!("; {TIMEOUT_BENCH_AFTER} timeouts in a row: benched {} s", 60 + TIMEOUT_BENCH_EXTRA.as_secs()) } else { String::new() },
            asked, heard, w.chat));
        // the giver's side (BACKLOG 37, 2026-12-12): what its exec held (Live.state is the exec label, or "at the desk" once its desk code ran), how far
        // it was, whether it asked this pick (asked: ms ago, pick id), hp, interface, last messages. At most one line per 3 s.
        if spec.flow == Flow::ToOwner && GIVER_NOTE.load(std::sync::atomic::Ordering::Relaxed) + 5 <= w.frames {
            GIVER_NOTE.store(w.frames, std::sync::atomic::Ordering::Relaxed);
            let g = s.live.get(&partner).map(|l| format!("state '{}' for {} s, pos {:?} ({} tiles from the owner), hp {:?}, main_if {:?}, online {}, msgs {:?}", l.state,
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|x| x.as_secs()).unwrap_or(0).saturating_sub(l.since), l.pos,
                l.pos.map(|(x, z, _)| w.dist(x, z).to_string()).unwrap_or_else(|| "?".into()), l.hp, l.main_if, l.online, l.last_msgs.iter().rev().take(2).collect::<Vec<_>>())).unwrap_or_else(|| "no live".into());
            s.event(format!("desk {}: GIVER {partner} at the timeout: picked {:?} s ago (pick {pick_id}), giver {pick_dist:?} tiles out at the pick, first ask {first_ask:?} (s after the pick, pick), last ask {:?} (ms ago, pick), owner window open {open}, owner heard {heard:?} (frame {}), answered {:?} ms ago, chat {:?}, gap {gap}, giver pid {my_pid:?}; {g}", spec.name, pick_ago, asked, w.frames, ctl.answered.map(|a| a.elapsed().as_millis()), w.chat));
        }
        drop(s);
        if open { out.close_modal(); }
        *ctl = DeskCtl::default();
        return false;
    }
    // the partner left (offline, walked off) and no window: next. Never in the gap between the two trade screens
    // (main_if is None for a frame there): ending the turn there left a trade at its confirm screen that no turn
    // owned, and it sat 20 s until a watchdog closed it (2026-11-17, the coin desks)
    let in_gap = ctl.seen.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
    // (a pantry partner picked while its exec was still the desk code, then sent off by its plan - bank, the range at 2616,3396 - ends the
    // turn at once, not after the 20 s timeout: 6 timeouts per 30 min at pantry_out, 2026-12-16. It requeues itself when its desk code runs again.)
    if !open && !in_gap && !s.live.get(&partner).is_some_and(|l| near(l, spec) && !left_the_desk(spec, l)) {
        // (silent until 2026-11-23: the turn ended with no event, and the partner's late ask then opened a window nobody held: Una Wright at qm_iron)
        let lv = s.live.get(&partner).map(|l| format!("pos {:?} state '{}' online {}", l.pos, l.state, l.online)).unwrap_or_else(|| "no live".into());
        let ago = s.desks.get(spec.name).and_then(|d| d.asked.iter().find(|(k, _)| k.eq_ignore_ascii_case(&partner)).map(|(_, (t, p))| format!("asked {} ms ago pick {p}", t.elapsed().as_millis()))).unwrap_or_default();
        let pick_id = s.desks.get(spec.name).map_or(0, |d| d.pick_id);
        s.event(format!("desk {}: {partner} left the desk, turn over ({lv}; {ago}; pick_id {pick_id})", spec.name));
        { let d = state(&mut s, spec); append_trade(&trade_record(spec.name, owner, &partner, "partner_gone", 0, (d.f_pick, d.f_req, d.f_open, d.f_confirm), w.frames, d.q_pick, &format!("{partner} left the desk, turn over ({lv})"))); d.current = None; }
        return false;
    }
    let pid = s.live.get(&partner).and_then(|l| l.pid);
    let d = state(&mut s, spec);
    let req = d.req.clone().filter(|(_, at, _)| d.picked.is_some_and(|p| *at >= p));
    let load = d.load.clone();
    if open && d.f_open.is_none() { d.f_open = Some(w.frames); }
    if open { d.peek = format!("mine {:?} other {:?} inv {:?} msgs {:?}", w.trade_mine.slots, w.trade_other.slots, w.inv.slots.iter().flatten().count(), w.recent.iter().rev().take(6).map(|(_, m)| m.clone()).collect::<Vec<_>>()); }
    if d.trace.last().is_none_or(|(_, m)| *m != w.main_if) && d.trace.len() < 12 { let f = w.frames.saturating_sub(d.f_pick); d.trace.push((f, w.main_if)); }
    if w.main_if == Some(IF_TRADECONFIRM) && d.f_confirm.is_none() { d.f_confirm = Some(w.frames); }
    drop(s);
    if open { ctl.seen = Some(Instant::now()); }
    window_note(owner, "owner", spec, &load, w, sh, ctl);
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            let ready = match spec.flow {
                // ours all offered (the partner gives nothing back)
                Flow::ToPartner => load.iter().map(|(o, n)| offer(w, out, ctl, *o, *n)).collect::<Vec<_>>().iter().all(|b| *b) && w.trade_other.used() == 0,
                // theirs all offered, and nothing of ours in the window
                Flow::ToOwner => other_has(w, &load) && w.trade_mine.used() == 0,
            };
            // (any offer change resets both accepts: re-accept every 3 s while the window is up)
            if ready && ctl.acc_main.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) { out.if_button(COM_TRADEMAIN_ACCEPT); ctl.acc_main = Some(Instant::now()); }
        }
        Some(IF_TRADECONFIRM) => { if ctl.acc_conf.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) { out.if_button(COM_TRADECONFIRM_ACCEPT); ctl.acc_conf = Some(Instant::now()); } }
        _ => {
            ctl.acc_main = None; ctl.acc_conf = None; ctl.offered = None; ctl.x = None;
            let gap = ctl.seen.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
            if let (Some((who, at, f)), Some(pid)) = (req, pid) {
                if who.eq_ignore_ascii_case(&partner) && at.elapsed() < Duration::from_secs(4) && ctl.answered.is_none_or(|a| a.elapsed() >= ANSWER_EVERY) && w.chat.is_none() && !gap {
                    // (once per ANSWER_EVERY, not once per `at`: fleet::think keeps every ":tradereq:" in w.messages and re-hears it each think,
                    // so `at` was fresh every frame and the owner re-opped the partner 2-5 times: the 2nd op closed the window the 1st had
                    // opened, a 1-frame window on 160 of 168 desk failures, qm_iron/qm_in/pantry_in/loot_giants, 2026-12-09)
                    out.op_player_trade(pid); ctl.answered = Some(Instant::now());
                    let mut s = sh.lock(); let d = state(&mut s, spec); if d.f_req.is_none() { d.f_req = Some(f); }
                }
            }
        }
    }
    true
}

/// diagnostics (2026-12-10): a desk window still open 8 s in, once per window: which desk and side thinks it owns it, what each
/// side offers, and the load it waits for (loot_giants windows sat open to the 20 s watchdog with the offer in and no accept)
static WIN_NOTE: LazyLock<Mutex<HashMap<String, (Instant, bool)>>> = LazyLock::new(Default::default);
fn window_note(name: &str, role: &str, spec: &DeskSpec, load: &Load, w: &World, sh: &Arc<Mutex<Shared>>, ctl: &DeskCtl) {
    if !in_trade(w) { WIN_NOTE.lock().remove(name); return; }
    let due = { let mut m = WIN_NOTE.lock(); let e = m.entry(name.to_string()).or_insert((Instant::now(), false));
        let due = !e.1 && e.0.elapsed() > Duration::from_secs(8); if due { e.1 = true; } due };
    if !due { return; }
    let cur = sh.lock().desks.get(spec.name).map(|d| format!("current {:?} queue {:?}", d.current, d.queue));
    sh.lock().event(format!("{name}: WINDOW 8 s as {role} of desk {} with {:?}: main_if {:?}, load {load:?}, other_has {}, mine {:?}, other {:?}, inv {:?}, ctl x {:?} offered {:?} ms acc_main {:?} ms, {cur:?}",
        spec.name, window_partner(w), w.main_if, other_has(w, load), items_of(&w.trade_mine), items_of(&w.trade_other), items_of(&w.inv),
        ctl.x, ctl.offered.map(|t| t.elapsed().as_millis()), ctl.acc_main.map(|t| t.elapsed().as_millis())));
}
fn items_of(i: &rs_proto::inv::Inv) -> Vec<(u16, u32)> { i.slots.iter().flatten().copied().collect() }

fn d_holds(l: &Live, load: &Load) -> bool { is_any(load) || load.iter().any(|(o, _)| l.inv.iter().any(|(x, n)| x == o && *n > 0)) }

/// A partner's think at the desk spot: join the line, and on its turn ask once, then give (`Flow::ToOwner`: offer the
/// load) or take (`Flow::ToPartner`: accept once the owner's offer shows the load) and confirm.
/// `owner` is the desk's owner (resolved by the caller). Returns whether we're in line.
pub fn partner_tick(name: &str, owner: &str, spec: &DeskSpec, load: &Load, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) -> bool {
    let agreed: Load;
    let (owner_pid, pick, owner_at) = {
        let mut s = sh.lock();
        let d = state(&mut s, spec);
        // (a giver that just finished its trade holds none of the load: re-queueing it at once got it picked again with
        // nothing to offer, and the empty window sat until the 20 s watchdog: Pia Wright, Juno Brewer at coin_in, 2026-11-22)
        let has_load = spec.flow != Flow::ToOwner || load.iter().any(|(o, _)| w.inv.count(*o) > 0);
        if d.current.as_deref() != Some(name) && !d.queue.iter().any(|n| n == name) && !in_trade(w) && has_load { d.queue.push_back(name.to_string()); }
        if d.current.as_deref() != Some(name) {
            ctl.turn = None; ctl.walk_ref = None;
            // an open confirm screen with the owner that no turn of ours owns (the desk lost the turn mid-window and followed it:
            // still reachable after the legacy desk went): accept it, or it sits 20 s to the watchdog (Tia Glazer at qm_iron, 13 incidents, 2026-11-22)
            if spec.flow == Flow::ToPartner && w.main_if == Some(IF_TRADECONFIRM) && window_partner(w).is_some_and(|p| p.eq_ignore_ascii_case(owner))
                && ctl.acc_conf.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) { out.if_button(COM_TRADECONFIRM_ACCEPT); ctl.acc_conf = Some(Instant::now()); }
            return true;
        }
        let pick = d.pick_id;
        agreed = d.load.clone();
        (s.live.get(owner).and_then(|l| l.pid), pick, s.live.get(owner).and_then(|l| l.pos))
    };
    // an empty load = whatever the owner agreed at the pick (the owner sizes it from its own stock: the cook's food desk)
    let load = if load.is_empty() && spec.flow == Flow::ToPartner { &agreed } else { load };
    // our turn but far from the owner: walk over first (a request from behind the Lumbridge castle wall never reached
    // the Treasurer and timed out every turn, 2026-11-17)
    if let Some((ox, oz, _)) = owner_at {
        if !in_trade(w) && w.dist(ox, oz) > 4 {
            if let Some((px, pz, _)) = w.pos() {
                if walk_stuck(&mut ctl.walk_ref, Instant::now(), (px, pz), w.dist(ox, oz)) {
                    ctl.travel = Some((ox, oz));
                    sh.lock().event(format!("{name}: desk {}: walk to the owner stuck at ({px},{pz}), {} tiles from {owner}; travelling", spec.name, w.dist(ox, oz)));
                }
            }
            if ctl.walked.is_none_or(|t| t.elapsed() > Duration::from_millis(1800)) { out.move_click(ox, oz, true); ctl.walked = Some(Instant::now()); }
            return true;
        }
    }
    let Some(pid) = owner_pid else { return true };
    // our turn (a new pick, even if we never saw the last one end): ask right away
    if ctl.turn != Some(pick) { *ctl = DeskCtl { turn: Some(pick), seen: ctl.seen, req_seq: w.msg_seq.saturating_sub(3), ..Default::default() }; }
    if in_trade(w) { ctl.seen = Some(Instant::now()); }
    window_note(name, "partner", spec, load, w, sh, ctl);
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            let ready = match spec.flow {
                Flow::ToOwner => load.iter().map(|(o, n)| offer(w, out, ctl, *o, *n)).collect::<Vec<_>>().iter().all(|b| *b),
                Flow::ToPartner => other_has(w, load) && w.trade_mine.used() == 0,
            };
            if ready && ctl.acc_main.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) { out.if_button(COM_TRADEMAIN_ACCEPT); ctl.acc_main = Some(Instant::now()); }
        }
        Some(IF_TRADECONFIRM) => { if ctl.acc_conf.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) { out.if_button(COM_TRADECONFIRM_ACCEPT); ctl.acc_conf = Some(Instant::now()); } }
        _ => {
            ctl.acc_main = None; ctl.acc_conf = None; ctl.offered = None; ctl.x = None;
            let gap = ctl.seen.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
            let busy = w.msg_since(ctl.req_seq, "is busy at the moment");
            let due = match ctl.requested { None => true, Some(t) => t.elapsed() > if busy { Duration::from_millis(1200) } else { Duration::from_secs(4) } };
            if due && !gap && w.chat.is_none() {
                out.op_player_trade(pid); ctl.requested = Some(Instant::now()); ctl.req_seq = w.msg_seq;
                let mut s = sh.lock(); let d = state(&mut s, spec); d.asked.insert(name.to_string(), (Instant::now(), pick));
                let el = d.picked.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
                let e = d.first_ask.entry(name.to_string()).or_insert((el, pick)); if e.1 != pick { *e = (el, pick); }
            }
        }
    }
    true
}

/// where finished desk trades are appended, one JSON line each (`RSARMY_DESK_TRADES`)
fn trades_path() -> String { std::env::var("RSARMY_DESK_TRADES").unwrap_or_else(|_| ".tui/desk-trades.jsonl".into()) }
fn append_trade(v: &serde_json::Value) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(trades_path()) { let _ = writeln!(f, "{v}"); }
}
/// one record per finished attempt; `fr` = owner frames (f_pick, f_req, f_open, f_confirm), `now` the frame it ended.
/// Phase ticks match the RATE line; a phase that never happened is null (`done` only on "ok").
fn trade_record(desk: &str, operator: &str, partner: &str, outcome: &str, items: u64, fr: (u64, Option<u64>, Option<u64>, Option<u64>), now: u64, queue: Option<usize>, reason: &str) -> serde_json::Value {
    let (pick, req, open, conf) = fr;
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|x| x.as_secs_f64()).unwrap_or(0.0);
    let d = |x: Option<u64>, from: u64| x.map(|v| v.saturating_sub(from));
    let done = if outcome == "ok" { Some(now.saturating_sub(conf.unwrap_or(pick))) } else { None };
    serde_json::json!({"t": t, "desk": desk, "operator": operator, "partner": partner, "outcome": outcome, "items": items,
        "ticks": {"answer": d(req, pick), "open": d(open, req.unwrap_or(pick)), "confirm": d(conf, open.unwrap_or(pick)), "done": done, "total": now.saturating_sub(pick)},
        "queue": queue, "reason": reason})
}

/// status JSON for one desk (fleet status → the TUI and scripts/q)
pub fn status(s: &Shared, spec: &DeskSpec) -> serde_json::Value {
    match s.desks.get(spec.name) {
        Some(d) => {
            let avg = if d.rates.is_empty() { 0 } else { d.rates.iter().map(|r| r.2).sum::<u64>() / d.rates.len() as u64 };
            serde_json::json!({ "current": d.current, "queue": d.queue.len(), "done": d.done, "moved": d.moved, "fails_row": d.fails_row,
                "benched": d.benched.iter().filter(|(_, t)| t.elapsed() < Duration::from_secs(60)).map(|(n, _)| n.clone()).collect::<Vec<_>>(), "avg_ticks": avg })
        }
        None => serde_json::json!({}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_stuck_detects_no_progress() {
        let t0 = Instant::now();
        let mut r = None;
        assert!(!walk_stuck(&mut r, t0, (3240, 3215), 6));
        assert!(!walk_stuck(&mut r, t0 + Duration::from_secs(3), (3240, 3215), 6));
        assert!(walk_stuck(&mut r, t0 + Duration::from_secs(6), (3240, 3216), 6)); // 1 tile of jitter, no closer
        assert!(!walk_stuck(&mut r, t0 + Duration::from_secs(7), (3240, 3215), 6)); // re-armed
        // progress (closer, or moved on) restarts the clock
        let mut r = None;
        assert!(!walk_stuck(&mut r, t0, (3240, 3215), 20));
        assert!(!walk_stuck(&mut r, t0 + Duration::from_secs(5), (3240, 3213), 18));
        assert!(!walk_stuck(&mut r, t0 + Duration::from_secs(10), (3240, 3213), 18));
        assert!(walk_stuck(&mut r, t0 + Duration::from_secs(11), (3240, 3213), 18));
    }
    #[test]
    fn trade_record_schema() {
        let ok = trade_record("d", "Own", "Par", "ok", 5, (100, Some(102), Some(104), Some(106)), 108, Some(3), "");
        assert_eq!(ok["outcome"], "ok"); assert_eq!(ok["items"], 5); assert_eq!(ok["queue"], 3); assert_eq!(ok["reason"], "");
        assert_eq!(ok["ticks"], serde_json::json!({"answer": 2, "open": 2, "confirm": 2, "done": 2, "total": 8}));
        let bad = trade_record("d", "Own", "Par", "timeout", 0, (100, None, None, None), 120, None, "timed out");
        assert_eq!(bad["ticks"], serde_json::json!({"answer": null, "open": null, "confirm": null, "done": null, "total": 20}));
        assert!(bad["queue"].is_null() && bad["t"].as_f64().unwrap() > 0.0);
    }
    /// a partner that times out TIMEOUT_BENCH_AFTER turns in a row is benched on that desk and leaves its line; the others stay
    #[test]
    fn timeouts_in_a_row_bench_the_partner() {
        let mut d = DeskState::default();
        d.queue.push_back("Oli".into()); d.queue.push_back("Ned".into());
        assert!(!d.note_timeout("Oli")); assert!(!d.note_timeout("Oli"));
        assert!(!d.note_timeout("Ned"));
        assert!(d.note_timeout("Oli"));
        assert!(d.benched.get("Oli").is_some_and(|t| t.elapsed() < Duration::from_secs(60)));
        assert!(!d.queue.iter().any(|n| n == "Oli") && d.queue.iter().any(|n| n == "Ned"));
        assert!(!d.benched.contains_key("Ned"));
        // a completed trade clears the count (desk.rs's success path removes it): two more timeouts don't bench
        d.partner_fails.remove("Ned");
        assert!(!d.note_timeout("Ned")); assert!(!d.note_timeout("Ned"));
    }
    fn spec(flow: Flow) -> DeskSpec { DeskSpec { level: 0, name: "test", flow, at: (3200, 3200), radius: 6, timeout: Duration::from_secs(12), requeue: Requeue::Always } }
    fn shared(partner_at: (i32, i32)) -> Arc<Mutex<Shared>> {
        let mut s = Shared::default();
        s.live.insert("P".into(), Live { online: true, pos: Some((partner_at.0, partner_at.1, 0)), pid: Some(7), ..Default::default() });
        Arc::new(Mutex::new(s))
    }
    fn owner_world(n: u32) -> World { let mut w = World::default(); w.me.pos = Some((3200, 3200, 0)); w.inv.slots = vec![Some((441, n))]; w }
    /// the owner after the server's "Accepted trade." (the only proof a trade completed)
    fn accepted(n: u32) -> World { let mut w = owner_world(n); w.msg_seq = 1; w.recent.push_back((1, "Accepted trade.".into())); w }
    fn give300(_: &Shared, _: &DeskSpec, _: &str) -> Option<Load> { Some(vec![(441, 300)]) }

    /// the owner picks a queued partner standing at the desk, and the trade is done only when the load left it
    #[test]
    fn to_partner_done_on_delta() {
        let (sp, sh) = (spec(Flow::ToPartner), shared((3201, 3200)));
        sh.lock().desks.entry("test").or_default().queue.push_back("P".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        assert!(owner_tick("Q", &[&sp], &owner_world(500), &mut out, &sh, &mut ctl, &give300));
        assert_eq!(current(&sh, &sp).as_deref(), Some("P"));
        // the window closed but nothing moved: not done (a failure once 2 s pass)
        assert!(owner_tick("Q", &[&sp], &owner_world(500), &mut out, &sh, &mut ctl, &give300));
        // 300 notes gone but no "Accepted trade." (a declined trade's items come back a tick late): not done
        assert!(owner_tick("Q", &[&sp], &owner_world(200), &mut out, &sh, &mut ctl, &give300));
        // 300 notes left us and the server accepted the trade: done
        assert!(!owner_tick("Q", &[&sp], &accepted(200), &mut out, &sh, &mut ctl, &give300));
        let s = sh.lock(); let d = &s.desks["test"];
        assert!(d.current.is_none()); assert_eq!((d.done, d.moved), (1, 300));
    }

    /// review #1: the load asks for more than the owner holds (Live was stale): clamped at the pick, and moving
    /// everything it really held completes the trade
    #[test]
    fn load_clamped_to_holdings() {
        let (sp, sh) = (spec(Flow::ToPartner), shared((3201, 3200)));
        sh.lock().desks.entry("test").or_default().queue.push_back("P".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        assert!(owner_tick("Q", &[&sp], &owner_world(200), &mut out, &sh, &mut ctl, &give300));
        assert_eq!(sh.lock().desks["test"].load, vec![(441, 200)]);
        assert!(!owner_tick("Q", &[&sp], &accepted(0), &mut out, &sh, &mut ctl, &give300));
        assert_eq!(sh.lock().desks["test"].done, 1);
    }

    /// review #2: a request heard before the pick is not answered (it would be a second op)
    #[test]
    fn stale_request_not_answered() {
        let (sp, sh) = (spec(Flow::ToPartner), shared((3201, 3200)));
        heard_request(&sh, &[&sp], "P", 0);
        sh.lock().desks.entry("test").or_default().queue.push_back("P".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        assert!(owner_tick("Q", &[&sp], &owner_world(500), &mut out, &sh, &mut ctl, &give300));
        assert!(out.buf.is_empty(), "answered a request from before the pick");
        // a fresh request after the pick is answered once
        heard_request(&sh, &[&sp], "P", 1);
        assert!(owner_tick("Q", &[&sp], &owner_world(500), &mut out, &sh, &mut ctl, &give300));
        assert!(!out.buf.is_empty());
    }

    /// a request re-heard every think (fleet::think retains ":tradereq:") is answered once, not once per frame
    #[test]
    fn reheard_request_answered_once() {
        let (sp, sh) = (spec(Flow::ToPartner), shared((3201, 3200)));
        sh.lock().desks.entry("test").or_default().queue.push_back("P".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        assert!(owner_tick("Q", &[&sp], &owner_world(500), &mut out, &sh, &mut ctl, &give300));
        heard_request(&sh, &[&sp], "P", 1);
        assert!(owner_tick("Q", &[&sp], &owner_world(500), &mut out, &sh, &mut ctl, &give300));
        let n = out.buf.len(); assert!(n > 0);
        for f in 2..6 { heard_request(&sh, &[&sp], "P", f); assert!(owner_tick("Q", &[&sp], &owner_world(500), &mut out, &sh, &mut ctl, &give300)); }
        assert_eq!(out.buf.len(), n, "re-answered a request heard again");
    }

    /// a partner away from the desk is not picked
    #[test]
    fn partner_away_not_picked() {
        let (sp, sh) = (spec(Flow::ToPartner), shared((3300, 3300)));
        sh.lock().desks.entry("test").or_default().queue.push_back("P".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        assert!(!owner_tick("Q", &[&sp], &owner_world(500), &mut out, &sh, &mut ctl, &give300));
        assert!(current(&sh, &sp).is_none());
    }

    /// a ToPartner partner whose turn ended while the confirm screen was up still accepts it
    #[test]
    fn partner_accepts_unowned_confirm() {
        let (sp, sh) = (spec(Flow::ToPartner), shared((3201, 3200)));
        let mut w = World::default(); w.me.pos = Some((3200, 3200, 0));
        w.main_if = Some(IF_TRADECONFIRM); w.texts.insert(COM_TRADE_OTHERPLAYER, "Trading With: Q".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        assert!(partner_tick("P", "Q", &sp, &vec![(441, 0)], &w, &mut out, &sh, &mut ctl));
        assert!(!out.buf.is_empty(), "did not accept the confirm");
    }

    /// a giver's window: partner_tick marks it seen, so the gap frame between the two trade screens (main_if None, the
    /// offered load gone from the pack) still reads as a recent window and the caller plans nothing (crafter 2's haulers
    /// walked to the bank there and closed 355 of 355 Ferry trades, 2026-11-27)
    #[test]
    fn partner_window_recent_through_the_gap() {
        let (sp, sh) = (spec(Flow::ToOwner), shared((3201, 3200)));
        sh.lock().live.insert("Q".into(), Live { online: true, pos: Some((3200, 3200, 0)), pid: Some(8), ..Default::default() });
        sh.lock().desks.entry("test").or_default().current = Some("P".into());
        let mut w = World::default(); w.me.pos = Some((3201, 3200, 0));
        w.main_if = Some(IF_TRADEMAIN); w.texts.insert(COM_TRADE_OTHERPLAYER, "Trading With: Q".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        assert!(!ctl.recent(Duration::from_secs(3)));
        partner_tick("P", "Q", &sp, &vec![(441, 23)], &w, &mut out, &sh, &mut ctl);
        w.main_if = None; // the gap frame
        assert!(ctl.recent(Duration::from_secs(3)), "the gap frame read as no window");
    }

    /// to-owner: done when the owner's count rose by the load
    #[test]
    fn to_owner_done_on_rise() {
        let (sp, sh) = (spec(Flow::ToOwner), shared((3199, 3201)));
        sh.lock().desks.entry("test").or_default().queue.push_back("P".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        sh.lock().live.get_mut("P").unwrap().inv = vec![(441, 50)];
        let any = |_: &Shared, _: &DeskSpec, _: &str| -> Option<Load> { Some(vec![(441, 0)]) };
        assert!(owner_tick("Q", &[&sp], &owner_world(10), &mut out, &sh, &mut ctl, &any));
        assert!(owner_tick("Q", &[&sp], &owner_world(60), &mut out, &sh, &mut ctl, &any), "coins came back from a declined trade: not a deposit");
        assert!(!owner_tick("Q", &[&sp], &accepted(60), &mut out, &sh, &mut ctl, &any));
        assert_eq!(sh.lock().desks["test"].moved, 50);
    }

    /// the ANY load (the Architect): whatever the partner offered is the load; each kind that rose is recorded
    #[test]
    fn any_load_records_what_rose() {
        let (sp, sh) = (spec(Flow::ToOwner), shared((3199, 3201)));
        sh.lock().desks.entry("test").or_default().queue.push_back("P".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        let any = |_: &Shared, _: &DeskSpec, _: &str| -> Option<Load> { Some(vec![(ANY, 0)]) };
        assert!(owner_tick("Q", &[&sp], &owner_world(10), &mut out, &sh, &mut ctl, &any), "picked with no inventory view of the partner");
        // the stack landed but the server has not said "Accepted trade.": not done
        assert!(owner_tick("Q", &[&sp], &owner_world(5010), &mut out, &sh, &mut ctl, &any));
        let mut w = accepted(5010); w.inv.slots.push(Some((2354, 5000)));
        assert!(!owner_tick("Q", &[&sp], &w, &mut out, &sh, &mut ctl, &any));
        let mut s = sh.lock(); let d = &mut s.desks.get_mut("test").unwrap();
        let got = d.delivered.pop_front().unwrap();
        assert_eq!(got.partner, "P"); assert_eq!(d.done, 1);
        assert!(got.items.contains(&(441, 5000)) && got.items.contains(&(2354, 5000)), "{:?}", got.items);
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    /// believe the window: an open trade with a queued partner who isn't current is adopted (its turn timed out while
    /// the window was opening); the old current goes back in line
    #[test]
    fn adopts_the_window_partner() {
        let sp = DeskSpec { level: 0, name: "test", flow: Flow::ToOwner, at: (3200, 3200), radius: 6, timeout: Duration::from_secs(12), requeue: Requeue::Always };
        let mut s = Shared::default();
        for n in ["P", "V"] { s.live.insert(n.into(), Live { online: true, pos: Some((3201, 3200, 0)), pid: Some(7), ..Default::default() }); }
        let d = s.desks.entry("test").or_default(); d.current = Some("P".into()); d.queue.push_back("V".into());
        let sh = Arc::new(Mutex::new(s));
        let mut w = World::default(); w.me.pos = Some((3200, 3200, 0)); w.inv.slots = vec![Some((995, 10))];
        w.main_if = Some(IF_TRADECONFIRM); w.texts.insert(COM_TRADE_OTHERPLAYER, "Trading With: V".into());
        let (mut out, mut ctl) = (Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])), DeskCtl::default());
        let any = |_: &Shared, _: &DeskSpec, _: &str| -> Option<Load> { Some(vec![(995, 0)]) };
        // the first frame: the name may be the last trade's (the text trails the window): nothing yet
        assert!(owner_tick("Q", &[&sp], &w, &mut out, &sh, &mut ctl, &any));
        assert_eq!(sh.lock().desks["test"].current.as_deref(), Some("P"));
        // still "V" 3 frames on: believe it
        w.frames = 3;
        assert!(owner_tick("Q", &[&sp], &w, &mut out, &sh, &mut ctl, &any));
        let s = sh.lock(); let d = &s.desks["test"];
        assert_eq!(d.current.as_deref(), Some("V")); assert!(d.queue.iter().any(|n| n == "P"));
    }

    #[test]
    fn a_pantry_partner_off_the_desk_is_not_picked() {
        let mk = |name: &'static str| DeskSpec { level: 0, name, flow: Flow::ToPartner, at: (3200, 3200), radius: 6, timeout: Duration::from_secs(12), requeue: Requeue::Always };
        let live = |st: &str| Live { online: true, pos: Some((3201, 3200, 0)), state: st.into(), ..Default::default() };
        assert!(left_the_desk(&mk("pantry_out"), &live("bank at booth 2213 (2585,3419)")));
        assert!(left_the_desk(&mk("pantry_in"), &live("travel to 0,2616,3396~3")));
        assert!(!left_the_desk(&mk("pantry_out"), &live("at the desk")));
        assert!(!left_the_desk(&mk("coin_in"), &live("travel to 0,2616,3396~3")), "other desks unchanged");
    }
}
