//! The Smith funnel (user, 2026-11-26: "treat that as a tick perfect operation to sustain one smither smithing the highest gp/xp
//! ... treat it like the RC problem with the queue of workers funneling"). The xp lead (fleet.rs `xp_lead`) stands at one Varrock
//! west anvil and smiths nonstop. A queue of haulers (other anvil Smiths, `haulers`) withdraws 25 bars at the Varrock west bank,
//! lines up beside him, and swaps them for the pieces he made in one trade (swarm::desk swap mode). He never walks to the bank.
//!
//! The anvil's ceiling, from the content (smithing.rs2 `smithing_anvil`): an action is p_delay(1), the xp, p_delay(2) = 5 ticks
//! whatever the piece, for bars x xpperbar. So a platebody (5 bars) is the only piece for xp, a load is 25 bars (27 slots beside the
//! hammer, 2 short of a sixth body) = 5 bodies, and "Make 5" ends the batch without the "not enough bars" mesbox (a modal: busy).
//! Ideal cycle, tick 0 = a load lands (both confirms read):
//!
//! | tick | event |
//! |---|---|
//! | 0 | the trade completes; our anvil op batched with our confirm runs now if ours was read second (else it is dropped, harmless) |
//! | 1 | (other order) the anvil op sent on frame 0 runs: the menu opens |
//! | 2 | "Make 5" read: p_delay(1) |
//! | 4, 9, 14, 19, 24 | a body each (xp), p_delay(2) after each |
//! | 27 | the last delay clears in the player loop, after packets were read |
//! | 28 | both trade requests (sent on frame 27: ours from our xp frame + 3, the hauler's from our 5th anim + 5) read: window |
//! | 29 | both offer + accept |
//! | 30 | both accept + confirm: the next load lands |
//!
//! 30 ticks (29 in the better login order) for 5 bodies: steel 187.5k, mithril 250k xp/h; the anvil alone (no trade) is 25 ticks.
//! Everything above is measured by the RATE forge line (the lead's frames) and `fleet.forge` in the status.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::army::{in_trade, Job, Member, Shared};
use crate::desk::{DeskCtl, DeskSpec, Flow, Load, Requeue, Swap};
use crate::exec::{Action, BankOp};
use crate::fleet::{bar_cert, bar_type, BARS, HAMMER, STAT_SMITHING};
use crate::net::Out;
use crate::routes::Routes;
use crate::world::World;

/// the lead's anvil (Varrock west, the middle one) and the tile he works it from
pub const ANVIL: (u16, i32, i32) = (2783, 3188, 3424);
pub const SPOT: (i32, i32) = (3187, 3424);
/// where the haulers wait: tile 0 (west of the lead, adjacent) is the current partner's, then the next in line
pub const LINE: [(i32, i32); 3] = [(3186, 3424), (3186, 3425), (3186, 3423)];
/// a hauler's load: 5 platebodies' bars
pub const LOAD: u32 = 25;
/// a hauler with fewer of its bar (pack + bank) asks the courier at the anvils for more; the courier's runs start when the haulers
/// together hold less than LOW
pub const HAUL_BUF: u32 = 250;
pub const LOW: u32 = 400;
/// human_smithing (seq.pack), played at the start of every action
pub const ANIM_SMITHING: u16 = 898;
/// ticks an action takes at the anvil, and the cycle's ideal (above)
pub const ACTION_TICKS: u64 = 5;
pub const IDEAL: u64 = 30;
/// control `fleet.funnel` (haulers; 0 = off, the lead banks for himself as before)
pub static HAULERS: AtomicUsize = AtomicUsize::new(3);

pub fn desk() -> DeskSpec {
    // (30 s: the next hauler is picked while the lead still smiths the last load, 15 s, and keeps its turn until his window)
    DeskSpec { level: 0, name: "forge", flow: Flow::ToOwner, at: SPOT, radius: 3, timeout: Duration::from_secs(30), requeue: Requeue::IfHolding }
}

/// the haulers picked last (sticky while they stay eligible)
static PICKED: LazyLock<Mutex<Vec<String>>> = LazyLock::new(Default::default);

