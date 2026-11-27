//! Slayer end-to-end test (Season 1: Vannaka + Wilderness Slayer with Krystilia). TEST WORLD ONLY (cheats).
//!   scripts/testworld.sh forward slayer &   slayertest --port 53644 --web-port 18938 [--name N]
//! Part 1 (content): the combat-40 refusal, Krystilia's Slayer-1 refusal, an assignment read from Vannaka's dialogue,
//! the gem's Check count, an off-task kill (no Slayer xp), on-task kills (hitpoints in xp), completion, Krystilia's
//! assignment, and her rule that only Wilderness kills count.
//! Harness shortcut (stated, test-only): after a task is read from the dialogue, `::setvar slayer_task/slayer_count`
//! pins a known task and a small count so the test doesn't need 40-150 kills. The bot never reads these varps.
use anyhow::{Context, Result};
use std::time::Duration;
use swarm::net::{self, Endpoint, Session};
use swarm::world::World;
use tokio::io::AsyncReadExt;

const VANNAKA: u16 = 1361; // npc377_1597 (imported)
const KRYSTILIA: u16 = 1360;
const TURAEL: u16 = 1362; // npc377_70 (imported)
const GEM: u16 = 3894; // obj377_4155 (imported)
const GIANT: u16 = 117;
const AT_VANNAKA: &str = "tele 0,49,154,10,55";
const AT_KRYSTILIA: &str = "tele 0,48,54,38,58";
const AT_PEN: &str = "tele 0,48,153,38,48"; // Edgeville dungeon hill giants (outside the Wilderness)
const AT_WILD_GIANTS: &str = "tele 0,51,57,36,2"; // hill giants at Wilderness level 17
const AT_TURAEL: &str = "tele 0,45,55,51,17"; // inside his Burthorpe house (he stands at 2931,3536)

struct Bot { ss: Session, w: World, rbuf: Vec<u8>, seen: Vec<String> }
impl Bot {
    async fn login(ep: &Endpoint, name: &str) -> Result<Bot> {
        let (stream, enc, dec) = net::connect(ep, name, "rsarmy-rc").await?;
        Ok(Bot { ss: Session::new(stream, enc, dec), w: World::default(), rbuf: vec![0u8; 65536], seen: vec![] })
    }
    async fn pump(&mut self, ms: u64) -> Result<()> {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(ms);
        loop {
            match tokio::time::timeout_at(deadline, self.ss.stream.read(&mut self.rbuf)).await {
                Err(_) => { self.ss.out.keepalive(); self.ss.flush().await?; return Ok(()); }
                Ok(r) => {
                    let n = r?; anyhow::ensure!(n > 0, "server closed the connection");
                    self.ss.frames.push(&self.rbuf[..n]);
                    while let Some(f) = self.ss.frames.next()? { self.w.on_frame(f.opcode, &f.body); }
                }
            }
        }
    }
    async fn cheat(&mut self, c: &str) -> Result<()> { self.ss.out.cheat(c); self.ss.flush().await?; self.pump(700).await }
    fn slayer_xp(&self) -> u32 { self.w.stats.get(&18).map(|s| s.0).unwrap_or(0) }
    fn nearest(&self, ntype: u16) -> Option<u16> {
        let (x, z, _) = self.w.pos().unwrap_or((0, 0, 0));
        self.w.npcs.list.iter().filter(|n| n.ntype == ntype).min_by_key(|n| (n.x - x).abs() + (n.z - z).abs()).map(|n| n.nid)
    }
    /// Talk to the nearest npc of `ntype` and step the dialogue, picking options containing one of `choices`.
    /// Returns everything the chat box showed, joined.
    async fn talk(&mut self, ntype: u16, choices: &[&str]) -> Result<String> {
        let nid = self.nearest(ntype).context("npc not in view")?;
        self.w.chat = None; self.seen.clear();
        self.ss.out.op_npc(1, nid); self.ss.flush().await?;
        let mut idle = 0;
        for _ in 0..60 {
            self.pump(900).await?;
            if let Some(opts) = self.w.choice_options() {
                let pick = opts.iter().find(|(_, t)| choices.iter().any(|c| t.to_lowercase().contains(&c.to_lowercase())));
                let (com, t) = pick.cloned().with_context(|| format!("no option among {choices:?} in {opts:?}"))?;
                self.seen.push(format!("> {t}"));
                self.w.chat = None; self.ss.out.if_button(com); self.ss.flush().await?;
                idle = 0;
            } else if self.w.chat.is_some() {
                let t = self.w.chat_text(); self.seen.push(t);
                self.w.chat = None; self.ss.out.resume(); self.ss.flush().await?;
                idle = 0;
            } else { idle += 1; if idle >= 3 { break; } }
        }
        Ok(self.seen.join(" | "))
    }
    fn slot(&self, obj: u16) -> Option<usize> { self.w.inv.slots.iter().position(|s| matches!(s, Some((o, _)) if *o == obj)) }
    async fn gem_check(&mut self) -> Result<String> {
        let slot = self.slot(GEM).context("no gem")?;
        let n0 = self.w.messages.len();
        self.ss.out.wield_slot(GEM, slot); // OPHELD2 = Check
        self.ss.flush().await?; self.pump(1200).await?;
        Ok(self.w.messages[n0..].join(" / "))
    }
    /// Attack the nearest `ntype` until it dies (it leaves the npc list). Returns the Slayer xp gained.
    async fn kill(&mut self, ntype: u16) -> Result<u32> {
        let nid = self.nearest(ntype).context("no target in view")?;
        let xp0 = self.slayer_xp();
        for _ in 0..80 {
            if !self.w.npcs.list.iter().any(|n| n.nid == nid && n.ntype == ntype) { break; }
            self.ss.out.op_npc(2, nid); self.ss.flush().await?;
            self.pump(1200).await?;
        }
        self.pump(2400).await?; // the death, the drop and the hero's queue
        Ok(self.slayer_xp() - xp0)
    }
}

