//! Chat market (docs/toolkit/09-chat-market.md phase 2): the coin_out desk answers `wtb coins <n>` said in public chat.
//! Grammar (WordPack: lower case, no `_`; the engine hands back sentence case, so parsing is case-insensitive):
//!   `wtb|wts <item words> <n>`   `<name> trade me`   `<name> no <item>`
//! The asker (a Steel short of fare coins) walks within earshot of the desk spot, asks, and falls back to the in-process
//! queue (desk::partner_tick as before) after ASK_WAIT: nothing breaks if chat does.
//!
//! **The private-message meet** (user, 2026-11-25: "the accounts that wanted the feathers would DM the steel bot and ask
//! them to meet at their closest bank (which they then DM back)"). Same grammar, by PM:
//!   wanter → holder `wtb feathers <n>`;  holder → wanter `meet <bank name>` | `no feathers`;  wanter → holder `got feathers <k>`.
//! The wanter picks a holder from the Steels' known stock (pack + bank, `STOCK`), the holder answers at a safe moment (no
//! fight target, not on a quest step) with the bank nearest to it, both go there, the holder withdraws and gives
//! (the wanter owns a ToOwner desk there: courier.rs law_in's shape), and the wanter banks what it got. No reply in
//! ASK_WAIT (or `no`): the next holder; none left: the shop (Gerrant, Port Sarim).
//! Engine rules (rev 274, verified): a PM reaches any online account. Neither the friend list nor the private-chat
//! setting is checked (FriendServer.ts sendPrivateMessage, World.ts PRIVATE_MESSAGE), so we add no friends: an add
//! would write a friendlist row and spend the tick's one social packet (socialProtect covers PMs and FRIENDLIST_ADD).
//! There is no echo to the sender, so ASK_WAIT is the only delivery signal. We PM exact roster names only: a name that
//! base37-decodes to invalid_name gets the sender banned for 48 h (MessagePrivateHandler.ts).
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use rs_proto::chat::norm_name;

use crate::army::Shared;
use crate::net::Out;
use crate::world::World;

/// item names the market speaks, → obj ids (extend as desks join)
/// (the raw fish are the Fishing Guild pantry's: crate::pantry; trout and bread are quest supplies: crate::questsupply)
const ITEMS: &[(&str, u16)] = &[("coins", crate::ids::COINS), ("feathers", FEATHER), ("raw lobster", 377), ("raw tuna", 359), ("raw swordfish", 371),
    ("lobster", 379), ("tuna", 361), ("swordfish", 373), ("loot", LOOT), ("trout", 333), ("bread", 2309)];
/// `wts loot <slots>`: a farm Steel's mixed load for its pen's loot runner (courier.rs loot). No obj has this id: the load
/// itself is the Steel's published offer (courier::loot::offer), and `<slots>` is the pack slots it fills.
pub const LOOT: u16 = u16::MAX;
pub const FEATHER: u16 = crate::farm::FEATHER;
pub fn item_id(name: &str) -> Option<u16> { ITEMS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, o)| *o) }
pub fn item_name(obj: u16) -> Option<&'static str> { ITEMS.iter().find(|(_, o)| *o == obj).map(|(n, _)| *n) }

/// the asker must be this close to the desk spot to be heard and served
pub const EARSHOT: i32 = 8;
/// the owner hears public chat this far (PLAYER_INFO's view is 15 tiles)
const HEARING: i32 = 14;
pub const ASK_EVERY: Duration = Duration::from_secs(30);
pub const ASK_WAIT: Duration = Duration::from_secs(120);
const SERVED_QUIET: Duration = Duration::from_secs(30);
const BOTS_ONLY_EVERY: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// `wtb|wts <item> <n>`
    Ask { buy: bool, item: String, n: u32 },
    /// `<who> trade me`
    Trade { who: String },
    /// `<who> no <item>`; by PM just `no <item>` (who empty)
    No { who: String, item: String },
    /// PM `meet <bank name>`
    Meet { bank: String },
    /// PM `got <item> <n>`
    Got { item: String, n: u32 },
}

fn clean(text: &str) -> String {
    text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| c == '.' || c == '!' || c == ' ').to_string()
}

pub fn parse(text: &str) -> Option<Msg> {
    let t = clean(text);
    let words: Vec<&str> = t.split(' ').collect();
    if words.len() >= 3 && (words[0] == "wtb" || words[0] == "wts") {
        let n: u32 = words[words.len() - 1].parse().ok()?;
        let item = words[1..words.len() - 1].join(" ");
        return Some(Msg::Ask { buy: words[0] == "wtb", item, n });
    }
    if let Some(bank) = t.strip_prefix("meet ") { return Some(Msg::Meet { bank: bank.to_string() }); }
    if words.len() >= 3 && words[0] == "got" {
        let n: u32 = words[words.len() - 1].parse().ok()?;
        return Some(Msg::Got { item: words[1..words.len() - 1].join(" "), n });
    }
    if let Some(item) = t.strip_prefix("no ") { if item_id(item).is_some() { return Some(Msg::No { who: String::new(), item: item.to_string() }); } }
    if let Some(who) = t.strip_suffix(" trade me") { if !who.is_empty() { return Some(Msg::Trade { who: who.to_string() }); } }
    for (item, _) in ITEMS {
        if let Some(who) = t.strip_suffix(&format!(" no {item}")) { if !who.is_empty() { return Some(Msg::No { who: who.to_string(), item: item.to_string() }); } }
    }
    None
}

fn spoken(name: &str) -> String { name.to_lowercase().replace('_', " ") }
pub fn render_ask(buy: bool, item: &str, n: u32) -> String { format!("{} {} {}", if buy { "wtb" } else { "wts" }, item, n) }
pub fn render_trade(who: &str) -> String { format!("{} trade me", spoken(who)) }
pub fn render_no(who: &str, item: &str) -> String { format!("{} no {}", spoken(who), item) }
pub fn render_meet(bank: &str) -> String { format!("meet {bank}") }
pub fn render_got(item: &str, n: u32) -> String { format!("got {item} {n}") }
pub fn render_no_pm(item: &str) -> String { format!("no {item}") }

// ---------------------------------------------------------------- the asker
/// what a `no` answer does to an ask: the coin desk's asker falls back to the queue (it decides there); a pantry Cook waits
/// this long and asks again (the stock is empty: the queue couldn't serve it either)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OnNo { Fall, Wait(Duration) }

pub struct Ask { since: Instant, first: u64, last: Option<Instant>, answered: bool, fell: bool, walked: Option<Instant>, no_at: Option<Instant>, buy: Option<bool> }
impl Ask { pub fn new(now: Instant, frame: u64) -> Self { Ask { since: now, first: frame, last: None, answered: false, fell: false, walked: None, no_at: None, buy: None } } }
static ASKS: LazyLock<Mutex<HashMap<String, Ask>>> = LazyLock::new(Default::default);
/// the ask is over (paid, refused, given up, the load traded): the next one starts afresh
pub fn clear(name: &str) { ASKS.lock().remove(name); }
/// an ask of ours is open (asking, answered or fallen back)
pub fn asking(name: &str) -> bool { ASKS.lock().contains_key(name) }
/// the open ask's direction: Some(true) `wtb`, Some(false) `wts`
pub fn ask_dir(name: &str) -> Option<bool> { ASKS.lock().get(name).and_then(|a| a.buy) }