fn anvil_smith_online(s: &Shared, m: &Member) -> bool {
    m.job == Job::Smith && !m.retired && m.anvil == Some(true) && s.live.get(&m.name).is_some_and(|l| l.online)
}
/// the lead, when the funnel is on (control fleet.funnel > 0)
pub fn lead(s: &Shared) -> Option<String> {
    if HAULERS.load(Ordering::Relaxed) == 0 { return None; }
    crate::fleet::xp_lead(s)
}
/// The haulers: up to HAULERS online anvil Smiths other than the lead, the ones already picked first, then the lowest Smithing xp
/// (the lead's successor keeps smithing for the book). Recomputed on every call; a pick sticks while it stays eligible.
pub fn haulers(s: &Shared) -> Vec<String> {
    let n = HAULERS.load(Ordering::Relaxed);
    let Some(lead) = lead(s) else { return vec![] };
    let ok = |name: &str| name != lead && s.roster.iter().any(|m| m.name == name && anvil_smith_online(s, m));
    let mut p = PICKED.lock().unwrap();
    p.retain(|x| ok(x));
    let mut rest: Vec<(u32, &String)> = s.roster.iter().filter(|m| anvil_smith_online(s, m) && m.name != lead && !p.contains(&m.name))
        .map(|m| (s.fleet.stats.get(&m.name).map_or(0, |x| x.1[5]), &m.name)).collect();
    rest.sort();
    for (_, x) in rest { if p.len() >= n { break; } p.push(x.clone()); }
    p.truncate(n);
    p.clone()
}
pub fn is_hauler(s: &Shared, name: &str) -> bool { haulers(s).iter().any(|h| h == name) }
/// The funnel feeds the lead now: on, and some hauler holds or banks a load of a bar the lead smiths. Otherwise the lead banks for
/// himself (fleet.rs iron_plan, the slow fallback) and the haulers wait for the courier at the anvils.
pub fn feeding(s: &Shared) -> bool {
    let Some(l) = lead(s) else { return false };
    let lvl = crate::fleet::smith_level(s, &l).unwrap_or(1);
    haulers(s).iter().any(|h| load_bar(lvl, &|b| held(s, h, b)).is_some())
}
pub fn is_lead(s: &Shared, name: &str) -> bool { lead(s).as_deref() == Some(name) && feeding(s) }

/// what a hauler holds of `bar`: pack (unnoted and noted) and bank as it last saw it
pub fn held(s: &Shared, name: &str, bar: u16) -> u32 {
    let pack: u32 = s.live.get(name).map_or(0, |l| l.inv.iter().filter(|(o, _)| *o == bar || *o == bar_cert(bar)).map(|(_, n)| *n).sum());
    pack + s.fleet.bar_bank.get(name).and_then(|b| b.get(&bar)).copied().unwrap_or(0)
}
/// The bar a hauler brings the lead (Smithing `level`): the best xp a tick that it has a load of (stock.rs xp_rank: the cheaper bar when
/// it is within 10% of the best). None: no load of any.
pub fn load_bar(level: u8, have: &dyn Fn(u16) -> u32) -> Option<u16> {
    crate::stock::xp_rank(level, &|b, _| have(b) >= LOAD).first().map(|(b, _, _)| *b)
}
/// the bars of the haulers together (the courier's runs: fleet.rs anvil_short)
pub fn haulers_hold(s: &Shared, bar: u16) -> u32 { haulers(s).iter().map(|h| held(s, h, bar)).sum() }
/// a hauler wants the courier's `bar` at the anvils: its pack and bank hold fewer than HAUL_BUF (an unseen bank wants nothing)
pub fn hauler_wants(w: &World, bar: u16) -> bool {
    w.bank_seen && w.inv.count(bar) + w.inv.count(bar_cert(bar)) + w.bank.count(bar) < HAUL_BUF
}

