//! rcarmy: the runecrafting army. One Crafter + N Runners on our own rsarmy world (never anyone else's server).
//!
//!   rcarmy [--runners 6] [--host 127.0.0.1] [--port 43594] [--web-port 8888]
//!          [--roster bots/data/rcarmy-roster.json] [--status .tui/rcarmy.json] [--control .tui/rcarmy-control.json]
//!
//! Writes a status JSON every second (read by the triage tools and the army site). The control file
//! (`scripts/swarm.sh ctl`) can
//! pause/resume bots and change the active runner count: {"paused": ["Flint"], "runners": 8}.
use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::Mutex;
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

struct Args { kube: bool, groups: Vec<String>, resume: Option<String>, check: bool, runners: usize, host: String, port: u16, web_port: u16, roster: String, status: String, control: String, routes: String, key: String }

fn args() -> Result<Args> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut a = Args { kube: false, groups: ["rc", "fleet", "steels", "supply", "wood"].map(String::from).to_vec(), resume: None, check: false, runners: 6, host: "127.0.0.1".into(), port: 43594, web_port: 8888,
        roster: format!("{root}/data/rcarmy-roster.json"), status: format!("{root}/../.tui/rcarmy.json"),
        control: format!("{root}/../.tui/rcarmy-control.json"), routes: format!("{root}/data/routes.json"), key: format!("{root}/keys/login-rsa.json") };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            // the Bot CRDs (kube_bots.rs) as the roster's desired state for these groups (docs/BOTS.md)
            "--kube" => a.kube = true, "--groups" => a.groups = v()?.split(',').map(String::from).collect(),
            "--resume" => a.resume = Some(v()?), "--check" => a.check = true, "--runners" => a.runners = v()?.parse()?, "--host" => a.host = v()?, "--port" => a.port = v()?.parse()?,
            "--web-port" => a.web_port = v()?.parse()?, "--roster" => a.roster = v()?, "--status" => a.status = v()?, "--control" => a.control = v()?,
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    Ok(a)
}

fn load_roster(path: &str, runners: usize) -> Vec<Member> {
    let (mut roster, notes) = std::fs::read_to_string(path).map(|t| army::parse_roster(&t)).unwrap_or_default();
    for n in notes { eprintln!("[rcarmy] {n}"); }
    let names = army::names();
    if roster.is_empty() { roster.push(Member { name: names[0].clone(), job: Job::Crafter, stage: army::stage::TUTORIAL, retired: false, site: None, anvil: None }); }
    let mut i = 1;
    while roster.iter().filter(|m| m.job != Job::Crafter && m.job != Job::Duelist && !m.job.is_fleet() && !m.retired).count() < runners && i < names.len() {
        if !roster.iter().any(|m| m.name == names[i]) { roster.push(Member { name: names[i].clone(), job: Job::Runner, stage: army::stage::TUTORIAL, retired: false, site: None, anvil: None }); }
        i += 1;
    }
    roster
}

type Appr = Arc<HashMap<(u16, i32, i32), (i32, i32)>>;

/// Every login (first or relog) of every bot goes through this gate: at most 2 in flight and at least 500 ms between
/// starts. After a world restart ~470 bots retried at once; the login server's bcrypt queue fell behind, duplicates got
/// code 8 → 16, and the originals then succeeded for sockets already dropped: ~460 accounts stuck on code 5
/// "already logged in" (2026-11-17, cleared by hand).
static LOGIN_GATE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
static LOGIN_LAST: parking_lot::Mutex<Option<Instant>> = parking_lot::Mutex::new(None);

async fn gated_connect(ep: &Endpoint, name: &str, pass: &str) -> Result<(tokio::net::TcpStream, rs_proto::isaac::Isaac, rs_proto::isaac::Isaac)> {
    let _permit = LOGIN_GATE.acquire().await.expect("login gate closed");
    loop {
        let wait = { let mut l = LOGIN_LAST.lock(); match *l { Some(t) if t.elapsed() < Duration::from_millis(500) => Some(Duration::from_millis(500) - t.elapsed()), _ => { *l = Some(Instant::now()); None } } };
        match wait { Some(d) => tokio::time::sleep(d).await, None => break }
    }
    // a login that hangs must not hold the gate (and must not be retried while the first may still land: wait it out)
    match tokio::time::timeout(Duration::from_secs(30), net::connect(ep, name, pass)).await {
        Ok(r) => r,
        Err(_) => anyhow::bail!("login timed out after 30 s"),
    }
}

const CRAFTER_WAIT_MIN: usize = 10;
/// The crafter's login gate: true while it should keep waiting for the other members to log in first. `wait` holds
/// (first wait, last pending count logged).
fn crafter_wait_pending(sh: &Arc<Mutex<Shared>>, name: &str, wait: &mut Option<(Instant, usize)>) -> bool {
    let mut s = sh.lock();
    if !s.roster.iter().any(|m| m.name == name && m.job == Job::Crafter) { return false; }
    let pending = s.roster.iter().filter(|m| m.name != name && !m.retired && !s.paused.contains(&m.name) && !s.parked.contains(&m.name)
        && !s.in_session.contains(&m.name)).count() + s.spawn_q.len();
    let (since, logged) = *wait.get_or_insert((Instant::now(), usize::MAX));
    // (the quiet fallback only after a minute of waiting: at a fresh start no login has happened yet)
    let quiet = since.elapsed() > Duration::from_secs(60) && LOGIN_LAST.lock().is_none_or(|t| t.elapsed() > Duration::from_secs(60));
    // a handful offline (fleet bots relogging now and then) must not hold a crafter reconnect: only a login wave waits
    if pending <= CRAFTER_WAIT_MIN || quiet || since.elapsed() > Duration::from_secs(1200) {
        if wait.is_some_and(|(_, l)| l != usize::MAX) || pending > 0 {
            s.event(format!("{name}: crafter logs in last: {pending} still offline after {} s{}", since.elapsed().as_secs(),
                if pending <= CRAFTER_WAIT_MIN { "" } else if quiet { " (no login for 60 s)" } else { " (20 min cap)" }));
        }
        *wait = None;
        return false;
    }
    // log the count now and then (every 50 fewer)
    if logged == usize::MAX || logged >= pending + 50 { s.event(format!("{name}: crafter logs in last: waiting for {pending} members")); *wait = Some((since, pending)); }
    true
}

