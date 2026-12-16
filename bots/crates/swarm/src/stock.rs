//! The stock bank (docs/toolkit/11-fleet-progression.md (d), slice 2; decision Q1: the Quartermaster's bank). An anvil Smith
//! with no open book order smiths the stock's next piece (steel and mithril weapons and armour, mithril axes for the
//! Woodcutters) instead of iron for xp. The pieces travel bank to bank, as notes (one slot a kind):
//! 1. the Smith banks them at Varrock west; with HAND_MIN banked and a courier stationed at the anvils, it withdraws them
//!    noted and hands the stacks over at the ware_in desk (supply.rs; the courier owns it);
//! 2. the courier banks them at Varrock west (the origin bank), and with RUN_MIN banked walks to Falador west empty,
//!    withdraws them noted and hands them in at the Quartermaster's qm_in desk;
//! 3. the Quartermaster banks everything it doesn't trade, so they land in its bank: the stock.
//! The mix (a small call, 2026-11-25): mithril axes first (tools beat armour for gatherers, Q6), then a steel kit and
//! scimitar, then the mithril scimitar and kit, then adamant (slice 4), each toward a fixed target; the piece furthest below its
//! target goes next. With nothing under target that a Smith can make, the targets count double (RAISE): the Smiths keep making
//! the steel and mithril kits the recruits will wear at Defence 5 and 20, and keep levelling toward the adamant armour (77-88),
//! instead of idling at 67-75.
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use crate::army::{Job, Member, Shared};
use crate::exec::{Action, BankOp};
use crate::gear::{self, Gear};
use crate::webwalk::render::Goal;
use crate::world::World;

/// what the stock bank holds of each piece: (obj, its banknote, target). The banknote is the content's `cert_<piece>`
/// (obj.pack: the piece's id + 1 for every one of these).
pub const STOCK: &[(u16, u16, u32)] = &[
    (1355, 1356, 20),  // mithril axe (Smithing 51, 1 bar): kept topped up, the Woodcutters' axes come out of it
    (1325, 1326, 60),  // steel scimitar (35)
    (1157, 1158, 60),  // steel full helm (37)
    (1193, 1194, 60),  // steel kiteshield (42)
    (1069, 1070, 60),  // steel platelegs (46)
    (1119, 1120, 60),  // steel platebody (48)
    (1329, 1330, 60),  // mithril scimitar (55)
    (1159, 1160, 40),  // mithril full helm (57)
    (1197, 1198, 40),  // mithril kiteshield (62)
    (1071, 1072, 40),  // mithril platelegs (66)
    (1121, 1122, 40),  // mithril platebody (68)
    // adamant (slice 4; Attack / Defence 30): the Smiths at 73-75 make the med helm and the scimitar now; the rest waits for 77-88
    (1331, 1332, 30),  // adamant scimitar (75)
    (1145, 1146, 30),  // adamant med helm (73)
    (1161, 1162, 20),  // adamant full helm (77)
    (1199, 1200, 20),  // adamant kiteshield (82)
    (1073, 1074, 20),  // adamant platelegs (86)
    (1123, 1124, 20),  // adamant platebody (88)
];
/// the target multipliers, in turn: a Smith with nothing under the targets that it can make works toward double them
const RAISE: [u32; 2] = [1, 2];
/// pieces a Smith banks before it hands a batch to the courier
pub const HAND_MIN: u32 = 10;
/// pieces a courier banks before it takes them to the Quartermaster
pub const RUN_MIN: u32 = 25;
/// a stock run (Varrock → Falador west → qm_in) not over by now is ended
const RUN_MAX: Duration = Duration::from_secs(15 * 60);
/// a Smith's notes withdrawn for the courier ride this long before a bank step puts them back
const HAND_HOLD: Duration = Duration::from_secs(5 * 60);

pub fn is_piece(o: u16) -> bool { STOCK.iter().any(|s| s.0 == o) }
pub fn is_cert(o: u16) -> bool { STOCK.iter().any(|s| s.1 == o) }
pub fn cert_of(o: u16) -> Option<u16> { STOCK.iter().find(|s| s.0 == o).map(|s| s.1) }
pub fn piece_of(cert: u16) -> Option<u16> { STOCK.iter().find(|s| s.1 == cert).map(|s| s.0) }
/// every stock obj and its note (what a courier keeps instead of dropping it)
pub fn objs() -> impl Iterator<Item = u16> { STOCK.iter().flat_map(|s| [s.0, s.1]) }

/// stock pieces in a bank, by obj
pub fn bank_counts(w: &World) -> HashMap<u16, u32> {
    STOCK.iter().map(|s| (s.0, w.bank.count(s.0))).filter(|(_, n)| *n > 0).collect()
}
/// stock certs held in the pack, as (cert, 0) loads (0 = the whole stack)
pub fn certs_held(w: &World) -> Vec<(u16, u32)> { STOCK.iter().filter(|s| w.inv.count(s.1) > 0).map(|s| (s.1, 0)).collect() }
pub fn has_certs(w: &World) -> bool { STOCK.iter().any(|s| w.inv.count(s.1) > 0) }

/// The stock of `obj` the fleet holds: the Quartermaster's bank plus what is on the way (the Smiths' and couriers' banks as
/// each last saw them, their packs, pieces and notes alike). Axes handed on to the Woodcutters have left it.
pub fn have(s: &Shared, obj: u16) -> u32 {
    let cert = cert_of(obj).unwrap_or(0);
    s.roster.iter().filter(|m| !m.retired && matches!(m.job, Job::Smith | Job::Carrier | Job::Quartermaster)).map(|m| {
        let bank = s.fleet.stock_seen.get(&m.name).and_then(|b| b.get(&obj)).copied().unwrap_or(0);
        let pack: u32 = s.live.get(&m.name).map_or(0, |l| l.inv.iter().filter(|(o, _)| *o == obj || *o == cert).map(|(_, n)| *n).sum());
        bank + pack
    }).sum()
}
/// what the Quartermaster's bank holds of `obj` (the stock proper)
pub fn in_bank(s: &Shared, obj: u16) -> u32 {
    s.roster.iter().filter(|m| m.job == Job::Quartermaster && !m.retired).filter_map(|m| s.fleet.stock_seen.get(&m.name)).map(|b| b.get(&obj).copied().unwrap_or(0)).sum()
}

