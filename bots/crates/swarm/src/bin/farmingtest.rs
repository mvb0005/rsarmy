//! Farming F1 test (docs/factions/features/farming.md, "Exit criterion"). TEST WORLD ONLY (tw-farming): it uses
//! staff cheats and debugprocs. Never point it at world-0.
//!   scripts/testworld.sh forward farming &   (web 18928, game 53634)
//!   cargo run --release --bin farmingtest -- --port 53634 --web-port 18928 --content /home/mvb/rsarmy/wt/content-farming
//! At the Falador patches, one crop each in an allotment, the flower patch and the herb patch: rake, compost, plant,
//! water, disease, cure, death and clear, protect by payment, harvest with lives; the bin's rot cycle; leprechaun
//! store and noting; and a second account at the same patch seeing its own (weedy) patch. Growth is driven by the
//! test world's clock cheat (~farmadvance). Ids come from the content checkout's pack files.
//! `--phase drops`: kill the Lumbridge farmers (seed drop 2/19, allotment seed table) until a seed lands.
//! `--phase trees` (F2): the Falador Park tree patch: rake, a sapling from a plant pot, trowel, acorn and can, compost,
//! plant, disease and pruning, Heskel's protection, growth, check-health, chopping to a stump, regrowth, digging the
//! stump for roots, Heskel felling a tree for 200 coins, a tree dying.
//! `--phase cure`: the bot's own farm run (task::farming::step through the real Exec) plants, sees a disease the
//! test cheat put on its growing potatoes, comes back and cures it with plant cure.
//! `--phase f2`: a fruit tree (Catherby), a bush (Rimmington) and a hops patch (Lumbridge), each through its cycle:
//! rake, plant (a sapling grown from a plant pot for the fruit tree), disease and its cure, the gardener's protection,
//! growth, check-health, picking and regrowth, chopping and the stump, hops watering and harvest, clearing.
//! `--phase stale`: the stale-view reproduction (a weed regrows at the 5-minute tick of a raked, empty allotment; an
//! op that catches up and refuses must carry the new view). Natural: it waits for the account's next growth tick.
//! `--phase restart-check` (after `kubectl rollout`-free container restart) checks a planted crop kept its stage.
use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use swarm::net::{self, Endpoint, Session};
use swarm::world::World;
use tokio::io::AsyncReadExt;

struct Ids { obj: HashMap<String, u16>, loc: HashMap<String, u16>, npc: HashMap<String, u16>, com: HashMap<String, u16> }
impl Ids {
    fn load(content: &str) -> Result<Ids> {
        let rd = |k: &str| -> Result<HashMap<String, u16>> {
            let t = std::fs::read_to_string(format!("{content}/pack/{k}.pack")).with_context(|| format!("{content}/pack/{k}.pack"))?;
            Ok(t.lines().filter_map(|l| l.split_once('=')).filter_map(|(i, n)| Some((n.trim().to_string(), i.trim().parse().ok()?))).collect())
        };
        Ok(Ids { obj: rd("obj")?, loc: rd("loc")?, npc: rd("npc")?, com: rd("interface")? })
    }
    fn o(&self, n: &str) -> u16 { *self.obj.get(n).unwrap_or_else(|| panic!("obj {n}")) }
    fn l(&self, n: &str) -> u16 { *self.loc.get(n).unwrap_or_else(|| panic!("loc {n}")) }
    fn n(&self, n: &str) -> u16 { *self.npc.get(n).unwrap_or_else(|| panic!("npc {n}")) }
    fn c(&self, n: &str) -> u16 { *self.com.get(n).unwrap_or_else(|| panic!("com {n}")) }
}

