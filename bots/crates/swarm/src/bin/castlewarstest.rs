//! Castle Wars rule test (docs/factions/features/castle-wars.md, "Season 1 scope" exit). TEST WORLDS ONLY: it uses
//! cheats (`::tele`, `::setstat`, `::cwtime`), so point it at `tw-castle-wars` (or a local engine), never world-0.
//!   cargo run --release --bin castlewarstest -- --port 63624 --web-port 28918            # the rule cases
//!   cargo run --release --bin castlewarstest -- --port 63624 --web-port 28918 --game 10  # a full bot game, 10 a side
//! Rule cases (one run, five accounts): join balance (two blue, one red, one Guthix: Guthix goes to the short side), a
//! capture and score, a dropped standard and its return home, a death and respawn (an explosive potion dropped), a
//! barricade set up and burnt, a catapult shot, every door means (barrier, large door open/close, break, repair,
//! side door unlock/lock/picklock), the tunnels' rocks mined, tickets for a win, a loss and a draw, and a ticket
//! purchase from Lanthus (its rev 377 scoreboard and the exchange in the shop frame), and (11) a god's portal turning
//! a player wearing another god's symbol into a rabbit until the game starts.
//!   CW_CHEST=1 castlewarstest --prefix X   the lobby bank chest through Exec's BankOps (log in X once before: a fresh
//!                                          account's first session doesn't see its inventory)
//!   castlewarstest --setup "<acct>" --cheats "a;b"   a test account for an rcarmy run (setup cheats only)
use anyhow::{bail, Context, Result};
use std::time::{Duration, Instant};
use swarm::castlewars::{self as cw, View};
use swarm::net::{self, Endpoint, Session};
use swarm::world::World;
use tokio::io::AsyncReadExt;

struct Bot { name: String, ss: Session, w: World, rbuf: Vec<u8> }

impl Bot {
    async fn login(ep: &Endpoint, name: &str) -> Result<Bot> { Bot::login_pw(ep, name, "rsarmy-cw").await }
    async fn login_pw(ep: &Endpoint, name: &str, pw: &str) -> Result<Bot> {
        let mut tries = 0;
        let (stream, enc, dec) = loop {
            match net::connect(ep, name, pw).await {
                Ok(c) => break c,
                Err(e) if tries < 30 && (format!("{e:#}").contains("failed: 5") || net::transient_login_error(&e)) => { tries += 1; tokio::time::sleep(Duration::from_secs(2)).await; }
                Err(e) => return Err(e).with_context(|| format!("login {name}")),
            }
        };
        Ok(Bot { name: name.into(), ss: Session::new(stream, enc, dec), w: World::default(), rbuf: vec![0u8; 65536] })
    }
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
    fn pos(&self) -> (i32, i32, u8) { self.w.pos().unwrap_or((0, 0, 0)) }
    fn tele(&mut self, level: u8, x: i32, z: i32) { self.ss.out.cheat(&format!("tele {level},{},{},{},{}", x >> 6, z >> 6, x & 63, z & 63)); }
    fn view(&self) -> View { View::read(&self.w) }
    fn has(&self, obj: u16) -> bool { self.w.inv.count(obj) > 0 }
    fn worn(&self, slot: usize) -> u16 { cw::my_worn(&self.w, slot) }
    fn hp(&self) -> u8 { self.w.stats.get(&3).map(|s| s.1).unwrap_or(0) }
    fn msg(&self, since: u64, needle: &str) -> bool { self.w.msg_since(since, needle) }
}

/// every bot reads for `ms`, then each sends a keepalive and flushes what it queued
async fn step(bots: &mut [Bot], ms: u64) -> Result<()> {
    for b in bots.iter_mut() { b.ss.out.keepalive(); b.ss.flush().await?; }
    let each = (ms / bots.len().max(1) as u64).max(20);
    for b in bots.iter_mut() { b.pump(each).await?; }
    if std::env::var("CW_DEBUG").is_ok() { for b in bots.iter_mut() { for m in b.w.messages.drain(..) { println!("  [{}] {m}", b.name); } } } else { for b in bots.iter_mut() { b.w.messages.clear(); } }
    Ok(())
}

/// wait (stepping everyone) until `ok` holds for bot `i`, or fail with `what`
async fn wait(bots: &mut [Bot], i: usize, secs: u64, what: &str, ok: impl Fn(&Bot) -> bool) -> Result<()> {
    let t0 = Instant::now();
    while !ok(&bots[i]) {
        if t0.elapsed() > Duration::from_secs(secs) {
            let b = &bots[i];
            bail!("FAIL {what}: {} at {:?}, view {:?}, last messages {:?}", b.name, b.pos(), b.view(), b.w.recent.iter().rev().take(4).map(|m| &m.1).collect::<Vec<_>>());
        }
        step(bots, 300).await?;
    }
    Ok(())
}

/// send an op (resent every 3 s) until `ok` holds
async fn op_until(bots: &mut [Bot], i: usize, secs: u64, what: &str, send: impl Fn(&mut net::Out), ok: impl Fn(&Bot) -> bool) -> Result<()> {
    let t0 = Instant::now();
    let mut last = Instant::now() - Duration::from_secs(10);
    while !ok(&bots[i]) {
        if t0.elapsed() > Duration::from_secs(secs) {
            let b = &bots[i];
            bail!("FAIL {what}: {} at {:?}, view {:?}, chat {:?}, last messages {:?}", b.name, b.pos(), b.view(), b.w.chat, b.w.recent.iter().rev().take(4).map(|m| &m.1).collect::<Vec<_>>());
        }
        if last.elapsed() > Duration::from_secs(3) { send(&mut bots[i].ss.out); last = Instant::now(); }
        step(bots, 300).await?;
    }
    Ok(())
}

/// pick the first chat option containing `needle` (waits for the choice box)
async fn choose(bots: &mut [Bot], i: usize, needle: &str) -> Result<()> {
    let n = needle.to_string();
    wait(bots, i, 10, &format!("choice '{needle}'"), |b| b.w.choice_options().is_some_and(|o| o.iter().any(|(_, t)| t.contains(&n)))).await?;
    let com = bots[i].w.choice_options().unwrap().into_iter().find(|(_, t)| t.contains(needle)).unwrap().0;
    bots[i].ss.out.if_button(com);
    bots[i].w.chat = None;
    step(bots, 300).await
}

