//! PLAYER_INFO beyond our own movement: walks the whole packet (server: network/rsbuf/info.ts, PlayerInfoEncoder) so the
//! mask blocks can be read, keeps each visible player's name (the tail of its APPEARANCE block), and returns the CHAT
//! blocks. Every other block is skipped by its exact size. Block order and sizes follow writeBlocks / messages.ts.
use std::collections::HashMap;

use crate::buf::BitReader;
use crate::chat;

const APPEARANCE: u32 = 0x1;
const ANIM: u32 = 0x2;
const FACE_ENTITY: u32 = 0x4;
const SAY: u32 = 0x8;
const DAMAGE: u32 = 0x10;
const FACE_COORD: u32 = 0x20;
const CHAT: u32 = 0x40;
const BIG: u32 = 0x80;
const SPOT_ANIM: u32 = 0x100;
const EXACT_MOVE: u32 = 0x200;
const DAMAGE2: u32 = 0x400;

/// one overhead chat line (PlayerInfoChat: colour, effect, rights, packed text)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat { pub pid: u16, pub name: Option<String>, pub colour: u8, pub effect: u8, pub rights: u8, pub text: String }

/// the other players we can see: pid → normalised name (base37 form), from their appearance blocks
#[derive(Default, Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Others {
    pub names: HashMap<u16, String>,
    /// the pids in view, in the order the server's build area lists them (the packet gives a count, not the pids; the
    /// real client keeps the same list: appended on add, compacted on remove, cut to the count when it shrinks)
    pub order: Vec<u16>,
    /// packets skipped because the list was behind the count (a desync that only a view-emptying packet heals)
    pub desynced: u32,
    /// the anims in the last packet decoded: (pid, seq id). A crafter's bind anim lands in the tick of his craft, so a
    /// giver counts the craft's p_delay in its own frames (no wall clock shared across sessions)
    #[serde(skip)]
    pub anims: Vec<(u16, u16)>,
    /// our own anim in the last packet decoded (the local player's block): a melee swing plays it in the swing's tick
    #[serde(skip)]
    pub my_anim: Option<u16>,
    /// each player's worn objs by wear slot (0..12, 0 = nothing or body kit), from the APPEARANCE block: what a client
    /// draws (a Castle Wars team cloak, a carried standard). Kept like the names: the block comes only on a change.
    #[serde(skip)]
    pub worn: HashMap<u16, [u16; 12]>,
    /// combat level from the APPEARANCE block
    #[serde(skip)]
    pub combat: HashMap<u16, u8>,
    /// the npc a transmogrified player is drawn as (APPEARANCE 0xFFFF + npc id; a Castle Wars god's portal), else absent
    #[serde(skip)]
    pub npc: HashMap<u16, u16>,
}

/// worn obj ids by slot from an APPEARANCE block body (server: Player.generateAppearance): gender, headicons, then per
/// slot 0 (empty), or a u16: 0x200 + obj id, or an idk; a transmogrified player sends 0xFFFF + npc id and stops
/// the npc id of a transmogrified player's APPEARANCE block (0xFFFF then the npc id, in the first worn slot)
pub fn appearance_npc(a: &[u8]) -> Option<u16> {
    let mut p = 2;
    for _ in 0..12 {
        let &hi = a.get(p)?;
        if hi == 0 { p += 1; continue; }
        let v = ((hi as u16) << 8) | *a.get(p + 1)? as u16;
        if v == 0xFFFF { return Some(((*a.get(p + 2)? as u16) << 8) | *a.get(p + 3)? as u16); }
        p += 2;
    }
    None
}

pub fn appearance_worn(a: &[u8]) -> [u16; 12] {
    let mut out = [0u16; 12];
    let mut p = 2;
    for slot in 0..12 {
        let Some(&hi) = a.get(p) else { break };
        if hi == 0 { p += 1; continue; }
        let Some(&lo) = a.get(p + 1) else { break };
        let v = ((hi as u16) << 8) | lo as u16;
        p += 2;
        if v == 0xFFFF { break; }
        if v >= 0x200 { out[slot] = v - 0x200; }
    }
    out
}