/// what one think of an asker does
#[derive(Debug, Clone, PartialEq)]
pub enum AskDo { /** out of earshot: walk to the owner */ Walk, /** say this */ Say(String), /** wait for the answer (or a `no` to run out) */ Wait, /** run the desk's partner side: answered, queued, or chat gave up */ Serve }

/// One think of an asker, pure: `heard` = what the owner said since our ask began (text), `queued` = the owner put us in its
/// desk's line (its reply may never reach us: Ned Steel, 2026-11-23), `far` = out of earshot. Returns what to do and a log line.
#[allow(clippy::too_many_arguments)]
pub fn ask_step(name: &str, item: &str, buy: bool, n: u32, on_no: OnNo, st: &mut Ask, now: Instant, frame: u64, heard: &[String], queued: bool, far: bool) -> (AskDo, Option<String>) {
    if st.answered || st.fell { return (AskDo::Serve, None); }
    let me = norm_name(name);
    let mut no = false;
    for text in heard {
        match parse(text) {
            Some(Msg::Trade { who }) if norm_name(&who) == me => { st.answered = true; }
            Some(Msg::No { who, .. }) if norm_name(&who) == me => { no = true; }
            _ => {}
        }
    }
    if st.answered { return (AskDo::Serve, Some(format!("{name}: CHAT answered {name} {item} {n}: trade me"))); }
    if queued { st.answered = true; return (AskDo::Serve, Some(format!("{name}: CHAT answered by the queue (owner queued us; reply line not heard)"))); }
    if let Some(t) = st.no_at {
        // told no: wait, then a fresh ask (its answer is read from that frame on)
        if now.duration_since(t) < match on_no { OnNo::Wait(d) => d, OnNo::Fall => Duration::ZERO } { return (AskDo::Wait, None); }
        *st = Ask { walked: st.walked, buy: st.buy, ..Ask::new(now, frame) };
    }
    if no {
        return match on_no {
            OnNo::Fall => { st.fell = true; (AskDo::Serve, Some(format!("{name}: CHAT fallback {name} {item} {n}: the desk has none"))) }
            OnNo::Wait(d) => { st.no_at = Some(now); (AskDo::Wait, Some(format!("{name}: CHAT told no {item}: waiting {} s", d.as_secs()))) }
        };
    }
    if now.duration_since(st.since) > ASK_WAIT { st.fell = true; return (AskDo::Serve, Some(format!("{name}: CHAT fallback {name} {item} {n}: no answer in {} s; the desk queue", ASK_WAIT.as_secs()))); }
    if far { return (AskDo::Walk, None); }
    if st.last.is_none_or(|t| now.duration_since(t) >= ASK_EVERY) {
        st.last = Some(now);
        let text = render_ask(buy, item, n);
        return (AskDo::Say(text.clone()), Some(format!("{name}: CHAT ask {name} {text}")));
    }
    (AskDo::Wait, None)
}

/// One think of a bot that wants `n` of `obj` traded at `desk` (owned by `owner`, standing at `spot`): walk within earshot,
/// ask (`wtb` when `buy`, else `wts`), and return true when the in-process partner flow (desk::partner_tick) should run:
/// the owner answered us, or chat gave up (the fallback after ASK_WAIT). Nothing breaks if chat does.
#[allow(clippy::too_many_arguments)]
pub fn asker_tick(name: &str, owner: &str, desk: &str, spot: (i32, i32), buy: bool, obj: u16, n: u32, on_no: OnNo, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>) -> bool {
    let Some(item) = item_name(obj) else { return true };
    // earshot is the owner's: it stands off the spot (Hal Forger 13 tiles from the treasury's centre), and only hears what is in its view
    let spot = sh.lock().live.get(owner).and_then(|l| l.pos).map(|(x, z, _)| (x, z)).unwrap_or(spot);
    // (read before the ASKS lock: Shared first)
    let me = norm_name(name);
    let queued = sh.lock().desks.get(desk).is_some_and(|d| d.current.as_deref().is_some_and(|c| norm_name(c) == me) || d.queue.iter().any(|q| norm_name(q) == me));
    let mut a = ASKS.lock();
    let st = a.entry(name.to_string()).or_insert_with(|| Ask::new(Instant::now(), w.frames));
    st.buy = Some(buy);
    let heard: Vec<String> = w.heard_from(owner, st.first).map(|h| h.1.clone()).collect();
    let (todo, log) = ask_step(name, item, buy, n, on_no, st, Instant::now(), w.frames, &heard, queued, w.dist(spot.0, spot.1) > EARSHOT);
    match &todo {
        AskDo::Walk => { if st.walked.is_none_or(|t| t.elapsed() > Duration::from_millis(1800)) { out.move_click(spot.0, spot.1, true); st.walked = Some(Instant::now()); } }
        AskDo::Say(t) => out.say(t),
        _ => {}
    }
    drop(a);
    if let Some(l) = log { sh.lock().event(l); }
    todo == AskDo::Serve
}

// ---------------------------------------------------------------- the desk owner
#[derive(Default)]
struct Owner {
    mark: u64,
    replies: VecDeque<String>,
    /// asker (norm) → when we answered it
    answered: HashMap<String, Instant>,
    bots_only: HashMap<String, Instant>,
    done: u64,
}
static OWNERS: LazyLock<Mutex<HashMap<String, Owner>>> = LazyLock::new(Default::default);

/// A heard ask, for the owner's answer: the asker's exact roster name, `wtb` (buy) or `wts`, the item and its obj, the count
pub struct Heard<'a> { pub who: &'a str, pub buy: bool, pub obj: u16, pub item: &'a str, pub n: u32 }

