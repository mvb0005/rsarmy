//! The web-walking service as its own pod (`webwalkd`, StatefulSet `webwalk`; docs/BOTS.md): one renderer, one shared
//! cache (on its volume, kept across deploys), one ETA history, and every bot's live trip for the spectate map. Map data
//! and renderer updates deploy by redeploying this pod alone.
//!
//! The armies keep their own graph for executing trips (steps, `can_travel`, caps) and ask this service for renders.
//! A think never waits on the network: `lookup` answers from a local memo or returns Pending and a worker thread asks
//! the service, as the local service's background renderer does. If the service is unreachable, `lookup` returns None
//! and the caller renders locally (the army keeps walking).
//!
//! Wire: TCP, one JSON object per line each way.
//!   {"op":"lookup","from":[l,x,z],"goal":Goal,"caps":Caps,"avoid":Avoid} → {"ready":Render} | {"failed":why} | {"pending":true}
//!   {"op":"measured","key":k,"ticks":n,"ok":b} → {"ok":true}
//!   {"op":"paint","source":pod,"paint":{"paths":{..},"bots":[..]}} → {"ok":true}
//!   {"op":"info"} → {"renders":n,"hits":n,"joins":n,"cached":n,"paints":{pod:age_s}}
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::graph::Caps;
use super::render::{Avoid, Goal, Render};
use super::service::{Key, Lookup, Service};

const FAIL_TTL: Duration = Duration::from_secs(60);
/// after a connection failure, use the local renderer this long before trying the service again
const DOWN_FOR: Duration = Duration::from_secs(30);
const WORKERS: usize = 4;

// ---------- client (in the armies) ----------

enum Job { Lookup(Key, (u8, i32, i32), Goal, Caps, Avoid), Fire(serde_json::Value) }

pub struct Remote {
    pub addr: String,
    ready: Mutex<HashMap<Key, Arc<Render>>>,
    failed: Mutex<HashMap<Key, (String, Instant)>>,
    inflight: Mutex<HashSet<Key>>,
    down_until: Mutex<Option<Instant>>,
    tx: Mutex<mpsc::Sender<Job>>,
}

static ACTIVE: Mutex<Option<&'static Remote>> = Mutex::new(None);

/// The service this process uses, if any: set by `use_addr` (the control file's "webwalk") or env RSARMY_WEBWALK.
pub fn active() -> Option<&'static Remote> {
    let mut a = ACTIVE.lock().unwrap();
    if a.is_none() {
        if let Ok(addr) = std::env::var("RSARMY_WEBWALK") { if !addr.is_empty() { *a = Some(start(addr)); } }
    }
    *a
}

/// Point this process at a service ("" turns it off). Called by the control poll; a new address starts a new client.
pub fn use_addr(addr: &str) {
    let mut a = ACTIVE.lock().unwrap();
    match (&*a, addr.is_empty()) {
        (_, true) => *a = None,
        (Some(r), false) if r.addr == addr => {}
        _ => { eprintln!("[rcarmy] webwalk: renders from the service at {addr}"); *a = Some(start(addr.to_string())); }
    }
}

fn start(addr: String) -> &'static Remote {
    let (tx, rx) = mpsc::channel::<Job>();
    let r: &'static Remote = Box::leak(Box::new(Remote {
        addr: addr.clone(), ready: Mutex::new(HashMap::new()), failed: Mutex::new(HashMap::new()),
        inflight: Mutex::new(HashSet::new()), down_until: Mutex::new(None), tx: Mutex::new(tx),
    }));
    let rx = Arc::new(Mutex::new(rx));
    for i in 0..WORKERS {
        let rx = rx.clone();
        let _ = std::thread::Builder::new().name(format!("webwalk-remote-{i}")).spawn(move || worker(r, rx));
    }
    r
}

impl Remote {
    fn down(&self) -> bool { self.down_until.lock().unwrap().is_some_and(|t| Instant::now() < t) }

    /// None = the service is down: render locally. Otherwise the same answers as the local service.
    pub fn lookup(&self, key: &Key, from: (u8, i32, i32), goal: &Goal, caps: &Caps, avoid: &Avoid) -> Option<Lookup> {
        if self.down() { return None; }
        if let Some(r) = self.ready.lock().unwrap().get(key) { return Some(Lookup::Ready(r.clone())); }
        if let Some((e, t)) = self.failed.lock().unwrap().get(key) { if t.elapsed() < FAIL_TTL { return Some(Lookup::Failed(e.clone())); } }
        if !self.inflight.lock().unwrap().insert(key.clone()) { return Some(Lookup::Pending); }
        let _ = self.tx.lock().unwrap().send(Job::Lookup(key.clone(), from, goal.clone(), caps.clone(), avoid.clone()));
        Some(Lookup::Pending)
    }

