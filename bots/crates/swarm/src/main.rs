//! rsbot: one headless bot. Logs in over the rev-274 TCP protocol, stays online (NO_TIMEOUT keepalive; the server
//! drops TCP sockets that are silent for 30 s), frames every server packet, and runs a simple brain.
//! ONLY ever point this at our own rsarmy worlds.
//!
//!   rsbot --user bot1 [--pass botpass] [--host 127.0.0.1] [--port 43594] [--web-port 8888] [--secs 60]
//!         [--tele x,z] [--walk x,z]     one-shot: ::tele at t=3s, MOVE_GAMECLICK at t=6s
//!         [--woodcut]                   loop: get an axe, chop the Lumbridge-west trees, drop logs, repeat
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use rs_proto::{
    frame::FrameDecoder,
    inv::{Inv, INVENTORY_COM},
    isaac::Isaac,
    local::{self, LocalPlayer, LocalUpdate},
    login, prot,
    rsa::RsaKey,
    Buf,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const OBJ_BRONZE_AXE: u16 = 1351;
const OBJ_LOGS: u16 = 1511;
const LOC_TREE: u16 = 1276;
/// Normal trees (loc 1276) west of Lumbridge castle, from content/maps/m49_50.jm2 (level 0).
const TREES: [(i32, i32); 8] = [(3190, 3217), (3195, 3220), (3192, 3224), (3189, 3229), (3195, 3230), (3191, 3234), (3186, 3233), (3196, 3214)];
const TREE_AREA: (i32, i32) = (3193, 3222);

struct Args {
    host: String, port: u16, web_port: u16, user: String, pass: String, secs: u64, key: String,
    tele: Option<(i32, i32)>, walk: Option<(i32, i32)>, woodcut: bool,
}

fn xz(v: &str) -> Result<(i32, i32)> {
    let (a, b) = v.split_once(',').context("expected x,z")?;
    Ok((a.trim().parse()?, b.trim().parse()?))
}

fn parse_args() -> Result<Args> {
    let mut a = Args {
        host: "127.0.0.1".into(), port: 43594, web_port: 8888, user: String::new(), pass: "botpass".into(), secs: 60,
        key: concat!(env!("CARGO_MANIFEST_DIR"), "/../../keys/login-rsa.json").into(), tele: None, walk: None, woodcut: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        if k == "--woodcut" { a.woodcut = true; continue; }
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => a.host = v()?, "--port" => a.port = v()?.parse()?, "--web-port" => a.web_port = v()?.parse()?,
            "--user" => a.user = v()?, "--pass" => a.pass = v()?, "--secs" => a.secs = v()?.parse()?, "--key" => a.key = v()?,
            "--tele" => a.tele = Some(xz(&v()?)?), "--walk" => a.walk = Some(xz(&v()?)?),
            _ => bail!("unknown arg {k}"),
        }
    }
    if a.user.is_empty() { bail!("--user is required"); }
    Ok(a)
}

/// GET /crc0 from the world's web port (tiny HTTP/1.0 client). First 36 bytes = 9 archive CRCs.
async fn fetch_crcs(host: &str, port: u16) -> Result<[u8; 36]> {
    let mut s = TcpStream::connect((host, port)).await.context("connect web port for /crc")?;
    s.write_all(format!("GET /crc0 HTTP/1.0\r\nHost: {host}\r\n\r\n").as_bytes()).await?;
    let mut resp = Vec::new();
    s.read_to_end(&mut resp).await?;
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").context("bad HTTP response")? + 4;
    let body = &resp[split..];
    if body.len() < 36 { bail!("/crc body too short ({} bytes)", body.len()); }
    Ok(body[..36].try_into().unwrap())
}

fn rand_i32() -> i32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(Instant::now().elapsed().as_nanos());
    (h.finish() >> 1) as i32 % 99_999_999
}

/// Everything the bot knows about the world, updated from server frames.
#[derive(Default)]
struct World { me: LocalPlayer, inv: Inv, messages: Vec<String> }

impl World {
    fn on_frame(&mut self, opcode: u8, body: &[u8]) {
        match opcode {
            prot::server::PLAYER_INFO => { self.me.on_player_info(body); }
            prot::server::REBUILD_NORMAL => {
                let mut b = Buf::from(body.to_vec());
                let (zx, zz) = (b.g2(), b.g2());
                self.me.on_rebuild(zx, zz);
            }
            prot::server::UPDATE_INV_FULL => { self.inv.apply_full(body, INVENTORY_COM); }
            prot::server::UPDATE_INV_PARTIAL => { self.inv.apply_partial(body, INVENTORY_COM); }
            prot::server::MESSAGE_GAME => { self.messages.push(Buf::from(body.to_vec()).gjstr()); }
            _ => {}
        }
    }
}

