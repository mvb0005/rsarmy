//! fleet: the curriculum fleet (docs/CURRICULUM.md, swarm::fleet). Our own rsarmy world only.
//!
//!   fleet [--size 5] [--gatherers 2] [--host 127.0.0.1] [--port 43594] [--web-port 8888]
//!         [--roster bots/data/fleet-roster.json] [--status .tui/fleet.json] [--control .tui/fleet-control.json]
//!
//! Control file (polled every 2 s): {"size": N, "gatherers": G, "paused": ["Ada Smith"], "shutdown": true}.
//! `size` counts every member (1 Quartermaster + G gatherers + the rest questers, who move on to interim jobs).
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use swarm::exec::{Exec, Status};
use swarm::fleet::{self, FJob, FMember, Shared, Sites};
use swarm::ids::*;
use swarm::net::{self, Endpoint, Session};
use swarm::routes::{self, Route};
use swarm::world::{Region, World};
use tokio::io::AsyncReadExt;

struct Args { size: usize, gatherers: usize, host: String, port: u16, web_port: u16, roster: String, status: String, control: String, routes: Vec<String>, sites: String, key: String }

fn args() -> Result<Args> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let tui = std::env::var("RSARMY_TUI").unwrap_or_else(|_| format!("{root}/../.tui"));
    let mut a = Args { size: 5, gatherers: 2, host: "127.0.0.1".into(), port: 43594, web_port: 8888,
        roster: format!("{root}/data/fleet-roster.json"), status: format!("{tui}/fleet.json"), control: format!("{tui}/fleet-control.json"),
        routes: vec![format!("{root}/data/routes.json"), format!("{root}/data/fleet-routes.json")], sites: format!("{root}/data/fleet-sites.json"),
        key: format!("{root}/keys/login-rsa.json") };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--size" => a.size = v()?.parse()?, "--gatherers" => a.gatherers = v()?.parse()?, "--host" => a.host = v()?, "--port" => a.port = v()?.parse()?,
            "--web-port" => a.web_port = v()?.parse()?, "--roster" => a.roster = v()?, "--status" => a.status = v()?, "--control" => a.control = v()?,
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    Ok(a)
}

/// Grow the roster to `size`: the first member is the Quartermaster, the next `gatherers` mine for it, the rest quest.
fn grow(s: &mut Shared, size: usize, gatherers: usize, questers: usize, sites: &Sites) -> Option<String> {
    if s.roster.len() >= size { return None; }
    let names = fleet::names();
    let name = names.into_iter().find(|n| !s.roster.iter().any(|m| &m.name == n))?;
    let job = if s.count(FJob::Quartermaster) == 0 { FJob::Quartermaster } else if s.count(FJob::Gatherer) < gatherers { FJob::Gatherer }
        else if s.count(FJob::Quester) < questers { FJob::Quester } else { FJob::Woodcutter };
    s.roster.push(FMember { name: name.clone(), job, site: None, doric: false });
    // beyond the quester slots: straight to a wide interim job; drafted for Doric when a slot frees up
    if job == FJob::Woodcutter { s.assign_job(&name, sites); }
    s.save_roster();
    s.event(format!("enlisted {name} as {:?}", s.member(&name).map(|m| m.job)));
    Some(name)
}

/// Keep `questers` bots on Doric's Quest: draft interim bots that haven't done it (they keep their site slot freed).
fn draft(s: &mut Shared, questers: usize) {
    if s.count(FJob::Quester) >= questers { return; }
    let can_kit = s.stock.iter().zip(fleet::KIT.iter()).all(|(st, (_, _, n))| st >= n);
    if !can_kit { return; }
    if let Some(m) = s.roster.iter_mut().find(|m| !m.doric && matches!(m.job, FJob::Woodcutter | FJob::Miner | FJob::Fisher)) {
        let n = m.name.clone(); m.job = FJob::Quester; m.site = None;
        s.event(format!("{n}: drafted for Doric's Quest")); s.save_roster();
    }
}

