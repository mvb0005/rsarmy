//! Farm-run test (docs/factions/features/farming.md, F1 exit: "a Greenwarden bot completes ten full farm runs
//! unattended, reading only what a client is sent"). TEST WORLD ONLY (tw-farming): setup uses staff cheats.
//!   scripts/testworld.sh forward farming &   (web 18928, game 53634)
//!   cargo run --release --bin farmingrun -- [--bots 1] [--runs 10] [--port 53634 --web-port 18928]
//! Each bot is a Woodcutter at the Falador trees running the real `task::gather` loop between runs and the real
//! `task::farming` cycle (the same calls `fleet::plan` makes for a Woodcutter), through the real `Exec` and web walking.
//! Setup cheats (once, at login): an axe, coins for Sarah's tools, seeds, compost and plant cures (cheats on for stats,
//! coins and seeds, per the brief). The bot itself sends no cheat. The harness owns the clock: while a bot chops with
//! nothing due, it ages that bot's patches with `~farmadvance` to its next due minute and moves the bot's clock
//! (`farming::State::skew`) by the same amount, so the bot's own due-time arithmetic is what decides each run.
use anyhow::{Context, Result};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use swarm::claims::Claims;
use swarm::exec::{Action, Cond, Exec, Status};
use swarm::net::{self, Endpoint, Session};
use swarm::task::farming::{self, Spec, State};
use swarm::task::gather::{self, Full, Gather, Source};
use swarm::world::{Region, World};
use tokio::io::AsyncReadExt;

/// the Falador trees the test Woodcutters chop: fleet-sites.json trees_normal within view of the patches
/// (farming::WATCH_RADIUS of the leprechaun: a disease is seen at its tick and cured before the next)
fn trees(root: &str, at: [i32; 2], radius: i32) -> Result<Vec<(u16, i32, i32)>> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}/data/fleet-sites.json"))?)?;
    let s = v["sites"].as_array().context("sites")?.iter().find(|s| s["name"] == "trees_normal").context("trees_normal")?;
    Ok(s["locs"].as_array().unwrap().iter().map(|l| (l[0].as_u64().unwrap() as u16, l[1].as_i64().unwrap() as i32, l[2].as_i64().unwrap() as i32))
        .filter(|l| (l.1 - at[0]).abs().max((l.2 - at[1]).abs()) <= radius).collect())
}

fn wall_min() -> i64 { (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() / 60) as i64 }

#[derive(Default, Debug, Clone)]
struct Tally { runs: u32, harvests: [u32; 3], plants: [u32; 3], cures: u32, cleared: u32, ticks: Vec<u64>, fails: u32,
    /// the bot's own stale-view counters (farming::State: STALEVIEW refusals, refusals that came with a new view, ops never answered)
    stale: u32, races: u32, unanswered: u32, dups: u32,
    /// ~farmcheck after each run: patches checked, the server's sent view behind its state, this client's loc != the sent view
    checked: u32, server_stale: u32, client_diff: u32 }

