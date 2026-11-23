//! Chat market (docs/toolkit/09-chat-market.md phase 2): the coin_out desk answers `wtb coins <n>` said in public chat.
//! Grammar (WordPack: lower case, no `_`; the engine hands back sentence case, so parsing is case-insensitive):
//!   `wtb|wts <item words> <n>`   `<name> trade me`   `<name> no <item>`
//! The asker (a Steel short of fare coins) walks within earshot of the desk spot, asks, and falls back to the in-process
//! queue (desk::partner_tick as before) after ASK_WAIT: nothing breaks if chat does.
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use rs_proto::chat::norm_name;

use crate::army::Shared;
use crate::net::Out;
use crate::world::World;

/// item names the market speaks, → obj ids (extend as desks join)
const ITEMS: &[(&str, u16)] = &[("coins", crate::ids::COINS)];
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
    /// `<who> no <item>`
    No { who: String, item: String },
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

// ---------------------------------------------------------------- the asker
struct Ask { since: Instant, first: u64, last: Option<Instant>, answered: bool, fell: bool, walked: Option<Instant> }
static ASKS: LazyLock<Mutex<HashMap<String, Ask>>> = LazyLock::new(Default::default);
/// the ask is over (paid, refused, given up): the next one starts afresh
pub fn clear(name: &str) { ASKS.lock().unwrap().remove(name); }