/// One think of a desk owner listening: read the public chat heard since the last think, and for each `wtb|wts <item> <n>`
/// from a roster bot within HEARING (on `level`) that nobody answered since it asked, that we didn't answer lately, and that
/// isn't already in one of `desks`' lines, ask `answer` (Shared held: it enqueues) for the reply line and a log line. Speaks
/// one reply per think (socialProtect). Humans get "bots only" at most once per 5 min, never goods.
pub fn owner_listen(owner: &str, level: u8, desks: &[&str], w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>,
                    answer: &mut dyn FnMut(&mut Shared, &Heard) -> Option<(String, String)>) {
    // (taken out of the map while we work: no Shared lock may be taken under a module static)
    let mut o = OWNERS.lock().remove(owner).unwrap_or_default();
    let fresh = w.heard_seq.saturating_sub(o.mark).min(w.heard.len() as u64) as usize;
    o.mark = w.heard_seq;
    let lines: Vec<(String, String, u64)> = w.heard.iter().skip(w.heard.len() - fresh).cloned().collect();
    let me = norm_name(owner);
    let mut events: Vec<String> = Vec::new();
    for (i, (speaker, text, frame)) in lines.iter().enumerate() {
        if *speaker == me { continue; }
        let Some(Msg::Ask { buy, item, n }) = parse(text) else { continue };
        let Some(obj) = item_id(&item) else { continue };
        let mut s = sh.lock();
        // a speaker whose name we never got ("pid17": in view since before a hot reload, so no appearance block named it) is
        // still ours when an online roster bot has that player index (live 2026-11-25: the pantry owner never heard the guild
        // Cooks it had walked in with, and every Cook's ask fell back to the queue)
        let resolved = speaker.strip_prefix("pid").and_then(|p| p.parse::<u16>().ok())
            .and_then(|pid| s.live.iter().find(|(_, l)| l.online && l.pid == Some(pid)).map(|(n, _)| norm_name(n)));
        let speaker = resolved.as_ref().unwrap_or(speaker);
        let Some(m) = s.roster.iter().find(|m| norm_name(&m.name) == *speaker).cloned() else {
            // not ours: never goods; a human gets a polite word at most once per 5 min
            if !speaker.starts_with("pid") && o.bots_only.get(speaker).is_none_or(|t| t.elapsed() > BOTS_ONLY_EVERY) {
                o.bots_only.insert(speaker.clone(), Instant::now());
                o.replies.push_back("bots only".to_string());
            }
            continue;
        };
        let near = s.live.get(&m.name).and_then(|l| l.pos).is_some_and(|(x, z, lv)| lv == level && w.dist(x, z) <= HEARING);
        if !near { continue; }
        // first speaker wins: someone answered this ask since it was said (in this batch or before it), or we did lately.
        // (only lines from the ask's frame on: an answer to this bot's last ask, still in the buffer, is not one to this)
        let said = |t: &str| matches!(parse(t), Some(Msg::Trade { who }) if norm_name(&who) == *speaker);
        let taken = w.heard.iter().any(|(sp, t, f)| *f >= *frame && sp != speaker && sp != &me && said(t)) || lines[i + 1..].iter().any(|(sp, t, _)| sp != &me && said(t));
        if taken { continue; }
        if o.answered.get(speaker).is_some_and(|t| t.elapsed() < SERVED_QUIET) { continue; }
        let queued = desks.iter().any(|dn| s.desks.get(dn).is_some_and(|d| d.current.as_deref().is_some_and(|c| norm_name(c) == *speaker) || d.queue.iter().any(|q| norm_name(q) == *speaker)));
        if queued { continue; }
        if let Some((reply, log)) = answer(&mut s, &Heard { who: &m.name, buy, obj, item: &item, n }) {
            o.answered.insert(speaker.clone(), Instant::now());
            o.replies.push_back(reply);
            events.push(log);
        }
    }
    while o.replies.len() > 6 { o.replies.pop_front(); }
    // one public line per tick (socialProtect)
    if let Some(r) = o.replies.pop_front() { out.say(&r); }
    OWNERS.lock().insert(owner.to_string(), o);
    if !events.is_empty() { let mut s = sh.lock(); for e in events { s.event(e); } }
}

/// One think of the coin_out owner at its desk: answer `wtb coins <n>` (`<asker> trade me` + queue them, or `<asker> no
/// coins`), and log served trades.
pub fn owner_tick(owner: &str, spec: &crate::desk::DeskSpec, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>) {
    let have = w.inv.count(crate::ids::COINS);
    owner_listen(owner, spec.level, &[spec.name], w, out, sh, &mut |s: &mut Shared, h: &Heard| {
        if !h.buy || h.obj != crate::ids::COINS { return None; }
        let theirs = s.live.get(h.who).map(|l| l.inv.iter().filter(|(o, _)| *o == h.obj).map(|(_, c)| *c).sum::<u32>()).unwrap_or(0);
        if h.n > 0 && have >= h.n {
            s.fleet.coin_need.entry(h.who.to_string()).or_insert(theirs + h.n);
            crate::desk::enqueue(s, spec, h.who);
            Some((render_trade(h.who), format!("{owner}: CHAT answer {} {} {}", h.who, h.item, h.n)))
        } else {
            Some((render_no(h.who, h.item), format!("{owner}: CHAT answer {} {} {}: no coins (hold {have})", h.who, h.item, h.n)))
        }
    });
    // a coin_out trade finished with an asker we answered: served
    let (done, last) = { let s = sh.lock(); s.desks.get(spec.name).map(|d| (d.done, d.rates.back().cloned())).unwrap_or_default() };
    let mut owners = OWNERS.lock();
    let Some(o) = owners.get_mut(owner) else { return };
    let mut served = None;
    if done > o.done {
        if o.done > 0 || done == 1 {
            if let Some((partner, items, _)) = last {
                if o.answered.get(&norm_name(&partner)).is_some_and(|t| t.elapsed() < Duration::from_secs(600)) { served = Some(format!("{owner}: CHAT served {partner} coins {items}")); }
            }
        }
        o.done = done;
    }
    drop(owners);
    if let Some(e) = served { sh.lock().event(e); }
}

// ---------------------------------------------------------------- the private-message meet
/// the banks a meet can be at: fleet::BANKS, named for chat (WordPack-safe: lower case, spaces)
/// The last name is no bank of fleet::BANKS but the Fishing Guild's booth (GUILD_BOOTH): the pantry owner's station. A
/// hand-over from the owner meets there and the receiver walks (the owner never travels as a giver, 2026-12-01: Ned Smith
/// left the pantry for Ardougne and the guild desk went silent). `nearest_bank_to` never picks it.
pub const BANK_NAMES: [&str; 10] = ["falador west", "falador east", "draynor", "edgeville", "varrock west", "varrock east", "ardougne", "yanille", "seers", "fishing guild"];
/// fleet-sites.json fish_guild `bank`
pub const GUILD_BOOTH: (u16, i32, i32) = (2213, 2585, 3419);
pub fn bank_booth(i: usize) -> (u16, i32, i32) { crate::fleet::BANKS.get(i).copied().unwrap_or(GUILD_BOOTH) }
pub fn bank_index(name: &str) -> Option<usize> { BANK_NAMES.iter().position(|b| b.eq_ignore_ascii_case(name.trim())) }
/// on the surface map: a dungeon tile (z ≥ 6400) sits 6400 north of the ground above it
fn surface(x: i32, z: i32) -> (i32, i32) { (x, if z >= 6400 { z - 6400 } else { z }) }
/// the bank nearest to (x, z) in a straight line (Chebyshev, dungeons mapped up to the surface)
pub fn nearest_bank_to(x: i32, z: i32) -> usize {
    let (x, z) = surface(x, z);
    (0..crate::fleet::BANKS.len()).min_by_key(|&i| { let b = bank_booth(i); (b.1 - x).abs().max((b.2 - z).abs()) }).unwrap_or(0)
}
/// The holder's meeting bank: the nearest by path when web walking already has the trip to any bank rendered (its end
/// tile is the bank it picked), else the straight-line nearest. No waiting on a render: the reply goes out now.
fn meet_bank(w: &World) -> Option<usize> {
    let (x, z, _) = w.pos()?;
    let goal = crate::webwalk::render::Goal::Any(crate::fleet::BANKS.iter().map(|b| crate::webwalk::render::Goal::near(0, b.1, b.2, 3)).collect());
    if let Some(crate::webwalk::service::Lookup::Ready(r)) = crate::fleet::ww(w, &goal) {
        if let Some(&(_, ex, ez)) = r.poly().last() { return Some(nearest_bank_to(ex, ez)); }
    }
    Some(nearest_bank_to(x, z))
}

