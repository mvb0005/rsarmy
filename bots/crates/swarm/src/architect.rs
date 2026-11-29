//! The Architect's delivery desk (docs/factions/WORKS.md "Delivery"; Season 1). The account `Architect` (in-game name
//! exactly that: "The Architect" is 13 characters, over the 12 limit) stands at the north end of the Edgeville bank room
//! and takes every trade offered to it, whatever the items, noted or not, in any quantity. Everything it receives goes
//! straight into its bank (bank to bank: the houses withdraw at their own seat/bank, the bank is per account).
//!
//! It is a `desk::Flow::ToOwner` desk with the `desk::ANY` load: the guards of the desk module (one op per side, the
//! window gap, success = the owner's items rose after "Accepted trade.", benching, timeout) all apply. Differences from
//! the in-process desks:
//! - the givers are in other pods (Greenwardens in `swarm-wood`, the Altar in `swarm-rc`, ...), so no queue is shared:
//!   the Architect enqueues whoever sends it a trade request and is in view (`w.others`), mirroring their pid and
//!   in-view state into `Shared.live` (foreign names only), and answers in the order the requests arrive. A giver
//!   asks, and re-asks every 4 s (1.2 s after "busy"), like `handover` givers; the first request heard after a trade
//!   ends is the next trade.
//! - it refuses nothing: an item no open Work asks for is accepted and logged as a gift (the user may play this
//!   account and hand things over by hand).
//! - a giver may name the Work its delivery counts against with a private message, `for <work words>` (deliver.rs);
//!   the claim is stamped on the next trade with that giver (within CLAIM_TTL).
//! - **The tally** is what the Architect's own client saw: after "Accepted trade." the per-item rise of its inventory,
//!   one JSON line per completed trade in `.tui/architect-tally.jsonl` (the pod's volume: durable across deploys).
//!   `bots/tools/works.py sync` reads it. Line: `{"at","partner","work"?,"ticks","items":[{"obj","item","noted","toll","n"}]}`.
//! - idle with items in the pack it banks everything, then walks back to its stand; between two turns it banks too once
//!   fewer than BANK_FREE slots are free (a line of givers kept it busy until its pack was full, audit F6).
//! - the Work claims (PMs) persist in `.tui/architect-claims.json` (RSARMY_CLAIMS), so a reload between a PM and its trade
//!   keeps the claim (audit F6). A second login on this account
//!   (the user playing it) simply fails; the swarm's login retry backs off, so the bot is a polite guest.
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::Duration;

use rs_proto::chat::norm_name;

use crate::army::{Live, Shared};
use crate::desk::{self, DeskCtl, DeskSpec, Flow, Requeue, ANY};
use crate::exec::{Action, BankOp, Exec};
use crate::net::Out;
use crate::world::World;

/// the account's in-game name
pub const ACCOUNT: &str = "Architect";
/// the north end of the Edgeville bank room: 6 tiles from the RC army's desk at (3094,3491) and 6 from the nearest booth
pub const STAND: (i32, i32) = (3092, 3497);
/// the booth it banks at (fleet::BANKS[3], Edgeville)
pub const BOOTH: (u16, i32, i32) = (2213, 3095, 3489);
pub static DESK: DeskSpec = DeskSpec { name: "architect", flow: Flow::ToOwner, at: STAND, level: 0, radius: 14, timeout: Duration::from_secs(10), requeue: Requeue::Never };
/// a Work claim by PM is good this long
pub const CLAIM_TTL: Duration = Duration::from_secs(15 * 60);
/// between turns, bank once fewer slots than this are free
pub const BANK_FREE: usize = 4;
/// Bank now (pure): with anything in the pack, when no giver is in line (`idle`), or between two turns (`between`: no current
/// partner) with fewer than BANK_FREE free slots. The trade window is never open here (the caller checks).
pub fn bank_due(idle: bool, between: bool, used: usize, free: usize) -> bool { used > 0 && (idle || (between && free < BANK_FREE)) }

