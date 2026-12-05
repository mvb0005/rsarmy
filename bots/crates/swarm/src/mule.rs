//! The mule (user 2026-11-17): one account collects the army's product (crafted runes) and coins.
//!
//! v1: the mule stands at the BankFerries' bank (`site().bank`: every ferry passes it on each trip). A ferry there with
//! no essence hands over whatever runes/coins it carries (the crafter's 100k "mule" stacks) and empties its banked stock
//! once (`army::bank_ferry_plan`). One trade per ferry: every item is a stack, so the mule never runs out of slots. It
//! idles with the bank open, so it asks each partner itself (an open bank makes it busy to requests) and deposits
//! between partners. Trades run on the army's desk engine (`Desk::Mule`, `desk_tick`/`runner_trade`).
//! Later: magic training to 37 (Varrock + Falador teleports) and other pickup points.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use parking_lot::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rs_proto::inv::Inv;

use crate::army::{Desk, Routes, Shared, TradeCtl};
use crate::exec::{Action, Cond, Exec};
use crate::ids::{AIR_RUNE, BODY_RUNE, COINS, COM_BANK_SIDE_INV, IF_BANK};
use crate::net::Out;
use crate::site::site;
use crate::world::{Region, World};

/// what the mule takes: the crafted runes and coins
pub const ITEMS: [u16; 3] = [AIR_RUNE, BODY_RUNE, COINS];
/// a ferry withdraws its banked stock for the mule only when it adds up to this much (many hold 25 starter coins)
pub const MIN_LOAD: u32 = 100;
/// the mule's stand tile distance from the bank tile
const AT_BANK: i32 = 3;

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }
/// last think (epoch ms) at which the mule stood at the bank, free to trade (stale after 3 s: logged out, walking, banking)
static HERE_MS: AtomicU64 = AtomicU64::new(0);
pub fn here() -> bool { now_ms().saturating_sub(HERE_MS.load(Ordering::Relaxed)) < 3000 }

/// total of the mule's items in an inventory / bank / trade offer
pub fn offered(inv: &Inv) -> u64 { ITEMS.iter().map(|o| inv.count(*o) as u64).sum() }

fn at_bank(w: &World) -> bool { let b = site().bank; w.region() == Region::Surface && w.dist(b.0, b.1) <= AT_BANK }

/// The mule's planner: get to the BankFerries' bank and stand there (its desk runs in `tick`).
pub fn plan(w: &World, rt: &Routes) -> Vec<Action> {
    let b = site().bank;
    if at_bank(w) { return vec![]; }
    // web walking from anywhere (stairs, boats); the old route graph only without map data
    if crate::webwalk::service::Service::get().is_some() { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, b.0, b.1, 2))]; }
    if w.region() != Region::Surface { return vec![Action::Wait { until: Cond::Region(Region::Surface), timeout: 30 }]; }
    match crate::nav::plan(rt, w, b, 2) {
        Some(v) => v,
        None => vec![Action::WalkNear(b.0, b.1, 2)],
    }
}

/// last deposit click (epoch ms): one per ~650 ms, like BankOps
static DEPOSIT_MS: AtomicU64 = AtomicU64::new(0);

/// The mule's role loop (user 2026-11-17: idle with the bank open). With a partner in line: ask it (desk_tick; our op
/// closes the bank). Nobody in line: the bank is open, and whatever we hold goes straight in.
pub fn tick(_name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) {
    if !at_bank(w) { return; }
    HERE_MS.store(now_ms(), Ordering::Relaxed);
    if exec.busy() { return; }
    let trading = crate::army::in_trade(w) || tc.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let (idle, waiting) = { let s = sh.lock(); (s.mule_q.current.is_none(), s.mule_q.queue.len()) };
    if !idle || waiting > 0 || trading { crate::army::desk_tick_pub(w, out, sh, tc, Desk::Mule); return; }
    let b = site().booth;
    if w.main_if != Some(IF_BANK) {
        if w.main_if.is_none() && w.chat.is_none() {
            exec.set(vec![Action::OpLoc { op: 2, id: b.0, x: b.1, z: b.2, until: Cond::MainIf(IF_BANK), timeout: 20, resend: 6 }]);
        }
        return;
    }
    // bank open: deposit the takings (a death with them on board is the real risk), one stack per click
    if let Some(o) = ITEMS.iter().find(|o| w.inv.count(**o) > 0) {
        if now_ms().saturating_sub(DEPOSIT_MS.load(Ordering::Relaxed)) >= 650 {
            if let Some(slot) = w.inv.first_slot(*o) { out.inv_button(4, *o, slot, COM_BANK_SIDE_INV); DEPOSIT_MS.store(now_ms(), Ordering::Relaxed); }
        }
    }
}
