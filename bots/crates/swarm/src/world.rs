//! Everything one bot knows, updated from server frames. Cheap to keep for thousands of bots.
use std::collections::HashMap;

use rs_proto::{inv::Inv, local::LocalPlayer, npc::Npcs, prot, Buf};

use crate::ids;

/// (x, z)-keyed maps as pair lists (JSON object keys must be strings)
mod tuple_map {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::HashMap;
    pub fn serialize<S: Serializer>(m: &HashMap<(i32, i32), Vec<(u16, u32)>>, s: S) -> Result<S::Ok, S::Error> { m.iter().collect::<Vec<_>>().serialize(s) }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<HashMap<(i32, i32), Vec<(u16, u32)>>, D::Error> {
        Ok(Vec::<((i32, i32), Vec<(u16, u32)>)>::deserialize(d)?.into_iter().collect())
    }
}

/// Everything a session knows about the game. Serializable so a hot reload can hand it to the re-exec'd process
/// (NPC and zone updates are incremental: a fresh World on an existing connection would desync).
/// `serde(default)`: a field added since the old binary wrote the snapshot takes its default, so a hot reload never drops
/// sessions over a new field (1cdd6fa added `locs` without one: "resumed 0 sessions", all 487 bots relogged, 2026-11-18).
/// The test `world_survives_a_hot_reload` checks both directions.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct World {
    pub me: LocalPlayer,
    pub inv: Inv,
    pub npcs: Npcs,
    pub pid: Option<u16>,
    /// stat → (xp, level)
    pub stats: HashMap<u8, (u32, u8)>,
    pub run_energy: u8,
    /// component → text (dialogue option texts arrive as IF_SETTEXT on multiN:com_k)
    pub texts: HashMap<u16, String>,
    /// component → the frame its text last arrived (a quest journal read is fresh only after the click)
    #[serde(default)]
    pub text_frame: HashMap<u16, u64>,
    /// IF_SETCOLOUR: component → RGB555 (the quest list: red not started, yellow in progress, green done)
    #[serde(default)]
    pub if_colours: HashMap<u16, u16>,
    /// varps the server transmitted (VARP_SMALL / VARP_LARGE)
    #[serde(default)]
    pub varps: HashMap<u16, i32>,
    pub chat: Option<u16>,
    pub main_if: Option<u16>,
    pub side_if: Option<u16>,
    /// trade window inventories
    pub trade_mine: Inv,
    pub trade_other: Inv,
    pub bank: Inv,
    /// worn equipment (wornitems:wear)
    pub worn: Inv,
    /// every other inventory grid the server transmits, by component (the tool leprechaun's store, task::farming)
    pub grids: HashMap<u16, Inv>,
    /// the bank has been opened this session (so `bank` holds real counts)
    pub bank_seen: bool,
    /// IF_SETOBJECT: component → obj shown in it (strange box shapes)
    pub if_objects: std::collections::HashMap<u16, u16>,
    pub tutorial: bool,
    /// last "You have been poisoned!"
    #[serde(skip)]
    pub poisoned_at: Option<std::time::Instant>,
    /// the poison as we track it from its hits (Poison; None: not poisoned). Survives a hot reload with `frames`
    pub poison: Option<Poison>,
    /// last time our hitpoints dropped (a hit landed): tells an untargeted hostile npc apart from one attacking us
    #[serde(skip)]
    pub hurt_at: Option<std::time::Instant>,
    /// bumped on every P_COUNTDIALOG ("Enter amount"): the answer goes back as RESUME_P_COUNTDIALOG
    #[serde(default)]
    pub count_dialog_seq: u64,
    /// bumped on every IF_OPENCHAT: `chat` stays set until the caller clears it (the server sends no close after a
    /// make-menu pick), so a step that waits for a menu to open again compares this instead (exec.rs Fletch)
    #[serde(default)]
    pub chat_seq: u64,
    /// server ticks seen (one PLAYER_INFO per tick): our own clock for tick-exact timing
    #[serde(default)]
    pub frames: u64,
    /// ground items we can see: absolute (x, z) → [(obj, count)] (zone updates; counts above 65535 read as 65535)
    #[serde(with = "tuple_map")]
    pub objs: HashMap<(i32, i32), Vec<(u16, u32)>>,
    /// locs the server changed or deleted since the map loaded (LOC_ADD_CHANGE / LOC_DEL): (x, z) → (shape, loc id,
    /// u16::MAX = deleted). The static map is the webwalk graph's; this is only what moved, e.g. a coffin another bot
    /// opened (Restless Ghost, loc_change for 300 ticks: Lux Steel's open-the-shut-coffin timed out, 2026-11-18)
    /// not in the snapshot: tuple keys aren't JSON map keys (serde_json refuses them), and these are short-lived
    #[serde(skip)]
    pub locs: HashMap<(i32, i32), Vec<(u8, u16)>>,
    /// base tile of the zone that standalone OBJ_* packets refer to (UPDATE_ZONE_PARTIAL_FOLLOWS / FULL_FOLLOWS)
    zone_base: Option<(i32, i32)>,
    /// messages since the last drain, and a monotonic counter for "message since step start" checks
    pub messages: Vec<String>,
    pub msg_seq: u64,
    pub recent: std::collections::VecDeque<(u64, String)>,
    /// the trade requests heard ("<name>:tradereq:"): (message seq, who, when). Unlike `messages` nothing drains them: a job's think
    /// that clears or retains `messages` (fleet::think did, twice: 74b652e4, 7253ba90) can no longer hide a request from the
    /// hand-over receiver. Short-lived, not in the snapshot.
    #[serde(skip)]
    pub trade_reqs: std::collections::VecDeque<(u64, String, std::time::Instant)>,
    /// Demon Slayer: bones handed to Traiborn this session ("You give Traiborn a set of bones.", one each; reset by
    /// "Traiborn hands you a key"). His count lives in a varp we don't see, and this build's journal has the
    /// "needs N more" line commented out, so quest::demon counts the messages (a relog starts from 0: the full 25)
    pub traiborn_given: u32,
    /// "You catch a casket." messages seen this session (casket.rs logs the delta: caught vs opened)
    pub caskets_caught: u64,
    /// Dwarf Cannon: railings found fixed, in quest::mcannon's fixed order ("You replace the railing with no problems." or
    /// "You have already fixed this railing.", one each; a cut hand fixes none). The fixed set is %mcannonmulti, a varp we
    /// don't see. A relog starting from 0 self-heals: the fixed ones answer "already fixed" and count again
    pub mcannon_rails: u32,
    /// Dwarf Cannon: cannon parts found fixed, the same way ("After some tinkering you manage to fix it." or "You've
    /// already fixed this part of the cannon.")
    pub mcannon_parts: u32,
    pub logged_out: bool,
    /// overhead npc text since the last drain: (nid, npc type, text)
    pub npc_said: Vec<(u16, u16, String)>,
    /// the other players in view (PLAYER_INFO walked in full: rs_proto::pinfo) and the chat they said: toolkit 09
    pub others: rs_proto::pinfo::Others,
    /// the last anim each player in view played: pid → (seq id, our frame). Frame-exact timing off another bot's action
    #[serde(skip)]
    pub player_anim: std::collections::HashMap<u16, (u16, u64)>,
    /// our own anims, newest last (at most 16): (our frame, seq id). A melee swing plays its attack anim in the swing's tick
    #[serde(skip)]
    pub my_anims: std::collections::VecDeque<(u64, u16)>,
    /// npc hitsplats, newest last (at most 32): (our frame, nid, damage). Our swing in tick T splats on the npc at T+1
    /// (npc_queue from processPlayers runs in the next processNpcs); duel::flick_frame times swings and damage from them
    #[serde(skip)]
    pub npc_hits: std::collections::VecDeque<(u64, u16, u8)>,
    /// public chat heard, newest last, at most HEARD_CAP: (speaker as base37 text "hal_forger" or "pid17", text, frame)
    #[serde(skip)]
    pub heard: std::collections::VecDeque<(String, String, u64)>,
    /// lines ever pushed to `heard` (a reader compares it with its own mark to find the new ones)
    #[serde(skip)]
    pub heard_seq: u64,
    /// private messages received, newest last, at most HEARD_CAP
    #[serde(skip)]
    pub pms: std::collections::VecDeque<(String, String, u64)>,
}