async fn bot(name: String, ep: Endpoint, sh: Arc<Mutex<Shared>>, routes: Arc<HashMap<String, Route>>, appr: Appr, mut resume: Option<(Session, World)>) {
    let mut crafter_wait: Option<(Instant, usize)> = None;
    let mut login_wait = swarm::login_watch::Waiting::default();
    loop {
        if let Some((ss, w)) = resume.take() {
            sh.lock().in_session.insert(name.clone());
            let end = session(&name, ss, w, &sh, routes.clone(), appr.clone()).await;
            sh.lock().in_session.remove(&name);
            if end == "reloading" { return; }
            { let mut s = sh.lock(); if let Some(l) = s.live.get_mut(&name) { l.online = false; } s.event(format!("{name}: session ended: {end}")); }
            tokio::time::sleep(Duration::from_secs(4)).await;
            continue;
        }
        if sh.lock().shutdown || sh.lock().reload || sh.lock().is_retired(&name) { return; }
        if !sh.lock().roster.iter().any(|m| m.name == name) { return; } // renamed: the new name runs its own task
        let paused = { let s = sh.lock(); s.paused.contains(&name) || s.parked.contains(&name) };
        if paused { login_wait.clear(); tokio::time::sleep(Duration::from_secs(2)).await; continue; }
        // the crafter logs in last (user, 2026-11-17): the engine processes players in playerLoop order, one bucket per
        // client IP (all ours share one), so login order; the trade cycle is tuned for a crafter processed after every
        // giver (relog 9.0 → 8.0 ticks per cycle). Pids don't matter: getNextPlayerSlot reuses the lowest free slot. Wait until every other active member (all
        // but 10) is in a session; fallback when logins stall: 60 s with no login started (a straggler failing), or 20 min in all.
        if crafter_wait_pending(&sh, &name, &mut crafter_wait) { tokio::time::sleep(Duration::from_secs(2)).await; continue; }
        // the curriculum fleet's accounts were created with their own password: by the account's origin (fleet::fleet_account),
        // not its current job (a guild Fisher re-jobbed Miner, or an army Hide Runner drafted as a loot Carrier, failed every relog)
        let pass = if swarm::fleet::is_fleet_account(&sh.lock(), &name) { swarm::fleet::PASS } else { PASS };
        login_wait.set(); // the pod-level LOGIN DOWN alarm (swarm::login_watch)
        let (stream, enc, dec) = match gated_connect(&ep, &name, pass).await {
            Ok(c) => { swarm::login_watch::note_ok(); login_wait.clear(); c }
            Err(e) => {
                swarm::login_watch::note_fail(&e);
                let t = net::transient_login_error(&e);
                { sh.lock().event(format!("{name}: {e:#}{}", if t { "; retrying" } else { "" })); }
                // jitter, so a fleet that failed together doesn't come back together
                let jitter = Duration::from_millis((name.bytes().map(|b| b as u64).sum::<u64>() * 37) % 4000);
                tokio::time::sleep(Duration::from_secs(if t { 6 } else { 30 }) + jitter).await;
                continue;
            }
        };
        { sh.lock().event(format!("{name}: logged in")); }
        sh.lock().in_session.insert(name.clone());
        // quest counts the server never shows us (Traiborn's bones) carry over a relog (swarm::quest::carry)
        let mut w0 = World::default();
        swarm::quest::carry::restore(&name, &mut w0);
        swarm::known::apply(&name, &mut w0);
        let end = session(&name, Session::new(stream, enc, dec), w0, &sh, routes.clone(), appr.clone()).await;
        sh.lock().in_session.remove(&name);
        if end == "reloading" { return; }
        { let mut s = sh.lock(); if let Some(l) = s.live.get_mut(&name) { l.online = false; } s.event(format!("{name}: session ended: {end}")); }
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
}

async fn session(name: &str, mut ss: Session, mut w: World, sh: &Arc<Mutex<Shared>>, routes: Arc<HashMap<String, Route>>, appr: Appr) -> String {
    let mut reload_wait: Option<Instant> = None;
    // watchdogs: (interface ids, since) of the modal/chat state; a trade window's open time
    let mut ui_seen: (Option<u16>, Option<u16>, Instant) = (None, None, Instant::now());
    let mut trade_since: Option<Instant> = None;
    let mut exec = Exec::new(routes, appr);
    exec.name = name.to_string();
    let mut tc = TradeCtl::default();
    let mut tr = TradeCtl::default(); // the ferry's own turn at the crafter's desk (tc is its desk at the ruins)
    let mut hide = swarm::farm::HideCtl::default(); // farm mode: the hide desk (swarm::desk), runner or fighter side
    let mut trade_open_seq: Option<u64> = None; // msg_seq when a trade window opened (to tell completed from declined)
    let mut last_wield = Instant::now();
    let mut trade_closed_at: Option<Instant> = None;
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let mut think = tokio::time::interval(Duration::from_millis(300));
    let mut rbuf = vec![0u8; 32768];
    let mut ess_prev = w.inv.count(ESSENCE);
    let mut notes_prev = w.inv.count(swarm::ids::ESSENCE_NOTE);
    let mut tal_prev = w.inv.count(swarm::site::site().talisman);
    let mut mule_prev: u64 = 0; // the mule's runes + coins: a rise at the desk is a completed trade
    let mut consecutive_fails = 0u32;
    // livelock ladder stage (exec.livelock()): 0 none, 1 plan dropped, 2 relogged or alerted
    let mut ll_stage = 0u8;
    // the planner chose to hold position and call for help (army::hold): why
    let mut help_hold: Option<String> = None;
    let mut backoff_until = Instant::now();
    let mut job = sh.lock().roster.iter().find(|m| m.name == name).map(|m| m.job).unwrap_or(Job::Runner);
    exec.fast = !job.is_fleet(); // the RC army travels for minimum distance (user 2026-11-17)
    exec.walk = job == Job::BankFerry; // ferries walk: a constant trip time keeps the dispatch beat (user 2026-11-17)
    let t0 = Instant::now();
    let mut last_dismiss = Instant::now();
    let mut heard_mark = w.heard_seq;
    let mut heard_logged = Instant::now() - Duration::from_secs(1);
    let mut last_full = Instant::now();
    let mut ev = swarm::events::EventCtl::default();
    let mut duel = swarm::duel::DuelCtl::default();
    let mut qcoin = swarm::desk::DeskCtl::default(); // a questing Steel collecting coins at the treasury (quest::role)
    let mut qbar = swarm::desk::DeskCtl::default(); // a questing Steel collecting iron bars at the bar desk (quest::role)
    let mut qsup = swarm::desk::DeskCtl::default(); // the supply desk (supply.rs): the Buyer's owner side, or a fighter taking its order
    let mut qfood = swarm::desk::DeskCtl::default(); // a Steel taking shrimps at the cooks' food desk for the giants (farm.rs cook_tick)
    let mut qlaw = swarm::desk::DeskCtl::default(); // a Steel handing its laws to a courier (courier.rs law_giver_tick)
    let mut qmeet = swarm::desk::DeskCtl::default(); // a Steel's private-message meet, either side (chatmarket.rs meet_tick)
    let mut qqs = swarm::desk::DeskCtl::default(); // a questing Steel taking its quest supplies at a producer's desk (questsupply.rs)
    let mut qarch = swarm::desk::DeskCtl::default(); // the Architect's desk (architect.rs)
    let mut qc2 = swarm::desk::DeskCtl::default(); // crafter 2's desk in the Air Altar, either side (crafter2.rs)
    let mut qloot = swarm::desk::DeskCtl::default(); // a Steel handing its loot to its pen's loot runner (farm.rs loot_giver_tick)
    let mut fleet_sess = swarm::fleet::Sess::default();
    // no pickaxe, no coins, nothing to sell, empty bank: nothing a player could do alone → park (log out)
    let mut broke = 0u32;
    let mut anchor: Option<(i32, i32, Instant)> = None;
    // random-event teleport recovery (swarm::recovery): since when, from where, HELP already raised
    let mut rec: Option<(Instant, String, bool)> = None;
    let mut rec_prev: Option<(i32, i32, u8)> = None;
    let mut pos_hist: std::collections::VecDeque<Option<(i32, i32, u8)>> = Default::default();
    loop {
        tokio::select! {
            _ = keepalive.tick() => ss.out.keepalive(),
            r = ss.stream.read(&mut rbuf) => {
                let _prof = swarm::prof::Timer::frame();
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
                // combat prayers (duel::flick_frame): frame-exact, outside the think gates so it also turns them off
                // (and a Fisher or Digger on a combat shift: farm::shift_flick, on the shift's own fight state). A questing Steel
                // runs the same controller on its quest step's fight (duel::quest_target, from the executor)
                if job == Job::Duelist { duel.q_target = if duel.questing { swarm::duel::quest_target(&w, &exec) } else { None }; }
                if (job == Job::Duelist && swarm::duel::flick_frame(name, &w, &mut ss.out, sh, &mut duel)) || (swarm::farm::shift_job(job) && swarm::farm::shift_flick(name, &w, &mut ss.out, sh)) {
                    if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
                }
                let ess = w.inv.count(ESSENCE);
                // a blind craft (land + craft in one tick): settled on the frame after it went out
                if job == Job::Crafter { army::blind_craft_frame(&w, ess, ess_prev, sh); }
                let trading = sh.lock().trade.current.is_some();
                if job == Job::Crafter && ess > ess_prev && trading {
                    army::tt_land(sh, name);
                    { let mut s = sh.lock(); let p = s.trade.current.clone().unwrap_or_default();
                      if let Some(line) = s.main.rate_landing(&p, ess - ess_prev, w.frames) { s.event(line); } }
                    army::desk_trade_done(sh, ess - ess_prev, army::Desk::Crafter);
                }
                // craft the instant essence lands (this frame came right after the server's tick: the click makes the
                // very next one), not on the next think
                // essence landing means the trade completed (both_moveinv): the confirm window's close is still in flight
                if job == Job::Crafter && ess > ess_prev && w.main_if == Some(swarm::ids::IF_TRADECONFIRM) { w.main_if = None; w.side_if = None; }
                if job == Job::Crafter && ess > 0 && ess > ess_prev && (army::in_trade(&w) || exec.busy()) {
                    sh.lock().event(format!("{name}: TT no instant craft: in_trade {} main_if {:?} exec '{}'", army::in_trade(&w), w.main_if, exec.label()));
                }
                let here = swarm::site::of_region(w.region());
                if let Some(here) = here.filter(|_| job == Job::Crafter && ess > 0 && ess > ess_prev && !army::in_trade(&w) && !exec.busy()) {
                    // the click itself goes out now; the exec action (whose first send waits for 1.2 s standing still) is
                    // only the fallback, and it ends as soon as the essence is gone
                    let a = here.altar;
                    ss.out.op_loc_here(1, a.0, a.1, a.2); army::tt(sh, "c.click");
                    exec.set(vec![swarm::exec::Action::OpLoc { op: 1, id: a.0, x: a.1, z: a.2, until: swarm::exec::Cond::Lacks(ESSENCE), timeout: 20, resend: 3 }]);
                    if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
                    sh.lock().main.ess_landed = Some(Instant::now());
                }
                let tal = w.inv.count(swarm::site::site().talisman);
                if job == Job::Crafter && tal > tal_prev && sh.lock().rescue_q.current.is_some() { army::desk_trade_done(sh, 1, army::Desk::Rescue); }
                if tal > tal_prev && sh.lock().talisman_debt.as_ref().is_some_and(|d| d.0 == name) && sh.lock().return_q.current.is_some() { army::desk_trade_done(sh, 1, army::Desk::Return); }
                tal_prev = tal;
                let mule_have = swarm::mule::offered(&w.inv);
                if job == Job::Mule && mule_have > mule_prev && sh.lock().mule_q.current.is_some() {
                    army::desk_trade_done(sh, (mule_have - mule_prev).min(u32::MAX as u64) as u32, army::Desk::Mule);
                }
                mule_prev = mule_have;
                // essence mined: our count rising inside the mine (trades and banking happen elsewhere)
                if w.region() == swarm::world::Region::Mine && ess > ess_prev { sh.lock().ess_flow_add(true, ess - ess_prev); }
                ess_prev = ess;
                let notes = w.inv.count(swarm::ids::ESSENCE_NOTE);
                if matches!(job, Job::BankFerry | Job::Crafter2 | Job::Feeder | Job::Altar) && notes > notes_prev {
                    let owner = { let s = sh.lock(); s.bank_owner.as_deref() == Some(name) && s.bank_q.current.is_some() };
                    if owner { army::desk_trade_done(sh, notes - notes_prev, army::Desk::Bank); }
                }
                if job == Job::Courier && notes > notes_prev {
                    let (v, c) = { let s = sh.lock(); (s.var_owner.as_deref() == Some(name) && s.var_q.current.is_some(), s.fal_courier.as_deref() == Some(name) && s.courier_q.current.is_some()) };
                    if v { army::desk_trade_done(sh, notes - notes_prev, army::Desk::Varrock); }
                    if c { army::desk_trade_done(sh, notes - notes_prev, army::Desk::Courier); }
                }
                notes_prev = notes;
                // tick-perfect trading: frames arrive right after the server's tick; think now (not up to 300 ms later)
                // so our reply lands in the very next tick's input
                // (a Travel's timeline sends on the frame its schedule says: think on every frame too)
                if job != Job::Runner || exec.traveling() || army::in_trade(&w) || w.messages.iter().any(|m| m.contains(":tradereq:") || m.contains("busy at the moment")) {
                    think.reset_immediately();
                }
            }
            _ = think.tick() => {
                // toolkit 09 phase 1: the control file's chat_test says hello once; heard lines from roster bots are logged
                let say_hello = { let mut s = sh.lock(); let me = s.chat_test.as_deref() == Some(name); if me { s.chat_test = None; s.event(format!("{name}: chat_test says hello")); } me };
                if say_hello {
                    ss.out.say(&format!("hello from {name}"));
                    if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
                }
                // the Unbanked's oath (oath.rs): a sworn member in an open bank, by whatever path, is shunned. Nothing stops it.
                if w.main_if == Some(swarm::ids::IF_BANK) { swarm::oath::bank_opened(name, &w, sh); }
                if w.heard_seq > heard_mark {
                    let new = (w.heard_seq - heard_mark).min(w.heard.len() as u64) as usize;
                    heard_mark = w.heard_seq;
                    let mut s = sh.lock();
                    for (who, text, _) in w.heard.iter().skip(w.heard.len() - new) {
                        if heard_logged.elapsed() < Duration::from_millis(500) { break; }
                        if s.roster.iter().any(|m| rs_proto::chat::norm_name(&m.name) == *who) {
                            heard_logged = Instant::now();
                            s.event(format!("{name}: heard {who}: {text}"));
                        }
                    }
                }
                // event-driven fast path (user 2026-11-17: the eventing system should cost much less): a bot on a
                // travel timeline only advances it; the full think (random events, watchdogs, desks, the planner) runs
                // every 3 s, at once when the trip ends or fails (its status waits in exec.held), or in a trade/chat
                if exec.traveling() && exec.held.is_none() && w.chat.is_none() && w.main_if.is_none() && !army::in_trade(&w)
                    && last_full.elapsed() < Duration::from_secs(3) && !sh.lock().reload {
                    let _prof = swarm::prof::Timer::fast();
                    let st = exec.tick(&w, &mut ss.out);
                    if !matches!(st, Status::Running | Status::Idle) { exec.held = Some(st); think.reset_immediately(); }
                    if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
                    continue;
                }
                last_full = Instant::now();
                let _prof = swarm::prof::Timer::think(exec.traveling());
                // hot reload: at a quiet moment (no trade window; at most 15 s wait) hand the connection over
                if sh.lock().reload {
                    let waited = reload_wait.get_or_insert_with(Instant::now).elapsed();
                    // a desk mid-handshake (request answered, window not open yet) must not snapshot: the window would
                    // open on the old process's watch and nobody would ever close it (Runelord stuck "busy")
                    let desk_busy = { let s = sh.lock(); (job == Job::Crafter && s.trade.current.is_some()) || s.bank_owner.as_deref() == Some(name) && s.bank_q.current.is_some() };
                    if (!army::in_trade(&w) && !desk_busy) || waited > Duration::from_secs(15) {
                        // combat prayers off for the handover: nobody re-arms the drain timer for the 1-3 s gap, and a 3-prayer
                        // set pays 3 points per fire (the new process turns them on again: free)
                        if job == Job::Duelist { swarm::duel::prayers_off(&w, &mut ss.out, &duel); }
                        if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
                        let (enc, dec) = (ss.out.enc_state(), ss.frames.state());
                        let fd = match ss.stream.into_std() { Ok(s) => { use std::os::fd::IntoRawFd; s.into_raw_fd() } Err(e) => return format!("reload: into_std: {e}") };
                        let snap = serde_json::json!({ "name": name, "fd": fd, "enc": enc, "dec": dec, "world": w, "job": format!("{job:?}") });
                        sh.lock().snaps.push(snap);
                        return "reloading".into();
                    }
                }
                let (paused, shutdown) = { let s = sh.lock(); (s.paused.contains(name) || s.parked.contains(name) || s.is_retired(name), s.shutdown) };
                if paused || shutdown {
                    // log out like a player (the server saves immediately and the account can log straight back in)
                    ss.out.close_modal(); ss.out.logout(); let _ = ss.flush().await;
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    return if shutdown { "shutdown".into() } else { "paused".into() };
                }
                if w.pos().is_none() && t0.elapsed() < Duration::from_secs(20) { continue; }
                // the generic fallback ladder (docs/AUDIT-2026-11-17.md, finding 3), for every job incl. the fleet: actions
                // keep finishing but nothing changes (position, inventory, xp). Slow on purpose: 5 min → drop the plan;
                // 10 min → relog; a second livelock within an hour → alert a human instead of relogging in a loop.
                match exec.livelock() {
                    None => ll_stage = 0,
                    Some(d) if d >= Duration::from_secs(600) && ll_stage < 2 => {
                        ll_stage = 2;
                        let again = { let mut s = sh.lock(); let again = s.livelock_relogs.get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(3600)); if !again { s.livelock_relogs.insert(name.to_string(), Instant::now()); } again };
                        if swarm::quest::role::active(name) { swarm::quest::role::livelock(name, &format!("no progress for {} s (exec {}, {:?} at {:?})", d.as_secs(), exec.describe(), w.region(), w.pos())); }
                        if again {
                            let m = format!("{name}: LIVELOCK HELP: no progress for {} s again within an hour (exec {}, {:?} at {:?}); not relogging", d.as_secs(), exec.describe(), w.region(), w.pos());
                            sh.lock().event(m.clone());
                        } else {
                            sh.lock().event(format!("{name}: LIVELOCK: no progress for {} s (exec {}, {:?} at {:?}); relogging", d.as_secs(), exec.describe(), w.region(), w.pos()));
                            ss.out.close_modal(); ss.out.logout(); let _ = ss.flush().await;
                            return "livelock; relogging".into();
                        }
                    }
                    Some(d) if d >= Duration::from_secs(300) && ll_stage < 1 => {
                        ll_stage = 1;
                        sh.lock().event(format!("{name}: LIVELOCK: {} actions finished in {} s with no change in position/inventory/xp (exec {}); dropping the plan", swarm::exec::LIVELOCK_DONES, d.as_secs(), exec.describe()));
                        if swarm::quest::role::active(name) { swarm::quest::role::livelock(name, &format!("{} actions in {} s with no change (exec {}, at {:?})", swarm::exec::LIVELOCK_DONES, d.as_secs(), exec.describe(), w.pos())); }
                        if !army::in_trade(&w) { exec.set(vec![]); }
                    }
                    _ => {}
                }
                // a staged scene (scene.rs, the lore engine): a cast leader leaves its job at a safe moment (no trade, no fight,
                // no desk handshake), walks to its mark and speaks its lines; it owns the bot until the scene ends, for every job
                {
                    let safe = !army::in_trade(&w) && (job != Job::Duelist || duel.g_target.is_none())
                        && !(job == Job::Crafter && sh.lock().trade.current.is_some());
                    if swarm::scene::tick(name, &w, &mut ss.out, &mut exec, sh, safe) {
                        // the live status is written at the end of a think, which this skips: keep it current here, or the
                        // dashboard and Bot status freeze where the bot was called (council 1, 2026-11-26)
                        {
                            let mut s = sh.lock();
                            let l = s.live.entry(name.into()).or_default();
                            let state = format!("scene: {}", if exec.busy() { exec.label() } else { "holding".to_string() });
                            if state != l.state || l.since == 0 { l.since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0); }
                            l.online = true; l.state = state; l.pos = w.pos(); l.region = format!("{:?}", w.region());
                        }
                        if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
                        continue;
                    }
                }
                // the curriculum fleet (swarm::fleet) plans its own jobs; none of the RC planner and role loops below apply
                if sh.lock().roster.iter().any(|m| m.name == name && m.job.is_fleet()) {
                    job = sh.lock().roster.iter().find(|m| m.name == name).map(|m| m.job).unwrap_or(job);
                    if let Some(end) = swarm::fleet::think(name, &mut w, &mut ss.out, &mut exec, sh, &mut fleet_sess, &mut ev) { let _ = ss.flush().await; return end; }
                    if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
                    continue;
                }
                // a fleet account in an RC job (Miner, HideRunner, …) never runs the RC planner: back to a fleet job first
                if swarm::fleet::is_fleet_account(&sh.lock(), name) { swarm::fleet::repair_rc_jobs(&mut sh.lock()); exec.set(vec![]); continue; }
                let member = sh.lock().roster.iter().find(|m| m.name == name).cloned().unwrap();
                if let Some(st) = army::update_stage(&member, &w) { sh.lock().set_stage(name, st); }
                let member = sh.lock().roster.iter().find(|m| m.name == name).cloned().unwrap();
                pos_hist.push_back(w.pos()); if pos_hist.len() > 8 { pos_hist.pop_front(); }
                // a Steel doing quests, or a guest quester (quest/role.rs guest: a courier): no combat ticks, recovery or stranded check while it does
                let questing = swarm::quest::role::active(name);
                duel.questing = questing; // the frame branch's flick_frame fights the quest's npc (duel::quest_target)
                // varps the bot learned itself (the server never sends them): web walking reads them from the World
                swarm::quest::troll::learn(name, &w);
                swarm::known::apply(name, &mut w);
                // teleported? Elsewhere (upstairs / a cellar / Karamja), or a jump of > 40 tiles in one think onto a known
                // ground-floor teleport spot: drop the running action so the planner starts the recovery from here (docs/RECOVERY.md)
                {
                    use swarm::recovery;
                    let jumped = matches!((rec_prev, w.pos()), (Some((ax, az, al)), Some((x, z, l))) if al == 0 && l == 0 && (ax - x).abs().max((az - z).abs()) > 40) && recovery::at_spot(&w) && !exec.traveling(); // (a long walk leg ending at the Edgeville trapdoor read as a teleport, Zed Steel 2026-11-23)
                    // (not mid web-walk: a trip's boat leg stands on the ship's deck, level 1 at sea, and recovery took Ula Steel
                    // off the Ardougne → Brimhaven deck back to Ardougne, round and round, 2026-11-20; a trip that fails re-plans)
                    let lost = (recovery::lost(job, &w) && !questing && !exec.traveling()) || exec.label().starts_with("walk rec_");
                    if (lost || jumped) && rec.is_none() {
                        let (x, z, l) = w.pos().unwrap_or_default();
                        let from = recovery::nearest_spot(&w).map(|s| s.name.clone()).unwrap_or_else(|| "?".into());
                        sh.lock().event(format!("{name}: RECOVER start: {} at {x},{z} level {l} (spot: {from}); exec was {}", if jumped { "teleported" } else { "lost" }, exec.label()));
                        rec = Some((Instant::now(), format!("{x},{z},{l}"), false));
                        if !army::in_trade(&w) { exec.set(vec![]); }
                    } else if let Some((t, from, help)) = rec.as_mut() {
                        // done once the planner has picked something that isn't recovery (off the last floor, the walk
                        // home still follows: "ok" after the ladder logged a second start for the walk, 2026-11-16)
                        if !lost && !jumped && exec.busy() {
                            sh.lock().event(format!("{name}: RECOVER ok: back from {from} in {} s", t.elapsed().as_secs()));
                            rec = None;
                        } else if !*help {
                            let why = match recovery::plan(&member, &w, &exec.routes) { Some(Err(why)) => Some(why), _ if t.elapsed() > Duration::from_secs(1500) => Some(format!("still lost after 25 min at {:?}", w.pos())), _ => None };
                            if let Some(why) = why { sh.lock().event(format!("{name}: RECOVER HELP: {why}")); *help = true; }
                        }
                    }
                    rec_prev = w.pos();
                }
                // stranded: 10 min on the surface without moving 15 tiles, away from every place the army works
                if let Some((x, z, _)) = w.pos() {
                    if anchor.is_none_or(|(ax, az, _): (i32, i32, Instant)| (ax - x).abs().max((az - z).abs()) > 15) { anchor = Some((x, z, Instant::now())); }
                    let work = [army::FAL_BANK, army::VAR_BANK, (3253, 3401), (2983, 3288), swarm::site::BODY.bank, swarm::site::BODY.outside, (3105, 3162), (3222, 3222), (3208, 3214), (3093, 3243), (3210, 3246), (3231, 3204)]
                        .iter().any(|p| w.dist(p.0, p.1) <= 20)
                        || (job == Job::Duelist && w.dist(swarm::ids::FAL_WEST_BANK.0, swarm::ids::FAL_WEST_BANK.1) <= 20) // fighters bank loot there
                        || swarm::farm::in_pen(&w); // the Lumbridge pens (the Draynor bank is in the list above)
                    // the body ferry route (Edgeville bank ↔ ruins via Barbarian Village) is work too
                    let work = work || [(3086, 3459), (3071, 3423)].iter().any(|p| w.dist(p.0, p.1) <= 20);
                    // crafter 2's nature line: the Ferries' landing, the Ardougne bank and the whole island crossing (4 haulers
                    // waiting for a Ferry at the landing were retired as stranded, 2026-11-26)
                    let work = work || (matches!(job, Job::Feeder | Job::Crafter2) && swarm::crafter2::nature()
                        && (swarm::crafter2::on_karamja(&w) || [swarm::site::NATURE.outside, swarm::site::NATURE.bank].iter().any(|p| w.dist(p.0, p.1) <= 20)));
                    // the Buyer (supply.rs) waits at its desk for orders: never stranded (Flint was recycled at 3272,3166, 2026-11-18)
                    if job != Job::Crafter && job != Job::Buyer && !questing && help_hold.is_none() /* holding for help (army::hold): not stranded */ && w.region() == swarm::world::Region::Surface && !work && anchor.is_some_and(|a| a.2.elapsed() > Duration::from_secs(600)) {
                        // a ferry carries a body talisman the duelists fought for: retiring it threw 12 of 39 away
                        // (2026-11-17). Re-plan instead.
                        // and crafter 2's line waits at a bank for its food / fare hand-over (handover.rs): 8 Feeders waiting at
                        // Falador west for coins were recycled as stranded, 21 of the line's 27 so far (2026-11-27)
                        if job == Job::BankFerry || matches!(job, Job::Feeder | Job::Crafter2 | Job::Altar) || swarm::handover::pending(name) || swarm::handover::busy(name) {
                            sh.lock().event(format!("{name}: stuck 10 min at {x},{z}; re-planning ({job:?}s and hand-overs aren't retired)")); exec.set(vec![]); }
                        else { sh.lock().retire(name, &format!("stranded at {x},{z}")); }
                        anchor = Some((x, z, Instant::now())); // once per 10 min, not every think (44k "would retire" lines, 2026-11-15)
                    }
                }
                job = member.job;
                // bank pipeline: after the quest, talisman holders ferry (up to MAX_BANK_FERRIES), everyone else mines.
                // A talisman holder switches once its current load is delivered; a hauler switches right away.
                // (nor in the frame between the two trade screens: the offered talisman sits in neither pack nor window, and the
                // rescuer read as talisman-less → Miner; 5 donors went mining for good, ferries 30 → 22, 2026-11-24)
                let window_recent = [&tc, &tr].iter().any(|c| c.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3)));
                // (notes block the re-deal, except a talisman-less ferry: its plan is empty, so Bo Pebble stood 87 min with 168 notes; the Miner plan banks them, 2026-12-01)
                let lost_ferry = job == Job::BankFerry && !swarm::site::TALISMANS.iter().any(|t| w.has(*t)) && !w.has(swarm::ids::CERT_BODY_TALISMAN);
                if member.stage == army::stage::DONE && !army::in_trade(&w) && !window_recent && (!w.has(swarm::ids::ESSENCE_NOTE) || lost_ferry) {
                    let site = swarm::site::site();
                    let tal = w.has(site.talisman);
                    // a ferry mid-switch (holding the old site's talisman, or the new one still in its bank) stays a ferry
                    let tal_any = swarm::site::TALISMANS.iter().any(|t| w.has(*t)) || w.has(swarm::ids::CERT_BODY_TALISMAN) || (w.bank_seen && w.bank.count(site.talisman) > 0)
;
                    let mut s = sh.lock();
                    let hide_target = swarm::farm::runners_target();
                    let donor = s.talisman_debt.as_ref().is_some_and(|d| d.0 == name);
                    let want = match job {
                        // a talisman donor (rescue, or a spare one handed on: army::talisman_return_tick) ferries again: it takes the talisman back at the ruins
                        Job::Miner if donor && w.region() == swarm::world::Region::Surface && w.inv.count(ESSENCE) == 0 => Some(Job::BankFerry),
                        Job::Miner if s.job_count(Job::HideRunner) < hide_target && w.region() == swarm::world::Region::Surface
                            && w.inv.count(ESSENCE) == 0 && !tal => Some(Job::HideRunner),
                        Job::HideRunner if s.job_count(Job::HideRunner) > hide_target && !army::in_trade(&w) => Some(Job::Miner),
                        // a new account done with Rune Mysteries feeds crafter 2 while its line is short (crafter2.rs); Runelord's
                        // line is body, so its air talisman would only have made it a Miner
                        // a Feeder with no air talisman held or banked can only loop at its bank: it mines instead (crafter2::feeder_stranded)
                        Job::Feeder if swarm::crafter2::feeder_stranded(&w) && w.region() == swarm::world::Region::Surface => Some(Job::Miner),
                        Job::Runner if !tal && w.has(swarm::ids::AIR_TALISMAN) && w.inv.count(ESSENCE) == 0 && s.job_count(Job::Crafter2) > 0
                            && s.job_count(Job::Feeder) < swarm::crafter2::feeder_target() => Some(Job::Feeder),
                        Job::Runner if tal && w.inv.count(ESSENCE) == 0 => Some(if s.job_count(Job::BankFerry) < s.ferry_target() { Job::BankFerry } else { Job::Miner }),
                        // too many ferries for the supply: one waiting at an empty bank goes mining (pickaxe stays wielded)
                        Job::BankFerry if s.job_count(Job::BankFerry) > s.ferry_target() && w.inv.count(ESSENCE) == 0 && army::runes_held(&w) == 0 && tal
                            && w.bank_seen && w.bank.count(ESSENCE) == 0 && w.dist(site.bank.0, site.bank.1) <= 4 && s.bank_owner.as_deref() != Some(name) => Some(Job::Miner),
                        Job::Runner if !tal => Some(Job::Miner),
                        // short of ferries (the crafter's 8-tick cycle outpaces 18 of them): an empty-handed miner with a talisman ferries
                        // (miners bank their talisman: one in the bank counts, bank_ferry_plan withdraws it)
                        Job::Miner if (tal || (w.bank_seen && w.bank.count(site.talisman) > 0)) && s.job_count(Job::BankFerry) < s.ferry_target() && w.region() == swarm::world::Region::Surface
                            && w.inv.count(ESSENCE) == 0 => Some(Job::BankFerry),
                        Job::Miner if s.job_count(Job::Courier) < army::COURIERS && w.region() == swarm::world::Region::Surface
                            && w.dist(army::VAR_BANK.0, army::VAR_BANK.1) <= 6 && w.inv.count(ESSENCE) == 0 && !tal => Some(Job::Courier),
                        // (the mine too: a talisman-less ferry's plan is empty there, Marble stood in it after a reload dropped its debt)
                        Job::BankFerry if !tal_any && matches!(w.region(), swarm::world::Region::Surface | swarm::world::Region::Mine) && !donor && s.rescuer.as_deref() != Some(name) => Some(Job::Miner),
                        _ => None,
                    };
                    if let Some(j) = want { s.set_job(name, j); job = j; exec.set(vec![]); }
                }
                // watchdog 1: a trade window open for 20 s is dead (partner gone, frozen, or never offering): decline it
                if army::in_trade(&w) { let t = *trade_since.get_or_insert_with(Instant::now); if t.elapsed() > Duration::from_secs(20) {
                    let wp = swarm::desk::window_partner(&w); sh.lock().event(format!("{name}: watchdog: trade window open 20 s (exec {}, with {:?}); closing it", exec.describe(), wp));
                    ss.out.close_modal(); w.main_if = None; w.side_if = None; trade_since = None;
                } } else { trade_since = None; }
                // watchdog 2: any interface / chat unchanged for 30 s outside a dialogue or bank action is stuck (it makes
                // the player "busy" to everyone): continue / close it and say what it was
                if (w.main_if, w.chat) != (ui_seen.0, ui_seen.1) { ui_seen = (w.main_if, w.chat, Instant::now()); }
                else if (w.main_if.is_some() || w.chat.is_some()) && !army::in_trade(&w) && !exec.in_dialog() && !exec.label().starts_with("bank")
                    && !(job == Job::Mule && w.main_if == Some(swarm::ids::IF_BANK)) // the mule idles with its bank open
                    && ui_seen.2.elapsed() > Duration::from_secs(30) {
                    sh.lock().event(format!("{name}: watchdog: interface main {:?} chat {:?} stuck 30 s (exec {}); closing", w.main_if, w.chat, exec.describe()));
                    ss.out.resume(); ss.out.close_modal(); w.main_if = None; w.chat = None; w.side_if = None;
                    ui_seen = (None, None, Instant::now());
                }
                // trade requests first, so a desk answers on this think (not the next)
                for m in &w.messages {
                    if let Some(who) = m.strip_suffix(":tradereq:") {
                        if job == Job::Crafter { army::tt(sh, "c.reqseen"); let mut s = sh.lock(); s.trade.req = Some((who.to_string(), Instant::now())); s.rescue_q.req = s.trade.req.clone(); }
                        if job == Job::HideRunner { let owner = swarm::farm::hide_owner(&sh.lock()); if owner.as_deref() == Some(name) { swarm::desk::heard_request(sh, &[&swarm::farm::HIDE_DESK], who, w.frames); } }
                        if job == Job::Mule { sh.lock().mule_q.req = Some((who.to_string(), Instant::now())); }
                        if job == Job::Buyer { swarm::desk::heard_request(sh, &[&swarm::supply::give_desk(name, swarm::supply::HUB)], who, w.frames); }
                        if job == Job::Courier { let mut s = sh.lock();
                            if s.var_owner.as_deref() == Some(name) { s.var_q.req = Some((who.to_string(), Instant::now())); }
                            if s.fal_courier.as_deref() == Some(name) { s.courier_q.req = Some((who.to_string(), Instant::now())); } }
                        if job == Job::Crafter2 { swarm::desk::heard_request(sh, &[swarm::crafter2::desk()], who, w.frames); }
                        if job == Job::Altar { if let Some(fs) = swarm::fed::site_for(name) { swarm::desk::heard_request(sh, &[swarm::fed::desk(fs)], who, w.frames); } }
                        if job == Job::Feeder { if let Some(i) = swarm::crafter2::ferry_index(name) { swarm::desk::heard_request(sh, &[&swarm::crafter2::FERRY_DESKS[i]], who, w.frames); } }
                        if matches!(job, Job::BankFerry | Job::Crafter2 | Job::Feeder | Job::Altar) { let mut s = sh.lock(); if s.bank_owner.as_deref() == Some(name) { s.bank_q.req = Some((who.to_string(), Instant::now())); }
                            if s.talisman_debt.as_ref().is_some_and(|d| d.0 == name) { s.return_q.req = Some((who.to_string(), Instant::now())); } }
                    }
                }
                // a trade window closed without "Accepted trade.": record who closed it and what they were doing
                // ("Accepted trade." can land a frame after the close: judge 1 s later)
                match (army::in_trade(&w), trade_open_seq) {
                    (true, None) => { trade_open_seq = Some(w.msg_seq); trade_closed_at = None; }
                    (true, Some(_)) => trade_closed_at = None,
                    (false, Some(_)) if trade_closed_at.is_none() => trade_closed_at = Some(Instant::now()),
                    (false, Some(seq)) if trade_closed_at.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) => {
                        trade_open_seq = None; trade_closed_at = None;
                        if !w.msg_since(seq, "Accepted trade") {
                            let why = if w.msg_since(seq, "declined") { "partner closed it" } else { "we closed it" };
                            sh.lock().event(format!("{name}: trade aborted ({why}; exec {}, region {:?})", exec.label(), w.region()));
                        }
                    }
                    _ => {}
                }
                // nothing but the trade loop may send packets while a trade window is open: any walk/op closes it
                if army::in_trade(&w) && exec.busy() && !exec.label().starts_with("event:") {
                    sh.lock().event(format!("{name}: cancelling '{}' (trade window open)", exec.label()));
                    exec.set(vec![]);
                }
                // wield the pickaxe: mining works with it worn, and it frees the 28th slot (27 essence + talisman)
                if member.stage == army::stage::DONE && job != Job::Duelist && w.has(swarm::ids::BRONZE_PICKAXE) && !army::in_trade(&w) && w.chat.is_none() && last_wield.elapsed() > Duration::from_secs(3) {
                    if let Some(slot) = w.inv.first_slot(swarm::ids::BRONZE_PICKAXE) { ss.out.wield_slot(swarm::ids::BRONZE_PICKAXE, slot); last_wield = Instant::now(); }
                }
                // random events first (they pre-empt the plan); the mime stage is driven entirely by EventCtl. Fighters
                // loot in farm::tick: this generic coin loot pre-empted their whole fight loop (5 of 20 stood on kill-tile
                // coin piles and never fought, 2026-11-16)
                // the crafter's open trade (window, the gap between its screens, 1 s after) outranks the strange box and loot: opening the box in
                // the gap closed the trade and cost the blind craft 10 min of 8-tick cycles (2026-12-01)
                let trade_hot = job == Job::Crafter && trade_open_seq.is_some();
                if job == Job::Crafter { ev.trade_hot = trade_hot; let pend = w.has(swarm::events::OBJ_STRANGE_BOX) || ev.call_pending(); let mut s = sh.lock(); s.main.event_pending = pend; }
                let on_stage = ev.mime_tick(&w, &mut ss.out) || (!army::in_trade(&w) && !trade_hot && ev.cube_tick(&w, &mut ss.out)) || (!army::in_trade(&w) && !trade_hot && (member.job != army::Job::Duelist && ev.loot_tick(&w, &mut ss.out, member.job != army::Job::Crafter && !swarm::site::in_altar(&w))));
                if on_stage && job == Job::Crafter { sh.lock().main.event_op_f = Some(w.frames); }
                // the mime stage is driven by EventCtl alone: the "talk to the Old Man" op that brought us here can't finish,
                // and left queued it tripped the exec wedge watchdog after the show (28 trips, 2026-11-17); the plan restarts on return
                if w.region() == swarm::world::Region::MimeStage && exec.busy() { exec.set(vec![]); }
                if !on_stage {
                    let trading = army::in_trade(&w);
                    let (owners, plant_turn) = army::events_observe(name, &w, sh, &mut ev);
                    // a questing bot fights its quest's Kill steps: only random-event npcs for it
                    ev.flee_attackers = member.job.flees_attackers() && (!questing || swarm::quest::role::survival(name).is_none());
                    ev.poison_care = ev.flee_attackers && member.job != army::Job::Thief;
                    ev.mugger_teleport = member.job == army::Job::Miner;
                    ev.defer_plants = member.job == army::Job::Crafter;
                    ev.note_target(exec.npc_target());
                    ev.fled_from = None; // no claimed work locs on this path (fleet.rs marks its own)
                    if let Some(p) = ev.interrupt(name, &mut w, trading, exec.busy(), &owners, &plant_turn) {
                        // instrument (2026-11-25): crafter trades with a ferry that just had a genie/old man event kept closing
                        // "we closed it" every ~4 s with exec idle; this is the one unlogged close of an open trade
                        if trading { sh.lock().event(format!("{name}: event plan closes the trade: {:?}", p.first().map(|a| a.label()))); ss.out.close_modal(); w.main_if = None; }
                        if job == Job::Crafter { sh.lock().main.event_op_f = Some(w.frames); }
                        exec.set(p); }
                    else if !exec.in_dialog() && ev.housekeeping(&w, &mut ss.out, job == Job::Crafter, trading, if questing { swarm::quest::role::keeps(name) } else if job == Job::Crafter { &[swarm::events::OBJ_TRIFFID_FRUIT] /* dropped in his request's batch (desk_tick) */ } else { &[] }) == 2 && !exec.label().starts_with("wait") {
                        exec.set(vec![swarm::exec::Action::Wait { until: swarm::exec::Cond::All(vec![swarm::exec::Cond::Lacks(swarm::events::OBJ_GENIE_LAMP), swarm::exec::Cond::Lacks(swarm::events::OBJ_PICKAXE_HANDLE)]), timeout: 6 }]);
                    }
                }
                for l in ev.log.drain(..) { sh.lock().event(format!("{name}: {l}")); }
                // a cross-pod hand-over (handover.rs, control "handover"): starts at a safe moment, then owns the bot
                // (and a delivery to the Architect, deliver.rs). Either one owns the bot until it ends: every role tick below yields to
                // `handing` (audit F7: the Crafter, BankFerry, Mule and Architect ticks ran ahead of it and fought the errand)
                let handing = !on_stage && {
                    // (a Steel between fights and meets; a quest it is on waits, the hand-over gates its plan; the Crafter between trades;
                    // nobody with a desk turn)
                    let turn = { let s = sh.lock(); swarm::desk::turn_of(&s, name) || (job == Job::Crafter && s.trade.current.is_some()) };
                    let safe = !army::in_trade(&w) && !turn && (job != Job::Duelist || (duel.g_target.is_none() && !swarm::chatmarket::meeting(name)))
                        && (job != Job::Architect || !swarm::desk::has_work(sh, &swarm::architect::DESK));
                    swarm::handover::tick(name, &w, &mut ss.out, &mut exec, sh, safe && !swarm::deliver::busy(name))
                        || swarm::deliver::tick(name, &w, &mut ss.out, &mut exec, sh, safe && !swarm::handover::busy(name))
                };
                // a bot whose essence sits in an open (or just-closed) offer reads as "empty": don't plan the next leg yet
                let trade_recent = [&tc, &tr].iter().any(|c| c.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3))) || army::in_trade(&w)
                    || hide.desk.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3)) || qloot.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3))
                    // crafter 2's line (qc2): in the frame between the two trade screens a hauler's offered 23 read as 0 and the
                    // planner sent it to the Ardougne bank; that step closed the confirm screen (355 of 355 Ferry fails, 2026-11-27)
                    || qc2.recent(Duration::from_secs(3));
                let rescuing = { let s = sh.lock(); s.rescuer.as_deref() == Some(name) || s.bank_owner.as_deref() == Some(name)
                    || (w.region() == swarm::world::Region::Surface && s.talisman_debt.as_ref().is_some_and(|d| d.0 == name && !w.has(swarm::site::site().talisman) || (w.inv.count(swarm::site::site().talisman) >= 2 && army::donor_near(&s)))) };
                // a farm trip to a pen the Steel is no longer dealt: drop it, the planner sends it to its pen (farm::stale_trip)
                if job == Job::Duelist && !questing && exec.busy() && !army::in_trade(&w) {
                    let label = exec.label();
                    if let Some(p) = swarm::farm::stale_trip(name, &w, &label) {
                        sh.lock().event(format!("{name}: FARM trip to the {p} camp dropped: not its pen now ({label})"));
                        exec.set(vec![]);
                    }
                }
                // (a Steel handing its laws to a courier beside it holds still: courier.rs law_giver_tick)
                if !on_stage && !exec.busy() && Instant::now() >= backoff_until && !trade_recent && !rescuing && !swarm::courier::giving_laws(name, sh, &w) && !swarm::chatmarket::meeting(name) && !handing {
                    army::PLANNING.with(|c| *c.borrow_mut() = Some(army::PlanCtx { recovering: rec.is_some(), hold: None }));
                    let p = army::plan(&member, &w, &exec.routes);
                    help_hold = army::PLANNING.with(|c| c.borrow_mut().take()).and_then(|c| c.hold);
                    if let Some(why) = &help_hold {
                        // stuck: hold position (drop the whole plan) and call for help, rate-limited per bot
                        if let Some(l) = swarm::nav::help(name, w.pos(), why) { sh.lock().event(l.clone()); }
                    } else if !p.is_empty() { exec.set(p); }
                }
                // tick eating on quest stages that tank monsters (quest::survive)
                // + a drafted Steel resting between quests ("combat meanwhile"): Gus walked from Seers' back to the
                // combat site over White Wolf Mountain with no eater and died at 2850,3495 (2026-11-19)
                // crafter 2's line tick-eats the food the nature line carries (crafter2::eat_tick; EventCtl flees)
                // (not in the gap between the trade screens: an op there closes the trade)
                if (matches!(job, Job::Crafter2 | Job::Feeder) || (job == Job::Altar && swarm::fed::site_for(name).is_some())) && !on_stage && !qc2.recent(Duration::from_millis(1500)) { swarm::crafter2::eat_tick(name, &w, &mut ss.out, sh); }
                if (questing || (job == Job::Duelist && swarm::quest::role::drafted(name))) && !on_stage && swarm::quest::role::survival_tick(name, &w, &mut ss.out, &mut exec) {
                    duel.g_busy_frame = Some(w.frames); // its p_delay drops the next tick's prayer buttons (flick_frame skips that frame)
                }
                match if on_stage { exec.pause(); Status::Running } else { exec.tick(&w, &mut ss.out) } {
                    // a questing Steel waiting at a spawn for its respawn (quest::plan Take/TakeAt: a 5 s Wait, re-planned):
                    // not a failure. Pip Steel gave up Sheep Shearer after 6 such waits while 3 other Steels took the one
                    // pair of shears, and 6 in a row would also relog (2026-11-18). The 45 min stage limit still applies.
                    // and a hunt that timed out without its drop (op2 … timed out): imp beads are 5/128 a kill each, ~53 kills
                    // for all four, so a hunter making kills would hit 6 "failures" long before its beads (2026-11-18)
                    // crafter 2's line waiting at a bank for a fare or food hand-over (crafter2.rs: Wait never): not a failure
                    // (5 broke Feeders relogged every ~4 min, 2026-11-27)
                    Status::Failed(why) if matches!(job, Job::Feeder | Job::Crafter2 | Job::Altar) && why == "wait timed out" => {}
                    Status::Failed(why) if questing && (why == "wait timed out" || (why.starts_with("op2 npc") && why.contains("timed out"))) => {}
                    // a training chop's timeout on a training tree: a missed roll, expected (quest::role::chop_quiet; 1 in 5
                    // still counts below). Fen Steel relogged on 6 in a row (2026-11-22)
                    Status::Failed(why) if questing && swarm::quest::role::chop_quiet(name, &why) => {}
                    // the bank has none of it: the snapshot (World::bank_lacks) steers the planner; no fail, no relog count
                    Status::Failed(why) if why.kind == swarm::exec::FailKind::BankLacks => { sh.lock().event(format!("{name}: {why}")); }
                    // the mountain guard's refusal: no fail count, no relog; the next think is the fare gate (army::mountain_gated)
                    Status::Failed(why) if why.kind == swarm::exec::FailKind::Mountain => {
                        let l = army::mountain_refused(name, &why.action.as_ref().map_or("?".to_string(), |a| a.label()));
                        backoff_until = Instant::now() + Duration::from_secs(2);
                        sh.lock().event(format!("{name}: {l} ({why})"));
                    }
                    Status::Failed(why) if ev.flee_ended_short(&why) => { sh.lock().event(format!("{name}: flee ended short ({why})")); }
                    Status::Failed(why) => {
                        if questing { swarm::quest::role::failed(name, &why); }
                        if job == Job::Duelist { swarm::slayer::failed(name, &why.why); } // a Slayer task's unsafe route (slayer.rs)
                        // a questing Steel's "no path" belongs to the quest role's budget (fare, food, then MAX_FAILS and a
                        // STUCK report): counted here too, the 6th relogged one failure before the role could give up
                        // (Wyn, Rex, Bo Steel looped on Hazeel Cult's hideout, 2026-11-21). So does a render the leg
                        // certification refused: deterministic, a relog renders it the same (Rex Steel, 408 relogs at the
                        // Mourner HQ, 2026-11-21)
                        // (an escape's "no path" isn't the role's: the fare check never sees it, so it counts here too)
                        if !(questing && (why.contains("no path") || why.contains("can't take that step")) && !swarm::quest::role::escaping(name)) { consecutive_fails += 1; }
                        if why.contains("withdraw 995") && why.contains("bank has 0") { broke += 1; }
                        if broke >= 2 {
                            sh.lock().retire(name, "broke: no pickaxe, no coins, empty bank");
                        }
                        backoff_until = Instant::now() + Duration::from_secs(2);
                        {
                            let mut s = sh.lock();
                            if let Some(l) = s.live.get_mut(name) { l.fails += 1; l.last_error = why.why.clone(); }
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
                if job == Job::Crafter {
                    let (starving, ferries) = { let s = sh.lock();
                        (s.bank_owner.is_some(), s.roster.iter().filter(|m| m.job == Job::BankFerry && s.live.get(&m.name).is_some_and(|l| l.online)).count()) };
                    army::FERRIES_ONLINE.store(ferries, std::sync::atomic::Ordering::Relaxed);
                    army::TALISMAN_DEBT.store(sh.lock().talisman_debt.is_some(), std::sync::atomic::Ordering::Relaxed);
                    // (COURIER_MODE is set by the status writer every second, crafter online or not: see there)
                    army::DELIVER_MIN.store(if starving { army::MINER_DELIVER_STARVING } else { army::MINER_DELIVER }, std::sync::atomic::Ordering::Relaxed);
                }
                // farm mode: a cow fighter with a load hands it to the hide runner instead of fighting
                let hide_job = job == Job::Duelist && !questing && { let s = sh.lock(); swarm::farm::giving(name, &w, &s) };
                // (a Steel on a PM meet errand, either side, holds its fights and hand-ins: chatmarket.rs meet_tick)
                let meeting = job == Job::Duelist && (swarm::chatmarket::meeting(name) || handing);
                if job == Job::Duelist && !questing && !on_stage && !exec.busy() && !meeting { swarm::farm::giver_tick(name, &w, &mut ss.out, sh, &mut hide, hide_job); }
                // farm mode: a giants / hobgoblins Steel with a load hands it to its pen's loot runner at the meet (courier.rs loot)
                let loot_job = job == Job::Duelist && !questing && !on_stage && !meeting && !hide_job && swarm::farm::loot_giver_tick(name, &w, &mut ss.out, sh, &mut qloot, exec.busy());
                if job == Job::Duelist && !loot_job { swarm::farm::give_skipped_note(name, &w, &format!("questing {questing} on_stage {on_stage} meeting {meeting} hide_job {hide_job}")); }
                // a questing Steel out of coins (quest::role::coin_ask): the fleet's treasury pays it like any worker. Its need goes
                // on the Treasurer's book (fleet.coin_need, what the coin_out desk pays), and at the spot we are the desk's partner.
                // (a farming Steel's Champions' Guild buy collects the same way: supply::guild_coins)
                let guild_ask = if job == Job::Duelist && !questing { swarm::supply::guild_coins(name) } else { None };
                if (questing || guild_ask.is_some()) && !on_stage && !handing {
                    if let Some(target) = if questing { swarm::quest::role::coin_ask(name) } else { guild_ask } {
                        let cout = swarm::fleet::coin_out_desk();
                        let have = w.inv.count(swarm::ids::COINS);
                        let trading = army::in_trade(&w);
                        if have >= target && !trading {
                            if questing { swarm::quest::role::coins_done(name); } else { swarm::supply::guild_coins_done(name); }
                            swarm::chatmarket::clear(name);
                            let mut s = sh.lock();
                            s.fleet.coin_need.remove(name);
                            s.event(format!("{name}: {} coins from the treasury: holding {have}", if questing { "QUEST" } else { "RUNE" }));
                            drop(s);
                            swarm::desk::leave_paid(sh, &cout, name);
                        } else {
                            // (bind first: no Shared guard may be held while a desk function locks again)
                            let (why, owner) = { let s = sh.lock(); (swarm::fleet::coins_unpayable(&s, &w, target), swarm::fleet::treasurer(&s)) };
                            match (why, owner) {
                                (Some(why), _) if !trading => {
                                    if questing { swarm::quest::role::coins_refused(name, &why); } else { swarm::supply::guild_coins_refused(name, &why); }
                                    swarm::chatmarket::clear(name);
                                    let mut s = sh.lock();
                                    s.fleet.coin_need.remove(name);
                                    s.event(format!("{name}: {} no coins from the treasury ({why})", if questing { "QUEST" } else { "RUNE" }));
                                    drop(s);
                                    swarm::desk::leave(sh, &cout, name);
                                }
                                (_, Some(owner)) => {
                                    sh.lock().fleet.coin_need.insert(name.to_string(), target);
                                    let at_spot = w.region() == swarm::world::Region::Surface && w.dist(cout.at.0, cout.at.1) <= cout.radius;
                                    if at_spot && (!exec.busy() || trading) && (trading || swarm::chatmarket::asker_tick(name, &owner, cout.name, cout.at, true, swarm::ids::COINS, target.saturating_sub(have), swarm::chatmarket::OnNo::Fall, &w, &mut ss.out, sh)) { swarm::desk::partner_tick(name, &owner, &cout, &vec![(swarm::ids::COINS, 0)], &w, &mut ss.out, sh, &mut qcoin); }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                // a questing Steel collecting iron bars (quest::role::bar_ask, The Knight's Sword): the fleet's bar keeper
                // (fleet.rs bar_out desk) gives them at its spot, as the treasury gives coins
                if questing && !on_stage && !handing {
                    if let Some(target) = swarm::quest::role::bar_ask(name) {
                        let spec = swarm::fleet::bar_out_desk();
                        let have = w.inv.count(swarm::fleet::IRON_BAR);
                        let trading = army::in_trade(&w);
                        if have >= target && !trading {
                            swarm::quest::role::bars_done(name);
                            let mut s = sh.lock();
                            s.fleet.bar_need.remove(name);
                            swarm::fleet::bar_event(&mut s, name, format!("paid: holding {have}"));
                            s.event(format!("{name}: QUEST iron bars from the fleet: holding {have}"));
                            drop(s);
                            swarm::desk::leave(sh, &spec, name);
                        } else {
                            let at_spot = w.region() == swarm::world::Region::Surface && w.dist(spec.at.0, spec.at.1) <= spec.radius;
                            let keeper = {
                                let mut s = sh.lock();
                                s.fleet.bar_need.insert(name.to_string(), (swarm::fleet::IRON_BAR, target));
                                let k = swarm::fleet::bar_keeper(&s);
                                if k != s.fleet.bar_keeper { let msg = format!("keeper is now {}", k.as_deref().unwrap_or("nobody (no iron smith with bars)")); swarm::fleet::bar_event(&mut s, "desk", msg); }
                                s.fleet.bar_keeper = k.clone();
                                let st = format!("registered for {target} (holding {have}), keeper {}, {}", k.as_deref().unwrap_or("none"), if at_spot { "waiting at the desk" } else { "on the way" });
                                swarm::fleet::bar_event(&mut s, name, st);
                                k
                            };
                            if let Some(keeper) = keeper {
                                if at_spot && (!exec.busy() || trading) { swarm::desk::partner_tick(name, &keeper, &spec, &vec![(swarm::fleet::IRON_BAR, 0)], &w, &mut ss.out, sh, &mut qbar); }
                            }
                        }
                    } else if sh.lock().fleet.bar_need.remove(name).is_some() {
                        swarm::desk::leave(sh, &swarm::fleet::bar_out_desk(), name);
                    }
                }
                // quest supplies (questsupply.rs): a questing Steel at a producer's desk asks for what its quest declares (`wtb trout 10`),
                // and any Steel short of food takes it from a food desk (`wtb swordfish 8`, courier.rs food) or a PM meet
                if job == Job::Duelist && !on_stage && !handing { swarm::questsupply::steel_tick(name, &w, &mut ss.out, sh, &mut qqs, exec.busy()); }
                // supplies (supply.rs): a Steel (and a courier: it fights for quests too) keeps its weapon order on the book and takes the Buyer's delivery wherever it is;
                // the Buyer buys and delivers
                if (job == Job::Duelist || (job == Job::Carrier && !swarm::courier::special(&member))) && !on_stage && !handing { swarm::supply::fighter_tick(name, &w, &mut ss.out, &mut exec, sh, &mut qsup, swarm::supply::Orderer::Steel { questing }); }
                if job == Job::Duelist && !on_stage && !handing { swarm::courier::law_giver_tick(name, &w, &mut ss.out, &mut exec, sh, &mut qlaw); }
                // the PM meet (chatmarket.rs): a holder answers between fights, never on a quest step or near a trade
                if job == Job::Duelist && !on_stage && !handing {
                    let safe = swarm::quest::role::current(name).is_none() && duel.g_target.is_none() && !trade_recent && !hide_job && !loot_job;
                    swarm::chatmarket::meet_tick(name, &w, &mut ss.out, &mut exec, sh, &mut qmeet, safe);
                }
                if job == Job::Buyer && !on_stage && rec.is_none() && !handing { swarm::supply::buyer_tick(name, &member, &w, &mut ss.out, &mut exec, sh, &mut qsup, &mut qcoin); }
                // (never within 3 s of a trade window: one fight op in the frame between the two trade screens closed every
                // hide trade, "I can't reach that!", 2026-11-17)
                if job == Job::Duelist && !questing && !on_stage && rec.is_none() && !meeting { swarm::farm::cook_tick(name, &w, &mut ss.out, sh, &mut qfood, exec.busy()); }
                if job == Job::Duelist { swarm::duel::publish_levels(name, &w, sh); }
                if job == Job::Duelist { swarm::slayer::observe(name, &w); for e in swarm::slayer::drain_events() { sh.lock().event(e); } }
                if job == Job::Duelist && !questing && !on_stage && !exec.busy() && rec.is_none() && !hide_job && !loot_job && !trade_recent && !meeting && !swarm::supply::picking(name) { swarm::duel::tick(name, &w, &mut ss.out, sh, &mut duel); }
                else if job == Job::Duelist && !questing && swarm::farm::in_pen(&w) {
                    // instrument (Ada Steel stood 110 min at the Rogues' Castle with no fight and no "FARM no target", 2026-12-09): what blocks the combat tick
                    swarm::farm::gate_note(name, &w, &format!("on_stage {on_stage} exec_busy {} ({}) rec {} hide {hide_job} loot {loot_job} trade_recent {trade_recent} meeting {meeting} picking {}",
                        exec.busy(), exec.label(), rec.is_some(), swarm::supply::picking(name)));
                }
                if job == Job::HideRunner && !on_stage && !handing { swarm::farm::runner_tick(name, &w, &mut ss.out, &exec, sh, &mut hide.desk); }
                if job == Job::Crafter && !handing { army::crafter_rescue_tick(&w, &mut ss.out, sh, &mut tc); }
                // a hand-over or delivery first, for every job (audit F7); (ahead of the in-altar fallback below too: crafter 2 in
                // the body altar with essence never queues for Runelord)
                if handing {}
                else if job == Job::Crafter { army::crafter_tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc); }
                else if job == Job::BankFerry && army::talisman_return_tick(name, &w, &mut ss.out, &mut exec, sh, &mut tr) {}
                else if (job == Job::BankFerry || (job == Job::Miner && sh.lock().help_since.is_some())) && army::rescuer_tick(name, &w, &mut ss.out, &mut exec, sh, &mut tr) {}
                else if job == Job::BankFerry { army::bank_ferry_tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc, &mut tr); }
                else if job == Job::Mule { swarm::mule::tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc); }
                else if job == Job::Architect { swarm::architect::tick(name, &w, &mut ss.out, &mut exec, sh, &mut qarch); }
                else if job == Job::Crafter2 { swarm::crafter2::tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc, &mut qc2); }
                else if job == Job::Altar && swarm::mage::is(name) { swarm::mage::tick(name, &w, &mut ss.out, &mut exec, sh); }
                else if job == Job::Altar && swarm::potter::is(name) { swarm::potter::tick(name, &w, &mut ss.out, &mut exec, sh); }
                else if job == Job::Altar { swarm::altar::tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc, &mut qc2); }
                else if job == Job::Feeder { swarm::crafter2::feeder_tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc, &mut qc2); }
                else if job == Job::Courier { army::courier_tick(name, &w, &mut ss.out, &mut exec, sh, &mut tc, &mut tr); }
                else if job == Job::Miner && !exec.busy() && w.region() == swarm::world::Region::Surface && w.dist(army::VAR_BANK.0, army::VAR_BANK.1) <= 4
                    && (w.has(swarm::ids::ESSENCE_NOTE) || army::in_trade(&w)) && sh.lock().var_owner.is_some() {
                    army::runner_trade(name, &w, &mut ss.out, sh, &mut tc, army::Desk::Varrock); // miner → Varrock courier
                }
                // at the CURRENT site's bank (Edgeville for body runes): miner_plan sends note carriers to site().bank, but this
                // hook checked the Falador (air) bank, so ~60 miners stood at Edgeville with their notes from the body
                // cutover on, and the crafter lived on the bank stock until it ran down (2026-11-19)
                else if job == Job::Miner && !exec.busy() && w.region() == swarm::world::Region::Surface
                    && { let b = swarm::site::site().bank; w.dist(b.0, b.1) <= 4 }
                    && (w.has(swarm::ids::ESSENCE_NOTE) || army::in_trade(&w)) {
                    if sh.lock().bank_owner.is_some() { army::runner_trade(name, &w, &mut ss.out, sh, &mut tc, army::Desk::Bank); } // miner → bank desk
                }
                else if !exec.busy() && w.region() == swarm::site::site().region && (w.inv.count(ESSENCE) > 0 || army::in_trade(&w)) && member.stage == army::stage::DONE {
                    army::runner_trade(name, &w, &mut ss.out, sh, &mut tc, army::Desk::Crafter);
                }
                {
                    // quest-role reads first: they take the role's own locks, never under `Shared` (army froze with
                    // every session parked 8 min after the roster record shipped, 2026-11-19; cause unproven)
                    let task = if questing { swarm::quest::role::current(name).unwrap_or("").to_string() } else { String::new() };
                    let training = if questing { swarm::quest::role::training(name) } else { None };
                    let mut s = sh.lock();
                    let l = s.live.entry(name.into()).or_default();
                    l.online = true;
                    let state = if exec.busy() { exec.label() } else if let Some(why) = &help_hold { format!("HELP: {why}") } else if swarm::site::in_altar(&w) { "trading/crafting".into() } else { "thinking".into() };
                    if state != l.state || l.since == 0 { l.since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0); }
                    l.state = state;
                    l.task = task;
                    l.hp = w.stats.get(&3).map(|x| (x.1, swarm::duel::base_level(x.0))).unwrap_or((0, 0));
                    l.poison = w.poison_left();
                    l.xp_total = w.xp_total(); l.xp_combat = w.xp_combat();
                    l.main_if = w.main_if;
                    {
                        let xp: u64 = w.stats.values().map(|x| x.0 as u64).sum();
                        let sig = w.inv.slots.iter().enumerate().fold(1469598103934665603u64, |h, (i, s)| {
                            let v = s.map(|(o, n)| ((o as u64) << 32) | n as u64).unwrap_or(0) ^ ((i as u64) << 56);
                            (h ^ v).wrapping_mul(1099511628211)
                        });
                        if xp != l.xp_sum || sig != l.inv_sig || l.progress == 0 { l.progress = swarm::army::epoch(); }
                        l.xp_sum = xp; l.inv_sig = sig;
                    }
                    l.last_msgs = w.recent.iter().rev().take(3).rev().map(|(_, m)| m.chars().take(120).collect()).collect();
                    l.region = format!("{:?}", w.region());
                    l.pos = w.pos(); l.pid = w.pid; l.run_energy = w.run_energy; l.mining_lvl = w.level(STAT_MINING);
                    l.ess_held = w.inv.count(ESSENCE);
                    l.inv = w.inv.slots.iter().flatten().copied().collect();
                    if let Some(b) = swarm::toll::bank_view(&w) { l.bank = Some(b); }
                    l.worn = w.worn.slots.iter().flatten().copied().collect();
                    if questing { swarm::quest::carry::save(name, &w); l.quests = swarm::quest::status(&w); if let Some(t) = training { l.quests.push(("_training", t)); } }
                    s.mine_xp_set(name, w.xp(STAT_MINING));
                }
                let msgs: Vec<String> = w.messages.drain(..).collect();
                for m in msgs {
                    if (job == Job::Crafter || swarm::site::in_altar(&w)) && !m.contains(":tradereq:") { sh.lock().event(format!("{name} msg: \"{m}\"")); }
                    if m.contains("dead") { let p = pos_hist.front().copied().flatten(); sh.lock().event(format!("{name}: DIED near {p:?} (~2 s before; now {:?}; nearest npc {:?})", w.pos(), w.killer_npc())); }
                    if m.contains("Congratulations") || m.contains("advanced") || m.contains("can't reach") || m.contains("You need") || m.contains("pickaxe") {
                        sh.lock().event(format!("{name}: \"{m}\""));
                    }
                }
            }
        }
        if let Err(e) = ss.flush().await { return format!("write error: {e}"); }
    }
}