/// The lowest Smithing level the stock's pieces of `bar` need (adamant: the med helm, 73; 1 for a bar the stock makes nothing of):
/// an anvil Smith under it gets none of that bar (fleet::smiths_bar)
pub fn bar_level(bar: u16) -> u8 {
    STOCK.iter().filter_map(|(o, _, _)| gear::get(*o)?.smith.as_ref().filter(|sm| sm.bar == Some(bar)).map(|sm| sm.level)).min().unwrap_or(1)
}
/// the stock's pieces under `t x mult` that a Smith of `level` can smith (by its menu): (how far below, x1000; STOCK index; piece)
fn under(level: u8, have: &dyn Fn(u16) -> u32, mult: u32) -> Vec<(u32, usize, &'static Gear)> {
    STOCK.iter().enumerate().filter_map(|(i, (o, _, t))| {
        let g = gear::get(*o)?;
        let sm = g.smith.as_ref()?;
        let (h, t) = (have(*o), t * mult);
        (h < t && sm.col > 0 && sm.level <= level && sm.bar.is_some()).then_some((h * 1000 / t, i, g))
    }).collect()
}
/// The stock's next piece for a Smith of `level`: of the pieces under target that it can smith from the bars it holds or
/// banks (`bars`), the one furthest below its target (ties: STOCK order, so axes first). With none, the same against the raised
/// targets (RAISE). With none of those and `xp` (the xp lead, fleet.rs xp_lead): the best-xp piece its bars make (`xp_piece`). None: nothing to make.
pub fn pick(level: u8, bars: &dyn Fn(u16) -> u32, have: &dyn Fn(u16) -> u32, xp: bool) -> Option<&'static Gear> { pick_with(level, bars, have, xp, &|_| true) }
/// `pick`, with the xp piece only from a bar the fleet holds over its reserves (`room`: xp_room)
pub fn pick_with(level: u8, bars: &dyn Fn(u16) -> u32, have: &dyn Fn(u16) -> u32, xp: bool, room: &dyn Fn(u16) -> bool) -> Option<&'static Gear> {
    pick_iron(level, bars, have, xp, room, false)
}
/// `pick_with`, and with `iron` (the Quartermaster holds an iron surplus: fleet.rs iron_in_surplus) the xp lead falls back to an iron
/// piece when no steel, mithril or adamant piece can be made for xp (`iron_piece`)
pub fn pick_iron(level: u8, bars: &dyn Fn(u16) -> u32, have: &dyn Fn(u16) -> u32, xp: bool, room: &dyn Fn(u16) -> bool, iron: bool) -> Option<&'static Gear> {
    RAISE.iter().find_map(|m| {
        under(level, have, *m).into_iter().filter(|(_, _, g)| g.smith.as_ref().is_some_and(|sm| sm.bar.is_some_and(|b| bars(b) >= sm.bars)))
            .min_by_key(|(r, i, _)| (*r, *i)).map(|(_, _, g)| g)
    }).or_else(|| if xp { xp_piece(level, &|b| if room(b) { bars(b) } else { 0 }).or_else(|| if iron { iron_piece(level, bars(crate::fleet::IRON_BAR)) } else { None }) } else { None })
}
/// Iron for xp (2026-12-16, backlog 50): the iron piece with the most bars a Smith of `level` makes from `bars` iron bars (the platebody,
/// 5; the xp is the same per bar for every piece, so the fewest actions). Not a stock piece: the Smith banks it like the steel xp pieces
/// (never handed on: `wanted` only knows STOCK), so it adds no courier load.
pub fn iron_piece(level: u8, bars: u32) -> Option<&'static Gear> {
    gear::all().filter(|g| g.smith.as_ref().is_some_and(|sm| sm.bar == Some(crate::fleet::IRON_BAR) && sm.col > 0 && sm.level <= level && sm.bars <= bars))
        .max_by(|a, b| (a.smith.as_ref().map(|s| s.bars)).cmp(&b.smith.as_ref().map(|s| s.bars)).then_with(|| b.key.cmp(&a.key)))
}
/// Iron bars the xp lead's Smith holds (pack, notes, bank) under which the courier brings it more: only while it holds fewer steel,
/// mithril and adamant bars than this (`lead_other`), so iron fills the gaps and never queues ahead of a bar the xp mode wants more
pub const IRON_GAP: u32 = 10;
/// The lead's xp bars (`xp_bars`' list) with iron appended last when the Quartermaster holds an iron surplus (`surplus`) and the lead holds
/// under IRON_GAP bars of the others (`lead_other`): the best xp first, iron the least, and only into an idle gap.
pub fn xp_bars_iron(mut v: Vec<(u16, u32)>, level: u8, surplus: bool, lead_other: u32) -> Vec<(u16, u32)> {
    if surplus && lead_other < IRON_GAP { if let Some(g) = iron_piece(level, u32::MAX) { v.push((crate::fleet::IRON_BAR, g.smith.as_ref().map_or(5, |sm| sm.bars))); } }
    v
}

