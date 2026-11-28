//! Architect desk test (docs/factions/WORKS.md "Delivery"). TEST WORLD ONLY: it uses staff cheats (a `tw-<feature>` world,
//! cheats on). Two accounts: the Architect (the real `architect::tick`: desk, ANY load, ledger, banking) and a giver
//! (the real `deliver::tick`: fetch from the bank, walk to the stand, PM the Work, trade, return). Cases:
//!  1. 5,000 steel bars as notes, from the giver's bank       2. a mixed trade: yew logs + big bones + swordfish, noted
//!  3. 700 law runes (stackable, offer-X)                     4. a gift: 123 coins (obj995, on no toll list)
//!  5. a fleet-job giver (a Fisher in the roster, driven by the real `fleet::think`, audit F1) with a full pack: it banks its
//!     non-essentials before the withdraw (deliver::make_room), then gives the 300 law runes case 3 left in its bank
//!   RSARMY_TALLY=/path/ledger.jsonl cargo run --release --bin architecttest -- --port 53624 --web-port 18918
use anyhow::{Context, Result};
use std::sync::Arc;
use parking_lot::Mutex;
use std::time::{Duration, Instant};
use swarm::army::Shared;
use swarm::desk::DeskCtl;
use swarm::exec::{Action, BankOp, Exec};
use swarm::net::{self, Endpoint, Session};
use swarm::world::World;
use tokio::io::AsyncReadExt;