/// One think of a Steel collecting `n` of `obj` at a desk owned by `owner` standing at `spot`. Returns true when the
/// in-process partner flow (desk::partner_tick) should run: the owner answered us, or chat gave up (the fallback).
pub fn asker_tick(name: &str, owner: &str, spot: (i32, i32), obj: u16, n: u32, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>) -> bool {
    let Some(item) = item_name(obj) else { return true };
    // earshot is the owner's: it stands off the spot (Hal Forger 13 tiles from the treasury's centre), and only hears what is in its view
    let spot = sh.lock().unwrap().live.get(owner).and_then(|l| l.pos).map(|(x, z, _)| (x, z)).unwrap_or(spot);
    // the owner queues us only when it answers "trade me"; its reply line may never reach us (Ned Steel, 2026-11-23: picked 9 times,
    // timed out 12 s each, waiting for a line we never heard), so being in line is the answer (read before the ASKS lock: Shared first)
    let me = norm_name(name);
    let queued = sh.lock().unwrap().desks.get("coin_out").is_some_and(|d| d.current.as_deref().is_some_and(|c| norm_name(c) == me) || d.queue.iter().any(|q| norm_name(q) == me));
    let mut a = ASKS.lock().unwrap();
    let st = a.entry(name.to_string()).or_insert_with(|| Ask { since: Instant::now(), first: w.frames, last: None, answered: false, fell: false, walked: None });
    if st.answered || st.fell { return true; }
    let mut log: Option<String> = None;
    // an answer from the owner after we first asked
    let mut no = false;
    for (_, text, _) in w.heard_from(owner, st.first) {
        match parse(text) {
            Some(Msg::Trade { who }) if norm_name(&who) == me => { st.answered = true; }
            Some(Msg::No { who, .. }) if norm_name(&who) == me => { no = true; }
            _ => {}
        }
    }
    if !st.answered && queued {
        st.answered = true;
        log = Some(format!("{name}: CHAT answered by the queue (owner queued us; reply line not heard)"));
    }
    if st.answered {
        drop(a);
        if let Some(l) = log { sh.lock().unwrap().event(l); }
        return true;
    }
    if no { st.fell = true; log = Some(format!("{name}: CHAT fallback {name} {item} {n}: the desk has none")); }
    else if st.since.elapsed() > ASK_WAIT { st.fell = true; log = Some(format!("{name}: CHAT fallback {name} {item} {n}: no answer in {} s", ASK_WAIT.as_secs())); }
    else if w.dist(spot.0, spot.1) > EARSHOT {
        if st.walked.is_none_or(|t| t.elapsed() > Duration::from_millis(1800)) { out.move_click(spot.0, spot.1, true); st.walked = Some(Instant::now()); }
    } else if st.last.is_none_or(|t| t.elapsed() >= ASK_EVERY) {
        out.say(&render_ask(true, item, n));
        st.last = Some(Instant::now());
        log = Some(format!("{name}: CHAT ask {name} {item} {n}"));
    }
    let fell = st.fell;
    drop(a);
    if let Some(l) = log { sh.lock().unwrap().event(l); }
    fell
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

/// One think of the coin_out owner at its desk: read the chat heard since the last think, answer `wtb coins <n>`
/// (`<asker> trade me` + queue them, or `<asker> no coins`), speak one reply per think, and log served trades.
pub fn owner_tick(owner: &str, spec: &crate::desk::DeskSpec, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>) {
    // (taken out of the map while we work: no Shared lock may be taken under a module static)
    let mut o = OWNERS.lock().unwrap().remove(owner).unwrap_or_default();
    let fresh = w.heard_seq.saturating_sub(o.mark).min(w.heard.len() as u64) as usize;
    o.mark = w.heard_seq;
    let lines: Vec<(String, String, u64)> = w.heard.iter().skip(w.heard.len() - fresh).cloned().collect();
    let me = norm_name(owner);
    let mut events: Vec<String> = Vec::new();
    for (i, (speaker, text, _)) in lines.iter().enumerate() {
        if *speaker == me { continue; }
        let Some(Msg::Ask { buy: true, item, n }) = parse(text) else { continue };
        let Some(obj) = item_id(&item) else { continue };
        if obj != crate::ids::COINS { continue; }
        let mut s = sh.lock().unwrap();
        let Some(m) = s.roster.iter().find(|m| norm_name(&m.name) == *speaker).cloned() else {
            // not ours: never goods; a human gets a polite word at most once per 5 min
            if !speaker.starts_with("pid") && o.bots_only.get(speaker).is_none_or(|t| t.elapsed() > BOTS_ONLY_EVERY) {
                o.bots_only.insert(speaker.clone(), Instant::now());
                o.replies.push_back("bots only".to_string());
            }
            continue;
        };
        let near = s.live.get(&m.name).and_then(|l| l.pos).is_some_and(|(x, z, lv)| lv == spec.level && w.dist(x, z) <= HEARING);
        if !near { continue; }
        // first speaker wins: someone already answered this asker (in this batch or before it), or we did lately
        let said = |t: &str| matches!(parse(t), Some(Msg::Trade { who }) if norm_name(&who) == *speaker);
        let taken = w.heard.iter().any(|(sp, t, _)| sp != speaker && said(t)) || lines[i + 1..].iter().any(|(sp, t, _)| sp != &me && said(t));
        if taken { continue; }
        if o.answered.get(speaker).is_some_and(|t| t.elapsed() < SERVED_QUIET) { continue; }
        let queued = s.desks.get(spec.name).is_some_and(|d| d.current.as_deref().is_some_and(|c| norm_name(c) == *speaker) || d.queue.iter().any(|q| norm_name(q) == *speaker));
        if queued { continue; }
        let have = w.inv.count(obj);
        let theirs = s.live.get(&m.name).map(|l| l.inv.iter().filter(|(o, _)| *o == obj).map(|(_, c)| *c).sum::<u32>()).unwrap_or(0);
        o.answered.insert(speaker.clone(), Instant::now());
        if n > 0 && have >= n {
            s.fleet.coin_need.entry(m.name.clone()).or_insert(theirs + n);
            crate::desk::enqueue(&mut s, spec, &m.name);
            o.replies.push_back(render_trade(&m.name));
            events.push(format!("{owner}: CHAT answer {} {item} {n}", m.name));
        } else {
            o.replies.push_back(render_no(&m.name, &item));
            events.push(format!("{owner}: CHAT answer {} {item} {n}: no coins (hold {have})", m.name));
        }
    }
    while o.replies.len() > 6 { o.replies.pop_front(); }
    // one public line per tick (socialProtect)
    if let Some(r) = o.replies.pop_front() { out.say(&r); }
    // a coin_out trade finished with an asker we answered: served
    let (done, last) = { let s = sh.lock().unwrap(); s.desks.get(spec.name).map(|d| (d.done, d.rates.back().cloned())).unwrap_or_default() };
    if done > o.done {
        if o.done > 0 || done == 1 {
            if let Some((partner, items, _)) = last {
                if o.answered.get(&norm_name(&partner)).is_some_and(|t| t.elapsed() < Duration::from_secs(600)) { events.push(format!("{owner}: CHAT served {partner} coins {items}")); }
            }
        }
        o.done = done;
    }
    OWNERS.lock().unwrap().insert(owner.to_string(), o);
    if !events.is_empty() { let mut s = sh.lock().unwrap(); for e in events { s.event(e); } }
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
    fn items() { assert_eq!(item_id("Coins"), Some(995)); assert_eq!(item_name(995), Some("coins")); assert_eq!(item_id("rune"), None); }
}