/// (content name, obj, notable): every item any Work asks for (infra/k8s/army/works.yaml). `notable` = a cert exists
/// (obj + 1 in rev 274: cert_steel_bar is 2354); runes stack and have none. Ids from server/content/pack/obj.pack.
pub const ITEMS: &[(&str, u16, bool)] = &[
    ("steel_bar", 2353, true), ("mithril_ore", 447, true), ("yew_logs", 1515, true), ("maple_logs", 1517, true),
    ("big_bones", 532, true), ("swordfish", 373, true), ("law_talisman", 1458, false), ("cosmic_talisman", 1454, true), ("water_orb", 571, true), ("willow_longbow", 847, true), ("willow_shortbow", 849, true),
    ("airrune", 556, false), ("mindrune", 558, false), ("waterrune", 555, false), ("earthrune", 557, false), ("firerune", 554, false),
    ("bodyrune", 559, false), ("cosmicrune", 564, false), ("chaosrune", 562, false), ("naturerune", 561, false), ("lawrune", 563, false),
    // tolls v2 (docs/factions/STEWARDS.md): the bulk shafts and mithril bars, and the keystones (cert = obj + 1, checked in obj.pack)
    ("arrow_shaft", 52, false), ("mithril_bar", 2359, true), ("runite_bar", 2363, true), ("runite_ore", 451, true),
    ("magic_logs", 1513, true), ("magic_longbow", 859, true), ("yew_longbow", 855, true), ("dragon_bones", 536, true),
    ("rune_scimitar", 1333, true), ("chaos_talisman", 1452, true),
];
/// `obj995` names any obj as itself (a gift: the Architect takes whatever it is given)
pub fn obj_of(item: &str) -> Option<u16> { ITEMS.iter().find(|i| i.0 == item).map(|i| i.1).or_else(|| item.strip_prefix("obj").and_then(|n| n.parse().ok())) }
/// an obj the Architect received → (item name, noted); None = not on any toll list (a gift)
pub fn classify(obj: u16) -> Option<(&'static str, bool)> {
    ITEMS.iter().find_map(|(n, o, notable)| if *o == obj { Some((*n, false)) } else if *notable && o + 1 == obj { Some((*n, true)) } else { None })
}
/// the obj that goes into a trade for `item` held as notes (or as itself for runes)
pub fn give_obj(item: &str, noted: bool) -> Option<u16> { ITEMS.iter().find(|i| i.0 == item).map(|i| if noted && i.2 { i.1 + 1 } else { i.1 }).or_else(|| obj_of(item)) }

/// one ledger line for a completed trade
pub fn record(partner: &str, items: &[(u16, u32)], ticks: u64, at: u64, work: Option<&str>) -> serde_json::Value {
    let rows: Vec<serde_json::Value> = items.iter().map(|(o, n)| match classify(*o) {
        Some((name, noted)) => serde_json::json!({"obj": o, "item": name, "noted": noted, "toll": true, "n": n}),
        None => serde_json::json!({"obj": o, "item": format!("obj{o}"), "noted": false, "toll": false, "n": n}),
    }).collect();
    let mut v = serde_json::json!({"at": at, "partner": partner, "ticks": ticks, "items": rows});
    if let Some(w) = work { v["work"] = w.into(); }
    v
}
fn ledger_path() -> String { std::env::var("RSARMY_TALLY").unwrap_or_else(|_| ".tui/architect-tally.jsonl".into()) }
fn append(v: &serde_json::Value) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(ledger_path()) { let _ = writeln!(f, "{v}"); }
}

/// the Work words a giver PMed: partner (normalized) → (work slug, unix seconds); kept in claims_path() across reloads
static CLAIMS: LazyLock<Mutex<HashMap<String, (String, u64)>>> = LazyLock::new(|| Mutex::new(std::fs::read_to_string(claims_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()));
fn claims_path() -> String { std::env::var("RSARMY_CLAIMS").unwrap_or_else(|_| ".tui/architect-claims.json".into()) }
fn unix_now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
/// a claim made at `at` (unix s) is still good at `now`
pub fn claim_live(at: u64, now: u64) -> bool { now.saturating_sub(at) < CLAIM_TTL.as_secs() }
fn save_claims(c: &HashMap<String, (String, u64)>) { if let Ok(t) = serde_json::to_string(c) { let _ = std::fs::write(claims_path(), t); } }
fn claim_set(partner: String, slug: String) { let mut c = CLAIMS.lock(); let now = unix_now(); c.retain(|_, (_, at)| claim_live(*at, now)); c.insert(partner, (slug, now)); save_claims(&c); }
/// the live claim of a partner, taken (one trade uses it)
fn claim_take(partner: &str) -> Option<String> {
    let mut c = CLAIMS.lock();
    let (slug, at) = c.remove(partner)?;
    save_claims(&c);
    claim_live(at, unix_now()).then_some(slug)
}
/// private messages already read (the World keeps the last 50: each is read once)
static SEEN_PMS: LazyLock<Mutex<std::collections::HashSet<(String, String, u64)>>> = LazyLock::new(Default::default);
/// `for slayer`, `for abyss essence pouches` → the slug (`abyss-essence-pouches`)
pub fn parse_claim(text: &str) -> Option<String> {
    let t = text.trim().to_lowercase();
    let w = t.strip_prefix("for ")?.trim();
    (!w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic() || c == ' ')).then(|| w.split_whitespace().collect::<Vec<_>>().join("-"))
}