/// Outgoing packet helper (owns the ISAAC encryptor).
struct Out { enc: Isaac, buf: Vec<u8> }
impl Out {
    fn send(&mut self, op: u8, len: i16, body: &[u8]) { self.buf.extend(login::encode(&mut self.enc, op, len, body)); }
    fn cheat(&mut self, cmd: &str) {
        let mut body: Vec<u8> = cmd.bytes().collect();
        body.push(10);
        self.send(prot::client::CLIENT_CHEAT, prot::client_len::CLIENT_CHEAT, &body);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Wc { Setup, Travel, Chop { tree: usize, since: Instant }, Drop }

/// Woodcutting brain: Setup (axe) → Travel (tele to the trees) → Chop tree i → after logs, next tree → Drop when ≥ 4 logs.
struct Woodcutter { state: Wc, next_tree: usize, logs: u64, drops: u64, tree_timeouts: u64, last_action: Instant }

impl Woodcutter {
    fn new() -> Self { Woodcutter { state: Wc::Setup, next_tree: 0, logs: 0, drops: 0, tree_timeouts: 0, last_action: Instant::now() } }

    fn tick(&mut self, w: &mut World, out: &mut Out) {
        let msgs: Vec<String> = w.messages.drain(..).collect();
        for m in &msgs {
            eprintln!("[rsbot] msg: {m}");
            if m.starts_with("You get some") { self.logs += 1; }
        }
        let now = Instant::now();
        if now.duration_since(self.last_action) < Duration::from_millis(1200) { return; } // ≈ 2 ticks between actions
        match self.state {
            Wc::Setup => {
                if w.inv.count(OBJ_BRONZE_AXE) == 0 { out.cheat("give bronze_axe"); }
                self.state = Wc::Travel;
            }
            Wc::Travel => {
                let near = w.me.pos.is_some_and(|(x, z, _)| (x - TREE_AREA.0).abs() < 30 && (z - TREE_AREA.1).abs() < 30);
                if near { self.state = self.pick_tree(now); } else { out.cheat(&format!("tele {}", local::tele_arg(TREE_AREA.0, TREE_AREA.1, 0))); }
            }
            Wc::Chop { tree, since } => {
                let got_logs = msgs.iter().any(|m| m.starts_with("You get some"));
                let failed = msgs.iter().any(|m| m.contains("do not have an axe") || m.contains("too full"));
                if w.inv.count(OBJ_LOGS) >= 4 || msgs.iter().any(|m| m.contains("too full")) {
                    self.state = Wc::Drop;
                } else if got_logs || failed {
                    self.state = self.pick_tree(now);
                } else if now.duration_since(since) > Duration::from_secs(30) {
                    self.tree_timeouts += 1; // stump, blocked, or someone else took it
                    self.state = self.pick_tree(now);
                } else if now.duration_since(since) < Duration::from_millis(1300) || msgs.is_empty() && now.duration_since(since).as_secs() % 6 == 0 {
                    // Locs aren't PathingEntities: the server never paths to them on its own (Player.pathToPathingTarget).
                    // Like the real client: MOVE_OPCLICK to a tile beside the 2x2 tree (server paths to the last point when
                    // NODE_CLIENT_ROUTEFINDER=false), then the OPLOC in the same batch.
                    let (x, z) = TREES[tree];
                    out.send(prot::client::MOVE_OPCLICK, prot::client_len::MOVE_OPCLICK, &local::move_click_body(x, z - 1, false));
                    let mut b = Buf::new();
                    b.p2(x).p2(z).p2(LOC_TREE as i32);
                    out.send(prot::client::OPLOC1, prot::client_len::OPLOC1, &b.data);
                }
            }
            Wc::Drop => match w.inv.first_slot(OBJ_LOGS) {
                Some(slot) => {
                    let mut b = Buf::new();
                    b.p2(OBJ_LOGS as i32).p2(slot as i32).p2(INVENTORY_COM as i32);
                    out.send(prot::client::OPHELD5, prot::client_len::OPHELD5, &b.data);
                    self.drops += 1;
                    w.inv.slots[slot] = None; // optimistic; the server's UPDATE_INV_PARTIAL confirms
                }
                None => self.state = self.pick_tree(now),
            },
        }
        self.last_action = now;
    }

    fn pick_tree(&mut self, now: Instant) -> Wc {
        let tree = self.next_tree % TREES.len();
        self.next_tree += 1;
        Wc::Chop { tree, since: now }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args = parse_args()?;
    let keyj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&args.key).with_context(|| format!("read key {}", args.key))?)?;
    let key = RsaKey::from_hex(keyj["n_hex"].as_str().unwrap(), keyj["e_hex"].as_str().unwrap()).context("bad key")?;
    let crcs = fetch_crcs(&args.host, args.web_port).await?;

    let t0 = Instant::now();
    let mut s = TcpStream::connect((args.host.as_str(), args.port)).await.context("connect game port")?;
    s.set_nodelay(true)?;
    s.write_all(&[14, 0]).await?;
    let mut hdr = [0u8; 17];
    s.read_exact(&mut hdr).await.context("read seed")?;
    if hdr[8] != 0 { bail!("login step 1 status {} ({})", hdr[8], login::response_text(hdr[8])); }
    let server_seed = u64::from_be_bytes(hdr[9..17].try_into().unwrap());

    let req = login::LoginRequest { username: &args.user, password: &args.pass, reconnect: false, low_mem: true, uid: 1337, crcs: &crcs };
    let (block, enc, dec) = login::build_login(&req, server_seed, [rand_i32(), rand_i32()], &key);
    s.write_all(&block).await?;
    let code = s.read_u8().await.context("read login response")?;
    if code != 2 { bail!("login failed: {code} ({})", login::response_text(code)); }
    let staff = s.read_u8().await?;
    let _mouse = s.read_u8().await?;
    eprintln!("[rsbot] {} logged in (staff {staff}) in {} ms", args.user, t0.elapsed().as_millis());

    let mut frames = FrameDecoder::new(dec);
    let mut out = Out { enc, buf: Vec::new() };
    let mut world = World::default();
    let mut brain = args.woodcut.then(Woodcutter::new);
    let mut counts: BTreeMap<&'static str, u64> = BTreeMap::new();
    let (mut n_frames, mut bytes_in, mut last_pos) = (0u64, 0u64, None);
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let mut think = tokio::time::interval(Duration::from_millis(300));
    let deadline = tokio::time::sleep(Duration::from_secs(args.secs));
    tokio::pin!(deadline);
    let mut rbuf = vec![0u8; 16384];
    let t_login = Instant::now();
    let (mut tele_done, mut walk_done) = (args.tele.is_none(), args.walk.is_none());

    let outcome: Result<&str> = loop {
        tokio::select! {
            _ = &mut deadline => break Ok("deadline"),
            _ = keepalive.tick() => out.send(prot::client::NO_TIMEOUT, prot::client_len::NO_TIMEOUT, &[]),
            _ = think.tick() => {
                let t = t_login.elapsed().as_secs();
                if !tele_done && t >= 3 {
                    let (x, z) = args.tele.unwrap();
                    out.cheat(&format!("tele {}", local::tele_arg(x, z, 0)));
                    tele_done = true;
                } else if tele_done && !walk_done && t >= 6 {
                    let (x, z) = args.walk.unwrap();
                    out.send(prot::client::MOVE_GAMECLICK, prot::client_len::MOVE_GAMECLICK, &local::move_click_body(x, z, false));
                    walk_done = true;
                }
                if let Some(b) = brain.as_mut() { b.tick(&mut world, &mut out); } else {
                    for m in world.messages.drain(..) { eprintln!("[rsbot] msg: {m}"); }
                }
            }
            r = s.read(&mut rbuf) => {
                let n = r?;
                if n == 0 { break Ok("server closed connection"); }
                bytes_in += n as u64;
                frames.push(&rbuf[..n]);
                let mut stop = None;
                loop {
                    match frames.next() {
                        Ok(Some(f)) => {
                            n_frames += 1;
                            *counts.entry(prot::server_name(f.opcode)).or_default() += 1;
                            world.on_frame(f.opcode, &f.body);
                            if f.opcode == prot::server::LOGOUT { stop = Some(Ok("server sent LOGOUT")); }
                        }
                        Ok(None) => break,
                        Err(e) => { stop = Some(Err(anyhow::Error::new(e))); break; }
                    }
                }
                if world.me.pos != last_pos {
                    if brain.is_none() { eprintln!("[rsbot] t={:.1}s pos {:?}", t_login.elapsed().as_secs_f32(), world.me.pos); }
                    last_pos = world.me.pos;
                }
                if let Some(o) = stop { break o; }
            }
        }
        if !out.buf.is_empty() {
            s.write_all(&out.buf).await?;
            out.buf.clear();
        }
    };
    let _ = LocalUpdate::None;
    let mut summary = serde_json::json!({
        "user": args.user, "secs_online": t0.elapsed().as_secs_f64(), "frames": n_frames, "bytes_in": bytes_in,
        "final_pos": world.me.pos, "moves": world.me.moves,
        "end": match &outcome { Ok(r) => r.to_string(), Err(e) => format!("ERROR: {e:#}") }, "opcodes": counts,
    });
    if let Some(b) = &brain {
        summary["woodcut"] = serde_json::json!({ "logs": b.logs, "drops": b.drops, "tree_timeouts": b.tree_timeouts, "state": format!("{:?}", b.state) });
    }
    println!("{}", serde_json::to_string_pretty(&summary)?);
    outcome.map(|_| ())
}