fn parse_task(text: &str) -> Option<(u32, String)> {
    let i = text.find("Your new task is to kill ")? + "Your new task is to kill ".len();
    let rest = &text[i..];
    let rest = &rest[..rest.find('.')?];
    let (n, name) = rest.split_once(' ')?;
    Some((n.parse().ok()?, name.trim().to_string()))
}

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 53644u16, 18938u16);
    let mut key = format!("{root}/keys/login-rsa.json");
    let mut name = format!("sl{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs() % 100_000_000);
    let (mut prep, mut watch, mut minutes) = (false, None::<String>, 90u64);
    let mut stats = "60,60,55,60,43".to_string();
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?,
            "--key" => key = v()?, "--name" => name = v()?,
            "--prep" => prep = true, "--watch" => watch = Some(v()?), "--minutes" => minutes = v()?.parse()?, "--stats" => stats = v()?, _ => anyhow::bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "refusing to run against the cluster's world port (43594): slayertest uses cheats");
    if let Some(log) = watch { return watch_log(&log, minutes).await; }
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    if prep { return prep_steel(&ep, &name, &stats).await; }
    let mut b = Bot::login(&ep, &name).await?;
    b.pump(2500).await?;
    let mut fails = vec![];
    macro_rules! check { ($c:expr, $($m:tt)*) => {{ let ok = $c; println!("{} {}", if ok { "ok  " } else { "FAIL" }, format!($($m)*)); if !ok { fails.push(format!($($m)*)); } }} }

    for c in ["setvar tutorial 1000", AT_VANNAKA] { b.cheat(c).await?; }
    // relog: the side tabs open only once the tutorial is done (see teleothertest)
    b.ss.out.logout(); b.ss.flush().await?; tokio::time::sleep(Duration::from_secs(3)).await;
    b = Bot::login(&ep, &name).await?; b.pump(2500).await?;

    // 1. combat 3: Vannaka refuses
    let t = b.talk(VANNAKA, &["another assignment"]).await?;
    check!(t.contains("too weak"), "combat {} refused by Vannaka: {t}", b.w.combat_level());

    // 2. Slayer 1: Krystilia refuses
    b.cheat(AT_KRYSTILIA).await?; b.pump(1200).await?;
    println!("at {:?}; Krystilia {:?}", b.w.pos(), b.w.npcs.list.iter().filter(|n| n.ntype == KRYSTILIA).map(|n| (n.nid, n.x, n.z)).collect::<Vec<_>>());
    let t = b.talk(KRYSTILIA, &["another assignment"]).await?;
    check!(t.contains("not experienced enough") && t.contains("Turael in Burthorpe"), "Slayer 1 refused by Krystilia: {t} (messages {:?}, at {:?})", b.w.messages.iter().rev().take(3).collect::<Vec<_>>(), b.w.pos());

    // 3. a fighter's stats: Vannaka assigns; the task is read from his line
    for c in ["setstat attack 90", "setstat strength 90", "setstat defence 90", "setstat hitpoints 90", "setstat prayer 43", "give obj377_4155 1", AT_VANNAKA] { b.cheat(c).await?; }
    let t = b.talk(VANNAKA, &["another assignment", "okay, great"]).await?;
    let task = parse_task(&t);
    check!(task.is_some(), "combat {}: Vannaka assigns {:?} ({t})", b.w.combat_level(), task);
    let (n, monster) = task.clone().unwrap_or((0, String::new()));
    let g = b.gem_check().await?;
    check!(g.contains(&format!("kill {monster}; only {n} more to go")), "gem Check: {g}");
    let t = b.talk(VANNAKA, &["another assignment"]).await?;
    check!(t.contains(&format!("You're still hunting {monster}; you have {n} to go")), "second ask, still hunting: {t}");

    // 4. off-task kill, then on-task kills (harness shortcut: pin hobgoblins, then hill giants x2)
    for c in ["setvar slayer_task 102", "setvar slayer_count 5", AT_PEN] { b.cheat(c).await?; }
    b.pump(1500).await?;
    let xp = b.kill(GIANT).await?;
    check!(xp == 0, "off-task hill giant (task hobgoblins): Slayer xp +{xp}");
    for c in ["setvar slayer_task 101", "setvar slayer_count 2"] { b.cheat(c).await?; }
    let g = b.gem_check().await?;
    check!(g.contains("kill hill giants; only 2 more to go"), "gem Check after the pin: {g}");
    let xp = b.kill(GIANT).await?;
    check!(xp == 35, "on-task hill giant: Slayer xp +{xp} (hitpoints 35)");
    let g = b.gem_check().await?;
    check!(g.contains("only 1 more to go"), "gem Check after one kill: {g}");
    let n0 = b.w.messages.len();
    let xp = b.kill(GIANT).await?;
    let done = b.w.messages[n0..].join(" / ");
    check!(xp == 35 && done.contains("You've completed 1 tasks; return to a Slayer master."), "last kill: +{xp}, {done}");
    let g = b.gem_check().await?;
    check!(g.contains("You need something new to hunt."), "gem Check with no task: {g}");

    // 5. Krystilia: two hill giants (70 xp) leave Slayer at 1, so the harness lifts it to 5 (as a first Vannaka task would)
    for c in ["setstat slayer 5", AT_KRYSTILIA] { b.cheat(c).await?; }
    b.pump(1500).await?;
    let t = b.talk(KRYSTILIA, &["another assignment", "I understand I must kill it in the Wilderness", "okay, great"]).await?;
    let ktask = parse_task(&t);
    check!(t.contains("Only kills inside the Wilderness will count") && ktask.is_some(), "Krystilia assigns {ktask:?} ({t})");
    let g = b.gem_check().await?;
    check!(ktask.as_ref().is_some_and(|(n, m)| g.contains(&format!("kill {m} in the Wilderness; only {n} more to go"))), "gem Check (Wilderness): {g}");

    // 6. her task counts only in the Wilderness (pin: her hill giants x2)
    for c in ["setvar slayer_task 212", "setvar slayer_count 2", AT_PEN] { b.cheat(c).await?; }
    b.pump(1500).await?;
    let xp = b.kill(GIANT).await?;
    check!(xp == 0, "Krystilia's hill giants killed outside the Wilderness: Slayer xp +{xp}");
    b.cheat(AT_WILD_GIANTS).await?; b.pump(1500).await?;
    let xp = b.kill(GIANT).await?;
    check!(xp == 35, "Krystilia's hill giant killed at Wilderness level 17: Slayer xp +{xp}");
    let g = b.gem_check().await?;
    check!(g.contains("only 1 more to go"), "gem Check: {g}");

    // 7. points from the 5th task of each streak [PT]: Vannaka 8, Krystilia 25; the 10th is x5
    for c in ["setvar slayer_streak 4", "setvar slayer_task 101", "setvar slayer_count 1", AT_PEN] { b.cheat(c).await?; }
    b.pump(1500).await?;
    let n0 = b.w.messages.len(); b.kill(GIANT).await?;
    let m = b.w.messages[n0..].join(" / ");
    check!(m.contains("You've completed 5 tasks and received 8 points, giving you a total of 8;"), "5th Vannaka task: {m}");
    for c in ["setvar slayer_wild_streak 4", "setvar slayer_task 212", "setvar slayer_count 1", AT_WILD_GIANTS] { b.cheat(c).await?; }
    b.pump(1500).await?;
    let n0 = b.w.messages.len(); b.kill(GIANT).await?;
    let m = b.w.messages[n0..].join(" / ");
    check!(m.contains("You've completed 5 tasks and received 25 points, giving you a total of 33;"), "5th Krystilia task (her own streak): {m}");
    for c in ["setvar slayer_streak 9", "setvar slayer_task 101", "setvar slayer_count 1", AT_PEN] { b.cheat(c).await?; }
    b.pump(1500).await?;
    let n0 = b.w.messages.len(); b.kill(GIANT).await?;
    let m = b.w.messages[n0..].join(" / ");
    check!(m.contains("You've completed 10 tasks and received 40 points, giving you a total of 73;"), "10th Vannaka task (x5): {m}");

    // 8. the gem's Activate: talk to the task's master through the gem
    for c in ["setvar slayer_task 101", "setvar slayer_count 7"] { b.cheat(c).await?; }
    let slot = b.slot(GEM).context("no gem")?;
    b.w.chat = None; b.ss.out.op_held1(GEM, slot); b.ss.flush().await?;
    let mut seen = vec![];
    for _ in 0..12 {
        b.pump(900).await?;
        if let Some(opts) = b.w.choice_options() {
            let Some((com, t)) = opts.iter().find(|(_, t)| t.contains("How many monsters")).cloned() else { break };
            seen.push(format!("> {t}")); b.w.chat = None; b.ss.out.if_button(com); b.ss.flush().await?;
        } else if b.w.chat.is_some() { seen.push(b.w.chat_text()); b.w.chat = None; b.ss.out.resume(); b.ss.flush().await?; } else if !seen.is_empty() { break; }
    }
    let t = seen.join(" | ");
    check!(t.contains("Vannaka") && t.contains("You're assigned to kill hill giants; only 7 more to go."), "gem Activate: {t}");

    // 9. Turael [T]: no requirement, his own task he won't change, another master's task he swaps (streak reset), one he
    // could give himself he won't
    b.cheat(AT_TURAEL).await?; b.pump(1500).await?;
    println!("at {:?}; Turael {:?}", b.w.pos(), b.w.npcs.list.iter().filter(|n| n.ntype == TURAEL).map(|n| (n.nid, n.x, n.z)).collect::<Vec<_>>());
    // a Vannaka task (hill giants, not on his list) with the standard streak at 10: he offers to swap and warns
    let t = b.talk(TURAEL, &["another assignment", "Yes, please", "okay, great"]).await?;
    let tt = parse_task(&t);
    check!(t.contains("not an assignment that I'd normally give") && t.contains("reset your standard task streak of 10") && tt.is_some(),
        "Turael swaps Vannaka's hill giants: {tt:?} ({t})");
    let g = b.gem_check().await?;
    check!(tt.as_ref().is_some_and(|(n, m)| g.contains(&format!("kill {m}; only {n} more to go"))), "gem Check (Turael's task): {g}");
    let t = b.talk(TURAEL, &["another assignment"]).await?;
    check!(tt.as_ref().is_some_and(|(n, m)| t.contains(&format!("You're still hunting {m}, you have {n} to go."))), "Turael won't change his own task: {t}");
    // the streak was reset: the next swap warns of 0
    for c in ["setvar slayer_task 101", "setvar slayer_count 7"] { b.cheat(c).await?; }
    let t = b.talk(TURAEL, &["another assignment", "No, thanks"]).await?;
    check!(t.contains("reset your standard task streak of 0") && t.contains("Good luck with that."), "standard streak reset by the swap; declined: {t}");
    // Krystilia's skeletons: on his own list, so he won't change it
    for c in ["setvar slayer_task 221", "setvar slayer_count 9"] { b.cheat(c).await?; }
    let t = b.talk(TURAEL, &["another assignment"]).await?;
    check!(t.contains("You're still hunting skeletons, you have 9 to go. That's a task I'd give out myself"), "Turael won't change a task he could give (Krystilia's skeletons): {t}");
    // Krystilia's bandits: swapped, and only the Wilderness streak (5) resets; the standard streak (0) is untouched
    for c in ["setvar slayer_streak 3", "setvar slayer_task 201", "setvar slayer_count 9"] { b.cheat(c).await?; }
    let t = b.talk(TURAEL, &["another assignment", "Yes, please", "okay, great"]).await?;
    check!(t.contains("reset your Wilderness task streak of 5") && parse_task(&t).is_some(), "Turael swaps Krystilia's bandits: {t}");
    for c in ["setvar slayer_task 201", "setvar slayer_count 9"] { b.cheat(c).await?; }
    let t = b.talk(TURAEL, &["another assignment", "No, thanks"]).await?;
    check!(t.contains("Wilderness task streak of 0"), "Wilderness streak reset: {t}");
    for c in ["setvar slayer_task 101", "setvar slayer_count 9"] { b.cheat(c).await?; }
    let t = b.talk(TURAEL, &["another assignment", "No, thanks"]).await?;
    check!(t.contains("standard task streak of 3"), "standard streak kept by a Wilderness swap: {t}");
    // Turael's 5th task: 0 points, but it counts in the standard streak [PT] (his skeletons, at the low Wilderness ruins: any
    // master but Krystilia counts kills anywhere)
    for c in ["setvar slayer_streak 4", "setvar slayer_task 312", "setvar slayer_count 1", "tele 0,47,56,8,9"] { b.cheat(c).await?; }
    b.pump(2000).await?;
    let (x, z, _) = b.w.pos().unwrap_or((0, 0, 0));
    let skel = b.w.npcs.list.iter().filter(|n| [90u16, 91, 92].contains(&n.ntype)).min_by_key(|n| (n.x - x).abs() + (n.z - z).abs()).map(|n| n.ntype);
    let n0 = b.w.messages.len();
    if let Some(s) = skel { b.kill(s).await?; }
    let m = b.w.messages[n0..].join(" / ");
    check!(m.contains("You've completed 5 tasks; return to a Slayer master."), "Turael's 5th task, 0 points (skeleton {skel:?}): {m}");

    b.ss.out.logout(); b.ss.flush().await?;
    if fails.is_empty() { println!("PASS slayertest (content)"); Ok(()) } else { anyhow::bail!("FAIL slayertest: {} check(s): {fails:?}", fails.len()) }
}