/// Wait for every connected session to snapshot, write the resume file, and exec the (rebuilt) binary in place with
/// the sockets left open. The server never sees a logout.
async fn hot_reload(sh: &Arc<Mutex<Shared>>, a: &Args) -> Result<()> {
    let t0 = Instant::now();
    while !sh.lock().in_session.is_empty() && t0.elapsed() < Duration::from_secs(30) { tokio::time::sleep(Duration::from_millis(200)).await; }
    let snaps = std::mem::take(&mut sh.lock().snaps);
    let path = ".tui/rcarmy-resume.json";
    std::fs::write(path, serde_json::to_vec(&snaps)?)?;
    sh.lock().save_roster();
    // clear the reload request, or the new process would reload again at once
    if let Ok(t) = std::fs::read_to_string(&a.control) {
        if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&t) { v["reload"] = serde_json::Value::Null; let _ = std::fs::write(&a.control, serde_json::to_vec_pretty(&v)?); }
    }
    let fds: Vec<i32> = snaps.iter().filter_map(|s| s["fd"].as_i64().map(|f| f as i32)).collect();
    let pending: Vec<String> = sh.lock().in_session.iter().cloned().collect();
    if HANDOVER.load(std::sync::atomic::Ordering::SeqCst) {
        if let Some(kp) = swarm::keeper::path() {
            let items: Vec<(String, i32)> = snaps.iter().filter_map(|s| Some((s["name"].as_str()?.to_string(), s["fd"].as_i64()? as i32))).collect();
            match swarm::keeper::put(&kp, &items) {
                Ok(n) => { eprintln!("[rcarmy] handover: {n} sessions to the keeper after {:.1} s; {} not ready (they relog): {:?}; exiting", t0.elapsed().as_secs_f32(), pending.len(), pending); std::process::exit(0); }
                Err(e) => eprintln!("[rcarmy] handover to the keeper FAILED ({e:#}): exiting anyway; the new container logs everyone in fresh"),
            }
            std::process::exit(1);
        }
    }
    eprintln!("[rcarmy] hot reload: {} sessions handed over after {:.1} s; {} not ready (restarted fresh): {:?}; exec", fds.len(), t0.elapsed().as_secs_f32(), pending.len(), pending);
    let mut args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|x| x == "--resume") { args.drain(i..(i + 2).min(args.len())); }
    let exe = args.remove(0);
    use std::os::unix::process::CommandExt;
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(&args).arg("--resume").arg(path);
    unsafe { cmd.pre_exec(move || { for fd in &fds { libc::fcntl(*fd, libc::F_SETFD, 0); } Ok(()) }); }
    let err = cmd.exec(); // only returns on failure
    anyhow::bail!("hot reload exec failed: {err}")
}