    /// fire and forget (a measured trip, a paint)
    pub fn fire(&self, v: serde_json::Value) { if !self.down() { let _ = self.tx.lock().unwrap().send(Job::Fire(v)); } }
}

fn worker(r: &'static Remote, rx: Arc<Mutex<mpsc::Receiver<Job>>>) {
    let mut conn: Option<(TcpStream, BufReader<TcpStream>)> = None;
    loop {
        let job = { let rx = rx.lock().unwrap(); match rx.recv() { Ok(j) => j, Err(_) => return } };
        let (req, key) = match &job {
            Job::Lookup(k, from, goal, caps, avoid) => (serde_json::json!({ "op": "lookup", "from": [from.0, from.1, from.2], "goal": goal, "caps": caps, "avoid": avoid }), Some(k.clone())),
            Job::Fire(v) => (v.clone(), None),
        };
        let reply = call(&r.addr, &mut conn, &req);
        match (reply, key) {
            (Ok(v), Some(k)) => {
                r.inflight.lock().unwrap().remove(&k);
                if let Some(rd) = v.get("ready").and_then(|x| serde_json::from_value::<Render>(x.clone()).ok()) {
                    r.ready.lock().unwrap().insert(k, Arc::new(rd));
                } else if let Some(e) = v["failed"].as_str() {
                    r.failed.lock().unwrap().insert(k, (e.to_string(), Instant::now()));
                } // pending (the service is still rendering): the next lookup asks again
            }
            (Ok(_), None) => {}
            (Err(e), k) => {
                if let Some(k) = k { r.inflight.lock().unwrap().remove(&k); }
                conn = None;
                let mut d = r.down_until.lock().unwrap();
                if d.is_none_or(|t| Instant::now() >= t) { eprintln!("[rcarmy] webwalk: service at {} unreachable ({e}); rendering locally for {} s", r.addr, DOWN_FOR.as_secs()); }
                *d = Some(Instant::now() + DOWN_FOR);
            }
        }
    }
}

fn call(addr: &str, conn: &mut Option<(TcpStream, BufReader<TcpStream>)>, req: &serde_json::Value) -> std::io::Result<serde_json::Value> {
    if conn.is_none() {
        let s = TcpStream::connect(addr)?;
        s.set_read_timeout(Some(Duration::from_secs(20)))?;
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        s.set_nodelay(true)?;
        let rd = BufReader::new(s.try_clone()?);
        *conn = Some((s, rd));
    }
    let (s, rd) = conn.as_mut().unwrap();
    let mut line = req.to_string(); line.push('\n');
    s.write_all(line.as_bytes())?;
    let mut out = String::new();
    if rd.read_line(&mut out)? == 0 { return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "service closed")); }
    serde_json::from_str(&out).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

// ---------- server (webwalkd) ----------

static PAINTS: Mutex<Option<HashMap<String, (Instant, serde_json::Value)>>> = Mutex::new(None);

/// Serve renders on `addr` from this process's local service (with its cache), and push the merged live trips of every
/// army to the spectate map (`paths_url`, POST, every 2 s).
pub fn serve(addr: &str, svc: &'static Service, paths_url: Option<String>) -> anyhow::Result<()> {
    let l = std::net::TcpListener::bind(addr)?;
    eprintln!("[webwalkd] serving renders on {addr} (graph {})", svc.graph().version);
    if let Some(url) = paths_url { let _ = std::thread::Builder::new().name("paths".into()).spawn(move || push_paths(&url)); }
    for c in l.incoming() {
        let Ok(c) = c else { continue };
        let _ = std::thread::Builder::new().name("conn".into()).spawn(move || { let _ = conn(c, svc); });
    }
    Ok(())
}