// ---------------------------------------------------------------- the hauler
/// The hauler's plan (from fleet.rs iron_plan): notes into the bank (a deposit un-notes them), then everything else in and a load of
/// the best bar out, then the walk to the line (the think's desk hook stands it in line and trades). No load in the bank: wait for the
/// courier at the anvils (the bar desk).
pub fn hauler_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let (bid, bx, bz) = crate::fleet::VAR_W_BOOTH;
    let lead_lvl = { let s = sh.lock().unwrap(); lead(&s).and_then(|l| crate::fleet::smith_level(&s, &l)).unwrap_or(1) };
    if w.bank_seen { sh.lock().unwrap().fleet.bar_bank.insert(m.name.clone(), BARS.iter().map(|b| (*b, w.bank.count(*b))).collect()); }
    let pack_bar = BARS.iter().copied().find(|b| w.inv.count(*b) >= LOAD);
    let notes = w.inv.slots.iter().flatten().any(|(o, _)| bar_type(*o).is_some_and(|b| bar_cert(b) == *o));
    if let (Some(_), false) = (pack_bar, notes) {
        let v = crate::fleet::go(rt, w, LINE[LINE.len() - 1], &[], 2)?;
        if !v.is_empty() { return Some(v); }
        sh.lock().unwrap().live.entry(m.name.clone()).or_default().state = "forge: in line".into();
        return Some(vec![]);
    }
    let v = crate::fleet::go(rt, w, (bx - 1, bz), &[], 3)?;
    if !v.is_empty() { return Some(v); }
    let have = |b: u16| w.inv.count(b) + if w.bank_seen { w.bank.count(b) } else { 0 };
    let bar = load_bar(lead_lvl, &have);
    let mut held: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).collect();
    held.sort(); held.dedup();
    let mut ops: Vec<BankOp> = held.into_iter().map(BankOp::DepositAll).collect();
    match bar {
        // the bank not seen yet, or a load in it
        Some(b) => ops.push(BankOp::WithdrawN { obj: b, n: LOAD }),
        None if !w.bank_seen => {}
        None => {
            if !ops.is_empty() { return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }]); }
            // no load anywhere: the courier's bars come to the anvils (the think joins the bar desk there)
            let v = crate::fleet::go(rt, w, crate::supply::STATION, &[], 5)?;
            sh.lock().unwrap().live.entry(m.name.clone()).or_default().state = "forge: waiting for bars at the anvils".into();
            return Some(v);
        }
    }
    Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }])
}

/// The hauler's desk hook (fleet.rs think): a load in the pack beside the lead. Stands on its line tile and trades on the lead's
/// clock. Returns false when the hook does not apply (no load, not here), so the plan runs.
pub fn hauler_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, moved: &mut Option<Instant>) -> bool {
    let spec = desk();
    let bar = BARS.iter().copied().find(|b| w.inv.count(*b) + w.trade_mine.count(*b) >= LOAD || (in_trade(w) && w.trade_mine.count(*b) > 0));
    let here = w.pos().is_some_and(|(x, z, l)| l == 0 && (x - SPOT.0).abs().max((z - SPOT.1).abs()) <= spec.radius);
    let (lead, pid, current, k) = {
        let s = sh.lock().unwrap();
        let lead = lead(&s);
        let pid = lead.as_ref().and_then(|l| s.live.get(l)).and_then(|l| l.pid);
        let d = s.desks.get(spec.name);
        (lead, pid, d.and_then(|d| d.current.clone()), d.and_then(|d| d.queue.iter().position(|n| n == name)))
    };
    let Some(lead) = lead else { return false };
    if !here || (bar.is_none() && !in_trade(w)) {
        if crate::desk::in_line(sh, &spec, name) && !in_trade(w) && ctl.seen().is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            if bar.is_none() { crate::desk::leave_paid(sh, &spec, name) } else { crate::desk::leave(sh, &spec, name) }
        }
        return false;
    }
    let me = current.as_deref() == Some(name);
    // never a step while a window is up (a move closes the trade)
    if !in_trade(w) {
        let tile = if me { LINE[0] } else { LINE[(k.map_or(LINE.len() - 1, |k| k + 1)).min(LINE.len() - 1)] };
        if w.dist(tile.0, tile.1) > 0 && moved.is_none_or(|t| t.elapsed() > Duration::from_millis(1200)) { out.move_click(tile.0, tile.1, false); *moved = Some(Instant::now()); }
    }
    // the lead's clock in our own frames: his 5th action's anim + 5 is the frame whose packets are read the tick his delay is over (his
    // anim shows at the start of each action, 5 frames apart; one more at +5 means he goes on). No recent anim: he isn't smithing.
    let cue = me && w.dist(LINE[0].0, LINE[0].1) == 0 && match pid.and_then(|p| w.player_anim.get(&p)).filter(|(a, f)| *a == ANIM_SMITHING && w.frames >= *f && w.frames - f <= 30) {
        Some((_, f)) => w.frames >= f + ACTION_TICKS,
        None => true,
    };
    let load: Load = bar.map(|b| vec![(b, LOAD)]).unwrap_or_default();
    crate::desk::partner_tick_swap(name, &lead, &spec, &load, w, out, sh, ctl, &Swap { back: vec![], cue });
    true
}