/// no answer from a holder in this long: the next one (ASK_WAIT, as in public chat)
pub const PM_WAIT: Duration = ASK_WAIT;
/// both at the bank and traded within this long of the `meet`, or the wanter tries the next holder
pub const MEET_WAIT: Duration = Duration::from_secs(10 * 60);
/// a holder gives up its errand this long after answering (the wanter never came)
pub const HOLD_MAX: Duration = Duration::from_secs(12 * 60);
/// after a want ends (served, or the shop), the consumer may not start another one for this long
const WANT_RETRY: Duration = Duration::from_secs(10 * 60);
/// the shop fallback: Gerrant's Fishing Supplies (port_sarim.inv [fishingshop] stock7=feather → slot 6)
const SHOP_AT: (i32, i32) = (3014, 3225);
const SHOP_FEATHER_SLOT: usize = 6;
/// the most a shop fallback buys (its stock is 1000; a feather costs 2-3 gp)
const SHOP_MAX: u32 = 300;

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// PM'd `holder` (None: pick the next one)
    Ask,
    /// the holder said `meet <bank>`: to that bank, then trade
    Meet { bank: usize },
    /// got `got` feathers: bank them at the meeting bank
    Bank { bank: usize, got: u32 },
    /// no holder could: buy at the shop
    Shop,
    Done,
}

#[derive(Debug, Clone)]
pub struct Want {
    pub obj: u16, pub n: u32,
    pub holder: Option<String>,
    pub tried: Vec<String>,
    /// when we PM'd the current holder, and our frame then (its answer is a PM from it at or after that frame)
    pub asked: Option<(Instant, u64)>,
    pub phase: Phase,
    /// when the current phase began
    pub since: Instant,
    /// feathers held when the meet was agreed (got = held - before)
    pub before: u32,
    /// our bank's count before depositing (the proof line)
    pub bank_before: Option<u32>,
}
impl Want {
    pub fn new(obj: u16, n: u32, now: Instant) -> Self { Want { obj, n, holder: None, tried: vec![], asked: None, phase: Phase::Ask, since: now, before: 0, bank_before: None } }
}

/// what a pure step asks the session to do
#[derive(Debug, Clone, PartialEq)]
pub enum Say { Pm { to: String, text: String }, Log(String) }

/// The wanter's chat side, pure: `holders` are the candidates in preference order (exact roster names with their known
/// stock), `pms` the private messages heard from the current holder since we asked it (text only). Moves `st` on and
/// says what to send and log. Arriving, trading and banking are the session's (`meet_tick`).
pub fn want_step(me: &str, st: &mut Want, now: Instant, frame: u64, holders: &[(String, u32)], pms: &[String]) -> Vec<Say> {
    let mut out = vec![];
    let item = item_name(st.obj).unwrap_or("?");
    match st.phase.clone() {
        Phase::Ask => {
            if let Some(h) = st.holder.clone() {
                for text in pms {
                    match parse(text) {
                        Some(Msg::Meet { bank }) => {
                            let Some(b) = bank_index(&bank) else { continue };
                            out.push(Say::Log(format!("PM {h} → {me}: {}", render_meet(BANK_NAMES[b]))));
                            out.push(Say::Log(format!("MEET {} {me} ← {h} {item} {}: agreed, both on the way", BANK_NAMES[b], st.n)));
                            st.phase = Phase::Meet { bank: b }; st.since = now;
                            return out;
                        }
                        Some(Msg::No { item: i, .. }) if i == item => {
                            out.push(Say::Log(format!("PM {h} → {me}: {}", render_no_pm(item))));
                            st.tried.push(h.clone()); st.holder = None;
                            break;
                        }
                        _ => {}
                    }
                }
                if st.holder.is_some() && st.asked.is_some_and(|(t, _)| now.duration_since(t) > PM_WAIT) {
                    out.push(Say::Log(format!("MEET {me}: no answer from {h} in {} s; next holder", PM_WAIT.as_secs())));
                    st.tried.push(h); st.holder = None;
                }
            }
            if st.holder.is_none() {
                match holders.iter().find(|(h, stock)| *stock >= st.n && h != me && !st.tried.contains(h)) {
                    Some((h, _)) => {
                        let text = render_ask(true, item, st.n);
                        out.push(Say::Pm { to: h.clone(), text: text.clone() });
                        out.push(Say::Log(format!("PM {me} → {h}: {text}")));
                        st.holder = Some(h.clone()); st.asked = Some((now, frame));
                    }
                    None => {
                        // (food has no shop: the Steel's food wait goes on, and its own bank is the fallback, questsupply.rs)
                        let food = crate::courier::food::is_kind(st.obj);
                        out.push(Say::Log(format!("MEET {me} {item} {}: no holder can (tried {}): {}", st.n, if st.tried.is_empty() { "none".into() } else { st.tried.join(", ") }, if food { "no meet" } else { "the shop" })));
                        st.phase = if food { Phase::Done } else { Phase::Shop }; st.since = now;
                    }
                }
            }
        }
        Phase::Meet { bank } => {
            if now.duration_since(st.since) > MEET_WAIT {
                let h = st.holder.take().unwrap_or_default();
                out.push(Say::Log(format!("MEET {} {me}: no trade with {h} in {} min; next holder", BANK_NAMES[bank], MEET_WAIT.as_secs() / 60)));
                st.tried.push(h); st.phase = Phase::Ask; st.since = now;
            }
        }
        _ => {}
    }
    out
}

/// The holder's answer to `wtb <item> <n>`, pure: `meet <bank>` when it can give `n` (pack + bank), else `no <item>`.
pub fn holder_answer(item: &str, n: u32, stock: u32, bank: Option<usize>) -> (String, Option<usize>) {
    match bank { Some(b) if n > 0 && stock >= n => (render_meet(BANK_NAMES[b]), Some(b)), _ => (render_no_pm(item), None) }
}

/// A holder's errand: give `n` of `obj` to `wanter` at `bank`
#[derive(Debug, Clone)]
struct Hold { wanter: String, obj: u16, n: u32, bank: usize, since: Instant, withdrew: bool }

#[derive(Default)]
struct MeetCtl {
    want: Option<Want>,
    hold: Option<Hold>,
    /// PMs read up to this frame
    pm_mark: u64,
    /// asks heard, not yet answered: (roster name, obj, n, when)
    pending: VecDeque<(String, u16, u32, Instant)>,
    /// our last PM's frame: one social packet per tick (socialProtect)
    pm_frame: u64,
    /// queued PMs (to, text)
    outbox: VecDeque<(String, String)>,
    /// a want ended at: no new consumer want before WANT_RETRY
    ended: Option<Instant>,
}
static MEETS: LazyLock<Mutex<HashMap<String, MeetCtl>>> = LazyLock::new(Default::default);
/// Steel → feathers in pack + bank: the holders' directory (read by wanters in this process)
static STOCK: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
/// desk names per wanter (DeskSpec.name is &'static: one leaked name per wanter, bounded by the roster)
static DESK_NAMES: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Default::default);
/// the last `meet_test` control value acted on
static TEST_SEEN: LazyLock<Mutex<Option<String>>> = LazyLock::new(Default::default);

