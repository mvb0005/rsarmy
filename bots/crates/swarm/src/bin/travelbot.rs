//! Web walking test bot: one account travels to a goal with `Action::Travel`'s runtime (swarm::travel: cached render
//! → tick timeline), logging the schedule against what the server did. With setup cheats (`--tele`, `--cheats`) it is
//! LOCAL ENGINE ONLY (staff cheats a production=false world grants); it refuses the cluster's world port then.
//!   travelbot --port 53594 --web-port 18888 --user wwtest1 [--tele L,X,Z] [--cheats "give coins 100|setstat magic 50"] --to L,X,Z[,R] [--to …]
use anyhow::{Context, Result};
use std::time::{Duration, Instant};
use swarm::exec::Status;
use swarm::net::{self, Endpoint, Session};
use swarm::webwalk::render::Goal;
use swarm::world::World;
use tokio::io::AsyncReadExt;

fn p(s: &str) -> Result<Vec<i32>> { s.split(',').map(|x| x.trim().parse::<i32>().map_err(Into::into)).collect() }

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port, mut key) = ("127.0.0.1".to_string(), 53594u16, 18888u16, format!("{root}/keys/login-rsa.json"));
    let (mut user, mut tele, mut cheats, mut goals) = ("wwtest1".to_string(), None::<Vec<i32>>, vec![], vec![]);
    let mut route: Option<String> = None;
    // --take L,X,Z,OBJ: travel to where the server lets us take that stack (quest::obj_reach), then take it
    let mut take: Option<(u8, i32, i32, u16)> = None;
    // --op ID,X,Z,OP,MSG (repeatable): after the trips, op these locs in order through the executor, each done on a game
    // message containing MSG (manor secret door / lever / ladders: quest/haunted.rs), then print where we stand
    let mut ops: Vec<swarm::exec::Action> = vec![];
    let mut ops_end: Option<u64> = None;
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?, "--key" => key = v()?, "--user" => user = v()?,
            "--tele" => tele = Some(p(&v()?)?),
            // A/B: walk this named route with the old executor (Action::Route) instead of Travel
            "--route" => route = Some(v()?),
            "--cheats" => cheats = v()?.split('|').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect(),
            "--op" => {
                let a = v()?; let f: Vec<&str> = a.splitn(5, ',').collect();
                anyhow::ensure!(f.len() == 5, "--op ID,X,Z,OP,MSG");
                let msg: &'static str = Box::leak(f[4].to_string().into_boxed_str());
                ops.push(swarm::exec::Action::OpLoc { op: f[3].parse()?, id: f[0].parse()?, x: f[1].parse()?, z: f[2].parse()?, until: swarm::exec::Cond::Msg(msg), timeout: 30, resend: 10 });
            }
            "--take" => { let g = p(&v()?)?; anyhow::ensure!(g.len() == 4, "--take L,X,Z,OBJ"); take = Some((g[0] as u8, g[1], g[2], g[3] as u16)); goals.push(swarm::quest::obj_reach(g[0] as u8, g[1], g[2])); }
            "--to" => { let g = p(&v()?)?; anyhow::ensure!(g.len() >= 3, "--to L,X,Z[,R]"); goals.push(Goal::near(g[0] as u8, g[1], g[2], *g.get(3).unwrap_or(&1))); }
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    if route.is_some() && goals.is_empty() { goals.push(Goal::near(0, 0, 0, 0)); }
    anyhow::ensure!(!goals.is_empty(), "--to L,X,Z[,R]");
    let rt = std::sync::Arc::new({ let mut r = swarm::routes::load(&format!("{root}/data/routes.json"))?; r.extend(swarm::routes::load(&format!("{root}/data/fleet-routes.json"))?); r });
    let ap = std::sync::Arc::new(swarm::routes::load_approach(&format!("{root}/data/routes.json"))?);
    let mut old = swarm::exec::Exec::new(rt.clone(), ap);
    let mut old_start: Option<u64> = None;
    anyhow::ensure!(port != 43594 || (tele.is_none() && cheats.is_empty()), "refusing setup cheats against the cluster's world port (43594)");
    if let Some(t) = &tele { cheats.insert(0, format!("tele {},{},{},{},{}", t[0], t[1] >> 6, t[2] >> 6, t[1] & 63, t[2] & 63)); }
    swarm::webwalk::service::Service::get().context("no webwalk data (scripts/gen-webwalk.sh)")?;
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    let (stream, enc, dec) = net::connect(&ep, &user, "rsarmy-rc").await?;
    let mut ss = Session::new(stream, enc, dec);
    let mut w = World::default();
    let mut rbuf = vec![0u8; 32768];
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let t0 = Instant::now();
    let (mut ci, mut next_cheat) = (0usize, Instant::now() + Duration::from_secs(3));
    let mut gi = 0usize;
    let mut st: Option<swarm::travel::State> = None;
    let mut running = true;
    let mut settle: Option<Instant> = None;
    // a fresh account starts on Tutorial Island: accept the design, talk to the guide (the army's own first steps)
    let mut tut = swarm::exec::Exec::new(Default::default(), Default::default());
    let mut taker: Option<swarm::exec::Exec> = None;
    loop {
        tokio::select! {
            _ = keepalive.tick() => { ss.out.keepalive(); ss.flush().await?; continue; }
            r = ss.stream.read(&mut rbuf) => {
                let n = r?; anyhow::ensure!(n > 0, "server closed the connection");
                ss.frames.push(&rbuf[..n]);
                while let Some(f) = ss.frames.next()? { w.on_frame(f.opcode, &f.body); }
            }
        }
        anyhow::ensure!(t0.elapsed() < Duration::from_secs(1800), "timed out");
        if w.pos().is_none() { continue; }
        if w.region() == swarm::world::Region::TutorialIsland {
            if !tut.busy() {
                use swarm::exec::{Action, Cond};
                tut.set(vec![Action::AcceptDesign, Action::OpNpc { op: 1, ntype: swarm::ids::NPC_GUIDE, until: Cond::NotRegion(swarm::world::Region::TutorialIsland), timeout: 30 },
                             Action::Dialog { choices: vec![], until: Cond::NotRegion(swarm::world::Region::TutorialIsland), timeout: 60 }]);
            }
            let before = ss.out.buf.len();
            let _ = tut.tick(&w, &mut ss.out);
            if ss.out.buf.len() > before { ss.flush().await?; }
            continue;
        }
        // setup cheats, one per 700 ms, then wait 2 s for the teleport to settle
        if ci < cheats.len() {
            if Instant::now() >= next_cheat { println!("{user}: ::{}", cheats[ci]); ss.out.cheat(&cheats[ci]); ci += 1; next_cheat = Instant::now() + Duration::from_millis(700); ss.flush().await?; }
            continue;
        }
        if *settle.get_or_insert_with(|| Instant::now() + Duration::from_secs(2)) > Instant::now() { continue; }
        // stray boxes (level-ups, the welcome) only before a trip: during one the timeline reads its own dialogs
        if st.is_none() && w.chat.is_some() { ss.out.resume(); w.chat = None; ss.flush().await?; continue; }
        if w.run_energy < 10 { running = false; } else if w.run_energy >= 40 { running = true; }
        if let Some(r) = &route {
            if old_start.is_none() { old_start = Some(w.frames); old.set(vec![swarm::exec::Action::Route(r.clone())]); println!("{user}: at {:?} energy {}% → route {r} (frame {})", w.pos(), w.run_energy, w.frames); }
            let before = ss.out.buf.len();
            match old.tick(&w, &mut ss.out) {
                Status::Done => { println!("OLD {user}: route {r}: {} ticks", w.frames - old_start.unwrap()); break; }
                Status::Failed(e) => { println!("OLD {user}: FAILED {e}"); break; }
                _ => {}
            }
            if ss.out.buf.len() > before { ss.flush().await?; }
            continue;
        }
        if let Some(ex) = taker.as_mut() {
            let (_, x, z, obj) = take.unwrap();
            let before = ss.out.buf.len();
            match ex.tick(&w, &mut ss.out) {
                // --op list: Done is per action; report once the whole list ran and the last walk-through landed
                Status::Done | Status::Idle if obj == 0 => {
                    if ex.busy() { continue; }
                    let end = *ops_end.get_or_insert(w.frames + 4);
                    if w.frames < end { continue; }
                    let msgs: Vec<&str> = w.recent.iter().rev().take(4).map(|(_, m)| m.as_str()).collect();
                    println!("OPS {user}: done at {:?} (last msgs {msgs:?})", w.pos());
                    break;
                }
                Status::Done | Status::Idle => {
                    let msgs: Vec<&str> = w.recent.iter().rev().take(3).map(|(_, m)| m.as_str()).collect();
                    println!("TAKE {user}: {obj} at {x},{z} from {:?}: {} (last msgs {msgs:?})", w.pos(), if w.has(obj) { "TAKEN" } else { "not in the inventory" });
                    break;
                }
                Status::Failed(e) => { println!("{} {user}: FAILED {e} at {:?}", if obj == 0 { "OPS" } else { "TAKE" }, w.pos()); break; }
                Status::Running => {}
            }
            if ss.out.buf.len() > before { ss.flush().await?; }
            continue;
        }
        let goal = &goals[gi];
        let s = st.get_or_insert_with(|| { let c = swarm::webwalk::graph::Caps::of(&w); println!("{user}: at {:?} energy {}% coins {} hp {} combat {} fragile {} → {} (frame {})", w.pos(), w.run_energy, c.coins, c.hp, c.combat, c.fragile, goal.key(), w.frames); Default::default() });
        let before = ss.out.buf.len();
        match swarm::travel::tick(s, &user, goal, &w, &mut ss.out, running, std::env::var("WEBWALK_FAST").is_ok()) {
            Status::Running | Status::Idle => {}
            Status::Done => {
                println!("{}", s.last_line.clone().unwrap_or_else(|| "arrived (no trip needed)".into()));
                // what the danger layer let through: hitpoints now / base, combat level
                println!("{user}: hp {}/{} combat {}", w.level(3), w.base_level(3), w.combat_level());
                st = None; settle = None; gi += 1;
                if gi >= goals.len() {
                    if !ops.is_empty() {
                        let mut ex = swarm::exec::Exec::new(rt.clone(), Default::default());
                        ex.set(std::mem::take(&mut ops));
                        taker = Some(ex);
                        take = Some((0, 0, 0, 0)); // the ops run in the taker loop below
                        continue;
                    }
                    let Some((_, x, z, obj)) = take else { break };
                    println!("TAKE {user}: stack visible at {x},{z}: {}", w.objs.get(&(x, z)).is_some_and(|v| v.iter().any(|(o, _)| *o == obj)));
                    let mut ex = swarm::exec::Exec::new(rt.clone(), Default::default());
                    ex.set(vec![swarm::exec::Action::TakeObj { x, z, obj, timeout: 30 }]);
                    taker = Some(ex);
                }
            }
            Status::Failed(e) => {
                let msgs: Vec<&str> = w.recent.iter().rev().take(5).map(|(_, m)| m.as_str()).collect();
                println!("{user}: FAILED {e} at {:?}; last game messages {msgs:?}", w.pos()); break;
            }
        }
        if ss.out.buf.len() > before { ss.flush().await?; }
    }
    if let Some(svc) = swarm::webwalk::service::Service::get() { let (r, h, j, n) = svc.counters(); println!("cache: {r} renders, {h} hits, {j} joins, {n} cached"); }
    ss.out.logout(); ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    Ok(())
}
