//! rcarmy: the runecrafting army. One Crafter + N Runners on our own rsarmy world (never anyone else's server).
//!
//!   rcarmy [--runners 6] [--host 127.0.0.1] [--port 43594] [--web-port 8888]
//!          [--roster bots/data/rcarmy-roster.json] [--status .tui/rcarmy.json] [--control .tui/rcarmy-control.json]
//!
//! Writes a status JSON every second (TUI: overseer/tui "RC Army" view). The control file (written by the TUI) can
//! pause/resume bots and change the active runner count: {"paused": ["Flint"], "runners": 8}.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use swarm::army::{self, Job, Member, Shared, TradeCtl};
use swarm::exec::{Exec, Status};
use swarm::ids::*;
use swarm::net::{self, Endpoint, Session};
use swarm::routes::{self, Route};
use swarm::world::World;
use tokio::io::AsyncReadExt;

const PASS: &str = "rsarmy-rc";

struct Args { runners: usize, host: String, port: u16, web_port: u16, roster: String, status: String, control: String, routes: String, key: String }

fn args() -> Result<Args> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut a = Args { runners: 6, host: "127.0.0.1".into(), port: 43594, web_port: 8888,
        roster: format!("{root}/data/rcarmy-roster.json"), status: format!("{root}/../.tui/rcarmy.json"),
        control: format!("{root}/../.tui/rcarmy-control.json"), routes: format!("{root}/data/routes.json"), key: format!("{root}/keys/login-rsa.json") };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--runners" => a.runners = v()?.parse()?, "--host" => a.host = v()?, "--port" => a.port = v()?.parse()?,
            "--web-port" => a.web_port = v()?.parse()?, "--roster" => a.roster = v()?, "--status" => a.status = v()?, "--control" => a.control = v()?,
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    Ok(a)
}

fn load_roster(path: &str, runners: usize) -> Vec<Member> {
    let mut roster: Vec<Member> = std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let names = army::names();
    if roster.is_empty() { roster.push(Member { name: names[0].into(), job: Job::Crafter, stage: army::stage::TUTORIAL }); }
    let mut i = 1;
    while roster.iter().filter(|m| m.job != Job::Crafter).count() < runners && i < names.len() {
        if !roster.iter().any(|m| m.name == names[i]) { roster.push(Member { name: names[i].into(), job: Job::Runner, stage: army::stage::TUTORIAL }); }
        i += 1;
    }
    roster
}

type Appr = Arc<HashMap<(u16, i32, i32), (i32, i32)>>;