fn lanthus(w: &World) -> Option<u16> { w.npcs.list.iter().find(|n| n.ntype == cw::NPC_LANTHUS).map(|n| n.nid) }

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 63624u16, 28918u16);
    let mut key = format!("{root}/keys/login-rsa.json");
    let mut game: usize = 0;
    let mut prefix = "cwt".to_string();
    let (mut setup_name, mut setup_cheats) = (None::<String>, String::new());
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?, "--key" => key = v()?,
            "--game" => game = v()?.parse()?, "--prefix" => prefix = v()?,
            // --setup "<account>" --cheats "a;b;c": a test account for an rcarmy run on the test world (rcarmy's password):
            // tutorial done (::~cwready), then each cheat in turn (stats, items, a teleport to its job), then log out
            "--setup" => setup_name = Some(v()?), "--cheats" => setup_cheats = v()?,
            _ => bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "refusing to run against world-0's port (43594): castlewarstest uses cheats");
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    // CW_IDLE=<n> [CW_IDLE_S=<secs>]: the density control for a game's tick numbers. n bots stand idle in the lobby,
    // all in one view and in no game, while `scripts/ticks.sh` is read from the pod. It ends a running game (setup).
    if let Ok(n) = std::env::var("CW_IDLE") {
        let names: Vec<String> = (0..n.parse::<usize>()?).map(|i| format!("{prefix}i{i}")).collect();
        let mut b = setup(&ep, &names, &[]).await?;
        let secs: u64 = std::env::var("CW_IDLE_S").ok().and_then(|s| s.parse().ok()).unwrap_or(240);
        println!("idle: {} bots in the lobby at {:?}..; holding {secs} s", b.len(), b[0].pos());
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(secs) { step(&mut b, 300).await?; }
        let seen: usize = b.iter().map(|x| x.w.others.order.len()).sum();
        println!("idle done: mean players in view {:.1}", seen as f64 / b.len() as f64);
        for x in b.iter_mut() { x.ss.out.logout(); x.ss.flush().await?; }
        return Ok(());
    }
    if game > 0 { return full_game(&ep, &prefix, game).await; }
    // --chest: the lobby's bank chest through Exec's BankOps (the trip's deposit and ticket banking): logs in, deposits
    if std::env::var("CW_CHEST").is_ok() {
        let mut b = vec![Bot::login(&ep, &format!("{prefix}chest")).await?];
        step(&mut b, 1500).await?;
        b[0].ss.out.cheat("~cwready");
        step(&mut b, 1500).await?;
        step(&mut b, 1500).await?;
        b[0].ss.out.cheat("give logs 1");
        step(&mut b, 1200).await?;
        b[0].ss.out.cheat("give obj377_4067 3");
        step(&mut b, 1500).await?;
        let before = (b[0].w.inv.count(1511), b[0].w.inv.count(cw::OBJ_TICKET));
        let mut exec = swarm::exec::Exec::new(Default::default(), Default::default());
        exec.set(vec![swarm::exec::Action::BankOps { booth: (cw::LOC_BANKCHEST, cw::BANKCHEST.0, cw::BANKCHEST.1), ops: vec![swarm::exec::BankOp::DepositAll(1511), swarm::exec::BankOp::DepositAll(cw::OBJ_TICKET)], timeout: 30 }]);
        let t0 = Instant::now();
        let st = loop {
            let st = { let bt = &mut b[0]; exec.tick(&bt.w, &mut bt.ss.out) };
            if !matches!(st, swarm::exec::Status::Running) || t0.elapsed() > Duration::from_secs(40) { break st; }
            step(&mut b, 300).await?;
        };
        let after = (b[0].w.inv.count(1511), b[0].w.inv.count(cw::OBJ_TICKET));
        anyhow::ensure!(before.0 == 1 && before.1 == 3 && after == (0, 0), "FAIL chest: logs/tickets {before:?} -> {after:?} (finished {})", matches!(st, swarm::exec::Status::Done));
        println!("PASS chest: the lobby chest took the logs and the tickets {before:?} -> {after:?} in {:.1} s", t0.elapsed().as_secs_f32());
        return Ok(());
    }
    // CW_BANKPEEK="<account>": after a run, look in that account's bank (the lobby chest) and print what it holds
    if let Ok(n) = std::env::var("CW_BANKPEEK") {
        let mut b = vec![Bot::login_pw(&ep, &n, "rsarmy-rc").await?];
        step(&mut b, 1500).await?;
        b[0].tele(0, 2443, 3084);
        step(&mut b, 2500).await?;
        op_until(&mut b, 0, 20, "bank chest", |o| o.op_loc(1, cw::LOC_BANKCHEST, cw::BANKCHEST.0, cw::BANKCHEST.1, true), |bt| bt.w.main_if == Some(swarm::ids::IF_BANK)).await?;
        step(&mut b, 1500).await?;
        println!("BANK {n}: tickets {} coins {} logs {} rings {:?}; pack {:?}", b[0].w.bank.count(cw::OBJ_TICKET), b[0].w.bank.count(995), b[0].w.bank.count(1511),
            cw::RINGS.iter().map(|r| b[0].w.bank.count(*r)).collect::<Vec<_>>(), b[0].w.inv.slots.iter().flatten().collect::<Vec<_>>());
        b[0].ss.out.close_modal(); b[0].ss.out.logout(); let _ = b[0].ss.flush().await;
        return Ok(());
    }
    if let Some(n) = setup_name {
        let mut b = vec![Bot::login_pw(&ep, &n, "rsarmy-rc").await?];
        step(&mut b, 1500).await?;
        b[0].ss.out.cheat("~cwready");
        step(&mut b, 1500).await?;
        for c in setup_cheats.split(';').map(str::trim).filter(|c| !c.is_empty()) { b[0].ss.out.cheat(c); step(&mut b, 1200).await?; }
        step(&mut b, 1500).await?;
        println!("SETUP {n}: at {:?}, combat {}, inv {:?}, worn {:?}", b[0].pos(), b[0].w.combat_level(), b[0].w.inv.slots.iter().flatten().collect::<Vec<_>>(), b[0].w.worn.slots.iter().flatten().collect::<Vec<_>>());
        b[0].ss.out.logout();
        let _ = b[0].ss.flush().await;
        return Ok(());
    }
    if std::env::var("CW_STATE").is_ok() {
        let mut b = vec![Bot::login(&ep, &prefix).await?];
        step(&mut b, 1500).await?;
        b[0].ss.out.cheat("~cwready");
        step(&mut b, 1500).await?;
        b[0].ss.out.cheat("~cwstate");
        step(&mut b, 1500).await?;
        for (_, m) in b[0].w.recent.iter() { println!("{m}"); }
        println!("npcs in view: {:?}", b[0].w.npcs.list.iter().map(|n| n.ntype).collect::<Vec<_>>());
        return Ok(());
    }
    if std::env::var("CW_PROBE").is_ok() {
        let names = vec![format!("{prefix}p1")];
        let mut b = setup(&ep, &names, &[("attack", 70)]).await?;
        println!("probe at {:?} inv {:?} worn {:?}", b[0].pos(), b[0].w.inv.slots.iter().flatten().collect::<Vec<_>>(), b[0].w.worn.slots.iter().flatten().collect::<Vec<_>>());
        b[0].ss.out.cheat("give bronze_sword 1");
        step(&mut b, 1500).await?;
        if let Some(s) = b[0].w.inv.first_slot(1277) { b[0].ss.out.wield_slot(1277, s); }
        step(&mut b, 1500).await?;
        println!("after wield: inv {:?} worn {:?} (len {})", b[0].w.inv.slots.iter().flatten().collect::<Vec<_>>(), b[0].w.worn.slots.iter().flatten().collect::<Vec<_>>(), b[0].w.worn.slots.len());
        return Ok(());
        b[0].ss.out.op_loc(1, cw::LOC_ZAM_PORTAL, cw::ZAM_PORTAL.0, cw::ZAM_PORTAL.1, true);
        for _ in 0..20 { step(&mut b, 600).await?; let m: Vec<String> = b[0].w.messages.drain(..).collect(); println!("{:?} {:?} {m:?}", b[0].pos(), b[0].view()); }
        return Ok(());
    }
    rules(&ep, &prefix).await
}

