//! The mule (user 2026-11-17): one account collects the army's product (crafted runes) and coins.
//!
//! v1: the mule stands at the BankFerries' bank (`site().bank`: every ferry passes it on each trip). A ferry there with
//! no essence hands over whatever runes/coins it carries (the crafter's 100k "mule" stacks) and empties its banked stock
//! once (`army::bank_ferry_plan`). One trade per ferry: every item is a stack, so the mule never runs out of slots. The
//! mule banks between partners. Trades run on the army's desk engine (`Desk::Mule`, `desk_tick`/`runner_trade`).
//! Later: magic training to 37 (Varrock + Falador teleports) and other pickup points.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rs_proto::inv::Inv;

use crate::army::{Desk, Routes, Shared, TradeCtl};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::ids::{AIR_RUNE, BODY_RUNE, COINS};
use crate::net::Out;
use crate::site::site;
use crate::world::{Region, World};

/// what the mule takes: the crafted runes and coins
pub const ITEMS: [u16; 3] = [AIR_RUNE, BODY_RUNE, COINS];
/// a ferry withdraws its banked stock for the mule only when it adds up to this much (most hold a few coins)
pub const MIN_LOAD: u32 = 1000;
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
    if w.region() != Region::Surface { return vec![Action::Wait { until: Cond::Region(Region::Surface), timeout: 30 }]; }
    match crate::nav::plan(rt, w, b, 2) {
        Some(v) => v,
        None => vec![Action::WalkNear(b.0, b.1, 2)],
    }
}

/// The mule's role loop: hold the desk at the bank, bank the takings between partners.
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) {
    if exec.busy() || !at_bank(w) { return; }
    let trading = crate::army::in_trade(w) || tc.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let (idle, waiting) = { let s = sh.lock().unwrap(); (s.mule_q.current.is_none(), s.mule_q.queue.len()) };
    // nobody mid-trade or in line: bank what we hold (a death with the takings on board is the real risk)
    if idle && waiting == 0 && !trading && offered(&w.inv) > 0 {
        let ops = ITEMS.iter().filter(|o| w.inv.count(**o) > 0).map(|o| BankOp::DepositAll(*o)).collect();
        exec.set(vec![Action::BankOps { booth: site().booth, ops, timeout: 30 }]);
        sh.lock().unwrap().event(format!("{name}: banking the takings ({} runes/coins)", offered(&w.inv)));
        return;
    }
    HERE_MS.store(now_ms(), Ordering::Relaxed);
    crate::army::desk_tick_pub(w, out, sh, tc, Desk::Mule);
}
