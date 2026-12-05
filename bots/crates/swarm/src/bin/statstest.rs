//! Stats 18/19 shell test (branch stats-18-19: Slayer in slot 18, Farming in slot 19). TEST WORLD ONLY (cheats).
//! Gives a fresh account xp in both stats by cheat, checks the UPDATE_STAT packets and the level-up messages, logs
//! out and back in, and checks that the save brought both back and that combat level did not move.
//!   scripts/testworld.sh forward slayer &   cargo run --release --bin statstest -- --port 53644 --web-port 18938 [--name N] [--hold SECS]
use anyhow::{Context, Result};
use std::time::Duration;
use swarm::net::{self, Endpoint, Session};
use swarm::world::World;
use tokio::io::AsyncReadExt;

struct Bot { ss: Session, w: World, rbuf: Vec<u8> }
impl Bot {
    async fn login(ep: &Endpoint, name: &str) -> Result<Bot> {
        let (stream, enc, dec) = net::connect(ep, name, "rsarmy-rc").await?;
        Ok(Bot { ss: Session::new(stream, enc, dec), w: World::default(), rbuf: vec![0u8; 32768] })
    }
    async fn pump(&mut self, ms: u64) -> Result<()> {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(ms);
        loop {
            match tokio::time::timeout_at(deadline, self.ss.stream.read(&mut self.rbuf)).await {
                Err(_) => return Ok(()),
                Ok(r) => {
                    let n = r?; anyhow::ensure!(n > 0, "server closed the connection");
                    self.ss.frames.push(&self.rbuf[..n]);
                    while let Some(f) = self.ss.frames.next()? { self.w.on_frame(f.opcode, &f.body); }
                }
            }
        }
    }
    fn total(&self) -> u32 { (0u8..21).map(|s| self.w.base_level(s) as u32).sum() }
}

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 53644u16, 18938u16);
    let mut key = format!("{root}/keys/login-rsa.json");
    let mut name = format!("st{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs() % 100_000_000);
    let mut hold = 0u64;
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?,
            "--key" => key = v()?, "--name" => name = v()?, "--hold" => hold = v()?.parse()?, _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "refusing to run against the cluster's world port (43594): statstest uses cheats");
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    let mut b = Bot::login(&ep, &name).await?;
    b.pump(2500).await?;
    let n = b.w.stats.len();
    println!("{name}: login sent {n} stats; slot 18 {:?}, slot 19 {:?}; total (21 slots) {}; combat {}", b.w.stats.get(&18), b.w.stats.get(&19), b.total(), b.w.combat_level());
    anyhow::ensure!(n == 21, "FAIL: expected 21 UPDATE_STAT packets at login, got {n}");
    let (t0, cb0) = (b.total(), b.w.combat_level());
    for c in ["setvar tutorial 1000", "tele 0,50,50,22,18"] { b.ss.out.cheat(c); b.ss.flush().await?; b.pump(700).await?; } // off the tutorial island: Lumbridge
    for (c, want) in [("advancestat slayer 30", "slayer"), ("advancestat farming 20", "farming")] {
        b.ss.out.cheat(c); b.ss.flush().await?; b.pump(1500).await?;
        let texts = b.w.chat.map(|c| (b.w.texts.get(&(c + 1)).cloned(), b.w.texts.get(&(c + 2)).cloned()));
        println!("::{c}: level-up dialogue: chat interface {:?}, texts {texts:?}", b.w.chat);
        anyhow::ensure!(texts.as_ref().and_then(|t| t.0.clone()).is_some_and(|t| t.contains(&format!("advanced a {want} level"))), "FAIL: no {want} level-up dialogue");
        b.ss.out.resume(); b.ss.flush().await?; b.pump(1200).await?;
    }
    let (s, f) = (*b.w.stats.get(&18).context("no slot 18")?, *b.w.stats.get(&19).context("no slot 19")?);
    println!("after ::advancestat slayer 30 / farming 20: slot 18 (xp,lvl) {s:?}, slot 19 {f:?}; total {}; combat {}", b.total(), b.w.combat_level());
    println!("messages: {:?}", b.w.messages.iter().rev().take(3).collect::<Vec<_>>());
    anyhow::ensure!(s.1 == 30 && f.1 == 20, "FAIL: levels not 30/20");
    anyhow::ensure!(b.total() == t0 + 29 + 19, "FAIL: total did not rise by 48");
    anyhow::ensure!(b.w.combat_level() == cb0, "FAIL: combat level moved");
    b.ss.out.logout(); b.ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut b = Bot::login(&ep, &name).await?;
    b.pump(2500).await?;
    let (s2, f2) = (*b.w.stats.get(&18).context("no slot 18")?, *b.w.stats.get(&19).context("no slot 19")?);
    println!("after relog (save round-trip): slot 18 {s2:?}, slot 19 {f2:?}; total {}", b.total());
    anyhow::ensure!(s2 == s && f2 == f, "FAIL: the save did not bring both stats back");
    if hold > 0 { println!("holding {name} online {hold} s (for a /rs2.cgi?spectate={name} look at the skill tab)"); for _ in 0..hold { b.pump(1000).await?; b.ss.out.keepalive(); b.ss.flush().await?; } }
    b.ss.out.logout(); b.ss.flush().await?;
    println!("PASS statstest");
    Ok(())
}