/// log in, finish the tutorial, set fighting stats, go to the lobby; relog so the side tabs are open
async fn setup(ep: &Endpoint, names: &[String], stats: &[(&str, u8)]) -> Result<Vec<Bot>> {
    let mut bots = Vec::new();
    for n in names { bots.push(Bot::login(ep, n).await?); }
    step(&mut bots, 1500).await?;
    // a game left running by an earlier run (its players log back into it): end it first
    bots[0].ss.out.cheat("~cwtime 1");
    for _ in 0..12 { step(&mut bots, 500).await?; }
    for b in bots.iter_mut() {
        for (s, l) in stats { b.ss.out.cheat(&format!("setstat {s} {l}")); }
        // the test cheat: tutorial done, side tabs (and the inventory and worn transmits) open, into the lobby
        b.ss.out.cheat("~cwready");
    }
    step(&mut bots, 2000).await?;
    for b in bots.iter_mut() {
        // a test account starts with nothing that isn't allowed in; anything left over goes (cheats only)
        b.ss.out.cheat("~clearinv inv");
        let (x, z) = (cw::LOBBY.0 + (b.name.len() as i32 % 3), cw::LOBBY.1);
        b.tele(0, x, z);
    }
    step(&mut bots, 1500).await?;
    Ok(bots)
}