struct Bot { name: String, ss: Session, w: World, rbuf: Vec<u8> }
impl Bot {
    async fn login(ep: &Endpoint, name: &str) -> Result<Bot> {
        let (stream, enc, dec) = net::connect(ep, name, "rsarmy-rc").await?;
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
    async fn send(&mut self) -> Result<()> { self.ss.flush().await }
    async fn cheat(&mut self, c: &str) -> Result<()> { self.ss.out.cheat(c); self.send().await?; self.pump(700).await }
    /// the loc type this player is shown on a tile (the view), if the server ever changed it
    fn shown(&self, x: i32, z: i32) -> Option<u16> { self.w.loc_changed(x, z) }
    fn count(&self, id: u16) -> u32 { self.w.inv.count(id) }
    async fn wait<F: Fn(&Bot) -> bool>(&mut self, what: &str, secs: u64, f: F) -> Result<()> {
        let t = Instant::now();
        while !f(self) {
            if t.elapsed() > Duration::from_secs(secs) {
                bail!("{}: timed out waiting for {what} (last messages: {:?})", self.name, self.w.recent.iter().rev().take(4).map(|(_, m)| m.clone()).collect::<Vec<_>>());
            }
            // continue any open dialogue
            self.ss.out.keepalive(); self.send().await?; self.pump(300).await?;
        }
        Ok(())
    }
    async fn wait_msg(&mut self, seq: u64, needle: &str, secs: u64) -> Result<()> {
        let n = needle.to_string();
        self.wait(&format!("message '{needle}'"), secs, move |b| b.w.msg_since(seq, &n)).await?;
        // the view the same tick set can land in a later read than its message: drain the rest of that tick
        self.pump(700).await
    }
    /// use an inventory item on the patch tile (the client sends the type it was shown)
    async fn use_on(&mut self, x: i32, z: i32, base: u16, obj: u16) -> Result<u64> { self.use_on_from(x, z, (x, z), base, obj).await }
    async fn use_on_from(&mut self, x: i32, z: i32, approach: (i32, i32), base: u16, obj: u16) -> Result<u64> {
        let slot = self.w.inv.first_slot(obj).with_context(|| format!("{}: no obj {obj} in inventory", self.name))?;
        let id = self.shown(x, z).unwrap_or(base);
        let seq = self.w.msg_seq;
        // walk to the loc's own tile: the server pathfinds to the nearest tile that reaches it
        self.ss.out.op_loc_u(id, x, z, approach, obj, slot, false); self.send().await?;
        Ok(seq)
    }
    /// drop every stack of these objs (weeds, empty vials: the test needs the room)
    async fn drop_all(&mut self, objs: &[u16]) -> Result<()> {
        loop {
            let Some((i, o)) = self.w.inv.slots.iter().enumerate().find_map(|(i, s)| s.filter(|(o, _)| objs.contains(o)).map(|(o, _)| (i, o))) else { return Ok(()) };
            self.ss.out.drop_slot(o, i); self.send().await?; self.pump(700).await?;
        }
    }
    async fn op(&mut self, op: u8, x: i32, z: i32, base: u16) -> Result<u64> { self.op_from(op, x, z, (x, z), base).await }
    async fn op_from(&mut self, op: u8, x: i32, z: i32, approach: (i32, i32), base: u16) -> Result<u64> {
        let id = self.shown(x, z).unwrap_or(base);
        let seq = self.w.msg_seq;
        self.ss.out.op_loc_from(op, id, x, z, approach, false); self.send().await?;
        Ok(seq)
    }
}

fn pass(s: &str) { println!("PASS {s}"); }

#[tokio::main]
async fn main() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (mut host, mut port, mut web_port) = ("127.0.0.1".to_string(), 53634u16, 18928u16);
    let mut key = format!("{root}/keys/login-rsa.json");
    let mut content = "/home/mvb/rsarmy/wt/content-farming".to_string();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs() % 100000;
    let (mut a_name, mut b_name, mut phase) = (format!("fma{stamp}"), format!("fmb{stamp}"), "all".to_string());
    let mut expect: u32 = 0;
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => host = v()?, "--port" => port = v()?.parse()?, "--web-port" => web_port = v()?.parse()?,
            "--key" => key = v()?, "--content" => content = v()?, "--a" => a_name = v()?, "--b" => b_name = v()?,
            "--phase" => phase = v()?, "--expect" => expect = v()?.parse()?, _ => bail!("unknown arg {k}"),
        }
    }
    anyhow::ensure!(port != 43594, "refusing to run against world-0's port (43594): farmingtest uses cheats");
    let ids = Ids::load(&content)?;
    let ep = Endpoint::new(&host, port, web_port, &key).await?;
    // Falador: allotment north-west (patch 0, loc377_8550), flower (2, 7847), herb (3, 8150), bin (4, 7836)
    let (ax, az, abase) = (3050, 3307, ids.l("loc377_8550"));
    let (fx, fz, fbase) = (3054, 3307, ids.l("loc377_7847"));
    let (hx, hz, hbase) = (3058, 3311, ids.l("loc377_8150"));
    let (bx, bz, bbase) = (3056, 3312, ids.l("loc377_7836"));
    let child = |n: u32| ids.l(&format!("loc377_{n}"));
    let (rake, dibber, spade, can8, compost, supercompost, cure) =
        (ids.o("obj377_5341"), ids.o("obj377_5343"), ids.o("spade"), ids.o("obj377_5340"), ids.o("obj377_6032"), ids.o("obj377_6034"), ids.o("obj377_6036"));
    let (potato_seed, marigold_seed, guam_seed, weeds) = (ids.o("obj377_5318"), ids.o("obj377_5096"), ids.o("obj377_5291"), ids.o("obj377_6055"));
    let (potato, marigolds, grimy_guam, bucket, cert_potato) = (ids.o("potato"), ids.o("obj377_6010"), ids.o("unidentified_guam"), ids.o("bucket_empty"), ids.o("cert_potato"));
    let (vial, onion_seed) = (ids.o("vial_empty"), ids.o("obj377_5319"));

    let mut a = Bot::login(&ep, &a_name).await?;
    a.pump(2500).await?;
    if phase == "restart-check" {
        a.pump(1500).await?;
        let s = a.shown(ax, az);
        println!("after restart: {a_name} sees {:?} at the allotment (potato seed {}, potato plants {}..{})", s, child(8558), child(8559), child(8561));
        // at least as far along as before the restart: the stage it had, or a later potato stage
        let ok = (expect..=8562).any(|l| s == Some(child(l)));
        anyhow::ensure!(ok, "FAIL restart: want potato stage later loc {expect} or later, got {s:?}");
        pass(&format!("restart: the crop kept its stage (shown {s:?}, was later loc {expect})"));
        return Ok(());
    }
    if phase == "drops" {
        return drops(&mut a, &ids).await;
    }
    if phase == "sites" {
        return sites(&ep, &ids, &content, a, &a_name).await;
    }
    if let Some(at) = phase.strip_prefix("stand:") {
        // a body to spectate (the terrain screenshots): tutorial done, teleported, kept logged in for 150 s
        for c in ["setvar tutorial 1000".to_string(), format!("tele {at}")] { a.cheat(&c).await?; }
        a.ss.out.logout(); a.send().await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
        let mut a = Bot::login(&ep, &a_name).await?;
        a.pump(2000).await?;
        println!("{a_name} standing at {:?}", a.w.pos());
        for _ in 0..150 { a.ss.out.keepalive(); a.send().await?; a.pump(1000).await?; }
        return Ok(());
    }
    if phase == "cure" {
        return cure_phase(&ep, a, &a_name).await;
    }
    if phase == "f2" {
        return f2_phase(&ep, &ids, a, &a_name).await;
    }
    if phase == "trees" {
        return trees(&ep, &ids, a, &a_name).await;
    }
    if phase == "stale" {
        return stale(&ep, &ids, a, &a_name, (ax, az, abase)).await;
    }
    for c in ["setvar tutorial 1000", "tele 0,47,51,45,45", "setstat farming 99", "setstat thieving 99"] { a.cheat(c).await?; }
    // relog: the login script opens the side tabs (the inventory included) only once the tutorial is done
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut a = Bot::login(&ep, &a_name).await?;
    a.pump(2500).await?;
    let xp0 = a.w.stats.get(&19).map_or(0, |s| s.0);
    // drop the starter kit: the harvests need the room
    let starter: Vec<(usize, u16)> = a.w.inv.slots.iter().enumerate().filter_map(|(i, s)| s.map(|(o, _)| (i, o))).collect();
    for (i, o) in starter { a.ss.out.drop_slot(o, i); a.send().await?; a.pump(700).await?; }
    // the cheats' give names are obj debugnames
    for (o, n) in [("obj377_5341", 1), ("obj377_5343", 1), ("spade", 1), ("obj377_5340", 1), ("obj377_6032", 3), ("obj377_6034", 1),
                   ("obj377_6036", 2), ("obj377_5318", 6), ("obj377_5096", 1), ("obj377_5291", 2)] {
        a.cheat(&format!("give {o} {n}")).await?;
    }
    a.pump(1500).await?;
    println!("{a_name} at {:?}, inventory used {}; sees allotment {:?} (weeds {}), flower {:?}, herb {:?}, bin {:?}",
        a.w.pos(), a.w.inv.used(), a.shown(ax, az), child(8576), a.shown(fx, fz), a.shown(hx, hz), a.shown(bx, bz));
    anyhow::ensure!(a.count(rake) == 1 && a.count(potato_seed) == 6, "setup failed: the give cheats didn't work (is {a_name} staff 4 on the test world?)");
    anyhow::ensure!(a.shown(ax, az) == Some(child(8576)), "FAIL view: a fresh account should be sent the weedy allotment child");
    pass("view: a fresh account sees its weedy allotment (loc view on login)");

    // ---- allotment: rake, compost, plant, water ----
    let seq = a.use_on(ax, az, abase, rake).await?;
    a.wait_msg(seq, "successfully clear the patch", 40).await?;
    anyhow::ensure!(a.shown(ax, az) == Some(child(8573)), "FAIL rake: allotment shows {:?}, want the clear patch {}", a.shown(ax, az), child(8573));
    pass(&format!("rake: 3 weeds raked (weeds in inventory {}), patch clear", a.count(weeds)));
    let seq = a.use_on(ax, az, abase, compost).await?;
    a.wait_msg(seq, "with compost", 20).await?;
    pass("compost: allotment treated");
    let seq = a.use_on(ax, az, abase, potato_seed).await?;
    a.wait_msg(seq, "You plant 3", 20).await?;
    a.wait("the potato seed child", 10, |b| b.shown(ax, az) == Some(child(8558))).await?;
    pass("plant: 3 potato seeds, allotment shows the seed stage");
    let seq = a.use_on(ax, az, abase, can8).await?;
    a.wait_msg(seq, "You water", 20).await?;
    a.wait("the watered child", 10, |b| b.shown(ax, az) == Some(child(8563))).await?;
    pass("water: watered seed stage shown, can now (7)");
    // region change and back, then a relog: the view must survive both
    a.cheat("tele 0,50,50,22,18").await?; a.pump(1500).await?;
    anyhow::ensure!(a.shown(ax, az).is_none(), "the allotment should be out of view in Lumbridge");
    a.cheat("tele 0,47,51,45,45").await?;
    a.wait("the watered view after a region change", 10, |b| b.shown(ax, az) == Some(child(8563))).await?;
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut a = Bot::login(&ep, &a_name).await?;
    a.wait("the watered view after a relog", 15, |b| b.shown(ax, az) == Some(child(8563))).await?;
    pass("region change + relog: the patch view is re-sent each time (watered seed stage)");

    // ---- a second account at the same patch sees its own ----
    let mut b = Bot::login(&ep, &b_name).await?;
    b.pump(2000).await?;
    for c in ["setvar tutorial 1000", "tele 0,47,51,45,45"] { b.cheat(c).await?; }
    b.ss.out.logout(); b.send().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut b = Bot::login(&ep, &b_name).await?;
    b.pump(1500).await?;
    println!("{b_name} sees allotment {:?}; {a_name} sees {:?}", b.shown(ax, az), a.shown(ax, az));
    anyhow::ensure!(b.shown(ax, az) == Some(child(8576)) && a.shown(ax, az) == Some(child(8563)), "FAIL personal: the two accounts should see different patches");
    for c in ["setstat farming 10", "give obj377_5341 1", "give obj377_5343 1", "give obj377_5319 3"] { b.cheat(c).await?; }
    let seq = b.use_on(ax, az, abase, ids.o("obj377_5341")).await?;
    b.wait_msg(seq, "successfully clear", 40).await?;
    let seq = b.use_on(ax, az, abase, onion_seed).await?;
    b.wait_msg(seq, "You plant 3", 20).await?;
    b.wait("B's onion seed stage", 10, |x| x.shown(ax, az) == Some(child(8580))).await?;
    a.pump(1200).await?;
    println!("{b_name} sees {:?} (onion seeds {}); {a_name} still sees {:?} (watered potato seeds {})", b.shown(ax, az), child(8580), a.shown(ax, az), child(8563));
    anyhow::ensure!(a.shown(ax, az) == Some(child(8563)), "FAIL personal: B's planting changed what A sees");
    pass("personal: two accounts at the same allotment each see their own crop (A potatoes, B onions)");
    b.ss.out.logout(); b.send().await?;

    // ---- disease, cure, grow; disease again, death, clear ----
    a.cheat("~farmadvance 10").await?;
    // one tick, or two when the minute turned during the test: potato plant stage 2 (8559) or 3 (8560)
    a.wait("growth past the seed stage", 10, |b| b.shown(ax, az) == Some(child(8559)) || b.shown(ax, az) == Some(child(8560))).await?;
    let stage = if a.shown(ax, az) == Some(child(8559)) { 8559 } else { 8560 };
    pass(&format!("growth: the 10-minute tick -> potato plant (later loc {stage}); watering lasted one cycle"));
    a.cheat("~farmdisease 0").await?;
    a.wait("the diseased child", 10, move |b| b.shown(ax, az) == Some(child(stage + 8))).await?;
    let seq = a.use_on(ax, az, abase, cure).await?;
    a.wait_msg(seq, "restored to health", 20).await?;
    a.wait("the cured child", 10, move |b| b.shown(ax, az) == Some(child(stage))).await?;
    pass("disease + cure: the diseased stage shown, plant cure restores it");
    a.cheat("~farmdisease 0").await?;
    a.cheat("~farmadvance 10").await?;
    a.wait("the dead child", 10, move |b| b.shown(ax, az) == Some(child(stage + 11))).await?;
    pass("death: a diseased crop dies at its next tick");
    let seq = a.use_on(ax, az, abase, spade).await?;
    a.wait_msg(seq, "cleared this patch", 20).await?;
    a.wait("the clear patch", 10, |b| b.shown(ax, az) == Some(child(8573))).await?;
    pass("clear: the dead crop dug up, patch clear");

    // ---- protect by payment (Elstan, Pay (north-west): 2 buckets of compost for potatoes), grow, harvest ----
    // compost again first: clearing the dead crop reset the soil, and the harvest below counts on 3 + 1 lives
    a.cheat("give obj377_6032 1").await?;
    let seq = a.use_on(ax, az, abase, compost).await?;
    a.wait_msg(seq, "with compost", 20).await?;
    let seq = a.use_on(ax, az, abase, potato_seed).await?;
    a.wait_msg(seq, "You plant 3", 20).await?;
    a.cheat("give obj377_6032 2").await?;
    let elstan = ids.n("npc377_2323");
    let nid = a.w.npcs.list.iter().find(|n| n.ntype == elstan).map(|n| n.nid).context("Elstan is not in view")?;
    a.ss.out.op_npc(2, nid); a.send().await?;
    a.wait("the payment choice", 15, |b| b.w.chat == Some(ids.c("multi2"))).await?;
    a.ss.out.if_button(ids.c("multi2:com_1")); a.send().await?;
    a.pump(1500).await?;
    a.ss.out.resume(); a.send().await?; a.pump(800).await?;
    let seq = a.op(2, ax, az, abase).await?;
    a.wait_msg(seq, "A gardener is looking after this patch", 15).await?;
    pass(&format!("payment: Elstan took 2 compost (left {}) and protects the allotment", a.count(compost)));
    for _ in 0..4 { a.cheat("~farmadvance 10").await?; }
    a.wait("the grown potatoes", 10, |b| b.shown(ax, az) == Some(child(8562))).await?;
    pass("growth: 4 ticks to fully grown (no disease while protected)");
    a.drop_all(&[weeds, vial]).await?;
    let p0 = a.count(potato);
    let seq = a.op(1, ax, az, abase).await?;
    a.wait("the harvest to end", 120, move |b| b.w.msg_since(seq, "now empty") || b.w.msg_since(seq, "run out of inventory space")).await?;
    let mut got = a.count(potato) - p0;
    let mut seq = seq;
    let mut round = 0;
    while !a.w.msg_since(seq, "now empty") {
        // a big yield: drop this lot and pick the rest (the lives carry on), as often as the pack fills
        round += 1;
        anyhow::ensure!(round <= 6, "FAIL harvest: still not empty after {round} packs");
        println!("harvest: inventory full after {got}; dropping them and picking the rest");
        a.drop_all(&[potato]).await?;
        seq = a.op(1, ax, az, abase).await?;
        a.wait("the harvest to end", 120, move |b| b.w.msg_since(seq, "now empty") || b.w.msg_since(seq, "run out of inventory space")).await?;
        got += a.count(potato);
    }
    println!("harvest: {got} potatoes from 4 lives (3 + compost) at Farming 99");
    anyhow::ensure!(got >= 4, "FAIL harvest: {got} potatoes, want at least the 4 lives");
    a.wait("the clear patch", 10, |b| b.shown(ax, az) == Some(child(8573))).await?;
    pass(&format!("harvest with lives: {got} potatoes, then the patch is empty"));
    // the tool leprechaun notes them (and frees the room)
    let lep = ids.n("npc377_3021");
    let nid = a.w.npcs.list.iter().find(|n| n.ntype == lep).map(|n| n.nid).context("the tool leprechaun is not in view")?;
    let np = a.count(potato);
    let slot = a.w.inv.first_slot(potato).context("no potatoes to note")?;
    a.ss.out.op_npc_u(nid, potato, slot); a.send().await?;
    a.wait("noted potatoes", 20, move |b| b.count(cert_potato) == np && b.count(potato) == 0).await?;
    pass(&format!("leprechaun: {np} potatoes noted"));

    // ---- flower: rake, compost, plant, water, disease + cure, death + clear; then grow and pick ----
    a.drop_all(&[weeds, vial]).await?;
    a.cheat("give obj377_5096 1").await?;
    a.cheat("give obj377_6032 1").await?;
    let seq = a.use_on(fx, fz, fbase, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    let seq = a.use_on(fx, fz, fbase, compost).await?;
    a.wait_msg(seq, "with compost", 20).await?;
    let seq = a.use_on(fx, fz, fbase, marigold_seed).await?;
    a.wait_msg(seq, "You plant", 20).await?;
    let can = (1..=8).rev().map(|d| ids.o(&format!("obj377_{}", 5332 + d))).find(|&c| a.count(c) > 0).context("no watering can")?;
    let seq = a.use_on(fx, fz, fbase, can).await?;
    a.wait_msg(seq, "You water", 20).await?;
    a.wait("the watered marigold", 10, |b| b.shown(fx, fz) == Some(child(7872))).await?;
    a.cheat("~farmadvance 5").await?;
    a.wait("a marigold stage", 10, |b| (7868..=7870).any(|l| b.shown(fx, fz) == Some(child(l)))).await?;
    let st = (7868..=7870).find(|&l| a.shown(fx, fz) == Some(child(l))).unwrap();
    a.cheat("~farmdisease 2").await?;
    a.wait("the diseased marigold", 10, move |b| b.shown(fx, fz) == Some(child(st + 8))).await?;
    a.cheat("give obj377_6036 1").await?;
    let seq = a.use_on(fx, fz, fbase, cure).await?;
    a.wait_msg(seq, "restored to health", 20).await?;
    a.cheat("~farmdisease 2").await?;
    a.cheat("~farmadvance 5").await?;
    a.wait("the dead marigold", 10, move |b| b.shown(fx, fz) == Some(child(st + 11))).await?;
    let seq = a.use_on(fx, fz, fbase, spade).await?;
    a.wait_msg(seq, "cleared this patch", 20).await?;
    pass("flower: rake, compost, plant, water, disease + cure, death + clear");
    let seq = a.use_on(fx, fz, fbase, marigold_seed).await?;
    a.wait_msg(seq, "You plant", 20).await?;
    // a flower can catch disease while it grows (ours: 12/128 a cycle): cure it whenever it does
    let t = Instant::now();
    while a.shown(fx, fz) != Some(child(7871)) {
        anyhow::ensure!(t.elapsed() < Duration::from_secs(60), "FAIL flower: never grew ({:?})", a.shown(fx, fz));
        let s = a.shown(fx, fz).unwrap_or(0);
        if [7876, 7877, 7878].iter().any(|&c| child(c) == s) {
            a.cheat("give obj377_6036 1").await?;
            let seq = a.use_on(fx, fz, fbase, cure).await?; a.wait_msg(seq, "restored", 20).await?;
            a.wait("the cured flower shown", 10, move |b| b.shown(fx, fz) != Some(s)).await?;
            println!("flower: diseased on the way, cured");
        } else if [7879, 7880, 7881, 7882].iter().any(|&c| child(c) == s) {
            bail!("FAIL flower: the marigold died while the test drove it");
        } else {
            // every growth tick changes the view (a stage or a disease): wait for it, or a second advance could kill
            // a disease the test hasn't seen yet
            a.cheat("~farmadvance 5").await?;
            a.wait("the next stage's view", 10, move |b| b.shown(fx, fz) != Some(s)).await?;
        }
    }
    let m0 = a.count(marigolds);
    let seq = a.op(1, fx, fz, fbase).await?;
    a.wait_msg(seq, "You harvest", 20).await?;
    anyhow::ensure!(a.count(marigolds) == m0 + 1, "FAIL flower: no marigolds");
    pass("flower: raked, marigold planted, grown in 25 minutes, picked");

    // ---- herb: rake, compost, plant, disease + cure, death + clear; then grow and pick with lives (no watering:
    // herbs don't take it, Herb_patch) ----
    a.drop_all(&[weeds, vial]).await?;
    a.cheat("give obj377_5291 1").await?;
    a.cheat("give obj377_6032 1").await?;
    let seq = a.use_on(hx, hz, hbase, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    let seq = a.use_on(hx, hz, hbase, compost).await?;
    a.wait_msg(seq, "with compost", 20).await?;
    let seq = a.use_on(hx, hz, hbase, guam_seed).await?;
    a.wait_msg(seq, "You plant", 20).await?;
    a.cheat("~farmadvance 20").await?;
    a.wait("a herb stage", 10, |b| (8140..=8142).any(|l| b.shown(hx, hz) == Some(child(l)))).await?;
    let st = (8140..=8142).find(|&l| a.shown(hx, hz) == Some(child(l))).unwrap();
    a.cheat("~farmdisease 3").await?;
    a.cheat("~farmadvance 20").await?;
    a.wait("the dead herb", 10, move |b| b.shown(hx, hz) == Some(child(st + 7))).await?;
    let seq = a.use_on(hx, hz, hbase, spade).await?;
    a.wait_msg(seq, "cleared this patch", 20).await?;
    pass("herb: rake, compost, plant, death + clear");
    let seq = a.use_on(hx, hz, hbase, guam_seed).await?;
    a.wait_msg(seq, "You plant", 20).await?;
    a.cheat("~farmadvance 20").await?;
    a.cheat("~farmdisease 3").await?;
    a.wait("the diseased herb", 10, |b| (8144..=8146).any(|l| b.shown(hx, hz) == Some(child(l)))).await?;
    if a.count(cure) == 0 { a.cheat("give obj377_6036 1").await?; }
    let seq = a.use_on(hx, hz, hbase, cure).await?;
    a.wait_msg(seq, "restored to health", 20).await?;
    // a herb can still catch disease while it grows (27/128 a cycle): cure it whenever it does
    let t = Instant::now();
    while a.shown(hx, hz) != Some(child(8143)) {
        anyhow::ensure!(t.elapsed() < Duration::from_secs(60), "FAIL herb: never grew ({:?})", a.shown(hx, hz));
        let s = a.shown(hx, hz).unwrap_or(0);
        if s == child(8145) || s == child(8146) || s == child(8144) {
            a.cheat("give obj377_6036 1").await?;
            let seq = a.use_on(hx, hz, hbase, cure).await?; a.wait_msg(seq, "restored", 20).await?;
            a.wait("the cured herb shown", 10, move |b| b.shown(hx, hz) != Some(s)).await?;
            println!("herb: diseased on the way, cured");
        } else if s == child(8147) || s == child(8148) || s == child(8149) {
            bail!("FAIL herb: the guam died while the test drove it");
        } else {
            // every growth tick changes the view (a stage or a disease): wait for it, or a second advance could kill
            // a disease the test hasn't seen yet
            a.cheat("~farmadvance 20").await?;
            a.wait("the next stage's view", 10, move |b| b.shown(hx, hz) != Some(s)).await?;
        }
    }
    a.drop_all(&[weeds, vial]).await?;
    let g0 = a.count(grimy_guam);
    let seq = a.op(1, hx, hz, hbase).await?;
    a.wait_msg(seq, "now empty", 120).await?;
    pass(&format!("herb: guam planted, diseased and cured, grown, picked {} grimy guam", a.count(grimy_guam) - g0));

    // ---- tool leprechaun: note produce, store a tool ----
    for o in [marigolds, grimy_guam] {
        if let Some(slot) = a.w.inv.first_slot(o) { a.ss.out.op_npc_u(nid, o, slot); a.send().await?; a.pump(1500).await?; }
    }
    let slot = a.w.inv.first_slot(rake).context("no rake")?;
    a.ss.out.op_npc_u(nid, rake, slot); a.send().await?;
    a.wait("the rake stored", 20, move |b| b.count(rake) == 0).await?;
    // Exchange: the store interface (rebuilt from rev 377 interface 15614) beside the inventory
    a.ss.out.op_npc(3, nid); a.send().await?;
    let (store_if, store_grid, side_grid) = (ids.c("farming_tools"), ids.c("farming_tools:tools"), ids.c("farming_tools_side:inv"));
    a.wait("the store interface", 15, move |b| b.w.main_if == Some(store_if)).await?;
    // Remove 1 on the grid's rake (slot 0)
    a.ss.out.inv_button(1, rake, 0, store_grid); a.send().await?;
    a.wait("the rake back", 20, move |b| b.count(rake) == 1).await?;
    // Store All from the side panel: the spade goes in, then Remove 1 on the grid's spade (slot 2) brings it back
    let slot = a.w.inv.first_slot(spade).context("no spade")?;
    a.ss.out.inv_button(3, spade, slot, side_grid); a.send().await?;
    a.wait("the spade stored", 20, move |b| b.count(spade) == 0).await?;
    a.ss.out.inv_button(1, spade, 2, store_grid); a.send().await?;
    a.wait("the spade back", 20, move |b| b.count(spade) == 1).await?;
    a.ss.out.close_modal(); a.send().await?; a.pump(700).await?;
    pass("leprechaun: store interface: rake used on him and withdrawn, spade stored from the side and withdrawn");
    let _ = (dibber, supercompost);

    // ---- compost bin: 15 weeds, close, rot 60 min, open, take 15 buckets ----
    // room for 15 weeds, then 15 buckets: keep only the tools
    let keep = [rake, dibber, spade];
    let junk: Vec<u16> = a.w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keep.contains(o)).collect();
    a.drop_all(&junk).await?;
    let need = 15u32.saturating_sub(a.count(weeds));
    if need > 0 { a.cheat(&format!("give obj377_6055 {need}")).await?; }
    // a give's inventory update can trail the cheat's pump on a busy host
    a.wait("the weeds given", 15, move |b| b.count(weeds) >= 15).await?;
    println!("bin: {} weeds, inventory used {}", a.count(weeds), a.w.inv.used());
    let seq = a.use_on_from(bx, bz, (bx, bz - 1), bbase, weeds).await?;
    a.wait_msg(seq, "now full", 20).await?;
    a.wait("the full bin", 10, |b| b.shown(bx, bz) == Some(child(7810))).await?;
    let seq = a.op_from(1, bx, bz, (bx, bz - 1), bbase).await?;
    a.wait_msg(seq, "close the compost bin", 20).await?;
    // an op on the stale (full) type is dropped: wait for the closed bin's view (child 31 = the 377 closed bin)
    a.wait("the closed bin", 10, |b| b.shown(bx, bz) == Some(child(7813))).await?;
    let seq = a.op_from(1, bx, bz, (bx, bz - 1), bbase).await?;
    a.wait_msg(seq, "hasn't finished rotting", 20).await?;
    a.cheat("~farmadvance 60").await?;
    let seq = a.op_from(1, bx, bz, (bx, bz - 1), bbase).await?;
    a.wait_msg(seq, "open the compost bin", 20).await?;
    a.wait("the bin full of compost", 10, |b| b.shown(bx, bz) == Some(child(7815))).await?;
    a.cheat("give bucket_empty 15").await?;
    a.wait("the buckets given", 15, move |b| b.count(bucket) >= 15).await?;
    let c0 = a.count(compost);
    let seq = a.use_on_from(bx, bz, (bx, bz - 1), bbase, bucket).await?;
    a.wait_msg(seq, "now empty", 90).await?;
    // the last bucket's inventory update can trail the message within the tick's output
    a.pump(700).await?;
    anyhow::ensure!(a.count(compost) == c0 + 15, "FAIL bin: got {} compost", a.count(compost) - c0);
    pass("bin: 15 weeds in, closed, rotted 60 minutes, opened, 15 buckets of compost out");

    // leave a crop growing for the restart check
    let seq = a.use_on(ax, az, abase, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    pass("weeds: an empty patch regrew its weeds during the hour (5-minute weed ticks), raked again");
    a.cheat("give obj377_5318 3").await?;
    let seq = a.use_on(ax, az, abase, potato_seed).await?;
    a.wait_msg(seq, "You plant 3", 20).await?;
    a.cheat("~farmadvance 10").await?;
    let left = (8558..=8562).find(|&l| a.shown(ax, az) == Some(child(l))).unwrap_or(0);
    println!("left a potato crop at later loc {left} for: --phase restart-check --a {a_name} --expect {left}");
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    println!("stat 19 (Farming) on {a_name}'s client: {:?} (xp x10, level)", a.w.stats.get(&19));
    let xp1 = a.w.stats.get(&19).map_or(0, |s| s.0);
    anyhow::ensure!(xp1 > xp0, "FAIL stat: no Farming xp gained in UPDATE_STAT slot 19 ({xp0} -> {xp1})");
    pass(&format!("stat: Farming xp in stat slot 19 rose {xp0} -> {xp1} (x10)"));
    println!("ALL PASS");
    Ok(())
}

/// `--phase sites`: a fresh account at Catherby and Ardougne (and Falador) sees its own fresh patch on every tile the
/// generated table lists; the gardeners' Pay ops answer for their own allotments; the leprechauns are there; a Master
/// Farmer's pocket holds a seed; Sarah's and a gardener's Trade open.
async fn sites(ep: &Endpoint, ids: &Ids, content: &str, mut a: Bot, name: &str) -> Result<()> {
    for c in ["setvar tutorial 1000", "setstat thieving 99", "tele 0,41,52,39,45"] { a.cheat(c).await?; }
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut a = Bot::login(ep, name).await?;
    a.pump(2500).await?;
    // every patch's tiles, from the generated rows: (patch, type, [(x, z)])
    let gen = std::fs::read_to_string(format!("{content}/scripts/skill_farming/configs/_gen/farming_gen.dbrow"))?;
    let mut patches: Vec<(u32, u32, Vec<(i32, i32)>)> = vec![];
    for line in gen.lines() {
        if let Some(v) = line.strip_prefix("data=patch,") { patches.push((v.parse()?, 0, vec![])); }
        else if let Some(v) = line.strip_prefix("data=type,") { if let Some(p) = patches.last_mut() { if p.1 == 0 && p.2.is_empty() { p.1 = v.parse()?; } } }
        else if let Some(v) = line.strip_prefix("data=tile,") {
            let n: Vec<i32> = v.split('_').map(|x| x.parse().unwrap()).collect();
            if let Some(p) = patches.last_mut() { p.2.push((n[1] * 64 + n[3], n[2] * 64 + n[4])); }
        }
    }
    let fresh = |t: u32| ids.l(match t { 1 => "loc377_8576", 2 => "loc377_7843", 3 => "loc377_8135", _ => "loc377_7808" });
    let sites = [("falador", "tele 0,47,51,45,45", 0..5, None, None), ("catherby", "tele 0,43,54,53,7", 5..10, Some(("npc377_2324", 5, 6)), None),
                 ("ardougne", "tele 0,41,52,39,45", 10..15, Some(("npc377_2325", 10, 11)), Some("npc377_2234"))];
    for (site, tele, range, gardener, farmer) in sites {
        a.cheat(tele).await?; a.pump(1500).await?;
        for (pid, t, tiles) in patches.iter().filter(|p| range.contains(&p.0)) {
            let bad: Vec<_> = tiles.iter().filter(|&&(x, z)| a.shown(x, z) != Some(fresh(*t))).collect();
            anyhow::ensure!(bad.is_empty(), "FAIL {site}: patch {pid} tiles {bad:?} don't show the fresh child {}", fresh(*t));
        }
        let lep = ids.n("npc377_3021");
        anyhow::ensure!(a.w.npcs.list.iter().any(|n| n.ntype == lep), "FAIL {site}: no tool leprechaun in view");
        if let Some((g, p1, p2)) = gardener {
            let gid = ids.n(g);
            let nid = a.w.npcs.list.iter().find(|n| n.ntype == gid).map(|n| n.nid).with_context(|| format!("{site}: gardener not in view"))?;
            for op in [2u8, 3] {
                a.ss.out.op_npc(op, nid); a.send().await?;
                a.wait("the gardener's answer", 15, |b| b.w.chat.is_some()).await?;
                a.ss.out.resume(); a.send().await?; a.pump(1200).await?;
            }
            a.ss.out.op_npc(4, nid); a.send().await?;
            a.wait("the gardener's shop", 15, |b| b.w.main_if == Some(ids.c("shop_template"))).await?;
            a.ss.out.close_modal(); a.send().await?; a.pump(600).await?;
            println!("{site}: gardener Pay (patches {p1}, {p2}) answered, Trade opened");
        }
        if let Some(f) = farmer {
            let fid = ids.n(f);
            let nid = a.w.npcs.list.iter().find(|n| n.ntype == fid).map(|n| n.nid).with_context(|| format!("{site}: Master Farmer not in view"))?;
            let used0 = a.w.inv.used();
            let seq = a.w.msg_seq;
            for _ in 0..8 {
                a.ss.out.op_npc(3, nid); a.send().await?;
                a.pump(6000).await?;
                if a.w.msg_since(seq, "You pick the master farmer's pocket") { break; }
            }
            anyhow::ensure!(a.w.msg_since(seq, "You pick the master farmer's pocket"), "FAIL {site}: no successful pickpocket in 8 tries");
            let got: Vec<_> = a.w.inv.slots.iter().flatten().collect();
            println!("{site}: Master Farmer pickpocketed, inventory {} -> {} slots: {got:?}", used0, a.w.inv.used());
            anyhow::ensure!(a.w.inv.used() > used0, "FAIL {site}: the Master Farmer's pocket held no seed");
        }
        pass(&format!("{site}: every patch tile shows the fresh child; leprechaun in view"));
    }
    // Sarah, Falador
    a.cheat("tele 0,47,51,23,22").await?; a.pump(1500).await?;
    let sid = ids.n("npc377_2304");
    let nid = a.w.npcs.list.iter().find(|n| n.ntype == sid).map(|n| n.nid).context("Sarah not in view")?;
    a.ss.out.op_npc(3, nid); a.send().await?;
    a.wait("Sarah's shop", 15, |b| b.w.main_if == Some(ids.c("shop_template"))).await?;
    pass("Sarah's Farming Shop opens");
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    println!("SITES PASS");
    Ok(())
}

/// `--phase drops`: the allotment seed table on a members farmer kill (farmer.rs2: 2/19). Kills the Ardougne farmers
/// (Lumbridge's, in the open) at 99 combat until a seed from the table lands on the floor, at most 60 kills.
async fn drops(a: &mut Bot, ids: &Ids) -> Result<()> {
    for c in ["setstat attack 99", "setstat strength 99", "setstat defence 99", "setstat hitpoints 99", "tele 0,50,51,25,24"] { a.cheat(c).await?; }
    a.pump(2500).await?;
    let farmer = ids.n("farmer1");
    let seeds: Vec<u16> = [5318, 5319, 5324, 5322, 5320, 5323, 5321].iter().map(|i| ids.o(&format!("obj377_{i}"))).collect();
    let mut kills = 0;
    let mut unreachable: Vec<u16> = vec![];
    while kills < 60 {
        let Some(n) = a.w.npcs.list.iter().filter(|n| n.ntype == farmer && !unreachable.contains(&n.nid)).min_by_key(|n| a.w.dist(n.x, n.z)).map(|n| n.nid) else { a.pump(2000).await?; continue };
        a.ss.out.op_npc(2, n); a.send().await?;
        let seq = a.w.msg_seq;
        let t = Instant::now();
        while a.w.npcs.list.iter().any(|x| x.nid == n && x.ntype == farmer) && t.elapsed() < Duration::from_secs(25) { a.ss.out.keepalive(); a.send().await?; a.pump(600).await?; }
        a.pump(1800).await?;
        if a.w.msg_since(seq, "can't reach") { unreachable.push(n); continue; }
        kills += 1;
        println!("drops: kill {kills}: npc #{n} gone {} at {:?}, xp attack {:?}, last {:?}", !a.w.npcs.list.iter().any(|x| x.nid == n), a.w.pos(), a.w.stats.get(&0).map(|s| s.0), a.w.recent.back().map(|(_, m)| m.clone()));
        if let Some((x, z, o, c)) = a.w.nearest_obj(&seeds) {
            println!("drops: kill {kills}: {c} x obj {o} (an allotment-table seed) at {x},{z}");
            pass(&format!("drops: a farmer kill dropped seeds from the allotment seed table after {kills} kills"));
            println!("DROPS PASS");
            return Ok(());
        }
    }
    bail!("FAIL drops: no seed in 60 farmer kills (2/19 each: p = {:.4})", (17.0f64 / 19.0).powi(60))
}

/// the last `~farmstate` line for a patch: (state, minute of the last applied tick)
fn farmstate(b: &Bot, since: u64, patch: u32) -> Option<(i64, i64)> {
    let pre = format!("patch {patch}: s=");
    b.w.recent.iter().rev().filter(|(q, _)| *q > since).find_map(|(_, m)| {
        let r = m.strip_prefix(&pre)?;
        let (sv, tv) = r.split_once(" t=")?;
        Some((sv.trim().parse().ok()?, tv.trim().parse().ok()?))
    })
}

/// The stale-view reproduction. Rake the allotment clear, then until the account's next growth tick regrows a weed:
/// every 2 s use the watering can on the empty patch (it refuses: "There is nothing growing in this patch.", after
/// catching the patch up) and read the server's state with ~farmstate. The moment the state has a weed back, the view
/// this client holds must show weeds too, within the same 1.5 s. Before the fix (content: farming_update re-sends a
/// changed view) the refusal left the clear-soil view up until the soft timer, up to a minute later: STALE.
/// Then, deterministically (the debugproc exists from the fix on): rake, ~farmage_silent 5, the can: the refusal
/// must arrive with the weedy view.
async fn stale(ep: &Endpoint, ids: &Ids, mut a: Bot, name: &str, (ax, az, abase): (i32, i32, u16)) -> Result<()> {
    let d = swarm::task::farming::data().context("farming.json")?;
    let kind = |b: &Bot| b.shown(ax, az).and_then(|id| d.shows(id)).map(|s| (s.kind.clone(), s.stage));
    for c in ["setvar tutorial 1000", "tele 0,47,51,45,45", "setstat farming 99"] { a.cheat(c).await?; }
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut a = Bot::login(ep, name).await?;
    a.pump(2500).await?;
    let starter: Vec<(usize, u16)> = a.w.inv.slots.iter().enumerate().filter_map(|(i, s)| s.map(|(o, _)| (i, o))).collect();
    for (i, o) in starter { a.ss.out.drop_slot(o, i); a.send().await?; a.pump(600).await?; }
    for c in ["give obj377_5341 1", "give obj377_5340 1"] { a.cheat(c).await?; }
    let (rake, can8, weeds) = (ids.o("obj377_5341"), ids.o("obj377_5340"), ids.o("obj377_6055"));
    let seq = a.use_on(ax, az, abase, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    a.pump(1200).await?;
    println!("{name}: raked; view {:?}", kind(&a));
    anyhow::ensure!(kind(&a).is_some_and(|k| k.0 == "empty"), "the raked allotment should show clear soil");
    let t0 = Instant::now();
    let (mut polls, mut verdict) = (0u32, None::<bool>);
    while t0.elapsed() < Duration::from_secs(400) {
        let seq = a.use_on(ax, az, abase, can8).await?;
        a.pump(1000).await?;
        let _ = a.w.msg_since(seq, "nothing growing");
        let q = a.w.msg_seq;
        a.cheat("~farmstate").await?;
        a.pump(500).await?;
        polls += 1;
        let Some((sv, _)) = farmstate(&a, q, 0) else { bail!("no ~farmstate line for patch 0") };
        let w = (sv >> 13) & 3;
        if w < 3 {
            // the server has the weed back: what does this client show?
            a.pump(1500).await?;
            let k = kind(&a);
            let ok = k.as_ref().is_some_and(|k| k.0 == "weeds");
            println!("{name}: after {polls} polls ({:.0} s) the server state has weeds value {w}; this client shows {k:?}: {}",
                t0.elapsed().as_secs_f64(), if ok { "fresh" } else { "STALE" });
            verdict = Some(ok);
            break;
        }
        a.pump(500).await?;
    }
    let Some(natural) = verdict else { bail!("no growth tick in 400 s") };
    let _ = a.drop_all(&[weeds]).await;
    // the deterministic half (only on content with the fix's ~farmage_silent)
    let seq = a.use_on(ax, az, abase, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    a.pump(1200).await?;
    let q = a.w.msg_seq;
    a.cheat("~farmage_silent 5").await?;
    let silent = a.w.msg_since(q, "silently");
    let mut det = None::<bool>;
    if silent {
        let before = kind(&a);
        let seq = a.use_on(ax, az, abase, can8).await?;
        a.wait_msg(seq, "nothing growing", 15).await?;
        // the refusal and the view leave the server in the same tick: give it two frames
        a.pump(1300).await?;
        let k = kind(&a);
        let ok = k.as_ref().is_some_and(|k| k.0 == "weeds");
        println!("{name}: ~farmage_silent 5 then the can: before {before:?}, after the refusal {k:?}: {}", if ok { "fresh" } else { "STALE" });
        det = Some(ok);
    } else {
        println!("{name}: no ~farmage_silent on this world (content before the fix): deterministic half skipped");
    }
    a.ss.out.logout(); a.send().await?;
    anyhow::ensure!(natural && det != Some(false), "FAIL stale: natural {natural}, deterministic {det:?}");
    pass(&format!("stale: after a growth tick the refusing op carried the new view (natural tick, {polls} polls; deterministic {det:?})"));
    Ok(())
}

/// Talk-to an NPC until a dialogue opens: the engine drops an NPC op sent while the player is delayed (OpNpcHandler:
/// "cannot interact while delayed"), e.g. in the ticks after planting or pruning
async fn talk(a: &mut Bot, nid: u16) -> Result<()> {
    // a chat the world still holds (a closing line never continued) is not this one: wait for a new IF_OPENCHAT
    for _ in 0..6 {
        let seq = a.w.chat_seq;
        a.ss.out.op_npc(1, nid); a.send().await?;
        let t = Instant::now();
        while a.w.chat_seq == seq && t.elapsed() < Duration::from_secs(4) { a.pump(300).await?; }
        if a.w.chat_seq != seq { return Ok(()); }
    }
    bail!("{}: Talk-to npc {nid} opened no dialogue", a.name)
}

/// A dialogue choice: continue any NPC/player chat until the multi-choice box `multi` is up, then pick `com`.
async fn choose(a: &mut Bot, ids: &Ids, multi: &str, n: u32) -> Result<()> {
    let want = ids.c(multi);
    let t = Instant::now();
    while a.w.chat != Some(want) {
        anyhow::ensure!(t.elapsed() < Duration::from_secs(15), "{}: no {multi} box (chat {:?}; chat text {:?}; last messages {:?})", a.name, a.w.chat,
            a.w.chat_text(), a.w.recent.iter().rev().take(4).map(|(_, m)| m.clone()).collect::<Vec<_>>());
        if a.w.chat.is_some() { println!("{}: continue past {:?}", a.name, a.w.chat_text()); a.ss.out.resume(); a.send().await?; }
        a.pump(700).await?;
    }
    a.ss.out.if_button(ids.c(&format!("{multi}:com_{n}"))); a.send().await?;
    a.pump(900).await
}

async fn trees(ep: &Endpoint, ids: &Ids, mut a: Bot, name: &str) -> Result<()> {
    let d = swarm::task::farming::data().context("farming.json")?;
    let ts = &d.tree_sites["falador"];
    let (tx, tz, tbase) = (ts.tile[0], ts.tile[1], ts.base);
    let kind = |b: &Bot| b.w.loc_changed_shape(tx, tz, 10).and_then(|id| d.shows(id)).map(|s| (s.kind.clone(), s.stage));
    let is = |b: &Bot, k: &str| kind(b).is_some_and(|x| x.0 == k);
    for c in ["setvar tutorial 1000", "tele 0,46,52,62,40", "setstat farming 99", "setstat woodcutting 99"] { a.cheat(c).await?; }
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut a = Bot::login(ep, name).await?;
    a.pump(2500).await?;
    let starter: Vec<(usize, u16)> = a.w.inv.slots.iter().enumerate().filter_map(|(i, s)| s.map(|(o, _)| (i, o))).collect();
    for (i, o) in starter { a.ss.out.drop_slot(o, i); a.send().await?; a.pump(600).await?; }
    for c in ["give obj377_5341 1", "give spade 1", "give obj377_5325 1", "give obj377_5329 1", "give obj377_5350 1", "give obj377_5312 1",
              "give obj377_5340 1", "give obj377_6032 1", "give obj377_5968 1", "give coins 300", "give rune_axe 1"] { a.cheat(c).await?; }
    let (pot, filled, acorn, seedling, watered, sapling) = (ids.o("obj377_5350"), ids.o("obj377_5354"), ids.o("obj377_5312"), ids.o("obj377_5358"), ids.o("obj377_5364"), ids.o("obj377_5370"));
    let (rake, spade, secateurs, can8, compost, roots, oak_logs) = (ids.o("obj377_5341"), ids.o("spade"), ids.o("obj377_5329"), ids.o("obj377_5340"), ids.o("obj377_6032"), ids.o("obj377_6043"), ids.o("oak_logs"));
    println!("{name}: at {:?}, tree patch at {tx},{tz} shows {:?}", a.w.pos(), kind(&a));
    anyhow::ensure!(is(&a, "weeds"), "FAIL tree view: a fresh account should see a weedy tree patch, got {:?}", kind(&a));
    pass("tree view: the Falador Park tree patch is weedy for a fresh account");
    let seq = a.use_on(tx, tz, tbase, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    a.wait("the clear tree patch", 5, |b| is(b, "empty")).await?;
    pass("tree rake: weeded");
    // a sapling: fill the pot on the weeded patch (trowel held), sow the acorn, water it, wait for the farming tick
    let seq = a.use_on(tx, tz, tbase, pot).await?;
    a.wait_msg(seq, "fill the plant pot", 15).await?;
    let (s1, s2) = (a.w.inv.first_slot(acorn).context("acorn")?, a.w.inv.first_slot(filled).context("filled pot")?);
    let seq = a.w.msg_seq;
    a.ss.out.op_held_u(acorn, s1, filled, s2); a.send().await?;
    a.wait_msg(seq, "sow the seed", 10).await?;
    let (s1, s2) = (a.w.inv.first_slot(can8).context("can")?, a.w.inv.first_slot(seedling).context("seedling")?);
    let seq = a.w.msg_seq;
    a.ss.out.op_held_u(can8, s1, seedling, s2); a.send().await?;
    a.wait_msg(seq, "water the seedling", 10).await?;
    a.wait("the watered seedling (or already its sapling)", 5, move |b| b.count(watered) == 1 || b.count(sapling) == 1).await?;
    pass("sapling: pot filled on the patch, acorn sown, seedling watered");
    a.wait("the sapling (next 5-minute tick)", 320, move |b| b.count(sapling) == 1).await?;
    pass("sapling: the watered seedling grew into an oak sapling at the farming tick");
    // the wait spanned a 5-minute tick: a weed may have grown back on the empty patch (Weeds); rake it again
    a.pump(2500).await?;
    if is(&a, "weeds") {
        let seq = a.use_on(tx, tz, tbase, rake).await?;
        a.wait_msg(seq, "successfully clear", 40).await?;
        println!("{name}: a weed grew back during the wait; raked again");
    }
    let seq = a.use_on(tx, tz, tbase, compost).await?;
    a.wait_msg(seq, "treat the tree patch with compost", 15).await?;
    let seq = a.use_on(tx, tz, tbase, sapling).await?;
    a.wait_msg(seq, "plant the oak sapling", 15).await?;
    a.wait("the oak sapling view", 5, |b| kind(b).is_some_and(|k| k.0 == "growing" && k.1 == Some(0))).await?;
    anyhow::ensure!(a.count(pot) == 1, "FAIL plant: the empty plant pot should come back");
    pass("tree plant: compost, oak sapling planted (stage 0 shown), plant pot back");
    a.cheat("~farmtreeadvance 40").await?;
    a.wait("oak stage 1", 5, |b| kind(b).is_some_and(|k| k.0 == "growing" && k.1 == Some(1))).await?;
    a.cheat("~farmtreedisease 0").await?;
    a.wait("the diseased oak", 5, |b| is(b, "diseased")).await?;
    let seq = a.use_on(tx, tz, tbase, secateurs).await?;
    a.wait_msg(seq, "restored to health", 15).await?;
    a.wait("the pruned oak", 5, |b| kind(b).is_some_and(|k| k.0 == "growing" && k.1 == Some(1))).await?;
    pass("tree disease: diseased oak shown, pruned with secateurs, healthy again");
    // Heskel: protection for a basket of tomatoes
    let heskel = ts.gardener.npc;
    let nid = a.w.npcs.list.iter().find(|n| n.ntype == heskel).map(|n| n.nid).context("Heskel is not in view")?;
    talk(&mut a, nid).await?;
    choose(&mut a, ids, "multi3", 1).await?;
    choose(&mut a, ids, "multi2", 1).await?;
    a.ss.out.resume(); a.send().await?; a.pump(900).await?;
    let seq = a.op(2, tx, tz, tbase).await?;
    a.wait_msg(seq, "A gardener is looking after this patch", 15).await?;
    anyhow::ensure!(a.count(ids.o("obj377_5968")) == 0, "FAIL pay: the tomatoes should be gone");
    pass("tree payment: Heskel took the tomatoes(5) and protects the oak");
    a.cheat("~farmtreeadvance 160").await?;
    a.wait("the grown oak", 5, |b| is(b, "grown")).await?;
    pass("tree growth: 4 stages of 40 minutes to fully grown");
    let seq = a.op(1, tx, tz, tbase).await?;
    a.wait_msg(seq, "perfect health", 15).await?;
    a.wait("the checked oak", 5, |b| is(b, "checked")).await?;
    let xp = a.w.stats.get(&19).map_or(0, |s| s.0);
    pass(&format!("check-health: the oak checked (Farming xp now {xp})"));
    // chop to a stump (the wild oak's loop), then it regrows at the next tick, chop again, dig the stump
    for round in 1..=2 {
        a.drop_all(&[oak_logs]).await?;
        let mut logs = 0;
        let t0 = Instant::now();
        while !is(&a, "stump") {
            anyhow::ensure!(t0.elapsed() < Duration::from_secs(300), "FAIL chop: no stump in 300 s");
            // (re)start the chop; a full pack ends it: drop the logs and go on
            let seq = a.op(1, tx, tz, tbase).await?;
            a.wait("the stump or a full pack", 120, move |b| is(b, "stump") || b.w.msg_since(seq, "too full")).await?;
            logs += a.count(oak_logs);
            if !is(&a, "stump") { a.drop_all(&[oak_logs]).await?; }
        }
        println!("{name}: chopped {logs} oak logs to the stump (round {round})");
        anyhow::ensure!(logs > 0, "FAIL chop: no logs");
        if round == 1 {
            a.cheat("~farmtreeadvance 40").await?;
            a.wait("the regrown oak", 5, |b| is(b, "checked")).await?;
            pass("tree chop: chopped to a stump, regrown at the next tick");
        }
    }
    let seq = a.use_on(tx, tz, tbase, spade).await?;
    a.wait_msg(seq, "cleared this patch", 15).await?;
    a.wait("the cleared patch", 5, |b| is(b, "empty")).await?;
    anyhow::ensure!(a.count(roots) == 1, "FAIL dig: want oak roots");
    pass("stump: dug up (oak roots), patch clear");
    // Heskel fells a tree for 200 coins (a give lost on a busy host is re-sent: the felling needs the coins held)
    let coins0 = a.count(swarm::ids::COINS);
    if coins0 < 300 { a.cheat(&format!("give coins {}", 300 - coins0)).await?; }
    a.wait("300 coins", 15, |b| b.count(swarm::ids::COINS) >= 300).await?;
    a.cheat("give obj377_5370 1").await?;
    let seq = a.use_on(tx, tz, tbase, sapling).await?;
    a.wait_msg(seq, "plant the oak sapling", 15).await?;
    talk(&mut a, nid).await?;
    choose(&mut a, ids, "multi3", 2).await?;
    choose(&mut a, ids, "multi2", 1).await?;
    a.wait("the felled patch", 10, |b| is(b, "empty")).await?;
    anyhow::ensure!(a.count(swarm::ids::COINS) == 100, "FAIL fell: want 100 coins left, have {}", a.count(swarm::ids::COINS));
    pass("gardener: Heskel chopped the tree down for 200 coins, patch clear");
    // death: diseased at stage 1, dies at the next tick, dug up
    a.ss.out.resume(); a.send().await?; a.pump(900).await?;
    a.cheat("give obj377_5370 1").await?;
    let seq = a.use_on(tx, tz, tbase, sapling).await?;
    a.wait_msg(seq, "plant the oak sapling", 15).await?;
    a.cheat("~farmtreeadvance 40").await?;
    a.cheat("~farmtreedisease 0").await?;
    a.cheat("~farmtreeadvance 40").await?;
    a.wait("the dead oak", 5, |b| is(b, "dead")).await?;
    let seq = a.use_on(tx, tz, tbase, spade).await?;
    a.wait_msg(seq, "cleared this patch", 15).await?;
    a.wait("the cleared patch", 5, |b| is(b, "empty")).await?;
    pass("tree death: a diseased oak died at its next tick, dug up");
    a.ss.out.logout(); a.send().await?;
    println!("TREES ALL PASS");
    Ok(())
}

/// The farm run's cure, driven by the bot's own planner and executor: one run plants potatoes; the test ages them a
/// stage and makes them diseased (~farmdisease); the bot, standing in view, must start a run on what it sees and cure.
async fn cure_phase(ep: &Endpoint, mut a: Bot, name: &str) -> Result<()> {
    use swarm::exec::{Exec, Status};
    use swarm::task::farming::{self, Spec, State};
    swarm::webwalk::service::Service::get().context("no webwalk data")?;
    let d = farming::data().context("farming.json")?;
    for c in ["setvar tutorial 1000", "tele 0,47,51,45,45", "setstat farming 30"] { a.cheat(c).await?; }
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut a = Bot::login(ep, name).await?;
    a.pump(2500).await?;
    let starter: Vec<(usize, u16)> = a.w.inv.slots.iter().enumerate().filter_map(|(i, s)| s.map(|(o, _)| (i, o))).collect();
    for (i, o) in starter { a.ss.out.drop_slot(o, i); a.send().await?; a.pump(600).await?; }
    for c in ["give obj377_5341 1", "give obj377_5343 1", "give spade 1", "give obj377_5340 1", "give obj377_5318 3", "give obj377_6036 1", "give coins 100"] { a.cheat(c).await?; }
    let mut ex = Exec::new(Default::default(), Default::default());
    let mut st = State::default();
    let keep = [swarm::ids::COINS];
    let wall = || (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() / 60) as i64;
    let (mut reports, mut sick) = (vec![], false);
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(600) {
        a.pump(300).await?;
        let sp = Spec { site: "falador", now: wall() + st.skew, keep: &keep };
        if let Status::Failed(f) = ex.tick(&a.w, &mut a.ss.out) { println!("{name}: FAIL {f}"); if st.on_run { farming::on_fail(&mut st, &a.w); } }
        if !ex.busy() {
            if a.w.chat.is_some() { a.ss.out.resume(); a.w.chat = None; }
            match farming::step(d, &sp, &a.w, &mut st) {
                Some(v) => ex.set(v),
                None => {
                    if let Some(r) = st.report.take() { println!("{name}: {r}"); reports.push(r); }
                    for e in st.events.drain(..) { println!("{name}: {e}"); }
                    if reports.iter().any(|r| r.contains("cured")) { break; }
                    if reports.len() == 1 && !sick {
                        // one stage on (the 10-minute allotment tick), then the disease the real roll could give
                        a.cheat("~farmadvance 10").await?;
                        st.skew += 10;
                        let q = a.w.msg_seq;
                        a.cheat("~farmdisease 0").await?;
                        let k = a.w.msg_seq;
                        let _ = q;
                        sick = a.w.msg_since(k.saturating_sub(3), "is diseased");
                        println!("{name}: test: ~farmdisease 0 -> {:?}", a.w.recent.back().map(|(_, m)| m.clone()));
                    }
                }
            }
            if ex.busy() { let _ = ex.tick(&a.w, &mut a.ss.out); }
        }
        a.send().await?;
    }
    a.ss.out.logout(); a.send().await?;
    let cured = reports.iter().find(|r| r.contains("cured"));
    anyhow::ensure!(cured.is_some(), "FAIL cure: no run cured the potatoes ({reports:?})");
    pass(&format!("cure: the bot saw its diseased potatoes and cured them on its own run ({})", cured.unwrap()));
    Ok(())
}

/// F2 (fruit trees, bushes, hops): one patch of each through its cycle.
async fn f2_phase(ep: &Endpoint, ids: &Ids, mut a: Bot, name: &str) -> Result<()> {
    let d = swarm::task::farming::data().context("farming.json")?;
    for c in ["setvar tutorial 1000", "tele 0,44,53,46,38", "setstat farming 99", "setstat woodcutting 99"] { a.cheat(c).await?; }
    a.ss.out.logout(); a.send().await?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut a = Bot::login(ep, name).await?;
    a.pump(2500).await?;
    let clear_inv = |a: &Bot| -> Vec<(usize, u16)> { a.w.inv.slots.iter().enumerate().filter_map(|(i, s)| s.map(|(o, _)| (i, o))).collect() };
    for (i, o) in clear_inv(&a) { a.ss.out.drop_slot(o, i); a.send().await?; a.pump(500).await?; }
    let (rake, spade, secateurs, can8, cure) = (ids.o("obj377_5341"), ids.o("spade"), ids.o("obj377_5329"), ids.o("obj377_5340"), ids.o("obj377_6036"));
    let f2 = |site: &str| d.f2_sites.get(site).cloned().with_context(|| format!("f2 site {site}"));
    let kind_at = |b: &Bot, t: [i32; 2]| b.w.loc_changed_shape(t[0], t[1], 10).and_then(|id| d.shows(id)).map(|s| (s.kind.clone(), s.stage));
    // the gardener's protection: Talk-to, the first option, Pay
    async fn pay(a: &mut Bot, ids: &Ids, npc: u16, three: bool) -> Result<()> {
        let nid = a.w.npcs.list.iter().find(|n| n.ntype == npc).map(|n| n.nid).context("the gardener is not in view")?;
        talk(a, nid).await?;
        choose(a, ids, if three { "multi3" } else { "multi2" }, 1).await?;
        choose(a, ids, "multi2", 1).await?;
        a.ss.out.resume(); a.send().await?; a.pump(900).await
    }

    // ---- fruit tree: Catherby (Ellena) ----
    let s = f2("catherby")?;
    let t = s.tiles[0];
    let k = |a: &Bot| kind_at(a, t);
    for c in ["give obj377_5341 1", "give spade 1", "give obj377_5325 1", "give obj377_5329 1", "give obj377_5350 1", "give obj377_5283 1",
              "give obj377_5340 1", "give obj377_5986 9", "give rune_axe 1"] { a.cheat(c).await?; }
    println!("{name}: fruit tree patch at {:?} shows {:?}", t, k(&a));
    let seq = a.use_on(t[0], t[1], s.base, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    let (pot, filled, seed, seedling, sapling) = (ids.o("obj377_5350"), ids.o("obj377_5354"), ids.o("obj377_5283"), ids.o("obj377_5480"), ids.o("obj377_5496"));
    let seq = a.use_on(t[0], t[1], s.base, pot).await?;
    a.wait_msg(seq, "fill the plant pot", 15).await?;
    let (s1, s2) = (a.w.inv.first_slot(seed).context("seed")?, a.w.inv.first_slot(filled).context("pot")?);
    let seq = a.w.msg_seq; a.ss.out.op_held_u(seed, s1, filled, s2); a.send().await?;
    a.wait_msg(seq, "sow the seed", 10).await?;
    let (s1, s2) = (a.w.inv.first_slot(can8).context("can")?, a.w.inv.first_slot(seedling).context("seedling")?);
    let seq = a.w.msg_seq; a.ss.out.op_held_u(can8, s1, seedling, s2); a.send().await?;
    a.wait_msg(seq, "water the seedling", 10).await?;
    a.wait("the apple sapling (next 5-minute tick)", 320, move |b| b.count(sapling) == 1).await?;
    pass("fruit sapling: pot filled, apple seed sown, watered, an apple sapling at the farming tick");
    a.pump(2500).await?;
    if k(&a).is_some_and(|x| x.0 == "weeds") { let seq = a.use_on(t[0], t[1], s.base, rake).await?; a.wait_msg(seq, "successfully clear", 40).await?; }
    let seq = a.use_on(t[0], t[1], s.base, sapling).await?;
    a.wait_msg(seq, "You plant the apple", 15).await?;
    a.wait("the apple sapling planted", 5, |b| k(b).is_some_and(|x| x.0 == "growing" && x.1 == Some(0))).await?;
    pass("fruit plant: apple sapling planted (stage 0 shown)");
    a.cheat("~farmf2advance 160").await?;
    a.wait("apple stage 1", 5, |b| k(b).is_some_and(|x| x.0 == "growing" && x.1 == Some(1))).await?;
    a.cheat("~farmf2disease 3").await?;
    a.wait("the diseased apple tree", 5, |b| k(b).is_some_and(|x| x.0 == "diseased")).await?;
    let seq = a.use_on(t[0], t[1], s.base, secateurs).await?;
    a.wait_msg(seq, "restored to health", 15).await?;
    a.wait("the pruned apple tree", 5, |b| k(b).is_some_and(|x| x.0 == "growing")).await?;
    pass("fruit disease: diseased, pruned with secateurs, healthy");
    pay(&mut a, ids, s.gardener.npc, true).await?;
    let seq = a.op(2, t[0], t[1], s.base).await?;
    a.wait_msg(seq, "A gardener is looking after this patch", 15).await?;
    pass("fruit payment: Ellena took the 9 sweetcorn and protects the tree");
    a.cheat("~farmf2advance 800").await?;
    a.wait("the grown apple tree to check", 5, |b| k(b).is_some_and(|x| x.0 == "check")).await?;
    let seq = a.op(1, t[0], t[1], s.base).await?;
    a.wait_msg(seq, "perfect health", 15).await?;
    a.wait("six apples", 5, |b| k(b) == Some(("fruit".into(), Some(6)))).await?;
    pass("fruit grown: 6 x 160 minutes, checked, six apples on the tree");
    let apples = ids.o("cooking_apple");
    let _ = a.op(1, t[0], t[1], s.base).await?;
    a.wait("all six apples picked", 30, move |b| b.count(apples) == 6).await?;
    a.wait("the bare tree", 5, |b| k(b) == Some(("fruit".into(), Some(0)))).await?;
    a.cheat("~farmf2advance 40").await?;
    a.wait("an apple regrown", 5, |b| k(b) == Some(("fruit".into(), Some(1)))).await?;
    let _ = a.op(1, t[0], t[1], s.base).await?;
    a.wait("the seventh apple", 10, move |b| b.count(apples) == 7).await?;
    pass("fruit picking: six apples picked one by one, one regrew in 40 minutes and was picked");
    let seq = a.op(1, t[0], t[1], s.base).await?;
    a.wait_msg(seq, "chop down the tree", 15).await?;
    a.wait("the stump", 5, |b| k(b).is_some_and(|x| x.0 == "stump")).await?;
    let seq = a.use_on(t[0], t[1], s.base, spade).await?;
    a.wait_msg(seq, "cleared this patch", 15).await?;
    a.wait("the cleared fruit patch", 5, |b| k(b).is_some_and(|x| x.0 == "empty")).await?;
    pass("fruit clear: chopped to a stump, dug up, patch clear");

    // ---- bush: Rimmington (Taria) ----
    for (i, o) in clear_inv(&a) { a.ss.out.drop_slot(o, i); a.send().await?; a.pump(400).await?; }
    let s = f2("rimmington")?;
    let t = s.tiles[0];
    let k = |a: &Bot| kind_at(a, t);
    for c in ["tele 0,45,50,58,19", "give obj377_5341 1", "give obj377_5343 1", "give spade 1", "give obj377_5329 1", "give obj377_5101 1", "give obj377_5478 4"] { a.cheat(c).await?; }
    a.pump(2000).await?;
    println!("{name}: bush patch at {:?} shows {:?}", t, k(&a));
    let seq = a.use_on(t[0], t[1], s.base, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    let seq = a.use_on(t[0], t[1], s.base, ids.o("obj377_5101")).await?;
    a.wait_msg(seq, "You plant the redberry", 15).await?;
    a.wait("the redberry seedling", 5, |b| k(b).is_some_and(|x| x.0 == "growing" && x.1 == Some(0))).await?;
    a.cheat("~farmf2advance 20").await?;
    a.wait("redberry stage 1", 5, |b| k(b).is_some_and(|x| x.0 == "growing" && x.1 == Some(1))).await?;
    a.cheat("~farmf2disease 5").await?;
    a.wait("the diseased bush", 5, |b| k(b).is_some_and(|x| x.0 == "diseased")).await?;
    let seq = a.use_on(t[0], t[1], s.base, secateurs).await?;
    a.wait_msg(seq, "restored to health", 15).await?;
    pass("bush: raked, redberry planted, diseased and pruned");
    pay(&mut a, ids, s.gardener.npc, false).await?;
    let seq = a.op(2, t[0], t[1], s.base).await?;
    a.wait_msg(seq, "A gardener is looking after this patch", 15).await?;
    pass("bush payment: Taria took the 4 sacks of cabbages");
    a.cheat("~farmf2advance 100").await?;
    a.wait("the grown bush to check", 5, |b| k(b).is_some_and(|x| x.0 == "check")).await?;
    let seq = a.op(1, t[0], t[1], s.base).await?;
    a.wait_msg(seq, "perfect health", 15).await?;
    a.wait("four berries", 5, |b| k(b) == Some(("fruit".into(), Some(4)))).await?;
    let berries = ids.o("redberries");
    let _ = a.op(1, t[0], t[1], s.base).await?;
    a.wait("four redberries picked", 30, move |b| b.count(berries) == 4).await?;
    a.cheat("~farmf2advance 20").await?;
    a.wait("a berry regrown", 5, |b| k(b) == Some(("fruit".into(), Some(1)))).await?;
    pass("bush picking: checked, four redberries picked, one regrew in 20 minutes");
    let seq = a.use_on(t[0], t[1], s.base, spade).await?;
    a.wait("the clear-it choice", 15, |b| b.w.chat == Some(ids.c("multi2"))).await?;
    a.ss.out.if_button(ids.c("multi2:com_1")); a.send().await?;
    a.wait_msg(seq, "cleared this patch", 15).await?;
    pass("bush clear: dug up, patch clear");

    // ---- hops: Lumbridge (Vasquen) ----
    for (i, o) in clear_inv(&a) { a.ss.out.drop_slot(o, i); a.send().await?; a.pump(400).await?; }
    let s = f2("lumbridge")?;
    let t = *s.tiles.iter().min_by_key(|t| (t[0], t[1])).unwrap();
    let k = |a: &Bot| kind_at(a, t);
    for c in ["tele 0,50,51,25,47", "give obj377_5341 1", "give obj377_5343 1", "give spade 1", "give obj377_5340 1", "give obj377_6036 1",
              "give obj377_5307 4", "give obj377_6010 1"] { a.cheat(c).await?; }
    a.pump(2000).await?;
    println!("{name}: hops patch at {:?} shows {:?}", t, k(&a));
    let seq = a.use_on(t[0], t[1], s.base, rake).await?;
    a.wait_msg(seq, "successfully clear", 40).await?;
    let seq = a.use_on(t[0], t[1], s.base, ids.o("obj377_5307")).await?;
    a.wait_msg(seq, "You plant the hammerstone", 15).await?;
    let seq = a.use_on(t[0], t[1], s.base, can8).await?;
    a.wait_msg(seq, "You water the hops", 15).await?;
    a.wait("watered hops", 5, |b| k(b).is_some_and(|x| x.0 == "watered")).await?;
    pass("hops: raked, 4 hammerstone seeds planted, watered");
    a.cheat("~farmf2advance 10").await?;
    a.wait("hops stage 1 (watering spent)", 5, |b| k(b).is_some_and(|x| x.0 == "growing" && x.1 == Some(1))).await?;
    a.cheat("~farmf2disease 9").await?;
    a.wait("diseased hops", 5, |b| k(b).is_some_and(|x| x.0 == "diseased")).await?;
    let seq = a.use_on(t[0], t[1], s.base, cure).await?;
    a.wait_msg(seq, "restored to health", 15).await?;
    pay(&mut a, ids, s.gardener.npc, false).await?;
    let seq = a.op(2, t[0], t[1], s.base).await?;
    a.wait_msg(seq, "A gardener is looking after this patch", 15).await?;
    pass("hops disease and payment: cured with plant cure, Vasquen took the marigolds");
    a.cheat("~farmf2advance 40").await?;
    a.wait("grown hops", 5, |b| k(b).is_some_and(|x| x.0 == "grown")).await?;
    let hops = ids.o("obj377_5994");
    let seq = a.op(1, t[0], t[1], s.base).await?;
    a.wait_msg(seq, "hops patch is now empty", 90).await?;
    anyhow::ensure!(a.count(hops) >= 3, "FAIL hops: want at least 3 hops (3 lives), have {}", a.count(hops));
    a.wait("the empty hops patch", 5, |b| k(b).is_some_and(|x| x.0 == "empty")).await?;
    pass(&format!("hops harvest: {} hammerstone hops from 3 lives, patch empty", a.count(hops)));
    a.ss.out.logout(); a.send().await?;
    println!("F2 ALL PASS");
    Ok(())
}
