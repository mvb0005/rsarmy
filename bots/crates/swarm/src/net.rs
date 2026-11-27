//! Connect + login + framed I/O for one bot (protocol in rs-proto; see docs/PROTOCOL.md).
use std::time::Instant;

use anyhow::{bail, Context, Result};
use rs_proto::{frame::FrameDecoder, isaac::Isaac, login, prot, rsa::RsaKey, Buf};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Clone)]
pub struct Endpoint { pub host: String, pub port: u16, pub web_port: u16, pub key: std::sync::Arc<RsaKey>, pub crcs: [u8; 36] }

impl Endpoint {
    pub async fn new(host: &str, port: u16, web_port: u16, key_path: &str) -> Result<Self> {
        let keyj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(key_path).with_context(|| format!("read {key_path}"))?)?;
        let key = RsaKey::from_hex(keyj["n_hex"].as_str().unwrap(), keyj["e_hex"].as_str().unwrap()).context("bad key")?;
        // retried: a single connection reset from the engine's web port during a hot reload's re-exec killed the whole
        // army (`Error: Connection reset by peer`, every session lost, 2026-11-18)
        let mut crcs = fetch_crcs(host, web_port).await;
        for attempt in 1..=10u64 {
            if crcs.is_ok() { break; }
            eprintln!("[rcarmy] /crc fetch failed ({}); retry {attempt}/10", crcs.as_ref().err().map(|e| e.to_string()).unwrap_or_default());
            tokio::time::sleep(std::time::Duration::from_millis(500 * attempt)).await;
            crcs = fetch_crcs(host, web_port).await;
        }
        let crcs = crcs?;
        Ok(Endpoint { host: host.into(), port, web_port, key: std::sync::Arc::new(key), crcs })
    }
}

/// Bounded: a connect or read that never answers must fail (and be retried), not hang startup forever.
async fn fetch_crcs(host: &str, port: u16) -> Result<[u8; 36]> {
    tokio::time::timeout(std::time::Duration::from_secs(5), fetch_crcs_once(host, port)).await.context("/crc fetch timed out after 5 s")?
}

async fn fetch_crcs_once(host: &str, port: u16) -> Result<[u8; 36]> {
    let mut s = TcpStream::connect((host, port)).await.context("connect web port for /crc")?;
    s.write_all(format!("GET /crc0 HTTP/1.0\r\nHost: {host}\r\n\r\n").as_bytes()).await?;
    let mut resp = Vec::new();
    s.read_to_end(&mut resp).await?;
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").context("bad HTTP response")? + 4;
    let body = &resp[split..];
    if body.len() < 36 { bail!("/crc body too short"); }
    Ok(body[..36].try_into().unwrap())
}

fn rand_i32() -> i32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(Instant::now().elapsed().as_nanos());
    (h.finish() >> 1) as i32 % 99_999_999
}

/// Login result code as an error string "login failed: N (text)" (callers match transient codes 1/5/8).
pub async fn connect(ep: &Endpoint, user: &str, pass: &str) -> Result<(TcpStream, Isaac, Isaac)> {
    let mut s = TcpStream::connect((ep.host.as_str(), ep.port)).await.context("connect game port")?;
    s.set_nodelay(true)?;
    s.write_all(&[14, 0]).await?;
    let mut hdr = [0u8; 17];
    s.read_exact(&mut hdr).await.context("read seed")?;
    if hdr[8] != 0 { bail!("login failed: {} ({})", hdr[8], login::response_text(hdr[8])); }
    let server_seed = u64::from_be_bytes(hdr[9..17].try_into().unwrap());
    let req = login::LoginRequest { username: user, password: pass, reconnect: false, low_mem: true, uid: 1337, crcs: &ep.crcs };
    let (block, enc, dec) = login::build_login(&req, server_seed, [rand_i32(), rand_i32()], &ep.key);
    s.write_all(&block).await?;
    let code = s.read_u8().await.context("read login response")?;
    if code != 2 { bail!("login failed: {code} ({})", login::response_text(code)); }
    let _staff = s.read_u8().await?;
    let _mouse = s.read_u8().await?;
    Ok((s, enc, dec))
}

pub fn transient_login_error(e: &anyhow::Error) -> bool {
    let m = format!("{e:#}");
    ["login failed: 1 ", "login failed: 5 ", "login failed: 8 ", "connect game port", "read seed", "read login response"].iter().any(|c| m.contains(c))
}

