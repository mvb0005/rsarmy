//! The render service: bots ask for a trip; a cached render answers at once, otherwise a background thread renders
//! it (≈ 0-300 ms; it never runs on a session task) and stores it for the future.
//!
//! - Key: start tile, goal, what the bot can use (the usable gated transports + how many fares it can pay + fragile),
//!   the dynamic avoid layer (deaths, failed transports) and the graph version. A render that needs fares or runes is
//!   never served to a bot without them.
//! - Join: a bot not standing on a cached start uses a cached trip to the same goal whose path passes within `JOIN`
//!   tiles of it (a suffix of a shortest path is a shortest path), if the server's own BFS walks it there in one click
//!   without a detour.
//! - Persisted to `bots/data/webwalk/cache.jsonl` (one render per line; renders of another graph version are
//!   dropped at load), plus measured trips (`{"stat": key, "ticks": n, "ok": bool}` lines) for the ETA.
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::graph::{Caps, Graph};
use super::pathfinder::{walk_tiles, PathFinder, Target};
use super::render::{Avoid, Goal, Render, Search, Step};

/// a cached trip is joined from up to this many tiles away (one move click, no detour)
pub const JOIN: i32 = 12;
/// a failed render is not retried for this long (same key)
const FAIL_TTL: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key { pub from: (u8, i32, i32), pub goal: String, pub caps: u64, pub avoid: u64 }
impl Key {
    pub fn text(&self) -> String { format!("{},{},{}>{}|{:016x}|{:016x}", self.from.0, self.from.1, self.from.2, self.goal, self.caps, self.avoid) }
}
/// everything but the start: trips that can be joined
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct GoalKey { goal: String, caps: u64, avoid: u64 }

pub enum Lookup { Ready(Arc<Render>), Pending, Failed(String) }

#[derive(Default, Clone, Debug)]
pub struct Stat { pub n: u32, pub ticks: u64, pub fails: u32 }

struct Inner {
    ready: HashMap<Key, Arc<Render>>,
    by_goal: HashMap<GoalKey, Vec<Arc<Render>>>,
    inflight: HashSet<Key>,
    failed: HashMap<Key, (String, Instant)>,
    stats: HashMap<String, Stat>,
    file: Option<std::fs::File>,
    renders: u64,
    hits: u64,
    joins: u64,
}

pub struct Service { g: &'static Graph, inner: Mutex<Inner>, tx: Mutex<mpsc::Sender<(Key, Goal, Caps, Avoid)>> }

/// Which gated transports these caps can use, how many fares they can pay, fragile or not: the cache-key part of Caps
pub fn caps_key(g: &Graph, c: &Caps) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    c.fragile.hash(&mut h);
    // which monsters count for this bot (fragile: all; sturdy: by its hitpoints and combat level)
    g.danger.key(c).hash(&mut h);
    // how much danger a trip may carry (sturdy: grows with the food carried), in steps of 50
    (c.risk_budget() / 50).hash(&mut h);
    c.fast.hash(&mut h);
    (c.coins / 30).min(8).hash(&mut h);
    for (i, t) in g.transports.iter().enumerate() {
        let gated = !t.req.stat.is_empty() || !t.req.varp.is_empty() || !t.req.items.is_empty() || !t.req.any_of.is_empty() || t.req.magic > 0 || !t.req.runes.is_empty();
        if gated && c.meets(&t.req) { i.hash(&mut h); }
    }
    h.finish()
}
pub fn avoid_key(a: &Avoid) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if a.deaths.len() >= super::render::DEATHS_BLOCK { a.deaths.hash(&mut h); }
    a.transports.hash(&mut h);
    h.finish()
}

/// the persisted cache: $RSARMY_WEBWALK_CACHE (the webwalk pod's volume), else next to the data
fn cache_path() -> PathBuf {
    std::env::var("RSARMY_WEBWALK_CACHE").map(PathBuf::from).unwrap_or_else(|_| super::data_dir().join("cache.jsonl"))
}