fn pid_of(w: &World, who: &str) -> Option<u16> {
    let n = norm_name(who);
    w.others.names.iter().find(|(p, v)| **v == n && (w.others.order.is_empty() || w.others.order.contains(p))).map(|(p, _)| *p)
}

/// Architect think (the caller runs it every think while the account is logged in).
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    let trading = crate::army::in_trade(w) || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_millis(2500));
    // Work claims by PM
    for (from, text, at) in w.pms.iter() {
        let key = (norm_name(from), text.clone(), *at);
        if let Some(slug) = parse_claim(text) { if SEEN_PMS.lock().insert(key.clone()) { claim_set(key.0, slug); } }
    }
    // requests heard: whoever is in view joins the line (foreign names: mirrored into live, never a roster member)
    {
        let mut s = sh.lock();
        for who in w.messages.iter().filter_map(|m| m.strip_suffix(":tradereq:")) {
            let Some(pid) = pid_of(w, who) else { continue };
            if !runs_here(&s, who) {
                let l = s.live.entry(who.to_string()).or_insert_with(Live::default);
                l.online = true; l.pid = Some(pid); l.pos = w.pos();
            }
            if !s.benched_or_queued(&DESK, who) { desk::enqueue(&mut s, &DESK, who); }
        }
        // foreign partners in line or served: in view = near; refresh pid
        let names: Vec<String> = s.desks.get(DESK.name).map(|d| d.queue.iter().cloned().chain(d.current.clone()).collect()).unwrap_or_default();
        for n in names {
            if runs_here(&s, &n) { continue; }
            let pid = pid_of(w, &n);
            if let Some(l) = s.live.get_mut(&n) { l.online = pid.is_some(); if pid.is_some() { l.pid = pid; l.pos = w.pos(); } }
        }
    }
    if exec.busy() && !exec.traveling() { return; }
    if !trading {
        // the stand
        if w.dist(STAND.0, STAND.1) > 2 && w.pos().is_some_and(|p| p.2 == 0 || true) {
            if !exec.traveling() { exec.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, STAND.0, STAND.1, 1))]); }
            return;
        }
        // idle with a pack, or nearly full between two turns: bank it all
        let idle = !desk::has_work(sh, &DESK);
        let between = desk::current(sh, &DESK).is_none();
        if bank_due(idle, between, w.inv.used() as usize, w.free_slots() as usize) && !exec.busy() {
            let mut objs: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).collect(); objs.sort(); objs.dedup();
            exec.set(vec![Action::BankOps { booth: BOOTH, ops: objs.into_iter().map(BankOp::DepositAll).collect(), timeout: 60 }]);
            return;
        }
    }
    if exec.busy() { return; }
    let owner = name.to_string();
    desk::owner_tick(&owner, &[&DESK], w, out, sh, ctl, &|_, _, _| Some(vec![(ANY, 0)]));
    // (after the pick: a request heard before it is not that turn's, and answering it would be a second op; the pick of
    // a giver that asked this very frame therefore answers on the next think, one tick later)
    for who in w.messages.iter().filter_map(|m| m.strip_suffix(":tradereq:")) { desk::heard_request(sh, &[&DESK], who, w.frames); }
    // book completed trades
    let done: Vec<desk::Delivered> = { let mut s = sh.lock(); s.desks.get_mut(DESK.name).map(|d| d.delivered.drain(..).collect()).unwrap_or_default() };
    for d in done {
        let work = claim_take(&norm_name(&d.partner));
        let rec = record(&d.partner, &d.items, d.ticks, d.at, work.as_deref());
        append(&rec);
        sh.lock().event(format!("TALLY {rec}"));
    }
}

/// an account this pod drives itself (its own `live` is kept by its session). A roster member of another group's pod is
/// not: its `live` is never written here, so the desk would drop it as "walked off" at every pick (Ned Sunstone, 2026-11-28)
fn runs_here(s: &Shared, who: &str) -> bool {
    s.roster.iter().any(|m| norm_name(&m.name) == norm_name(who)) && !s.kube.as_ref().is_some_and(|k| k.foreign.contains(who))
}

