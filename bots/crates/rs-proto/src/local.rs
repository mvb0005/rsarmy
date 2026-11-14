//! Minimal client-side model of the LOCAL player: absolute position from REBUILD_NORMAL + the local-player section
//! at the start of PLAYER_INFO (server: rsbuf/info.ts writeLocalPlayer). Other players/masks are skipped: the frame
//! decoder already knows the packet length, so we never need to parse past our own movement bits.
use crate::buf::BitReader;

/// Direction → (dx, dz), engine CoordGrid.Direction order (north = +z).
pub const DIR_DELTA: [(i32, i32); 8] = [(-1, 1), (0, 1), (1, 1), (-1, 0), (1, 0), (-1, -1), (0, -1), (1, -1)];

#[derive(Default, Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LocalPlayer {
    pub zone: Option<(u16, u16)>,
    pub pos: Option<(i32, i32, u8)>, // absolute x, z, level
    pub moves: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LocalUpdate { None, Teleport, Walk, Run, Extend }

impl LocalPlayer {
    pub fn on_rebuild(&mut self, zone_x: u16, zone_z: u16) { self.zone = Some((zone_x, zone_z)); }

    /// Build-area origin in absolute tiles: ((zone - 6) * 8).
    pub fn origin(&self) -> Option<(i32, i32)> {
        self.zone.map(|(zx, zz)| ((zx as i32 - 6) * 8, (zz as i32 - 6) * 8))
    }

    pub fn on_player_info(&mut self, body: &[u8]) -> LocalUpdate {
        let mut r = BitReader::new(body, 0);
        if r.g_bits(1) == 0 { return LocalUpdate::None; }
        match r.g_bits(2) {
            0 => LocalUpdate::Extend,
            1 => { self.step(r.g_bits(3)); self.moves += 1; LocalUpdate::Walk }
            2 => { self.step(r.g_bits(3)); self.step(r.g_bits(3)); self.moves += 1; LocalUpdate::Run }
            _ => {
                let level = r.g_bits(2) as u8;
                let (lx, lz) = (r.g_bits(7) as i32, r.g_bits(7) as i32);
                if let Some((ox, oz)) = self.origin() { self.pos = Some((ox + lx, oz + lz, level)); }
                LocalUpdate::Teleport
            }
        }
    }

    fn step(&mut self, dir: u32) {
        if let Some((x, z, l)) = self.pos.as_mut().map(|p| (&mut p.0, &mut p.1, p.2)) {
            let (dx, dz) = DIR_DELTA[dir as usize & 7];
            *x += dx; *z += dz; let _ = l;
        }
    }
}

/// ::tele argument for an absolute tile: "level,mapX,mapZ,localX,localZ".
pub fn tele_arg(x: i32, z: i32, level: u8) -> String {
    format!("{level},{},{},{},{}", x >> 6, z >> 6, x & 63, z & 63)
}

/// MOVE_GAMECLICK body: ctrl, x, z (no waypoints; with NODE_CLIENT_ROUTEFINDER=false the server paths to it).
pub fn move_click_body(x: i32, z: i32, run: bool) -> Vec<u8> {
    let mut b = Vec::with_capacity(5);
    b.push(run as u8);
    b.extend_from_slice(&(x as u16).to_be_bytes());
    b.extend_from_slice(&(z as u16).to_be_bytes());
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn teleport_then_walk() {
        let mut lp = LocalPlayer::default();
        lp.on_rebuild(402, 402); // origin (3168, 3168)
        // bits: 1, 11(tele), 00(level), 0110110 (54), 0110010 (50), jump0, extend0  -> abs (3222, 3218)
        let bits = "1110001101100110010" .to_string() + "00";
        let mut bytes = vec![0u8; 4];
        for (i, c) in bits.chars().enumerate() { if c == '1' { bytes[i / 8] |= 0x80 >> (i % 8); } }
        assert_eq!(lp.on_player_info(&bytes), LocalUpdate::Teleport);
        assert_eq!(lp.pos, Some((3222, 3218, 0)));
        // walk north (dir 1): 1, 01, 001, 0
        let mut w = vec![0u8; 1]; for (i, c) in "1010010".chars().enumerate() { if c == '1' { w[0] |= 0x80 >> i; } }
        assert_eq!(lp.on_player_info(&w), LocalUpdate::Walk);
        assert_eq!(lp.pos, Some((3222, 3219, 0)));
        assert_eq!(tele_arg(3222, 3218, 0), "0,50,50,22,18");
    }
}
