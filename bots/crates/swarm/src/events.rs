//! Random events ("macro events", content/scripts/macro events/), handled the way a player would.
//! Every bot gets them: the engine rolls an event every 5 min (4%, or 8% when standing still: the crafter).
//! - Mysterious Old Man / Genie / Drunken Dwarf follow you and call your name; ignore them 3 times and the Old Man
//!   teleports you somewhere random (Yanille, Ardougne, …) and the Dwarf attacks. → talk to the one calling *our* name.
//! - Old Man variants teleport you straight into the Maze (reach the shrine: precomputed one-way-door routes,
//!   tools/gen-maze.mts) or the Mime stage (copy the mime's emote 4 times via the macro_mime_emotes chat).
//! - Rock Golem ("flee human!") spawns next to a miner and attacks; Swarm attacks anyone. → leave via the mine portal.
use crate::exec::{Action, Cond};
use crate::world::{Region, World};
use std::time::{Duration, Instant};

pub const NPC_OLD_MAN: u16 = 410;
pub const NPC_GENIE: u16 = 409;
pub const NPC_DWARF: u16 = 956;
pub const NPC_SWARM: u16 = 411;
pub const NPC_GOLEMS: [u16; 6] = [413, 414, 415, 416, 417, 418];
pub const NPC_MIME: u16 = 1056;
pub const IF_MIME_EMOTES: u16 = 6543;
/// mime npc anims in content order (macro_event_mime.rs2 %npc_int 0..7) → button macro_mime_emotes:com_(2+i)
pub const MIME_ANIMS: [u16; 8] = [860, 857, 861, 866, 1130, 1129, 1128, 1131];
pub const COM_MIME_FIRST: u16 = 6546;
pub const LOC_MAZE_SHRINE: (u16, i32, i32) = (3634, 2911, 4575);
pub const MAZE_STARTS: [(i32, i32); 4] = [(2891, 4597), (2933, 4597), (2933, 4555), (2891, 4555)];

#[derive(Default)]
pub struct EventCtl {
    /// npc index we're answering, and when we last started talking to one
    talked: Vec<(u16, Instant)>,
    in_maze: bool,
    mime_emote: Option<usize>,
    mime_anim_n: u32,
    mime_last_click: Option<Instant>,
    pub log: Vec<String>,
}

impl EventCtl {
    /// Called every think tick. Returns a plan that must pre-empt whatever the bot is doing.
    pub fn interrupt(&mut self, name: &str, w: &mut World, trading: bool, busy: bool) -> Option<Vec<Action>> {
        let region = w.region();
        let me = name.to_lowercase();
        let said: Vec<(u16, u16, String)> = w.npc_said.drain(..).collect();
        self.talked.retain(|(_, t)| t.elapsed() < Duration::from_secs(30));
        if region != Region::Maze { self.in_maze = false; }
        if trading { return None; }

        // someone is calling our name
        for (nid, ntype, text) in &said {
            if ![NPC_OLD_MAN, NPC_GENIE, NPC_DWARF].contains(ntype) || !text.to_lowercase().contains(&me) { continue; }
            if self.talked.iter().any(|(n, _)| n == nid) { continue; }
            self.talked.push((*nid, Instant::now()));
            self.log.push(format!("random event: npc {ntype} says \"{text}\"; talking to it"));
            return Some(vec![
                Action::OpNpcId { op: 1, nid: *nid, until: Cond::ChatOpen, timeout: 15 },
                Action::Dialog { choices: vec![], until: Cond::All(vec![]), timeout: 20 },
            ]);
        }
        // hostile event npc right next to us in the mine: walk out through the portal (golems die with the event)
        if region == Region::Mine {
            let golem_said = said.iter().any(|(_, t, x)| NPC_GOLEMS.contains(t) && x.contains("flee"));
            let close = w.npcs.list.iter().any(|n| (NPC_GOLEMS.contains(&n.ntype) || n.ntype == NPC_SWARM) && w.dist(n.x, n.z) <= 2);
            if golem_said && close {
                self.log.push("random event: rock golem; fleeing through the portal".into());
                let p = crate::army::nearest_portal(w);
                return Some(vec![Action::OpLoc { op: 1, id: p.0, x: p.1, z: p.2, until: Cond::NotRegion(Region::Mine), timeout: 40, resend: 4 }]);
            }
        }
        // the maze: solve it (pre-empt the action that was running when we were teleported)
        if region == Region::Maze && (!self.in_maze || !busy) {
            self.in_maze = true;
            let pos = w.pos().map(|(x, z, _)| (x, z)).unwrap_or((0, 0));
            let n = (0..4).min_by_key(|i| (MAZE_STARTS[*i].0 - pos.0).abs() + (MAZE_STARTS[*i].1 - pos.1).abs()).unwrap();
            self.log.push(format!("random event: maze (start {n}); solving"));
            return Some(vec![
                Action::Dialog { choices: vec![], until: Cond::All(vec![]), timeout: 10 }, // the Old Man's instructions
                Action::Route(format!("maze_{n}")),
                Action::OpLoc { op: 1, id: LOC_MAZE_SHRINE.0, x: LOC_MAZE_SHRINE.1, z: LOC_MAZE_SHRINE.2, until: Cond::NotRegion(Region::Maze), timeout: 30, resend: 5 },
            ]);
        }
        None
    }

    /// Mime stage: watch the mime, then click the same emote when the emote chat opens. Returns true while on stage
    /// (the caller then skips its own planning).
    pub fn mime_tick(&mut self, w: &World, out: &mut crate::net::Out) -> bool {
        if w.region() != Region::MimeStage { self.mime_emote = None; return false; }
        if let Some(m) = w.npcs.list.iter().find(|n| n.ntype == NPC_MIME) {
            if m.anim_n != self.mime_anim_n {
                self.mime_anim_n = m.anim_n;
                if let Some(i) = MIME_ANIMS.iter().position(|a| *a == m.anim) { self.mime_emote = Some(i); }
            }
        }
        if w.chat == Some(IF_MIME_EMOTES) {
            if let Some(i) = self.mime_emote {
                if self.mime_last_click.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                    out.if_button(COM_MIME_FIRST + i as u16);
                    self.log.push(format!("random event: mime did emote {i}; copying"));
                    self.mime_last_click = Some(Instant::now());
                    self.mime_emote = None;
                }
            }
        } else if w.chat.is_some() && self.mime_last_click.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            out.resume(); // the Old Man's "copy the mime's performance" box
            self.mime_last_click = Some(Instant::now());
        }
        true
    }
}