pub const HEARD_CAP: usize = 50;

/// One poison hit every 30 ticks (poison.rs2 [timer,poison]: settimer(poison, 30)), the first 30 ticks after the
/// poisoning
pub const POISON_HIT_TICKS: u64 = 30;
/// Severity assumed until the first hit shows the real one: the triffid's 10 (antimacro.npc), the commonest poisoner
pub const POISON_PRIOR: u32 = 10;
/// a hp drop within this many ticks of a hit's due tick is that hit (the timer queues the damage with delay 0: due
/// or one tick later, and our tick count can sit a frame off the server's)
const POISON_HIT_SLACK: u64 = 3;

/// One hit at %poison = `sev` (poison.rs2: `queue(poison_damage, 0, (%poison + 4) / 5)`, then `%poison - 1`)
pub fn poison_hit(sev: u32) -> u32 { (sev + 4) / 5 }
/// all the damage still due at %poison = `sev`: one hit per point (severity 10: 2,2,2,2,2,1,1,1,1,1 = 15; the Karamja
/// tribesmen's 55: 11 ×5, 10 ×5 … 1 ×5 = 330 over 55 hits, 16.5 min)
pub fn poison_due(sev: u32) -> u32 { (1..=sev).map(poison_hit).sum() }

/// A poison tracked from its hits, so any severity reads right (poison.rs2): `sev` is %poison just after tick `at`
/// (World::frames): the poisoning (severity POISON_PRIOR, not yet seen) or the last hit we saw. A hit is due every
/// POISON_HIT_TICKS from `at`, each `poison_hit(%poison)`, %poison falling by one per hit. A hp drop on a due tick is a
/// hit (World::on_poison_hit): one of the damage expected (or one less: the 100-tick regen landing on the same tick)
/// confirms the curve; any other gives %poison from the damage, as the top of the band d + 1 could be (5(d + 1): the regen
/// can hide one), which over-, never under-, states what's due (by at most 5 hits). More damage: a fresh poison of more
/// severity (`%poison = max(%poison, sev)` prints nothing while poisoned), or a combat hit on the same tick. Antipoison, the strange fruit, a
/// death end it. Limit: a relog forgets it (the server's set_poison_login runs it on without a message).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Poison { pub sev: u32, pub at: u64, pub hits: u32 }

impl Poison {
    /// %poison now: hits due since `at` taken off (2 ticks late, so a hit not yet seen is still counted as due)
    pub fn sev_at(&self, frames: u64) -> u32 { self.sev.saturating_sub((frames.saturating_sub(self.at).saturating_sub(2) / POISON_HIT_TICKS) as u32) }
    /// a hp drop of `d` on tick `frames`: a poison hit when it's on a due tick (true), re-anchoring the curve on it
    pub fn on_drop(&mut self, frames: u64, d: u32) -> bool {
        let e = frames.saturating_sub(self.at);
        if e + POISON_HIT_SLACK < POISON_HIT_TICKS { return false; }
        let k = (e + POISON_HIT_SLACK) / POISON_HIT_TICKS;
        if e.abs_diff(k * POISON_HIT_TICKS) > POISON_HIT_SLACK { return false; }
        let p = self.sev.saturating_sub(k as u32 - 1);
        if p == 0 { return false; } // run out: a drop on its old cadence is someone's hit
        let want = poison_hit(p);
        // (d + 1: the regen may have landed on this tick too, so a d is a d + 1 at worst)
        let p = if d == want || d + 1 == want { p } else if d > want { 5 * (d + 1) } else { (5 * (d + 1)).min(p) };
        *self = Poison { sev: p - 1, at: frames, hits: self.hits + 1 };
        true
    }
}