async fn bot(name: String, ep: Endpoint, runs: u32, kit: bool, thief: bool, disease: bool, trees_on: bool, nest: bool, trees: Arc<Vec<(u16, i32, i32)>>, claims: Arc<Mutex<Claims>>, tally: Arc<Mutex<Vec<(String, Tally)>>>) -> Result<()> {
    let d = farming::data().context("bots/data/farming.json")?;
    let (stream, enc, dec) = net::connect(&ep, &name, "rsarmy-rc").await?;
    let mut ss = Session::new(stream, enc, dec);
    let mut w = World::default();
    let mut rbuf = vec![0u8; 65536];
    let mut ex = Exec::new(Default::default(), Default::default());
    let mut tut = Exec::new(Default::default(), Default::default());
    let mut fst = State::default();
    let mut gst = gather::State::default();
    let mut t = Tally::default();
    let setup: Vec<String> = vec!["setstat farming 30".into(), "give bronze_axe 1".into(), "give coins 300".into(), "give obj377_5318 90".into(), "give obj377_5096 15".into(),
        "give obj377_5291 15".into(), "give obj377_6032 30".into(), "give obj377_6036 10".into(), "tele 0,47,51,45,45".into()];
    // --kit (the density run): the tools by cheat too, so 25 bots don't empty Sarah's 10-stock shelves first
    let mut setup = setup;
    // --thief: no seeds by cheat; Thieving 45, so the bot's own seed step pickpockets the Draynor Master Farmer
    if thief { setup.retain(|c| !c.starts_with("give obj377_5318") && !c.starts_with("give obj377_5096") && !c.starts_with("give obj377_5291")); setup.insert(0, "setstat thieving 45".into()); setup.insert(0, "setstat hitpoints 40".into()); }
    // --trees (F2): oak saplings and secateurs, Woodcutting for the oak; the run plants Falador Park's tree patch
    // --nest: no seeds or compost; a plant pot, trowel, rake and full can, Woodcutting 99 and a rune axe: the bot chops
    // until a bird's nest falls, searches it, and grows a tree seed from it into a sapling (no cheats after setup)
    if nest {
        setup = vec!["give rune_axe 1".into(), "give obj377_5350 1".into(), "give obj377_5325 1".into(), "give obj377_5341 1".into(),
                     "give obj377_5340 1".into(), "setstat woodcutting 99".into(), "setstat farming 75".into(), "tele 0,47,51,45,45".into()];
    }
    // (first: the compost and cures fill the pack)
    if trees_on {
        for c in ["setstat woodcutting 30", "give obj377_5370 2", "give obj377_5329 1"] { setup.insert(0, c.to_string()); }
        // room for them: 20 compost, not 30 (a full pack can't rake: the weeds need a slot)
        for c in setup.iter_mut() {
            if c == "give obj377_6032 30" { *c = "give obj377_6032 8".into(); }
            if c == "give obj377_6036 10" { *c = "give obj377_6036 4".into(); }
        }
    }
    if kit { for t in ["obj377_5341", "obj377_5343", "spade", "obj377_5340"] { setup.insert(0, format!("give {t} 1")); } }
    // the stat cheats last: each opens a level-up box, and a give sent while one is open was lost (with --kit --trees the
    // flower and herb seeds, or the potatoes, never arrived)
    let (stats, mut rest): (Vec<String>, Vec<String>) = setup.into_iter().partition(|c| c.starts_with("setstat"));
    rest.retain(|c| !c.starts_with("tele"));
    let setup: Vec<String> = rest.into_iter().chain(stats).chain(std::iter::once("tele 0,47,51,45,45".to_string())).collect();
    let (mut ci, mut next) = (0usize, Instant::now() + Duration::from_secs(2));
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let mut chop_since: Option<Instant> = None;
    let mut emptied = false;
    let mut had_items = false;
    let mut kit_told = false;
    let (mut nest_q, mut logs_seen) = (0u64, 0usize);
    let mut regive = 0;
    let mut axe_had = 0u32;
    // the ~farmcheck in flight: (msg_seq before it, when sent)
    let mut check: Option<(u64, Instant)> = None;
    let mut finishing = false;
    // --disease: once per run cycle, while the bot chops, the harness makes a growing crop diseased (~farmdisease); the
    // bot must see it in its view and come back to cure it before the next growth tick kills it
    let mut sick_sent = false;
    let mut sick_seq: Option<u64> = None;
    // after a disease the harness's clock waits (up to 90 s) for the bot to notice: on the wall clock an allotment
    // dies 10 minutes later, a herb 20, while the harness ages a tick every 10 s
    let mut hold: Option<Instant> = None;
    // minutes the harness aged the patches since the last run (a disease waits for a crop past its first stage)
    let mut aged: i64 = 0;
    let t0 = Instant::now();
    let keep: Vec<u16> = vec![1351, 1359, swarm::ids::COINS];
    let mut g = Gather { task: "wc", source: Source::Locs { locs: trees.to_vec(), per: 2, home: None }, full: Full::Drop { keep: keep.iter().copied().chain(d.kit()).collect(), process: None } };
    // a tree the bot "can't reach" (behind the farm's fences) is dropped from its list
    let mut unreachable: Vec<(i32, i32)> = vec![];
    loop {
        tokio::select! {
            _ = keepalive.tick() => { ss.out.keepalive(); ss.flush().await?; continue; }
            r = ss.stream.read(&mut rbuf) => {
                let n = r?; anyhow::ensure!(n > 0, "{name}: server closed the connection");
                ss.frames.push(&rbuf[..n]);
                while let Some(f) = ss.frames.next()? { w.on_frame(f.opcode, &f.body); }
                // the lost-axe hunt (b0, 2026-11-28: its bronze axe left slot 7 after run 3): name what was running
                let axe = w.inv.count(1351) + w.inv.count(1359);
                if emptied && axe_had > 0 && axe == 0 {
                    println!("{name}: AXE LOST during {} (on_run {}) at {:?}; slots {:?}; last messages {:?}", ex.describe(), fst.on_run, w.pos(),
                        w.inv.slots.iter().map(|s| s.map(|(o, _)| o)).collect::<Vec<_>>(), w.recent.iter().rev().take(8).map(|(_, m)| m.clone()).collect::<Vec<_>>());
                }
                axe_had = axe;
            }
        }
        anyhow::ensure!(t0.elapsed() < Duration::from_secs(3 * 3600), "{name}: timed out after 3 h ({} runs)", t.runs);
        if w.pos().is_none() { continue; }
        let before = ss.out.buf.len();
        if w.region() == Region::TutorialIsland {
            if !tut.busy() {
                tut.set(vec![Action::AcceptDesign, Action::OpNpc { op: 1, ntype: swarm::ids::NPC_GUIDE, until: Cond::NotRegion(Region::TutorialIsland), timeout: 30 },
                             Action::Dialog { choices: vec![], until: Cond::NotRegion(Region::TutorialIsland), timeout: 60 }]);
            }
            let _ = tut.tick(&w, &mut ss.out);
            if ss.out.buf.len() > before { ss.flush().await?; }
            continue;
        }
        // the tutorial's starter pack out first: with it, the setup's gives overflowed the pack under --kit --trees and
        // the flower and herb seeds never arrived (only potatoes were planted)
        if !emptied {
            // one drop per think (the server takes one inventory op a tick), until the pack is empty
            if Instant::now() < next { continue; }
            match w.inv.slots.iter().enumerate().find_map(|(i, s)| s.map(|(o, _)| (i, o))) {
                Some((i, o)) => { had_items = true; ss.out.drop_slot(o, i); ss.flush().await?; next = Instant::now() + Duration::from_millis(700); }
                // (the starter pack arrives a moment after login: an empty pack counts only after it had something in it)
                None if had_items || t0.elapsed() > Duration::from_secs(20) => { emptied = true; next = Instant::now(); }
                None => {}
            }
            continue;
        }
        if ci < setup.len() {
            if Instant::now() >= next { ss.out.cheat(&setup[ci]); ci += 1; next = Instant::now() + Duration::from_millis(700); ss.flush().await?; }
            continue;
        }
        if Instant::now() < next + Duration::from_secs(2) { continue; }
        // a give lost on the way (seen: whole stacks missing after setup) is sent again, up to 3 rounds
        if regive < 3 {
            let want: Vec<(String, u16, u32)> = setup.iter().filter_map(|c| {
                let mut it = c.split(' ');
                if it.next() != Some("give") { return None; }
                let (nm, n) = (it.next()?, it.next()?.parse::<u32>().ok()?);
                let id = match nm { "obj377_5318" => d.crop("potato")?.seed, "obj377_5096" => d.crop("marigold")?.seed, "obj377_5291" => d.crop("guam")?.seed,
                    "obj377_6032" => d.objs.compost, "obj377_6036" => d.objs.cure, "rune_axe" => 1359, "bronze_axe" => 1351,
                    "obj377_5350" => d.pot, "obj377_5325" => d.objs.trowel, "obj377_5341" => d.objs.rake, "obj377_5340" => d.objs.cans[8],
                    "obj377_5370" => d.trees[0].sapling, "obj377_5329" => d.objs.secateurs, _ => return None };
                Some((c.clone(), id, n))
            }).collect();
            let lost: Vec<String> = want.iter().filter(|(_, id, n)| w.inv.count(*id) < (*n).min(1)).map(|(c, _, _)| c.clone()).collect();
            regive += 1;
            if !lost.is_empty() {
                println!("{name}: setup: sending again {lost:?}");
                for c in lost { ss.out.cheat(&c); ss.flush().await?; tokio::time::sleep(Duration::from_millis(700)).await; }
                next = Instant::now();
                continue;
            }
        }
        if !kit_told {
            kit_told = true;
            let n = |c: &str| d.crop(c).map_or(0, |c| w.inv.count(c.seed));
            println!("{name}: kit: {} slots used; seeds potato {} marigold {} guam {}; cures {}", w.inv.used(), n("potato"), n("marigold"), n("guam"), w.inv.count(d.objs.cure));
            println!("{name}: kit: setup sent {:?}; last messages {:?}", setup, w.recent.iter().rev().take(12).map(|(_, m)| m.clone()).collect::<Vec<_>>());
        }
        // a stray box (a level-up) while idle
        if !ex.busy() && w.chat.is_some() { ss.out.resume(); w.chat = None; ss.flush().await?; continue; }
        // ~farmcheck's answer: each patch's sent view vs its state (server), and vs the loc this client holds
        if let Some((seq, at)) = check {
            // compared the moment the five answers are in (a growth tick 2 s later would move the client on)
            let answers = w.recent.iter().filter(|(q, m)| *q > seq && m.starts_with("farmcheck ")).count();
            if answers >= 5 || at.elapsed() > Duration::from_millis(5000) {
                for (_, m) in w.recent.iter().filter(|(q, _)| *q > seq) {
                    let f: Vec<&str> = m.split(' ').collect();
                    if f.len() != 7 || f[0] != "farmcheck" { continue; }
                    let (x, z, id): (i32, i32, i64) = (f[3].parse().unwrap_or(0), f[4].parse().unwrap_or(0), f[5].parse().unwrap_or(-1));
                    let mine = w.loc_changed(x, z);
                    t.checked += 1;
                    if f[2] != "ok" { t.server_stale += 1; println!("{name}: CHECK patch {} server STALE: {m}", f[1]); }
                    if mine.is_some() && mine.map(|v| v as i64) != Some(id) { t.client_diff += 1; println!("{name}: CHECK patch {} client holds {mine:?}, server sent {id}: {m}", f[1]); }
                }
                check = None;
            }
        }
        for e in fst.events.drain(..) { println!("{name}: {e}"); }
        // the last run's check is in: done (before the planner can start another run)
        if finishing && check.is_none() { println!("{name}: DONE {} runs", t.runs); ss.out.logout(); ss.flush().await?; return Ok(()); }
        let now = wall_min() + fst.skew;
        let sp = Spec { site: "falador", now, keep: &keep };
        // one think per frame batch: the executor, then (idle) the planner on the same frame
        for _ in 0..2 {
            match ex.tick(&w, &mut ss.out) {
                Status::Failed(f) => {
                    t.fails += 1;
                    println!("{name}: FAIL {f} (farming {}; last msgs {:?})", fst.on_run, w.recent.iter().rev().take(3).map(|(_, m)| m.as_str()).collect::<Vec<_>>());
                    if fst.on_run { farming::on_fail(&mut fst, &w); } else {
                        let _ = gather::on_fail(&name, &f, &mut gst);
                        if w.recent.back().is_some_and(|(_, m)| m.contains("can't reach")) {
                            if let Some((x, z)) = f.split(" at ").nth(1).and_then(|r| r.split(':').next()).and_then(|r| r.split_once(',')).and_then(|(x, z)| Some((x.trim().parse().ok()?, z.trim().parse().ok()?))) {
                                unreachable.push((x, z));
                                g.source = Source::Locs { locs: trees.iter().copied().filter(|t| !unreachable.contains(&(t.1, t.2))).collect(), per: 2, home: None };
                            }
                        }
                    }
                }
                Status::Done => { if !fst.on_run { gather::on_done(&w, &mut gst); } }
                _ => {}
            }
            if ex.busy() { break; }
            if nest {
                // the nest proof: nests, then the sapling, else chop
                for (q, m) in w.recent.iter().filter(|(q, m)| *q > nest_q && (m.contains("nest") || m.contains("seed") || m.contains("sapling") || m.contains("plant pot"))) {
                    println!("{name}: NEST msg {q}: {m} ({:.0} s)", t0.elapsed().as_secs_f64());
                }
                nest_q = w.msg_seq;
                logs_seen = w.recent.iter().filter(|(_, m)| m.starts_with("You get some")).count();
                let _ = logs_seen;
                if let Some(t) = d.trees.iter().chain(&d.fruit_trees).find(|t| w.has(t.sapling)) {
                    println!("{name}: NEST PASS: a {} sapling from a nest's seed after {:.0} s", t.name, t0.elapsed().as_secs_f64());
                    ss.out.logout(); ss.flush().await?;
                    return Ok(());
                }
                let sp = Spec { site: "falador", now: wall_min(), keep: &keep };
                let v = farming::nest_step(d, &w).or_else(|| farming::sapling_step(d, &sp, &w))
                    .unwrap_or_else(|| gather::step(&g, &name, &w, &mut gst, &mut claims.lock().unwrap()));
                ex.set(v);
                if ex.busy() { let _ = ex.tick(&w, &mut ss.out); }
                break;
            }
            let was = fst.on_run;
            match farming::step(d, &sp, &w, &mut fst) {
                Some(v) => { chop_since = None; hold = None; ex.set(v); }
                None => {
                    if let Some(r) = fst.report.take() {
                        println!("{name}: {r}");
                        if was && r.starts_with("RATE") {
                            t.runs += 1;
                            for (k, ty) in ["allotment", "flower", "herb"].iter().enumerate() {
                                t.harvests[k] += fst_count(&r, "harvested", ty, d);
                                t.plants[k] += fst_count(&r, "planted", ty, d);
                            }
                            t.cures += r.matches("cured").count() as u32;
                            t.cleared += r.matches("cleared dead").count() as u32;
                            if let Some(n) = r.split(": ").nth(1).and_then(|x| x.split(' ').next()).and_then(|x| x.parse().ok()) { t.ticks.push(n); }
                            (t.stale, t.races, t.unanswered, t.dups) = (fst.stale, fst.races, fst.unanswered, fst.dups);
                            // the harness's check (not the bot's): the views at the site against the server's state
                            check = Some((w.msg_seq, Instant::now()));
                            sick_sent = false;
                            aged = 0;
                            ss.out.cheat("~farmcheck");
                            tally.lock().unwrap().retain(|(n, _)| n != &name);
                            tally.lock().unwrap().push((name.clone(), t.clone()));
                            if t.runs >= runs { finishing = true; }
                        }
                    }
                    // back at the trees: the Woodcutter's own loop
                    let v = gather::step(&g, &name, &w, &mut gst, &mut claims.lock().unwrap());
                    ex.set(v);

                    // the harness's clock: every 10 s of chopping with nothing due, age the patches by one 5-minute
                    // growth tick toward the next due minute (a tick at a time, so a disease shows before the crop dies,
                    // as it would on the wall clock while the bot chops within view)
                    let since = *chop_since.get_or_insert_with(Instant::now);
                    if let Some(q) = sick_seq {
                        if w.msg_since(q, "can't be diseased now") { sick_sent = false; sick_seq = None; hold = None; aged = 0; }
                        else if w.msg_since(q, "is diseased") {
                            sick_seq = None;
                            let seen: Vec<String> = d.sites["falador"].patches.iter().map(|p| {
                                let id = p.tiles.iter().find_map(|t| w.loc_changed_shape(t[0], t[1], 10));
                                format!("{}={:?}", p.label, id.and_then(|i| d.shows(i)).map(|s| s.kind.clone()))
                            }).collect();
                            println!("{name}: harness: diseased; the bot at {:?} sees {}", w.pos(), seen.join(" "));
                        }
                    }
                    if disease && !sick_sent && aged >= 10 && since.elapsed() > Duration::from_secs(5) {
                        // the first patch growing (planted, not yet due) by the bot's own memory: patch ids are the site's order
                        if let Some(i) = fst.mem.iter().position(|m| m.crop.is_some() && m.due.is_some_and(|t| t > now + 5)) {
                            let pid = d.sites["falador"].patches[i].patch;
                            println!("{name}: harness: ~farmdisease {pid} ({})", d.sites["falador"].patches[i].label);
                            ss.out.cheat(&format!("~farmdisease {pid}"));
                            // the cheat refuses a crop in its first stage (as the real roll): try again after the next tick
                            sick_sent = true;
                            sick_seq = Some(w.msg_seq);
                            hold = Some(Instant::now());
                            chop_since = None;
                        }
                    }
                    if hold.is_some_and(|h| h.elapsed() > Duration::from_secs(90)) { hold = None; }
                    if since.elapsed() > Duration::from_secs(10) && hold.is_none() {
                        if let Some(due) = fst.next_due().filter(|t| *t > now) {
                            let n = (due - now).min(5);
                            ss.out.cheat(&format!("~farmadvance {n}"));
                            if trees_on { ss.out.cheat(&format!("~farmtreeadvance {n}")); }
                            fst.skew += n;
                            aged += n;
                            chop_since = None;
                        }
                    }
                }
            }
            if ex.busy() { let _ = ex.tick(&w, &mut ss.out); }
            break;
        }
        if ss.out.buf.len() > before { ss.flush().await?; }
    }
}

