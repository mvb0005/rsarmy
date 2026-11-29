//! The Quartermaster's toll pile (docs/factions/STEWARDS.md "The toll pile", W3 charter smithing, 2026-11-28).
//!
//! The Charter owes the Architect steel and mithril bars. Its bars sit in the Smiths' banks, which are working stock: the anvils
//! smith them, the xp lead spends them, so the steward planner could collect only the xp lead's bars over XP_RESERVE (~3,750 of
//! the 13,500 steel owed). The pile moves the furnace output above the anvils' needs into one steward-visible bank, bank to bank,
//! with no new station:
//! 1. a furnace Smith (Falador, `anvil == Some(false)`) between loads, whose bank holds more of a pile bar than it keeps for the
//!    anvil ferry (`PILE` keep), while the pile is short of the toll reserve (toll.rs `reserve`, the steward's `reserve` key),
//!    withdraws that bar as notes at the Falador west booth;
//! 2. it hands `n` of them to the Quartermaster at the qm_in desk, three tiles away (the desk the Diggers' notes use; a proven
//!    one-sided trade, no hand-over at a booth);
//! 3. the Quartermaster banks them with its junk (fleet.rs: everything that isn't one of its trades), so its Bot status.bank
//!    shows them, and the leftover notes go back into the Smith's bank.
//!
//! The steward planner (bots/tools/steward.py `PILE_JOBS`) reads the Quartermaster's bank and has it deliver the pile direct to
//! the Architect (like the Mule), so the bars count for the Charter. The pile counts as bars the fleet holds (fleet.rs
//! `bar_counts`): the xp and book gates (`made` over XP_RESERVE + the reserve) see the reserve already covered, so moving bars
//! into the pile never stalls the anvils' book. Log lines: `TOLLPILE`.
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use parking_lot::Mutex;

use crate::army::{Job, Member, Shared};
use crate::exec::{Action, BankOp};
use crate::fleet::{bar_cert, MITHRIL_BAR, STEEL_BAR};
use crate::world::World;

/// The pile's bars: (bar, what a furnace Smith keeps banked for the anvil ferry, the least hand-in worth a trade). The ferry
/// takes a keeper's whole stack of a bar as notes (fleet.rs bar_note desk); 300 steel is ~10 anvil packs, and the furnace Smiths'
/// mithril banks are 15-170 each (2026-11-28), so mithril keeps 40.
pub const PILE: [(u16, u32, u32); 2] = [(STEEL_BAR, 300, 100), (MITHRIL_BAR, 40, 20)];
/// a hand-in not traded by now is given up (the notes go back into the bank) and that Smith waits RETRY
const HOLD: Duration = Duration::from_secs(10 * 60);
const RETRY: Duration = Duration::from_secs(15 * 60);

/// a furnace Smith's hand-in in flight: the note obj, how many, the notes it would hold with every bar withdrawn (the trade is
/// done once it holds `start - n` or fewer), whether the withdrawal was seen (`got`: before it the pack's 0 notes read as done),
/// and when it began
#[derive(Clone, Copy, Debug)]
struct Intent { cert: u16, n: u32, start: u32, got: bool, at: Instant }
static INTENT: LazyLock<Mutex<HashMap<String, Intent>>> = LazyLock::new(Default::default);
static COOL: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

pub fn is_pile_bar(bar: u16) -> bool { PILE.iter().any(|p| p.0 == bar) }
fn item(bar: u16) -> &'static str { crate::architect::classify(bar).map_or("", |c| c.0) }