// ---------------------------------------------------------------- xp mode (2026-11-26, backlog 13)
// The Smiths sat at 73-76 with every stock piece above its raised target: 8 of 12 gained nothing (measured 1.5k xp/h a Smith). Smithing
// xp is per bar (the content's xpperbar: steel 37.5, mithril 50, adamant 62.5), the same for every piece of a bar, so the xp is bar-limited
// and the one lead Smith (the anvil Smith with the most xp, under the top piece's level) smiths the best-xp piece its bars make, from the
// bars the fleet holds above XP_RESERVE. The pieces are stock pieces (one note slot a kind); they stay in the Smith's bank unless the
// Quartermaster's bank is short of them (`wanted`).
/// real xp a bar of each kind is worth at the anvil, in tenths (content smithing.struct xpperbar)
pub fn bar_xp(bar: u16) -> u32 {
    use crate::fleet::{ADAMANT_BAR, IRON_BAR, MITHRIL_BAR, STEEL_BAR};
    match bar { IRON_BAR => 250, STEEL_BAR => 375, MITHRIL_BAR => 500, ADAMANT_BAR => 625, _ => 0 }
}
/// bars the fleet keeps for the stock and the book before any goes to xp (steel kits are 12 bars, an adamant set 260)
pub const XP_RESERVE: [(u16, u32); 3] = [(crate::fleet::ADAMANT_BAR, 300), (crate::fleet::MITHRIL_BAR, 1000), (crate::fleet::STEEL_BAR, 4000)];
/// what the fleet keeps of `bar` before any is smithed for xp: XP_RESERVE plus the toll reserve (`toll`, toll.rs: the bars owed to the
/// Architect's Works, audit F3)
pub fn xp_keep(bar: u16, toll: u32) -> u32 { XP_RESERVE.iter().find(|(b, _)| *b == bar).map_or(0, |(_, k)| *k) + toll }
/// the xp lead may smith `bar` for xp: the fleet holds (`made`, every Smith's bars) more than it keeps
pub fn xp_room(bar: u16, made: u32, toll: u32) -> bool { XP_RESERVE.iter().any(|(b, _)| *b == bar) && made > xp_keep(bar, toll) }
/// the level of the stock's top piece: a Smith at it has nothing more to gain here
pub fn top_level() -> u8 {
    STOCK.iter().filter_map(|(o, _, _)| gear::get(*o)?.smith.as_ref().map(|sm| sm.level)).max().unwrap_or(99)
}
/// the stock piece of the best xp a Smith of `level` makes from `bars`: the bar worth most per bar, then the piece with the most bars
/// (fewest actions for the xp), then STOCK order
pub fn xp_piece(level: u8, bars: &dyn Fn(u16) -> u32) -> Option<&'static Gear> {
    STOCK.iter().enumerate().filter_map(|(i, (o, _, _))| {
        let g = gear::get(*o)?;
        let sm = g.smith.as_ref()?;
        let bar = sm.bar?;
        (sm.col > 0 && sm.level <= level && bars(bar) >= sm.bars && bar_xp(bar) > 0).then_some(((bar_xp(bar), sm.bars, std::cmp::Reverse(i)), g))
    }).max_by_key(|(k, _)| *k).map(|(_, g)| g)
}
/// The bars the lead Smith's xp work wants from the courier (anvil_short), best xp first: each bar with `made` (bars the Smiths hold
/// and bank, all of them) over its XP_RESERVE plus the toll reserve (`toll`, by bar) by a pack-full, with the bars of its biggest piece at `level`.
pub fn xp_bars(level: u8, made: &dyn Fn(u16) -> u32, toll: &dyn Fn(u16) -> u32) -> Vec<(u16, u32)> {
    let mut v: Vec<(u16, u32)> = XP_RESERVE.iter().filter(|(b, _)| made(*b) >= xp_keep(*b, toll(*b)) + 28).filter_map(|(b, _)| {
        let per = STOCK.iter().filter_map(|(o, _, _)| gear::get(*o)?.smith.as_ref().filter(|sm| sm.bar == Some(*b) && sm.col > 0 && sm.level <= level).map(|sm| sm.bars)).max()?;
        Some((*b, per))
    }).collect();
    v.sort_by_key(|(b, _)| std::cmp::Reverse(bar_xp(*b)));
    v
}
/// The Quartermaster's bank wants more of `obj` than it holds: below the raised targets (the xp pieces stay with the Smith otherwise)
pub fn wanted(s: &Shared, obj: u16) -> bool {
    STOCK.iter().find(|(o, _, _)| *o == obj).is_some_and(|(_, _, t)| in_bank(s, obj) < t * RAISE[RAISE.len() - 1])
}
/// The bars the stock wants at the anvils (the courier's bar runs, fleet.rs anvil_short): the bar of every piece under target
/// a Smith of `level` can make, furthest below target first, with its cost per piece (one entry per bar); then those of the
/// raised targets, so a bar the base targets want and nobody has yet (adamant) never stops the runs that keep the anvils busy.
pub fn bars_wanted(level: u8, have: &dyn Fn(u16) -> u32) -> Vec<(u16, u32)> {
    let mut out: Vec<(u16, u32)> = vec![];
    for m in RAISE {
        let mut v = under(level, have, m);
        v.sort_by_key(|(r, i, _)| (*r, *i));
        for (_, _, g) in v {
            let Some(sm) = g.smith.as_ref() else { continue };
            let Some(bar) = sm.bar else { continue };
            if !out.iter().any(|(b, _)| *b == bar) { out.push((bar, sm.bars)); }
        }
    }
    out
}

// ---------------------------------------------------------------- the Smith's side
/// what each Smith is smithing for the stock (the anvil menu click reads it, fleet.rs smith_ui)
static MAKING: LazyLock<Mutex<HashMap<String, u16>>> = LazyLock::new(Default::default);
pub fn set_making(smith: &str, obj: Option<u16>) {
    let mut m = MAKING.lock();
    match obj { Some(o) => { m.insert(smith.to_string(), o); } None => { m.remove(smith); } }
}
pub fn making(smith: &str) -> Option<&'static Gear> { MAKING.lock().get(smith).and_then(|o| gear::get(*o)) }
/// when a Smith last withdrew its pieces as notes for the courier
static HANDING: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// The Smith holds notes it withdrew for the courier recently: its bank steps keep them in the pack.
pub fn keep_certs(smith: &str) -> bool { HANDING.lock().get(smith).is_some_and(|t| t.elapsed() < HAND_HOLD) }
/// when a top-level Smith last withdrew bar notes for the xp lead (fleet.rs handback_bar): not again within BACK_REST
static BACK: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const BACK_REST: Duration = Duration::from_secs(120);
/// a bar hand-back withdraw is due (none in the last BACK_REST)
pub fn back_due(smith: &str) -> bool { BACK.lock().get(smith).is_none_or(|t| t.elapsed() >= BACK_REST) }
/// the withdraw step is issued: starts the BACK_REST clock
pub fn back_mark(smith: &str) { BACK.lock().insert(smith.to_string(), Instant::now()); }
/// A hand-over is due: HAND_MIN pieces or more banked that the Quartermaster wants (`wanted`), none held as notes, a courier stationed at the anvils, and no
/// withdraw in the last HAND_HOLD.
pub fn hand_due(smith: &str, w: &World, courier_here: bool, wanted: &dyn Fn(u16) -> bool) -> bool {
    w.bank_seen && courier_here && !has_certs(w) && !keep_certs(smith) && STOCK.iter().filter(|s| wanted(s.0)).map(|s| w.bank.count(s.0)).sum::<u32>() >= HAND_MIN
}
/// The withdraw step of a hand-over (at the booth): every banked piece out noted; starts the HAND_HOLD clock.
pub fn hand_ops(smith: &str, w: &World, wanted: &dyn Fn(u16) -> bool) -> Vec<BankOp> {
    HANDING.lock().insert(smith.to_string(), Instant::now());
    STOCK.iter().filter(|s| wanted(s.0) && w.bank.count(s.0) > 0).map(|s| BankOp::Withdraw { obj: s.0, got: s.1, noted: true, min: 1 }).collect()
}
/// A Smith holding stock notes at the anvils with a courier stationed there: (the courier, the load). The think runs the
/// ware_in desk with it (`desk::partner_tick`), as for the book's wares.
pub fn handover(smith: &str, w: &World, sh: &Arc<Mutex<Shared>>) -> Option<(String, Vec<(u16, u32)>)> {
    // (in the window the notes have left the pack for the offer: count them there, or the hand-over ends mid-trade and nobody
    // accepts; every ware_in window sat 20 s to the watchdog, 2026-11-25)
    let offered = |c: u16| if crate::army::in_trade(w) { w.trade_mine.count(c) } else { 0 };
    let mut load: Vec<(u16, u32)> = STOCK.iter().filter(|s| w.inv.count(s.1) + offered(s.1) > 0).map(|s| (s.1, 0)).collect();
    // (a top-level Smith's bar notes back to the xp lead, fleet.rs handback_give)
    if let Some(b) = { let s = sh.lock(); crate::fleet::handback_give(&s, smith, &|c| w.inv.count(c) + offered(c)) } { load.push(b); }
    if load.is_empty() { return None; }
    let spec = crate::supply::ware_desk();
    if !w.pos().is_some_and(|(x, z, l)| l == 0 && (x - spec.at.0).abs().max((z - spec.at.1).abs()) <= spec.radius) { return None; }
    let owner = crate::supply::station_courier(&sh.lock())?;
    OFFER.lock().insert(smith.to_string(), (Instant::now(), load.clone()));
    Some((owner, load))
}
/// each Smith's stock-note load as its last hand-over think saw it (pack + offer): the courier's side reads it while the notes sit
/// in the window, where the Smith's live pack no longer shows them
static OFFER: LazyLock<Mutex<HashMap<String, (Instant, Vec<(u16, u32)>)>>> = LazyLock::new(Default::default);

