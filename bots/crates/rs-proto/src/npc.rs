//! Nearby-NPC tracker from NPC_INFO (server rsbuf/info.ts NpcInfoEncoder; client Client.ts getNpcPos*Vis).
//! Bit section only: masks (byte-mode update blocks) are skipped because the frame length is known.
//!   existing: count:8, then per known npc (in server order): 0 = idle | 1 + type:2 {0 extend, 1 walk dir:3 ext:1,
//!             2 run dir:3 dir:3 ext:1, 3 remove}
//!   new:      while bitPos + 21 < len*8: nid:14 (16383 = end), type:11, dx:5 (signed), dz:5 (signed), jump:1, extend:1
use crate::{buf::BitReader, local::DIR_DELTA};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Npc { pub nid: u16, pub ntype: u16, pub x: i32, pub z: i32 }

#[derive(Default, Debug, Clone)]
pub struct Npcs { pub list: Vec<Npc> }

fn signed5(v: u32) -> i32 { if v > 15 { v as i32 - 32 } else { v as i32 } }

impl Npcs {
    /// `me` = local player's absolute (x, z) for this tick (new NPCs are sent relative to it).
    pub fn on_npc_info(&mut self, body: &[u8], me: Option<(i32, i32)>) {
        let mut r = BitReader::new(body, 0);
        let count = r.g_bits(8) as usize;
        let mut kept = Vec::with_capacity(self.list.len().min(255) + 8);
        for i in 0..count.min(self.list.len()) {
            let mut n = self.list[i];
            if r.g_bits(1) == 0 { kept.push(n); continue; }
            match r.g_bits(2) {
                0 => kept.push(n),
                1 => { let (dx, dz) = DIR_DELTA[r.g_bits(3) as usize & 7]; n.x += dx; n.z += dz; r.g_bits(1); kept.push(n); }
                2 => {
                    for _ in 0..2 { let (dx, dz) = DIR_DELTA[r.g_bits(3) as usize & 7]; n.x += dx; n.z += dz; }
                    r.g_bits(1);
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
            r.g_bits(1); // has update block
            kept.push(Npc { nid, ntype, x: mx + dx, z: mz + dz });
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
        assert_eq!(npcs.list, vec![Npc { nid: 5, ntype: 945, x: 3097, z: 3104 }, Npc { nid: 9, ntype: 1, x: 3078, z: 3121 }]);
        // tick 2: 2 known: nid 5 walks east (dir 4), nid 9 removed; no new npcs
        let mut b = Bits::new();
        b.put(8, 2); b.put(1, 1); b.put(2, 1); b.put(3, 4); b.put(1, 0); b.put(1, 1); b.put(2, 3);
        npcs.on_npc_info(&b.v, Some((3094, 3106)));
        assert_eq!(npcs.list, vec![Npc { nid: 5, ntype: 945, x: 3098, z: 3104 }]);
        assert_eq!(npcs.find_type(945).map(|n| n.nid), Some(5));
    }
}