/// Run a bot task under a supervisor: a panic (a decoder bug, say) must not leave a silent zombie that stays logged
/// in doing nothing. Log it, drop the session (its socket closes) and start the bot again.
fn spawn_bot(args: (String, Endpoint, Arc<Mutex<Shared>>, Arc<HashMap<String, Route>>, Appr, Option<(Session, World)>)) -> tokio::task::JoinHandle<()> {
    let (name, ep, sh, routes, appr, resume) = args;
    tokio::spawn(async move {
        let mut resume = resume;
        loop {
            let r = tokio::spawn(bot(name.clone(), ep.clone(), sh.clone(), routes.clone(), appr.clone(), resume.take())).await;
            match r {
                Err(e) if e.is_panic() => {
                    let msg = { let p = e.into_panic(); p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "?".into()) };
                    let stop = {
                        let mut s = sh.lock();
                        s.in_session.remove(&name);
                        if let Some(l) = s.live.get_mut(&name) { l.online = false; }
                        s.event(format!("{name}: PANIC ({msg}); restarting the bot"));
                        s.shutdown || s.reload
                    };
                    if stop { return; }
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
                _ => return,
            }
        }
    })
}

/// A reload request waits here until the rebuilt binary passes `--check`; only then do sessions hand over.
/// SIGTERM in the pod, not a deletion: hot_reload hands the sockets to the keeper instead of re-executing
static HANDOVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static KUBE_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static RELOAD_REQ: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Run the rebuilt binary with `--check`: everything main does before resuming sessions (routes, sites, key, /crc).
/// Any failure there after the exec would drop every handed-over socket, so the old process refuses the reload
/// and keeps running instead (2026-11-18: one "Connection reset by peer" on /crc0 logged out all 487 bots).
async fn reload_gate(sh: &Arc<Mutex<Shared>>, a: &Args) {
    if !RELOAD_REQ.load(std::sync::atomic::Ordering::SeqCst) || sh.lock().reload { return; }
    let mut args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|x| x == "--resume") { args.drain(i..(i + 2).min(args.len())); }
    let exe = args.remove(0);
    let t0 = Instant::now();
    let out = tokio::time::timeout(Duration::from_secs(150), tokio::process::Command::new(&exe).args(&args).arg("--check").kill_on_drop(true).output()).await;
    let verdict = match out {
        Ok(Ok(o)) if o.status.success() => Ok(()),
        Ok(Ok(o)) => Err(format!("{}: {}", o.status, String::from_utf8_lossy(&o.stderr).lines().rev().take(3).collect::<Vec<_>>().join(" | "))),
        Ok(Err(e)) => Err(format!("spawn: {e}")),
        Err(_) => Err("timed out after 150 s".into()),
    };
    let mut s = sh.lock();
    match verdict {
        Ok(()) => { s.reload = true; s.event(format!("control: preflight ok in {:.1} s; sessions handing over", t0.elapsed().as_secs_f32())); }
        Err(e) => {
            RELOAD_REQ.store(false, std::sync::atomic::Ordering::SeqCst);
            s.event(format!("control: hot reload REFUSED, the new binary failed its preflight ({e}); still running the old one"));
            eprintln!("[rcarmy] hot reload REFUSED: preflight failed: {e}");
            if let Ok(t) = std::fs::read_to_string(&a.control) {
                if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&t) { v["reload"] = serde_json::Value::Null; if let Ok(b) = serde_json::to_vec_pretty(&v) { let _ = std::fs::write(&a.control, b); } }
            }
        }
    }
}