impl Service {
    /// The process-wide service (None without webwalk data)
    pub fn get() -> Option<&'static Service> {
        static S: std::sync::OnceLock<Option<Service>> = std::sync::OnceLock::new();
        S.get_or_init(|| super::graph().map(Service::start)).as_ref()
    }

    fn start(g: &'static Graph) -> Service {
        let (tx, rx) = mpsc::channel::<(Key, Goal, Caps, Avoid)>();
        let mut inner = Inner { ready: HashMap::new(), by_goal: HashMap::new(), inflight: HashSet::new(), failed: HashMap::new(), stats: HashMap::new(), file: None, renders: 0, hits: 0, joins: 0 };
        // load the persisted cache (this graph version only)
        let (mut kept, mut dropped) = (0, 0);
        if let Ok(t) = std::fs::read_to_string(cache_path()) {
            for line in t.lines() {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
                if let Some(k) = v["stat"].as_str() {
                    let s = inner.stats.entry(k.to_string()).or_default();
                    if v["ok"].as_bool().unwrap_or(false) { s.n += 1; s.ticks += v["ticks"].as_u64().unwrap_or(0); } else { s.fails += 1; }
                    continue;
                }
                let Ok(r) = serde_json::from_value::<Render>(v["r"].clone()) else { continue };
                if r.version != g.version { dropped += 1; continue; }
                let key = Key { from: r.from, goal: r.goal.key(), caps: v["caps"].as_u64().unwrap_or(0), avoid: v["avoid"].as_u64().unwrap_or(0) };
                let r = Arc::new(r);
                inner.by_goal.entry(GoalKey { goal: key.goal.clone(), caps: key.caps, avoid: key.avoid }).or_default().push(r.clone());
                inner.ready.insert(key, r);
                kept += 1;
            }
        }
        if kept + dropped > 0 { eprintln!("[webwalk] cache: {kept} renders loaded, {dropped} from another graph version dropped"); }
        inner.file = std::fs::OpenOptions::new().create(true).append(true).open(cache_path()).ok();
        let svc = Service { g, inner: Mutex::new(inner), tx: Mutex::new(tx) };
        // one render worker (its search state is ~100 MB; renders take milliseconds). It reaches the service through
        // Service::get(): no job can arrive before get() has returned it, so that never waits on the initialisation.
        std::thread::Builder::new().name("webwalk-render".into()).spawn(move || {
            let mut s = Search::new(g);
            while let Ok((key, goal, caps, avoid)) = rx.recv() {
                let res = s.render(g, key.from, &goal, &caps, &avoid);
                if let Some(svc) = Service::get() { svc.finish(key, res); }
            }
        }).expect("webwalk render thread");
        svc
    }

    fn finish(&self, key: Key, res: Result<Render, String>) {
        let mut i = self.inner.lock().unwrap();
        i.inflight.remove(&key);
        match res {
            Ok(r) => {
                i.renders += 1;
                if let Some(f) = i.file.as_mut() {
                    let line = serde_json::json!({ "caps": key.caps, "avoid": key.avoid, "r": &r });
                    let _ = writeln!(f, "{line}");
                }
                let r = Arc::new(r);
                i.by_goal.entry(GoalKey { goal: key.goal.clone(), caps: key.caps, avoid: key.avoid }).or_default().push(r.clone());
                i.ready.insert(key, r);
            }
            Err(e) => { i.failed.insert(key, (e, Instant::now())); }
        }
    }

    /// A trip from `from` to `goal` for a bot with `caps`: cached (exact, or joined), else rendered in the background.
    pub fn lookup(&self, from: (u8, i32, i32), goal: &Goal, caps: &Caps, avoid: &Avoid) -> Lookup {
        let key = Key { from, goal: goal.key(), caps: caps_key(self.g, caps), avoid: avoid_key(avoid) };
        // the shared service (its own pod, webwalk/remote.rs) when this process uses one and it answers
        if let Some(r) = super::remote::active() { if let Some(l) = r.lookup(&key, from, goal, caps, avoid) { return l; } }
        {
            let mut i = self.inner.lock().unwrap();
            if let Some(r) = i.ready.get(&key).cloned() { i.hits += 1; return Lookup::Ready(r); }
            if let Some((e, t)) = i.failed.get(&key) { if t.elapsed() < FAIL_TTL { return Lookup::Failed(e.clone()); } }
            if i.inflight.contains(&key) { return Lookup::Pending; }
        }
        if let Some(r) = self.join(&key, from) { self.inner.lock().unwrap().joins += 1; return Lookup::Ready(r); }
        let mut i = self.inner.lock().unwrap();
        i.inflight.insert(key.clone());
        drop(i);
        let _ = self.tx.lock().unwrap().send((key, goal.clone(), caps.clone(), avoid.clone()));
        Lookup::Pending
    }

    /// A cached trip to the same goal that passes near `from`: walk onto it (one certified click), then follow it.
    fn join(&self, key: &Key, from: (u8, i32, i32)) -> Option<Arc<Render>> {
        let cands: Vec<Arc<Render>> = self.inner.lock().unwrap().by_goal.get(&GoalKey { goal: key.goal.clone(), caps: key.caps, avoid: key.avoid }).cloned()?;
        thread_local! { static PF: std::cell::RefCell<PathFinder> = std::cell::RefCell::new(PathFinder::new()); }
        let mut best: Option<(i32, Arc<Render>, usize, (i32, i32))> = None;
        for r in &cands {
            // a trip whose end isn't in the goal (by today's arrival rule) is no trip to join
            let end = r.steps.iter().rev().find_map(|s| s.end()).unwrap_or(r.from);
            if !r.goal.reached(self.g, end.0, end.1, end.2) { continue; }
            // candidate join points: the start and every step end on our level
            let mut pts = vec![(0usize, (r.from.0, r.from.1, r.from.2))];
            for (k, s) in r.steps.iter().enumerate() { if let Some(e) = s.end() { pts.push((k + 1, e)); } }
            for (k, p) in pts {
                if p.0 != from.0 { continue; }
                let d = (p.1 - from.1).abs().max((p.2 - from.2).abs());
                if d > JOIN || best.as_ref().is_some_and(|b| b.0 <= d) { continue; }
                // the steps after the join point must not start with a door/transport we would skip the approach of
                let wps = PF.with(|pf| pf.borrow_mut().find_path(&self.g.map, from.0, (from.1, from.2), Target::tile(p.1, p.2), false, 25));
                let walked = walk_tiles((from.1, from.2), &wps);
                if (d > 0 && wps.last() != Some(&(p.1, p.2))) || walked.len() as i32 > d + 6 { continue; }
                best = Some((d, r.clone(), k, (p.1, p.2)));
            }
        }
        let (d, r, k, p) = best?;
        if k >= r.steps.len() && d == 0 && !r.goal.reached(self.g, from.0, from.1, from.2) { return None; }
        let mut steps = vec![];
        if d > 0 {
            let walked = PF.with(|pf| { let mut pf = pf.borrow_mut(); let w = pf.find_path(&self.g.map, from.0, (from.1, from.2), Target::tile(p.0, p.1), false, 25); walk_tiles((from.1, from.2), &w).len() });
            steps.push(Step::Walk { level: from.0, to: p, tiles: walked as u16 });
        }
        steps.extend(r.steps[k..].iter().cloned());
        let tiles = steps.iter().map(|s| if let Step::Walk { tiles, .. } = s { *tiles as u32 } else { 0 }).sum();
        let j = Render { from, goal: r.goal.clone(), steps, tiles, doors: r.doors, cost: r.cost, risk: r.risk, coins: r.coins, ms: 0, version: r.version.clone() };
        let j = Arc::new(j);
        self.inner.lock().unwrap().ready.insert(key.clone(), j.clone());
        Some(j)
    }

    /// Record a finished trip (measured ticks) for the ETA and the cache's stats
    pub fn measured(&self, key: &str, ticks: u64, ok: bool) {
        if let Some(r) = super::remote::active() { r.fire(serde_json::json!({ "op": "measured", "key": key, "ticks": ticks, "ok": ok })); }
        let mut i = self.inner.lock().unwrap();
        let s = i.stats.entry(key.to_string()).or_default();
        if ok { s.n += 1; s.ticks += ticks; } else { s.fails += 1; }
        if let Some(f) = i.file.as_mut() { let _ = writeln!(f, "{}", serde_json::json!({ "stat": key, "ticks": ticks, "ok": ok })); }
    }
    /// measured mean ticks for trips to this goal from this start (exact key text), if any
    pub fn measured_mean(&self, key: &str) -> Option<u64> { let i = self.inner.lock().unwrap(); i.stats.get(key).filter(|s| s.n > 0).map(|s| s.ticks / s.n as u64) }
    /// (renders, exact hits, joins, cached trips)
    pub fn counters(&self) -> (u64, u64, u64, usize) { let i = self.inner.lock().unwrap(); (i.renders, i.hits, i.joins, i.ready.len()) }
    pub fn graph(&self) -> &'static Graph { self.g }
}
