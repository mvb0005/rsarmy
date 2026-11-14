//! rsbot: one headless bot. Logs in over the rev-274 TCP protocol, stays online (NO_TIMEOUT keepalive; the server
//! drops TCP sockets that are silent for 30 s), frames every server packet, and runs a simple brain.
//! ONLY ever point this at our own rsarmy worlds.
//!
//!   rsbot --user bot1 [--pass botpass] [--host 127.0.0.1] [--port 43594] [--web-port 8888] [--secs 60]
//!         [--tele x,z] [--walk x,z]     one-shot: ::tele at t=3s, MOVE_GAMECLICK at t=6s
//!         [--woodcut]                   loop: (skip tutorial via the RuneScape Guide) walk to the Lumbridge-west trees,
//!                                       chop, drop logs, repeat. Plays like a human: no cheats unless --cheats.
//!         [--count N --start K]       run N bots in this process: users <user>K .. <user>K+N-1, staggered logins
//!         [--stagger-ms 200]
//!         [--cheats]                    allow ::give/::tele/::setvar shortcuts (needs staff >= 3 on production worlds)
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use rs_proto::{
    frame::FrameDecoder,
    inv::{Inv, INVENTORY_COM},
    npc::Npcs,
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
/// content pack/interface.pack: 2458=logout:try_logout (the logout tab's button).
const COM_LOGOUT_BUTTON: i32 = 2458;
// content pack/interface.pack + npc.pack ids used by the human-style tutorial skip (tutorial.rs2, runescape_guide.rs2)
const COM_PLAYER_KIT_ACCEPT: i32 = 3651; // player_kit:accept → %tutorial = designed_character
const IF_MULTI2: u16 = 2459;             // two-option chat box
const COM_MULTI2_OPTION1: i32 = 2461;    // multi2:com_1 ("Yes please." to "skip the tutorial?")
const NPC_RUNESCAPE_GUIDE: u16 = 945;    // newbie_basics_instructor, spawns next to the island arrival point

#[derive(Clone)]
struct Args {
    count: u32, start: u32, stagger_ms: u64,
    host: String, port: u16, web_port: u16, user: String, pass: String, secs: u64, key: String,
    tele: Option<(i32, i32)>, walk: Option<(i32, i32)>, woodcut: bool, cheats: bool,
}

fn xz(v: &str) -> Result<(i32, i32)> {
    let (a, b) = v.split_once(',').context("expected x,z")?;
    Ok((a.trim().parse()?, b.trim().parse()?))
}

fn parse_args() -> Result<Args> {
    let mut a = Args {
        count: 1, start: 1, stagger_ms: 200,
        host: "127.0.0.1".into(), port: 43594, web_port: 8888, user: String::new(), pass: "botpass".into(), secs: 60,
        key: concat!(env!("CARGO_MANIFEST_DIR"), "/../../keys/login-rsa.json").into(), tele: None, walk: None, woodcut: false, cheats: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        if k == "--woodcut" { a.woodcut = true; continue; }
        if k == "--cheats" { a.cheats = true; continue; }
        let mut v = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--host" => a.host = v()?, "--port" => a.port = v()?.parse()?, "--web-port" => a.web_port = v()?.parse()?,
            "--user" => a.user = v()?, "--pass" => a.pass = v()?, "--secs" => a.secs = v()?.parse()?, "--key" => a.key = v()?,
            "--count" => a.count = v()?.parse()?, "--start" => a.start = v()?.parse()?, "--stagger-ms" => a.stagger_ms = v()?.parse()?,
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
struct World { me: LocalPlayer, inv: Inv, messages: Vec<String>, tutorial: bool, npcs: Npcs, chat: Option<u16> }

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
            // only sent while %tutorial < 1000 and on the island (content login.rs2 → @start_tutorial)
            prot::server::TUT_OPEN => { self.tutorial = true; }
            prot::server::NPC_INFO => { self.npcs.on_npc_info(body, self.me.pos.map(|(x, z, _)| (x, z))); }
            prot::server::IF_OPENCHAT => { self.chat = Some(Buf::from(body.to_vec()).g2()); }
            prot::server::IF_CLOSE => { self.chat = None; }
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
enum Wc { Setup, Bootstrap { since: Instant }, Tutorial { step: u8, since: Instant }, Travel, Chop { tree: usize, since: Instant }, Drop }

/// Woodcutting brain: Setup (axe) → Travel (tele to the trees) → Chop tree i → after logs, next tree → Drop when ≥ 4 logs.
struct Woodcutter { state: Wc, next_tree: usize, logs: u64, drops: u64, tree_timeouts: u64, last_action: Instant, pub relog: bool, pub bootstraps: u64, cheats: bool, pub tutorials: u64 }

impl Woodcutter {
    fn new(cheats: bool) -> Self {
        Woodcutter { state: Wc::Setup, next_tree: 0, logs: 0, drops: 0, tree_timeouts: 0, last_action: Instant::now(), relog: false, bootstraps: 0, cheats, tutorials: 0 }
    }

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
                if !self.cheats {
                    self.state = if w.tutorial { Wc::Tutorial { step: 0, since: now } } else { Wc::Travel };
                    if !w.tutorial && w.inv.count(OBJ_BRONZE_AXE) == 0 { eprintln!("[rsbot] warning: no bronze axe (starter kit) in inventory"); }
                    self.last_action = now;
                    return;
                }
                if w.inv.count(OBJ_BRONZE_AXE) == 0 { out.cheat("give bronze_axe"); }
                if w.tutorial {
                    // Fresh account: finish the tutorial flag, leave the island, then relog once so the login script
                    // runs ~initalltabs (normal side tabs, no sticky tutorial chat). %tutorial persists in the save.
                    out.cheat("setvar tutorial 1000");
                    out.cheat(&format!("tele {}", local::tele_arg(TREE_AREA.0, TREE_AREA.1, 0)));
                    self.state = Wc::Bootstrap { since: now };
                } else {
                    self.state = Wc::Travel;
                }
            }
            Wc::Bootstrap { since } => {
                if now.duration_since(since) > Duration::from_secs(2) && !self.relog {
                    let mut b = Buf::new();
                    b.p2(COM_LOGOUT_BUTTON);
                    out.send(prot::client::IF_BUTTON, prot::client_len::IF_BUTTON, &b.data);
                    self.relog = true; // main loop reconnects after the server's LOGOUT
                    self.bootstraps += 1;
                }
            }
            Wc::Tutorial { step, since } => {
                // Human-style skip: accept the character design, talk to the RuneScape Guide, click through, "Yes please."
                let waited = now.duration_since(since);
                let on_island = w.me.pos.is_some_and(|(x, z, _)| x < 3160 && z < 3160);
                if step >= 1 && !on_island && w.me.pos.is_some() {
                    // current content (rsarmy): OPNPC1 on the guide at %tutorial = 1 skips straight to tutorial_complete
                    // (teleport to Lumbridge 0_50_50_22_22 + starter kit). The dialogue steps below are only a fallback.
                    w.tutorial = false;
                    self.tutorials += 1;
                    eprintln!("[rsbot] tutorial skipped; now at {:?}", w.me.pos);
                    self.state = Wc::Travel;
                    self.last_action = now;
                    return;
                }
                match step {
                    0 => { let mut b = Buf::new(); b.p2(COM_PLAYER_KIT_ACCEPT); out.send(prot::client::IF_BUTTON, prot::client_len::IF_BUTTON, &b.data);
                           self.state = Wc::Tutorial { step: 1, since: now }; }
                    1 if waited > Duration::from_secs(2) => match w.npcs.find_type(NPC_RUNESCAPE_GUIDE) {
                        Some(n) => { let mut b = Buf::new(); b.p2(n.nid as i32); out.send(prot::client::OPNPC1, prot::client_len::OPNPC1, &b.data);
                                     eprintln!("[rsbot] talking to the RuneScape Guide (nid {})", n.nid); self.state = Wc::Tutorial { step: 2, since: now }; }
                        None if waited > Duration::from_secs(20) => { eprintln!("[rsbot] guide not visible; npcs: {:?}", w.npcs.list.len()); self.state = Wc::Tutorial { step: 1, since: now }; }
                        None => {}
                    },
                    2 => match w.chat {
                        Some(IF_MULTI2) => { let mut b = Buf::new(); b.p2(COM_MULTI2_OPTION1); out.send(prot::client::IF_BUTTON, prot::client_len::IF_BUTTON, &b.data);
                                             self.state = Wc::Tutorial { step: 3, since: now }; }
                        Some(_) => { let mut b = Buf::new(); b.p2(0); out.send(prot::client::RESUME_PAUSEBUTTON, prot::client_len::RESUME_PAUSEBUTTON, &b.data); }
                        None if waited > Duration::from_secs(15) => self.state = Wc::Tutorial { step: 1, since: now },
                        None => {}
                    },
                    3 if !on_island => { w.tutorial = false; self.tutorials += 1; eprintln!("[rsbot] tutorial skipped; now at {:?}", w.me.pos); self.state = Wc::Travel; }
                    3 if waited > Duration::from_secs(20) => self.state = Wc::Tutorial { step: 1, since: now },
                    _ => {}
                }
            }
            Wc::Travel => {
                let near = w.me.pos.is_some_and(|(x, z, _)| (x - TREE_AREA.0).abs() < 6 && (z - TREE_AREA.1).abs() < 6);
                if near { self.state = self.pick_tree(now); }
                else if self.cheats { out.cheat(&format!("tele {}", local::tele_arg(TREE_AREA.0, TREE_AREA.1, 0))); }
                else if now.duration_since(self.last_action) > Duration::from_secs(5) || w.me.moves == 0 {
                    // server pathfinds to the destination (NODE_CLIENT_ROUTEFINDER=false); must be within 104 tiles
                    out.send(prot::client::MOVE_GAMECLICK, prot::client_len::MOVE_GAMECLICK, &local::move_click_body(TREE_AREA.0, TREE_AREA.1, false));
                } else { return; }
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

    /// Called at the start of each new session.
    fn on_session(&mut self) { self.state = Wc::Setup; self.relog = false; self.last_action = Instant::now(); }

    fn pick_tree(&mut self, now: Instant) -> Wc {
        let tree = self.next_tree % TREES.len();
        self.next_tree += 1;
        Wc::Chop { tree, since: now }
    }
}

struct Totals { frames: u64, bytes_in: u64, sessions: u64, login_retries: u64, counts: BTreeMap<&'static str, u64> }

enum End { Deadline, Relog, Logout, Closed }

/// Connect + login. Returns the stream and the ISAAC pair.
async fn connect(args: &Args, key: &RsaKey, crcs: &[u8; 36]) -> Result<(TcpStream, Isaac, Isaac)> {
    let t0 = Instant::now();
    let mut s = TcpStream::connect((args.host.as_str(), args.port)).await.context("connect game port")?;
    s.set_nodelay(true)?;
    s.write_all(&[14, 0]).await?;
    let mut hdr = [0u8; 17];
    s.read_exact(&mut hdr).await.context("read seed")?;
    if hdr[8] != 0 { bail!("login step 1 status {} ({})", hdr[8], login::response_text(hdr[8])); }
    let server_seed = u64::from_be_bytes(hdr[9..17].try_into().unwrap());
    let req = login::LoginRequest { username: &args.user, password: &args.pass, reconnect: false, low_mem: true, uid: 1337, crcs };
    let (block, enc, dec) = login::build_login(&req, server_seed, [rand_i32(), rand_i32()], key);
    s.write_all(&block).await?;
    let code = s.read_u8().await.context("read login response")?;
    if code != 2 { bail!("login failed: {code} ({})", login::response_text(code)); }
    let staff = s.read_u8().await?;
    let _mouse = s.read_u8().await?;
    eprintln!("[rsbot] {} logged in (staff {staff}) in {} ms", args.user, t0.elapsed().as_millis());
    Ok((s, enc, dec))
}

/// One logged-in session: frames in, keepalive + brain out, until deadline / LOGOUT / disconnect / desync (Err).
async fn session(args: &Args, mut s: TcpStream, enc: Isaac, dec: Isaac, world: &mut World, brain: &mut Option<Woodcutter>,
                 tot: &mut Totals, deadline: tokio::time::Instant) -> Result<End> {
    let mut frames = FrameDecoder::new(dec);
    let mut out = Out { enc, buf: Vec::new() };
    let mut keepalive = tokio::time::interval(Duration::from_secs(2));
    let mut think = tokio::time::interval(Duration::from_millis(300));
    let mut rbuf = vec![0u8; 16384];
    let t_login = Instant::now();
    let (mut tele_done, mut walk_done) = (args.tele.is_none(), args.walk.is_none());
    let mut last_pos = None;
    if let Some(b) = brain.as_mut() { b.on_session(); }
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => {
                // log out like a human (logout tab button) so the server saves now, instead of a 60 s socket timeout
                // that also blocks the next login with "already logged in"
                let mut b = Buf::new();
                b.p2(COM_LOGOUT_BUTTON);
                out.send(prot::client::IF_BUTTON, prot::client_len::IF_BUTTON, &b.data);
                s.write_all(&out.buf).await?;
                out.buf.clear();
                let grace = tokio::time::sleep(Duration::from_secs(5));
                tokio::pin!(grace);
                loop {
                    tokio::select! {
                        _ = &mut grace => return Ok(End::Deadline),
                        r = s.read(&mut rbuf) => {
                            let n = r?;
                            if n == 0 { return Ok(End::Deadline); }
                            frames.push(&rbuf[..n]);
                            while let Some(f) = frames.next()? {
                                if f.opcode == prot::server::LOGOUT { return Ok(End::Deadline); }
                            }
                        }
                    }
                }
            }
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
                if let Some(b) = brain.as_mut() { b.tick(world, &mut out); } else {
                    for m in world.messages.drain(..) { eprintln!("[rsbot] msg: {m}"); }
                }
            }
            r = s.read(&mut rbuf) => {
                let n = r?;
                if n == 0 { return Ok(End::Closed); }
                tot.bytes_in += n as u64;
                frames.push(&rbuf[..n]);
                while let Some(f) = frames.next()? {
                    tot.frames += 1;
                    *tot.counts.entry(prot::server_name(f.opcode)).or_default() += 1;
                    world.on_frame(f.opcode, &f.body);
                    if f.opcode == prot::server::LOGOUT {
                        return Ok(if brain.as_ref().is_some_and(|b| b.relog) { End::Relog } else { End::Logout });
                    }
                }
                if world.me.pos != last_pos {
                    if brain.is_none() { eprintln!("[rsbot] t={:.1}s pos {:?}", t_login.elapsed().as_secs_f32(), world.me.pos); }
                    last_pos = world.me.pos;
                }
            }
        }
        if !out.buf.is_empty() {
            s.write_all(&out.buf).await?;
            out.buf.clear();
        }
    }
}

/// One bot's whole life (reconnecting sessions until the deadline). Returns its JSON summary; Err only = desync/fatal.
async fn run_bot(args: Args, key: std::sync::Arc<RsaKey>, crcs: [u8; 36], deadline: tokio::time::Instant) -> (serde_json::Value, bool) {
    let key = &*key;
    let t0 = Instant::now();
    let mut brain = args.woodcut.then(|| Woodcutter::new(args.cheats));
    let mut tot = Totals { frames: 0, bytes_in: 0, sessions: 0, login_retries: 0, counts: BTreeMap::new() };
    let mut world = World::default();
    let outcome: Result<&str> = loop {
        let (s, enc, dec) = match connect(&args, key, &crcs).await {
            Ok(c) => c,
            Err(e) => {
                // transient: 1 retry, 5 still logged in (old session timing out), 8 login server offline (e.g. world
                // reconnecting after a login-pod restart). Back off and retry until the deadline.
                let msg = format!("{e:#}");
                if ["login failed: 1 ", "login failed: 5 ", "login failed: 8 "].iter().any(|c| msg.contains(c))
                    && tokio::time::Instant::now() + Duration::from_secs(5) < deadline {
                    eprintln!("[rsbot] {}: {msg}; retrying in 5 s", args.user);
                    tot.login_retries += 1;
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    continue;
                }
                break Err(e);
            }
        };
        tot.sessions += 1;
        world = World::default();
        match session(&args, s, enc, dec, &mut world, &mut brain, &mut tot, deadline).await {
            Ok(End::Deadline) => break Ok("deadline"),
            Ok(End::Relog) => { eprintln!("[rsbot] relogging after bootstrap"); tokio::time::sleep(Duration::from_secs(2)).await; }
            Ok(End::Logout) => break Ok("server sent LOGOUT"),
            Ok(End::Closed) => break Ok("server closed connection"),
            Err(e) => break Err(e),
        }
    };
    let _ = LocalUpdate::None;
    let mut summary = serde_json::json!({
        "user": args.user, "secs_online": t0.elapsed().as_secs_f64(), "sessions": tot.sessions, "login_retries": tot.login_retries, "frames": tot.frames,
        "bytes_in": tot.bytes_in, "final_pos": world.me.pos, "moves": world.me.moves,
        "end": match &outcome { Ok(r) => r.to_string(), Err(e) => format!("ERROR: {e:#}") }, "opcodes": tot.counts,
    });
    if let Some(b) = &brain {
        summary["woodcut"] = serde_json::json!({ "logs": b.logs, "drops": b.drops, "tree_timeouts": b.tree_timeouts,
            "bootstraps": b.bootstraps, "tutorials_skipped": b.tutorials, "state": format!("{:?}", b.state) });
    }
    (summary, outcome.is_ok())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args = parse_args()?;
    let keyj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&args.key).with_context(|| format!("read key {}", args.key))?)?;
    let key = std::sync::Arc::new(RsaKey::from_hex(keyj["n_hex"].as_str().unwrap(), keyj["e_hex"].as_str().unwrap()).context("bad key")?);
    let crcs = fetch_crcs(&args.host, args.web_port).await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(args.secs);

    if args.count <= 1 {
        let (summary, ok) = run_bot(args, key, crcs, deadline).await;
        println!("{}", serde_json::to_string_pretty(&summary)?);
        if !ok { bail!("{}", summary["end"]); }
        return Ok(());
    }

    // swarm mode: N bots, one task each, staggered logins (the login server bcrypts every login)
    let mut set = tokio::task::JoinSet::new();
    for i in 0..args.count {
        let mut a = args.clone();
        a.user = format!("{}{}", args.user, args.start + i);
        set.spawn(run_bot(a, key.clone(), crcs, deadline));
        tokio::time::sleep(Duration::from_millis(args.stagger_ms)).await;
    }
    let (mut ok, mut failed, mut frames, mut logs) = (0u64, Vec::new(), 0u64, 0u64);
    while let Some(r) = set.join_next().await {
        let (summary, good) = r?;
        frames += summary["frames"].as_u64().unwrap_or(0);
        logs += summary["woodcut"]["logs"].as_u64().unwrap_or(0);
        if good { ok += 1 } else { failed.push(serde_json::json!({ "user": summary["user"], "end": summary["end"] })); }
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "bots": args.count, "ok": ok, "failed": failed, "frames": frames, "logs": logs }))?);
    if !failed.is_empty() { bail!("{} bots failed", failed.len()); }
    Ok(())
}
