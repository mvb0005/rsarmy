//! Nearby-NPC tracker from NPC_INFO (server rsbuf/info.ts NpcInfoEncoder; client Client.ts getNpcPos*Vis).
//! Then the byte-mode update blocks (client getNpcPosExtended) for every npc flagged "extend", in flag order:
//!   mask:1; 0x1 hit2 (4) · 0x2 anim g2+g1 · 0x4 face-entity g2 · 0x8 say jstr · 0x10 hit (4) · 0x20 change-type g2
//!   · 0x40 spotanim g2+g4 · 0x80 face-square g2+g2. We keep anim and say (random events: mime, old man).
//!   existing: count:8, then per known npc (in server order): 0 = idle | 1 + type:2 {0 extend, 1 walk dir:3 ext:1,
//!             2 run dir:3 dir:3 ext:1, 3 remove}
//!   new:      while bitPos + 21 < len*8: nid:14 (16383 = end), type:11, dx:5 (signed), dz:5 (signed), jump:1, extend:1
use crate::{buf::BitReader, local::DIR_DELTA};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Npc { pub nid: u16, pub ntype: u16, pub x: i32, pub z: i32, pub anim: u16, pub anim_n: u32,
    /** face-entity: player slot + 32768, npc nid, or 0xffff = none (only sent on change, so kept across ticks) */
    #[serde(default = "no_face")] pub face: u16 }
fn no_face() -> u16 { 0xffff }

#[derive(Default, Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Npcs { pub list: Vec<Npc>, /** overhead text said this frame: (nid, text) */ pub says: Vec<(u16, String)>,
    /** hitsplats in the last NPC_INFO: (nid, damage), masks 0x1 and 0x10 (damage g1, type g1, hp g1, max hp g1) */
    #[serde(skip)] pub hits: Vec<(u16, u8)> }

fn signed5(v: u32) -> i32 { if v > 15 { v as i32 - 32 } else { v as i32 } }

impl Npcs {
    /// `me` = local player's absolute (x, z) for this tick (new NPCs are sent relative to it).
    pub fn on_npc_info(&mut self, body: &[u8], me: Option<(i32, i32)>) {
        let mut r = BitReader::new(body, 0);
        let count = r.g_bits(8) as usize;
        let mut kept = Vec::with_capacity(self.list.len().min(255) + 8);
        let mut upd: Vec<usize> = vec![]; // indexes into `kept` with an update block, in wire order
        for i in 0..count.min(self.list.len()) {
            let mut n = self.list[i];
            if r.g_bits(1) == 0 { kept.push(n); continue; }
            match r.g_bits(2) {
                0 => { upd.push(kept.len()); kept.push(n) }
                1 => { let (dx, dz) = DIR_DELTA[r.g_bits(3) as usize & 7]; n.x += dx; n.z += dz; if r.g_bits(1) == 1 { upd.push(kept.len()); } kept.push(n); }
                2 => {
                    for _ in 0..2 { let (dx, dz) = DIR_DELTA[r.g_bits(3) as usize & 7]; n.x += dx; n.z += dz; }
                    if r.g_bits(1) == 1 { upd.push(kept.len()); }
                    kept.push(n);
                }
                _ => {} // removed
            }
        }
        let (mx, mz) = me.unwrap_or((0, 0));
        while r.bit_pos + 21 < body.len() * 8 {
            let nid = r.g_bits(14) as u16;
            if nid == 16383 { break; }
            let ntype = r.g_bits(11) as u16;
            let dx = signed5(r.g_bits(5));
            let dz = signed5(r.g_bits(5));
            r.g_bits(1); // jump
            if r.g_bits(1) == 1 { upd.push(kept.len()); }
            let prev = self.list.iter().find(|o| o.nid == nid);
            kept.push(Npc { nid, ntype, x: mx + dx, z: mz + dz, anim: prev.map_or(0xffff, |o| o.anim), anim_n: prev.map_or(0, |o| o.anim_n), face: prev.map_or(0xffff, |o| o.face) });
        }
        self.says.clear();
        self.hits.clear();
        let mut p = r.bit_pos.div_ceil(8);
        let g1 = |p: &mut usize| -> Option<u32> { let v = *body.get(*p)? as u32; *p += 1; Some(v) };
        for i in upd {
            let Some(mask) = g1(&mut p) else { break };
            if mask & 0x1 != 0 { if let Some(&d) = body.get(p) { self.hits.push((kept[i].nid, d)); } p += 4; }
            if mask & 0x2 != 0 {
                let (Some(a), Some(b)) = (g1(&mut p), g1(&mut p)) else { break };
                p += 1; // delay
                kept[i].anim = ((a << 8) | b) as u16; kept[i].anim_n = kept[i].anim_n.wrapping_add(1);
            }
            if mask & 0x4 != 0 { let (Some(a), Some(b)) = (g1(&mut p), g1(&mut p)) else { break }; kept[i].face = ((a << 8) | b) as u16; }
            if mask & 0x8 != 0 {
                let start = p;
                while p < body.len() && body[p] != 10 { p += 1; }
                self.says.push((kept[i].nid, String::from_utf8_lossy(&body[start.min(body.len())..p.min(body.len())]).into_owned()));
                p += 1;
            }
            if mask & 0x10 != 0 { if let Some(&d) = body.get(p) { self.hits.push((kept[i].nid, d)); } p += 4; }
            if mask & 0x20 != 0 { let (Some(a), Some(b)) = (g1(&mut p), g1(&mut p)) else { break }; kept[i].ntype = ((a << 8) | b) as u16; }
            if mask & 0x40 != 0 { p += 6; }
            if mask & 0x80 != 0 { p += 4; }
        }
        self.list = kept;
    }

    pub fn find_type(&self, ntype: u16) -> Option<Npc> { self.list.iter().copied().find(|n| n.ntype == ntype) }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Bits { v: Vec<u8>, pos: usize }
    impl Bits {
        fn new() -> Self { Bits { v: vec![], pos: 0 } }
        fn put(&mut self, n: u32, val: u32) {
            for i in (0..n).rev() {
                if self.pos / 8 >= self.v.len() { self.v.push(0); }
                if (val >> i) & 1 == 1 { self.v[self.pos / 8] |= 0x80 >> (self.pos % 8); }
                self.pos += 1;
            }
        }
    }
    #[test]
    fn add_walk_remove() {
        let mut npcs = Npcs::default();
        // tick 1: 0 known, add nid 5 type 945 at (+3, -2), add nid 9 type 1 at (-16, 15), end marker
        let mut b = Bits::new();
        b.put(8, 0);
        b.put(14, 5); b.put(11, 945); b.put(5, 3); b.put(5, (32 - 2) as u32); b.put(1, 0); b.put(1, 0);
        b.put(14, 9); b.put(11, 1); b.put(5, 16); b.put(5, 15); b.put(1, 0); b.put(1, 0);
        b.put(14, 16383);
        npcs.on_npc_info(&b.v, Some((3094, 3106)));
        assert_eq!(npcs.list, vec![Npc { nid: 5, ntype: 945, x: 3097, z: 3104, anim: 0xffff, anim_n: 0, face: 0xffff }, Npc { nid: 9, ntype: 1, x: 3078, z: 3121, anim: 0xffff, anim_n: 0, face: 0xffff }]);
        // tick 2: 2 known: nid 5 walks east (dir 4), nid 9 removed; no new npcs
        let mut b = Bits::new();
        b.put(8, 2); b.put(1, 1); b.put(2, 1); b.put(3, 4); b.put(1, 0); b.put(1, 1); b.put(2, 3);
        npcs.on_npc_info(&b.v, Some((3094, 3106)));
        assert_eq!(npcs.list, vec![Npc { nid: 5, ntype: 945, x: 3098, z: 3104, anim: 0xffff, anim_n: 0, face: 0xffff }]);
        assert_eq!(npcs.find_type(945).map(|n| n.nid), Some(5));
        // tick 3: nid 5 idle-with-update (op 0); end marker; then mask 0x2|0x8: anim 1130 delay 0, say "Hi Bob"
        let mut b = Bits::new();
        b.put(8, 1); b.put(1, 1); b.put(2, 0); b.put(14, 16383);
        let mut body = b.v.clone();
        body.extend([0x0a, 0x04, 0x6a, 0x00]); body.extend(b"Hi Bob\n");
        npcs.on_npc_info(&body, Some((3094, 3106)));
        assert_eq!((npcs.list[0].anim, npcs.list[0].anim_n), (1130, 1));
        assert_eq!(npcs.says, vec![(5, "Hi Bob".to_string())]);
    }

    /// the engine sends FACE_ENTITY (0x4) only on change (lowdefinition on add, then highdefinition when it changes): the
    /// face must survive ticks without the mask (a wolf biting us keeps `face` = our slot + 32768), and 0xffff clears it
    #[test]
    fn face_entity_kept_between_masks() {
        let mut npcs = Npcs::default();
        // add nid 5 with update flag: mask 0x84 = face entity 0x80f2 + face coord (4 bytes), as NpcInfoEncoder.lowdefinition
        let mut b = Bits::new();
        b.put(8, 0); b.put(14, 5); b.put(11, 96); b.put(5, 3); b.put(5, 2); b.put(1, 0); b.put(1, 1); b.put(14, 16383);
        let mut body = b.v.clone();
        body.extend([0x84, 0x80, 0xf2, 0, 0, 0, 0]);
        npcs.on_npc_info(&body, Some((2870, 3440)));
        assert_eq!(npcs.list[0].face, 0x80f2);
        // idle tick (no update), then a walking tick without the extend bit: face kept
        let mut b = Bits::new(); b.put(8, 1); b.put(1, 0);
        npcs.on_npc_info(&b.v, Some((2870, 3440)));
        assert_eq!(npcs.list[0].face, 0x80f2);
        let mut b = Bits::new(); b.put(8, 1); b.put(1, 1); b.put(2, 1); b.put(3, 4); b.put(1, 0);
        npcs.on_npc_info(&b.v, Some((2870, 3440)));
        assert_eq!(npcs.list[0].face, 0x80f2);
        // an update with only the anim mask (0x2) keeps it too
        let mut b = Bits::new(); b.put(8, 1); b.put(1, 1); b.put(2, 0); b.put(14, 16383);
        let mut body = b.v.clone(); body.extend([0x02, 0x04, 0x6a, 0x00]);
        npcs.on_npc_info(&body, Some((2870, 3440)));
        assert_eq!(npcs.list[0].face, 0x80f2);
        // the npc loses its target: FACE_ENTITY 0xffff
        let mut b = Bits::new(); b.put(8, 1); b.put(1, 1); b.put(2, 0); b.put(14, 16383);
        let mut body = b.v.clone(); body.extend([0x04, 0xff, 0xff]);
        npcs.on_npc_info(&body, Some((2870, 3440)));
        assert_eq!(npcs.list[0].face, 0xffff);
    }
}