type Appr = Arc<HashMap<(u16, i32, i32), (i32, i32)>>;
struct Ctx { ep: Endpoint, sh: Arc<Mutex<Shared>>, routes: Arc<HashMap<String, Route>>, appr: Appr, sites: Arc<Sites> }

async fn bot(name: String, cx: Arc<Ctx>) {
    loop {
        if cx.sh.lock().unwrap().shutdown { return; }
        if cx.sh.lock().unwrap().paused.contains(&name) { tokio::time::sleep(Duration::from_secs(2)).await; continue; }
        let (stream, enc, dec) = match net::connect(&cx.ep, &name, fleet::PASS).await {
            Ok(c) => c,
            Err(e) => {
                let t = net::transient_login_error(&e);
                cx.sh.lock().unwrap().event(format!("{name}: {e:#}{}", if t { "; retrying" } else { "" }));
                tokio::time::sleep(Duration::from_secs(if t { 6 } else { 30 })).await;
                continue;
            }
        };
        cx.sh.lock().unwrap().event(format!("{name}: logged in"));
        let end = session(&name, Session::new(stream, enc, dec), &cx).await;
        { let mut s = cx.sh.lock().unwrap(); if let Some(l) = s.live.get_mut(&name) { l.online = false; } s.event(format!("{name}: session ended: {end}")); }
        if end == "shutdown" { return; }
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
}

async fn session(name: &str, mut ss: Session, cx: &Ctx) -> String {
    let sh = &cx.sh;
    let mut w = World::default();
    let mut exec = Exec::new(cx.routes.clone(), cx.appr.clone());
    let mut ft = fleet::FTrade::default();
    let mut rot = fleet::Rot::default();
    let mut ev = swarm::events::EventCtl::default();
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let mut think = tokio::time::interval(Duration::from_millis(300));
    let mut rbuf = vec![0u8; 32768];
    let t0 = Instant::now();
    let mut fails_row = 0u32;
    let mut backoff = Instant::now();
    let mut trade_since: Option<Instant> = None;
    let mut ui_seen: (Option<u16>, Option<u16>, Instant) = (None, None, Instant::now());
    let mut last_dismiss = Instant::now();
    let mut last_wield = Instant::now();
    let mut trade_seen: Option<Instant> = None;
    loop {
        tokio::select! {
            _ = keepalive.tick() => ss.out.keepalive(),
            r = ss.stream.read(&mut rbuf) => {
                let n = match r { Ok(0) => return "server closed connection".into(), Ok(n) => n, Err(e) => return format!("read error: {e}") };
                ss.frames.push(&rbuf[..n]);
                loop {
                    match ss.frames.next() { Ok(Some(f)) => w.on_frame(f.opcode, &f.body), Ok(None) => break, Err(e) => return format!("DESYNC: {e}") }
                }
                if w.logged_out { return "server sent LOGOUT".into(); }
                if fleet::in_trade(&w) || w.messages.iter().any(|m| m.contains(":tradereq:")) { think.reset_immediately(); }
            }
            _ = think.tick() => {
                let (paused, shutdown) = { let s = sh.lock().unwrap(); (s.paused.contains(name), s.shutdown) };
                if paused || shutdown {
                    ss.out.close_modal(); ss.out.logout(); let _ = ss.flush().await;
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    return if shutdown { "shutdown".into() } else { "paused".into() };
                }
                if w.pos().is_none() && t0.elapsed() < Duration::from_secs(20) { continue; }
                let Some(m) = sh.lock().unwrap().member(name).cloned() else { return "not in roster".into() };
                // messages: trade requests (the desk), Doric's reward
                let msgs: Vec<String> = w.messages.drain(..).collect();
                for msg in &msgs {
                    if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == FJob::Quartermaster { sh.lock().unwrap().desk.req = Some((who.to_string(), Instant::now())); } }
                    if m.job == FJob::Quartermaster && msg.contains("Accepted trade") { fleet::qm_trade_done(&w, sh); }
                    if m.job == FJob::Quester && msg.contains("hands you 180 coins") && !m.doric {
                        let mut s = sh.lock().unwrap();
                        if let Some(mm) = s.member_mut(name) { mm.doric = true; }
                        s.doric_done += 1;
                        let sites = cx.sites.clone();
                        s.assign_interim(name, &sites);
                        exec.set(vec![]);
                    }
                    if msg.contains("Oh dear, you are dead") { sh.lock().unwrap().event(format!("{name}: DIED near {:?}", w.pos())); }
                    if msg.contains("advanced") || msg.contains("You need") || msg.contains("can't reach") { sh.lock().unwrap().event(format!("{name}: \"{msg}\"")); }
                }
                // the server's word on Doric: its reward is exactly 1,300 Mining xp, and questers mine nothing else
                if m.job == FJob::Quester && w.stats.contains_key(&STAT_MINING) {
                    let done = w.xp(STAT_MINING) >= 1300;
                    let mut s = sh.lock().unwrap();
                    if done != m.doric {
                        if let Some(mm) = s.member_mut(name) { mm.doric = done; }
                        s.event(format!("{name}: Doric {} (Mining xp {})", if done { "done" } else { "NOT done: flag corrected" }, w.xp(STAT_MINING)));
                        if done { s.doric_done += 1; }
                        s.save_roster();
                    }
                    if done { let sites = cx.sites.clone(); s.assign_interim(name, &sites); exec.set(vec![]); }
                }
                let m = sh.lock().unwrap().member(name).cloned().unwrap();
                // watchdogs: a trade window open 20 s is dead; any other interface stuck 30 s is closed
                if fleet::in_trade(&w) { trade_seen = Some(Instant::now()); let t = *trade_since.get_or_insert_with(Instant::now); if t.elapsed() > Duration::from_secs(20) {
                    sh.lock().unwrap().event(format!("{name}: watchdog: trade window open 20 s; closing")); ss.out.close_modal(); w.main_if = None; trade_since = None;
                } } else { trade_since = None; }
                if (w.main_if, w.chat) != (ui_seen.0, ui_seen.1) { ui_seen = (w.main_if, w.chat, Instant::now()); }
                else if (w.main_if.is_some() || w.chat.is_some()) && !fleet::in_trade(&w) && !exec.in_dialog() && !exec.label().starts_with("bank") && ui_seen.2.elapsed() > Duration::from_secs(30) {
                    sh.lock().unwrap().event(format!("{name}: watchdog: interface {:?}/{:?} stuck 30 s; closing", w.main_if, w.chat));
                    ss.out.resume(); ss.out.close_modal(); w.main_if = None; w.chat = None; ui_seen = (None, None, Instant::now());
                }
                if fleet::in_trade(&w) && exec.busy() { exec.set(vec![]); }
                // wield the tool (frees a slot; woodcutting/mining work with it worn)
                if !fleet::in_trade(&w) && w.chat.is_none() && last_wield.elapsed() > Duration::from_secs(3) && w.region() == Region::Surface {
                    let tool = match m.job { FJob::Gatherer | FJob::Miner => Some(BRONZE_PICKAXE), FJob::Woodcutter => Some(fleet::AXE), _ => None };
                    if let Some(t) = tool { if let Some(slot) = w.inv.first_slot(t) { ss.out.wield_slot(t, slot); last_wield = Instant::now(); } }
                }
                // random events pre-empt the plan
                let on_stage = ev.mime_tick(&w, &mut ss.out) || (!fleet::in_trade(&w) && ev.cube_tick(&w, &mut ss.out));
                if !on_stage {
                    let trading = fleet::in_trade(&w);
                    if let Some(p) = ev.interrupt(name, &mut w, trading, exec.busy(), &HashMap::new(), &[]) { if trading { ss.out.close_modal(); w.main_if = None; } exec.set(p); }
                    else if !exec.in_dialog() && ev.housekeeping(&w, &mut ss.out, false, trading) == 2 && !exec.label().starts_with("wait") {
                        exec.set(vec![swarm::exec::Action::Wait { until: swarm::exec::Cond::All(vec![swarm::exec::Cond::Lacks(swarm::events::OBJ_GENIE_LAMP), swarm::exec::Cond::Lacks(swarm::events::OBJ_PICKAXE_HANDLE)]), timeout: 6 }]);
                    }
                }
                for l in ev.log.drain(..) { sh.lock().unwrap().event(format!("{name}: {l}")); }
                let at_desk = fleet::wants_desk(&m, &w, &cx.sites);
                let trade_recent = trade_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
                if !on_stage && !exec.busy() && Instant::now() >= backoff && !trade_recent && !at_desk {
                    let p = fleet::plan(&m, &w, &cx.routes, &cx.sites, &mut rot, sh);
                    if !p.is_empty() { exec.set(p); }
                }
                match if on_stage { Status::Running } else { exec.tick(&w, &mut ss.out) } {
                    Status::Failed(why) => {
                        fails_row += 1; rot.fails += 1;
                        backoff = Instant::now() + Duration::from_secs(1);
                        let quiet = why.contains("loc") && why.contains("timed out"); // depleted rock / felled tree: expected
                        { let mut s = sh.lock().unwrap(); let l = s.live.entry(name.into()).or_default(); l.fails += 1; l.last_error = why.clone(); if !quiet { s.event(format!("{name}: FAIL {why}")); } }
                        if fails_row >= 12 { ss.out.logout(); let _ = ss.flush().await; return format!("too many failures (last: {why}); relogging"); }
                    }
                    Status::Done => { fails_row = 0; rot.fails = 0; }
                    _ => {}
                }
                // stray chat boxes (level-ups) make us "busy" to other players
                if w.chat.is_some() && !on_stage && !exec.busy() && !fleet::in_trade(&w) && last_dismiss.elapsed() >= Duration::from_millis(1200) {
                    ss.out.resume(); ss.out.close_modal(); w.chat = None; last_dismiss = Instant::now();
                }
                // desk roles
                if m.job == FJob::Quartermaster && !exec.busy() && w.dist(cx.sites.qm_spot[0], cx.sites.qm_spot[1]) <= 8 {
                    fleet::qm_tick(&w, &mut ss.out, sh, &mut ft, (cx.sites.qm_spot[0], cx.sites.qm_spot[1]));
                } else if at_desk && !exec.busy() {
                    fleet::partner_tick(name, &w, &mut ss.out, sh, &mut ft, m.job == FJob::Gatherer);
                }
                {
                    let mut s = sh.lock().unwrap();
                    let l = s.live.entry(name.into()).or_default();
                    l.online = true; l.pos = w.pos(); l.pid = w.pid; l.region = format!("{:?}", w.region()); l.energy = w.run_energy;
                    l.state = if exec.busy() { exec.label() } else if at_desk { "at the desk".into() } else if l.state.starts_with("lost") { l.state.clone() } else { "thinking".into() };
                    l.levels = (w.level(fleet::STAT_WOODCUTTING), w.level(fleet::STAT_FISHING), w.level(STAT_MINING));
                    l.xp = (w.xp(fleet::STAT_WOODCUTTING), w.xp(fleet::STAT_FISHING), w.xp(STAT_MINING));
                }
            }
        }
        if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
    }
}

