//! Random-event teleport recovery test (docs/RECOVERY.md). LOCAL ENGINE ONLY: it uses `::tele`, a staff cheat that a
//! production=false world grants every login. Never point it at world-0: no cheats for the army.
//! For each spot in routes.json `_recovery`: teleport there, then let the army planner (Duelist, guards off: to_tower →
//! tower_to_duel_lobby) bring the bot back. Pass = it stands in the Wizards' Tower ladder room or has started a job
//! route, within the time limit.
//!   cargo run --release --bin rectest -- --port 53594 --web-port 18888 [--only m18,f3] [--limit-secs 1500]
use anyhow::{Context, Result};
use std::time::{Duration, Instant};
use swarm::army::{self, Job, Member};
use swarm::exec::{Exec, Status};
use swarm::net::{self, Endpoint, Session};
use swarm::world::World;
use tokio::io::AsyncReadExt;

fn tele_arg(l: u8, x: i32, z: i32) -> String { format!("{l},{},{},{},{}", x >> 6, z >> 6, x & 63, z & 63) }

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 53594u16, 18888u16);
    let (mut key, mut routes_path) = (format!("{root}/keys/login-rsa.json"), format!("{root}/data/routes.json"));
    let (mut only, mut limit, mut user) = (None::<String>, 1500u64, "rectest1".to_string());
    let mut probe = false;
    let mut cheats: Option<String> = None;
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?, "--key" => key = v()?,
            "--routes" => routes_path = v()?, "--only" => only = Some(v()?), "--limit-secs" => limit = v()?.parse()?, "--user" => user = v()?, "--probe-worn" => { probe = true; }
            // setup only: run these cheats ("a|b|c", one per 700 ms), log out, exit (docs/BODY.md local test)
            "--cheats" => cheats = Some(v()?),
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "refusing to run against the cluster's world port (43594): rectest uses cheats");
    let spots = swarm::recovery::load(&routes_path);
    let _ = swarm::recovery::SPOTS.set(spots.clone());
    let routes = std::sync::Arc::new(swarm::routes::load(&routes_path)?);
    let appr = std::sync::Arc::new(swarm::routes::load_approach(&routes_path)?);
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    if let Some(c) = cheats {
        let (stream, enc, dec) = net::connect(&ep, &user, "rsarmy-rc").await?;
        let mut ss = Session::new(stream, enc, dec);
        let mut rbuf = vec![0u8; 32768];
        let mut w = World::default();
        let cmds: Vec<&str> = c.split('|').map(str::trim).filter(|c| !c.is_empty()).collect();
        let t0 = Instant::now(); let mut i = 0usize; let mut next = Instant::now() + Duration::from_secs(3);
        loop {
            tokio::select! {
                r = ss.stream.read(&mut rbuf) => { let n = r?; anyhow::ensure!(n > 0, "server closed the connection"); ss.frames.push(&rbuf[..n]); while let Some(f) = ss.frames.next()? { w.on_frame(f.opcode, &f.body); } }
                _ = tokio::time::sleep(Duration::from_millis(100)) => {}
            }
            if Instant::now() >= next {
                if let Some(c) = cmds.get(i) { ss.out.cheat(c); i += 1; next = Instant::now() + Duration::from_millis(700); }
                else { println!("{user}: {} cheats done at {:?}, inv {:?}", cmds.len(), w.pos(), w.inv.slots.iter().flatten().collect::<Vec<_>>()); ss.out.logout(); ss.flush().await?; tokio::time::sleep(Duration::from_secs(2)).await; return Ok(()); }
                ss.flush().await?;
            }
            anyhow::ensure!(t0.elapsed() < Duration::from_secs(120), "setup timed out");
        }
    }
    let (stream, enc, dec) = net::connect(&ep, &user, "rsarmy-rc").await?;
    let mut ss = Session::new(stream, enc, dec);
    let mut w = World::default();
    let mut exec = Exec::new(routes, appr);
    let member = Member { name: user.clone(), job: Job::Duelist, stage: army::stage::DONE, retired: false, site: None, doric: false };
    let mut ev = swarm::events::EventCtl::default();
    let mut rbuf = vec![0u8; 32768];
    let mut results = vec![];
    // setup: off Tutorial Island, coins for the Karamja boat
    let mut setup = Instant::now() + Duration::from_secs(3);
    let mut setup_done = false;
    let mut setup_i = 0usize;
    let mut coins_due: Option<Instant> = None;
    let mut cur: Option<(usize, Instant, Instant, bool)> = None; // (spot index, start, last progress, teleported)
    let mut died = 0u32; let mut far_from_spawn = false;
    let todo: Vec<usize> = (0..spots.len()).filter(|&i| only.as_ref().is_none_or(|o| o.split(',').any(|o| spots[i].name.starts_with(&format!("{o} ")) || (o == "lumbridge" && spots[i].name.starts_with("lumbridge"))))).collect();
    let mut next = 0usize;
    let mut think = tokio::time::interval(Duration::from_millis(300));
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = keepalive.tick() => ss.out.keepalive(),
            r = ss.stream.read(&mut rbuf) => {
                let n = r?; anyhow::ensure!(n > 0, "server closed the connection");
                ss.frames.push(&rbuf[..n]);
                while let Some(f) = ss.frames.next()? { w.on_frame(f.opcode, &f.body); }
            }
            _ = think.tick() => {
                if w.pos().is_none() { continue; }
                if !setup_done {
                    if Instant::now() >= setup {
                        // one cheat per think: the server takes one per tick (the rest were dropped)
                        const SETUP: [&str; 4] = ["give coins 100", "give bronze_scimitar 1", "setvar tutorial 1000", "tele 0,50,50,22,22"];
                        ss.out.cheat(SETUP[setup_i]); setup_i += 1; setup = Instant::now() + Duration::from_millis(700);
                        if setup_i == SETUP.len() { setup_done = true; setup = Instant::now(); }
                    }
                    ss.flush().await?; continue;
                }
                if setup.elapsed() < Duration::from_secs(2) { continue; }
                if coins_due.is_some_and(|t| Instant::now() >= t) { ss.out.cheat("give coins 100"); coins_due = None; }
                if probe {
                    let t = setup.elapsed().as_secs();
                    if t == 2 { if let Some(sl) = w.inv.first_slot(1321) { ss.out.wield_slot(1321, sl); } }
                    if t >= 8 { println!("worn={:?}\ninv={:?}\nmsgs={:?}", w.worn.slots, w.inv.slots.iter().flatten().collect::<Vec<_>>(), w.recent); break; }
                    ss.flush().await?; continue;
                }
                match cur {
                    None => {
                        let Some(&i) = todo.get(next) else { break };
                        let s = &spots[i];
                        exec.set(vec![]);
                        ss.out.cheat(&format!("tele {}", tele_arg(s.at.0, s.at.1, s.at.2)));
                        if w.inv.count(995) < swarm::recovery::FARE { coins_due = Some(Instant::now() + Duration::from_millis(1500)); }
                        cur = Some((i, Instant::now(), Instant::now(), false)); died = 0; far_from_spawn = false;
                    }
                    Some((i, t0, ref mut prog, ref mut tele)) => {
                        let s = &spots[i];
                        if !*tele {
                            if w.pos().is_some_and(|(x, z, l)| l == s.at.0 && (x - s.at.1).abs().max((z - s.at.2).abs()) <= 3) { *tele = true; *prog = Instant::now(); }
                            else if t0.elapsed() > Duration::from_secs(10) { results.push(format!("SKIP {}: tele did not land ({:?})", s.name, w.pos())); cur = None; next += 1; }
                            ss.flush().await?; continue;
                        }
                        // random events can hit the test bot too: handle them like the army does
                        let owners: std::collections::HashMap<u16, String> = Default::default(); let plant: Vec<u16> = vec![];
                        if let Some(p) = ev.interrupt(&user, &mut w, false, exec.busy(), &owners, &plant) { exec.set(p); }
                        if !exec.busy() {
                            let p = army::plan(&member, &w, &exec.routes);
                            if !p.is_empty() { exec.set(p); }
                        }
                        // death: respawned in Lumbridge after being far away (wolves on White Wolf Mountain, …)
                        if w.dist(3222, 3218) > 60 { far_from_spawn = true; } else if far_from_spawn && w.dist(3222, 3218) <= 4 { died += 1; far_from_spawn = false; println!("   {}: died (respawn)", s.name); }
                        let label = exec.label();
                        let home = w.dist(3105, 3162) <= 3 && w.pos().is_some_and(|p| p.2 == 0) || label == "walk tower_to_duel_lobby" || swarm::duel::in_duel_area(&w); // (after a death: spawn → lobby)
                        let secs = t0.elapsed().as_secs();
                        if home {
                            results.push(format!("ok   {} in {secs} s{}", s.name, if died > 0 { format!(" (died {died}x on the way)") } else { String::new() })); println!("{}", results.last().unwrap());
                            cur = None; next += 1; exec.set(vec![]);
                        } else if t0.elapsed() > Duration::from_secs(limit) {
                            results.push(format!("FAIL {}: not back after {secs} s at {:?} (exec {label}; recovery {:?})", s.name, w.pos(), swarm::recovery::plan(&user, Job::Duelist, &w, &Default::default()).map(|r| r.err())));
                            println!("{}", results.last().unwrap()); cur = None; next += 1; exec.set(vec![]);
                        } else {
                            if let Status::Failed(why) = exec.tick(&w, &mut ss.out) { println!("   {}: fail {why}", s.name); }
                            if w.chat.is_some() && !exec.busy() { ss.out.resume(); }
                            if prog.elapsed() > Duration::from_secs(60) { println!("   {} t={secs}s at {:?} exec {label}", s.name, w.pos()); *prog = Instant::now(); }
                        }
                    }
                }
                ss.flush().await?;
            }
        }
    }
    println!("\n{}", results.join("\n"));
    let fails = results.iter().filter(|r| !r.starts_with("ok")).count();
    println!("{} / {} ok", results.len() - fails, results.len());
    std::process::exit(if fails > 0 { 1 } else { 0 });
}
