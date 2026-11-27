//! Tele Other test (docs/FACTIONS.md, the first expansion). LOCAL ENGINE ONLY: it uses staff cheats, so both test
//! accounts need staffmodlevel 4 in the local DB (a first run creates them). Never point it at world-0.
//! Checks three cases: Accept Aid off (no offer, runes kept), declined (runes used anyway), and accepted.
//! A caster (Magic 74, Tele Other Lumbridge runes) and a target stand in Varrock. The caster casts Tele Other
//! on the target (--spell lumbridge|falador|camelot), the target clicks Accept, and the test checks that the target
//! lands at the spell's square (radius 2) and that the caster used the spell's soul runes.
//!   cargo run --release --bin teleothertest -- --port 53594 --web-port 18888 --spell falador
use anyhow::{Context, Result};
use std::time::{Duration, Instant};
use swarm::net::{self, Endpoint, Session};
use swarm::world::World;
use tokio::io::AsyncReadExt;

const MULTI2: u16 = 2459;
const MULTI2_OPT1: u16 = 2461; // "Accept"
const MULTI2_OPT2: u16 = 2462; // "Decline"
const ACCEPT_AID_ON: u16 = 11018; // options_ld:accept_aid_on (pack/interface.pack): the bots log in low-detail, so their tab is options_ld
const ACCEPT_AID_OFF: u16 = 11019;
const ACCEPT_AID_VARP: u16 = 359; // option_acceptaid (pack/varp.pack)
const SOUL: u16 = 566;

struct Bot { name: String, ss: Session, w: World, rbuf: Vec<u8> }