/// Outgoing packets (owns the encryptor). Buffered; the session loop flushes.
pub struct Out { enc: Isaac, pub buf: Vec<u8>, /** a fragile bot's tile: a walk click whose straight line enters White Wolf Mountain is not sent (exec sets it per tick) */ pub guard: Option<(i32, i32)>, /** the click the guard refused */ pub refused: Option<(i32, i32)> }

impl Out {
    pub fn new(enc: Isaac) -> Self { Out { enc, buf: Vec::with_capacity(256), guard: None, refused: None } }
    pub fn enc_state(&self) -> rs_proto::isaac::IsaacState { self.enc.state() }
    pub fn send(&mut self, op: u8, len: i16, body: &[u8]) { self.buf.extend(login::encode(&mut self.enc, op, len, body)); }
    fn p2s(vals: &[i32]) -> Vec<u8> { let mut b = Buf::new(); for v in vals { b.p2(*v); } b.data }
    pub fn keepalive(&mut self) { self.send(prot::client::NO_TIMEOUT, prot::client_len::NO_TIMEOUT, &[]); }
    pub fn move_click(&mut self, x: i32, z: i32, run: bool) {
        if self.blocked(x, z) { return; }
        self.send(prot::client::MOVE_GAMECLICK, prot::client_len::MOVE_GAMECLICK, &rs_proto::local::move_click_body(x, z, run));
    }
    /// The mountain guard: true (and `refused` set) when the guarded bot stands outside the box and the straight line to
    /// (x, z) enters it. A bot already inside may walk out.
    fn blocked(&mut self, x: i32, z: i32) -> bool {
        let Some(p) = self.guard else { return false };
        if crate::routes::segment_enters_mountain(p, (x, z)) { self.refused = Some((x, z)); true } else { false }
    }
    /// Like the real client: walk next to the loc (server paths when NODE_CLIENT_ROUTEFINDER=false), then op it.
    /// `approach`: engine-verified tile to stand on (forceapproach-aware); defaults to the loc tile (server moves near).
    pub fn op_loc(&mut self, op: u8, id: u16, x: i32, z: i32, run: bool) { self.op_loc_from(op, id, x, z, (x, z), run) }
    /// OPLOCn alone (no walk): for a player already on the approach tile (the crafter at its altar)
    pub fn op_loc_here(&mut self, op: u8, id: u16, x: i32, z: i32) {
        let opcode = match op { 1 => prot::client::OPLOC1, 2 => prot::client::OPLOC2, 3 => prot::client::OPLOC3, 4 => prot::client::OPLOC4, _ => prot::client::OPLOC5 };
        self.send(opcode, 6, &Self::p2s(&[x, z, id as i32]));
    }
    pub fn op_loc_from(&mut self, op: u8, id: u16, x: i32, z: i32, approach: (i32, i32), run: bool) {
        if self.blocked(approach.0, approach.1) { return; }
        self.send(prot::client::MOVE_OPCLICK, prot::client_len::MOVE_OPCLICK, &rs_proto::local::move_click_body(approach.0, approach.1, run));
        let opcode = match op { 1 => prot::client::OPLOC1, 2 => prot::client::OPLOC2, 3 => prot::client::OPLOC3, 4 => prot::client::OPLOC4, _ => prot::client::OPLOC5 };
        self.send(opcode, 6, &Self::p2s(&[x, z, id as i32]));
    }
    /// Use an inventory item on a loc (OPLOCU: x, z, loc, useObj, useSlot, useCom).
    pub fn op_loc_u(&mut self, id: u16, x: i32, z: i32, approach: (i32, i32), obj: u16, slot: usize, run: bool) {
        self.send(prot::client::MOVE_OPCLICK, prot::client_len::MOVE_OPCLICK, &rs_proto::local::move_click_body(approach.0, approach.1, run));
        self.send(prot::client::OPLOCU, prot::client_len::OPLOCU, &Self::p2s(&[x, z, id as i32, obj as i32, slot as i32, crate::ids::COM_INVENTORY as i32]));
    }
    pub fn op_npc(&mut self, op: u8, nid: u16) {
        let opcode = match op { 1 => prot::client::OPNPC1, 2 => prot::client::OPNPC2, 3 => prot::client::OPNPC3, 4 => prot::client::OPNPC4, _ => prot::client::OPNPC5 };
        self.send(opcode, 2, &Self::p2s(&[nid as i32]));
    }
    /// Cast a spell on an npc (OPNPCT: npc slot, spell component, e.g. magic:wind_strike 1152)
    pub fn op_npc_t(&mut self, nid: u16, spell: u16) {
        self.send(prot::client::OPNPCT, prot::client_len::OPNPCT, &Self::p2s(&[nid as i32, spell as i32]));
    }
    /// Use an inventory item on an npc (OPNPCU: npc slot, useObj, useSlot, useCom)
    pub fn op_npc_u(&mut self, nid: u16, obj: u16, slot: usize) {
        self.send(prot::client::OPNPCU, prot::client_len::OPNPCU, &Self::p2s(&[nid as i32, obj as i32, slot as i32, crate::ids::COM_INVENTORY as i32]));
    }
    /// OPPLAYERT: cast spell component `com` on player `pid` (Tele Other, docs/FACTIONS.md)
    pub fn op_player_t(&mut self, pid: u16, com: u16) { self.send(prot::client::OPPLAYERT, prot::client_len::OPPLAYERT, &Self::p2s(&[pid as i32, com as i32])); }
    pub fn op_player_trade(&mut self, pid: u16) { self.send(prot::client::OPPLAYER4, prot::client_len::OPPLAYER4, &Self::p2s(&[pid as i32])); }
    /// OPPLAYER1-5 on player `pid` (Castle Wars: 2 = Attack, 5 = Take-from)
    pub fn op_player(&mut self, op: u8, pid: u16) {
        let opcode = match op { 1 => prot::client::OPPLAYER1, 2 => prot::client::OPPLAYER2, 3 => prot::client::OPPLAYER3, 4 => prot::client::OPPLAYER4, _ => prot::client::OPPLAYER5 };
        self.send(opcode, 2, &Self::p2s(&[pid as i32]));
    }
    /// OPPLAYERU: use a held item on player `pid` (pid, obj, slot, com): bandages on a teammate
    pub fn op_player_u(&mut self, pid: u16, obj: u16, slot: usize) {
        self.send(prot::client::OPPLAYERU, prot::client_len::OPPLAYERU, &Self::p2s(&[pid as i32, obj as i32, slot as i32, crate::ids::COM_INVENTORY as i32]));
    }
    /// public chat (colour 0, effect 0). One per tick: the server drops a second in the same tick (socialProtect)
    pub fn say(&mut self, text: &str) {
        self.send(prot::client::MESSAGE_PUBLIC, prot::client_len::MESSAGE_PUBLIC, &rs_proto::chat::message_public(0, 0, text));
    }
    /// private message; the server needs `name` on our friend list
    pub fn pm(&mut self, name: &str, text: &str) {
        self.send(prot::client::MESSAGE_PRIVATE, prot::client_len::MESSAGE_PRIVATE, &rs_proto::chat::message_private(name, text));
    }
    pub fn friend_add(&mut self, name: &str) { self.send(prot::client::FRIENDLIST_ADD, prot::client_len::FRIENDLIST_ADD, &rs_proto::chat::friend_body(name)); }
    pub fn friend_del(&mut self, name: &str) { self.send(prot::client::FRIENDLIST_DEL, prot::client_len::FRIENDLIST_DEL, &rs_proto::chat::friend_body(name)); }
    pub fn if_button(&mut self, com: u16) { self.send(prot::client::IF_BUTTON, prot::client_len::IF_BUTTON, &Self::p2s(&[com as i32])); }
    pub fn resume(&mut self) { self.send(prot::client::RESUME_PAUSEBUTTON, prot::client_len::RESUME_PAUSEBUTTON, &Self::p2s(&[0])); }
    /// answer an "Enter amount" dialog (offer-X / withdraw-X)
    pub fn resume_count(&mut self, n: i32) { let mut b = Buf::new(); b.p4(n); self.send(prot::client::RESUME_P_COUNTDIALOG, prot::client_len::RESUME_P_COUNTDIALOG, &b.data); }
    pub fn close_modal(&mut self) { self.send(prot::client::CLOSE_MODAL, prot::client_len::CLOSE_MODAL, &[]); }
    pub fn drop_slot(&mut self, obj: u16, slot: usize) { self.send(prot::client::OPHELD5, prot::client_len::OPHELD5, &Self::p2s(&[obj as i32, slot as i32, crate::ids::COM_INVENTORY as i32])); }
    /// INV_BUTTON4 = "Offer-All" on the trade side inventory (trade.rs2 [inv_button4,tradeside:inv]).
    pub fn trade_offer_all(&mut self, obj: u16, slot: usize) { self.send(prot::client::INV_BUTTON4, prot::client_len::INV_BUTTON4, &Self::p2s(&[obj as i32, slot as i32, crate::ids::COM_TRADESIDE_INV as i32])); }
    /// OPOBJ3 = "Take" a ground item (absolute tile)
    /// Like the real client: a move click to the stack (the server paths into reach: beside a table, round a coop
    /// edge), then OPOBJ3. A bare OPOBJ from next to a table item was "I can't reach that!" forever (Steels on Cook's
    /// Assistant's bucket and Ernest's poison, 2026-11-18).
    pub fn take_obj_walk(&mut self, x: i32, z: i32, obj: u16, run: bool) {
        self.send(prot::client::MOVE_OPCLICK, prot::client_len::MOVE_OPCLICK, &rs_proto::local::move_click_body(x, z, run));
        self.take_obj(x, z, obj);
    }
    /// OPOBJU = use an inventory item on a ground item (x, z, obj, useObj, useSlot, useCom), after a move click to it
    /// (Clock Tower: a bucket of water on the red-hot black cog)
    pub fn op_obj_u(&mut self, x: i32, z: i32, obj: u16, use_obj: u16, slot: usize, run: bool) {
        self.send(prot::client::MOVE_OPCLICK, prot::client_len::MOVE_OPCLICK, &rs_proto::local::move_click_body(x, z, run));
        self.send(prot::client::OPOBJU, prot::client_len::OPOBJU, &Self::p2s(&[x, z, obj as i32, use_obj as i32, slot as i32, crate::ids::COM_INVENTORY as i32]));
    }
    pub fn take_obj(&mut self, x: i32, z: i32, obj: u16) { self.send(prot::client::OPOBJ3, prot::client_len::OPOBJ3, &Self::p2s(&[x, z, obj as i32])); }
    /// OPHELD1 on an inventory item ("Open" on a strange box)
    pub fn op_held1(&mut self, obj: u16, slot: usize) { self.send(prot::client::OPHELD1, prot::client_len::OPHELD1, &Self::p2s(&[obj as i32, slot as i32, crate::ids::COM_INVENTORY as i32])); }
    /// OPHELD2 on an inventory item: "Wield" for weapons/pickaxes (iop2).
    pub fn wield_slot(&mut self, obj: u16, slot: usize) { self.send(prot::client::OPHELD2, prot::client_len::OPHELD2, &Self::p2s(&[obj as i32, slot as i32, crate::ids::COM_INVENTORY as i32])); }
    /// use held `obj` (slot) on held `onto` (slot) — e.g. a pickaxe head on its handle
    pub fn op_held_u(&mut self, obj: u16, slot: usize, onto: u16, onto_slot: usize) {
        let c = crate::ids::COM_INVENTORY as i32;
        self.send(prot::client::OPHELDU, prot::client_len::OPHELDU, &Self::p2s(&[onto as i32, onto_slot as i32, c, obj as i32, slot as i32, c]));
    }
    pub fn logout(&mut self) { self.if_button(crate::ids::COM_LOGOUT); }
    /// `::cmd` (staff cheats). Test tools on a local production=false engine only (bin/rectest); the army never cheats.
    pub fn cheat(&mut self, cmd: &str) { let mut b: Vec<u8> = cmd.bytes().collect(); b.push(10); self.send(prot::client::CLIENT_CHEAT, prot::client_len::CLIENT_CHEAT, &b); }
    pub fn inv_button(&mut self, op: u8, obj: u16, slot: usize, com: u16) {
        let opcode = match op { 1 => prot::client::INV_BUTTON1, 2 => prot::client::INV_BUTTON2, 3 => prot::client::INV_BUTTON3, 4 => prot::client::INV_BUTTON4, _ => prot::client::INV_BUTTON5 };
        self.send(opcode, 6, &Self::p2s(&[obj as i32, slot as i32, com as i32]));
    }
}

pub struct Session { pub stream: TcpStream, pub frames: FrameDecoder, pub out: Out }

impl Session {
    pub fn new(stream: TcpStream, enc: Isaac, dec: Isaac) -> Self { Session { stream, frames: FrameDecoder::new(dec), out: Out::new(enc) } }
    pub async fn flush(&mut self) -> Result<()> {
        if !self.out.buf.is_empty() { self.stream.write_all(&self.out.buf).await?; self.out.buf.clear(); }
        Ok(())
    }
}
