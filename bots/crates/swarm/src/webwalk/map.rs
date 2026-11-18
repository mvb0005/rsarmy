//! The engine's collision map, exported by `bots/tools/gen-webwalk.mts` (`scripts/gen-webwalk.sh`) into
//! `bots/data/webwalk/collision.bin`. Doors are in their boot state (closed); `doors.json` lists each door's own bits.
//!
//! Tiles are stored packed (u16) and expanded to the engine's `CollisionFlag` layout on read, so the pathfinder port
//! (`pathfinder.rs`) can use the engine's masks unchanged. Packed: bits 0-7 = the wall bits, 8 = LOC,
//! 9 = FLOOR_DECORATION, 10 = FLOOR, 11 = ROOF; 0xFFFF = an unallocated zone (the engine's `CollisionFlag.NULL`).
use std::path::Path;

/// engine `CollisionFlag` (server/engine/src/engine/routefinder/flags.ts)
pub mod flag {
    pub const OPEN: u32 = 0x0;
    pub const WALL_NORTH_WEST: u32 = 0x1;
    pub const WALL_NORTH: u32 = 0x2;
    pub const WALL_NORTH_EAST: u32 = 0x4;
    pub const WALL_EAST: u32 = 0x8;
    pub const WALL_SOUTH_EAST: u32 = 0x10;
    pub const WALL_SOUTH: u32 = 0x20;
    pub const WALL_SOUTH_WEST: u32 = 0x40;
    pub const WALL_WEST: u32 = 0x80;
    pub const LOC: u32 = 0x100;
    pub const FLOOR_DECORATION: u32 = 0x40000;
    pub const FLOOR: u32 = 0x200000;
    pub const ROOF: u32 = 0x8000_0000;
    pub const NULL: u32 = 0x7fff_ffff;
    pub const BLOCK_WEST: u32 = 0x240108;
    pub const BLOCK_EAST: u32 = 0x240180;
    pub const BLOCK_SOUTH: u32 = 0x240102;
    pub const BLOCK_NORTH: u32 = 0x240120;
    pub const BLOCK_SOUTH_WEST: u32 = 0x24010e;
    pub const BLOCK_SOUTH_EAST: u32 = 0x240183;
    pub const BLOCK_NORTH_WEST: u32 = 0x240138;
    pub const BLOCK_NORTH_EAST: u32 = 0x2401e0;
}

const SQ_X: usize = 64; // mapsquares in x (x < 4096)
const SQ_Z: usize = 256; // mapsquares in z (z < 16384)
pub const UNALLOCATED: u16 = 0xffff;

/// Collision for every allocated zone on all 4 levels, as the server booted it.
pub struct Map {
    squares: Vec<Option<Box<[u16; 4096]>>>,
    pub zones: usize,
    /// dense node ids for searches: square index → slot (u32::MAX: none), and slot → square index
    slot_of: Vec<u32>,
    square_of: Vec<u32>,
}

impl Map {
    pub fn load(path: &Path) -> anyhow::Result<Map> {
        let b = std::fs::read(path)?;
        anyhow::ensure!(b.len() >= 12 && &b[0..4] == b"RSWW", "{}: not a webwalk collision file", path.display());
        let u32le = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let u16le = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
        anyhow::ensure!(u32le(4) == 1, "{}: collision format v{} (want v1): re-run scripts/gen-webwalk.sh", path.display(), u32le(4));
        let n = u32le(8) as usize;
        let mut squares: Vec<Option<Box<[u16; 4096]>>> = (0..4 * SQ_X * SQ_Z).map(|_| None).collect();
        let mut o = 12;
        for _ in 0..n {
            anyhow::ensure!(o + 6 <= b.len(), "{}: truncated", path.display());
            let raw = u32le(o);
            o += 4;
            let uniform = raw & 0x8000_0000 != 0;
            let key = raw & 0x7fff_ffff;
            let (zx, zz, level) = ((key & 0x7ff) as usize, ((key >> 11) & 0x7ff) as usize, ((key >> 22) & 3) as usize);
            let (x0, z0) = (zx << 3, zz << 3);
            let si = Self::square_index(x0 as i32, z0 as i32, level as u8).ok_or_else(|| anyhow::anyhow!("zone {key:#x} out of range"))?;
            let sq = squares[si].get_or_insert_with(|| Box::new([UNALLOCATED; 4096]));
            for t in 0..64usize {
                let v = if uniform { u16le(o) } else { u16le(o + t * 2) };
                let (x, z) = (x0 + (t & 7), z0 + (t >> 3));
                sq[((x & 63) << 6) | (z & 63)] = v;
            }
            o += if uniform { 2 } else { 128 };
        }
        let mut slot_of = vec![u32::MAX; squares.len()];
        let mut square_of = vec![];
        for (i, s) in squares.iter().enumerate() { if s.is_some() { slot_of[i] = square_of.len() as u32; square_of.push(i as u32); } }
        Ok(Map { squares, zones: n, slot_of, square_of })
    }