/// The pile: what the Quartermaster holds of `bar`, the larger of its pack now and its last bank view (bank + pack while its bank
/// was open: toll::bank_view). Never more than it holds; a hand-in not yet banked reads low until the next bank visit.
pub fn held(s: &Shared, bar: u16) -> u32 {
    if !is_pile_bar(bar) { return 0; }
    s.roster.iter().filter(|m| m.job == Job::Quartermaster && !m.retired).filter_map(|m| s.live.get(&m.name)).map(|l| {
        let pack: u32 = l.inv.iter().filter(|(o, _)| *o == bar || *o == bar_cert(bar)).map(|(_, n)| *n).sum();
        let seen = l.bank.as_ref().and_then(|b| b.get(item(bar))).copied().unwrap_or(0);
        pack.max(seen)
    }).sum()
}
/// what the pile still takes of a bar (pure): the reserve less the pile and the hand-ins in flight
pub fn room_of(reserve: u32, held: u32, pending: u32) -> u32 { reserve.saturating_sub(held + pending) }
fn pending(bar: u16) -> u32 { INTENT.lock().values().filter(|i| i.cert == bar_cert(bar)).map(|i| i.n).sum() }
pub fn room(s: &Shared, bar: u16) -> u32 { room_of(crate::toll::reserve(bar), held(s, bar), pending(bar)) }
/// What a furnace Smith hands in (pure): its banked bars over `keep`, up to the pile's room; at least `least`, unless that
/// finishes the pile. 0: nothing.
pub fn give_n(banked: u32, keep: u32, room: u32, least: u32) -> u32 {
    let n = banked.saturating_sub(keep).min(room);
    if n >= least || (n > 0 && n == room) { n } else { 0 }
}
/// The hand-in done (pure): the Smith's notes fell by `n` from `start` (the window takes them from the pack)
pub fn done_of(have: u32, n: u32, start: u32) -> bool { have + n <= start }

/// A furnace Smith with a hand-in to make at the Quartermaster now (fleet.rs wants_desk; `trading`: a window is up). The desk runs
/// it in think; once it's done (or the window is down and the notes gone) the plan runs again and closes it.
pub fn handing(name: &str, w: &World, trading: bool) -> bool {
    let Some(i) = INTENT.lock().get(name).copied() else { return false };
    i.got && (trading || (w.inv.count(i.cert) >= i.n && !done_of(w.inv.count(i.cert), i.n, i.start)))
}
/// a hand-in is under way (withdrawing, at the desk, or closing): the ore desk waits
pub fn busy(name: &str) -> bool { INTENT.lock().contains_key(name) }
/// the partner's load at qm_in: the notes of its hand-in (empty: none)
pub fn load(name: &str) -> crate::desk::Load { INTENT.lock().get(name).map(|i| vec![(i.cert, i.n)]).unwrap_or_default() }
/// The Quartermaster's side of qm_in for a furnace Smith's hand-in: the count it agreed (None: not a Smith handing in)
pub fn qm_in_load(s: &Shared, partner: &str) -> Option<crate::desk::Load> {
    if !s.roster.iter().any(|m| m.name == partner && m.job == Job::Smith) { return None; }
    let i = INTENT.lock().get(partner).copied().filter(|i| i.got)?;
    let have: u32 = s.live.get(partner)?.inv.iter().filter(|(o, _)| *o == i.cert).map(|(_, n)| *n).sum();
    (have >= i.n && !done_of(have, i.n, i.start)).then(|| vec![(i.cert, i.n)])
}
/// A hand-in is due for this furnace Smith (read from Shared: its last bank view): it should skip the ore desk and let its plan
/// withdraw the bars. Pure on its inputs but for the reserve and the cooldown.
pub fn due(s: &Shared, m: &Member, w: &World) -> bool {
    if m.anvil != Some(false) || !w.bank_seen || INTENT.lock().contains_key(&m.name) || cooling(&m.name) { return false; }
    PILE.iter().any(|(bar, keep, least)| give_n(w.bank.count(*bar), *keep, room(s, *bar), *least) > 0)
}
fn cooling(name: &str) -> bool { COOL.lock().get(name).is_some_and(|t| t.elapsed() < RETRY) }
/// the pack holds smelting ore or the Quartermaster's ore notes: mid-load, not a moment for a hand-in
fn mid_load(w: &World) -> bool { crate::fleet::sites().trades.iter().any(|t| w.inv.count(t.ore) > 0 || w.inv.count(t.cert) > 0) }