/// Part 2 setup: a test account with a Steel's stats (`--stats att,str,def,hp,prayer`; default 60,60,55,60,43, combat
/// 73 like Ned Steel), out of the tutorial, at Edgeville, with coins for the gem and the boats, a mithril scimitar and
/// food (10 held, 300 in the bank: ::~slayerfood, as no food desk runs on a test world). Then run rcarmy on it (control "slayer": [name]; "slayer_test": true only to shrink counts).
async fn prep_steel(ep: &Endpoint, name: &str, stats: &str) -> Result<()> {
    let s: Vec<u32> = stats.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>().context("--stats att,str,def,hp,prayer")?;
    anyhow::ensure!(s.len() == 5, "--stats needs 5 numbers");
    let mut b = Bot::login(ep, name).await?;
    b.pump(2500).await?;
    let mut cmds = vec!["setvar tutorial 1000".to_string(), "tele 0,48,54,22,37".into()];
    for (st, v) in ["attack", "strength", "defence", "hitpoints", "prayer"].iter().zip(&s) { cmds.push(format!("setstat {st} {v}")); }
    // a Steel's kit (their SUPPLY orders at Attack 60 / Defence 55: adamant helm, chainbody, legs, mithril sq shield)
    cmds.extend(["give coins 200", "give mithril_scimitar 1", "give adamant_full_helm 1", "give adamant_chainbody 1", "give adamant_platelegs 1",
        "give mithril_sq_shield 1", "give lobster 10", "~slayerfood"].map(String::from));
    for c in &cmds { b.cheat(c).await?; }
    anyhow::ensure!(b.w.messages.iter().any(|m| m.contains("Added 300 lobsters")), "~slayerfood did not run: {:?}", b.w.messages.iter().rev().take(4).collect::<Vec<_>>());
    b.ss.out.logout(); b.ss.flush().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut b = Bot::login(ep, name).await?; b.pump(2500).await?;
    for o in [1329u16, 1161, 1111, 1073, 1181] {
        if let Some(s) = b.slot(o) { b.ss.out.wield_slot(o, s); b.ss.flush().await?; b.pump(900).await?; }
    }
    println!("{name}: combat {}, at {:?}, inv {:?}, worn {:?}", b.w.combat_level(), b.w.pos(), b.w.inv.slots.iter().flatten().collect::<Vec<_>>(), b.w.worn.slots.iter().flatten().collect::<Vec<_>>());
    b.ss.out.logout(); b.ss.flush().await?;
    Ok(())
}