fn desk_name(wanter: &str) -> &'static str {
    *DESK_NAMES.lock().entry(wanter.to_string()).or_insert_with(|| Box::leak(format!("meet:{wanter}").into_boxed_str()))
}
/// The meet's desk: the wanter owns it at the meeting bank; the holder is its partner and gives (law_in's shape)
pub fn meet_desk(wanter: &str, bank: usize) -> crate::desk::DeskSpec {
    let b = bank_booth(bank);
    crate::desk::DeskSpec { name: desk_name(wanter), flow: crate::desk::Flow::ToOwner, at: (b.1, b.2), level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: crate::desk::Requeue::Always }
}

/// start a want (the consumer's hook, or the `meet_test` control key): `n` of `obj` from a holder by PM
pub fn want(name: &str, obj: u16, n: u32) {
    let mut m = MEETS.lock();
    let c = m.entry(name.to_string()).or_default();
    if c.want.is_none() && c.hold.is_none() { c.want = Some(Want::new(obj, n, Instant::now())); }
}
/// control key `meet_test`: "<Steel>" → that Steel wants 300 feathers by PM, once per new value
pub fn test_want(name: &str) -> bool {
    let mut seen = TEST_SEEN.lock();
    if seen.as_deref() == Some(name) { return false; }
    *seen = Some(name.to_string());
    drop(seen);
    want(name, FEATHER, 300);
    true
}
/// on a meet errand (traveling to, trading at, or banking at the meeting bank): the bot's own plan and fights wait
pub fn meeting(name: &str) -> bool {
    MEETS.lock().get(name).is_some_and(|c| c.hold.is_some() || c.want.as_ref().is_some_and(|w| matches!(w.phase, Phase::Meet { .. } | Phase::Bank { .. } | Phase::Shop)))
}
/// the meet desk we own as a wanter at the meeting bank now, if any: a caller that drained `w.messages` before meet_tick
/// (fleet::think, the trout Fisher) hands it the trade requests it heard (desk::heard_request)
pub fn wanter_desk(name: &str) -> Option<crate::desk::DeskSpec> {
    let bank = MEETS.lock().get(name).and_then(|c| c.want.as_ref()).and_then(|w| match w.phase { Phase::Meet { bank } => Some(bank), _ => None })?;
    Some(meet_desk(name, bank))
}
/// a want of ours is open (asking or meeting)
pub fn wanting(name: &str) -> bool { MEETS.lock().get(name).is_some_and(|c| c.want.is_some()) }

/// Fletching's feather want (quest::train fletch makes headless arrows from shafts + feathers): a Steel training Fletching
/// with a load of shafts and no feathers in its pack or bank asks a holder for enough for them
const WANT_SHAFTS: u32 = 150;
fn fletch_want(name: &str, w: &World) -> Option<u32> {
    let training = crate::quest::role::training(name)?;
    if !training.starts_with("training Fletching") { return None; }
    let shafts = w.inv.count(crate::fleet::ARROW_SHAFT);
    (shafts >= WANT_SHAFTS && !w.has(FEATHER) && w.bank_seen && w.bank.count(FEATHER) == 0).then(|| shafts.clamp(300, 3000))
}

/// Every think of a Steel (rcarmy): note our stock for the directory, answer PM asks as a holder (at a `safe` moment:
/// no fight target, not on a quest step, no trade), run a holder errand, and run our own want. Owns `exec` only while
/// `meeting` (the caller gates the plan and the fights on it).
pub fn meet_tick(name: &str, w: &World, out: &mut Out, exec: &mut crate::exec::Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut crate::desk::DeskCtl, safe: bool) {
    // (the pack alone until we've seen our bank this session: a chicken fighter carries up to 499, farm FEATHER_BANK_AT)
    STOCK.lock().insert(name.to_string(), if w.bank_seen { w.bank.count(FEATHER) } else { 0 } + w.inv.count(FEATHER));
    let mut c = MEETS.lock().remove(name).unwrap_or_default();
    let mut events: Vec<String> = vec![];
    // the consumer's want
    if c.want.is_none() && c.hold.is_none() && c.ended.is_none_or(|t| t.elapsed() > WANT_RETRY) {
        if let Some(n) = fletch_want(name, w) { c.want = Some(Want::new(FEATHER, n, Instant::now())); events.push(format!("{name}: MEET want {n} feathers (Fletching: {} shafts, none held or banked)", w.inv.count(crate::fleet::ARROW_SHAFT))); }
    }
    // PMs since the last think: asks to us as a holder (from roster Steels only: we answer exact roster names)
    let fresh: Vec<(String, String, u64)> = w.pms.iter().filter(|p| p.2 > c.pm_mark || (c.pm_mark == 0 && p.2 == 0)).cloned().collect();
    if let Some(f) = w.pms.back().map(|p| p.2) { c.pm_mark = c.pm_mark.max(f).max(1); }
    if !fresh.is_empty() {
        let s = sh.lock();
        for (from, text, f) in &fresh {
            // (a hot reload re-reads the whole PM buffer: an ask older than the asker's wait is stale)
            if w.frames.saturating_sub(*f) > PM_WAIT.as_millis() as u64 / 600 { continue; }
            if let Some(Msg::Ask { buy: true, item, n }) = parse(text) {
                let Some(obj) = item_id(&item) else { continue };
                if obj == crate::ids::COINS { continue; }
                if let Some(m) = s.roster.iter().find(|m| norm_name(&m.name) == norm_name(from)) {
                    events.push(format!("PM {} → {name}: {}", m.name, render_ask(true, &item, n)));
                    c.pending.push_back((m.name.clone(), obj, n, Instant::now()));
                }
            }
        }
    }
    let trading = crate::army::in_trade(w);
    // answer one pending ask at a safe moment (a busy holder says no: one errand at a time)
    // (an ask we sat on past its asker's wait: it has moved on to the next holder)
    c.pending.retain(|p| p.3.elapsed() < PM_WAIT - Duration::from_secs(15));
    if let Some((who, obj, n, _)) = c.pending.front().cloned() {
        let item = item_name(obj).unwrap_or("?");
        if c.hold.is_some() || c.want.is_some() {
            c.pending.pop_front();
            c.outbox.push_back((who.clone(), render_no_pm(item)));
            events.push(format!("PM {name} → {who}: {} (busy with another meet)", render_no_pm(item)));
        } else if safe && !trading {
            c.pending.pop_front();
            // (a food courier's stock is its book's: banked notes and a bank not yet seen this session read 0 here: Ada Chandl
            // answered "no lobster (holding 0)" with 15k at her desk, 2026-11-26)
            let stock = (if w.bank_seen { w.bank.count(obj) } else { 0 } + w.inv.count(obj)).max(crate::courier::food::book_stock(name, obj));
            // a food courier travels, not the Steel: the bank nearest the wanter
            let at = { let s = sh.lock(); crate::courier::food::is_courier_name(&s, name).then(|| s.live.get(&who).and_then(|l| l.pos)).flatten() };
            let (text, bank) = holder_answer(item, n, stock, at.map(|(x, z, _)| nearest_bank_to(x, z)).or_else(|| meet_bank(w)));
            c.outbox.push_back((who.clone(), text.clone()));
            events.push(format!("PM {name} → {who}: {text} (holding {stock})"));
            if let Some(b) = bank {
                c.hold = Some(Hold { wanter: who.clone(), obj, n, bank: b, since: Instant::now(), withdrew: false });
                events.push(format!("MEET {} {name} → {who} {item} {n}: on the way", BANK_NAMES[b]));
            }
        }
    }
    // our want: the chat side
    if let Some(mut wt) = c.want.take() {
        let holders: Vec<(String, u32)> = if crate::courier::food::is_kind(wt.obj) { crate::courier::food::meet_holders(wt.obj) } else {
            let s = sh.lock();
            let stock = STOCK.lock();
            let (x, z) = w.pos().map(|(x, z, _)| surface(x, z)).unwrap_or((0, 0));
            let mut v: Vec<(String, u32, i32)> = s.roster.iter().filter(|m| m.job == crate::army::Job::Duelist && !m.retired && m.name != name)
                .filter_map(|m| { let l = s.live.get(&m.name).filter(|l| l.online)?; let (hx, hz, _) = l.pos?; let k = *stock.get(&m.name)?; let (hx, hz) = surface(hx, hz); Some((m.name.clone(), k, (hx - x).abs().max((hz - z).abs()))) })
                .collect();
            drop(stock); drop(s);
            v.retain(|(h, _, _)| crate::quest::role::current(h).is_none());
            v.sort_by_key(|(_, _, d)| *d);
            v.into_iter().map(|(h, k, _)| (h, k)).collect()
        };
        let pms: Vec<String> = match (&wt.holder, wt.asked) { (Some(h), Some((_, f))) => w.pms_from(h, f).map(|p| p.1.clone()).collect(), _ => vec![] };
        let was = wt.phase.clone();
        for say in want_step(name, &mut wt, Instant::now(), w.frames, &holders, &pms) {
            match say { Say::Pm { to, text } => c.outbox.push_back((to, text)), Say::Log(l) => events.push(l) }
        }
        match (&was, &wt.phase) {
            // agreed: what we hold now is the baseline (got = held - before)
            (Phase::Ask, Phase::Meet { .. }) => wt.before = w.inv.count(wt.obj),
            // the meet ran out: that holder leaves our desk
            (Phase::Meet { bank }, Phase::Ask) => { if let Some(h) = wt.tried.last() { crate::desk::leave(sh, &meet_desk(name, *bank), h); } }
            _ => {}
        }
        let keep = want_session(name, &mut wt, w, out, exec, sh, ctl, &mut c.outbox, &mut events);
        if keep { c.want = Some(wt); } else { c.ended = Some(Instant::now()); }
    }
    // our errand as a holder
    if let Some(mut h) = c.hold.take() {
        let keep = hold_session(name, &mut h, w, out, exec, sh, ctl, &fresh, &mut events);
        if keep { c.hold = Some(h); }
    }
    // one PM per tick, never on the frame of the last one (socialProtect drops the second)
    if w.frames > c.pm_frame {
        if let Some((to, text)) = c.outbox.pop_front() { out.pm(&to, &text); c.pm_frame = w.frames; }
    }
    MEETS.lock().insert(name.to_string(), c);
    if !events.is_empty() { let mut s = sh.lock(); for e in events { s.event(if e.starts_with(name) { e } else { format!("{name}: {e}") }); } }
}

