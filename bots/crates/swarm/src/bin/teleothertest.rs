//! Tele Other test (docs/FACTIONS.md, the first expansion). LOCAL ENGINE ONLY: it uses staff cheats, so both test
//! accounts need staffmodlevel 4 in the local DB (a first run creates them). Never point it at world-0.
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
    cs.extend_from_slice(runes);
    let ts = ["setvar tutorial 1000", "tele 0,50,53,15,32"];
    for i in 0..cs.len() {
        c.ss.out.cheat(cs[i]); if let Some(x) = ts.get(i) { t.ss.out.cheat(x); }
        c.ss.flush().await?; t.ss.flush().await?;
        c.pump(700).await?; t.pump(50).await?;
    }
    println!("caster at {:?} with {} soul rune(s); target at {:?}", c.w.pos(), c.count(SOUL), t.w.pos());
    let souls0 = c.count(SOUL);
    anyhow::ensure!(souls0 >= souls, "setup failed: no soul runes (is {caster} staffmodlevel 4 in the local db.sqlite?)");
    let t0 = Instant::now();
    let (mut cast, mut accepted) = (false, false);
    loop {
        anyhow::ensure!(t0.elapsed() < Duration::from_secs(30), "FAIL: timed out (cast {cast}, accepted {accepted}, target at {:?}, target chat {:?})", t.w.pos(), t.w.chat);
        if !cast {
            if let Some(pid) = c.pid_of(&target) { c.ss.out.op_player_t(pid, com); cast = true; println!("caster: Tele Other {spell} on {target} (pid {pid})"); }
        }
        if cast && !accepted && t.w.chat == Some(MULTI2) {
            println!("target: prompt {:?}; clicking Accept", t.w.texts.get(&(MULTI2 + 1)));
            t.ss.out.if_button(MULTI2_OPT1); accepted = true;
        }
        if let Some((x, z, _)) = t.w.pos() {
            if accepted && (x - dx).abs() <= 2 && (z - dz).abs() <= 2 {
                println!("PASS {spell}: {target} landed at ({x},{z}) {:.1}s after the cast; caster soul runes {souls0} -> {}", t0.elapsed().as_secs_f32(), c.count(SOUL));
                anyhow::ensure!(souls0 - c.count(SOUL) == souls, "FAIL: the caster used {} soul runes, not {souls}", souls0 - c.count(SOUL));
                break;
            }
        }
        c.ss.out.keepalive(); t.ss.out.keepalive();
        c.ss.flush().await?; t.ss.flush().await?;
        c.pump(300).await?; t.pump(300).await?;
    }
    c.ss.out.logout(); t.ss.out.logout(); c.ss.flush().await?; t.ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    Ok(())
}
