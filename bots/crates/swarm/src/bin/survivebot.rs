//! Survival measurement (quest::survive): one account tanks a monster type with or without tick eating and logs hp per
//! tick. LOCAL ENGINE ONLY (setup cheats); refuses the cluster's world port.
//!   survivebot --port 53594 --web-port 18888 --user qsurv1 --tele 0,2565,9888 --npc 110 --eat 1 --ticks 300
//!              [--cheats "setstat hitpoints 38|give trout 20"]
//! Prints `SURVIVE <user> eat=<0|1>: <ticks> ticks, died=<bool>, min hp <n>, eaten <n>, hits <n>, damage <n>` and an hp
//! trace (`HP f:hp ...`, every tick).
use anyhow::{Context, Result};
use std::time::{Duration, Instant};
use swarm::net::{self, Endpoint, Session};
use swarm::quest::survive::{Eater, Tick};
use swarm::world::World;
use tokio::io::AsyncReadExt;

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port, mut key) = ("127.0.0.1".to_string(), 53594u16, 18888u16, format!("{root}/keys/login-rsa.json"));
    let (mut user, mut tele, mut npc, mut eat, mut ticks, mut cheats) = ("qsurv1".to_string(), None::<Vec<i32>>, 110u16, true, 300u64, vec![]);
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?, "--key" => key = v()?, "--user" => user = v()?,
            "--tele" => tele = Some(v()?.split(',').map(|x| x.trim().parse::<i32>()).collect::<Result<Vec<_>, _>>()?),
            "--npc" => npc = v()?.parse()?, "--eat" => eat = v()? != "0", "--ticks" => ticks = v()?.parse()?,
            "--cheats" => cheats = v()?.split('|').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect(),
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "local engine only");
    if let Some(t) = &tele { cheats.push(format!("tele {},{},{},{},{}", t[0], t[1] >> 6, t[2] >> 6, t[1] & 63, t[2] & 63)); }
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    let (stream, enc, dec) = net::connect(&ep, &user, "rsarmy-rc").await?;
    let mut ss = Session::new(stream, enc, dec);
    let mut w = World::default();
    let mut rbuf = vec![0u8; 32768];
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let (mut ci, mut next_cheat) = (0usize, Instant::now() + Duration::from_secs(3));
    let mut eater = Eater::default();
    let (mut start, mut last_attack, mut min_hp, mut hits, mut dmg, mut died) = (None::<u64>, Instant::now() - Duration::from_secs(60), u8::MAX, 0u32, 0u32, false);
    let mut prev_hp: Option<u8> = None;
    let mut fled = false;
    let mut trace = vec![];
    let mut seq0: Option<u64> = None;
    loop {
        tokio::select! {
            _ = keepalive.tick() => { ss.out.keepalive(); ss.flush().await?; continue; }
            r = ss.stream.read(&mut rbuf) => {
                let n = r?; anyhow::ensure!(n > 0, "server closed the connection");
                ss.frames.push(&rbuf[..n]);
                while let Some(f) = ss.frames.next()? { w.on_frame(f.opcode, &f.body); }
            }
        }
        if w.pos().is_none() { continue; }
        if w.main_if == Some(swarm::ids::COM_PLAYER_KIT_ACCEPT) || w.tutorial { ss.out.if_button(swarm::ids::COM_PLAYER_KIT_ACCEPT); }
        if ci < cheats.len() {
            if Instant::now() >= next_cheat { println!("{user}: ::{}", cheats[ci]); ss.out.cheat(&cheats[ci]); ci += 1; next_cheat = Instant::now() + Duration::from_millis(900); ss.flush().await?; }
            continue;
        }
        let f0 = *start.get_or_insert(w.frames + 3);
        if w.frames < f0 { continue; }
        let before = ss.out.buf.len();
        // keep the fight going: attack the nearest of the type whenever nothing faces us
        let mine = w.pid.map(|p| p.wrapping_add(swarm::quest::survive::FACE_PLAYER));
        let fighting = w.npcs.list.iter().any(|n| Some(n.face) == mine);
        if !fighting && last_attack.elapsed() > Duration::from_secs(4) {
            if let Some(n) = w.npcs.list.iter().filter(|n| n.ntype == npc).min_by_key(|n| w.dist(n.x, n.z)) { ss.out.op_npc(2, n.nid); last_attack = Instant::now(); }
        }
        let hp = w.level(3);
        if let Some(p) = prev_hp { if hp < p { hits += 1; dmg += (p - hp) as u32; } }
        prev_hp = Some(hp);
        min_hp = min_hp.min(hp);
        let mut ate = false;
        if eat {
            match eater.tick(&w, &mut ss.out) {
                Tick::Ate => ate = true,
                // what the session does: leave (Travel to the stage's safe spot); for the measurement, the attempt ends alive
                Tick::Flee(why) => { println!("{user}: FLEE {why}"); fled = true; }
                Tick::Idle => {}
            }
        }
        if trace.last().is_none_or(|l: &String| !l.starts_with(&format!("{}:", w.frames - f0))) || ate { trace.push(format!("{}:{}{}", w.frames - f0, hp, if ate { "e" } else { "" })); }
        let s0 = *seq0.get_or_insert(w.msg_seq);
        if w.msg_since(s0, "Oh dear you are dead") { died = true; }
        if ss.out.buf.len() > before { ss.flush().await?; }
        if died || fled || w.frames - f0 >= ticks { break; }
    }
    println!("SURVIVE {user} eat={}: {} ticks, died={died}, fled={fled}, min hp {min_hp}, eaten {}, hits {hits}, damage {dmg}", eat as u8, trace.len(), eater.eaten);
    println!("HP {}", trace.join(" "));
    ss.out.logout(); ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    Ok(())
}