fn read_control(path: &str, sh: &Arc<Mutex<Shared>>, default_runners: usize) {
    let Ok(txt) = std::fs::read_to_string(path) else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { return };
    let mut s = sh.lock();
    if v["reload"] == true && !s.reload && !RELOAD_REQ.swap(true, std::sync::atomic::Ordering::SeqCst) { s.event("control: hot reload requested; preflighting the new binary".into()); }
    if v["shutdown"] == true && !s.shutdown { s.shutdown = true; s.event("control: shutdown requested; logging everyone out".into()); }
    // "chat_test": "<bot name>" → that bot says "hello from <name>" once per new value (toolkit 09 phase 1)
    // "coin_test": "<Steel>" → that questing Steel asks the treasury for coins once per new value (toolkit 09 phase 2)
    if let Some(n) = v["coin_test"].as_str().filter(|n| !n.is_empty()) { if s.coin_test_seen.as_deref() != Some(n) { s.coin_test_seen = Some(n.to_string()); s.event(format!("control: coin_test → {n}")); swarm::quest::role::coins_want(n); } }
    // "handover": [{from, to, obj, n, bank}] → cross-pod hand-overs; the same list goes into both pods' files (handover.rs)
    // "food_auto": {from, obj, n, bank, noted, peers} → a food hand-over for every line member short of food (handover.rs)
    swarm::handover::set_control(&v["handover"], &v["food_auto"]);
    // "scene": a staged scene (scene.rs, the lore engine): its cast gathers and speaks a script; the same entry in every pod
    swarm::scene::set_control(&v["scene"]);
    swarm::deliver::set_control(&v["deliver"]);
    // "slayer": [names] or N → those Steels run Slayer; "slayer_test": true → test-world harness cheats (slayer.rs)
    swarm::slayer::set_control(&v["slayer"], &v["slayer_test"], &v["slayer_probe"], &v["slayer_key_test"]);
    // "reserve": {"<item>": N} / "steward": {"<house>": "<account>"} (toll.rs; docs/factions/STEWARDS.md "Control keys")
    for l in swarm::toll::set_control(&v["reserve"], &v["steward"]) { s.event(l); }
    // "orders": [{house, job, site_key, bots, level}] → the stewards' open job orders; fleet::best_site / rebalance deal them (docs/AUTONOMY.md)
    if let Some(l) = swarm::fleet::set_orders(&v["orders"]) { s.event(l); }
    // "meet_test": "<Steel>" → that Steel wants 300 feathers by PM meet, once per new value (chatmarket.rs)
    if let Some(n) = v["meet_test"].as_str().filter(|n| !n.is_empty()) { if swarm::chatmarket::test_want(n) { s.event(format!("control: meet_test → {n}")); } }
    let ct = v["chat_test"].as_str().filter(|n| !n.is_empty()).map(String::from);
    if ct != s.chat_test_seen { s.chat_test_seen = ct.clone(); if ct.is_some() { s.event(format!("control: chat_test → {}", ct.as_deref().unwrap_or(""))); s.chat_test = ct; } }
    let mut paused: std::collections::HashSet<String> = v["paused"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let runners = v["runners"].as_u64().map(|n| n as usize).unwrap_or(default_runners);
    // "webwalk": "host:port" → renders, the shared cache and live trips from the webwalk service pod ("" = local)
    if let Some(ww) = v["webwalk"].as_str() { swarm::webwalk::remote::use_addr(ww); }
    // the Bot CRDs (kube_bots.rs): "kube": true in the control file starts the controller in a running army (a hot
    // reload keeps the process's args, so a new flag couldn't reach it); a Bot's spec.paused pauses, spec.job re-jobs
    if v["kube"] == true && !KUBE_ON.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let groups: Vec<String> = v["kube_groups"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_else(|| ["rc", "fleet", "steels", "supply", "wood"].map(String::from).to_vec());
        s.event(format!("control: kube controller on for {groups:?} (sha {})", swarm::locks::SHA));
        swarm::kube_bots::spawn(sh.clone(), groups, swarm::kube_bots::owner(), ".tui/triage.json".into());
    }
    if let Some(k) = s.kube.as_mut() {
        // "groups": [..] moves this process's groups live: bots of a dropped group log out (paused) and stay out
        let mut moved = None;
        if let Some(gs) = v["groups"].as_array() {
            let gs: Vec<String> = gs.iter().filter_map(|x| x.as_str().map(String::from)).collect();
            if !gs.is_empty() && gs != k.groups {
                let mine: std::collections::HashSet<String> = gs.iter().cloned().collect();
                k.foreign = k.group_of.iter().filter(|(_, g)| !mine.contains(*g)).map(|(a, _)| a.clone()).collect();
                moved = Some(format!("control: groups {:?} → {gs:?} ({} foreign accounts)", k.groups, k.foreign.len()));
                k.groups = gs;
            }
        }
        if let Some(l) = moved { s.event(l); }
        let k = s.kube.as_mut().unwrap();
        paused.extend(k.paused.iter().cloned());
        paused.extend(k.foreign.iter().cloned());
        // edge-triggered: only a spec.job that changed since we last looked is an order
        let edited: Vec<(String, Job)> = k.jobs.iter().filter(|(a, j)| k.seen.get(*a) != Some(*j)).map(|(a, j)| (a.clone(), *j)).collect();
        for (a, j) in &edited { k.seen.insert(a.clone(), *j); }
        let changes: Vec<(String, Job, Job)> = edited.into_iter()
            .filter_map(|(n, to)| s.roster.iter().find(|m| m.name == n && !m.retired && m.job != to).map(|m| (n.clone(), m.job, to))).collect();
        // (a fleet account never takes an RC job, from a Bot spec either: fleet::job_ok)
        let (changes, refused): (Vec<_>, Vec<_>) = changes.into_iter().partition(|(n, from, to)| swarm::fleet::job_ok(n, *from, *to));
        for (n, from, to) in refused { s.event(format!("kube: {n} job {from:?} → {to:?} (Bot spec) refused: a fleet account takes no RC job")); }
        for (n, from, to) in changes {
            if let Some(m) = s.roster.iter_mut().find(|m| m.name == n) { m.job = to; }
            s.event(format!("kube: {n} job {from:?} → {to:?} (Bot spec)"));
        }
    }
    // recruits (kube_bots::RECRUIT): an annotated Bot whose account the roster lacks joins as a fresh member with its
    // spec's job, site and stage. One per poll, like enlisting: first-login bcrypt is slow. The login server creates the
    // account on its first login.
    let recruit = s.kube.as_ref().and_then(|k| k.recruits.iter().find(|r| !s.roster.iter().any(|m| m.name == r.account)).cloned());
    if let Some(r) = recruit {
        s.roster.push(Member { name: r.account.clone(), job: r.job, stage: r.stage, retired: false, site: r.site.clone(), anvil: None });
        s.save_roster();
        s.spawn_q.push(r.account.clone());
        let faction = if swarm::oath::member(&s, &r.account) { " (the Unbanked)" } else { "" };
        s.event(format!("kube: recruit {} joins as {:?} at {:?}{faction}", r.account, r.job, r.site));
    }
    for (i, m) in s.roster.iter().filter(|m| m.job != Job::Crafter && m.job != Job::Duelist && m.job != Job::Mule && m.job != Job::Architect && m.job != Job::Buyer && m.job != Job::Crafter2 && m.job != Job::Altar && !m.job.is_fleet() && !m.retired).enumerate() { if i >= runners { paused.insert(m.name.clone()); } }
    // "unretire": [names]: bring retired members back (e.g. ferries wrongly retired as stranded with a body talisman in
    // their bank, 2026-11-17). They return as miners; a miner with a talisman in its bank is promoted to ferry.
    if let Some(list) = v["unretire"].as_array() {
        let mut back = vec![];
        for n in list.iter().filter_map(|x| x.as_str()) {
            if let Some(m) = s.roster.iter_mut().find(|m| m.name == n && m.retired) {
                // (a Feeder comes back a Feeder: as a Miner, the nature line's two Ferries unretired with their talismans went mining, 2026-11-27)
                let feeder = m.job == Job::Feeder || m.site.as_deref() == Some(swarm::crafter2::FEEDER_SITE);
                m.retired = false; if feeder { m.job = Job::Feeder; } else if !swarm::fleet::fleet_account(&m.name, m.job) && m.job != Job::Duelist && m.job != Job::Crafter && m.job != Job::HideRunner { m.job = Job::Miner; } back.push(n.to_string());
            }
        }
        if !back.is_empty() { s.event(format!("control: unretired {}: {}", back.len(), back.join(", "))); s.spawn_q.extend(back); s.save_roster(); }
    }
    // "mule": name → that account becomes the mule (mule.rs), back from retirement if need be; the previous mule (if
    // another) goes back to mining
    if let Some(n) = v["mule"].as_str() {
        if s.roster.iter().any(|m| m.name == n && (m.job != Job::Mule || m.retired)) {
            let n = n.to_string();
            let mut back = false;
            for m in s.roster.iter_mut() {
                if m.name == n { back = m.retired; m.retired = false; m.job = Job::Mule; }
                else if m.job == Job::Mule { m.job = Job::Miner; }
            }
            if back { s.spawn_q.push(n.clone()); }
            s.save_roster();
            s.event(format!("control: mule → {n}{}", if back { " (unretired)" } else { "" }));
        }
    }
    // "crafter2": name → that RC account becomes crafter 2 (crafter2.rs), like the mule; a previous one goes back to mining.
    // (On disk it is a Miner, save_roster: this key re-applies it within a poll of every start.)
    // "altars": {"<account>": "<site>"} → those accounts become altar crafters (altar.rs), like the mule; one dropped from the
    // map goes back to mining. On disk they are Miners (save_roster): the key re-applies them within a poll of every start.
    if let Some(l) = swarm::altar::set_control(&v["altars"]) { s.event(l); }
    // the lines the ninth-altar orders open (fleet::order_bots_ready; altar.rs line_cap): a Miner of this group is dealt to each ordered
    // altar whose talisman exists, kept while the order stands and for the dwell after; never Runelord, crafter 2, a Feeder or a Courier
    // (only in the RC group's pod, the one that holds Runelord: orders reach every pod's control file, and a line needs the couriers)
    if s.roster.iter().any(|m| m.name == "Runelord" && m.job == Job::Crafter) {
        let want: std::collections::BTreeMap<&'static str, usize> = swarm::altar::line_sites().into_iter().map(|x| (x.name, swarm::altar::line_cap(x))).filter(|(_, n)| *n > 0).collect();
        let cands: Vec<String> = { let mut c: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Miner && !m.retired && m.name != "Runelord" && !swarm::toll::is_steward(&m.name) && s.live.get(&m.name).is_some_and(|l| l.online)).map(|m| m.name.clone()).collect(); c.sort(); c };
        let valid = |a: &str| s.roster.iter().any(|m| m.name == a && !m.retired && matches!(m.job, Job::Miner | Job::Altar));
        // the strong crafter (control "crafter2": Quartz, RC 89) takes one open site at a time, fire first (altar.rs STRONG_ORDER); a Miner is
        // dealt to the other open sites as before. It goes back to air (crafter 2) the moment no order stands (and the dwell is over).
        let strong = v["crafter2"].as_str().filter(|n| s.roster.iter().any(|m| m.name == *n && !m.retired && matches!(m.job, Job::Crafter2 | Job::Altar)) && s.live.get(*n).is_some_and(|l| l.online)).map(str::to_string);
        let mut want = want;
        let strong_line = strong.as_ref().and_then(|q| {
            let cur = swarm::altar::lines().get(q).copied();
            swarm::altar::strong_site(&swarm::altar::open_sites(), cur, cur.is_some_and(|c| want.contains_key(c.name))).map(|x| (q.clone(), x))
        });
        if let Some((_, x)) = &strong_line { want.remove(x.name); }
        // (no trainee on the water line: its walk is webwalk risk 120 for a 10-hp bot (Barite died at Draynor on it, 2026-12-02), and a trainee's 1-2x there is
        // a few dozen runes an hour; the strong crafter works water from the Falador bank with food, fed)
        want.remove("water");
        let mut dealt = swarm::altar::deal_lines(&want, &swarm::altar::lines(), &swarm::altar::explicit(), &cands, &valid);
        // the fed stretch line (fed.rs, control "fed", default on): the strong crafter holds its site's talisman, the site's order is open
        // (not only inside its dwell) and 3+ Feeders are online: they feed it at the ruins' door instead of it crafting solo
        let fed = strong_line.as_ref().filter(|(q, x)| v["fed"].as_bool().unwrap_or(true) && swarm::altar::holds_talisman(q) && swarm::altar::open_sites().contains(&x.name)
            && s.roster.iter().filter(|m| m.job == Job::Feeder && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online)).count() >= swarm::fed::MIN_FEEDERS).cloned();
        if let Some((q, x)) = strong_line { dealt.insert(q, x); }
        if let Some(l) = swarm::altar::set_lines(dealt) { s.event(l); }
        if let Some(l) = swarm::fed::set(fed) { s.event(l); }
    }
    // the Crafting trainer the ninth altar's `train craft` order opens (potter.rs): one online Miner of this pod (never Runelord, a house
    // steward, or one on an altar line), kept while the order stands and for the dwell after; it rides Job::Altar while it trains
    if s.roster.iter().any(|m| m.name == "Runelord" && m.job == Job::Crafter) {
        let cands: Vec<String> = { let mut c: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Miner && !m.retired && m.name != "Runelord" && !swarm::toll::is_steward(&m.name) && s.live.get(&m.name).is_some_and(|l| l.online) && swarm::altar::site_of(&m.name).is_none()).map(|m| m.name.clone()).collect(); c.sort(); c };
        let valid = |a: &str| s.roster.iter().any(|m| m.name == a && !m.retired && matches!(m.job, Job::Miner | Job::Altar)) && swarm::altar::site_of(a).is_none();
        let dealt = swarm::potter::deal(swarm::potter::wanted().is_some(), &swarm::potter::trainers(), &cands, &valid);
        if let Some(l) = swarm::potter::set_trainers(dealt) { s.event(l); }
    }
    // the Magic trainer the `train magic` order opens (mage.rs): the same kind of Miner, never the potter
    if s.roster.iter().any(|m| m.name == "Runelord" && m.job == Job::Crafter) {
        let cands: Vec<String> = { let mut c: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Miner && !m.retired && m.name != "Runelord" && !swarm::toll::is_steward(&m.name) && !swarm::potter::is(&m.name) && !swarm::handover::pending(&m.name) && s.live.get(&m.name).is_some_and(|l| l.online)).map(|m| m.name.clone()).collect(); c.sort(); c };
        // (a trainer that never started and is held in a hand-over (a giver waiting for its receiver) is replaced: Ada Slate, 2026-12-01)
        let valid = |a: &str| s.roster.iter().any(|m| m.name == a && !m.retired && matches!(m.job, Job::Miner | Job::Altar)) && swarm::altar::site_of(a).is_none() && !swarm::potter::is(a)
            && (swarm::mage::started(a) || !swarm::handover::pending(a));
        let dealt = swarm::potter::deal(swarm::mage::wanted().is_some(), &swarm::mage::trainers(), &cands, &valid);
        if let Some(l) = swarm::mage::set_trainers(dealt) { s.event(l); }
    }
    // the Ranged trainer the Greenwardens' `train ranged` order opens (ranger.rs): one online east-side Woodcutter of the house (the wood pod's;
    // never the Bowyer, a crew member, a steward or an Unbanked oath-sworn), kept while the order stands and for the dwell after. It stays a
    // Woodcutter on disk: fleet::plan hands its thinking to ranger::plan
    {
        // (`valid` is `fit` without `online`: a trainer whose session is down a minute, a relog or a deploy, keeps its place)
        let fit_off = |m: &swarm::army::Member| m.job == Job::Woodcutter && !m.retired && swarm::fleet::house_of(&s, &m.name) == Some(swarm::ranger::HOUSE)
            && !m.site.as_deref().and_then(|n| swarm::fleet::sites().site(n)).is_some_and(|x| x.crew.is_some() || swarm::fleet::west_side(x.center[0]))
            && !swarm::toll::is_steward(&m.name) && !swarm::oath::member(&s, &m.name) && swarm::wood::bowyer(&s).as_deref() != Some(m.name.as_str());
        let fit = |m: &swarm::army::Member| fit_off(m) && s.live.get(&m.name).is_some_and(|l| l.online);
        let cands: Vec<String> = { let mut c: Vec<String> = s.roster.iter().filter(|m| fit(m) && !swarm::handover::pending(&m.name)).map(|m| m.name.clone()).collect(); c.sort(); c };
        // (a dealt trainer is kept even while a hand-over feeds it: `started` is in memory only, so a deploy mid hand-over re-dealt the trainer
        // to Eli Mason from Fen Weaver, 2026-12-02)
        let valid = |a: &str| s.roster.iter().any(|m| m.name == a && fit_off(m));
        // (no deal before the kube view has loaded: houses are unknown at a restart, and every trainer read as invalid and was dropped, 2026-12-02)
        if s.kube.is_some() {
            let dealt = swarm::potter::deal(swarm::ranger::wanted().is_some(), &swarm::ranger::trainers(), &cands, &valid);
            if let Some(l) = swarm::ranger::set_trainers(dealt) { s.event(l); }
        }
    }
    let altars = swarm::altar::assigned();
    let mut moved = vec![];
    for m in s.roster.iter_mut() {
        let want = altars.iter().any(|(a, _)| *a == m.name) || swarm::potter::is(&m.name) || swarm::mage::is(&m.name);
        if want && m.job != Job::Altar && swarm::altar::may_take(m.job, &m.name) { moved.push((m.name.clone(), m.job, m.retired)); m.job = Job::Altar; m.retired = false; }
        else if !want && m.job == Job::Altar { moved.push((m.name.clone(), m.job, false)); m.job = Job::Miner; }
    }
    for (n, from, back) in &moved {
        if *back { s.spawn_q.push(n.clone()); }
        let to = s.roster.iter().find(|m| m.name == *n).map(|m| m.job);
        s.event(format!("control: altars: {n} {from:?} → {to:?}{}", if *back { " (unretired)" } else { "" }));
    }
    if !moved.is_empty() { s.save_roster(); }
    // (an altar crafter named in "crafter2" stays an altar crafter: the altars key wins)
    if let Some(n) = v["crafter2"].as_str().filter(|n| !altars.iter().any(|(a, _)| a == n)) {
        if n != "Runelord" && s.roster.iter().any(|m| m.name == n && !m.job.is_fleet() && m.job != Job::Crafter && (m.job != Job::Crafter2 || m.retired)) {
            let n = n.to_string();
            let mut back = false;
            for m in s.roster.iter_mut() {
                if m.name == n { back = m.retired; m.retired = false; m.job = Job::Crafter2; }
                else if m.job == Job::Crafter2 { m.job = Job::Miner; }
            }
            if back { s.spawn_q.push(n.clone()); }
            s.save_roster();
            s.event(format!("control: crafter2 → {n}{}", if back { " (unretired)" } else { "" }));
        }
    }
    // "buyer": name → that account becomes the Buyer (supply.rs), like the mule; the previous Buyer goes back to mining
    if let Some(n) = v["buyer"].as_str() {
        if s.roster.iter().any(|m| m.name == n && (m.job != Job::Buyer || m.retired)) {
            let n = n.to_string();
            let mut back = false;
            for m in s.roster.iter_mut() {
                if m.name == n { back = m.retired; m.retired = false; m.job = Job::Buyer; }
                else if m.job == Job::Buyer { m.job = Job::Miner; }
            }
            if back { s.spawn_q.push(n.clone()); }
            s.save_roster();
            s.event(format!("control: buyer → {n}{}", if back { " (unretired)" } else { "" }));
        }
    }
    // the curriculum fleet (docs/CURRICULUM.md): "fleet": {"size": N}; grows one per poll
    let f = &v["fleet"];
    let fs = f["size"].as_u64().unwrap_or(0) as usize;
    if fs != s.fleet.size { s.event(format!("control: fleet size {fs}")); s.fleet.size = fs; }
    // "cooks": the fish desk's cooks (fleet.rs Job::Cook), drawn from the fishers with the best cooking
    // "cooks" is the floor, "cooks_max" the ceiling: the fish desk scales between them (fleet.rs scale_cooks)
    let fc = f["cooks"].as_u64().unwrap_or(6) as usize;
    let fm = f["cooks_max"].as_u64().unwrap_or(30) as usize;
    // "smiths": bronze smiths (fleet.rs Job::Smith), drafted from the Diggers
    let fsm = f["smiths"].as_u64().unwrap_or(4) as usize;
    if fsm != s.fleet.smiths { s.event(format!("control: fleet smiths {fsm}")); s.fleet.smiths = fsm; }
    // "carriers": generic couriers (courier.rs, docs/COURIER.md; user 2026-11-18: "3ish"), drafted from the best Thieves
    let fca = f["carriers"].as_u64().unwrap_or(3) as usize;
    if fca != s.fleet.carriers { s.event(format!("control: fleet carriers {fca}")); s.fleet.carriers = fca; }
    // "cutlers": the knife collector(s) on the Varrock spawn (fletching, user 2026-11-20)
    let fcu = f["cutlers"].as_u64().unwrap_or(1) as usize;
    if fcu != s.fleet.cutlers { s.event(format!("control: fleet cutlers {fcu}")); s.fleet.cutlers = fcu; }
    // "farming": true → the Woodcutters run the Falador farm run (task::farming; default off, docs/factions/features/farming.md)
    let ff = f["farming"].as_bool().unwrap_or(false);
    if swarm::fleet::FARMING_ON.swap(ff, std::sync::atomic::Ordering::Relaxed) != ff { s.event(format!("control: fleet farming → {}", if ff { "on" } else { "off" })); }
    // "crews": the toll wood tiers' crews by site ({"trees_maple": 6, ...}; a site's own `crew` when absent: wood.rs), and
    // "bows": the strung bows the Bowyer keeps banked ({"yew_longbow": 1, "magic_longbow": 1} when absent)
    let num = |k: &str| -> std::collections::HashMap<String, u64> { f[k].as_object().map(|o| o.iter().filter_map(|(k, v)| v.as_u64().map(|n| (k.clone(), n))).collect()).unwrap_or_default() };
    let crews: std::collections::HashMap<String, usize> = num("crews").into_iter().map(|(k, n)| (k, n as usize)).collect();
    if crews != s.fleet.crews { s.event(format!("control: fleet crews {crews:?}")); s.fleet.crews = crews; }
    let bows: std::collections::HashMap<String, u32> = num("bows").into_iter().map(|(k, n)| (k, n as u32)).collect();
    if bows != s.fleet.bows { s.event(format!("control: fleet bows {bows:?}")); s.fleet.bows = bows; }
    if (fc, fm) != (s.fleet.cooks, s.fleet.cooks_max) { s.event(format!("control: fleet cooks {fc}..{fm}")); s.fleet.cooks = fc; s.fleet.cooks_max = fm; }
    // "mode": "wood" (woodcutters and the Cutler only) | "nowood" (everything else) | absent (all): fleet.rs FleetMode
    let fmo = swarm::fleet::FleetMode::parse(f["mode"].as_str().unwrap_or("all"));
    if fmo != s.fleet.mode { s.event(format!("control: fleet mode {fmo:?}")); s.fleet.mode = fmo; }
    swarm::fleet::enlist(&mut s);
    swarm::fleet::repair_rc_jobs(&mut s);
    swarm::fleet::draft(&mut s);
    // the combat family (docs/COMBAT.md): enlist up to "duelists" accounts, one per poll
    // crafter 2's share of the surplus essence and its line's cap (crafter2.rs, status `split`)
    swarm::crafter2::set_control(v["crafter2_share"].as_f64().unwrap_or(0.5), v["crafter2_feeders_max"].as_u64().unwrap_or(15) as usize);
    swarm::crafter2::set_line_control(v["crafter2_line"].as_str());
    let duelists = v["duelists"].as_u64().unwrap_or(0) as usize;
    // the combat family farms (farm.rs; dueling and the guard pack were deleted 2026-11-21); "hide_runners" bank the hides
    // "flick": "off" → no fighter uses a combat prayer (the A/B baseline; duel::flick_frame); absent / anything else = on
    let fl = v["flick"].as_str() != Some("off");
    if swarm::duel::FLICK_ON.swap(fl, std::sync::atomic::Ordering::Relaxed) != fl { s.event(format!("control: flick → {}", if fl { "on" } else { "off" })); }
    // "flick_offense": "off" → Protect only, no attack / strength / defence prayers (their A/B); absent / anything else = on
    let fo = v["flick_offense"].as_str() != Some("off");
    if swarm::duel::FLICK_OFFENSE.swap(fo, std::sync::atomic::Ordering::Relaxed) != fo { s.event(format!("control: flick offense → {}", if fo { "on" } else { "off" })); }
    let hr = v["hide_runners"].as_u64().unwrap_or(2) as usize;
    if swarm::farm::RUNNERS.swap(hr, std::sync::atomic::Ordering::Relaxed) != hr { s.event(format!("control: hide runners → {hr}")); }
    // "combat_shifts": {"Fisher": N, "Digger": M} (or N: the Fishers) → the first N of each job take a daily 2 h combat shift at the
    // recruit pens (farm.rs; 0 / absent = off)
    let cs = swarm::farm::parse_shifts(&v["combat_shifts"]);
    if std::mem::replace(&mut *swarm::farm::SHIFT_PILOTS.lock(), cs.clone()) != cs { s.event(format!("control: combat shift pilots → {cs:?}")); }
    swarm::farm::shift_refresh(&s);
    swarm::farm::refresh(&s);
    // "steel_quests": N → up to N of the combat family do quests (quest/role.rs); 0 / absent = off
    let sq = v["steel_quests"].as_u64().unwrap_or(0) as usize;
    if swarm::quest::role::TARGET.swap(sq, std::sync::atomic::Ordering::Relaxed) != sq { s.event(format!("control: steel quests → {sq}")); }
    // "quest_hold": ["troll", …] → no Steel takes those quests (a Steel on one drops it); empty / absent = none
    let hold: std::collections::HashSet<String> = v["quest_hold"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    if std::mem::replace(&mut *swarm::quest::role::HOLD.lock(), hold.clone()) != hold { s.event(format!("control: quest hold → {hold:?}")); }
    swarm::quest::role::refresh(&s);
    for l in swarm::quest::role::events() { s.event(l); }
    for l in swarm::supply::events() { s.event(l); }
    // which rune the army crafts (site.rs, docs/BODY.md): "rune": "air" (default) | "body" (a site with routes)
    if swarm::site::set(v["rune"].as_str()) { s.event(format!("control: rune → {}", swarm::site::site().name)); }
    if s.roster.iter().filter(|m| m.job == Job::Duelist).count() < duelists.min(swarm::duel::DEFAULT_COUNT) {
        if let Some(n) = s.enlist_duelist() { s.event(format!("control: duelists → {duelists}; enlisting {n}")); }
    }
    // growing the army: enlist fresh accounts, one per poll (2 s) so first-login bcrypt doesn't pile up on the login server
    if s.roster.iter().filter(|m| m.job != Job::Crafter && m.job != Job::Duelist && m.job != Job::Mule && m.job != Job::Architect && m.job != Job::Buyer && m.job != Job::Crafter2 && m.job != Job::Altar && !m.job.is_fleet() && !m.retired).count() < runners {
        let n = s.enlist();
        s.event(format!("control: runners → {runners}; enlisting {n}"));
    }
    if paused != s.paused { s.event(format!("control: paused = {:?}", { let mut p: Vec<_> = paused.iter().cloned().collect(); p.sort(); p })); s.paused = paused; }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() -> Result<()> {
    let mut a = args()?;
    swarm::slayer::set_port(a.port);
    // sessions the keeper holds for us (the previous container handed them over on a deploy): resume them
    if let (Some(kp), None) = (swarm::keeper::path(), &a.resume) {
        match swarm::keeper::take(&kp) {
            Ok(got) if !got.is_empty() => {
                let path = ".tui/rcarmy-resume.json";
                let snaps: Vec<serde_json::Value> = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                let fds: std::collections::HashMap<String, i32> = got.into_iter().map(|(n, f)| { use std::os::fd::IntoRawFd; (n, f.into_raw_fd()) }).collect();
                let snaps: Vec<serde_json::Value> = snaps.into_iter().filter_map(|mut s| {
                    let fd = *fds.get(s["name"].as_str()?)?; s["fd"] = fd.into(); Some(s)
                }).collect();
                eprintln!("[rcarmy] keeper: took {} sockets, {} with a snapshot to resume", fds.len(), snaps.len());
                std::fs::write(path, serde_json::to_vec(&snaps)?)?;
                a.resume = Some(path.into());
            }
            Ok(_) => eprintln!("[rcarmy] keeper: holding nothing; fresh logins"),
            Err(e) => eprintln!("[rcarmy] keeper: not reachable ({e:#}); fresh logins"),
        }
    }
    // the RC routes plus the fleet's (bots/data/fleet-routes.json, `scripts/gen-routes.sh fleet`; names start with f_)
    let fleet_routes = a.routes.replace("routes.json", "fleet-routes.json");
    let mut rt = routes::load(&a.routes)?; rt.extend(routes::load(&fleet_routes)?);
    let mut ap = routes::load_approach(&a.routes)?; ap.extend(routes::load_approach(&fleet_routes)?);
    let routes = Arc::new(rt);
    let appr: Appr = Arc::new(ap);
    swarm::fleet::load_sites(&a.routes.replace("routes.json", "fleet-sites.json"))?;
    let _ = army::ALTAR_QUEUE.set(routes::load_altar_queue(&a.routes, "_altar_queue"));
    let _ = army::ALTAR_QUEUE_BODY.set(routes::load_altar_queue(&a.routes, "_altar_queue_body"));
    let spots = swarm::recovery::load(&a.routes);
    eprintln!("recovery: {} random-event teleport spots", spots.len());
    let _ = swarm::recovery::SPOTS.set(spots);
    let ep = Endpoint::new(&a.host, a.port, a.web_port, &a.key).await?;
    if a.check { eprintln!("[rcarmy] preflight ok: {} routes, {} approach tiles", routes.len(), appr.len()); return Ok(()); }
    let mut roster = load_roster(&a.roster, a.runners);
    // the roster file stores the Buyer as "Miner" (supply.rs, for older binaries): restore it from the control file before
    // any session plans. Planned as a Miner for the first poll after a reload, Flint dropped the mithril scimitar it was
    // delivering (the miner plan drops everything but pickaxe/talisman/essence/runes/coins, 2026-11-18).
    if let Some(b) = std::fs::read_to_string(&a.control).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["buyer"].as_str().map(String::from)) {
        for m in roster.iter_mut() { if m.name == b && !m.retired { m.job = Job::Buyer; } }
    }
    let sh = Arc::new(Mutex::new(Shared { roster: roster.clone(), roster_path: a.roster.clone(), started: army::epoch(), ..Default::default() }));
    sh.lock().save_roster();
    { let mut s = sh.lock(); s.samples_path = ".tui/rcarmy-xp.log".into(); s.load_samples();
      s.main.muled = std::fs::read_to_string(".tui/rcarmy-muled.txt").ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0); s.load_ess_flow(); s.load_mining();
      army::plan_renames(&mut s); }
    swarm::metrics::init(&a.status);
    swarm::login_watch::spawn();
    if a.kube && !KUBE_ON.swap(true, std::sync::atomic::Ordering::SeqCst) { swarm::kube_bots::spawn(sh.clone(), a.groups.clone(), swarm::kube_bots::owner(), ".tui/triage.json".into()); }
    read_control(&a.control, &sh, a.runners);
    sh.lock().event(format!("army up: {} members ({} runners), {} routes, {} approach tiles, sha {}{}", roster.len(), a.runners, routes.len(), appr.len(), swarm::locks::SHA, if a.kube { format!(", kube groups {:?}", a.groups) } else { String::new() }));

    // status writer + control poller + periodic summary line
    {
        swarm::locks::watch(sh.clone());
        // the status over HTTP (GET /status on :9300, Services swarm-status / swarm-rc-status): the spectate feed in
        // swarm-0 merges every army pod's status, so the RC pod's crafter stats reach the dashboard too
        {
            let path = a.status.clone();
            tokio::spawn(async move {
                let Ok(l) = tokio::net::TcpListener::bind("0.0.0.0:9300").await else { eprintln!("[rcarmy] status server: port 9300 busy"); return };
                loop {
                    let Ok((mut c, _)) = l.accept().await else { continue };
                    let path = path.clone();
                    tokio::spawn(async move {
                        use tokio::io::AsyncWriteExt;
                        let mut buf = [0u8; 1024];
                        let _ = tokio::time::timeout(Duration::from_secs(2), c.read(&mut buf)).await;
                        let body = tokio::task::spawn_blocking(move || std::fs::read(&path)).await.ok().and_then(|r| r.ok()).unwrap_or_else(|| b"{}".to_vec());
                        let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                        let _ = c.write_all(head.as_bytes()).await;
                        let _ = c.write_all(&body).await;
                    });
                }
            });
        }
        // control food_auto's peers: their split.food_want, every 30 s (the giver's pod learns who to feed; handover.rs)
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                let peers = swarm::handover::peers();
                if peers.is_empty() { continue; }
                let mut names: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
                let mut ok = false;
                for p in &peers {
                    if let Some(v) = peer_status(p).await { ok = true;
                        for want in swarm::handover::WANTS {
                            let l = names.entry(want).or_default();
                            for n in v["split"][format!("{want}_want")].as_array().into_iter().flatten().filter_map(|n| n.as_str()) { if !l.iter().any(|x| x == n) { l.push(n.to_string()); } }
                        } }
                }
                if ok { for (want, l) in names { swarm::handover::want_remote(want, l); } }
            }
        });
        let sh = sh.clone();
        let (status, control, runners) = (a.status.clone(), a.control.clone(), a.runners);
        tokio::spawn(async move {
            let mut n = 0u64;
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                n += 1;
                if n % 2 == 0 { read_control(&control, &sh, runners); }
                // where miners take their notes (0 = no couriers: the site bank; 1/2 = Varrock, to the courier). Set here,
                // every second, not in the crafter's loop: with the crafter offline (he logs in last: 12 min after the
                // split) the default 0 sent ~60 miners to Edgeville with their notes (2026-11-19)
                { let s = sh.lock(); let mode = if s.job_count(Job::Courier) == 0 { 0 } else if s.var_owner.is_some() { 2 } else { 1 };
                  army::COURIER_MODE.store(mode, std::sync::atomic::Ordering::Relaxed); }
                { let s = sh.lock(); swarm::handover::want_local("food", swarm::crafter2::food_want(&s)); swarm::handover::want_local("fare", swarm::crafter2::fare_want(&s)); }
                let j = sh.lock().status_json();
                let tmp = format!("{status}.tmp");
                if std::fs::write(&tmp, serde_json::to_vec_pretty(&j).unwrap()).is_ok() { let _ = std::fs::rename(&tmp, &status); }
                swarm::locks::beat();
                if n % swarm::metrics::SNAP_EVERY == 0 { swarm::metrics::snapshot(swarm::army::epoch(), &j); }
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
            // in the swarm pod with a keeper: a container restart (a deploy) hands the sessions to the keeper; only a
            // pod deletion (or no keeper, or no answer) logs everyone out (keeper.rs, docs/BOTS.md)
            let handover = match swarm::keeper::path() {
                Some(_) => swarm::kube_bots::pod_deleting().await == Some(false),
                None => false,
            };
            let mut s = sh.lock();
            if handover && !s.reload {
                HANDOVER.store(true, std::sync::atomic::Ordering::SeqCst);
                s.reload = true; s.event("signal: container restart (deploy): handing the sessions to the keeper".into());
            } else { s.shutdown = true; s.event("signal: shutdown; logging everyone out".into()); }
        });
    }
    // staggered logins (fresh registrations bcrypt synchronously on the login server)
    let mut handles = vec![];
    // resumed sessions (hot reload): same sockets, same cipher state, same world model
    let mut resumed = std::collections::HashSet::new();
    if let Some(p) = &a.resume {
        let snaps: Vec<serde_json::Value> = std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let _ = std::fs::remove_file(p);
        for sn in snaps {
            let (Some(name), Some(fd)) = (sn["name"].as_str().map(String::from), sn["fd"].as_i64()) else { continue };
            let std_stream = { use std::os::fd::FromRawFd; unsafe { std::net::TcpStream::from_raw_fd(fd as i32) } };
            if std_stream.set_nonblocking(true).is_err() { continue; }
            let Ok(stream) = tokio::net::TcpStream::from_std(std_stream) else { continue };
            let (enc, dec, w) = (serde_json::from_value::<rs_proto::isaac::IsaacState>(sn["enc"].clone()),
                serde_json::from_value::<rs_proto::frame::FrameState>(sn["dec"].clone()), serde_json::from_value::<World>(sn["world"].clone()));
            // say why: a silent `continue` here dropped all 487 sessions with only "resumed 0" to show for it (2026-11-18)
            let (Ok(enc), Ok(dec), Ok(w)) = (enc.map_err(|e| eprintln!("[rcarmy] {name}: resume enc: {e}")), dec.map_err(|e| eprintln!("[rcarmy] {name}: resume dec: {e}")),
                w.map_err(|e| eprintln!("[rcarmy] {name}: resume world: {e}"))) else { continue };
            let ss = Session { stream, frames: rs_proto::frame::FrameDecoder::from_state(&dec), out: net::Out::new(rs_proto::isaac::Isaac::from_state(&enc)) };
            resumed.insert(name.clone());
            handles.push(spawn_bot((name, ep.clone(), sh.clone(), routes.clone(), appr.clone(), Some((ss, w)))));
        }
        sh.lock().event(format!("hot reload: resumed {} sessions on their existing connections", resumed.len()));
    }
    // with kube: no fresh login before the first Bot list (another group's pod may own an account in the roster file).
    // After the resume: resumed sessions are ours by definition and must not wait (the server's no-response logout)
    if KUBE_ON.load(std::sync::atomic::Ordering::SeqCst) {
        let t = Instant::now();
        while sh.lock().kube.is_none() && t.elapsed() < Duration::from_secs(90) { tokio::time::sleep(Duration::from_millis(500)).await; }
        if sh.lock().kube.is_none() { anyhow::bail!("kube: no Bot list in 90 s; refusing to log in without knowing which accounts are ours"); }
        read_control(&a.control, &sh, a.runners);
    }
    for m in roster.iter().filter(|m| !m.retired && !resumed.contains(&m.name)) {
        if sh.lock().shutdown { break; }
        handles.push(spawn_bot((m.name.clone(), ep.clone(), sh.clone(), routes.clone(), appr.clone(), None)));
        // a paused account (another group's: every pod's roster file lists them all) never logs in: no stagger. The new
        // wood pod's 105 woodcutters waited behind 385 foreign accounts at 1.5 s each, ~13 min (2026-11-20)
        let paused = { let s = sh.lock(); s.paused.contains(&m.name) || s.parked.contains(&m.name) };
        if !paused { tokio::time::sleep(Duration::from_millis(1500)).await; }
        reload_gate(&sh, &a).await;
        if sh.lock().reload { break; }
    }
    // replacements for recycled members
    loop {
        reload_gate(&sh, &a).await;
        // at most 2 new logins per 2 s (an imported fleet is hundreds at once; bcrypt runs on every login)
        let (fresh, shutdown, reload) = { let mut s = sh.lock(); let k = s.spawn_q.len().min(2); (s.spawn_q.drain(..k).collect::<Vec<_>>(), s.shutdown, s.reload) };
        if shutdown { break; }
        if reload { return hot_reload(&sh, &a).await; }
        for n in fresh { handles.push(spawn_bot((n, ep.clone(), sh.clone(), routes.clone(), appr.clone(), None))); }
        army::rename_step(&sh).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    for h in handles { let _ = h.await; }
    Ok(())
}

/// GET /status from a peer rcarmy ("host:port", its :9300 status server); None on any failure (3 s budget)
async fn peer_status(peer: &str) -> Option<serde_json::Value> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let fut = async {
        let mut c = tokio::net::TcpStream::connect(peer).await.ok()?;
        c.write_all(b"GET /status HTTP/1.0\r\n\r\n").await.ok()?;
        let mut buf = vec![];
        c.read_to_end(&mut buf).await.ok()?;
        let at = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
        serde_json::from_slice(&buf[at + 4..]).ok()
    };
    tokio::time::timeout(Duration::from_secs(3), fut).await.ok().flatten()
}