impl Bot {
    async fn login(ep: &Endpoint, name: &str) -> Result<Bot> {
        let (stream, enc, dec) = net::connect(ep, name, "rsarmy-rc").await?;
        Ok(Bot { name: name.into(), ss: Session::new(stream, enc, dec), w: World::default(), rbuf: vec![0u8; 32768] })
    }
    /// read whatever arrived within `ms`
    async fn pump(&mut self, ms: u64) -> Result<()> {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(ms);
        loop {
            match tokio::time::timeout_at(deadline, self.ss.stream.read(&mut self.rbuf)).await {
                Err(_) => return Ok(()),
                Ok(r) => {
                    let n = r?; anyhow::ensure!(n > 0, "{}: server closed the connection", self.name);
                    self.ss.frames.push(&self.rbuf[..n]);
                    while let Some(f) = self.ss.frames.next()? { self.w.on_frame(f.opcode, &f.body); }
                }
            }
        }
    }
    fn pid_of(&self, who: &str) -> Option<u16> {
        let n = rs_proto::chat::norm_name(who);
        self.w.others.names.iter().find(|(_, v)| **v == n).map(|(p, _)| *p)
    }
    fn count(&self, id: u16) -> u32 { self.w.inv.count(id) }
}

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 53594u16, 18888u16);
    let mut key = format!("{root}/keys/login-rsa.json");
    let (mut caster, mut target, mut spell) = ("tocaster1".to_string(), "totarget1".to_string(), "lumbridge".to_string());
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?,
            "--key" => key = v()?, "--caster" => caster = v()?, "--target" => target = v()?, "--spell" => spell = v()?,
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "refusing to run against the cluster's world port (43594): teleothertest uses cheats");
    // (spell component in pack/interface.pack, Magic level, rune cheats, soul runes used, landing square)
    let (com, lvl, runes, souls, (dx, dz)): (u16, u8, &[&str], u32, (i32, i32)) = match spell.as_str() {
        "lumbridge" => (10984, 74, &["give soulrune 1", "give lawrune 1", "give earthrune 1"], 1, (3221, 3218)),
        "falador" => (10994, 82, &["give soulrune 1", "give lawrune 1", "give waterrune 1"], 1, (2965, 3378)),
        "camelot" => (11004, 90, &["give soulrune 2", "give lawrune 1"], 2, (2757, 3478)),
        _ => anyhow::bail!("--spell lumbridge|falador|camelot"),
    };
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    let mut c = Bot::login(&ep, &caster).await?;
    let mut t = Bot::login(&ep, &target).await?;
    c.pump(2500).await?; t.pump(100).await?;
    let setstat = format!("setstat magic {lvl}");
    let mut cs: Vec<&str> = vec!["setvar tutorial 1000", "tele 0,50,53,13,32", &setstat];
    cs.extend_from_slice(runes); cs.extend_from_slice(runes); // two casts use runes: the declined one and the accepted one
    let ts = ["setvar tutorial 1000", "tele 0,50,53,15,32"];
    for i in 0..cs.len() {
        c.ss.out.cheat(cs[i]); if let Some(x) = ts.get(i) { t.ss.out.cheat(x); }
        c.ss.flush().await?; t.ss.flush().await?;
        c.pump(700).await?; t.pump(50).await?;
    }
    // relog both: the login script opens the side tabs (options included) only once the tutorial is done, and the
    // server ignores a button on a tab that isn't open (IfButtonHandler: isComponentVisible)
    c.ss.out.logout(); t.ss.out.logout(); c.ss.flush().await?; t.ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut c = Bot::login(&ep, &caster).await?;
    let mut t = Bot::login(&ep, &target).await?;
    c.pump(2500).await?; t.pump(100).await?;
    t.ss.out.if_button(ACCEPT_AID_OFF); t.ss.flush().await?; t.pump(700).await?;
    println!("caster at {:?} with {} soul rune(s); target at {:?}, Accept Aid off", c.w.pos(), c.count(SOUL), t.w.pos());
    anyhow::ensure!(c.count(SOUL) >= 2 * souls, "setup failed: no soul runes (is {caster} staffmodlevel 4 in the local db.sqlite?)");
    let pid = c.pid_of(&target).context("the target is not in view")?;
    // 1. Accept Aid off: no offer, and the caster keeps the runes (2005 update: "you won't receive any teleport offers")
    let s0 = c.count(SOUL);
    c.ss.out.op_player_t(pid, com); c.ss.flush().await?;
    for _ in 0..10 { c.pump(300).await?; t.pump(300).await?; c.ss.out.keepalive(); t.ss.out.keepalive(); c.ss.flush().await?; t.ss.flush().await?; }
    anyhow::ensure!(t.w.chat.is_none(), "FAIL 1: the target got an offer with Accept Aid off");
    anyhow::ensure!(c.count(SOUL) == s0, "FAIL 1: the caster lost runes on a refused cast");
    println!("PASS 1 (Accept Aid off): no offer, runes kept");
    // 2. Accept Aid on, the target declines: the runes are still used (wiki), and the target stays put
    t.ss.out.if_button(ACCEPT_AID_ON); t.ss.flush().await?; t.pump(1200).await?;
    println!("target: Accept Aid varp {:?} after clicking On", t.w.varps.get(&ACCEPT_AID_VARP));
    let pos0 = t.w.pos();
    c.ss.out.op_player_t(pid, com); c.ss.flush().await?;
    let t1 = Instant::now();
    while t.w.chat != Some(MULTI2) {
        anyhow::ensure!(t1.elapsed() < Duration::from_secs(10), "FAIL 2: no offer reached the target");
        c.pump(200).await?; t.pump(200).await?; c.ss.out.keepalive(); t.ss.out.keepalive(); c.ss.flush().await?; t.ss.flush().await?;
    }
    println!("target: offer {:?}; clicking Decline", t.w.texts.get(&(MULTI2 + 1)));
    t.ss.out.if_button(MULTI2_OPT2); t.ss.flush().await?;
    for _ in 0..8 { c.pump(300).await?; t.pump(300).await?; }
    anyhow::ensure!(c.count(SOUL) == s0 - souls, "FAIL 2: a declined cast should still use {souls} soul rune(s)");
    anyhow::ensure!(t.w.pos() == pos0, "FAIL 2: the target moved after declining");
    println!("PASS 2 (declined): runes used anyway, target stayed at {:?}", t.w.pos());
    // 3. accepted, after the 10-tick casting delay
    let t2 = Instant::now();
    let mut accepted = false;
    loop {
        anyhow::ensure!(t2.elapsed() < Duration::from_secs(30), "FAIL 3: timed out (accepted {accepted}, target at {:?}, chat {:?})", t.w.pos(), t.w.chat);
        if !accepted && t.w.chat.is_none() && t2.elapsed() > Duration::from_millis(6200) && t2.elapsed() < Duration::from_millis(6600) {
            c.ss.out.op_player_t(pid, com); println!("caster: Tele Other {spell} again ({:.1}s after the last cast)", t1.elapsed().as_secs_f32());
        }
        if !accepted && t.w.chat == Some(MULTI2) { t.ss.out.if_button(MULTI2_OPT1); accepted = true; println!("target: Accept"); }
        if let Some((x, z, _)) = t.w.pos() {
            if accepted && (x - dx).abs() <= 2 && (z - dz).abs() <= 2 {
                println!("PASS 3 {spell}: {target} landed at ({x},{z}); caster soul runes {} -> {}", s0, c.count(SOUL));
                anyhow::ensure!(c.count(SOUL) == s0 - 2 * souls, "FAIL 3: expected {} soul runes used in all", 2 * souls);
                break;
            }
        }
        c.ss.out.keepalive(); t.ss.out.keepalive();
        c.ss.flush().await?; t.ss.flush().await?;
        c.pump(200).await?; t.pump(200).await?;
    }
    c.ss.out.logout(); t.ss.out.logout(); c.ss.flush().await?; t.ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    Ok(())
}
