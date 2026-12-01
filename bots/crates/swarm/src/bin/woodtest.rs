//! The Bowyer's test (W2 wood & bows, swarm wood.rs). TEST WORLD ONLY: it uses staff cheats (a `tw-<feature>` world, cheats
//! on). One account runs the real `wood::bowyer_step` over the executor, thinking whenever the executor is idle:
//!  1. wool: Crafting 1, coins, no shears, at Lumbridge: it buys shears, walks to the sheep and shears one (then the test
//!     fills the pack with wool): it spins at the castle wheel and drops the balls.
//!  2. bows: Crafting 10, Fletching 85, a knife, one yew log and one magic log, its bank opened at Falador west: it picks two
//!     Taverley flax, spins them on the Falador wheel, fletches and strings a yew and a magic longbow and banks each.
//!   cargo run --release --bin woodtest -- --port 53634 --web-port 18928 [--user WoodTest1] [--case 1|2]
use anyhow::{Context, Result};
use std::sync::Arc;
use std::time::{Duration, Instant};
use swarm::exec::{Action, BankOp, Exec};
use swarm::net::{self, Endpoint, Session};
use swarm::wood;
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
    async fn cheats(&mut self, cs: &[String]) -> Result<()> {
        for c in cs { self.ss.out.cheat(c); self.ss.flush().await?; self.pump(700).await?; }
        Ok(())
    }
    /// run until the executor is idle (one action list)
    async fn run(&mut self, v: Vec<Action>, secs: u64) -> Result<()> {
        self.exec.set(v);
        let t = Instant::now();
        while self.exec.busy() { anyhow::ensure!(t.elapsed() < Duration::from_secs(secs), "timed out"); let _ = self.exec.tick(&self.w, &mut self.ss.out); self.w.messages.clear(); self.ss.flush().await?; self.pump(200).await?; }
        Ok(())
    }
}

fn tele(x: i32, z: i32) -> String { format!("tele 0,{},{},{},{}", x >> 6, z >> 6, x & 63, z & 63) }

