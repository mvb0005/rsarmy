//! Body runes, step 1: body talisman logistics (docs/BODY.md). The Steel guard pack farmed the talismans into their
//! own banks at Falador west. The user's plan (2026-11-16): **one account collects all of them as notes, then
//! distributes** one to each BankFerry, who banks it, so every ferry holds a body talisman before the switch.
//! - phase "collect": every fighter turns its talismans into notes at the Falador west bank (deposit, withdraw noted)
//!   and trades them to the collector there (`Desk::Collect`, owner = collector).
//! - phase "stage": the collector walks to the Falador east bank, where the BankFerries loop, and hands one note to
//!   each ferry that has none staged (`Desk::Stage`, owner = that ferry, picked one at a time). The ferry banks it
//!   (a deposit un-notes it) and is marked staged (.tui/body-staged.json).
//! Control file: `"body_talismans": "collect" | "stage" | "off"`, `"talisman_collector": "<name>"`.
use crate::exec::{Action, BankOp};
use crate::ids::{BODY_TALISMAN, CERT_BODY_TALISMAN};
use crate::world::{Region, World};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex};

pub const OFF: u8 = 0;
pub const COLLECT: u8 = 1;
pub const STAGE: u8 = 2;
pub static PHASE: AtomicU8 = AtomicU8::new(OFF);
pub static COLLECTOR: Mutex<Option<String>> = Mutex::new(None);
/// the BankFerry the collector is handing a talisman to right now (Desk::Stage owner)
pub static STAGE_OWNER: Mutex<Option<String>> = Mutex::new(None);
const STAGED_PATH: &str = ".tui/body-staged.json";
/// BankFerries whose bank holds a body talisman (persisted)
pub static STAGED: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(|| {
    Mutex::new(std::fs::read_to_string(STAGED_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
});

pub fn phase() -> u8 { PHASE.load(Ordering::Relaxed) }
pub fn collector() -> Option<String> { COLLECTOR.lock().unwrap().clone() }
pub fn stage_owner() -> Option<String> { STAGE_OWNER.lock().unwrap().clone() }
pub fn is_collector(name: &str) -> bool { phase() != OFF && collector().as_deref() == Some(name) }
pub fn staged(name: &str) -> bool { STAGED.lock().unwrap().contains(name) }
/// a ferry's bank shows a body talisman: staged for good. Returns true when newly marked.
pub fn mark_staged(name: &str) -> bool {
    let mut s = STAGED.lock().unwrap();
    if !s.insert(name.to_string()) { return false; }
    let _ = std::fs::write(STAGED_PATH, serde_json::to_vec(&*s).unwrap_or_default());
    true
}

fn near_west(w: &World, d: i32) -> bool { w.dist(crate::guards::WEST_BANK.0, crate::guards::WEST_BANK.1) <= d }
/// the staging bank: the current site's ferry bank (Falador east for air, Edgeville for body)
fn near_east(w: &World, d: i32) -> bool { let b = crate::site::site().bank; w.dist(b.0, b.1) <= d }

/// A giver: a fighter (not the collector) holding notes for it during the collect phase.
/// (Notes sitting in the open trade window count: offered, the fight tick took over and closed the window as a
/// leftover duel screen, 3 failed trades with Lux 2026-11-16.)
pub fn giving(name: &str, w: &World) -> bool {
    phase() == COLLECT && !is_collector(name) && (w.has(CERT_BODY_TALISMAN) || w.trade_mine.count(CERT_BODY_TALISMAN) > 0 || crate::army::in_trade(w))
}

/// The guard-pack plan while talismans move (called first in the fighter's guard planning). None = fight as usual.
pub fn fighter_plan(name: &str, w: &World) -> Option<Vec<Action>> {
    let p = phase();
    if p == OFF || w.region() != Region::Surface { return None; }
    let me = is_collector(name);
    // mid-trade: stay put (returning None let the guard plan walk the collector off and close the window, 2026-11-16)
    if crate::army::in_trade(w) { return (me || giving(name, w)).then(Vec::new); }
    let at_camp = crate::guards::in_camp(w) || near_west(w, 25);
    // talismans → notes at the west bank (a loose one from a fresh kill, or the ones banked overnight)
    let banked = w.bank_seen && w.bank.count(BODY_TALISMAN) > 0;
    if (w.has(BODY_TALISMAN) || banked) && at_camp && (p == COLLECT || !me) {
        return Some(vec![Action::WalkNear(crate::guards::WEST_BANK.0, crate::guards::WEST_BANK.1, 1),
            Action::BankOps { booth: crate::guards::WEST_BOOTH, ops: vec![BankOp::DepositAll(BODY_TALISMAN),
                BankOp::Withdraw { obj: BODY_TALISMAN, got: CERT_BODY_TALISMAN, noted: true, min: 1 }], timeout: 45 }]);
    }
    let hold_west = || Some(if near_west(w, 2) { vec![] } else { vec![Action::WalkNear(crate::guards::WEST_BANK.0, crate::guards::WEST_BANK.1, 1)] });
    if p == COLLECT && (me || w.has(CERT_BODY_TALISMAN)) { return hold_west(); } // the collector's desk / a giver in line
    if p == STAGE && me && w.has(CERT_BODY_TALISMAN) {
        if near_east(w, 2) { return Some(vec![]); }
        let mut v = vec![];
        let body = std::ptr::eq(crate::site::site(), &crate::site::BODY);
        if near_west(w, 25) { v.push(Action::Route("fal_west_bank_to_fal_east_bank".into())); }
        // body: on to Edgeville, where talisman-less ferries wait for a note (docs/BODY.md, more ferries)
        if body && (near_west(w, 25) || w.dist(crate::army::FAL_BANK.0, crate::army::FAL_BANK.1) <= 30) { v.push(Action::Route("falador_bank_to_edgeville_bank".into())); }
        let b = crate::site::site().bank;
        v.push(Action::WalkNear(b.0, b.1, 1));
        return Some(v);
    }
    None
}

/// The talismans count as kit while they move (not banked as junk by the guard pack)
pub fn keep(o: u16) -> bool { phase() != OFF && o == CERT_BODY_TALISMAN }

/// Status json section.
pub fn json(live: &std::collections::HashMap<String, crate::army::Live>) -> serde_json::Value {
    let c = collector();
    let held = c.as_ref().and_then(|c| live.get(c)).map(|l| l.inv.iter().filter(|(o, _)| *o == CERT_BODY_TALISMAN).map(|(_, n)| *n).sum::<u32>()).unwrap_or(0);
    let staged: Vec<String> = STAGED.lock().unwrap().iter().cloned().collect();
    let ph = ["off", "collect", "stage"][phase().min(2) as usize];
    serde_json::json!({ "phase": ph, "collector": c, "collector_notes": held,
        "stage_owner": stage_owner(), "staged": staged.len(), "staged_ferries": staged })
}


/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, COLLECTOR);
    crate::held!(v, STAGE_OWNER);
    crate::held!(v, STAGED);
}