/// how many of a report's `what` entries were for a patch of this type ("harvested potato (north-west)")
fn fst_count(r: &str, what: &str, ty: &str, d: &farming::Data) -> u32 {
    let labels: Vec<&str> = d.sites["falador"].patches.iter().filter(|p| p.ptype == ty).map(|p| p.label.as_str()).collect();
    let r = r.split(" · next due").next().unwrap_or(r);
    r.split(", ").filter(|e| e.contains(what) && labels.iter().any(|l| e.ends_with(&format!("({l})")))).count() as u32
}

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port, mut key) = ("127.0.0.1".to_string(), 53634u16, 18928u16, format!("{root}/keys/login-rsa.json"));
    let (mut kit, mut thief, mut disease, mut trees_on, mut nest) = (false, false, false, false, false);
    let (mut n, mut runs, mut prefix) = (1usize, 10u32, format!("frun{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs() % 10000));
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?, "--key" => key = v()?,
            "--bots" => n = v()?.parse()?, "--kit" => kit = true, "--disease" => disease = true, "--trees" => trees_on = true, "--nest" => nest = true, "--thief" => thief = true, "--runs" => runs = v()?.parse()?, "--prefix" => prefix = v()?,
            _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "refusing to run against world-0's port (43594): farmingrun uses cheats");
    swarm::webwalk::service::Service::get().context("no webwalk data (scripts/gen-webwalk.sh)")?;
    let d = farming::data().context("farming.json")?;
    // --nest: the wider Falador trees (no crops to watch; more trees, more logs, more nests)
    let radius = if std::env::args().any(|a| a == "--nest") { 30 } else { farming::WATCH_RADIUS };
    let trees = Arc::new(trees(root, d.sites["falador"].leprechaun, radius)?);
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    let claims = Arc::new(Mutex::new(Claims::default()));
    let tally = Arc::new(Mutex::new(vec![]));
    let mut hs = vec![];
    for i in 0..n {
        let (name, ep, trees, claims, tally) = (format!("{prefix}b{i}"), ep.clone(), trees.clone(), claims.clone(), tally.clone());
        hs.push(tokio::spawn(async move { let r = bot(name.clone(), ep, runs, kit, thief, disease, trees_on, nest, trees, claims, tally).await; if let Err(e) = &r { println!("{name}: ERROR {e:#}"); } r }));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    let mut ok = 0;
    for h in hs { if matches!(h.await, Ok(Ok(()))) { ok += 1; } }
    let t = tally.lock().unwrap();
    let mut all_ticks: Vec<u64> = t.iter().flat_map(|(_, x)| x.ticks.clone()).collect();
    all_ticks.sort();
    for (nm, x) in t.iter() { println!("TALLY {nm}: {} runs, harvests allotment/flower/herb {:?}, plantings {:?}, cures {}, dead cleared {}, fails {}, stale {} races {} unanswered {}, farmcheck {} (server stale {}, client diff {})", x.runs, x.harvests, x.plants, x.cures, x.cleared, x.fails, x.stale, x.races, x.unanswered, x.checked, x.server_stale, x.client_diff); }
    let sum = |f: fn(&Tally) -> u32| t.iter().map(|(_, x)| f(x)).sum::<u32>();
    println!("VIEWS STALEVIEW fallback {} · unanswered {} · boundary races {} · resends refused {} · farmcheck {} patches: server stale {}, client diff {} · cures {} · dead cleared {}",
        sum(|x| x.stale), sum(|x| x.unanswered), sum(|x| x.races), sum(|x| x.dups), sum(|x| x.checked), sum(|x| x.server_stale), sum(|x| x.client_diff), sum(|x| x.cures), sum(|x| x.cleared));
    println!("SUMMARY {ok}/{n} bots finished {runs} runs; ticks at the site per run: median {} max {}", all_ticks.get(all_ticks.len() / 2).copied().unwrap_or(0), all_ticks.last().copied().unwrap_or(0));
    anyhow::ensure!(ok == n, "FAIL: {} bots did not finish", n - ok);
    println!("FARMRUN PASS");
    Ok(())
}