/// The courier's side of the ware_in desk for a Smith handing stock notes (owner load: every stock note it holds)
pub fn ware_load(s: &Shared, partner: &str) -> Option<Vec<(u16, u32)>> {
    if !s.roster.iter().any(|m| m.name == partner && m.job == Job::Smith) { return None; }
    let l = s.live.get(partner)?;
    let mut v: Vec<(u16, u32)> = STOCK.iter().filter(|st| l.inv.iter().any(|(o, n)| *o == st.1 && *n > 0)).map(|st| (st.1, 0)).collect();
    v.extend(crate::fleet::handback_give(s, partner, &|c| l.inv.iter().filter(|(o, _)| *o == c).map(|(_, n)| *n).sum()));
    if !v.is_empty() { return Some(v); }
    // (mid-window: the notes are in its offer; its hand-over think said so within the last 30 s)
    OFFER.lock().get(partner).filter(|(t, v)| t.elapsed() < Duration::from_secs(30) && !v.is_empty()).map(|(_, v)| v.clone())
}
/// The Quartermaster's side of qm_in for a courier's stock notes
pub fn qm_load(s: &Shared, partner: &str) -> Vec<(u16, u32)> {
    if !s.roster.iter().any(|m| m.name == partner && m.job == Job::Carrier) { return vec![]; }
    let Some(l) = s.live.get(partner) else { return vec![] };
    STOCK.iter().filter(|st| l.inv.iter().any(|(o, n)| *o == st.1 && *n > 0)).map(|st| (st.1, 0)).collect()
}

// ---------------------------------------------------------------- the courier's side
/// couriers on a stock run → when it started
static RUN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
pub fn on_run(name: &str) -> bool { RUN.lock().get(name).is_some_and(|t| t.elapsed() < RUN_MAX) }
fn end_run(name: &str) { RUN.lock().remove(name); }
/// The courier's stock errands (courier.rs ware_plan, with no book wares to deliver): notes from the Smiths into the Varrock
/// west bank; with RUN_MIN banked, the run to the Quartermaster (withdraw noted at Falador west, then stand at qm_in: the think
/// runs the desk). `bank_near_station`: the nearest bank's step, when the courier stands at the anvils. None: nothing to do.
pub fn courier_plan(m: &Member, w: &World, at_station: bool, bank: &dyn Fn(Vec<BankOp>) -> Option<Vec<Action>>, note: &dyn Fn(&str)) -> Option<Vec<Action>> {
    let qm = crate::fleet::sites().qm();
    let held = has_certs(w);
    let running = on_run(&m.name);
    // (notes held at the anvils go in before any axe run: stock_errand asks axe_plan first)
    if !running { RUN.lock().remove(&m.name); }
    // 1. the origin bank: notes from the Smiths go in at Varrock west (deposit un-notes them)
    if held && !running && at_station {
        note("banking the Smiths' stock notes at Varrock west");
        return bank(STOCK.iter().filter(|s| w.inv.count(s.1) > 0).map(|s| BankOp::DepositAll(s.1)).collect());
    }
    let banked: u32 = if w.bank_seen { STOCK.iter().map(|s| w.bank.count(s.0)).sum() } else { 0 };
    if !running && !held && banked < RUN_MIN { return None; }
    if !running { RUN.lock().insert(m.name.clone(), Instant::now()); }
    let at_qm = w.pos().is_some_and(|(x, z, l)| l == 0 && z < 6400 && (x - qm.0).abs().max((z - qm.1).abs()) <= 4);
    if !at_qm {
        note(&format!("stock run: {} pieces to the Quartermaster", banked + certs_held(w).len() as u32));
        return Some(vec![Action::Travel(Goal::near(0, qm.0, qm.1, 3))]);
    }
    // 2. the destination bank: everything out noted, then stand at qm_in (the think hands it in)
    if !held && banked > 0 {
        return Some(vec![Action::BankOps { booth: crate::fleet::sites().booth(), ops: STOCK.iter().filter(|s| w.bank.count(s.0) > 0).map(|s| BankOp::Withdraw { obj: s.0, got: s.1, noted: true, min: 1 }).collect(), timeout: 60 }]);
    }
    if held { note("stock run: handing the notes in at qm_in"); return Some(vec![]); }
    end_run(&m.name);
    None
}

