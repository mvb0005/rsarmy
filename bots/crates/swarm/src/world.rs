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
    /// the bank has been opened this session (so `bank` holds real counts)
    pub bank_seen: bool,
    /// IF_SETOBJECT: component → obj shown in it (strange box shapes)
    pub if_objects: std::collections::HashMap<u16, u16>,
    pub tutorial: bool,
    /// last "You have been poisoned!"
    #[serde(skip)]
    pub poisoned_at: Option<std::time::Instant>,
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
    /// Demon Slayer: bones handed to Traiborn this session ("You give Traiborn a set of bones.", one each; reset by
    /// "Traiborn hands you a key"). His count lives in a varp we don't see, and this build's journal has the
    /// "needs N more" line commented out, so quest::demon counts the messages (a relog starts from 0: the full 25)
    pub traiborn_given: u32,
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
}

/// severity-10 poison's hits in order (poison.rs2 [timer,poison]: `(%poison + 4) / 5`, then `%poison - 1`)
pub const POISON_HITS: [u32; 10] = [2, 2, 2, 2, 2, 1, 1, 1, 1, 1];
/// one poison hit every 30 ticks (settimer(poison, 30))
pub const POISON_HIT_SECS: u64 = 18;
/// the poison damage still due `secs` after the poisoning (the first hit lands at 18 s)
pub fn poison_left_after(secs: u64) -> u32 { POISON_HITS.iter().skip((secs / POISON_HIT_SECS) as usize).sum() }

impl World {
    pub fn on_frame(&mut self, opcode: u8, body: &[u8]) {
        let b = || Buf::from(body.to_vec());
        match opcode {
            prot::server::PLAYER_INFO => { self.frames += 1; self.me.on_player_info(body); }
            prot::server::NPC_INFO => {
                self.npcs.on_npc_info(body, self.me.pos.map(|(x, z, _)| (x, z)));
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
            }
            prot::server::UPDATE_INV_PARTIAL => {
                self.inv.apply_partial(body, ids::COM_INVENTORY);
                self.inv_alias_partial(body);
            }
            prot::server::MESSAGE_GAME => {
                let m = b().gjstr();
                self.msg_seq += 1;
                self.recent.push_back((self.msg_seq, m.clone()));
                if self.recent.len() > 64 { self.recent.pop_front(); }
                if m == "You give Traiborn a set of bones." { self.traiborn_given += 1; }
                if m.starts_with("Traiborn hands you a key") { self.traiborn_given = 0; }
                if m == "You replace the railing with no problems." || m == "You have already fixed this railing." { self.mcannon_rails += 1; }
                if m == "After some tinkering you manage to fix it." || m == "You've already fixed this part of the cannon." { self.mcannon_parts += 1; }
                if m.contains("You have been poisoned") { self.poisoned_at = Some(std::time::Instant::now()); }
                // cured: antipoison, or the strange fruit (strange_fruit.rs2: %poison = min(%poison, -1)). poison.rs2 prints
                // nothing when a poison runs out, so otherwise poisoned_at stays until poison_left() reads 0
                if m.contains("poison has worn off") || m.contains("dead") || m.contains("You drink some of your antipoison") || m.contains("You eat the fruit") { self.poisoned_at = None; }
                self.messages.push(m);
            }
            prot::server::TUT_OPEN => { self.tutorial = true; }
            prot::server::UPDATE_PID => { self.pid = Some(b().g2()); }
            prot::server::UPDATE_STAT => { let mut b = b(); let stat = b.g1(); let xp = b.g4() as u32; let lvl = b.g1(); if stat == 3 && self.stats.get(&3).is_some_and(|s| lvl < s.1) { self.hurt_at = Some(std::time::Instant::now()); } self.stats.insert(stat, (xp, lvl)); }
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
    /// poisoned in the last 3 min, or hitpoints (stat 3's current level) at 6 or less
    pub fn hurt_recently(&self, secs: u64) -> bool { self.hurt_at.is_some_and(|t| t.elapsed().as_secs() < secs) }
    /// poison damage still to come, assuming the triffid's severity 10 (antimacro.npc), from the time since "You have
    /// been poisoned!" (poison.rs2: a hit every 30 ticks from 30 ticks on, (sev+4)/5 each, sev-1 per hit: 2,2,2,2,2,1,1,1,1,1
    /// = 15 over 180 s). Poison takes hp to 0 and kills (`applyDamage` clamps to 0, then `player_death`); regen is 1 hp a
    /// minute (health_regen, 100 ticks), so a 10-hp bot dies of a fresh poison standing still. A stronger poison
    /// (Karamja's tribesmen, severity 55) reads as this one: an underestimate.
    pub fn poison_left(&self) -> u32 { self.poisoned_at.map_or(0, |t| poison_left_after(t.elapsed().as_secs())) }
    /// seconds until the last poison hit is due (0: not poisoned)
    pub fn poison_secs_left(&self) -> u64 { self.poisoned_at.map_or(0, |t| (POISON_HITS.len() as u64 * POISON_HIT_SECS).saturating_sub(t.elapsed().as_secs())) }
    pub fn in_danger(&self) -> bool { self.poisoned_at.is_some_and(|t| t.elapsed().as_secs() < 180) || self.stats.get(&3).is_some_and(|s| s.1 <= 6 && s.1 > 0) }
    /// mining accepts a pickaxe in the inventory or wielded (pickaxe_checker.rs2)
    pub fn has_pickaxe(&self) -> bool { self.has(ids::BRONZE_PICKAXE) || self.worn.count(ids::BRONZE_PICKAXE) > 0 }
    pub fn dist(&self, x: i32, z: i32) -> i32 { self.pos().map(|(px, pz, _)| (px - x).abs().max((pz - z).abs())).unwrap_or(9999) }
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
                else if (3080..3140).contains(&x) && (9540..9600).contains(&z) { Region::Basement }
                else if l == 1 && (3195..3225).contains(&x) && (3200..3230).contains(&z) { Region::CastleUpstairs }
                else if (3050..3160).contains(&x) && (3050..3125).contains(&z) { Region::TutorialIsland }
                // upstairs anywhere else, or an unknown cellar: only a random-event teleport (or a boat) puts us here
                else if l > 0 || z >= 6400 { Region::Elsewhere }
                else { Region::Surface }
            }
        }
    }

    /// The open multiN chat (if any): (option components with their texts).
    pub fn choice_options(&self) -> Option<Vec<(u16, String)>> {
        let chat = self.chat?;
        let (_, coms) = ids::MULTI.iter().find(|(i, _)| *i == chat)?;
        Some(coms.iter().map(|c| (*c, self.texts.get(c).cloned().unwrap_or_default())).collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Region { Unknown, TutorialIsland, Surface, CastleUpstairs, Basement, Mine, AirAltar, BodyAltar, /** random events */ Maze, MimeStage,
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

#[cfg(test)]
mod level_tests {
    use super::*;
    #[test]
    fn xp_levels_and_combat() {
        assert_eq!(level_for_xp(0), 1);
        assert_eq!(level_for_xp(1154), 10); // a new account's hitpoints
        assert_eq!(level_for_xp(83), 2);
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