impl World {
    fn hear(&mut self, who: String, text: String) {
        self.heard.push_back((who, text, self.frames));
        self.heard_seq += 1;
        if self.heard.len() > HEARD_CAP { self.heard.pop_front(); }
    }
    /// public chat heard from `speaker` (any spelling of the name) with frame >= `since`
    pub fn heard_from<'a>(&'a self, speaker: &'a str, since: u64) -> impl Iterator<Item = &'a (String, String, u64)> + 'a {
        let want = rs_proto::chat::norm_name(speaker);
        self.heard.iter().filter(move |h| h.2 >= since && h.0 == want)
    }
    /// private messages from `from` with frame >= `since`
    pub fn pms_from<'a>(&'a self, from: &'a str, since: u64) -> impl Iterator<Item = &'a (String, String, u64)> + 'a {
        let want = rs_proto::chat::norm_name(from);
        self.pms.iter().filter(move |h| h.2 >= since && h.0 == want)
    }

    pub fn on_frame(&mut self, opcode: u8, body: &[u8]) {
        let b = || Buf::from(body.to_vec());
        match opcode {
            prot::server::PLAYER_INFO => {
                self.frames += 1;
                self.me.on_player_info(body);
                for c in self.others.on_player_info(body) {
                    let who = c.name.unwrap_or_else(|| format!("pid{}", c.pid));
                    self.hear(who, c.text.trim().to_string());
                }
                for &(pid, a) in &self.others.anims { self.player_anim.insert(pid, (a, self.frames)); }
                if let Some(a) = self.others.my_anim { self.my_anims.push_back((self.frames, a)); if self.my_anims.len() > 16 { self.my_anims.pop_front(); } }
            }
            prot::server::MESSAGE_PRIVATE => {
                if let Some(m) = rs_proto::chat::parse_private_in(body) {
                    self.pms.push_back((m.from, m.text.trim().to_string(), self.frames));
                    if self.pms.len() > HEARD_CAP { self.pms.pop_front(); }
                }
            }
            prot::server::NPC_INFO => {
                self.npcs.on_npc_info(body, self.me.pos.map(|(x, z, _)| (x, z)));
                for &(nid, d) in &self.npcs.hits { self.npc_hits.push_back((self.frames, nid, d)); }
                while self.npc_hits.len() > 32 { self.npc_hits.pop_front(); }
                let said: Vec<(u16, u16, String)> = self.npcs.says.iter().filter_map(|(nid, t)| self.npcs.list.iter().find(|n| n.nid == *nid).map(|n| (*nid, n.ntype, t.clone()))).collect();
                self.npc_said.extend(said);
                if self.npc_said.len() > 64 { let k = self.npc_said.len() - 64; self.npc_said.drain(..k); }
            }
            prot::server::REBUILD_NORMAL => { let mut b = b(); let (zx, zz) = (b.g2(), b.g2()); self.me.on_rebuild(zx, zz); self.objs.clear(); self.locs.clear(); }
            prot::server::UPDATE_ZONE_FULL_FOLLOWS | prot::server::UPDATE_ZONE_PARTIAL_FOLLOWS | prot::server::UPDATE_ZONE_PARTIAL_ENCLOSED => {
                let mut b = b();
                let Some((ox, oz)) = self.me.origin() else { return };
                let base = (ox + b.g1() as i32, oz + b.g1() as i32);
                if opcode == prot::server::UPDATE_ZONE_FULL_FOLLOWS {
                    let out = |x: i32, z: i32| !(x >= base.0 && x < base.0 + 8 && z >= base.1 && z < base.1 + 8);
                    self.objs.retain(|(x, z), _| out(*x, *z));
                    self.locs.retain(|(x, z), _| out(*x, *z));
                }
                if opcode == prot::server::UPDATE_ZONE_PARTIAL_ENCLOSED {
                    // a run of zone messages, each prefixed with its own opcode
                    let rest = &body[2..];
                    let mut i = 0;
                    while i < rest.len() {
                        let op = rest[i];
                        let len = match op { prot::server::OBJ_ADD => 5, prot::server::OBJ_DEL => 3, prot::server::OBJ_COUNT => 7, prot::server::OBJ_REVEAL => 7,
                            prot::server::LOC_ANIM => 4, prot::server::MAP_ANIM => 6, prot::server::MAP_PROJANIM => 15, prot::server::LOC_ADD_CHANGE => 4,
                            prot::server::LOC_DEL => 2, prot::server::LOC_MERGE => 14, _ => break };
                        if i + 1 + len > rest.len() { break; }
                        if matches!(op, prot::server::OBJ_ADD | prot::server::OBJ_DEL | prot::server::OBJ_COUNT | prot::server::OBJ_REVEAL) { self.zone_obj(op, &rest[i + 1..i + 1 + len], base); }
                        if matches!(op, prot::server::LOC_ADD_CHANGE | prot::server::LOC_DEL) { self.zone_loc(op, &rest[i + 1..i + 1 + len], base); }
                        i += 1 + len;
                    }
                } else { self.zone_base = Some(base); }
            }
            prot::server::LOC_ADD_CHANGE | prot::server::LOC_DEL => {
                if let Some(base) = self.zone_base { self.zone_loc(opcode, body, base); }
            }
            prot::server::OBJ_ADD | prot::server::OBJ_DEL | prot::server::OBJ_COUNT | prot::server::OBJ_REVEAL => {
                if let Some(base) = self.zone_base { self.zone_obj(opcode, body, base); }
            }
            prot::server::UPDATE_INV_FULL => {
                self.inv.apply_full(body, ids::COM_INVENTORY);
                self.inv_alias_full(body);
                if body.len() >= 2 { let com = u16::from_be_bytes([body[0], body[1]]); self.grids.entry(com).or_default().apply_full(body, com); }
            }
            prot::server::UPDATE_INV_PARTIAL => {
                self.inv.apply_partial(body, ids::COM_INVENTORY);
                self.inv_alias_partial(body);
                if body.len() >= 2 { let com = u16::from_be_bytes([body[0], body[1]]); self.grids.entry(com).or_default().apply_partial(body, com); }
            }
            prot::server::MESSAGE_GAME => {
                let m = b().gjstr();
                self.msg_seq += 1;
                self.recent.push_back((self.msg_seq, m.clone()));
                if let Some(who) = m.strip_suffix(":tradereq:") {
                    self.trade_reqs.push_back((self.msg_seq, who.to_string(), std::time::Instant::now()));
                    if self.trade_reqs.len() > 16 { self.trade_reqs.pop_front(); }
                }
                if self.recent.len() > 64 { self.recent.pop_front(); }
                if m == "You catch a casket." { self.caskets_caught += 1; }
                if m == "You give Traiborn a set of bones." { self.traiborn_given += 1; }
                if m.starts_with("Traiborn hands you a key") { self.traiborn_given = 0; }
                if m == "You replace the railing with no problems." || m == "You have already fixed this railing." { self.mcannon_rails += 1; }
                if m == "After some tinkering you manage to fix it." || m == "You've already fixed this part of the cannon." { self.mcannon_parts += 1; }
                if m.contains("You have been poisoned") {
                    self.poisoned_at = Some(std::time::Instant::now());
                    self.poison = Some(Poison { sev: POISON_PRIOR, at: self.frames, hits: 0 });
                }
                // cured: antipoison, or the strange fruit (strange_fruit.rs2: %poison = min(%poison, -1)). poison.rs2 prints
                // nothing when a poison runs out, so otherwise it stays until poison_left() reads 0
                if m.contains("poison has worn off") || m.contains("dead") || m.contains("You drink some of your antipoison") || m.contains("You eat the fruit") { self.poisoned_at = None; self.poison = None; }
                self.messages.push(m);
            }
            prot::server::TUT_OPEN => { self.tutorial = true; }
            prot::server::UPDATE_PID => { self.pid = Some(b().g2()); }
            prot::server::UPDATE_STAT => { let mut b = b(); let stat = b.g1(); let xp = b.g4() as u32; let lvl = b.g1(); if stat == 3 { self.on_hp(lvl); } self.stats.insert(stat, (xp, lvl)); }
            prot::server::VARP_SMALL => { let mut b = b(); let id = b.g2(); let v = b.g1() as i8 as i32; self.varps.insert(id, v); }
            prot::server::VARP_LARGE => { let mut b = b(); let id = b.g2(); let v = b.g4() as i32; self.varps.insert(id, v); }
            prot::server::UPDATE_RUNENERGY => { self.run_energy = b().g1(); }
            prot::server::IF_SETTEXT => { let mut b = b(); let com = b.g2(); let t = b.gjstr(); self.texts.insert(com, t); self.text_frame.insert(com, self.frames); }
            prot::server::IF_SETCOLOUR => { let mut b = b(); let com = b.g2(); let c = b.g2(); self.if_colours.insert(com, c); }
            prot::server::IF_SETOBJECT => { let mut b = b(); let com = b.g2(); let obj = b.g2(); self.if_objects.insert(com, obj); }
            prot::server::P_COUNTDIALOG => { self.count_dialog_seq += 1; }
            prot::server::IF_OPENCHAT => { self.chat = Some(b().g2()); self.chat_seq += 1; }
            prot::server::IF_OPENMAIN => { self.main_if = Some(b().g2()); self.side_if = None; }
            prot::server::IF_OPENMAIN_SIDE => { let mut b = b(); self.main_if = Some(b.g2()); self.side_if = Some(b.g2()); if self.main_if == Some(ids::IF_BANK) { self.bank_seen = true; } }
            prot::server::IF_CLOSE => { self.chat = None; self.main_if = None; self.side_if = None; }
            prot::server::LOGOUT => { self.logged_out = true; }
            _ => {}
        }
    }

    /// one OBJ_* zone message (coord byte = (x&7)<<4 | (z&7) within the zone at `base`)
    fn zone_obj(&mut self, op: u8, body: &[u8], base: (i32, i32)) {
        let mut b = Buf::from(body.to_vec());
        let c = b.g1() as i32;
        let tile = (base.0 + ((c >> 4) & 7), base.1 + (c & 7));
        let obj = b.g2();
        let v = self.objs.entry(tile).or_default();
        match op {
            prot::server::OBJ_ADD => { let n = b.g2() as u32; v.push((obj, n)); }
            // a private drop turning public; its owner (`pid` = us) already has it from OBJ_ADD and must not add it again
            // (Client.ts: `pid !== this.selfSlot`). Counting our own cow's beef twice left a ghost on the tile after the
            // take: "take 2132 … timed out" ×6 at every cow field (Ivo and other Steels, 2026-11-19)
            prot::server::OBJ_REVEAL => { let n = b.g2() as u32; let owner = b.g2(); if Some(owner) != self.pid { v.push((obj, n)); } }
            prot::server::OBJ_DEL => { if let Some(i) = v.iter().position(|(o, _)| *o == obj) { v.remove(i); } }
            prot::server::OBJ_COUNT => { let old = b.g2() as u32; let new = b.g2() as u32; if let Some(e) = v.iter_mut().find(|(o, n)| *o == obj && *n == old) { e.1 = new; } }
            _ => {}
        }
        if v.is_empty() { self.objs.remove(&tile); }
    }

    fn zone_loc(&mut self, op: u8, body: &[u8], base: (i32, i32)) {
        let mut b = Buf::from(body.to_vec());
        let c = b.g1() as i32;
        let tile = (base.0 + ((c >> 4) & 7), base.1 + (c & 7));
        let shape = b.g1() >> 2;
        let id = if op == prot::server::LOC_ADD_CHANGE { b.g2() } else { u16::MAX };
        let v = self.locs.entry(tile).or_default();
        v.retain(|(s, _)| *s != shape);
        v.push((shape, id));
    }

    /// the loc the server last put on this tile (changed or deleted: u16::MAX), if it changed one since the map loaded
    pub fn loc_changed(&self, x: i32, z: i32) -> Option<u16> {
        self.locs.get(&(x, z)).and_then(|v| v.last()).map(|(_, id)| *id)
    }

    /// the same for one loc shape only (a tile can hold a wall, a ground decor and a centrepiece: a change to one must
    /// not read as the other)
    pub fn loc_changed_shape(&self, x: i32, z: i32, shape: u8) -> Option<u16> {
        self.locs.get(&(x, z)).and_then(|v| v.iter().rev().find(|(s, _)| *s == shape)).map(|(_, id)| *id)
    }

    /// nearest visible ground stack of any of `wanted`: (x, z, obj, count)
    pub fn nearest_obj(&self, wanted: &[u16]) -> Option<(i32, i32, u16, u32)> {
        self.objs.iter().flat_map(|((x, z), v)| v.iter().filter(|(o, _)| wanted.contains(o)).map(move |(o, n)| (*x, *z, *o, *n)))
            .min_by_key(|(x, z, _, _)| self.dist(*x, *z))
    }

    // trade windows reuse UPDATE_INV_* with their own component ids
    fn inv_alias_full(&mut self, body: &[u8]) {
        self.trade_mine.apply_full(body, ids::COM_TRADEMAIN_INV);
        self.trade_other.apply_full(body, ids::COM_TRADEMAIN_OTHERINV);
        self.bank.apply_full(body, ids::COM_BANK_INV);
        self.worn.apply_full(body, ids::COM_WORN);
    }
    fn inv_alias_partial(&mut self, body: &[u8]) {
        self.trade_mine.apply_partial(body, ids::COM_TRADEMAIN_INV);
        self.trade_other.apply_partial(body, ids::COM_TRADEMAIN_OTHERINV);
        self.bank.apply_partial(body, ids::COM_BANK_INV);
        self.worn.apply_partial(body, ids::COM_WORN);
    }

    pub fn pos(&self) -> Option<(i32, i32, u8)> { self.me.pos }
    pub fn xp(&self, stat: u8) -> u32 { self.stats.get(&stat).map(|s| s.0).unwrap_or(0) }
    pub fn level(&self, stat: u8) -> u8 { self.stats.get(&stat).map(|s| s.1).unwrap_or(1) }
    /// xp over every skill the client knows (the snapshot rows' `xp_total`)
    pub fn xp_total(&self) -> u64 { self.stats.values().map(|s| s.0 as u64).sum() }
    /// xp in the combat skills: attack 0, defence 1, strength 2, hitpoints 3, ranged 4, prayer 5, magic 6 (`xp_combat`)
    pub fn xp_combat(&self) -> u64 { (0..=6u8).map(|k| self.xp(k) as u64).sum() }
    /// base (unboosted, undamaged) level from the stat's xp; 1 before the stat arrives
    pub fn base_level(&self, stat: u8) -> u8 { self.stats.get(&stat).map(|s| level_for_xp(s.0)).unwrap_or(1) }
    /// combat level as the engine computes it (Player.getCombatLevel, base levels)
    pub fn combat_level(&self) -> u8 {
        let b = |s: u8| self.base_level(s) as f64;
        let base = 0.25 * (b(1) + b(3) + (b(5) / 2.0).floor());
        let melee = 0.325 * (b(0) + b(2));
        let range = 0.325 * ((b(4) / 2.0).floor() + b(4));
        let magic = 0.325 * ((b(6) / 2.0).floor() + b(6));
        (base + melee.max(range).max(magic)).floor() as u8
    }
    pub fn free_slots(&self) -> usize { 28usize.saturating_sub(self.inv.used()) }
    pub fn has(&self, obj: u16) -> bool { self.inv.count(obj) > 0 }
    /// our hitpoints dropped in the last `secs` seconds
    pub fn hurt_recently(&self, secs: u64) -> bool { self.hurt_at.is_some_and(|t| t.elapsed().as_secs() < secs) }
    /// hitpoints now read `lvl` (UPDATE_STAT 3, before it's stored): a drop is a hit landing, and on a poison's due
    /// tick that poison's hit (Poison::on_drop)
    pub fn on_hp(&mut self, lvl: u8) {
        let Some(old) = self.stats.get(&3).map(|s| s.1) else { return };
        if lvl >= old { return; }
        self.hurt_at = Some(std::time::Instant::now());
        let frames = self.frames;
        if let Some(p) = self.poison.as_mut() { p.on_drop(frames, (old - lvl) as u32); }
    }
    /// the bank was seen and holds none of `obj` (what a Bank withdraw's FailKind::BankLacks learned; planners take their buy / earn path)
    pub fn bank_lacks(&self, obj: u16) -> bool { self.bank_seen && self.bank.count(obj) == 0 }
    /// %poison now as tracked (0: not poisoned, or run out)
    pub fn poison_sev(&self) -> u32 { self.poison.map_or(0, |p| p.sev_at(self.frames)) }
    /// poison damage still to come (World::poison, from the hits seen). Poison takes hp to 0 and kills (`applyDamage`
    /// clamps to 0, then `player_death`); regen is 1 hp per 100 ticks (health_regen), so a 10-hp bot dies of a fresh
    /// triffid poison (15) standing still, and anyone of a tribesman's (330)
    pub fn poison_left(&self) -> u32 { poison_due(self.poison_sev()) }
    /// seconds until the last poison hit is due (0: not poisoned)
    pub fn poison_secs_left(&self) -> u64 {
        let Some(p) = self.poison else { return 0 };
        let sev = p.sev_at(self.frames) as u64;
        if sev == 0 { return 0; }
        let into = self.frames.saturating_sub(p.at).saturating_sub(2) % POISON_HIT_TICKS;
        (sev * POISON_HIT_TICKS - into) * 6 / 10
    }
    /// poison still due, or hitpoints (stat 3's current level) at 6 or less
    pub fn in_danger(&self) -> bool { self.poison_left() > 0 || self.stats.get(&3).is_some_and(|s| s.1 <= 6 && s.1 > 0) }
    /// mining accepts a pickaxe in the inventory or wielded (pickaxe_checker.rs2)
    pub fn has_pickaxe(&self) -> bool { self.has(ids::BRONZE_PICKAXE) || self.worn.count(ids::BRONZE_PICKAXE) > 0 }
    pub fn dist(&self, x: i32, z: i32) -> i32 { self.pos().map(|(px, pz, _)| (px - x).abs().max((pz - z).abs())).unwrap_or(9999) }
    /// The npc type that most likely killed us: an event npc within 3 tiles (genie, mime, swarm...) first, else the nearest within 3.
    pub fn killer_npc(&self) -> Option<u16> {
        self.npcs.list.iter().filter(|n| self.dist(n.x, n.z) <= 3).min_by_key(|n| (!crate::events::is_event_npc(n.ntype), self.dist(n.x, n.z))).map(|n| n.ntype)
    }
    /// the trade requests heard in the last `within` that are newer than message `after` (none drains: see `trade_reqs`)
    pub fn trade_reqs_since(&self, after: Option<u64>, within: std::time::Duration) -> Vec<(u64, String)> {
        self.trade_reqs.iter().filter(|(s, _, t)| after.is_none_or(|a| *s > a) && t.elapsed() <= within).map(|(s, n, _)| (*s, n.clone())).collect()
    }
    pub fn msg_since(&self, seq: u64, needle: &str) -> bool { self.recent.iter().any(|(s, m)| *s > seq && m.contains(needle)) }

    /// Region the bot is in, from position (works after a restart, without remembered state).
    pub fn region(&self) -> Region {
        match self.pos() {
            None => Region::Unknown,
            Some((x, z, l)) => {
                if (2880..2944).contains(&x) && (4544..4608).contains(&z) && l == 0 { Region::Maze }
                else if (1984..2048).contains(&x) && (4736..4800).contains(&z) && l == 0 { Region::MimeStage }
                else if (2870..2960).contains(&x) && (4790..4880).contains(&z) { Region::Mine }
                else if (2820..2870).contains(&x) && (4810..4850).contains(&z) { Region::AirAltar }
                // body temple: arrival (2523,4838), altar (2524,4831), exit portal (2523,4825); level 0, so without this it reads as Surface
                else if (2500..2550).contains(&x) && (4810..4860).contains(&z) { Region::BodyAltar }
                // nature temple: arrival (2400,4835), altar (2399,4840) 3x3, exit portal (2400,4834) (runecraft.dbrow)
                else if (2370..2430).contains(&x) && (4810..4870).contains(&z) { Region::NatureAltar }
                // fire temple: arrival (2576,4848), altar (2584,4837) 3x3, exit portal (2574,4850); earth: arrival (2657,4830),
                // altar (2657,4840), portal (2655,4829); water: arrival (2725,4832), altar (2715,4835), portal (2727,4832)
                // (webwalk ruins/portal transports, locs.json). Level 0 like the others: without these they read as Surface
                else if (2560..2600).contains(&x) && (4820..4870).contains(&z) { Region::FireAltar }
                else if (2630..2680).contains(&x) && (4810..4860).contains(&z) { Region::EarthAltar }
                else if (2700..2750).contains(&x) && (4810..4860).contains(&z) { Region::WaterAltar }
                else if (3080..3140).contains(&x) && (9540..9600).contains(&z) { Region::Basement }
                else if l == 1 && (3195..3225).contains(&x) && (3200..3230).contains(&z) { Region::CastleUpstairs }
                else if (3050..3160).contains(&x) && (3050..3125).contains(&z) { Region::TutorialIsland }
                // upstairs anywhere else, or an unknown cellar: only a random-event teleport (or a boat) puts us here
                else if l > 0 || z >= 6400 { Region::Elsewhere }
                else { Region::Surface }
            }
        }
    }

    /// Component texts (those passing `keep`) in component-id order, joined with " ", `|` separators stripped:
    /// ~chatnpc wraps each line at 380 px into its own component, so a phrase can cross a component boundary.
    pub fn joined_text(&self, keep: impl Fn(u16) -> bool) -> String {
        let mut v: Vec<(&u16, &String)> = self.texts.iter().filter(|(c, _)| keep(**c)).collect();
        v.sort_by_key(|(c, _)| **c);
        v.iter().map(|(_, t)| t.replace('|', " ")).collect::<Vec<_>>().join(" ")
    }
    /// The current NPC chat's text: the open chat interface's components (its id up to +9), or every component when no
    /// chat id is known.
    pub fn chat_text(&self) -> String {
        match self.chat { Some(c) => self.joined_text(|k| k >= c && k < c.saturating_add(10)), None => self.all_text() }
    }
    /// Every component's text (journal, mesbox, chat), joined as in `chat_text`.
    pub fn all_text(&self) -> String { self.joined_text(|_| true) }
    /// `chat_text` contains `needle`, ignoring case and whitespace runs
    pub fn chat_has(&self, needle: &str) -> bool { text_has_norm(&self.chat_text(), needle) }
    /// `all_text` contains `needle`, ignoring case and whitespace runs
    pub fn text_has(&self, needle: &str) -> bool { text_has_norm(&self.all_text(), needle) }

    /// The open multiN chat (if any): (option components with their texts).
    pub fn choice_options(&self) -> Option<Vec<(u16, String)>> {
        let chat = self.chat?;
        let (_, coms) = ids::MULTI.iter().find(|(i, _)| *i == chat)?;
        Some(coms.iter().map(|c| (*c, self.texts.get(c).cloned().unwrap_or_default())).collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Region { Unknown, TutorialIsland, Surface, CastleUpstairs, Basement, Mine, AirAltar, BodyAltar, NatureAltar, FireAltar, EarthAltar, WaterAltar, /** random events */ Maze, MimeStage,
    /** off the map we work on: upstairs (not the Duke's floor) or an unknown cellar; recovery.rs gets us down */ Elsewhere }

/// the level an amount of xp gives (the standard table: level L needs ⌊Σ_{l<L} ⌊l + 300·2^(l/7)⌋ / 4⌋ xp)
pub fn level_for_xp(xp: u32) -> u8 {
    let mut pts = 0f64;
    for lvl in 1..99u32 {
        pts += (lvl as f64 + 300.0 * 2f64.powf(lvl as f64 / 7.0)).floor();
        if (pts / 4.0).floor() as u32 > xp { return lvl as u8; }
    }
    99
}
/// the xp level `level` starts at (level_for_xp's inverse: 20 → 4,470, 44 → 55,649, 54 → 150,872)
pub fn xp_for_level(level: u8) -> u32 {
    let mut pts = 0f64;
    for lvl in 1..level.max(1) as u32 { pts += (lvl as f64 + 300.0 * 2f64.powf(lvl as f64 / 7.0)).floor(); }
    (pts / 4.0).floor() as u32
}

#[cfg(test)]
mod level_tests {
    use super::*;
    #[test]
    fn xp_levels_and_combat() {
        assert_eq!(level_for_xp(0), 1);
        assert_eq!(level_for_xp(1154), 10); // a new account's hitpoints
        assert_eq!(level_for_xp(83), 2);
        assert_eq!((xp_for_level(1), xp_for_level(2), xp_for_level(20), xp_for_level(44), xp_for_level(54)), (0, 83, 4470, 55649, 150872));
        assert_eq!(level_for_xp(xp_for_level(44)), 44);
        assert_eq!(level_for_xp(82), 1);
        assert_eq!(level_for_xp(13_034_431), 99);
        let mut w = World::default();
        // a fresh account: 1s and hp 10 → combat 3
        w.stats.insert(3, (1154, 10));
        assert_eq!(w.combat_level(), 3);
        // att/str/def 30, hp 30 → 0.25·60 + 0.325·60 = 34.5 → 34
        for s in [0u8, 1, 2] { w.stats.insert(s, (13_363, 30)); }
        w.stats.insert(3, (13_363, 30));
        assert_eq!(w.combat_level(), 34);
        assert_eq!(w.base_level(3), 30);
    }
}

#[cfg(test)]
mod reload_tests {
    use super::World;
    #[test]
    fn world_survives_a_hot_reload() {
        // what this binary writes, it reads back
        let mut w = World::default();
        w.locs.insert((3249, 3192), vec![(10, 2146)]);
        w.traiborn_given = 17;
        let j = serde_json::to_value(&w).expect("a World serializes (the hot reload snapshot)");
        let back = serde_json::from_value::<World>(j.clone()).expect("and reads back");
        assert_eq!(back.traiborn_given, 17, "Traiborn's bones count survives a hot reload");
        // and a relog (fresh World): quest::carry
        crate::quest::carry::save("reload-test-bot", &w);
        let mut fresh = World::default();
        crate::quest::carry::restore("reload-test-bot", &mut fresh);
        assert_eq!(fresh.traiborn_given, 17, "and a relog");
        // what an older binary wrote (fields missing) still reads
        let mut old = j.as_object().unwrap().clone();
        old.retain(|k, _| k == "me" || k == "inv");
        serde_json::from_value::<World>(serde_json::Value::Object(old)).expect("an older snapshot without the newer fields reads");
    }
}

#[cfg(test)]
mod reveal_tests {
    use super::World;
    use rs_proto::prot;
    #[test]
    fn our_own_revealed_drop_is_not_counted_twice() {
        let mut w = World::default();
        w.pid = Some(7);
        let coord = (3u8 << 4) | 5; // tile (base + 3, base + 5)
        // OBJ_ADD: the beef only we see
        w.zone_obj(prot::server::OBJ_ADD, &[coord, 0x08, 0x54, 0, 1], (3000, 3300));
        // 60 s later the server reveals it to everyone; the packet names us as the owner
        w.zone_obj(prot::server::OBJ_REVEAL, &[coord, 0x08, 0x54, 0, 1, 0, 7], (3000, 3300));
        assert_eq!(w.objs.get(&(3003, 3305)).map(|v| v.len()), Some(1), "our own drop, once");
        // someone else's revealed drop does show
        w.zone_obj(prot::server::OBJ_REVEAL, &[coord, 0x08, 0x54, 0, 1, 0, 9], (3000, 3300));
        assert_eq!(w.objs.get(&(3003, 3305)).map(|v| v.len()), Some(2));
        // our take: one OBJ_DEL, and the tile keeps only the other player's
        w.zone_obj(prot::server::OBJ_DEL, &[coord, 0x08, 0x54], (3000, 3300));
        assert_eq!(w.objs.get(&(3003, 3305)).map(|v| v.len()), Some(1));
    }
}

#[cfg(test)]
mod poison_tests {
    use super::*;

    fn msg(w: &mut World, m: &str) { let mut b = m.as_bytes().to_vec(); b.push(10); w.on_frame(prot::server::MESSAGE_GAME, &b); }
    fn hp(w: &mut World, lvl: u8) { let xp = w.stats.get(&3).map_or(1154, |s| s.0); let mut b = vec![3]; b.extend_from_slice(&xp.to_be_bytes()); b.push(lvl); w.on_frame(prot::server::UPDATE_STAT, &b); }
    fn bot(cur: u8, base_xp: u32) -> World { let mut w = World::default(); w.inv.slots = vec![None; 28]; w.stats.insert(3, (base_xp, cur)); w.frames = 1000; w }
    #[test]
    fn xp_totals_split_combat_from_the_rest() {
        let mut w = World::default();
        for (k, x) in [(0u8, 100u32), (1, 10), (2, 20), (3, 1154), (4, 5), (5, 6), (6, 7), (8, 1000), (14, 500), (20, 3)] { w.stats.insert(k, (x, 1)); }
        assert_eq!(w.xp_combat(), 100 + 10 + 20 + 1154 + 5 + 6 + 7);
        assert_eq!(w.xp_total(), w.xp_combat() + 1000 + 500 + 3);
    }

    /// a poison of `sev` run tick by tick through on_frame (the server's frames: "You have been poisoned!" on tick 0,
    /// the timer's hits from tick 30 + `lag`, health_regen every 100 ticks from `regen0`): (tick, hp, poison_left) after each hit
    fn run(w: &mut World, sev: u32, lag: u64, regen0: u64, ticks: u64) -> Vec<(u64, u8, u32)> {
        let t0 = w.frames;
        msg(w, "You have been poisoned!");
        let (mut p, mut v) = (sev, vec![]);
        for t in 1..=ticks {
            w.frames = t0 + t;
            let mut cur = w.level(3) as i32;
            let base = w.base_level(3) as i32;
            let hit = p > 0 && t >= 30 + lag && (t - 30 - lag) % 30 == 0;
            if hit { cur -= poison_hit(p) as i32; p -= 1; }
            if t >= regen0 && (t - regen0) % 100 == 0 && cur < base { cur += 1; }
            let cur = cur.max(0) as u8;
            if cur != w.level(3) { hp(w, cur); }
            if hit { v.push((t, w.level(3), w.poison_left())); }
            else if base >= 90 && w.level(3) < 40 { hp(w, base as u8); } // the 99-hp runs eat between hits: no death
        }
        v
    }

    #[test]
    fn severity_10_reads_15_then_counts_down() {
        let mut w = bot(10, 1154);
        assert_eq!(w.poison_left(), 0);
        msg(&mut w, "You have been poisoned!");
        assert_eq!((w.poison_left(), w.poison_sev()), (15, 10), "prior: the triffid's");
        assert!(w.poison_secs_left() >= 175 && w.poison_secs_left() <= 180, "{}", w.poison_secs_left());
        w.frames += 30; hp(&mut w, 8);
        assert_eq!(w.poison.map(|p| p.hits), Some(1), "a 2 on the due tick is the poison's hit");
        assert_eq!(w.poison_left(), 13);
        // a combat hit off the cadence isn't
        w.frames += 10; hp(&mut w, 7);
        assert_eq!((w.poison.map(|p| p.hits), w.poison_left()), (Some(1), 13));
        // a hit we never see (regen on the same tick) still counts once its tick is past
        w.frames += 25;
        assert_eq!(w.poison_left(), 11);
        msg(&mut w, "You eat the fruit.");
        assert_eq!((w.poison, w.poison_left(), w.poison_secs_left()), (None, 0, 0), "cured");
        assert!(!w.in_danger() || w.level(3) <= 6);
    }

    #[test]
    fn severity_55_reads_from_its_first_hit_and_lasts_16_min() {
        // a 40-hp Steel and a tribesman (poison_severity=55): 11 on the first hit → %poison 55
        let mut w = bot(40, 37224); // base 40
        assert_eq!(w.base_level(3), 40);
        let hits = run(&mut w, 55, 1, 7, 30 + 1 + 30 * 2);
        let (_, hp1, left1) = hits[0];
        assert_eq!(hp1, 29);
        assert!(left1 >= 330 - 11 && left1 <= poison_due(59), "the first hit's 11 shows severity 55 (to 60, a regen hidden): {left1}");
        assert!(w.level(3) == 7 && (52..=57).contains(&w.poison_sev()), "{}", w.poison_sev());
        // still in peril at 200 s (the old 180 s curve had switched off at 180): ~216 due on 7 hp
        w.frames += 200 * 10 / 6 - (30 + 1 + 30 * 2);
        assert!(w.poison_left() > 200 && w.poison_secs_left() > 600, "{} due, {} s", w.poison_left(), w.poison_secs_left());
        assert!(crate::quest::survive::poison_peril(&w));
        assert!(crate::quest::auto::jungle::poisoned(&w), "junglepotion drinks for the whole poison");
    }

    #[test]
    fn tracked_exactly_whatever_the_lag_and_regen_phase() {
        for sev in [10u32, 20, 55] {
            for lag in [0, 1] {
                for regen0 in [3, 30 + lag, 60 + lag] { // regen landing on a hit tick too (a 2 reads as 1)
                    let mut w = bot(99, 13034431); // base 99: never dies, regen always applies
                    let hits = run(&mut w, sev, lag, regen0, 30 + lag + 30 * sev as u64 + 5);
                    for (i, (t, _, left)) in hits.iter().enumerate() {
                        let truth = poison_due(sev - 1 - i as u32);
                        assert!(*left >= truth, "sev {sev} lag {lag} regen {regen0}: hit {i} at {t}: read {left} < truth {truth}");
                        assert!(*left <= poison_due(sev - 1 - i as u32 + 6), "sev {sev} lag {lag} regen {regen0}: hit {i}: read {left} vs {truth}");
                    }
                    w.frames += 5 * POISON_HIT_TICKS; // the most a band read high runs over
                    assert_eq!(w.poison_left(), 0, "sev {sev} lag {lag} regen {regen0}: run out");
                }
            }
        }
    }

    #[test]
    fn a_fresh_stronger_poison_mid_poison_is_caught_by_its_hits() {
        // triffid's 10, then two hits in a tribesman re-poisons (no message: %poison = max(%poison, 55))
        let mut w = bot(40, 37224);
        msg(&mut w, "You have been poisoned!");
        w.frames += 30; hp(&mut w, 38);
        w.frames += 30; hp(&mut w, 36);
        assert_eq!(w.poison_left(), 11);
        w.frames += 30; hp(&mut w, 25); // 11: %poison was 55
        assert_eq!(w.poison_sev(), 59, "read as the top of the band (a regen could hide one)");
        assert!(w.poison_left() >= 330 - 11);
    }

    /// the gatherer's case end to end: 10 hp, two shrimps, a triffid's poison, eating whenever survive::poison_cure
    /// says (events::interrupt does): it lives, whatever the regen phase. With no food it dies.
    #[test]
    fn ten_hp_gatherer_with_two_shrimps_survives_a_triffid_poison() {
        for food in [2usize, 0] {
            for regen0 in [1u64, 50, 99, 1000] { // 1000: no regen at all inside the 300 ticks
                let mut w = bot(10, 1154);
                for i in 0..food { w.inv.slots[i] = Some((315, 1)); }
                let t0 = w.frames;
                msg(&mut w, "You have been poisoned!");
                let (mut p, mut min, mut eaten) = (10u32, 10i32, 0);
                for t in 1..=330 {
                    w.frames = t0 + t;
                    let mut cur = w.level(3) as i32;
                    if p > 0 && t >= 30 && t % 30 == 0 { cur -= poison_hit(p) as i32; p -= 1; }
                    if t >= regen0 && (t - regen0) % 100 == 0 && cur < 10 { cur += 1; }
                    let cur = cur.max(0) as u8;
                    if cur != w.level(3) { hp(&mut w, cur); }
                    min = min.min(cur as i32);
                    if cur == 0 { break; }
                    if let Some(o) = crate::quest::survive::poison_cure(&w) {
                        let slot = w.inv.first_slot(o).unwrap();
                        w.inv.slots[slot] = None; eaten += 1;
                        let heal = crate::quest::survive::FOOD.iter().find(|(f, _)| *f == o).unwrap().1;
                        let n = (w.level(3) + heal).min(10); hp(&mut w, n);
                    }
                }
                if food == 2 { assert!(min > 0, "regen {regen0}: died (ate {eaten})"); assert_eq!(eaten, 2); }
                else if regen0 == 1000 { assert_eq!(min, 0, "no food, no regen: 15 damage on 10 hp kills"); }
            }
        }
    }
}

/// case-insensitive containment with whitespace runs collapsed on both sides
pub fn text_has_norm(hay: &str, needle: &str) -> bool {
    let n = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    n(hay).contains(&n(needle))
}

#[cfg(test)]
mod chat_text_tests {
    use super::*;
    fn w() -> World { World::default() }
    #[test]
    fn phrase_across_wrap_matches() {
        let mut w = w();
        w.texts.insert(4884, "Please don't distract me now, I'm contemplating the".into());
        w.texts.insert(4885, "sublime.|Go away".into());
        w.texts.insert(4900, "unrelated".into());
        assert!(w.chat_has("contemplating the  SUBLIME"));
        assert!(w.text_has("distract me now, i'm contemplating the sublime."));
        assert!(!w.chat_has("sublime unrelated"));
        assert!(!w.chat_has("contemplating sublime"));
    }
}