/// standing at the meeting bank (within the desk's reach of the booth)
fn at_bank(w: &World, bank: usize) -> bool { let b = bank_booth(bank); w.pos().is_some_and(|p| p.2 == 0) && w.dist(b.1, b.2) <= 4 }
fn go_bank(w: &World, exec: &mut crate::exec::Exec, bank: usize) {
    let b = bank_booth(bank);
    if !exec.traveling() && !exec.label().starts_with("bank") && !crate::army::in_trade(w) { exec.set(vec![crate::exec::Action::Travel(crate::webwalk::render::Goal::near(0, b.1, b.2, 3))]); }
}

/// The wanter's legs: to the bank and own the trade there (Meet), deposit what came (Bank), or the shop. false: the want is over.
#[allow(clippy::too_many_arguments)]
fn want_session(name: &str, wt: &mut Want, w: &World, out: &mut Out, exec: &mut crate::exec::Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut crate::desk::DeskCtl,
                outbox: &mut VecDeque<(String, String)>, events: &mut Vec<String>) -> bool {
    use crate::exec::{Action, BankOp, Cond};
    let item = item_name(wt.obj).unwrap_or("?");
    match wt.phase.clone() {
        Phase::Ask => true,
        Phase::Meet { bank } => {
            let Some(holder) = wt.holder.clone() else { return true };
            let spec = meet_desk(name, bank);
            let trading = crate::army::in_trade(w);
            let held = w.inv.count(wt.obj);
            if !trading && held > wt.before && !ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
                let got = held - wt.before;
                outbox.push_back((holder.clone(), render_got(item, got)));
                events.push(format!("PM {name} → {holder}: {}", render_got(item, got)));
                events.push(format!("MEET {} {name} ← {holder}: traded {got} {item}", BANK_NAMES[bank]));
                crate::desk::leave_paid(sh, &spec, &holder);
                // food is eaten, not banked
                if crate::courier::food::is_kind(wt.obj) { return false; }
                wt.phase = Phase::Bank { bank, got }; wt.since = Instant::now();
                return true;
            }
            if !at_bank(w, bank) && !trading { go_bank(w, exec, bank); return true; }
            if exec.traveling() && !trading { exec.set(vec![]); }
            // room for the stack (a full pack of logs: bank them first)
            if !trading && w.free_slots() == 0 && !w.has(wt.obj) {
                if !exec.busy() { if let Some(o) = bulkiest(w) { exec.set(vec![Action::BankOps { booth: bank_booth(bank), ops: vec![BankOp::DepositAll(o)], timeout: 30 }]); } }
                return true;
            }
            if exec.busy() && !trading { return true; }
            for m in &w.messages { if let Some(who) = m.strip_suffix(":tradereq:") { crate::desk::heard_request(sh, &[&spec], who, w.frames); } }
            let (obj, n, h2) = (wt.obj, wt.n, holder.clone());
            crate::desk::owner_tick(name, &[&spec], w, out, sh, ctl, &move |_, _, p| (norm_name(p) == norm_name(&h2)).then(|| vec![(obj, n)]));
            true
        }
        Phase::Bank { bank, got } => {
            if crate::army::in_trade(w) { return true; }
            if w.has(wt.obj) {
                if wt.bank_before.is_none() && w.bank_seen { wt.bank_before = Some(w.bank.count(wt.obj)); }
                if !exec.busy() || exec.traveling() { exec.set(vec![Action::BankOps { booth: bank_booth(bank), ops: vec![BankOp::DepositAll(wt.obj)], timeout: 45 }]); }
                if wt.since.elapsed() > Duration::from_secs(120) { events.push(format!("MEET {} {name}: couldn't bank the {item} in 2 min; keeping them", BANK_NAMES[bank])); return false; }
                return true;
            }
            if exec.busy() { return true; }
            let after = if w.bank_seen { w.bank.count(wt.obj) } else { 0 };
            events.push(format!("MEET {} {name}: banked {got} {item} (bank {} → {after})", BANK_NAMES[bank], wt.bank_before.map(|b| b.to_string()).unwrap_or("?".into())));
            false
        }
        Phase::Shop => {
            let coins = w.inv.count(crate::ids::COINS);
            let k = wt.n.min(SHOP_MAX).min(coins / 4);
            if k < 15 || w.free_slots() == 0 && !w.has(wt.obj) {
                events.push(format!("MEET {name}: shop fallback skipped ({coins} coins, {} free slots): shafts only for now", w.free_slots()));
                return false;
            }
            if w.inv.count(wt.obj) >= k { events.push(format!("MEET {name}: bought {} {item} at the shop", w.inv.count(wt.obj))); return false; }
            if wt.since.elapsed() > Duration::from_secs(600) { events.push(format!("MEET {name}: shop fallback gave up after 10 min")); return false; }
            if !exec.busy() {
                exec.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, SHOP_AT.0, SHOP_AT.1, 3)),
                    Action::Shop { npc: crate::fleet::NPC_GERRANT, sell: vec![], buy: Some((wt.obj, SHOP_FEATHER_SLOT)), until: Cond::AtLeast(wt.obj, k), timeout: 60 }]);
            }
            true
        }
        Phase::Done => false,
    }
}