async fn rules(ep: &Endpoint, prefix: &str) -> Result<()> {
    let only = std::env::var("CW_CASES").unwrap_or_default();
    let want = |c: &str| only.is_empty() || only.split(',').any(|x| x == c);
    let names: Vec<String> = ["a1", "a2", "b1", "g1"].iter().map(|s| format!("{prefix}{s}")).collect();
    let mut b = setup(ep, &names, &[("attack", 70), ("strength", 99), ("defence", 70), ("hitpoints", 70), ("thieving", 99), ("mining", 60)]).await?;
    let (a1, a2, b1, g1) = (0usize, 1usize, 2usize, 3usize);
    // the wait phase: make it long while everyone walks in, then short
    b[a1].ss.out.cheat("~cwtime 400");
    step(&mut b, 600).await?;

    // ---- 1. join balance: blue, red, blue (a red/blue pick is refused while that side is ahead), then Guthix -> Zamorak
    for (i, (loc, (x, z))) in [(a1, (cw::LOC_SARA_PORTAL, cw::SARA_PORTAL)), (b1, (cw::LOC_ZAM_PORTAL, cw::ZAM_PORTAL)), (a2, (cw::LOC_SARA_PORTAL, cw::SARA_PORTAL))] {
        op_until(&mut b, i, 20, "portal", |o| o.op_loc(1, loc, x, z, true), |bt| cw::in_waiting(bt.pos().0, bt.pos().1) != 0).await?;
    }
    op_until(&mut b, g1, 20, "Guthix portal", |o| o.op_loc(1, cw::LOC_GUTHIX_PORTAL, cw::GUTHIX_PORTAL.0, cw::GUTHIX_PORTAL.1, true), |bt| cw::in_waiting(bt.pos().0, bt.pos().1) != 0).await?;
    let gw = cw::in_waiting(b[g1].pos().0, b[g1].pos().1);
    anyhow::ensure!(gw == cw::ZAM, "FAIL 1: Guthix sent {} to room {gw}, expected Zamorak (2 v 1)", b[g1].name);
    wait(&mut b, g1, 10, "waiting overlay", |bt| bt.view().waiting == cw::ZAM).await?;
    println!("PASS 1 (join balance): 2 blue + 1 red + 1 Guthix -> Guthix waits with Zamorak; overlay {:?}", b[g1].view());

    // ---- the game starts
    b[a1].ss.out.cheat("~cwtime 3");
    for i in 0..4 { wait(&mut b, i, 20, "game start", |bt| bt.view().team != 0).await?; }
    // the controller may have started it on its own countdown a moment before our cheat cut the time: give it 20 minutes
    b[a1].ss.out.cheat("~cwtime 1990");
    // the cloak as the others see it (their APPEARANCE blocks: the real team identity) and in our own worn inventory
    step(&mut b, 2000).await?;
    for i in 0..4 {
        let pid = b[i].w.pid;
        let seen: Vec<u16> = b.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, o)| pid.and_then(|p| o.w.others.worn.get(&p)).map(|s| s[1])).collect();
        println!("  {}: own worn back {} pid {:?}; others see back slot {:?}", b[i].name, b[i].worn(1), pid, seen);
    }
    for i in 0..4 { wait(&mut b, i, 10, "cloak", |bt| bt.worn(1) != 0).await?; }
    for i in 0..4 {
        let v = b[i].view();
        let cloak = b[i].worn(1);
        anyhow::ensure!((v.team == cw::SARA && cloak == cw::OBJ_SARA_CLOAK) || (v.team == cw::ZAM && cloak == cw::OBJ_ZAM_CLOAK), "FAIL start: {} team {} cloak {cloak}; worn {:?}; messages {:?}", b[i].name, v.team, b[i].w.worn.slots, b[i].w.recent.iter().rev().take(6).collect::<Vec<_>>());
        anyhow::ensure!(cw::in_spawn_room(v.team, b[i].pos().0, b[i].pos().1, b[i].pos().2), "FAIL start: {} not in its spawn room ({:?})", b[i].name, b[i].pos());
    }
    println!("PASS start: 2 v 2 in the spawn rooms, each in its team's hooded cloak; {:?}", b[a1].view());

    let zs = cw::tc(cw::ZAM, cw::SARA_STAND);
    let (fx, fz) = cw::FIELD;
    if want("2") {
    // ---- 2. a capture and score
    b[a1].tele(3, zs.0 + 1, zs.1);
    step(&mut b, 1200).await?;
    b[a1].ss.out.op_loc(1, cw::LOC_ZAM_STANDARD, zs.0, zs.1, true);
    wait(&mut b, a1, 10, "take the Zamorak standard", |bt| bt.worn(3) == cw::OBJ_ZAM_STANDARD).await?;
    wait(&mut b, a1, 10, "flag taken on the overlay", |bt| bt.view().flag_of(cw::ZAM) == cw::Flag::Taken).await?;
    b[a1].tele(3, cw::SARA_STAND.0 - 1, cw::SARA_STAND.1);
    step(&mut b, 1200).await?;
    b[a1].ss.out.op_loc(1, cw::LOC_SARA_STANDARD, cw::SARA_STAND.0, cw::SARA_STAND.1, true);
    wait(&mut b, a1, 10, "score", |bt| bt.view().score_of(cw::SARA) == 1 && bt.view().flag_of(cw::ZAM) == cw::Flag::Safe && bt.worn(3) == 0).await?;
    println!("PASS 2 (capture): Saradomin 1, the Zamorak standard back on its stand; {:?}", b[b1].view());

    }
    if want("3") {
    // ---- 3. a dropped standard, picked up by its own team and carried home
    b[a1].tele(3, zs.0 + 1, zs.1);
    step(&mut b, 1200).await?;
    b[a1].ss.out.op_loc(1, cw::LOC_ZAM_STANDARD, zs.0, zs.1, true);
    wait(&mut b, a1, 10, "take again", |bt| bt.worn(3) == cw::OBJ_ZAM_STANDARD).await?;
    b[a1].tele(0, fx, fz);
    step(&mut b, 1200).await?;
    b[a1].ss.out.inv_button(1, cw::OBJ_ZAM_STANDARD, 3, cw::COM_WORN);
    wait(&mut b, a1, 10, "drop", |bt| bt.view().flag_of(cw::ZAM) == cw::Flag::Dropped && bt.worn(3) == 0).await?;
    wait(&mut b, a1, 10, "hint arrow on the dropped standard", |bt| matches!(bt.w.hint, Some((2, x, z)) if x as i32 == fx && z as i32 == fz)).await?;
    let hint = b[a1].w.hint;
    b[b1].tele(0, fx + 1, fz);
    step(&mut b, 1200).await?;
    b[b1].ss.out.op_loc(1, cw::LOC_ZAM_DROPPED, fx, fz, true);
    wait(&mut b, b1, 10, "own team picks it up", |bt| bt.worn(3) == cw::OBJ_ZAM_STANDARD).await?;
    let home = cw::tc(cw::ZAM, (2425, 3080));
    b[b1].tele(0, home.0, home.1);
    wait(&mut b, b1, 15, "standard home", |bt| bt.worn(3) == 0 && bt.view().flag_of(cw::ZAM) == cw::Flag::Safe).await?;
    println!("PASS 3 (drop and return): dropped (hint arrow {hint:?}), picked up by Zamorak, home inside its castle");

    }
    if want("4") {
    // ---- 4. a death (explosive potion dropped at 1 hp) and the respawn
    b[a2].tele(0, 2425, 3076);
    step(&mut b, 1200).await?;
    let seq = b[a2].w.msg_seq;
    for _ in 0..8 {
        if b[a2].msg(seq, "you are dead") { break; }
        b[a2].ss.out.op_loc(1, cw::LOC_TABLE_POTION, 2426, 3075, true);
        wait(&mut b, a2, 10, "potion from the table", |bt| bt.has(cw::OBJ_EXPLOSIVE) || bt.msg(seq, "you are dead")).await?;
        if let Some(slot) = b[a2].w.inv.first_slot(cw::OBJ_EXPLOSIVE) { b[a2].ss.out.drop_slot(cw::OBJ_EXPLOSIVE, slot); }
        step(&mut b, 1500).await?;
        println!("  {} hp {} after a dropped potion", b[a2].name, b[a2].hp());
    }
    wait(&mut b, a2, 15, "death", |bt| bt.msg(seq, "you are dead")).await?;
    wait(&mut b, a2, 10, "respawn", |bt| cw::in_spawn_room(cw::SARA, bt.pos().0, bt.pos().1, bt.pos().2)).await?;
    anyhow::ensure!(b[a2].worn(1) == cw::OBJ_SARA_CLOAK, "FAIL 4: the cloak was lost on death");
    println!("PASS 4 (death and respawn): dropped potions (15 each) killed {}; back in the spawn room at {:?}, nothing lost", b[a2].name, b[a2].pos());

    }
    if want("5") {
    // ---- 5. a barricade set up and burnt
    b[a2].tele(0, 2428, 3074);
    step(&mut b, 1200).await?;
    b[a2].ss.out.op_loc(1, cw::LOC_TABLE_BARRICADES, 2429, 3073, true);
    wait(&mut b, a2, 10, "barricade from the table", |bt| bt.has(cw::OBJ_BARRICADE)).await?;
    b[a2].tele(0, fx, fz + 3);
    step(&mut b, 1200).await?;
    let slot = b[a2].w.inv.first_slot(cw::OBJ_BARRICADE).unwrap();
    b[a2].ss.out.op_held1(cw::OBJ_BARRICADE, slot);
    wait(&mut b, a2, 10, "barricade set up", |bt| bt.w.npcs.list.iter().any(|n| n.ntype == cw::NPC_BARRICADE_SARA)).await?;
    b[a2].tele(0, fx + 3, fz + 3);
    let zt = cw::table(cw::ZAM, cw::LOC_TABLE_TOOLBOX);
    b[b1].tele(0, zt.0 + 1, zt.1 - 1);
    step(&mut b, 1200).await?;
    b[b1].ss.out.op_loc(1, cw::LOC_TABLE_TOOLBOX, zt.0, zt.1, true);
    choose(&mut b, b1, "tinderbox").await?;
    wait(&mut b, b1, 10, "tinderbox", |bt| bt.has(cw::OBJ_TINDERBOX)).await?;
    b[b1].tele(0, fx + 1, fz + 3);
    step(&mut b, 1500).await?;
    let nid = b[b1].w.npcs.list.iter().find(|n| n.ntype == cw::NPC_BARRICADE_SARA).map(|n| n.nid).context("FAIL 5: b1 can't see the barricade")?;
    let slot = b[b1].w.inv.first_slot(cw::OBJ_TINDERBOX).unwrap();
    b[b1].ss.out.op_npc_u(nid, cw::OBJ_TINDERBOX, slot);
    wait(&mut b, b1, 10, "barricade burning", |bt| bt.w.npcs.list.iter().any(|n| n.ntype == cw::NPC_BARRICADE_SARA_BURNING)).await?;
    wait(&mut b, b1, 15, "barricade collapsed", |bt| !bt.w.npcs.list.iter().any(|n| n.ntype == cw::NPC_BARRICADE_SARA || n.ntype == cw::NPC_BARRICADE_SARA_BURNING)).await?;
    println!("PASS 5 (barricade): set up on the field, set on fire with a tinderbox, collapsed");

    }
    if want("6") {
    // ---- 6. a catapult shot: X 10, Y 10 from Saradomin's catapult lands on Zamorak's player there
    b[a2].tele(0, 2422, 3076);
    step(&mut b, 1200).await?;
    b[a2].ss.out.op_loc(1, cw::LOC_TABLE_ROCKS, 2423, 3075, true);
    wait(&mut b, a2, 10, "rock from the table", |bt| bt.has(cw::OBJ_ROCK)).await?;
    let target = (2413 - 10, 3088 + 10);
    b[g1].tele(0, target.0, target.1);
    b[a2].tele(0, 2417, 3089); // the battlements are bridged tiles: server level 0
    step(&mut b, 1500).await?;
    let hp0 = b[g1].hp();
    let c0 = b[a2].w.count_dialog_seq;
    let mut prompted = false;
    for (ax, az) in [(2416, 3089), (2414, 3087), (2414, 3091)] {
        b[a2].tele(0, ax, az);
        step(&mut b, 1200).await?;
        b[a2].ss.out.op_loc_here(1, cw::LOC_SARA_CATAPULT, 2413, 3088);
        for _ in 0..10 { step(&mut b, 300).await?; if b[a2].w.count_dialog_seq > c0 { break; } }
        println!("  catapult op from {:?}: prompt {}", b[a2].pos(), b[a2].w.count_dialog_seq > c0);
        if b[a2].w.count_dialog_seq > c0 { prompted = true; break; }
    }
    anyhow::ensure!(prompted, "FAIL 6: the catapult never asked for X");
    b[a2].ss.out.resume_count(10);
    wait(&mut b, a2, 10, "Y prompt", |bt| bt.w.count_dialog_seq > c0 + 1).await?;
    b[a2].ss.out.resume_count(10);
    wait(&mut b, g1, 15, "catapult hit", |bt| bt.hp() < hp0).await?;
    println!("PASS 6 (catapult): fired at (10,10), {} at {:?} hit for {} ({} -> {})", b[g1].name, target, hp0 - b[g1].hp(), hp0, b[g1].hp());
    b[g1].ss.out.cheat("setstat hitpoints 70");

    }
    if want("7") {
    // ---- 7. doors, every means
    // a. the energy barrier: own team passes, the enemy can't
    b[a1].tele(1, 2424, 3076);
    step(&mut b, 1200).await?;
    b[a1].ss.out.op_loc(1, cw::LOC_SARA_SPAWNDOOR, 2422, 3076, true);
    wait(&mut b, a1, 10, "barrier pass", |bt| bt.pos() == (2422, 3076, 1)).await?;
    b[g1].tele(1, 2421, 3077);
    step(&mut b, 1200).await?;
    let seq = b[g1].w.msg_seq;
    b[g1].ss.out.op_loc(1, cw::LOC_SARA_SPAWNDOOR, 2422, 3076, true);
    wait(&mut b, g1, 10, "barrier refusal", |bt| bt.msg(seq, "Only the Saradomin team may pass")).await?;
    println!("PASS 7a (energy barrier): Saradomin passes, Zamorak refused");
    // b. the large door: open and close from inside
    op_until(&mut b, a1, 20, "large door open", |o| { o.cheat("tele 0,37,48,59,14"); o.op_loc(1, cw::LOC_SARA_MAINDOOR_L, 2427, 3088, true); }, |bt| bt.w.loc_changed(2427, 3088) == Some(u16::MAX)).await?;
    println!("  large door opened: changes at 2427,3088 {:?}, 2427,3087 {:?}", b[a1].w.locs.get(&(2427, 3088)), b[a1].w.locs.get(&(2427, 3087)));
    let open_at = [(2427, 3087), (2428, 3088), (2427, 3089), (2426, 3088)].into_iter().find(|p| b[a1].w.locs.get(p).is_some_and(|v| v.iter().any(|(_, id)| *id == 4426))).context("FAIL 7b: no open left leaf (4426) seen")?;
    b[a1].ss.out.op_loc(1, 4426, open_at.0, open_at.1, true);
    wait(&mut b, a1, 10, "large door closed", |bt| bt.w.locs.get(&(2427, 3088)).is_some_and(|v| v.iter().any(|(_, id)| *id == cw::LOC_SARA_MAINDOOR_L))).await?;
    println!("PASS 7b (large door): opened and closed by Saradomin");
    // c. broken down by Zamorak, d. repaired with a toolkit
    b[g1].tele(0, 2427, 3089);
    step(&mut b, 1200).await?;
    b[g1].ss.out.op_loc(2, cw::LOC_SARA_MAINDOOR_L, 2427, 3088, true);
    wait(&mut b, g1, 90, "large door broken", |bt| bt.w.locs.values().any(|v| v.iter().any(|(_, id)| *id == cw::LOC_SARA_BROKEN_L))).await?;
    println!("PASS 7c (large door): broken down by Zamorak");
    b[a1].tele(0, 2428, 3076);
    step(&mut b, 1200).await?;
    b[a1].ss.out.op_loc(1, cw::LOC_TABLE_TOOLBOX, 2429, 3075, true);
    choose(&mut b, a1, "toolkit").await?;
    wait(&mut b, a1, 10, "toolkit", |bt| bt.has(cw::OBJ_TOOLKIT)).await?;
    let broken_at = *b[a1].w.locs.iter().find(|(_, v)| v.iter().any(|(_, id)| *id == cw::LOC_SARA_BROKEN_L)).map(|(k, _)| k).context("broken leaf")?;
    b[a1].tele(0, 2427, 3086);
    step(&mut b, 1200).await?;
    b[a1].ss.out.op_loc(1, cw::LOC_SARA_BROKEN_L, broken_at.0, broken_at.1, true);
    wait(&mut b, a1, 15, "doors repaired", |bt| bt.w.locs.get(&(2427, 3088)).is_some_and(|v| v.iter().any(|(_, id)| *id == cw::LOC_SARA_MAINDOOR_L))).await?;
    println!("PASS 7d (large door): repaired with a toolkit");
    // e. the side door: unlocked and locked by Saradomin, picklocked by Zamorak
    let (sx, sz) = cw::SARA_SIDEDOOR;
    b[a1].tele(0, sx + 1, sz);
    step(&mut b, 1200).await?;
    b[a1].ss.out.op_loc(1, cw::LOC_SARA_SIDEDOOR, sx, sz, true);
    wait(&mut b, a1, 10, "side door unlocked", |bt| bt.w.locs.values().any(|v| v.iter().any(|(_, id)| *id == cw::LOC_SARA_SIDEDOOR_OPEN))).await?;
    let open_at = *b[a1].w.locs.iter().find(|(_, v)| v.iter().any(|(_, id)| *id == cw::LOC_SARA_SIDEDOOR_OPEN)).map(|(k, _)| k).unwrap();
    b[a1].ss.out.op_loc(1, cw::LOC_SARA_SIDEDOOR_OPEN, open_at.0, open_at.1, true);
    wait(&mut b, a1, 10, "side door locked", |bt| bt.w.locs.get(&(sx, sz)).is_some_and(|v| v.iter().any(|(_, id)| *id == cw::LOC_SARA_SIDEDOOR))).await?;
    b[g1].tele(0, sx - 1, sz);
    step(&mut b, 1200).await?;
    let mut picked = false;
    for _ in 0..6 {
        b[g1].ss.out.op_loc(2, cw::LOC_SARA_SIDEDOOR, sx, sz, true);
        for _ in 0..12 { step(&mut b, 300).await?; if b[g1].w.locs.values().any(|v| v.iter().any(|(_, id)| *id == cw::LOC_SARA_SIDEDOOR_OPEN)) { picked = true; break; } }
        if picked { break; }
    }
    anyhow::ensure!(picked, "FAIL 7e: the side door wasn't picklocked in 6 tries at Thieving 99");
    println!("PASS 7e (side door): unlocked, locked, picklocked");
    // f. a climbing rope up the enemy's battlements (bridged tiles: level 0)
    let rope_t = (2426, 3073);
    b[a1].tele(0, rope_t.0, rope_t.1 + 1);
    step(&mut b, 1200).await?;
    b[a1].ss.out.op_loc(1, 4462, rope_t.0, rope_t.1, true); // castlewars_table_rope
    wait(&mut b, a1, 10, "a rope", |bt| bt.has(3928)).await?;
    b[a1].tele(0, 2375, 3117);
    step(&mut b, 1500).await?;
    let slot = b[a1].w.inv.first_slot(3928).unwrap();
    b[a1].ss.out.op_loc_u(4447, 2375, 3118, (2375, 3117), 3928, slot, true);
    wait(&mut b, a1, 10, "rope climb", |bt| bt.pos() == (2375, 3118, 0) && !bt.has(3928)).await?;
    println!("PASS 7f (climbing rope): up Zamorak's battlements to {:?}", b[a1].pos());

    }
    if want("8") {
    // ---- 8. the tunnels: the rocks from Saradomin's tunnel into the middle cavern are mined
    b[a2].tele(0, 2423, 3077);
    step(&mut b, 1200).await?;
    b[a2].ss.out.op_loc(1, 4464, 2423, 3073, true); // castlewars_table_pickaxes
    wait(&mut b, a2, 10, "pickaxe", |bt| bt.has(1265)).await?;
    b[a2].tele(0, 2412, 9503);
    step(&mut b, 1500).await?;
    b[a2].ss.out.op_loc(1, cw::LOC_ROCKS, 2409, 9503, true);
    wait(&mut b, a2, 20, "rocks cleared", |bt| bt.w.loc_changed(2409, 9503).is_some()).await?;
    println!("PASS 8 (tunnels): the rocks at 2409,9503 mined with the table's pickaxe");

    }
    if want("9") {
    // ---- 9. tickets: the game ends 1-0 (Saradomin shut-out win: 3 each, Zamorak 1)
    let t0: Vec<u32> = b.iter().map(|x| x.w.inv.count(cw::OBJ_TICKET)).collect();
    b[a1].ss.out.cheat("~cwtime 2");
    for i in 0..4 { wait(&mut b, i, 20, "game over", |bt| bt.view().team == 0 && cw::in_lobby(bt.pos().0, bt.pos().1)).await?; }
    step(&mut b, 1200).await?;
    let got: Vec<u32> = b.iter().zip(&t0).map(|(x, t)| x.w.inv.count(cw::OBJ_TICKET) - t).collect();
    anyhow::ensure!(got == vec![3, 3, 1, 1], "FAIL 9: tickets {got:?}, expected [3, 3, 1, 1] (shut-out win 3, loss 1)");
    for i in 0..4 { anyhow::ensure!(b[i].worn(1) == 0 && !b[i].has(cw::OBJ_BARRICADE) && !b[i].has(cw::OBJ_TOOLKIT), "FAIL 9: {} kept game items", b[i].name); }
    println!("PASS 9 (win and loss): tickets {got:?}; the cloaks and game items are gone");
    // a 0-0 draw: 1 each
    b[a1].ss.out.cheat("~cwtime 300");
    step(&mut b, 600).await?;
    for (i, (loc, (x, z))) in [(a1, (cw::LOC_SARA_PORTAL, cw::SARA_PORTAL)), (b1, (cw::LOC_ZAM_PORTAL, cw::ZAM_PORTAL)), (a2, (cw::LOC_SARA_PORTAL, cw::SARA_PORTAL)), (g1, (cw::LOC_ZAM_PORTAL, cw::ZAM_PORTAL))] {
        op_until(&mut b, i, 20, "portal again", |o| o.op_loc(1, loc, x, z, true), |bt| cw::in_waiting(bt.pos().0, bt.pos().1) != 0).await?;
    }
    b[a1].ss.out.cheat("~cwtime 3");
    for i in 0..4 { wait(&mut b, i, 20, "second game", |bt| bt.view().team != 0).await?; }
    step(&mut b, 1200).await?;
    let t1: Vec<u32> = b.iter().map(|x| x.w.inv.count(cw::OBJ_TICKET)).collect();
    b[a1].ss.out.cheat("~cwtime 2");
    for i in 0..4 { wait(&mut b, i, 20, "second game over", |bt| bt.view().team == 0 && cw::in_lobby(bt.pos().0, bt.pos().1)).await?; }
    step(&mut b, 1200).await?;
    let got: Vec<u32> = b.iter().zip(&t1).map(|(x, t)| x.w.inv.count(cw::OBJ_TICKET) - t).collect();
    anyhow::ensure!(got == vec![1, 1, 1, 1], "FAIL 9: draw tickets {got:?}, expected 1 each");
    println!("PASS 9 (draw): 0-0, tickets {got:?}");

    }
    // ---- 10. the scoreboard (rev 377's interface) and the exchange (the shop frame): a red decorative helm, 4 tickets
    let (sx, sz) = (2437, 3086);
    op_until(&mut b, a1, 20, "scoreboard", |o| o.op_loc(1, cw::LOC_SCOREBOARD, sx, sz, true), |bt| bt.w.main_if == Some(cw::IF_SCOREBOARD)).await?;
    let board = (b[a1].w.texts.get(&cw::COM_SCOREBOARD_SARA).cloned().unwrap_or_default(), b[a1].w.texts.get(&cw::COM_SCOREBOARD_ZAM).cloned().unwrap_or_default());
    anyhow::ensure!(board.0.starts_with("Saradomin: ") && board.1.starts_with("Zamorak: "), "FAIL 10: scoreboard {board:?}");
    println!("PASS 10a (scoreboard): {board:?}");
    b[a1].ss.out.close_modal();
    let tickets = b[a1].w.inv.count(cw::OBJ_TICKET);
    let nid = lanthus(&b[a1].w).context("FAIL 10: Lanthus not in view")?;
    b[a1].ss.out.op_npc(4, nid);
    wait(&mut b, a1, 10, "the exchange", |bt| bt.w.main_if == Some(swarm::ids::IF_SHOP)).await?;
    let title = b[a1].w.texts.get(&cw::COM_SHOP_TITLE).cloned().unwrap_or_default();
    anyhow::ensure!(title == "Castle Wars Ticket Exchange", "FAIL 10: exchange title {title:?}");
    b[a1].ss.out.inv_button(2, cw::OBJ_RED_HELM, 0, swarm::ids::COM_SHOP_INV);
    wait(&mut b, a1, 10, "the helm", |bt| bt.has(cw::OBJ_RED_HELM)).await?;
    anyhow::ensure!(b[a1].w.inv.count(cw::OBJ_TICKET) == tickets - 4, "FAIL 10: tickets {} -> {}", tickets, b[a1].w.inv.count(cw::OBJ_TICKET));
    b[a1].ss.out.close_modal();
    println!("PASS 10 (exchange): a red decorative helm for 4 tickets ({} -> {})", tickets, b[a1].w.inv.count(cw::OBJ_TICKET));
    // ---- 11. a god's portal: Zamorak's unholy symbol worn into Saradomin's portal makes a rabbit until the game starts
    op_until(&mut b, a1, 20, "an unholy symbol", |o| o.cheat("give blessedsnake 1"), |bt| bt.has(cw::OBJ_UNHOLY_SYMBOL)).await?;
    let s = b[a1].w.inv.first_slot(cw::OBJ_UNHOLY_SYMBOL).context("FAIL 11: no unholy symbol")?;
    b[a1].ss.out.wield_slot(cw::OBJ_UNHOLY_SYMBOL, s);
    wait(&mut b, a1, 10, "symbol worn", |bt| bt.worn(2) == cw::OBJ_UNHOLY_SYMBOL).await?;
    op_until(&mut b, a1, 20, "Saradomin portal", |o| o.op_loc(1, cw::LOC_SARA_PORTAL, cw::SARA_PORTAL.0, cw::SARA_PORTAL.1, true), |bt| cw::in_waiting(bt.pos().0, bt.pos().1) != 0).await?;
    wait(&mut b, a1, 10, "a rabbit", |bt| bt.w.others.npc.get(&0) == Some(&cw::NPC_RABBIT)).await?;
    let me = b[a1].w.others.npc.get(&0).copied();
    op_until(&mut b, a1, 20, "waiting-room exit", |o| o.op_loc(1, cw::LOC_SARA_WAIT_EXIT, cw::SARA_WAIT_EXIT.0, cw::SARA_WAIT_EXIT.1, true), |bt| cw::in_lobby(bt.pos().0, bt.pos().1)).await?;
    wait(&mut b, a1, 10, "a player again", |bt| !bt.w.others.npc.contains_key(&0)).await?;
    println!("PASS 11 (god items): the unholy symbol into Saradomin's portal: drawn as npc {me:?} (rabbit {}), a player again on leaving", cw::NPC_RABBIT);
    for x in b.iter_mut() { x.ss.out.resume(); x.ss.out.logout(); x.ss.flush().await?; }
    tokio::time::sleep(Duration::from_secs(1)).await;
    println!("ALL PASS");
    Ok(())
}