// ---------------------------------------------------------------- mithril axes to the Woodcutters (pod swarm-wood)
// Decision Q6 (2026-11-25): Woodcutters' bronze axes are upgraded from the stock. The Woodcutters and their Cutler run in another
// pod, and desks don't cross pods (supply.rs tools), so the one cross-pod step is a drop: a courier drops a batch of axes on the
// Cutler's tile (the knife spot, where the Cutler already takes every knife that appears), the Cutler takes what its Woodcutters
// lack, and the courier takes the rest back before they vanish. The Cutler hands them out at its knife desk (fleet.rs).
pub const MITHRIL_AXE: u16 = 1355;
/// axes a courier drops at a time
const AXE_DROP: u32 = 10;
/// others see a dropped obj 100 ticks after the drop (engine World.ts reveal) and it lies 300 ticks in all (drop.rs2:
/// lootdrop_duration 200 x 1.5): the Cutler takes them from 60 s on, and what's left at RECLAIM goes back in the courier's pack
const RECLAIM: Duration = Duration::from_secs(150);
/// a run whose drop the Cutler took none of (full, or every Woodcutter has one): no axe run for this long
const CUTLER_REST: Duration = Duration::from_secs(60 * 60);
const AXE_RUN_MAX: Duration = Duration::from_secs(15 * 60);
struct AxeRun { since: Instant, dropped: Option<(Instant, u32)> }
static AXE_RUN: LazyLock<Mutex<HashMap<String, AxeRun>>> = LazyLock::new(Default::default);
static CUTLER_FULL: Mutex<Option<Instant>> = Mutex::new(None);
/// axes the Cutler took (since start)
static AXES_GIVEN: Mutex<u64> = Mutex::new(0);
pub fn axe_run(name: &str) -> bool { AXE_RUN.lock().get(name).is_some_and(|r| r.since.elapsed() < AXE_RUN_MAX) }
fn cutler_resting() -> bool { CUTLER_FULL.lock().is_some_and(|t| t.elapsed() < CUTLER_REST) }
/// The courier's axe run: at the anvils with mithril axes banked (and no other courier on one), take AXE_DROP out, walk up to the
/// knife spot, drop them, wait RECLAIM, take back what's left. None: no run.
pub fn axe_plan(m: &Member, w: &World, sh: &Arc<Mutex<Shared>>, at_station: bool, bank: &dyn Fn(Vec<BankOp>) -> Option<Vec<Action>>, note: &dyn Fn(&str)) -> Option<Vec<Action>> {
    if has_certs(w) && !axe_run(&m.name) { return None; } // (the notes are banked first: courier_plan)
    let (lvl, x, z) = crate::fleet::KNIFE_SPOT;
    let held = w.inv.count(MITHRIL_AXE);
    let at_spot = w.pos().is_some_and(|p| p.2 == lvl && w.dist(x, z) == 0);
    let on_ground = w.objs.get(&(x, z)).map_or(0, |v| v.iter().filter(|(o, _)| *o == MITHRIL_AXE).count() as u32);
    let mut runs = AXE_RUN.lock();
    runs.retain(|_, r| r.since.elapsed() < AXE_RUN_MAX);
    let Some(run) = runs.get_mut(&m.name) else {
        // start: banked axes, room, the Cutler not resting, nobody else on a run
        let banked = if w.bank_seen { w.bank.count(MITHRIL_AXE) } else { 0 };
        if !at_station || banked == 0 || held > 0 || cutler_resting() || !runs.is_empty() || w.free_slots() < 2 { return None; }
        let n = banked.min(AXE_DROP).min(w.free_slots() as u32 - 1);
        runs.insert(m.name.clone(), AxeRun { since: Instant::now(), dropped: None });
        drop(runs);
        note(&format!("axe run: {n} mithril axes out of the bank for the Cutler"));
        sh.lock().event(format!("{}: STOCK axe run: {n} mithril axes for the Cutler", m.name));
        return bank(vec![BankOp::WithdrawN { obj: MITHRIL_AXE, n }]);
    };
    match run.dropped {
        None if held == 0 => { runs.remove(&m.name); None }
        None if !at_spot => { drop(runs); note(&format!("axe run: {held} mithril axes to the Cutler's spot")); Some(vec![Action::Travel(Goal::near(lvl, x, z, 0))]) }
        None => {
            run.dropped = Some((Instant::now(), held));
            drop(runs);
            note(&format!("axe run: dropping {held} mithril axes for the Cutler"));
            let keep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != MITHRIL_AXE).collect();
            Some(vec![Action::Drop { keep }])
        }
        Some((t, n)) if t.elapsed() < RECLAIM => { drop(runs); note(&format!("axe run: {n} dropped, {on_ground} still down; waiting for the Cutler")); Some(vec![]) }
        Some((_, n)) => {
            // what's still down is ours again (the dropper sees and takes its own drop)
            if on_ground > 0 && at_spot && w.free_slots() > 0 { drop(runs); return Some(vec![Action::TakeObj { x, z, obj: MITHRIL_AXE, timeout: 10 }]); }
            let given = n.saturating_sub(held);
            runs.remove(&m.name);
            drop(runs);
            *AXES_GIVEN.lock() += given as u64;
            if given == 0 { *CUTLER_FULL.lock() = Some(Instant::now()); }
            let t = format!("axe run over: the Cutler took {given} of {n}{}", if given == 0 { "; no axe run for an hour" } else { "" });
            note(&t);
            sh.lock().event(format!("{}: STOCK {t}", m.name));
            None
        }
    }
}
pub fn axes_given() -> u64 { *AXES_GIVEN.lock() }