struct Bot { name: String, ss: Session, w: World, rbuf: Vec<u8>, exec: Exec }
impl Bot {
    async fn login(ep: &Endpoint, name: &str, rt: &Arc<std::collections::HashMap<String, swarm::routes::Route>>, ap: &Arc<std::collections::HashMap<(u16, i32, i32), (i32, i32)>>) -> Result<Bot> {
        let (stream, enc, dec) = net::connect(ep, name, "rsarmy-rc").await?;
        Ok(Bot { name: name.into(), ss: Session::new(stream, enc, dec), w: World::default(), rbuf: vec![0u8; 32768], exec: Exec::new(rt.clone(), ap.clone()) })
    }
    async fn pump(&mut self, ms: u64) -> Result<()> {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(ms);
        loop {
            match tokio::time::timeout_at(deadline, self.ss.stream.read(&mut self.rbuf)).await {
                Err(_) => return Ok(()),
                Ok(r) => { let n = r?; anyhow::ensure!(n > 0, "{}: server closed the connection", self.name); self.ss.frames.push(&self.rbuf[..n]); while let Some(f) = self.ss.frames.next()? { self.w.on_frame(f.opcode, &f.body); } }
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 53624u16, 18918u16);
    let mut key = format!("{root}/keys/login-rsa.json");
    let (mut giver_name, mut only) = ("ArchGiver1".to_string(), 0usize);
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() { "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?, "--key" => key = v()?, "--giver" => giver_name = v()?, "--case" => only = v()?.parse()?, _ => anyhow::bail!("unknown arg {k}") }
    }
    anyhow::ensure!(port != 43594, "refusing to run against the cluster's world port (43594): architecttest uses cheats");
    swarm::webwalk::service::Service::get().context("no webwalk data (scripts/gen-webwalk.sh)")?;
    let rt = Arc::new({ let mut r = swarm::routes::load(&format!("{root}/data/routes.json"))?; r.extend(swarm::routes::load(&format!("{root}/data/fleet-routes.json"))?); r });
    let ap = Arc::new(swarm::routes::load_approach(&format!("{root}/data/routes.json"))?);
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    swarm::fleet::load_sites(&format!("{root}/data/fleet-sites.json"))?;
    let sh = Arc::new(Mutex::new(Shared::default()));
    let mut a = Bot::login(&ep, swarm::architect::ACCOUNT, &rt, &ap).await?;
    let mut g = Bot::login(&ep, &giver_name, &rt, &ap).await?;
    a.pump(2500).await?; g.pump(100).await?;
    // setup: past the tutorial, to Edgeville (the Architect on its stand, the giver by the bank), cheat items as notes
    let (sx, sz) = swarm::architect::STAND;
    let tele = |x: i32, z: i32| format!("tele 0,{},{},{},{}", x >> 6, z >> 6, x & 63, z & 63);
    let acheats = ["setvar tutorial 1000".to_string(), tele(sx, sz)];
    let gcheats = ["setvar tutorial 1000".to_string(), tele(3093, 3490), "give cert_steel_bar 5000".into(), "give cert_yew_logs 300".into(), "give cert_big_bones 40".into(), "give cert_swordfish 12".into(), "give lawrune 1000".into(), "give coins 123".into()];
    for i in 0..2 {
        a.ss.out.cheat(&acheats[i]); g.ss.out.cheat(&gcheats[i]);
        a.ss.flush().await?; g.ss.flush().await?; a.pump(700).await?; g.pump(50).await?;
    }
    // a fresh account ignores `give` until it relogs past the tutorial (teleothertest does the same)
    g.ss.out.logout(); g.ss.flush().await?; tokio::time::sleep(Duration::from_secs(3)).await;
    let mut g = Bot::login(&ep, &giver_name, &rt, &ap).await?;
    g.pump(2500).await?; a.pump(50).await?;
    g.ss.out.cheat(&gcheats[1]); g.ss.flush().await?; g.pump(1500).await?;
    for c in gcheats.iter().skip(2) { g.ss.out.cheat(c); g.ss.flush().await?; g.pump(700).await?; a.pump(10).await?; }
    a.pump(2000).await?; g.pump(100).await?;
    println!("giver msgs {:?}", g.w.recent.iter().rev().take(6).collect::<Vec<_>>());
    println!("Architect at {:?}, giver at {:?}, giver holds {} steel notes, {} law runes", a.w.pos(), g.w.pos(), g.w.inv.count(2354), g.w.inv.count(563));
    // the giver banks its steel notes (so case 1 really fetches from the bank)
    g.exec.set(vec![Action::BankOps { booth: swarm::architect::BOOTH, ops: vec![BankOp::DepositAll(2354)], timeout: 60 }]);
    let t0 = Instant::now();
    while g.exec.busy() { anyhow::ensure!(t0.elapsed() < Duration::from_secs(60), "the giver's deposit timed out"); let _ = g.exec.tick(&g.w, &mut g.ss.out); g.ss.flush().await?; g.pump(200).await?; a.pump(10).await?; }
    println!("giver banked its steel: bank holds {} steel_bar, pack {} notes", g.w.bank.count(2353), g.w.inv.count(2354));
    let cases: Vec<(&str, Vec<(&str, u32)>, Option<&str>)> = vec![
        ("1 noted stack from the bank", vec![("steel_bar", 5000)], Some("slayer")),
        ("2 mixed trade", vec![("yew_logs", 300), ("big_bones", 40), ("swordfish", 12)], Some("farming")),
        ("3 runes", vec![("lawrune", 700)], None),
        ("4 gift (coins)", vec![("obj995", 123)], None),
        ("5 fleet Fisher giver, full pack", vec![("lawrune", 300)], Some("slayer")),
    ];
    let (mut fsess, mut fev) = (swarm::fleet::Sess::default(), swarm::events::EventCtl::default());
    let mut actx = DeskCtl::default();
    let tally = std::env::var("RSARMY_TALLY").unwrap_or_else(|_| ".tui/architect-tally.jsonl".into());
    let mut failed = 0;
    for (i, (label, items, work)) in cases.into_iter().enumerate() {
        if only != 0 && only != i + 1 { continue; }
        // case 5: the giver joins the roster as a fleet Fisher and fills its pack with logs
        let fleet = i + 1 == 5;
        if fleet {
            sh.lock().roster.push(swarm::army::Member { name: giver_name.clone(), job: swarm::army::Job::Fisher, stage: swarm::army::stage::DONE, retired: false, site: Some("fish_guild".into()), anvil: None });
            for _ in 0..3 { g.ss.out.cheat("give logs 28"); g.ss.flush().await?; g.pump(700).await?; a.pump(10).await?; }
            println!("fleet giver: pack {} used, {} free, bank law {}", g.w.inv.used(), g.w.free_slots(), g.w.bank.count(563));
        }
        let lines0 = std::fs::read_to_string(&tally).map(|t| t.lines().count()).unwrap_or(0);
        let tag = format!("t{}", std::process::id());
        swarm::deliver::request(swarm::deliver::Delivery { from: giver_name.clone(), items: items.iter().map(|(i, n)| (i.to_string(), *n)).collect(), work: work.map(str::to_string), tag });
        let t = Instant::now();
        let mut idle_since: Option<Instant> = None;
        loop {
            anyhow::ensure!(t.elapsed() < Duration::from_secs(240), "case {label}: timed out; giver at {:?}, architect at {:?}", g.w.pos(), a.w.pos());
            // the Architect and the giver each think once per round (one tick ≈ 600 ms of reads)
            for b in [&mut a, &mut g] { b.pump(if b.name == giver_name { 250 } else { 50 }).await?; }
            let (an, gn) = (a.name.clone(), g.name.clone());
            swarm::architect::tick(&an, &a.w, &mut a.ss.out, &mut a.exec, &sh, &mut actx);
            let _ = a.exec.tick(&a.w, &mut a.ss.out);
            let working = if fleet {
                // the whole fleet think (it runs deliver and exec itself); a relog request ends the case
                if let Some(end) = swarm::fleet::think(&gn, &mut g.w, &mut g.ss.out, &mut g.exec, &sh, &mut fsess, &mut fev) { anyhow::bail!("case {label}: fleet think ended the session: {end}"); }
                swarm::deliver::busy(&gn)
            } else {
                let working = swarm::deliver::tick(&gn, &g.w, &mut g.ss.out, &mut g.exec, &sh, true);
                let _ = g.exec.tick(&g.w, &mut g.ss.out);
                working
            };
            a.w.messages.clear(); g.w.messages.clear();
            a.ss.flush().await?; g.ss.flush().await?;
            let done = !working && !swarm::deliver::busy(&gn);
            let lines = std::fs::read_to_string(&tally).map(|t| t.lines().count()).unwrap_or(0);
            if done && lines > lines0 && !a.exec.busy() && a.w.inv.used() == 0 && a.w.bank_seen { break; }
            // (the fleet giver goes back to its job once done: the Architect banking ends the case)
            if fleet && done && lines > lines0 { break; }
            if done { idle_since.get_or_insert(Instant::now()); if idle_since.unwrap().elapsed() > Duration::from_secs(60) { println!("FAIL case {label}: delivery ended with no ledger line"); failed += 1; break; } }
        }
        let rec: Vec<String> = std::fs::read_to_string(&tally).unwrap_or_default().lines().skip(lines0).map(str::to_string).collect();
        println!("CASE {label}: ledger {rec:?}");
        println!("  Architect bank now: steel {} yew {} bones {} swordfish {} law {} coins {}", a.w.bank.count(2353), a.w.bank.count(1515), a.w.bank.count(532), a.w.bank.count(373), a.w.bank.count(563), a.w.bank.count(995));
        if rec.len() != 1 { println!("FAIL case {label}: expected exactly one ledger line, got {}", rec.len()); failed += 1; }
    }
    let ev: Vec<String> = sh.lock().events.iter().filter(|e| e.contains("RATE") || e.contains("TALLY")).cloned().collect();
    for e in ev { println!("{e}"); }
    a.ss.out.logout(); g.ss.out.logout(); a.ss.flush().await?; g.ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    anyhow::ensure!(failed == 0, "{failed} case(s) failed");
    Ok(())
}