fn conn(c: TcpStream, svc: &'static Service) -> std::io::Result<()> {
    c.set_nodelay(true)?;
    let mut w = c.try_clone()?;
    for line in BufReader::new(c).lines() {
        let line = line?;
        let v: serde_json::Value = match serde_json::from_str(&line) { Ok(v) => v, Err(e) => { writeln!(w, "{}", serde_json::json!({ "error": e.to_string() }))?; continue } };
        let reply = match v["op"].as_str() {
            Some("lookup") => lookup(svc, &v),
            Some("measured") => {
                svc.measured(v["key"].as_str().unwrap_or(""), v["ticks"].as_u64().unwrap_or(0), v["ok"].as_bool().unwrap_or(false));
                serde_json::json!({ "ok": true })
            }
            Some("paint") => {
                let src = v["source"].as_str().unwrap_or("?").to_string();
                PAINTS.lock().unwrap().get_or_insert_with(HashMap::new).insert(src, (Instant::now(), v["paint"].clone()));
                serde_json::json!({ "ok": true })
            }
            Some("info") => {
                let (renders, hits, joins, cached) = svc.counters();
                let paints: HashMap<String, u64> = PAINTS.lock().unwrap().as_ref().map(|m| m.iter().map(|(k, (t, _))| (k.clone(), t.elapsed().as_secs())).collect()).unwrap_or_default();
                serde_json::json!({ "renders": renders, "hits": hits, "joins": joins, "cached": cached, "paints": paints, "graph": svc.graph().version })
            }
            _ => serde_json::json!({ "error": "unknown op" }),
        };
        writeln!(w, "{reply}")?;
    }
    Ok(())
}

fn lookup(svc: &'static Service, v: &serde_json::Value) -> serde_json::Value {
    let parse = || -> Option<((u8, i32, i32), Goal, Caps, Avoid)> {
        let f = v["from"].as_array()?;
        let from = (f.first()?.as_u64()? as u8, f.get(1)?.as_i64()? as i32, f.get(2)?.as_i64()? as i32);
        Some((from, serde_json::from_value(v["goal"].clone()).ok()?, serde_json::from_value(v["caps"].clone()).ok()?, serde_json::from_value(v["avoid"].clone()).ok()?))
    };
    let Some((from, goal, caps, avoid)) = parse() else { return serde_json::json!({ "failed": "bad lookup request" }) };
    // the local service renders in its background thread: wait for it here (this is the connection's own thread)
    let t = Instant::now();
    loop {
        match svc.lookup(from, &goal, &caps, &avoid) {
            Lookup::Ready(r) => return serde_json::json!({ "ready": &*r }),
            Lookup::Failed(e) => return serde_json::json!({ "failed": e }),
            Lookup::Pending if t.elapsed() < Duration::from_secs(15) => std::thread::sleep(Duration::from_millis(20)),
            Lookup::Pending => return serde_json::json!({ "pending": true }),
        }
    }
}

/// every army's live trips, merged, to the spectate map (overseer/web: POST /paths)
fn push_paths(url: &str) {
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let (mut paths, mut bots) = (serde_json::Map::new(), vec![]);
        if let Some(m) = PAINTS.lock().unwrap().as_mut() {
            m.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(15));
            for (_, (_, p)) in m.iter() {
                if let Some(ps) = p["paths"].as_object() { for (k, v) in ps { paths.insert(k.clone(), v.clone()); } }
                if let Some(bs) = p["bots"].as_array() { bots.extend(bs.iter().cloned()); }
            }
        }
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let body = serde_json::json!({ "updated": ms, "paths": paths, "bots": bots }).to_string();
        if let Err(e) = http_post(url, &body) { eprintln!("[webwalkd] paths → {url}: {e}"); std::thread::sleep(Duration::from_secs(10)); }
    }
}

/// a tiny HTTP/1.1 POST (no client crate in the tree for this)
fn http_post(url: &str, body: &str) -> std::io::Result<()> {
    let rest = url.strip_prefix("http://").ok_or_else(|| std::io::Error::other("http:// only"))?;
    let (hostport, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, "/".into()));
    let mut s = TcpStream::connect(hostport)?;
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    write!(s, "POST {path} HTTP/1.1\r\nHost: {hostport}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())?;
    let mut status = String::new();
    BufReader::new(s).read_line(&mut status)?;
    if status.contains(" 2") { Ok(()) } else { Err(std::io::Error::other(format!("HTTP {}", status.trim()))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The request/answer types survive the wire.
    #[test]
    fn caps_avoid_goal_round_trip() {
        let mut c = Caps::default(); c.coins = 30; c.items.insert(995, 30); c.levels.insert(6, 40); c.hp = 38;
        let a = Avoid { deaths: vec![(3200, 3200)], transports: vec!["boat".into()] };
        let c2: Caps = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
        let a2: Avoid = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!((c2.coins, c2.items.get(&995), c2.hp), (30, Some(&30), 38));
        assert_eq!(a2.transports, vec!["boat".to_string()]);
    }
}