/// status JSON (fleet status → `stock`): per piece, the Quartermaster's bank, the fleet's stock and the target
pub fn status(s: &Shared) -> serde_json::Value {
    let pieces: serde_json::Map<String, serde_json::Value> = STOCK.iter().map(|(o, _, t)| {
        (gear::get(*o).map(|g| g.key.clone()).unwrap_or_else(|| o.to_string()), serde_json::json!({ "bank": in_bank(s, *o), "have": have(s, *o), "target": t }))
    }).collect();
    let bank: u32 = STOCK.iter().map(|(o, _, _)| in_bank(s, *o)).sum();
    serde_json::json!({ "pieces": pieces, "bank_total": bank, "runs": RUN.lock().keys().collect::<Vec<_>>(),
        "axes": { "given": axes_given(), "runs": AXE_RUN.lock().keys().collect::<Vec<_>>(), "cutler_resting": cutler_resting() } })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stock_piece_is_smithable_and_noted_next_door() {
        for (o, c, t) in STOCK {
            let g = gear::get(*o).unwrap_or_else(|| panic!("{o} not in gear.json"));
            let sm = g.smith.as_ref().unwrap_or_else(|| panic!("{} has no anvil recipe", g.key));
            assert!(sm.col > 0 && sm.bar.is_some(), "{}: menu position", g.key);
            assert_eq!(*c, *o + 1, "{}: cert", g.key);
            assert!(*t > 0);
            assert!(gear::get(*c).is_none(), "a note is no gear");
        }
    }

    #[test]
    fn pick_follows_bars_level_and_the_furthest_below_target() {
        let steel = crate::fleet::STEEL_BAR; let mith = crate::fleet::MITHRIL_BAR;
        let none = |_: u16| 0u32;
        // steel only: the first steel piece under target (all at 0: STOCK order)
        let g = pick(70, &|b| if b == steel { 50 } else { 0 }, &none, false).unwrap();
        assert_eq!(g.key, "steel_scimitar");
        // both bars: the axe first (tools beat armour)
        assert_eq!(pick(70, &|_| 50, &none, false).unwrap().key, "mithril_axe");
        // the axe at target: the next furthest below
        let have = |o: u16| if o == 1355 { 20 } else if o == 1325 { 30 } else { 0 };
        assert_eq!(pick(70, &|_| 50, &have, false).unwrap().key, "steel_full_helm");
        // too few bars for a platebody (5) when only platebodies are left
        let full = |o: u16| if o == 1119 { 0 } else { 999 };
        assert!(pick(70, &|_| 4, &full, false).is_none());
        assert_eq!(pick(70, &|_| 5, &full, false).unwrap().key, "steel_platebody");
        // a Smith under 68 never makes a mithril platebody
        let only_mith_body = |o: u16| if o == 1121 { 0 } else { 999 };
        assert!(pick(66, &|b| if b == mith { 50 } else { 0 }, &only_mith_body, false).is_none());
        assert_eq!(pick(68, &|b| if b == mith { 50 } else { 0 }, &only_mith_body, false).unwrap().key, "mithril_platebody");
        // everything at target: nothing (no iron for xp)
        assert!(pick(99, &|_| 999, &|_| 999, false).is_none());
    }

    /// slice 4: adamant pieces by level (med helm 73, scimitar 75; the armour waits for 77-88), from adamant bars only
    #[test]
    fn adamant_pieces_by_level() {
        let addy = crate::fleet::ADAMANT_BAR;
        let only_addy = |b: u16| if b == addy { 10 } else { 0 };
        let none = |_: u16| 0u32;
        assert!(pick(72, &only_addy, &none, false).is_none(), "no adamant piece under 73");
        assert_eq!(pick(73, &only_addy, &none, false).unwrap().key, "adamant_med_helm");
        assert_eq!(pick(75, &only_addy, &none, false).unwrap().key, "adamant_scimitar", "STOCK order at a tie");
        let scims = |o: u16| if o == 1331 { 15 } else { 0 };
        assert_eq!(pick(75, &only_addy, &scims, false).unwrap().key, "adamant_med_helm", "the scimitars half way: the helm is further below");
        assert_eq!(pick(99, &only_addy, &|o| if [1331u16, 1145].contains(&o) { 999 } else { 0 }, false).unwrap().key, "adamant_full_helm");
        assert_eq!(bar_level(addy), 73);
        assert_eq!(bar_level(crate::fleet::IRON_BAR), 1, "no iron piece in the stock");
        assert!(bars_wanted(75, &|o| if is_piece(o) && gear::get(o).unwrap().key.starts_with("adamant") { 0 } else { 999 })[0] == (addy, 2));
    }

    /// with nothing under target it can make, a Smith works toward double the targets (RAISE), and the courier's bar list carries
    /// those bars after the base targets' (adamant first while it is short)
    #[test]
    fn raised_targets_when_all_are_met() {
        let (steel, mith, addy) = (crate::fleet::STEEL_BAR, crate::fleet::MITHRIL_BAR, crate::fleet::ADAMANT_BAR);
        let at_target = |o: u16| STOCK.iter().find(|s| s.0 == o).map_or(0, |s| s.2);
        // every target met: the furthest below double (all at half of it: STOCK order, the axe)
        assert_eq!(pick(70, &|_| 50, &at_target, false).unwrap().key, "mithril_axe");
        let steel_only = |b: u16| if b == steel { 50 } else { 0 };
        assert_eq!(pick(70, &steel_only, &at_target, false).unwrap().key, "steel_scimitar");
        // the adamant scimitar short but no adamant bar: the 75 smiths steel toward the raised targets meanwhile
        let addy_short = |o: u16| if o == 1331 { 0 } else { at_target(o) };
        assert_eq!(pick(75, &steel_only, &addy_short, false).unwrap().key, "steel_scimitar");
        assert_eq!(bars_wanted(75, &addy_short), vec![(addy, 2), (mith, 1), (steel, 2)]);
        // double met: nothing (no iron for xp)
        assert!(pick(99, &|_| 999, &|o| 2 * at_target(o), false).is_none());
        assert!(bars_wanted(99, &|o| 2 * at_target(o)).is_empty());
    }

    #[test]
    fn bars_wanted_by_need() {
        let (steel, mith) = (crate::fleet::STEEL_BAR, crate::fleet::MITHRIL_BAR);
        assert_eq!(bars_wanted(70, &|_| 0), vec![(mith, 1), (steel, 2)]);
        // the axes stocked: steel is furthest below
        let have = |o: u16| if o == 1355 { 20 } else if [1329u16, 1159, 1197, 1071, 1121].contains(&o) { 10 } else { 0 };
        assert_eq!(bars_wanted(70, &have)[0].0, steel);
        assert!(bars_wanted(99, &|_| 999).is_empty());
    }

    #[test]
    fn have_counts_banks_packs_and_notes() {
        let mut s = Shared::default();
        for (n, j) in [("Ada Smith", Job::Quartermaster), ("Bo Smith", Job::Smith), ("Tia Turner", Job::Carrier), ("Wes Hewer", Job::Woodcutter)] {
            s.roster.push(Member { name: n.into(), job: j, stage: 0, retired: false, site: None, anvil: None });
        }
        s.fleet.stock_seen.insert("Ada Smith".into(), [(1119, 7)].into_iter().collect());
        s.fleet.stock_seen.insert("Bo Smith".into(), [(1119, 3)].into_iter().collect());
        s.live.insert("Tia Turner".into(), crate::army::Live { inv: vec![(1120, 5)], ..Default::default() });
        s.live.insert("Wes Hewer".into(), crate::army::Live { inv: vec![(1119, 1)], ..Default::default() });
        assert_eq!(have(&s, 1119), 15, "QM 7 + Smith's bank 3 + courier's 5 notes; a Woodcutter's is not stock");
        assert_eq!(in_bank(&s, 1119), 7);
        assert_eq!(qm_load(&s, "Tia Turner"), vec![(1120, 0)]);
        assert!(qm_load(&s, "Bo Smith").is_empty(), "the Quartermaster takes stock notes from couriers only");
        assert!(ware_load(&s, "Tia Turner").is_none());
    }

    /// the courier's axe run (one at a time): out of the bank at the anvils, up to the knife spot, dropped there
    #[test]
    fn axe_run_steps() {
        let sh = Arc::new(Mutex::new(Shared::default()));
        let m = Member { name: "Zz Axer".into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None };
        let bank = |ops: Vec<BankOp>| Some(vec![Action::BankOps { booth: (2213, 3186, 3436), ops, timeout: 60 }]);
        let mut w = World::default();
        w.me.pos = Some((3188, 3430, 0));
        w.inv.slots = vec![Some((995, 100)), None, None, None, None, None];
        w.bank_seen = true;
        w.bank.slots = vec![Some((MITHRIL_AXE, 30))];
        assert!(axe_plan(&m, &w, &sh, false, &bank, &|_| {}).is_none(), "starts at the anvils only");
        let v = axe_plan(&m, &w, &sh, true, &bank, &|_| {}).unwrap();
        assert!(matches!(&v[0], Action::BankOps { ops, .. } if matches!(ops[0], BankOp::WithdrawN { obj: MITHRIL_AXE, n: 10 })), "AXE_DROP of the 30 banked: {v:?}");
        assert!(axe_run("Zz Axer"));
        w.inv.slots = vec![Some((995, 100)), Some((MITHRIL_AXE, 1)), Some((MITHRIL_AXE, 1))];
        let v = axe_plan(&m, &w, &sh, false, &bank, &|_| {}).unwrap();
        assert!(matches!(&v[0], Action::Travel(_)), "{v:?}");
        let (l, x, z) = crate::fleet::KNIFE_SPOT;
        w.me.pos = Some((x, z, l));
        let v = axe_plan(&m, &w, &sh, false, &bank, &|_| {}).unwrap();
        assert!(matches!(&v[0], Action::Drop { keep } if keep == &vec![995]), "{v:?}");
        w.inv.slots = vec![Some((995, 100))];
        assert!(matches!(axe_plan(&m, &w, &sh, false, &bank, &|_| {}), Some(v) if v.is_empty()), "waits for the Cutler");
    }

    /// mid-window the Smith's notes sit in its offer, not its pack: the hand-over still holds (the courier's turn needs it)
    #[test]
    fn handover_counts_the_offer() {
        let mut s = Shared::default();
        s.fleet.stock.insert(crate::fleet::CERT_IRON, 1_000_000); // (no iron shipper: every Carrier is an armour courier)
        s.roster.push(Member { name: "Zz Courier".into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None });
        let spec = crate::supply::ware_desk();
        s.live.insert("Zz Courier".into(), crate::army::Live { online: true, pos: Some((spec.at.0, spec.at.1, 0)), inv: vec![(995, 10)], ..Default::default() });
        let sh = Arc::new(Mutex::new(s));
        let mut w = World::default();
        w.me.pos = Some((spec.at.0, spec.at.1 - 4, 0));
        w.inv.slots = vec![Some((1120, 5)), Some((2347, 1))];
        assert_eq!(handover("Zz Smith1", &w, &sh), Some(("Zz Courier".to_string(), vec![(1120, 0)])));
        w.inv.slots = vec![Some((2347, 1))];
        w.trade_mine.slots = vec![Some((1120, 5))];
        w.main_if = Some(crate::ids::IF_TRADEMAIN);
        assert_eq!(handover("Zz Smith1", &w, &sh), Some(("Zz Courier".to_string(), vec![(1120, 0)])), "in the window");
        w.main_if = None;
        assert_eq!(handover("Zz Smith1", &w, &sh), None, "a stale offer outside a trade is nothing");
        // the courier's side, while the notes sit in the window (the Smith's live pack shows none)
        let mut s = sh.lock();
        s.roster.push(Member { name: "Zz Smith1".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) });
        s.live.insert("Zz Smith1".into(), crate::army::Live { inv: vec![(2347, 1)], ..Default::default() });
        assert_eq!(ware_load(&s, "Zz Smith1"), Some(vec![(1120, 0)]));
    }

    #[test]
    fn smith_hands_over_from_ten_banked_with_a_courier_here() {
        let mut w = World::default();
        w.bank_seen = true;
        w.bank.slots = vec![Some((1119, 6)), Some((1325, 3))];
        assert!(!hand_due("Zz Test1", &w, true, &|_| true), "9 banked");
        w.bank.slots.push(Some((1157, 1)));
        assert!(!hand_due("Zz Test1", &w, false, &|_| true), "no courier at the anvils");
        assert!(hand_due("Zz Test1", &w, true, &|_| true));
        let ops = hand_ops("Zz Test1", &w, &|_| true);
        assert_eq!(ops.len(), 3);
        assert!(matches!(ops[0], BankOp::Withdraw { obj: 1325, got: 1326, noted: true, .. }));
        assert!(keep_certs("Zz Test1"));
        assert!(!hand_due("Zz Test1", &w, true, &|_| true), "once per HAND_HOLD");
        w.inv.slots = vec![Some((1120, 6))];
        assert_eq!(certs_held(&w), vec![(1120, 0)]);
    }

    /// backlog 13: with every piece at its raised target the lead Smith smiths the best-xp piece its bars make (the dearest bar, then the
    /// biggest piece); anyone else makes nothing
    #[test]
    fn xp_mode_picks_the_best_xp_per_bar_then_the_biggest_piece() {
        let (steel, mith, addy) = (crate::fleet::STEEL_BAR, crate::fleet::MITHRIL_BAR, crate::fleet::ADAMANT_BAR);
        let full = |o: u16| 2 * STOCK.iter().find(|s| s.0 == o).unwrap().2;
        let steel_only = |b: u16| if b == steel { 99 } else { 0 };
        assert!(pick(76, &steel_only, &full, false).is_none(), "everyone else idles at the raised targets");
        assert_eq!(pick(76, &steel_only, &full, true).unwrap().key, "steel_platebody", "5 bars an action");
        assert!(pick(76, &steel_only, &full, true).unwrap().smith.as_ref().unwrap().bars == 5);
        // a mithril bar is worth more than a steel bar: the mithril body (68) over the steel one
        assert_eq!(pick(76, &|b| if b == steel || b == mith { 99 } else { 0 }, &full, true).unwrap().key, "mithril_platebody");
        // adamant (62.5 an bar) is the dearest: at 76 the biggest adamant piece is the scimitar (2 bars) or the med helm (1): the scimitar
        assert_eq!(pick(76, &|_| 99, &full, true).unwrap().key, "adamant_scimitar");
        assert_eq!(pick(88, &|_| 99, &full, true).unwrap().key, "adamant_platebody");
        // too few bars of the dear kind: the next kind
        assert_eq!(pick(76, &|b| if b == addy { 1 } else { 99 }, &full, true).unwrap().key, "adamant_med_helm");
        assert_eq!(pick(76, &|b| if b == addy { 0 } else { 99 }, &full, true).unwrap().key, "mithril_platebody");
        // the targets still come first: an under-target piece beats the xp piece
        assert_eq!(pick(76, &steel_only, &|o| if o == 1325 { 0 } else { full(o) }, true).unwrap().key, "steel_scimitar");
        assert!(top_level() == 88);
    }

    /// the courier's bars for xp: only what the fleet holds over the reserve (a pack-full over), the dearest bar first
    #[test]
    fn xp_bars_keep_the_reserve() {
        let (steel, mith, addy) = (crate::fleet::STEEL_BAR, crate::fleet::MITHRIL_BAR, crate::fleet::ADAMANT_BAR);
        let n = |s: u32, m: u32, a: u32| move |b: u16| if b == steel { s } else if b == mith { m } else if b == addy { a } else { 0 };
        let none = |_: u16| 0;
        assert_eq!(xp_bars(76, &n(33_000, 2_300, 150), &none), vec![(mith, 5), (steel, 5)], "mithril 1000 kept, adamant 300 kept");
        assert_eq!(xp_bars(76, &n(4_020, 1_020, 0), &none), vec![], "a pack-full over the reserve, not less");
        assert_eq!(xp_bars(76, &n(4_028, 0, 400), &none), vec![(addy, 2), (steel, 5)], "adamant at 76: the scimitar (2 bars)");
        assert_eq!(xp_bars(72, &n(0, 0, 400), &none), vec![], "no adamant piece under 73");
        // the toll reserve (toll.rs, audit F3) adds to XP_RESERVE: 13,100 steel owed keeps 17,100 out of xp
        let tolls = move |b: u16| if b == steel { 13_100 } else { 0 };
        assert_eq!(xp_bars(76, &n(17_120, 2_300, 0), &tolls), vec![(mith, 5)], "steel under 4,000 + 13,100 + a pack: none for xp");
        assert_eq!(xp_bars(76, &n(17_128, 2_300, 0), &tolls), vec![(mith, 5), (steel, 5)]);
    }

    /// the xp lead's own bars: an xp piece only from a bar the fleet holds over XP_RESERVE + the toll reserve
    #[test]
    fn xp_room_keeps_the_toll_reserve() {
        let (steel, mith) = (crate::fleet::STEEL_BAR, crate::fleet::MITHRIL_BAR);
        assert!(xp_room(steel, 4_001, 0));
        assert!(!xp_room(steel, 4_001, 13_100), "owed to the Architect");
        assert!(xp_room(steel, 17_101, 13_100));
        assert!(!xp_room(crate::fleet::IRON_BAR, 99_999, 0), "never iron for xp");
        let full = |_: u16| 999;
        let room_mith_only = |b: u16| b == mith;
        assert_eq!(pick_with(76, &|b| if b == steel || b == mith { 99 } else { 0 }, &full, true, &room_mith_only).unwrap().key, "mithril_platebody");
        assert!(pick_with(76, &|b| if b == steel { 99 } else { 0 }, &full, true, &room_mith_only).is_none(), "steel reserved: no xp piece");
    }

    /// backlog 50: iron for xp only in an iron surplus, and only when no steel, mithril or adamant piece can be made for xp
    #[test]
    fn iron_for_xp_only_in_a_surplus_with_no_other_bar() {
        let (steel, mith, iron) = (crate::fleet::STEEL_BAR, crate::fleet::MITHRIL_BAR, crate::fleet::IRON_BAR);
        let full = |_: u16| 999;
        let bars = |b: u16| if b == iron || b == steel || b == mith { 99 } else { 0 };
        let all_room = |_: u16| true;
        let none_room = |_: u16| false; // (steel and mithril under their reserves)
        assert_eq!(pick_iron(76, &bars, &full, true, &all_room, true).unwrap().key, "mithril_platebody", "a bar with xp room comes first");
        assert_eq!(pick_iron(76, &|b| if b == steel { 99 } else { 0 }, &full, true, &|b| b == steel, true).unwrap().key, "steel_platebody");
        assert_eq!(pick_iron(76, &bars, &full, true, &none_room, true).unwrap().key, "iron_platebody", "no other bar to smith: iron");
        assert!(pick_iron(76, &bars, &full, true, &none_room, false).is_none(), "no surplus: never iron for xp");
        assert!(pick_iron(76, &bars, &full, false, &none_room, true).is_none(), "only the xp lead");
        assert_ne!(pick_iron(76, &|b| if b == iron { 4 } else { 0 }, &full, true, &none_room, true).unwrap().key, "iron_platebody", "under a platebody's 5 bars: a smaller piece");
        assert_eq!(pick_iron(76, &|b| if b == iron { 5 } else { 0 }, &full, true, &none_room, true).unwrap().key, "iron_platebody");
        assert!(pick_iron(20, &|b| if b == iron { 99 } else { 0 }, &full, true, &none_room, true).unwrap().smith.as_ref().unwrap().bars < 5, "at 20: no platebody (33)");
        // the lead's bar list: iron last, and only in a surplus and with its other bars under IRON_GAP
        let base = vec![(steel, 5u32)];
        assert_eq!(xp_bars_iron(base.clone(), 76, true, 0), vec![(steel, 5), (iron, 5)]);
        assert_eq!(xp_bars_iron(base.clone(), 76, false, 0), base, "no surplus");
        assert_eq!(xp_bars_iron(base.clone(), 76, true, IRON_GAP), base, "the lead has steel to smith");
        assert_eq!(xp_bars_iron(vec![], 76, true, IRON_GAP - 1), vec![(iron, 5)]);
    }

    /// stock pieces only go to the Quartermaster while its bank is under the raised targets (the xp pieces stay in the Smith's bank)
    #[test]
    fn hand_over_counts_only_wanted_pieces() {
        let mut w = World::default();
        w.bank_seen = true;
        w.bank.slots = vec![Some((1119, 500))]; // 500 steel platebodies from xp
        assert!(!hand_due("Zz Test9", &w, true, &|o| o != 1119), "the Quartermaster has enough of them");
        assert!(hand_due("Zz Test9", &w, true, &|_| true));
        w.bank.slots.push(Some((1325, 12)));
        assert!(hand_due("Zz Test9", &w, true, &|o| o != 1119));
        let ops = hand_ops("Zz Test9", &w, &|o| o != 1119);
        assert_eq!(ops.len(), 1);
        assert!(matches!(ops[0], BankOp::Withdraw { obj: 1325, .. }));
    }
}