fn read_control(path: &str, sh: &Arc<Mutex<Shared>>, size: &mut usize, gatherers: &mut usize, questers: &mut usize) {
    let Ok(txt) = std::fs::read_to_string(path) else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { return };
    let mut s = sh.lock().unwrap();
    if v["shutdown"] == true && !s.shutdown { s.shutdown = true; s.event("control: shutdown; logging everyone out".into()); }
    if let Some(n) = v["size"].as_u64() { *size = n as usize; }
    if let Some(n) = v["gatherers"].as_u64() { *gatherers = n as usize; }
    if let Some(n) = v["questers"].as_u64() { *questers = n as usize; }
    let paused: std::collections::HashSet<String> = v["paused"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    if paused != s.paused { s.event(format!("control: paused {paused:?}")); s.paused = paused; }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() -> Result<()> {
    let a = args()?;
    let mut rt: HashMap<String, Route> = HashMap::new();
    let mut ap: HashMap<(u16, i32, i32), (i32, i32)> = HashMap::new();
    for p in &a.routes { rt.extend(routes::load(p)?); ap.extend(routes::load_approach(p)?); }
    let sites = Arc::new(Sites::load(&a.sites)?);
    let roster: Vec<FMember> = std::fs::read_to_string(&a.roster).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let sh = Arc::new(Mutex::new(Shared { roster, roster_path: a.roster.clone(), started: fleet::epoch(), ..Default::default() }));
    let (mut size, mut gatherers, mut questers) = (a.size, a.gatherers, 10usize);
    read_control(&a.control, &sh, &mut size, &mut gatherers, &mut questers);
    { let mut s = sh.lock().unwrap(); let n = s.roster.len(); s.event(format!("fleet up: {} routes, {} sites, roster {n} (size {size}, gatherers {gatherers})", rt.len(), sites.sites.len())); }
    let cx = Arc::new(Ctx { ep: Endpoint::new(&a.host, a.port, a.web_port, &a.key).await?, sh: sh.clone(), routes: Arc::new(rt), appr: Arc::new(ap), sites });
    {
        let sh = sh.clone();
        tokio::spawn(async move {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
            tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
            let mut s = sh.lock().unwrap(); s.shutdown = true; s.event("signal: shutdown; logging everyone out".into());
        });
    }
    let spawn = |n: String| { let cx = cx.clone(); tokio::spawn(async move {
        loop {
            let r = tokio::spawn(bot(n.clone(), cx.clone())).await;
            match r { Err(e) if e.is_panic() => { cx.sh.lock().unwrap().event(format!("{n}: PANIC; restarting")); tokio::time::sleep(Duration::from_secs(5)).await; } _ => return }
        }
    }) };
    let mut handles = vec![];
    let existing: Vec<String> = sh.lock().unwrap().roster.iter().map(|m| m.name.clone()).collect();
    let mut tick = 0u64;
    // roster order: the Quartermaster, gatherers and questers log in first (pop takes from the back)
    let mut pending: Vec<String> = existing.into_iter().rev().collect();
    loop {
        // one login per 1.5 s (fresh registrations bcrypt synchronously on the login server)
        if let Some(n) = pending.pop() { handles.push(spawn(n)); }
        else { let g = grow(&mut sh.lock().unwrap(), size, gatherers, questers, &cx.sites); if let Some(n) = g { handles.push(spawn(n)); } }
        if tick % 20 == 0 { draft(&mut sh.lock().unwrap(), questers); }
        tokio::time::sleep(Duration::from_millis(1500)).await;
        tick += 1;
        if tick % 2 == 0 {
            read_control(&a.control, &sh, &mut size, &mut gatherers, &mut questers);
            let j = sh.lock().unwrap().status_json();
            let tmp = format!("{}.tmp", a.status);
            if std::fs::write(&tmp, serde_json::to_vec_pretty(&j).unwrap()).is_ok() { let _ = std::fs::rename(&tmp, &a.status); }
            if tick % 40 == 0 {
                eprintln!("[fleet] STATUS online={} members={} doric_done={} kits={} stock={:?} jobs={}", j["online"], j["members"], j["doric_done"], j["qm"]["kits_given"], sh.lock().unwrap().stock, j["jobs"]);
            }
        }
        if sh.lock().unwrap().shutdown { break; }
    }
    for h in handles { let _ = h.await; }
    Ok(())
}