async fn bot(name: String, ep: Endpoint, sh: Arc<Mutex<Shared>>, routes: Arc<HashMap<String, Route>>, appr: Appr) {
    loop {
        if sh.lock().unwrap().shutdown { return; }
        let paused = { let s = sh.lock().unwrap(); s.paused.contains(&name) || s.parked.contains(&name) };
        if paused { tokio::time::sleep(Duration::from_secs(2)).await; continue; }
        let (stream, enc, dec) = match net::connect(&ep, &name, PASS).await {
            Ok(c) => c,
            Err(e) => {
                let t = net::transient_login_error(&e);
                { sh.lock().unwrap().event(format!("{name}: {e:#}{}", if t { "; retrying" } else { "" })); }
                tokio::time::sleep(Duration::from_secs(if t { 6 } else { 30 })).await;
                continue;
            }
        };
        { sh.lock().unwrap().event(format!("{name}: logged in")); }
        let end = session(&name, Session::new(stream, enc, dec), &sh, routes.clone(), appr.clone()).await;
        { let mut s = sh.lock().unwrap(); if let Some(l) = s.live.get_mut(&name) { l.online = false; } s.event(format!("{name}: session ended: {end}")); }
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
}

async fn session(name: &str, mut ss: Session, sh: &Arc<Mutex<Shared>>, routes: Arc<HashMap<String, Route>>, appr: Appr) -> String {
    let mut w = World::default();
    let mut exec = Exec::new(routes, appr);
    let mut tc = TradeCtl::default();
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let mut think = tokio::time::interval(Duration::from_millis(300));
    let mut rbuf = vec![0u8; 32768];
    let mut ess_prev = 0u32;
    let mut consecutive_fails = 0u32;
    let mut backoff_until = Instant::now();
    let mut job = sh.lock().unwrap().roster.iter().find(|m| m.name == name).map(|m| m.job).unwrap_or(Job::Runner);
    let t0 = Instant::now();
    let mut last_dismiss = Instant::now();
    let mut ev = swarm::events::EventCtl::default();
    // no pickaxe, no coins, nothing to sell, empty bank: nothing a player could do alone → park (log out)
    let mut broke = 0u32;
    let mut pos_hist: std::collections::VecDeque<Option<(i32, i32, u8)>> = Default::default();
    loop {
        tokio::select! {
            _ = keepalive.tick() => ss.out.keepalive(),
            r = ss.stream.read(&mut rbuf) => {
                let n = match r { Ok(0) => return "server closed connection".into(), Ok(n) => n, Err(e) => return format!("read error: {e}") };
                ss.frames.push(&rbuf[..n]);
                loop {
                    match ss.frames.next() {
                        Ok(Some(f)) => w.on_frame(f.opcode, &f.body),
                        Ok(None) => break,
                        Err(e) => return format!("DESYNC: {e}"),
                    }
                }
                if w.logged_out { return "server sent LOGOUT".into(); }
                let ess = w.inv.count(ESSENCE);
                let (trading, ferrying) = { let s = sh.lock().unwrap(); (s.trade.current.is_some(), s.ferry_q.current.is_some()) };
                if job == Job::Crafter && ess > ess_prev && trading { army::desk_trade_done(sh, ess - ess_prev, army::Desk::Crafter); }
                if job == Job::Ferry && ess > ess_prev && ferrying && w.region() == swarm::world::Region::Surface { army::desk_trade_done(sh, ess - ess_prev, army::Desk::Ferry); }
                ess_prev = ess;
            }
            _ = think.tick() => {
                let (paused, shutdown) = { let s = sh.lock().unwrap(); (s.paused.contains(name) || s.parked.contains(name), s.shutdown) };
                if paused || shutdown {
                    // log out like a player (the server saves immediately and the account can log straight back in)
                    ss.out.close_modal(); ss.out.logout(); let _ = ss.flush().await;
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    return if shutdown { "shutdown".into() } else { "paused".into() };
                }
                if w.pos().is_none() && t0.elapsed() < Duration::from_secs(20) { continue; }
                let member = sh.lock().unwrap().roster.iter().find(|m| m.name == name).cloned().unwrap();
                if let Some(st) = army::update_stage(&member, &w) { sh.lock().unwrap().set_stage(name, st); }
                let member = sh.lock().unwrap().roster.iter().find(|m| m.name == name).cloned().unwrap();
                pos_hist.push_back(w.pos()); if pos_hist.len() > 8 { pos_hist.pop_front(); }
                job = member.job;
                if job == Job::Ferry && member.stage == army::stage::DONE && !w.has(swarm::ids::AIR_TALISMAN) && w.region() == swarm::world::Region::Surface {
                    sh.lock().unwrap().set_job(name, Job::Runner); job = Job::Runner; // lost the talisman: back to hauling
                }
                // appoint a ferry when talisman-less haulers exist: the first talisman holder near the ruins
                if job == Job::Runner && member.stage == army::stage::DONE && w.has(swarm::ids::AIR_TALISMAN) && !exec.busy()
                    && (w.region() == swarm::world::Region::AirAltar || w.dist(army::FERRY_SPOT.0, army::FERRY_SPOT.1) <= 6) && w.inv.count(ESSENCE) == 0 {
                    let mut s = sh.lock().unwrap();
                    if s.ferry().is_none() && s.hauler_count() >= 2 { s.set_job(name, Job::Ferry); job = Job::Ferry; }
                }
                // random events first (they pre-empt the plan); the mime stage is driven entirely by EventCtl
                let on_stage = ev.mime_tick(&w, &mut ss.out);
                if !on_stage {
                    let trading = army::in_trade(&w);
                    if let Some(p) = ev.interrupt(name, &mut w, trading, exec.busy()) { exec.set(p); }
                }
                for l in ev.log.drain(..) { sh.lock().unwrap().event(format!("{name}: {l}")); }
                if !on_stage && !exec.busy() && Instant::now() >= backoff_until {
                    let p = army::plan(&member, &w, &exec.routes);
                    if !p.is_empty() { exec.set(p); }
                }
                match if on_stage { Status::Running } else { exec.tick(&w, &mut ss.out) } {
                    Status::Failed(why) => {
                        consecutive_fails += 1;
                        if why.contains("withdraw 995") && why.contains("bank has 0") { broke += 1; }
                        if broke >= 2 {
                            sh.lock().unwrap().event(format!("{name}: broke (no pickaxe, no coins, empty bank); parking"));
                            sh.lock().unwrap().parked.insert(name.to_string());
                        }
                        backoff_until = Instant::now() + Duration::from_secs(2);
                        {
                            let mut s = sh.lock().unwrap();
                            if let Some(l) = s.live.get_mut(name) { l.fails += 1; l.last_error = why.clone(); }
                            s.event(format!("{name}: FAIL {why}"));
                        }
                        if consecutive_fails >= 6 { ss.out.logout(); let _ = ss.flush().await; return format!("too many failures (last: {why}); relogging"); }
                    }
                    Status::Done => { consecutive_fails = 0; }
                    _ => {}
                }
                // a chat box nobody asked for (level-up "Congratulations…", mesboxes) makes the player "busy" for other
                // players' ops until dismissed: dismiss it unless a Dialog action owns the chat
                if w.chat.is_some() && !on_stage && !exec.busy() && !army::in_trade(&w) && last_dismiss.elapsed() >= Duration::from_millis(1200) {
                    ss.out.resume();
                    ss.out.close_modal();
                    w.chat = None; // optimistic; IF_OPENCHAT will set it again if still open
                    last_dismiss = Instant::now();
                }
                // role loops when the planner has nothing generic to do
                if job == Job::Crafter { army::crafter_tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc); }
                else if job == Job::Ferry { army::ferry_tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc); }
                else if !exec.busy() && w.region() == swarm::world::Region::AirAltar && (w.inv.count(ESSENCE) > 0 || army::in_trade(&w)) && member.stage == army::stage::DONE {
                    army::runner_trade(name, &w, &mut ss.out, sh, &mut tc, army::Desk::Crafter);
                } else if !exec.busy() && member.stage == army::stage::DONE && !w.has(swarm::ids::AIR_TALISMAN) && w.region() == swarm::world::Region::Surface
                    && w.dist(2984, 3288) <= 1 && (w.inv.count(ESSENCE) > 0 || army::in_trade(&w)) && sh.lock().unwrap().ferry().is_some() {
                    army::runner_trade(name, &w, &mut ss.out, sh, &mut tc, army::Desk::Ferry); // hauler → ferry
                }
                {
                    let mut s = sh.lock().unwrap();
                    let l = s.live.entry(name.into()).or_default();
                    l.online = true;
                    l.state = if exec.busy() { exec.label() } else if w.region() == swarm::world::Region::AirAltar { "trading/crafting".into() } else { "thinking".into() };
                    l.region = format!("{:?}", w.region());
                    l.pos = w.pos(); l.pid = w.pid; l.run_energy = w.run_energy; l.mining_lvl = w.level(STAT_MINING);
                    l.ess_held = w.inv.count(ESSENCE);
                    l.inv = w.inv.slots.iter().flatten().copied().collect();
                }
                let msgs: Vec<String> = w.messages.drain(..).collect();
                for m in msgs {
                    if let Some(who) = m.strip_suffix(":tradereq:") {
                        if job == Job::Crafter { sh.lock().unwrap().trade.req = Some((who.to_string(), Instant::now())); }
                        if job == Job::Ferry { sh.lock().unwrap().ferry_q.req = Some((who.to_string(), Instant::now())); }
                    }
                    if (job == Job::Crafter || w.region() == swarm::world::Region::AirAltar) && !m.contains(":tradereq:") { sh.lock().unwrap().event(format!("{name} msg: \"{m}\"")); }
                    if m.contains("dead") { let p = pos_hist.front().copied().flatten(); sh.lock().unwrap().event(format!("{name}: DIED near {p:?} (~2 s before; now {:?})", w.pos())); }
                    if m.contains(":tradereq:") || m.contains("Congratulations") || m.contains("advanced") || m.contains("can't reach") || m.contains("You need") || m.contains("pickaxe") {
                        sh.lock().unwrap().event(format!("{name}: \"{m}\""));
                    }
                }
            }
        }
        if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
    }
}