impl Others {
    /// Decode one PLAYER_INFO body; returns the chat lines in it. A malformed or truncated body yields what was read.
    pub fn on_player_info(&mut self, body: &[u8]) -> Vec<Chat> {
        let mut r = BitReader::new(body, 0);
        let total_bits = body.len() * 8;
        let mut flagged: Vec<u16> = Vec::new(); // pids with a block, in the order the blocks follow; 0 = us (our pid is not needed)
        let mut removed: Vec<u16> = Vec::new();
        self.anims.clear();
        self.my_anim = None;

        // local player
        if r.g_bits(1) == 1 {
            let ext = match r.g_bits(2) {
                0 => true,
                1 => { r.g_bits(3); r.g_bits(1) == 1 }
                2 => { r.g_bits(3); r.g_bits(3); r.g_bits(1) == 1 }
                _ => { r.g_bits(2); r.g_bits(7); r.g_bits(7); r.g_bits(1); r.g_bits(1) == 1 }
            };
            if ext { flagged.push(0); }
        }
        // players already in view, in our build area's order: the packet doesn't name them, so we track the list
        let count = r.g_bits(8) as usize;
        // the encoder walks build.players in insertion order; mirror it with our own ordered list
        let order = self.order.clone();
        // a count above our list: we missed its history (a hot-reloaded session, or a lost packet). The bit stream can't
        // be walked without the pids, so skip this packet; the next one that empties the view (count 0) resyncs us
        if count > order.len() { self.desynced += 1; return Vec::new(); } // the list stays as it was (never wiped by a skip)
        let mut keep: Vec<u16> = Vec::with_capacity(order.len() + 8);
        for i in 0..count {
            let Some(&pid) = order.get(i) else { break };
            if r.bit_pos >= total_bits { break; }
            if r.g_bits(1) == 0 { keep.push(pid); continue; }
            match r.g_bits(2) {
                0 => { flagged.push(pid); keep.push(pid); }
                1 => { r.g_bits(3); if r.g_bits(1) == 1 { flagged.push(pid); } keep.push(pid); }
                2 => { r.g_bits(3); r.g_bits(3); if r.g_bits(1) == 1 { flagged.push(pid); } keep.push(pid); }
                _ => removed.push(pid),
            }
        }
        // new players
        while r.bit_pos + 11 <= total_bits {
            let pid = r.g_bits(11) as u16;
            if pid == 2047 { break; }
            r.g_bits(5); r.g_bits(5); r.g_bits(1); r.g_bits(1);
            flagged.push(pid);
            keep.push(pid);
        }
        removed.extend(order.iter().skip(count).copied()); // count below our list: the tail left view
        self.order = keep;
        // names are NOT dropped on removal: the server sends an appearance block only when this viewer lacks that version
        // (build.ts hasAppearance / saveAppearance, cleared only at login), so a player who leaves view and returns comes
        // back without one. The real client keeps its appearance cache per pid the same way.
        let _ = removed;

        // blocks
        let mut chats = Vec::new();
        let mut p = r.byte_pos();
        for pid in flagged {
            let Some(&m0) = body.get(p) else { break };
            p += 1;
            let mut masks = m0 as u32;
            if masks & BIG != 0 { let Some(&m1) = body.get(p) else { break }; p += 1; masks |= (m1 as u32) << 8; }
            let need = |p: usize, n: usize| p + n <= body.len();
            if masks & APPEARANCE != 0 {
                let Some(&n) = body.get(p) else { break };
                let n = n as usize;
                if !need(p + 1, n) { break; }
                let a = &body[p + 1..p + 1 + n];
                if n >= 11 {
                    let name = u64::from_be_bytes(a[n - 11..n - 3].try_into().unwrap());
                    if let Some(nm) = chat::from_base37(name) { self.names.insert(pid, nm); }
                    self.combat.insert(pid, a[n - 3]);
                }
                self.worn.insert(pid, appearance_worn(a));
                match appearance_npc(a) { Some(n) => { self.npc.insert(pid, n); } None => { self.npc.remove(&pid); } }
                p += 1 + n;
            }
            let mut skip = 0;
            if masks & ANIM != 0 {
                if need(p, 3) {
                    let a = u16::from_be_bytes([body[p], body[p + 1]]);
                    if pid != 0 { self.anims.push((pid, a)); } else { self.my_anim = Some(a); }
                }
                skip += 3;
            }
            if masks & FACE_ENTITY != 0 { skip += 2; }
            if !need(p, skip) { break; }
            p += skip;
            if masks & SAY != 0 {
                while body.get(p).is_some_and(|&b| b != 10) { p += 1; }
                p += 1;
            }
            let mut skip = 0;
            if masks & DAMAGE != 0 { skip += 4; }
            if masks & FACE_COORD != 0 { skip += 4; }
            if !need(p, skip) { break; }
            p += skip;
            if masks & CHAT != 0 {
                if !need(p, 4) { break; }
                let (colour, effect, rights, n) = (body[p], body[p + 1], body[p + 2], body[p + 3] as usize);
                if !need(p + 4, n) { break; }
                let text = chat::unpack(&body[p + 4..p + 4 + n]);
                p += 4 + n;
                chats.push(Chat { pid, name: self.names.get(&pid).cloned(), colour, effect, rights, text });
            }
            let mut skip = 0;
            if masks & SPOT_ANIM != 0 { skip += 6; }
            if masks & EXACT_MOVE != 0 { skip += 9; }
            if masks & DAMAGE2 != 0 { skip += 4; }
            if !need(p, skip) { break; }
            p += skip;
        }
        chats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
    struct Bits(Vec<u8>, usize);
    impl Bits {
        fn new() -> Self { Bits(vec![], 0) }
        fn put(&mut self, n: u32, v: u32) { for i in (0..n).rev() { if self.1 % 8 == 0 { self.0.push(0); } if (v >> i) & 1 == 1 { *self.0.last_mut().unwrap() |= 0x80 >> (self.1 % 8); } self.1 += 1; } }
    }

    // block bytes straight from the engine's messages.ts encoders (tsx, 2026-11-22)
    const APP: &str = "0d00ff0000001d09406e70030000"; // PlayerInfoAppearance: len 13 + 13 bytes ending name37 "akvoninv", level, skill
    const FACE: &str = "19011902"; // PlayerInfoFaceCoord(6401, 6402)
    const CHAT_HAL: &str = "0000000d61bb40d494d0063b0d449d5190"; // PlayerInfoChat('hello from hal forger', 0, 0, 0)
    const SPOT: &str = "006400050003"; // PlayerInfoSpotanim(100, 5, 3)

    #[test]
    fn new_player_then_chat() {
        let mut o = Others::default();
        // packet 1: we idle, none in view, pid 5 added (masks APPEARANCE | FACE_COORD | CHAT = 0x61), terminator
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 0);
        b.put(11, 5); b.put(5, 1); b.put(5, 2); b.put(1, 0); b.put(1, 1);
        b.put(11, 2047);
        let mut body = b.0;
        body.push(0x61);
        body.extend(hex(APP)); body.extend(hex(FACE)); body.extend(hex(CHAT_HAL));
        let c = o.on_player_info(&body);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].pid, c[0].name.as_deref(), c[0].text.as_str()), (5, Some("akvoninv"), "Hello from hal forger "));
        assert_eq!(o.order, vec![5]);

        // packet 2: we walk with no block, pid 5 extends (CHAT | SPOT_ANIM: a BIG mask, low byte 0x40|0x80), pid 9 added
        let mut b = Bits::new();
        b.put(1, 1); b.put(2, 1); b.put(3, 4); b.put(1, 0);
        b.put(8, 1); b.put(1, 1); b.put(2, 0);
        b.put(11, 9); b.put(5, 0); b.put(5, 0); b.put(1, 0); b.put(1, 1);
        b.put(11, 2047);
        let mut body = b.0;
        body.extend([0x40 | 0x80, 0x01]); // pid 5: masks 0x140
        body.extend(hex(CHAT_HAL)); body.extend(hex(SPOT));
        body.push(0x20); body.extend(hex(FACE)); // pid 9: FACE_COORD only
        let c = o.on_player_info(&body);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].pid, 5);
        assert_eq!(o.order, vec![5, 9]);

        // packet 3: pid 5 leaves (remove), pid 9 idles
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 2); b.put(1, 1); b.put(2, 3); b.put(1, 0);
        let c = o.on_player_info(&b.0);
        assert!(c.is_empty());
        assert_eq!(o.order, vec![9]);
        assert!(o.names.contains_key(&5), "a name outlives the view: the server doesn't resend the appearance on a return");
    }

    #[test]
    fn anim_of_a_player_in_view() {
        let mut o = Others::default();
        // pid 7 added with APPEARANCE | ANIM (0x03): PlayerInfoAnim(791, 0) = p2 anim, p1 delay
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 0);
        b.put(11, 7); b.put(5, 1); b.put(5, 1); b.put(1, 0); b.put(1, 1);
        b.put(11, 2047);
        let mut body = b.0;
        body.push(0x03); body.extend(hex(APP)); body.extend([0x03, 0x17, 0x00]);
        o.on_player_info(&body);
        assert_eq!(o.anims, vec![(7, 791)]);
        // next packet: pid 7 idles, no block: the list empties
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 1); b.put(1, 0);
        o.on_player_info(&b.0);
        assert!(o.anims.is_empty());
    }

    #[test]
    fn snapshot_restore_then_next_packet_decodes() {
        let mut o = Others::default();
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 0);
        b.put(11, 5); b.put(5, 1); b.put(5, 2); b.put(1, 0); b.put(1, 1);
        b.put(11, 2047);
        let mut body = b.0;
        body.push(0x61);
        body.extend(hex(APP)); body.extend(hex(FACE)); body.extend(hex(CHAT_HAL));
        o.on_player_info(&body);
        // the hot reload: through JSON (as World does), then pid 5 says something with no appearance block
        let mut o: Others = serde_json::from_value(serde_json::to_value(&o).unwrap()).unwrap();
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 1); b.put(1, 1); b.put(2, 0); b.put(11, 2047);
        let mut body = b.0;
        body.push(0x40);
        body.extend(hex(CHAT_HAL));
        let c = o.on_player_info(&body);
        assert_eq!((c.len(), c[0].name.as_deref()), (1, Some("akvoninv")));
        // a skipped (desynced) packet keeps the list
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 3); b.put(3, 0);
        assert!(o.on_player_info(&b.0).is_empty());
        assert_eq!((o.order.clone(), o.desynced), (vec![5], 1));
    }

    #[test]
    fn say_and_damage_blocks_are_skipped_exactly() {
        let mut o = Others::default();
        o.order = vec![3];
        // pid 3 extends: SAY | DAMAGE | CHAT, in that order on the wire (say "hi\n", damage 4 bytes, chat)
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 1); b.put(1, 1); b.put(2, 0); b.put(11, 2047);
        let mut body = b.0;
        body.push(0x08 | 0x10 | 0x40);
        body.extend(hex("68690a")); body.extend([1, 0, 9, 9]); body.extend(hex(CHAT_HAL));
        let c = o.on_player_info(&body);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].text.trim(), "Hello from hal forger");
    }

    #[test]
    fn unknown_history_is_skipped_until_the_view_empties() {
        let mut o = Others::default(); // as after a hot reload: players in view that we never saw added
        let mut b = Bits::new();
        b.put(1, 0); b.put(8, 3); b.put(3, 0);
        assert!(o.on_player_info(&b.0).is_empty());
        assert!(o.order.is_empty() && o.desynced == 1);
    }
}