// ---------------------------------------------------------------- the lead
#[derive(Default)]
pub struct LeadState {
    xp: u32, prev_bars: u32,
    /// our frames: the last smithing xp, the load landing, the trade window, this cycle's first xp
    f_xp: Option<u64>, f_land: Option<u64>, f_open: Option<u64>, f_first: Option<u64>,
    /// a landed load wants the anvil op; the menu was clicked (this menu); the anvil op went with the blind confirm (frame)
    need_use: bool, clicked: bool, f_blind_use: Option<u64>,
    items: u32, partner: String,
    t_use: Option<Instant>, t_button: Option<Instant>, t_dismiss: Option<Instant>,
}

/// one cycle as rated (newest last): (ticks, items, xp)
#[derive(Default)]
pub struct Stats { pub cycles: VecDeque<(u64, u32, u32)>, pub samples: VecDeque<(Instant, u32)>, pub lead: String, pub xp: u32, pub level: u8 }
pub static STATS: LazyLock<Mutex<Stats>> = LazyLock::new(Default::default);

/// the lead is at his spot with a hammer: the think's desk hook takes him over (else his plan walks him there)
pub fn lead_ready(w: &World) -> bool { w.has(HAMMER) && w.pos().is_some_and(|(x, z, l)| l == 0 && (x, z) == SPOT) && !w.inv.slots.iter().flatten().any(|(o, _)| bar_type(*o).is_some_and(|b| bar_cert(b) == *o)) }

/// The lead's plan (from fleet.rs iron_plan) while the funnel feeds him: a hammer (from the bank), nothing else in the pack but what he
/// smiths, then his spot.
pub fn lead_plan(w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let notes = w.inv.slots.iter().flatten().any(|(o, _)| bar_type(*o).is_some_and(|b| bar_cert(b) == *o));
    if !w.has(HAMMER) || notes {
        let (bid, bx, bz) = crate::fleet::VAR_W_BOOTH;
        let v = crate::fleet::go(rt, w, (bx - 1, bz), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let mut held: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != HAMMER).collect();
        held.sort(); held.dedup();
        let mut ops: Vec<BankOp> = held.into_iter().map(BankOp::DepositAll).collect();
        ops.push(BankOp::WithdrawOne(HAMMER));
        return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }]);
    }
    let v = crate::fleet::go(rt, w, SPOT, &[], 2)?;
    if !v.is_empty() { return Some(v); }
    Some(vec![Action::WalkTo(SPOT.0, SPOT.1)])
}

/// the "Make N" inv button for `n` actions' bars: 10, 5 or 1 (an exact count never opens the "not enough bars" mesbox)
pub fn make_button(n: u32) -> u8 { if n >= 10 { 3 } else if n >= 5 { 2 } else { 1 } }