/// Part 2 check: follow rcarmy's log until the bot has completed three different tasks, one of them Krystilia's.
async fn watch_log(path: &str, minutes: u64) -> Result<()> {
    let t0 = std::time::Instant::now();
    loop {
        let txt = std::fs::read_to_string(path).unwrap_or_default();
        let done: Vec<&str> = txt.lines().filter(|l| l.contains("SLAYER") && l.contains("TASK COMPLETE")).collect();
        let mut kinds: Vec<String> = done.iter().filter_map(|l| l.split("TASK COMPLETE ").nth(1)).map(|r| r.split(':').next().unwrap_or("").to_string()).collect();
        kinds.dedup();
        let distinct: std::collections::HashSet<&String> = kinds.iter().collect();
        let wild = kinds.iter().any(|k| k.contains("Krystilia"));
        if distinct.len() >= 3 && wild {
            for l in &done { println!("{l}"); }
            println!("PASS slayertest (bot): {} tasks completed, {} different, Krystilia's included, in {:.0} min", done.len(), distinct.len(), t0.elapsed().as_secs_f64() / 60.0);
            return Ok(());
        }
        if t0.elapsed() > Duration::from_secs(minutes * 60) {
            for l in &done { println!("{l}"); }
            anyhow::bail!("FAIL slayertest (bot): after {minutes} min, {} completed ({} different, Krystilia's {wild})", done.len(), distinct.len());
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
    }
}