/// think with the real bowyer_step until `done` (or it has nothing to do), printing each new state
async fn drive(b: &mut Bot, rt: &swarm::fleet::Routes, secs: u64, done: impl Fn(&World) -> bool) -> Result<bool> {
    let (t, mut last) = (Instant::now(), String::new());
    loop {
        anyhow::ensure!(t.elapsed() < Duration::from_secs(secs), "timed out at {:?} ({last}); pack {:?}", b.w.pos(), b.w.inv.slots.iter().flatten().collect::<Vec<_>>());
        b.pump(250).await?;
        if done(&b.w) { return Ok(true); }
        if !b.exec.busy() {
            match wood::bowyer_step(&b.w, rt, (1, 1)) {
                None => return Ok(false),
                Some((s, None)) => { println!("[{:>4}s] {s}: needs a magic log cut (not in this test)", t.elapsed().as_secs()); return Ok(false); }
                Some((s, Some(v))) => {
                    let head = format!("{s}: {:?}", v.first().map(|a| format!("{a:?}").chars().take(90).collect::<String>()));
                    if head != last { println!("[{:>4}s] {head}  at {:?}", t.elapsed().as_secs(), b.w.pos()); last = head; }
                    b.exec.set(v);
                }
            }
        }
        let _ = b.exec.tick(&b.w, &mut b.ss.out);
        b.w.messages.clear();
        b.ss.flush().await?;
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 53634u16, 18928u16);
    let (mut key, mut user, mut only) = (format!("{root}/keys/login-rsa.json"), "WoodTest1".to_string(), 0usize);
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() { "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?, "--key" => key = v()?, "--user" => user = v()?, "--case" => only = v()?.parse()?, _ => anyhow::bail!("unknown arg {k}") }
    }
    anyhow::ensure!(port != 43594, "refusing to run against the cluster's world port (43594): woodtest uses cheats");
    swarm::webwalk::service::Service::get().context("no webwalk data (scripts/gen-webwalk.sh)")?;
    let rt = Arc::new({ let mut r = swarm::routes::load(&format!("{root}/data/routes.json"))?; r.extend(swarm::routes::load(&format!("{root}/data/fleet-routes.json"))?); r });
    let ap = Arc::new(swarm::routes::load_approach(&format!("{root}/data/routes.json"))?);
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    swarm::fleet::load_sites(&format!("{root}/data/fleet-sites.json"))?;
    // past the tutorial, then a relog (a fresh account ignores `give` until then)
    let mut b = Bot::login(&ep, &user, &rt, &ap).await?;
    b.pump(2500).await?;
    b.cheats(&["setvar tutorial 1000".into(), tele(3222, 3218)]).await?;
    b.ss.out.logout(); b.ss.flush().await?; tokio::time::sleep(Duration::from_secs(3)).await;
    let mut b = Bot::login(&ep, &user, &rt, &ap).await?;
    b.pump(2500).await?;
    let mut failed = 0;
    // the pack and bank emptied (a rerun on the same account starts clean), the bank seen
    let (bx, bz) = (2946, 3368);
    b.cheats(&[tele(bx, bz)]).await?;
    b.pump(1500).await?;
    let booth = swarm::chatmarket::bank_booth(0);
    let all: Vec<BankOp> = { let mut v: Vec<u16> = b.w.inv.slots.iter().flatten().map(|(o, _)| *o).collect(); v.sort(); v.dedup(); v.into_iter().map(BankOp::DepositAll).collect() };
    b.run(vec![Action::BankOps { booth, ops: all, timeout: 60 }], 90).await?;
    println!("bank seen {} ({} kinds), pack {} used", b.w.bank_seen, b.w.bank.slots.iter().flatten().count(), b.w.inv.used());
    if only == 0 || only == 1 {
        b.cheats(&["setstat crafting 1".into(), "setstat fletching 85".into(), "give coins 200".into(), "give knife".into(), tele(3212, 3246)]).await?;
        let got = drive(&mut b, &rt, 300, |w| w.inv.count(1737) >= 1).await?;
        println!("CASE 1a shears + one shear: {} (shears {}, wool {})", if got { "ok" } else { "FAIL" }, b.w.inv.count(1735), b.w.inv.count(1737));
        if !got { failed += 1; }
        let fill = format!("give wool {}", b.w.free_slots());
        b.cheats(&[fill]).await?;
        let spun = drive(&mut b, &rt, 300, |w| w.inv.count(1759) > 0).await?;
        let xp = b.w.stats.get(&wood::STAT_CRAFTING).copied();
        println!("CASE 1b spin the wool: {} (balls {}, wool {}, crafting {xp:?})", if spun { "ok" } else { "FAIL" }, b.w.inv.count(1759), b.w.inv.count(1737));
        if !spun { failed += 1; }
        let dropped = drive(&mut b, &rt, 120, |w| w.inv.count(1759) == 0 && w.inv.count(1737) == 0).await?;
        println!("CASE 1c the balls dropped: {}", if dropped { "ok" } else { "FAIL" });
        if !dropped { failed += 1; }
    }
    if only == 0 || only == 2 {
        b.cheats(&[tele(bx, bz)]).await?;
        b.run(vec![Action::BankOps { booth, ops: { let mut v: Vec<u16> = b.w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != 946 && *o != 995).collect(); v.sort(); v.dedup(); v.into_iter().map(BankOp::DepositAll).collect() }, timeout: 60 }], 90).await?;
        let mut cs: Vec<String> = vec!["setstat crafting 10".into(), "setstat fletching 85".into(), "give yew_logs".into(), "give magic_logs".into()];
        if !b.w.has(946) { cs.push("give knife".into()); }
        b.cheats(&cs).await?;
        let done = drive(&mut b, &rt, 900, |w| w.bank_seen && w.bank.count(wood::YEW_LONGBOW) >= 1 && w.bank.count(wood::MAGIC_LONGBOW) >= 1).await?;
        println!("CASE 2 flax -> 2 bowstrings -> yew + magic longbow banked: {} (bank yew_longbow {}, magic_longbow {}; pack {:?})", if done { "ok" } else { "FAIL" },
            b.w.bank.count(wood::YEW_LONGBOW), b.w.bank.count(wood::MAGIC_LONGBOW), b.w.inv.slots.iter().flatten().collect::<Vec<_>>());
        if !done { failed += 1; }
        // the target met: nothing more for the Bowyer
        let idle = wood::bowyer_step(&b.w, &rt, (1, 1)).is_none();
        println!("CASE 2b both bows banked, the Bowyer goes back to its crew: {}", if idle { "ok" } else { "FAIL" });
        if !idle { failed += 1; }
    }
    b.ss.out.logout(); b.ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    anyhow::ensure!(failed == 0, "{failed} case(s) failed");
    println!("all cases passed");
    Ok(())
}