/// The lead's desk hook, every frame at his spot (fleet.rs think): smith what he holds, else take the next load. Packets go out on the
/// frames the timeline above says; every retry waits for clear evidence the first try is dead (no menu or xp for 2+ s).
pub fn lead_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ls: &mut LeadState, ctl: &mut DeskCtl) {
    let f = w.frames;
    let lvl = w.level(STAT_SMITHING);
    // (frames restart with every session: a frame from before a relog is stale)
    for x in [&mut ls.f_xp, &mut ls.f_land, &mut ls.f_open, &mut ls.f_first, &mut ls.f_blind_use] { if x.is_some_and(|v| v > f) { *x = None; } }
    let xp = w.xp(STAT_SMITHING);
    if xp > ls.xp && ls.xp > 0 { ls.f_xp = Some(f); ls.items += 1; if ls.f_first.is_none() { ls.f_first = Some(f); crate::army::tt(sh, "c.xp"); } }
    ls.xp = xp;
    { let mut st = STATS.lock().unwrap(); st.lead = name.to_string(); st.xp = xp; st.level = lvl;
      if st.samples.back().is_none_or(|(t, _)| t.elapsed() >= Duration::from_secs(5)) { st.samples.push_back((Instant::now(), xp)); while st.samples.front().is_some_and(|(t, _)| t.elapsed() > Duration::from_secs(3600)) { st.samples.pop_front(); } } }
    // the bar we hold the most of, and its best piece
    let bar = BARS.iter().copied().max_by_key(|b| w.inv.count(*b)).filter(|b| w.inv.count(*b) > 0);
    let piece = bar.and_then(|b| crate::stock::xp_action(lvl, b)).map(|(g, _)| g);
    let per = piece.and_then(|g| g.smith.as_ref()).map_or(u32::MAX, |sm| sm.bars);
    let bars = bar.map_or(0, |b| w.inv.count(b));
    let spec = desk();
    if in_trade(w) && ls.f_open.is_none() { ls.f_open = Some(f); crate::army::tt(sh, "c.open"); }
    // a load landed (bars for an action again, out of the trade): rate the cycle that ends here, land to land
    if !in_trade(w) && bars >= per && ls.prev_bars < per {
        if let Some(l) = ls.f_land {
            let (cycle, items) = (f - l, ls.items);
            let idle = 100u64.saturating_sub(items as u64 * ACTION_TICKS * 100 / cycle.max(1));
            let step = |x: Option<u64>| x.map(|v| format!("{}t", v.saturating_sub(l))).unwrap_or_else(|| "-".into());
            let avg = { let mut st = STATS.lock().unwrap(); st.cycles.push_back((cycle, items, xp)); if st.cycles.len() > 200 { st.cycles.pop_front(); } avg50(&st.cycles) };
            let line = format!("RATE forge {name} ← {}: {items} items · first xp {} · last xp {} · open {} · cycle {cycle}t ({}%) · idle {idle}% · avg50 {avg:.1}t{}",
                ls.partner, step(ls.f_first), step(ls.f_xp), step(ls.f_open), IDEAL * 100 / cycle.max(1), if ls.f_blind_use.is_some() { " · use+confirm" } else { "" });
            sh.lock().unwrap().event(line);
        }
        ls.f_land = Some(f); ls.items = 0; ls.f_first = None; ls.f_open = None; ls.need_use = true;
        ls.partner = sh.lock().unwrap().desks.get(spec.name).and_then(|d| d.rates.back().map(|r| r.0.clone())).unwrap_or_default();
        crate::army::tt_land(sh, "forge");
    }
    ls.prev_bars = if in_trade(w) { 0 } else { bars };
    // a level-up box (a chat modal: busy) stops the batch; carry on
    if w.chat.is_some() && !in_trade(w) {
        if ls.t_dismiss.is_none_or(|t| t.elapsed() > Duration::from_millis(1200)) { out.resume(); ls.t_dismiss = Some(Instant::now()); }
        return;
    }
    // the menu is up: "Make N" for what we hold, once per menu (again only if it is still up 2 s on)
    if w.main_if == Some(crate::fleet::IF_SMITHING) {
        ls.need_use = false; ls.f_blind_use = None;
        if let (Some(g), Some(sm)) = (piece, piece.and_then(|g| g.smith.as_ref())) {
            if !ls.clicked || ls.t_button.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
                out.inv_button(make_button(bars / per), g.obj, sm.slot, crate::fleet::COM_SMITH_COLS[(sm.col as usize).clamp(1, 5) - 1]);
                ls.clicked = true; ls.t_button = Some(Instant::now()); crate::army::tt(sh, "c.make");
            }
        }
        return;
    }
    ls.clicked = false;
    // bars for an action: the anvil op on the landing frame; again only when no xp came for 2 s (a dropped op, a level-up)
    if bars >= per && !in_trade(w) {
        let quiet = ls.f_xp.is_none_or(|x| f > x + ACTION_TICKS + 2) && ls.t_use.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) && ls.t_button.is_none_or(|t| t.elapsed() > Duration::from_secs(2));
        if ls.need_use || quiet {
            if let (Some(b), Some(slot)) = (bar, bar.and_then(|b| w.inv.first_slot(b))) {
                out.op_loc_u_here(ANVIL.0, ANVIL.1, ANVIL.2, b, slot);
                ls.need_use = false; ls.t_use = Some(Instant::now()); crate::army::tt(sh, "c.use");
            }
        }
        return;
    }
    // the trade: our delay is over on the tick after frame xp + 3 (p_delay(2) after the last action)
    let cue = ls.f_xp.is_none_or(|x| f >= x + 3);
    let back: Load = { let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != HAMMER).collect(); v.sort(); v.dedup(); v.into_iter().map(|o| (o, 0)).collect() };
    let held_bars = BARS.iter().any(|b| w.inv.count(*b) > 0);
    crate::desk::owner_tick_swap(name, &spec, w, out, sh, ctl, &load_for, &Swap { back, cue });
    // our confirm went out on this frame: the anvil op rides the same batch. Read after the partner's confirm (the trade completed)
    // it opens the menu this tick; read before it, the slot holds no bar yet and the server drops it before anything else
    // (OpLocUHandler: hasAt fails ahead of clearPendingAction, which would close the window). Only with no bar held before the trade.
    if ctl.blind_frame() == Some(f) && !held_bars && ls.f_blind_use != Some(f) {
        let load = sh.lock().unwrap().desks.get(spec.name).and_then(|d| d.load.first().map(|(o, _)| *o));
        let free = (0..28).find(|i| w.inv.slots.get(*i).is_none_or(|x| x.is_none()));
        if let (Some(b), Some(slot)) = (load, free) {
            out.op_loc_u_here(ANVIL.0, ANVIL.1, ANVIL.2, b, slot);
            ls.f_blind_use = Some(f); crate::army::tt(sh, "c.blinduse");
        }
    }
}
/// the owner's load for a hauler: a load of the bar it holds (its live pack)
fn load_for(s: &Shared, _: &DeskSpec, partner: &str) -> Option<Load> {
    let l = s.live.get(partner)?;
    let b = BARS.iter().copied().find(|b| l.inv.iter().filter(|(o, _)| o == b).map(|(_, n)| *n).sum::<u32>() >= LOAD)?;
    Some(vec![(b, LOAD)])
}
fn avg50(c: &VecDeque<(u64, u32, u32)>) -> f64 { let v: Vec<u64> = c.iter().rev().take(50).map(|x| x.0).collect(); if v.is_empty() { 0.0 } else { v.iter().sum::<u64>() as f64 / v.len() as f64 } }