impl Shared {
    /// benched at this desk, or already in its line
    fn benched_or_queued(&self, spec: &DeskSpec, who: &str) -> bool {
        self.desks.get(spec.name).is_some_and(|d| d.queue.iter().any(|n| n.eq_ignore_ascii_case(who)) || d.current.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(who)))
            || desk::is_benched_locked(self, spec.name, who)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classify_notes_and_gifts() {
        assert_eq!(classify(2354), Some(("steel_bar", true)));
        assert_eq!(classify(2353), Some(("steel_bar", false)));
        assert_eq!(classify(556), Some(("airrune", false)));
        assert_eq!(classify(557), Some(("earthrune", false)));
        assert_eq!(classify(558), Some(("mindrune", false)), "558 is the mind rune, not the note of earth");
        assert_eq!(classify(1), None);
        assert_eq!(give_obj("big_bones", true), Some(533));
        assert_eq!(give_obj("lawrune", true), Some(563));
        assert_eq!(classify(2364), Some(("runite_bar", true)));
        assert_eq!(classify(537), Some(("dragon_bones", true)));
        assert_eq!(classify(53), None, "53 is the headless arrow, not a note of arrow shafts");
        assert_eq!(give_obj("arrow_shaft", true), Some(52), "shafts stack: no note");
    }
    #[test]
    fn every_toll_item_is_classified() {
        // infra/k8s/army/works.yaml: every aspect's item (but the waived Unbanked share) must be one the desk can book
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../infra/k8s/army/works.yaml");
        let txt = std::fs::read_to_string(p).expect("works.yaml");
        let items: Vec<&str> = txt.lines().filter_map(|l| l.trim().strip_prefix("\"item\": \"")).map(|r| r.trim_end_matches(['"', ','])).collect();
        assert!(items.len() > 20, "found {} items", items.len());
        for i in items.iter().filter(|i| !i.contains(' ')) { assert!(obj_of(i).is_some(), "works.yaml asks for {i}, which architect::ITEMS can't classify"); }
    }
    /// it banks idle with a pack, or between turns once nearly full; never mid-turn (audit F6: it banked only when idle)
    #[test]
    fn banks_between_turns_when_nearly_full() {
        assert!(bank_due(true, true, 1, 27));
        assert!(!bank_due(true, true, 0, 28), "nothing to bank");
        assert!(!bank_due(false, true, 20, 8), "a line waits, room enough");
        assert!(bank_due(false, true, 25, 3), "a line waits, nearly full: bank between turns");
        assert!(!bank_due(false, false, 25, 3), "mid-turn: never");
    }
    #[test]
    fn claims_expire_by_wall_clock() {
        assert!(claim_live(1_000, 1_000 + CLAIM_TTL.as_secs() - 1));
        assert!(!claim_live(1_000, 1_000 + CLAIM_TTL.as_secs()));
        assert!(claim_live(1_000, 900), "a clock step back keeps it");
        let c: HashMap<String, (String, u64)> = [("ada steel".to_string(), ("slayer".to_string(), 5u64))].into_iter().collect();
        let back: HashMap<String, (String, u64)> = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c, "the file round-trips");
    }
    #[test]
    fn other_pod_roster_members_are_mirrored() {
        let mut s = Shared::default();
        s.roster.push(crate::army::Member { name: "Ned Sunstone".into(), job: crate::army::Job::Duelist, stage: 0, retired: false, site: None, anvil: None });
        assert!(runs_here(&s, "Ned Sunstone"));
        s.kube = Some(crate::kube_bots::KubeView { foreign: ["Ned Sunstone".to_string()].into_iter().collect(), ..Default::default() });
        assert!(!runs_here(&s, "Ned Sunstone"), "foreign group: mirrored into live");
        assert!(!runs_here(&s, "Stranger"));
    }
    #[test]
    fn claims_parse() {
        assert_eq!(parse_claim("for slayer").as_deref(), Some("slayer"));
        assert_eq!(parse_claim("For Abyss Essence Pouches").as_deref(), Some("abyss-essence-pouches"));
        assert_eq!(parse_claim("hello"), None);
    }
    #[test]
    fn record_shape() {
        let v = record("Ada Steel", &[(2354, 5000), (1, 3)], 9, 100, Some("slayer"));
        assert_eq!(v["items"][0]["item"], "steel_bar"); assert_eq!(v["items"][0]["noted"], true);
        assert_eq!(v["items"][1]["toll"], false); assert_eq!(v["work"], "slayer");
    }
}
