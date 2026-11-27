//! Teleport tablet test (docs/FACTIONS.md, the first expansion). LOCAL ENGINE ONLY: it uses staff cheats, which a
//! production=false world grants every login. Never point it at world-0.
//! Gives itself Magic 25, soft clay and Varrock runes, uses a law rune on the clay, picks "Varrock", then breaks the
//! tablet and checks it lands at the Varrock teleport square (3213,3424, radius 2). Then it casts the spell itself, as a
//! regression check of the shared ~teleport_gate. The account needs staff level 4 in the local DB (give/setstat).
//!   cargo run --release --bin tablettest -- --port 53594 --web-port 18888
use anyhow::{Context, Result};
use std::time::{Duration, Instant};
use swarm::net::{self, Endpoint, Session};
use swarm::world::World;
use tokio::io::AsyncReadExt;

const LAW: u16 = 563;
const CLAY: u16 = 1761;
const TAB_VARROCK: u16 = 3894;
const MULTI5_OPT1: u16 = 2494;
const SPELL_VARROCK: u16 = 1164; // magic:varrock_teleport (pack/interface.pack)

fn slot_of(w: &World, id: u16) -> Option<(usize, u32)> {
    w.inv.slots.iter().enumerate().find_map(|(i, s)| match s { Some((o, n)) if *o == id => Some((i, *n as u32)), _ => None })
}

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 53594u16, 18888u16);
    let (mut key, mut user) = (format!("{root}/keys/login-rsa.json"), "tabtest1".to_string());
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?,
            "--key" => key = v()?, "--user" => user = v()?,
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "refusing to run against the cluster's world port (43594): tablettest uses cheats");
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    let (stream, enc, dec) = net::connect(&ep, &user, "rsarmy-rc").await?;
    let mut ss = Session::new(stream, enc, dec);
    let mut w = World::default();
    let mut rbuf = vec![0u8; 32768];
    // Lumbridge castle courtyard: far from Varrock, so a landing near Varrock proves the teleport
    let setup = ["setvar tutorial 1000", "tele 0,50,50,22,18", "setstat magic 25", "give softclay 3", "give lawrune 3", "give airrune 12", "give firerune 4"];
    let t0 = Instant::now();
    let mut step = 0usize;
    let mut next = Instant::now() + Duration::from_secs(3);
    let mut mark = Instant::now();
    loop {
        if t0.elapsed().as_secs() % 5 == 0 { ss.out.keepalive(); }
        tokio::select! {
            r = ss.stream.read(&mut rbuf) => { let n = r?; anyhow::ensure!(n > 0, "server closed the connection at step {step} after {:.1}s", t0.elapsed().as_secs_f32()); ss.frames.push(&rbuf[..n]); while let Some(f) = ss.frames.next()? { w.on_frame(f.opcode, &f.body); } }
            _ = tokio::time::sleep(Duration::from_millis(100)) => {}
        }
        anyhow::ensure!(t0.elapsed() < Duration::from_secs(90), "timed out at step {step}: pos {:?}, chat {:?}", w.pos(), w.chat);
        if Instant::now() < next { continue; }
        next = Instant::now() + Duration::from_millis(700);
        if step < setup.len() { eprintln!("cheat {}", setup[step]); ss.out.cheat(setup[step]); step += 1; ss.flush().await?; continue; }
        match step - setup.len() {
            0 => {
                let (Some((ls, _)), Some((cs, _))) = (slot_of(&w, LAW), slot_of(&w, CLAY)) else { continue };
                println!("setup done at {:?}; using a law rune on soft clay", w.pos());
                ss.out.op_held_u(LAW, ls, CLAY, cs); step += 1;
            }
            1 => { if w.chat.is_none() { continue; } println!("menu open (chat {:?}); picking Varrock", w.chat); ss.out.if_button(MULTI5_OPT1); step += 1; }
            2 => {
                let Some((ts, n)) = slot_of(&w, TAB_VARROCK) else { continue };
                println!("made {n} Varrock teleport tablet(s); clay {:?}, law {:?}; breaking one", slot_of(&w, CLAY).map(|s| s.1), slot_of(&w, LAW).map(|s| s.1));
                ss.out.op_held1(TAB_VARROCK, ts); step += 1; mark = Instant::now();
            }
            3 => {
                let Some((x, z, _)) = w.pos() else { continue };
                if (x - 3213).abs() <= 2 && (z - 3424).abs() <= 2 {
                    println!("PASS tablet: landed at ({x},{z}) {:.1}s after the break; tablets left {:?}", mark.elapsed().as_secs_f32(), slot_of(&w, TAB_VARROCK).map(|s| s.1));
                    // regression: the spell itself (its checks moved into ~teleport_gate). Back to Lumbridge, then cast.
                    ss.out.cheat("tele 0,50,50,22,18"); step += 1; mark = Instant::now();
                } else {
                    anyhow::ensure!(mark.elapsed() < Duration::from_secs(8), "FAIL: still at ({x},{z}) 8 s after breaking the tablet");
                }
            }
            4 => { let Some((x, _, _)) = w.pos() else { continue }; if x > 3230 { continue; } ss.out.if_button(SPELL_VARROCK); step += 1; mark = Instant::now(); }
            5 => {
                let Some((x, z, _)) = w.pos() else { continue };
                if (x - 3213).abs() <= 2 && (z - 3424).abs() <= 2 {
                    println!("PASS spell: Varrock Teleport landed at ({x},{z}) {:.1}s after the cast; law runes left {:?}", mark.elapsed().as_secs_f32(), slot_of(&w, LAW).map(|s| s.1));
                    ss.out.logout(); ss.flush().await?; tokio::time::sleep(Duration::from_secs(2)).await; return Ok(());
                }
                anyhow::ensure!(mark.elapsed() < Duration::from_secs(8), "FAIL: the spell left us at ({x},{z})");
            }
            _ => unreachable!(),
        }
        ss.flush().await?;
    }
}