/// the ceiling for a piece of `bar` at `level`: xp/h with back-to-back IDEAL cycles of 5 actions
pub fn ceiling(level: u8, bar: u16) -> u32 {
    crate::stock::xp_action(level, bar).map_or(0, |(_, x)| (x as u64 * 5 * 6000 / (IDEAL * 10)) as u32)
}

/// status `fleet.forge`
pub fn status(s: &Shared) -> serde_json::Value {
    let st = STATS.lock().unwrap();
    let xph = |secs: u64| -> u32 {
        let now = st.samples.back(); let then = st.samples.iter().find(|(t, _)| t.elapsed() <= Duration::from_secs(secs));
        match (then, now) { (Some((t0, x0)), Some((t1, x1))) if t1.duration_since(*t0).as_secs() >= 60 => ((x1 - x0) as u64 * 3600 / t1.duration_since(*t0).as_secs()) as u32, _ => 0 }
    };
    let c50: Vec<&(u64, u32, u32)> = st.cycles.iter().rev().take(50).collect();
    let (ticks, items): (u64, u64) = c50.iter().fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1 as u64));
    let idle = if ticks == 0 { 0.0 } else { 100.0 - (items * ACTION_TICKS * 100) as f64 / ticks as f64 };
    let hs: Vec<serde_json::Value> = haulers(s).iter().map(|h| serde_json::json!({ "name": h, "state": s.live.get(h).map(|l| l.state.clone()).unwrap_or_default(),
        "steel": held(s, h, crate::fleet::STEEL_BAR), "mithril": held(s, h, crate::fleet::MITHRIL_BAR), "adamant": held(s, h, crate::fleet::ADAMANT_BAR) })).collect();
    serde_json::json!({ "lead": lead(s), "feeding": feeding(s), "haulers": hs, "cycles": st.cycles.len(), "avg50": avg50(&st.cycles), "ideal": IDEAL,
        "idle_pct_50": (idle * 10.0).round() / 10.0, "xph_10m": xph(600), "xph_60m": xph(3600), "level": st.level,
        "ceiling_steel": ceiling(st.level, crate::fleet::STEEL_BAR), "ceiling_mithril": ceiling(st.level, crate::fleet::MITHRIL_BAR), "desk": crate::desk::status(s, &desk()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::{MITHRIL_BAR, STEEL_BAR, ADAMANT_BAR};

    #[test]
    fn the_ceiling_is_five_bodies_a_thirty_tick_cycle() {
        assert_eq!(ceiling(77, STEEL_BAR), 187_500);
        assert_eq!(ceiling(77, MITHRIL_BAR), 250_000);
        assert_eq!(ceiling(88, ADAMANT_BAR), 312_500);
        // 27 slots beside the hammer hold 5 bodies' bars, and "Make 5" uses them all
        assert_eq!(LOAD / 5, 5); assert!(LOAD <= 27);
        assert_eq!(make_button(LOAD / 5), 2);
        assert_eq!(make_button(12), 3); assert_eq!(make_button(1), 1);
    }

    #[test]
    fn haulers_bring_the_best_xp_a_tick_they_hold() {
        // mithril (250 an action) over steel (187.5) at 77, but only a full load counts; adamant (2-bar pieces at 77) last
        assert_eq!(load_bar(77, &|b| if b == STEEL_BAR || b == MITHRIL_BAR { 100 } else { 0 }), Some(MITHRIL_BAR));
        assert_eq!(load_bar(77, &|b| if b == MITHRIL_BAR { 24 } else if b == STEEL_BAR { 25 } else { 0 }), Some(STEEL_BAR));
        assert_eq!(load_bar(77, &|b| if b == ADAMANT_BAR || b == STEEL_BAR { 500 } else { 0 }), Some(STEEL_BAR));
        assert_eq!(load_bar(77, &|_| 0), None);
    }

    #[test]
    fn the_line_sits_beside_the_lead() {
        assert_eq!((LINE[0].0 - SPOT.0).abs() + (LINE[0].1 - SPOT.1).abs(), 1, "tile 0 is adjacent: the lead's op never walks him");
        assert_eq!((SPOT.0 - ANVIL.1).abs() + (SPOT.1 - ANVIL.2).abs(), 1);
        for t in LINE { assert!((t.0 - SPOT.0).abs().max((t.1 - SPOT.1).abs()) <= desk().radius); }
    }

    fn sh_with(lead: &str, others: &[(&str, u32)]) -> Arc<Mutex<Shared>> {
        let mut s = Shared::default();
        let mk = |n: &str| Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) };
        s.roster.push(mk(lead));
        s.live.insert(lead.into(), crate::army::Live { online: true, ..Default::default() });
        s.fleet.stats.insert(lead.into(), ([0, 0, 0, 0, 0, 77], [0, 0, 0, 0, 0, 1_500_000]));
        for (n, xp) in others {
            s.roster.push(mk(n));
            s.live.insert(n.to_string(), crate::army::Live { online: true, ..Default::default() });
            s.fleet.stats.insert(n.to_string(), ([0, 0, 0, 0, 0, 68], [0, 0, 0, 0, 0, *xp]));
        }
        Arc::new(Mutex::new(s))
    }

    #[test]
    fn haulers_are_the_lowest_anvil_smiths_and_stick() {
        HAULERS.store(2, Ordering::Relaxed);
        PICKED.lock().unwrap().clear();
        let sh = sh_with("Zz Lead", &[("Zz A", 300), ("Zz B", 100), ("Zz C", 200)]);
        let s = sh.lock().unwrap();
        assert_eq!(lead(&s).as_deref(), Some("Zz Lead"));
        assert_eq!(haulers(&s), vec!["Zz B".to_string(), "Zz C".to_string()]);
        drop(s);
        // a new low one does not displace a picked one
        { let mut s = sh.lock().unwrap(); s.fleet.stats.insert("Zz A".into(), ([0, 0, 0, 0, 0, 68], [0, 0, 0, 0, 0, 1])); }
        assert_eq!(haulers(&sh.lock().unwrap()), vec!["Zz B".to_string(), "Zz C".to_string()]);
        // no hauler holds a load: not feeding (the lead banks for himself)
        assert!(!feeding(&sh.lock().unwrap()));
        sh.lock().unwrap().fleet.bar_bank.insert("Zz C".into(), [(STEEL_BAR, 300)].into_iter().collect());
        assert!(feeding(&sh.lock().unwrap()));
        assert!(is_lead(&sh.lock().unwrap(), "Zz Lead"));
        HAULERS.store(0, Ordering::Relaxed);
        assert!(!feeding(&sh.lock().unwrap()), "control 0: off");
        HAULERS.store(3, Ordering::Relaxed);
        PICKED.lock().unwrap().clear();
    }
}
