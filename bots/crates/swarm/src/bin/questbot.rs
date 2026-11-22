//! Generic quester test bot: one account runs one quest with `swarm::quest` (quest-list colour + journal → stage →
//! step) over the executor. LOCAL ENGINE ONLY with setup cheats (`--tele`, `--cheats`); it refuses them against the
//! cluster's world port.
//!   questbot --port 53594 --web-port 18888 --user qtest1 [--pass rsarmy-rc] --quest romeojuliet [--probe] [--teleport] [--tele L,X,Z] [--cheats "a|b"]
//! `--teleport` travels by `::tele` (the account needs staff level ≥ 2 on that local world): tests quest logic alone.
//! `--probe` reads the quest list and the journal once, prints the stage and the next step, and logs out.
use anyhow::{Context, Result};
use std::sync::Arc;
use std::time::{Duration, Instant};
use swarm::exec::{Exec, Status};
use swarm::net::{self, Endpoint, Session};
use swarm::quest::{self, Plan};
use swarm::routes;
use swarm::world::World;
use tokio::io::AsyncReadExt;

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port, mut key) = ("127.0.0.1".to_string(), 53594u16, 18888u16, format!("{root}/keys/login-rsa.json"));
    let (mut user, mut pass, mut qid, mut probe, mut tele, mut cheats) =
        ("qtest1".to_string(), "rsarmy-rc".to_string(), "romeojuliet".to_string(), false, None::<Vec<i32>>, vec![]);
    let mut teleport = false;
    // --escape: run only the Draynor Manor pocket / lever-basement escape (quest::haunted::escape_actions) until it has
    // nothing left to do (out of every pocket), logging each step; for testing quest/manor.rs live
    let mut escape = false;
    // --train: run only quest::train for --quest (what a Steel does with nothing open: train toward the quest's
    // requirements), printing the levels and xp/h, until there's nothing left to train
    let mut train = false;
    // --shop NPC:OBJ:SLOT:N: buy N of OBJ (shop slot SLOT) from the nearest NPC with exec's Action::Shop, one at a time,
    // printing each outcome (a stock-out or a full pack must fail fast), then log out
    let mut shop: Option<Vec<u32>> = None;
    let mut bought = 0u32;
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        if k == "--probe" { probe = true; continue; }
        if k == "--teleport" { teleport = true; continue; }
        if k == "--escape" { escape = true; continue; }
        if k == "--train" { train = true; continue; }
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?, "--key" => key = v()?, "--user" => user = v()?,
            "--pass" => pass = v()?,
            "--quest" => qid = v()?,
            "--shop" => shop = Some(v()?.split(':').map(|x| x.parse::<u32>()).collect::<Result<Vec<_>, _>>()?),
            "--tele" => tele = Some(v()?.split(',').map(|x| x.trim().parse::<i32>()).collect::<Result<Vec<_>, _>>()?),
            "--cheats" => cheats = v()?.split('|').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect(),
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594 || (tele.is_none() && cheats.is_empty() && !teleport), "refusing setup cheats against the cluster's world port (43594)");
    if let Some(t) = &tele { cheats.insert(0, format!("tele {},{},{},{},{}", t[0], t[1] >> 6, t[2] >> 6, t[1] & 63, t[2] & 63)); }
    let q = quest::quest(&qid).with_context(|| format!("no quest spec {qid} (swarm::quest::QUESTS)"))?;
    let db = quest::db().context("no bots/data/quests.json")?;
    let rpath = format!("{root}/data/routes.json");
    let fpath = format!("{root}/data/fleet-routes.json");
    let mut rt = routes::load(&rpath)?; rt.extend(routes::load(&fpath)?);
    let mut ap = routes::load_approach(&rpath)?; ap.extend(routes::load_approach(&fpath)?);
    let rt = Arc::new(rt);
    let mut exec = Exec::new(rt.clone(), Arc::new(ap));
    exec.name = user.clone();

    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    let (stream, enc, dec) = net::connect(&ep, &user, &pass).await?;
    let mut ss = Session::new(stream, enc, dec);
    let mut w = World::default();
    let mut rbuf = vec![0u8; 32768];
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    // SIGTERM / Ctrl-C: log out cleanly. A killed questbot left its account "already logged in" on the local world
    // for hours (qsh1..qsh3, 2026-11-19)
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let t0 = Instant::now();
    let (mut ci, mut next_cheat) = (0usize, Instant::now() + Duration::from_secs(3));
    let mut settle: Option<Instant> = None;
    let mut run = quest::Run::new(q);
    let mut eater = swarm::quest::survive::Eater::default();
    // random events, as rcarmy runs them: a strange box replicates until solved and fills the inventory (a Pirate's
    // Treasure test run couldn't buy its rum, 2026-11-18)
    let mut ev = swarm::events::EventCtl::default();
    run.teleport = teleport;
    let mut last_stage = None;
    let mut next_status = Instant::now() + Duration::from_secs(10);
    let (mut train0, mut next_rate, mut last_label): (Option<(Instant, (u32, u32))>, Instant, String) = (None, Instant::now() + Duration::from_secs(60), String::new());
    loop {
        tokio::select! {
            _ = keepalive.tick() => { ss.out.keepalive(); ss.flush().await?; continue; }
            _ = term.recv() => { println!("{user}: SIGTERM: logging out"); break; }
            _ = tokio::signal::ctrl_c() => { println!("{user}: Ctrl-C: logging out"); break; }
            r = ss.stream.read(&mut rbuf) => {
                let n = r?; anyhow::ensure!(n > 0, "server closed the connection");
                ss.frames.push(&rbuf[..n]);
                while let Some(f) = ss.frames.next()? {
                    w.on_frame(f.opcode, &f.body);
                    // npc overhead text as it arrives (a quest npc's reaction: the prodded sheep's "BAAAAA!")
                    for (nid, t) in w.npcs.says.drain(..) { if !t.starts_with("Baa") { println!("{user}: npc #{nid} says {t:?}"); } }
                }
            }
        }
        anyhow::ensure!(t0.elapsed() < Duration::from_secs(3600), "timed out");
        if w.pos().is_none() { continue; }
        if ci < cheats.len() {
            if Instant::now() >= next_cheat { println!("{user}: ::{}", cheats[ci]); ss.out.cheat(&cheats[ci]); ci += 1; next_cheat = Instant::now() + Duration::from_millis(700); ss.flush().await?; }
            continue;
        }
        if *settle.get_or_insert_with(|| Instant::now() + Duration::from_secs(2)) > Instant::now() { continue; }
        if Instant::now() >= next_status {
            next_status = Instant::now() + Duration::from_secs(10);
            let near: Vec<(u16, i32, i32)> = w.npcs.list.iter().filter(|n| w.dist(n.x, n.z) <= 4).map(|n| (n.ntype, n.x, n.z)).collect();
            let inv: Vec<(u16, u32)> = w.inv.slots.iter().flatten().copied().collect();
            // ground objs within 4 (a TakeAt that waits forever: is the obj there at all?)
            let objs: Vec<(i32, i32, &Vec<(u16, u32)>)> = w.objs.iter().filter(|((x, z), _)| w.dist(*x, *z) <= 4).map(|((x, z), s)| (*x, *z, s)).collect();
            println!("{user}: {:?} hp={} near={:?} objs={:?} colour={:?} exec={} · inv {:?} · last msg {:?}", w.pos(), w.level(3), near, objs,
                db.quests.get(q.id).and_then(|d| w.if_colours.get(&d.com)), exec.describe(), inv, w.recent.back().map(|m| &m.1));
            // worn, the open chat, the latest interface texts and npc overhead text: why an op did nothing (a refusal
            // in a chat box never reaches the message list)
            let worn: Vec<u16> = w.worn.slots.iter().flatten().map(|(o, _)| *o).collect();
            let mut texts: Vec<(&u64, &u16)> = w.text_frame.iter().map(|(c, f)| (f, c)).collect();
            texts.sort();
            let latest: Vec<&String> = texts.iter().rev().take(3).filter_map(|(_, c)| w.texts.get(*c)).collect();
            println!("{user}:   worn {worn:?} chat {:?} texts {latest:?} says {:?}", w.chat, w.npcs.says);
        }
        let before = ss.out.buf.len();
        // tick eating on quest stages that tank monsters (quest::survive), before the executor's send
        if let Some(n) = run.stage.and_then(|st| swarm::quest::survive::need(q.id, st)) {
            if let swarm::quest::survive::Tick::Flee(why) = eater.tick(&w, &mut ss.out) {
                println!("{user}: SURVIVAL flee: {why}");
                exec.set(vec![if run.teleport { swarm::quest::tele(n.safe, 3) } else { swarm::exec::Action::Travel(swarm::webwalk::render::Goal::near(n.safe.0, n.safe.1, n.safe.2, 3)) }]);
            }
        }
        if ev.mime_tick(&w, &mut ss.out) || ev.cube_tick(&w, &mut ss.out) {
            // an event pre-empts the quest (the session is rcarmy's order too)
        } else if exec.busy() {
            if let Status::Failed(e) = exec.tick(&w, &mut ss.out) { println!("{user}: action failed: {e} at {:?}", w.pos()); }
        } else if w.region() == swarm::world::Region::TutorialIsland {
            // fleet.rs's tutorial: accept the design, talk to the guide until we're off the island
            exec.set(vec![swarm::exec::Action::AcceptDesign, swarm::exec::Action::OpNpc { op: 1, ntype: swarm::ids::NPC_GUIDE,
                until: swarm::exec::Cond::NotRegion(swarm::world::Region::TutorialIsland), timeout: 30 }]);
            exec.tick(&w, &mut ss.out);
        } else if let Some(sp) = &shop {
            let (npc, obj, slot, n) = (sp[0] as u16, sp[1] as u16, sp[2] as usize, sp[3]);
            if bought >= n { println!("{user}: SHOP finished, holding {} ({} s)", w.inv.count(obj), t0.elapsed().as_secs()); break; }
            let have = w.inv.count(obj);
            exec.set(vec![swarm::exec::Action::Shop { npc, sell: vec![], buy: Some((obj, slot)), until: swarm::exec::Cond::AtLeast(obj, have + 1), timeout: 60 }]);
            let t = Instant::now();
            // run this one buy to its end here (the loop above only ticks on frames)
            loop {
                let r = ss.stream.read(&mut rbuf).await?; anyhow::ensure!(r > 0, "server closed the connection");
                ss.frames.push(&rbuf[..r]);
                while let Some(f) = ss.frames.next()? { w.on_frame(f.opcode, &f.body); }
                let before = ss.out.buf.len();
                let st = exec.tick(&w, &mut ss.out);
                if ss.out.buf.len() > before { ss.flush().await?; }
                match st {
                    Status::Failed(e) => { println!("{user}: SHOP buy {} failed after {:.1} s: {e}", bought + 1, t.elapsed().as_secs_f64()); bought = n; break; }
                    Status::Done => { bought += 1; println!("{user}: SHOP bought {bought} ({:.1} s), holding {}", t.elapsed().as_secs_f64(), w.inv.count(obj)); break; }
                    _ => {}
                }
            }
        } else if train {
            // xp/h per skill since the first training step (Mining, Cooking)
            let xp = (w.xp(swarm::ids::STAT_MINING), w.xp(7));
            let (ts, x0) = *train0.get_or_insert((Instant::now(), xp));
            if Instant::now() >= next_rate {
                next_rate = Instant::now() + Duration::from_secs(60);
                let h = ts.elapsed().as_secs_f64() / 3600.0;
                if h > 0.0 { println!("{user}: RATE mining {} lvl {} ({:.0} xp/h) · cooking {} lvl {} ({:.0} xp/h) · {:.0} s", xp.0, w.level(swarm::ids::STAT_MINING),
                    (xp.0 - x0.0) as f64 / h, xp.1, w.level(7), (xp.1 - x0.1) as f64 / h, ts.elapsed().as_secs_f64()); }
            }
            match quest::train(q.id, &w, 0) {
                Some((label, d)) => {
                    if label != last_label { println!("{user}: TRAIN {label} at {:?} ({} s)", w.pos(), t0.elapsed().as_secs()); last_label = label.clone(); }
                    match quest::act(&mut run, &w, &rt, &label, d) {
                        Plan::Act(v) => { exec.set(v); exec.tick(&w, &mut ss.out); }
                        Plan::Stuck(e) => println!("{user}: TRAIN stuck: {e}"),
                        _ => {}
                    }
                }
                None => { println!("{user}: TRAIN nothing left to train ({} s): missing {:?}", t0.elapsed().as_secs(), quest::missing(q.id, &w)); break; }
            }
        } else if escape {
            match swarm::quest::haunted::escape_actions(&user, &w) {
                Some(v) => {
                    println!("{user}: ESCAPE at {:?} room {:?} → {:?} · last msg {:?}", w.pos(), swarm::quest::manor::room_of(&w),
                        v.iter().map(|a| a.label()).collect::<Vec<_>>(), w.recent.back().map(|m| &m.1));
                    exec.set(v);
                    exec.tick(&w, &mut ss.out);
                }
                None => { println!("{user}: ESCAPED at {:?} ({} s)", w.pos(), t0.elapsed().as_secs()); break; }
            }
        } else {
            match quest::plan(&mut run, &w, &rt) {
                Plan::Wait => {}
                Plan::Done => { println!("{user}: {} COMPLETE ({} s)", q.id, t0.elapsed().as_secs()); break; }
                Plan::Stuck(e) => { println!("{user}: STUCK at stage {:?} {:?}: {e}", run.stage, w.pos()); break; }
                Plan::NeedCoins => { println!("{user}: STUCK at stage {:?}: out of coins (rcarmy gets them from the treasury; questbot can't)", run.stage); break; }
                Plan::Act(v) => {
                    let reading = matches!(v.as_slice(), [swarm::exec::Action::Button { .. }]);
                    if !reading && run.stage != last_stage {
                        println!("{user}: stage {:?} ({}) at {:?} → {:?}", run.stage,
                            run.stage.and_then(|s| db.quests[q.id].stages.get(s)).map(|s| s.cond.as_str()).unwrap_or("?"), w.pos(), run.last);
                        last_stage = run.stage;
                    }
                    if probe && !reading { println!("{user}: probe: next {} actions: {:?}", v.len(), v.iter().map(|a| a.label()).collect::<Vec<_>>()); break; }
                    exec.set(v);
                    exec.tick(&w, &mut ss.out);
                }
            }
        }
        if ss.out.buf.len() > before { ss.flush().await?; }
    }
    ss.out.logout(); ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    Ok(())
}