fn read_control(path: &str, sh: &Arc<Mutex<Shared>>, default_runners: usize) {
    let Ok(txt) = std::fs::read_to_string(path) else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { return };
    let mut s = sh.lock().unwrap();
    if v["shutdown"] == true && !s.shutdown { s.shutdown = true; s.event("control: shutdown requested; logging everyone out".into()); }
    let mut paused: std::collections::HashSet<String> = v["paused"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let runners = v["runners"].as_u64().map(|n| n as usize).unwrap_or(default_runners);
    for (i, m) in s.roster.iter().filter(|m| m.job != Job::Crafter).enumerate() { if i >= runners { paused.insert(m.name.clone()); } }
    if paused != s.paused { s.event(format!("control: paused = {:?}", { let mut p: Vec<_> = paused.iter().cloned().collect(); p.sort(); p })); s.paused = paused; }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() -> Result<()> {
    let a = args()?;
    let routes = Arc::new(routes::load(&a.routes)?);
    let appr: Appr = Arc::new(routes::load_approach(&a.routes)?);
    let ep = Endpoint::new(&a.host, a.port, a.web_port, &a.key).await?;
    let roster = load_roster(&a.roster, a.runners);
    let sh = Arc::new(Mutex::new(Shared { roster: roster.clone(), roster_path: a.roster.clone(), started: army::epoch(), ..Default::default() }));
    sh.lock().unwrap().save_roster();
    read_control(&a.control, &sh, a.runners);
    sh.lock().unwrap().event(format!("army up: {} members ({} runners), {} routes, {} approach tiles", roster.len(), a.runners, routes.len(), appr.len()));

    // status writer + control poller + periodic summary line
    {
        let sh = sh.clone();
        let (status, control, runners) = (a.status.clone(), a.control.clone(), a.runners);
        tokio::spawn(async move {
            let mut n = 0u64;
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                n += 1;
                if n % 2 == 0 { read_control(&control, &sh, runners); }
                let j = sh.lock().unwrap().status_json();
                let tmp = format!("{status}.tmp");
                if std::fs::write(&tmp, serde_json::to_vec_pretty(&j).unwrap()).is_ok() { let _ = std::fs::rename(&tmp, &status); }
                if n % 60 == 0 {
                    let m = &j["main"];
                    let online = j["bots"].as_array().map(|b| b.iter().filter(|x| x["online"] == true).count()).unwrap_or(0);
                    eprintln!("[rcarmy] XPH main={} lvl={} xp={} runes={} xph10={} xph60={} crafts={} online={}", m["name"], m["level"], m["xp"], m["runes"], m["xph_10m"], m["xph_60m"], m["crafts"], online);
                }
            }
        });
    }
    // SIGTERM / SIGINT → graceful logout of every bot
    {
        let sh = sh.clone();
        tokio::spawn(async move {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
            tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
            let mut s = sh.lock().unwrap(); s.shutdown = true; s.event("signal: shutdown; logging everyone out".into());
        });
    }
    // staggered logins (fresh registrations bcrypt synchronously on the login server)
    let mut handles = vec![];
    for m in roster {
        if sh.lock().unwrap().shutdown { break; }
        handles.push(tokio::spawn(bot(m.name.clone(), ep.clone(), sh.clone(), routes.clone(), appr.clone())));
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }
    for h in handles { let _ = h.await; }
    Ok(())
}