/// The furnace Smith's side (fleet.rs smith_plan, after the bar ferry and the Steels' bar desk). None: nothing to do here.
pub fn plan(m: &Member, w: &World, rt: &crate::army::Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    if m.anvil != Some(false) { return None; }
    let sites = crate::fleet::sites();
    let (qm, booth) = (sites.qm(), sites.booth());
    let intent = INTENT.lock().get(&m.name).copied();
    if let Some(i) = intent {
        let have = w.inv.count(i.cert);
        let bar = i.cert - 1;
        let room = { let s = sh.lock(); room_of(crate::toll::reserve(bar), held(&s, bar), pending(bar).saturating_sub(i.n)) };
        if !i.got && have >= i.n && !done_of(have, i.n, i.start) { if let Some(x) = INTENT.lock().get_mut(&m.name) { x.got = true; } }
        let got = i.got || have >= i.n;
        let end = if got && done_of(have, i.n, i.start) { Some(format!("handed {} {} to the Quartermaster's toll pile", i.n, item(bar))) }
            else if i.at.elapsed() > HOLD { Some(format!("gave up a hand-in of {} {} after {} min (no trade)", i.n, item(bar), HOLD.as_secs() / 60)) }
            else if room == 0 { Some(format!("the pile is full ({} reserved): {} {} back into the bank", crate::toll::reserve(bar), i.n, item(bar))) }
            else { None };
        if let Some(why) = end {
            INTENT.lock().remove(&m.name);
            if !why.starts_with("handed") { COOL.lock().insert(m.name.clone(), Instant::now()); }
            let pile = held(&sh.lock(), bar);
            sh.lock().event(format!("TOLLPILE {}: {why} (pile {pile}, reserve {})", m.name, crate::toll::reserve(bar)));
        } else if have >= i.n {
            // the notes are in the pack: to the Quartermaster (at the spot, think runs the qm_in desk: wants_desk)
            return crate::fleet::go(rt, w, qm, &[], 3);
        } else {
            // not withdrawn yet (the bank step was cut short): withdraw again
            let v = crate::fleet::go(rt, w, qm, &[], 3)?;
            if !v.is_empty() { return Some(v); }
            return Some(vec![Action::BankOps { booth, ops: vec![BankOp::Withdraw { obj: bar, got: i.cert, noted: true, min: 1 }], timeout: 60 }]);
        }
        // finished: whatever notes are left go back into the bank (a deposit un-notes them)
        if w.inv.count(i.cert) > 0 {
            let v = crate::fleet::go(rt, w, qm, &[], 3)?;
            if !v.is_empty() { return Some(v); }
            return Some(vec![Action::BankOps { booth, ops: vec![BankOp::DepositAll(i.cert)], timeout: 60 }]);
        }
        return None;
    }
    if !w.bank_seen || mid_load(w) || cooling(&m.name) { return None; }
    for (bar, keep, least) in PILE {
        let banked = w.bank.count(bar);
        let n = { let s = sh.lock(); give_n(banked, keep, room(&s, bar), least) };
        if n == 0 { continue; }
        let v = crate::fleet::go(rt, w, qm, &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let cert = bar_cert(bar);
        INTENT.lock().insert(m.name.clone(), Intent { cert, n, start: w.inv.count(cert) + banked, got: false, at: Instant::now() });
        sh.lock().event(format!("TOLLPILE {}: {n} of its {banked} {} out as notes for the Quartermaster's pile (keeps {keep}, reserve {})", m.name, item(bar), crate::toll::reserve(bar)));
        return Some(vec![Action::BankOps { booth, ops: vec![BankOp::Withdraw { obj: bar, got: cert, noted: true, min: 1 }], timeout: 60 }]);
    }
    None
}

/// status JSON (`fleet.toll_pile`): the pile by bar, the room, and the hand-ins in flight
pub fn status(s: &Shared) -> serde_json::Value {
    let bars: serde_json::Map<String, serde_json::Value> = PILE.iter().map(|(b, _, _)| (item(*b).to_string(), serde_json::json!({"held": held(s, *b), "reserve": crate::toll::reserve(*b), "room": room(s, *b)}))).collect();
    let inflight: serde_json::Map<String, serde_json::Value> = INTENT.lock().iter().map(|(n, i)| (n.clone(), serde_json::json!({"item": item(i.cert - 1), "n": i.n, "age_s": i.at.elapsed().as_secs()}))).collect();
    serde_json::json!({"bars": bars, "inflight": inflight})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn give_n_keeps_the_ferry_floor_and_fills_the_room() {
        assert_eq!(give_n(2_129, 300, 13_500, 100), 1_829, "all over the keep");
        assert_eq!(give_n(2_129, 300, 500, 100), 500, "capped at the pile's room");
        assert_eq!(give_n(350, 300, 13_500, 100), 0, "50 over the keep is not worth a trade");
        assert_eq!(give_n(350, 300, 30, 100), 30, "but it finishes the pile");
        assert_eq!(give_n(5_000, 300, 0, 100), 0, "no room: the pile is full");
        assert_eq!(give_n(171, 40, 235, 20), 131, "mithril");
    }
    #[test]
    fn room_counts_the_hand_ins_in_flight() {
        assert_eq!(room_of(13_500, 4_000, 1_800), 7_700);
        assert_eq!(room_of(1_000, 900, 200), 0);
        assert_eq!(room_of(0, 0, 0), 0, "no reserve: no pile");
    }
    #[test]
    fn done_when_the_notes_left_the_pack() {
        // 1,829 of 2,129 withdrawn as notes: done at 300 or fewer
        assert!(!done_of(2_129, 1_829, 2_129));
        assert!(done_of(300, 1_829, 2_129));
        assert!(done_of(0, 1_829, 2_129), "a whole-stack trade");
    }
    #[test]
    fn the_pile_is_the_quartermasters_pack_or_bank() {
        let mut s = Shared::default();
        s.roster.push(Member { name: "Ada Smith".into(), job: Job::Quartermaster, stage: 0, retired: false, site: None, anvil: None });
        s.roster.push(Member { name: "Una Wright".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(false) });
        let l = s.live.entry("Ada Smith".into()).or_default();
        l.inv = vec![(bar_cert(STEEL_BAR), 1_829), (448, 1_004)];
        l.bank = Some([("steel_bar".to_string(), 1_200), ("mithril_bar".to_string(), 90)].into_iter().collect());
        assert_eq!(held(&s, STEEL_BAR), 1_829, "the pack's notes beat a stale bank view");
        assert_eq!(held(&s, MITHRIL_BAR), 90);
        assert_eq!(held(&s, crate::fleet::IRON_BAR), 0, "iron is no pile bar");
        // a Smith's own bars are never the pile
        s.live.entry("Una Wright".into()).or_default().inv = vec![(bar_cert(STEEL_BAR), 500)];
        assert_eq!(held(&s, STEEL_BAR), 1_829);
    }
    #[test]
    fn the_quartermaster_takes_only_an_agreed_hand_in() {
        let mut s = Shared::default();
        s.roster.push(Member { name: "Tp Smith".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(false) });
        s.roster.push(Member { name: "Tp Digger".into(), job: Job::Digger, stage: 0, retired: false, site: None, anvil: None });
        s.live.entry("Tp Smith".into()).or_default().inv = vec![(bar_cert(STEEL_BAR), 2_000)];
        assert_eq!(qm_in_load(&s, "Tp Smith"), None, "no hand-in agreed");
        INTENT.lock().insert("Tp Smith".into(), Intent { cert: bar_cert(STEEL_BAR), n: 1_700, start: 2_000, got: false, at: Instant::now() });
        assert_eq!(qm_in_load(&s, "Tp Smith"), None, "not withdrawn yet");
        let mut w = World::default();
        assert!(!handing("Tp Smith", &w, false), "before the withdrawal: not at the desk");
        INTENT.lock().get_mut("Tp Smith").unwrap().got = true;
        assert_eq!(qm_in_load(&s, "Tp Smith"), Some(vec![(bar_cert(STEEL_BAR), 1_700)]));
        assert_eq!(load("Tp Smith"), vec![(bar_cert(STEEL_BAR), 1_700)]);
        assert_eq!(qm_in_load(&s, "Tp Digger"), None, "a Digger's notes are fleet.rs qm_in_load's");
        s.live.entry("Tp Smith".into()).or_default().inv = vec![(bar_cert(STEEL_BAR), 300)];
        assert_eq!(qm_in_load(&s, "Tp Smith"), None, "done: never a second trade");
        w.inv.slots = vec![Some((bar_cert(STEEL_BAR), 2_000))];
        assert!(handing("Tp Smith", &w, false), "notes in the pack: at the desk");
        w.inv.slots = vec![Some((bar_cert(STEEL_BAR), 300))];
        assert!(!handing("Tp Smith", &w, false), "done: the plan closes it");
        assert!(handing("Tp Smith", &w, true), "mid-window the pack reads short");
        INTENT.lock().remove("Tp Smith");
        assert!(!handing("Tp Smith", &w, true));
    }
}