    /// number of dense node ids (allocated squares × 4096)
    pub fn nodes(&self) -> usize { self.square_of.len() * 4096 }
    /// dense node id of a tile (None: no allocated square there)
    #[inline]
    pub fn node(&self, x: i32, z: i32, level: u8) -> Option<u32> {
        let si = Self::square_index(x, z, level)?;
        let slot = self.slot_of[si];
        if slot == u32::MAX { return None; }
        Some(slot * 4096 + (((x & 63) << 6) | (z & 63)) as u32)
    }
    /// (level, x, z) of a dense node id
    #[inline]
    pub fn node_pos(&self, n: u32) -> (u8, i32, i32) {
        let si = self.square_of[(n / 4096) as usize] as usize;
        let level = (si / (SQ_X * SQ_Z)) as u8;
        let r = si % (SQ_X * SQ_Z);
        let (sx, sz) = ((r / SQ_Z) as i32, (r % SQ_Z) as i32);
        let t = (n % 4096) as i32;
        (level, (sx << 6) | (t >> 6), (sz << 6) | (t & 63))
    }

    #[inline]
    fn square_index(x: i32, z: i32, level: u8) -> Option<usize> {
        if x < 0 || z < 0 || level > 3 { return None; }
        let (sx, sz) = ((x >> 6) as usize, (z >> 6) as usize);
        if sx >= SQ_X || sz >= SQ_Z { return None; }
        Some(level as usize * SQ_X * SQ_Z + sx * SQ_Z + sz)
    }

    /// The packed tile (0xFFFF = unallocated)
    #[inline]
    pub fn packed(&self, x: i32, z: i32, level: u8) -> u16 {
        match Self::square_index(x, z, level).and_then(|i| self.squares[i].as_deref()) {
            Some(sq) => sq[(((x & 63) << 6) | (z & 63)) as usize],
            None => UNALLOCATED,
        }
    }

    /// The engine's `CollisionEngine.get(x, z, y)`: flags in engine layout, `NULL` where no zone is allocated.
    #[inline]
    pub fn get(&self, x: i32, z: i32, level: u8) -> u32 { expand(self.packed(x, z, level)) }

    /// Set a tile's packed flags (tests and dynamic layers; the loaded map is otherwise immutable)
    pub fn set_packed(&mut self, x: i32, z: i32, level: u8, v: u16) {
        if let Some(i) = Self::square_index(x, z, level) {
            if self.squares[i].is_none() { self.slot_of[i] = self.square_of.len() as u32; self.square_of.push(i as u32); }
            let sq = self.squares[i].get_or_insert_with(|| Box::new([UNALLOCATED; 4096]));
            sq[(((x & 63) << 6) | (z & 63)) as usize] = v;
        }
    }

    /// Can a player stand here: allocated, and no LOC / FLOOR / FLOOR_DECORATION (walls only block edges)?
    #[inline]
    pub fn standable(&self, x: i32, z: i32, level: u8) -> bool { let p = self.packed(x, z, level); p != UNALLOCATED && p & 0x700 == 0 }
}

#[inline]
pub fn expand(p: u16) -> u32 {
    if p == UNALLOCATED { return flag::NULL; }
    let mut f = (p & 0x1ff) as u32;
    if p & (1 << 9) != 0 { f |= flag::FLOOR_DECORATION; }
    if p & (1 << 10) != 0 { f |= flag::FLOOR; }
    if p & (1 << 11) != 0 { f |= flag::ROOF; }
    f
}

/// Pack engine flags (the inverse of `expand`; entity bits are dropped)
pub fn pack(f: u32) -> u16 {
    if f == flag::NULL { return UNALLOCATED; }
    let mut p = (f & 0x1ff) as u16;
    if f & flag::FLOOR_DECORATION != 0 { p |= 1 << 9; }
    if f & flag::FLOOR != 0 { p |= 1 << 10; }
    if f & flag::ROOF != 0 { p |= 1 << 11; }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pack_roundtrip() {
        for f in [0, flag::WALL_EAST | flag::LOC, flag::FLOOR | flag::ROOF | flag::WALL_NORTH_WEST, flag::FLOOR_DECORATION, flag::NULL] {
            assert_eq!(expand(pack(f)), f, "{f:#x}");
        }
    }
}