/// the item kind filling the most slots that a bot can spare (not a tool, coins, shafts or what is wanted)
fn bulkiest(w: &World) -> Option<u16> {
    let spare = |o: u16| !crate::fleet::KEEP.contains(&o) && o != FEATHER;
    let mut n: HashMap<u16, usize> = HashMap::new();
    for (o, _) in w.inv.slots.iter().flatten() { if spare(*o) { *n.entry(*o).or_default() += 1; } }
    n.into_iter().max_by_key(|(o, k)| (*k, *o)).map(|(o, _)| o)
}

/// The holder's legs: to the meeting bank, withdraw the load, be the desk's partner until the wanter PMs `got`.
/// false: the errand is over.
#[allow(clippy::too_many_arguments)]
fn hold_session(name: &str, h: &mut Hold, w: &World, out: &mut Out, exec: &mut crate::exec::Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut crate::desk::DeskCtl,
                fresh: &[(String, String, u64)], events: &mut Vec<String>) -> bool {
    use crate::exec::{Action, BankOp};
    let item = item_name(h.obj).unwrap_or("?");
    let spec = meet_desk(&h.wanter, h.bank);
    let trading = crate::army::in_trade(w);
    let done = fresh.iter().find(|(f, t, _)| norm_name(f) == norm_name(&h.wanter) && matches!(parse(t), Some(Msg::Got { .. })));
    if let Some((_, t, _)) = done {
        events.push(format!("PM {} → {name}: {}", h.wanter, t.to_lowercase()));
        events.push(format!("MEET {} {name} → {}: done", BANK_NAMES[h.bank], h.wanter));
        if crate::courier::food::is_kind(h.obj) {
            let n = match parse(t) { Some(Msg::Got { n, .. }) => n, _ => h.n };
            crate::courier::food::meet_served(name, &h.wanter, item, n, BANK_NAMES[h.bank], sh);
        }
        crate::desk::leave(sh, &spec, name);
        // what's left of the withdrawal goes back (bank non-essentials)
        if h.withdrew && w.has(h.obj) && at_bank(w, h.bank) && !trading { exec.set(vec![Action::BankOps { booth: bank_booth(h.bank), ops: vec![BankOp::DepositAll(h.obj)], timeout: 30 }]); }
        return false;
    }
    if h.since.elapsed() > HOLD_MAX && !trading {
        events.push(format!("MEET {} {name} → {}: no trade in {} min; back to work", BANK_NAMES[h.bank], h.wanter, HOLD_MAX.as_secs() / 60));
        crate::desk::leave(sh, &spec, name);
        return false;
    }
    if trading || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
        crate::desk::partner_tick(name, &h.wanter, &spec, &vec![(h.obj, h.n)], w, out, sh, ctl);
        return true;
    }
    if !at_bank(w, h.bank) { go_bank(w, exec, h.bank); return true; }
    if exec.traveling() { exec.set(vec![]); }
    if w.inv.count(h.obj) < h.n {
        if exec.busy() { return true; }
        if w.bank_seen && w.bank.count(h.obj) + w.inv.count(h.obj) < h.n && h.withdrew {
            events.push(format!("MEET {} {name} → {}: only {} {item} after all; giving up", BANK_NAMES[h.bank], h.wanter, w.bank.count(h.obj) + w.inv.count(h.obj)));
            crate::desk::leave(sh, &spec, name);
            return false;
        }
        // all of the stack (one click; feathers stack) and the rest goes back after the trade
        exec.set(vec![Action::BankOps { booth: bank_booth(h.bank), ops: vec![BankOp::Withdraw { obj: h.obj, got: h.obj, noted: false, min: 0 }], timeout: 30 }]);
        h.withdrew = true;
        return true;
    }
    if exec.busy() { return true; }
    crate::desk::partner_tick(name, &h.wanter, &spec, &vec![(h.obj, h.n)], w, out, sh, ctl);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_proto::chat::{pack, unpack};

    #[test]
    fn parses_the_grammar_case_insensitively() {
        assert_eq!(parse("wtb coins 300"), Some(Msg::Ask { buy: true, item: "coins".into(), n: 300 }));
        assert_eq!(parse("Wts iron ore 5"), Some(Msg::Ask { buy: false, item: "iron ore".into(), n: 5 }));
        assert_eq!(parse("Mae steel trade me"), Some(Msg::Trade { who: "mae steel".into() }));
        assert_eq!(parse("Mae steel no coins."), Some(Msg::No { who: "mae steel".into(), item: "coins".into() }));
        assert_eq!(parse("hello there"), None);
        assert_eq!(parse("wtb coins"), None);
        assert_eq!(parse("wtb coins lots"), None);
    }

    #[test]
    fn render_round_trips_through_wordpack_with_sentence_case() {
        for (text, want) in [
            (render_ask(true, "coins", 300), Msg::Ask { buy: true, item: "coins".into(), n: 300 }),
            (render_trade("Mae Steel"), Msg::Trade { who: "mae steel".into() }),
            (render_no("Hal_Forger", "coins"), Msg::No { who: "hal forger".into(), item: "coins".into() }),
        ] {
            let heard = unpack(&pack(&text));
            assert_eq!(heard.trim(), heard.trim().to_string());
            assert_eq!(parse(&heard), Some(want), "{text} -> {heard}");
        }
        assert_eq!(unpack(&pack("wtb coins 300")).trim(), "Wtb coins 300");
        assert_eq!(norm_name("mae steel"), norm_name("Mae Steel"));
    }

    #[test]
    fn parses_the_pm_meet_grammar_through_wordpack() {
        for (text, want) in [
            (render_ask(true, "feathers", 300), Msg::Ask { buy: true, item: "feathers".into(), n: 300 }),
            (render_meet("varrock west"), Msg::Meet { bank: "varrock west".into() }),
            (render_no_pm("feathers"), Msg::No { who: String::new(), item: "feathers".into() }),
            (render_got("feathers", 300), Msg::Got { item: "feathers".into(), n: 300 }),
        ] {
            let heard = unpack(&pack(&text));
            assert_eq!(parse(&heard), Some(want), "{text} -> {heard}");
        }
        // every bank name survives the round trip and maps back to its index
        for (i, b) in BANK_NAMES.iter().enumerate() {
            let Some(Msg::Meet { bank }) = parse(&unpack(&pack(&render_meet(b)))) else { panic!("{b}") };
            assert_eq!(bank_index(&bank), Some(i), "{b}");
        }
        assert_eq!(parse("no idea"), None, "no + a word that isn't an item");
        assert_eq!(parse("Mae steel no coins"), Some(Msg::No { who: "mae steel".into(), item: "coins".into() }), "the public form still parses");
    }

    #[test]
    fn holder_answers_with_its_nearest_bank_or_no() {
        // the Lumbridge chicken pen: Varrock east (121 tiles) beats Draynor (139) in a straight line
        assert_eq!(BANK_NAMES[nearest_bank_to(3230, 3298)], "varrock east");
        assert_eq!(BANK_NAMES[nearest_bank_to(3100, 3250)], "draynor");
        // a hill giant cave tile (z ≥ 6400) maps up to the ground above it: Edgeville dungeon → edgeville
        assert_eq!(BANK_NAMES[nearest_bank_to(3112, 9836)], "edgeville");
        assert_eq!(holder_answer("feathers", 300, 220_000, Some(2)), ("meet draynor".to_string(), Some(2)));
        assert_eq!(holder_answer("feathers", 300, 299, Some(2)), ("no feathers".to_string(), None));
    }

    fn pms(v: &[Say]) -> Vec<(String, String)> { v.iter().filter_map(|s| match s { Say::Pm { to, text } => Some((to.clone(), text.clone())), _ => None }).collect() }

    #[test]
    fn wanter_asks_the_nearest_holder_and_a_meet_reply_sends_it_to_that_bank() {
        let t0 = Instant::now();
        let holders = vec![("Ada Steel".to_string(), 0), ("Bo Steel".to_string(), 12_000), ("Cy Steel".to_string(), 9_000)];
        let mut st = Want::new(FEATHER, 300, t0);
        let out = want_step("Fen Steel", &mut st, t0, 10, &holders, &[]);
        assert_eq!(pms(&out), vec![("Bo Steel".into(), "wtb feathers 300".into())], "Ada has none: the first holder with enough");
        assert!(out.contains(&Say::Log("PM Fen Steel → Bo Steel: wtb feathers 300".into())));
        // nothing yet: still waiting, no second PM
        assert!(pms(&want_step("Fen Steel", &mut st, t0 + Duration::from_secs(5), 18, &holders, &[])).is_empty());
        // the mocked holder answers by PM (sentence case, as the engine delivers it)
        let reply = unpack(&pack(&holder_answer("feathers", 300, 12_000, Some(4)).0));
        let out = want_step("Fen Steel", &mut st, t0 + Duration::from_secs(6), 20, &holders, &[reply]);
        assert_eq!(st.phase, Phase::Meet { bank: 4 });
        assert!(out.iter().any(|s| matches!(s, Say::Log(l) if l.starts_with("MEET varrock west Fen Steel ← Bo Steel feathers 300"))), "{out:?}");
        assert_eq!(st.holder.as_deref(), Some("Bo Steel"));
    }

    #[test]
    fn wanter_falls_back_to_the_next_holder_on_silence_or_no_then_the_shop() {
        let t0 = Instant::now();
        let holders = vec![("Bo Steel".to_string(), 12_000), ("Cy Steel".to_string(), 9_000)];
        let mut st = Want::new(FEATHER, 300, t0);
        want_step("Fen Steel", &mut st, t0, 0, &holders, &[]);
        // Bo never answers: after PM_WAIT, Cy
        let out = want_step("Fen Steel", &mut st, t0 + PM_WAIT + Duration::from_secs(1), 210, &holders, &[]);
        assert_eq!(pms(&out), vec![("Cy Steel".into(), "wtb feathers 300".into())]);
        assert_eq!(st.tried, vec!["Bo Steel".to_string()]);
        // Cy says no: no holder left, the shop
        let out = want_step("Fen Steel", &mut st, t0 + PM_WAIT + Duration::from_secs(9), 224, &holders, &["No feathers".into()]);
        assert!(pms(&out).is_empty());
        assert_eq!(st.phase, Phase::Shop);
        assert!(out.iter().any(|s| matches!(s, Say::Log(l) if l.contains("tried Bo Steel, Cy Steel): the shop"))), "{out:?}");
    }

    #[test]
    fn a_meet_that_never_trades_moves_on_to_the_next_holder() {
        let t0 = Instant::now();
        let holders = vec![("Bo Steel".to_string(), 12_000), ("Cy Steel".to_string(), 9_000)];
        let mut st = Want::new(FEATHER, 300, t0);
        want_step("Fen Steel", &mut st, t0, 0, &holders, &[]);
        want_step("Fen Steel", &mut st, t0, 1, &holders, &["Meet draynor".into()]);
        assert_eq!(st.phase, Phase::Meet { bank: 2 });
        want_step("Fen Steel", &mut st, t0 + MEET_WAIT + Duration::from_secs(1), 2000, &holders, &[]);
        assert_eq!(st.phase, Phase::Ask);
        let out = want_step("Fen Steel", &mut st, t0 + MEET_WAIT + Duration::from_secs(2), 2001, &holders, &[]);
        assert_eq!(pms(&out), vec![("Cy Steel".into(), "wtb feathers 300".into())]);
    }

    /// an ask from a speaker heard only by its player index ("pid17": no appearance block named it) is answered when an online
    /// roster bot has that index; an unknown index gets nothing
    #[test]
    fn owner_resolves_unnamed_speakers_by_pid() {
        let mut s = Shared::default();
        s.roster.push(crate::army::Member { name: "Ora Sawyer".into(), job: crate::army::Job::Cook, stage: 0, retired: false, site: None, anvil: None });
        s.live.insert("Ora Sawyer".into(), crate::army::Live { online: true, pid: Some(17), pos: Some((3201, 3200, 0)), ..Default::default() });
        let sh = Arc::new(Mutex::new(s));
        let mut w = World::default(); w.me.pos = Some((3200, 3200, 0));
        w.heard.push_back(("pid17".into(), "Wts lobster 21".into(), 5));
        w.heard.push_back(("pid99".into(), "Wts lobster 3".into(), 5));
        w.heard_seq = 2;
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        let mut got = vec![];
        owner_listen("Pid Owner", 0, &[], &w, &mut out, &sh, &mut |_: &mut Shared, h: &Heard| { got.push((h.who.to_string(), h.n)); Some((render_trade(h.who), String::new())) });
        assert_eq!(got, vec![("Ora Sawyer".to_string(), 21)]);
    }

    #[test]
    fn items() { assert_eq!(item_id("Coins"), Some(995)); assert_eq!(item_name(995), Some("coins")); assert_eq!(item_id("rune"), None); assert_eq!(item_id("feathers"), Some(314)); }
}
