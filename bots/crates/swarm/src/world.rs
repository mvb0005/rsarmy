//! Everything one bot knows, updated from server frames. Cheap to keep for thousands of bots.
use std::collections::HashMap;

use rs_proto::{inv::Inv, local::LocalPlayer, npc::Npcs, prot, Buf};

use crate::ids;

#[derive(Default)]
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
    /// messages since the last drain, and a monotonic counter for "message since step start" checks
    pub messages: Vec<String>,
    pub msg_seq: u64,
    pub recent: std::collections::VecDeque<(u64, String)>,
    pub logged_out: bool,
    /// overhead npc text since the last drain: (nid, npc type, text)
    pub npc_said: Vec<(u16, u16, String)>,
}

impl World {
    pub fn on_frame(&mut self, opcode: u8, body: &[u8]) {
        let b = || Buf::from(body.to_vec());
        match opcode {
            prot::server::PLAYER_INFO => { self.me.on_player_info(body); }
            prot::server::NPC_INFO => {
                self.npcs.on_npc_info(body, self.me.pos.map(|(x, z, _)| (x, z)));
                let said: Vec<(u16, u16, String)> = self.npcs.says.iter().filter_map(|(nid, t)| self.npcs.list.iter().find(|n| n.nid == *nid).map(|n| (*nid, n.ntype, t.clone()))).collect();
                self.npc_said.extend(said);
                if self.npc_said.len() > 64 { let k = self.npc_said.len() - 64; self.npc_said.drain(..k); }
            }
            prot::server::REBUILD_NORMAL => { let mut b = b(); let (zx, zz) = (b.g2(), b.g2()); self.me.on_rebuild(zx, zz); }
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
                self.messages.push(m);
            }
            prot::server::TUT_OPEN => { self.tutorial = true; }
            prot::server::UPDATE_PID => { self.pid = Some(b().g2()); }
            prot::server::UPDATE_STAT => { let mut b = b(); let stat = b.g1(); let xp = b.g4() as u32; let lvl = b.g1(); self.stats.insert(stat, (xp, lvl)); }
            prot::server::UPDATE_RUNENERGY => { self.run_energy = b().g1(); }
            prot::server::IF_SETTEXT => { let mut b = b(); let com = b.g2(); let t = b.gjstr(); self.texts.insert(com, t); }
            prot::server::IF_SETOBJECT => { let mut b = b(); let com = b.g2(); let obj = b.g2(); self.if_objects.insert(com, obj); }
            prot::server::IF_OPENCHAT => { self.chat = Some(b().g2()); }
            prot::server::IF_OPENMAIN => { self.main_if = Some(b().g2()); self.side_if = None; }
            prot::server::IF_OPENMAIN_SIDE => { let mut b = b(); self.main_if = Some(b.g2()); self.side_if = Some(b.g2()); if self.main_if == Some(ids::IF_BANK) { self.bank_seen = true; } }
            prot::server::IF_CLOSE => { self.chat = None; self.main_if = None; self.side_if = None; }
            prot::server::LOGOUT => { self.logged_out = true; }
            _ => {}
        }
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
    pub fn free_slots(&self) -> usize { 28usize.saturating_sub(self.inv.used()) }
    pub fn has(&self, obj: u16) -> bool { self.inv.count(obj) > 0 }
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
                else if (3080..3140).contains(&x) && (9540..9600).contains(&z) { Region::Basement }
                else if l == 1 && (3195..3225).contains(&x) && (3200..3230).contains(&z) { Region::CastleUpstairs }
                else if (3050..3160).contains(&x) && (3050..3125).contains(&z) { Region::TutorialIsland }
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
pub enum Region { Unknown, TutorialIsland, Surface, CastleUpstairs, Basement, Mine, AirAltar, /** random events */ Maze, MimeStage }