/// a whole game played by swarm::castlewars::Brain, `n` a side (2n bots through the Guthix portal), no cheats once
/// it starts. Stats are spread over combat 30..90 so every role shows up.
async fn full_game(ep: &Endpoint, prefix: &str, n: usize) -> Result<()> {
    let names: Vec<String> = (0..2 * n).map(|i| format!("{prefix}g{i}")).collect();
    let mut b = setup(ep, &names, &[]).await?;
    let total = b.len();
    for (i, bt) in b.iter_mut().enumerate() {
        let lvl = 30 + (i * 60 / total.max(1)) as u8;
        for s in ["attack", "strength", "defence", "hitpoints", "thieving", "mining"] { bt.ss.out.cheat(&format!("setstat {s} {lvl}")); }
    }
    step(&mut b, 1500).await?;
    let t0: Vec<u32> = b.iter().map(|x| x.w.inv.count(cw::OBJ_TICKET)).collect();
    let mut brains: Vec<cw::Brain> = (0..total).map(|_| cw::Brain::default()).collect();
    let start = Instant::now();
    let mut started = false;
    let mut last_log = Instant::now();
    let mut final_line = String::new();
    let mut doing: Vec<String> = vec![String::new(); total];
    // how long each team's flag stays Taken (the stall bound) and the longest seen
    let mut taken_since: [Option<Instant>; 2] = [None, None];
    let mut taken_max = [0u64; 2];
    let mut seen_state = 0u64;
    loop {
        anyhow::ensure!(start.elapsed() < Duration::from_secs(40 * 60), "FAIL: the game didn't finish in 40 minutes");
        for (_, m) in b[0].w.recent.iter().filter(|(s, m)| *s > seen_state && m.starts_with("cw phase")) { println!("    controller: {m}"); }
        seen_state = b[0].w.msg_seq;
        for i in 0..total {
            let bt = &mut b[i]; let (w, out) = (&bt.w, &mut bt.ss.out);
            if let Some(d) = brains[i].tick(w, out, i as u32) { doing[i] = d; } else { doing[i] = "waiting".into(); }
        }
        step(&mut b, 300).await?;
        for (i, bt) in b.iter().enumerate() {
            if let Some((_, m)) = bt.w.recent.iter().rev().find(|(_, m)| m.starts_with("The game is over")) { if i == 0 { final_line = m.clone(); } }
        }
        let waiting = b.iter().filter(|x| cw::in_waiting(x.pos().0, x.pos().1) != 0).count();
        let playing = b.iter().filter(|x| x.view().team != 0).count();
        // everyone in a waiting room: the controller's own 2-minute countdown starts the game (no cheat)
        if !started && waiting == total { println!("all {total} waiting ({} Saradomin, {} Zamorak)", b.iter().filter(|x| cw::in_waiting(x.pos().0, x.pos().1) == cw::SARA).count(), b.iter().filter(|x| cw::in_waiting(x.pos().0, x.pos().1) == cw::ZAM).count()); started = true; }
        {
            let v = b.iter().map(|x| x.view()).find(|v| v.team != 0).unwrap_or_default();
            for t in 0..2 {
                if v.flag[t] == cw::Flag::Taken { let s0 = *taken_since[t].get_or_insert_with(Instant::now); taken_max[t] = taken_max[t].max(s0.elapsed().as_secs()); } else { taken_since[t] = None; }
            }
        }
        if last_log.elapsed() > Duration::from_secs(30) {
            last_log = Instant::now();
            // every standard carrier: ours (where it is, what its brain does) and any other a bot sees (pid, name)
            for (i, x) in b.iter().enumerate() {
                let c = cw::my_standard(&x.w);
                if c != 0 { println!("    CARRIER {} ({:?}) holds the {} standard at {:?} hp {} doing {:?}", x.name, brains[i].role, if c == cw::SARA { "Saradomin" } else { "Zamorak" }, x.pos(), x.hp(), doing[i]); }
            }
            let mut seen: std::collections::BTreeMap<String, usize> = Default::default();
            for x in b.iter() { for p in x.w.others.order.iter() { if cw::standard_of(&x.w, *p) != 0 { *seen.entry(format!("pid {p} {:?}", x.w.others.names.get(p))).or_default() += 1; } } }
            if !seen.is_empty() { println!("    carriers in view: {seen:?}"); }
            // the raw overlay varps of two bots (one a side), and the controller's own view
            for x in b.iter().take(2) {
                let var = |id: u16| x.w.varps.get(&id).copied().unwrap_or(0);
                println!("    {} frame {} hud sara {:#010x} zam {:#010x} mins {}", x.name, x.w.frames, var(cw::VARP_HUD_SARA), var(cw::VARP_HUD_ZAM), var(cw::VARP_HUD_MINS));
            }
            b[0].ss.out.cheat("~cwstate");
            let v = b.iter().map(|x| x.view()).find(|v| v.team != 0).unwrap_or_default();
            let mut roles: std::collections::BTreeMap<String, usize> = Default::default();
            for (i, br) in brains.iter().enumerate() { if b[i].view().team != 0 { *roles.entry(format!("{:?}", br.role)).or_default() += 1; } }
            let mut acts: std::collections::BTreeMap<&str, usize> = Default::default();
            for d in &doing { *acts.entry(d.as_str()).or_default() += 1; }
            println!("[{:>4}s] playing {playing} waiting {waiting} | score {:?} flags {:?} {} min left | roles {roles:?} | {acts:?}", start.elapsed().as_secs(), v.score, v.flag, v.minutes);
        }
        if started && playing == 0 && waiting < total && brains.iter().all(|br| br.games >= 1) { break; }
        if started && !final_line.is_empty() && playing == 0 { break; }
    }
    step(&mut b, 2000).await?;
    let got: Vec<(String, u32, u8)> = b.iter().zip(&t0).zip(&brains).map(|((x, t), br)| (x.name.clone(), x.w.inv.count(cw::OBJ_TICKET) - t, br.team)).collect();
    println!("FINAL: {final_line}");
    for team in [cw::SARA, cw::ZAM] {
        let row: Vec<String> = got.iter().filter(|g| g.2 == team).map(|g| format!("{} {}", g.0, g.1)).collect();
        println!("  {} tickets: {}", if team == cw::SARA { "Saradomin" } else { "Zamorak" }, row.join(", "));
    }
    println!("longest Taken: Saradomin's {} s, Zamorak's {} s", taken_max[0], taken_max[1]);
    println!("captures by bots: {}; deaths seen: {}", brains.iter().map(|b| b.captures).sum::<u32>(), b.iter().map(|x| x.w.recent.iter().filter(|(_, m)| m.contains("you are dead")).count()).sum::<usize>());
    for x in b.iter_mut() { x.ss.out.logout(); x.ss.flush().await?; }
    Ok(())
}
