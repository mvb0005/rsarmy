//! An exact port of the engine's route finder for size-1 entities (players): `PathFinder.findPath` (the BFS a move
//! click runs on the server: a 128×128 box around the player, ring buffer 4096, at most `max_waypoints` turn points,
//! moveNear's closest-approach fallback), `ReachStrategy.reached` and `StepValidator.canTravel`.
//! Source: server/engine/src/engine/routefinder/{PathFinder,ReachStrategy,RectangleBoundary,StepValidator}.ts.
//! Golden tests (tests/webwalk_golden.rs) check it against the engine itself on thousands of samples, so a leg this
//! accepts is a leg the server walks the same way, in the same number of steps.
use super::map::{flag::*, Map};

/// Anything that answers the engine's `CollisionEngine.get(x, z, y)`: the loaded map, or the map with some doors open.
pub trait Flags { fn get(&self, x: i32, z: i32, level: u8) -> u32; }
impl Flags for Map { #[inline] fn get(&self, x: i32, z: i32, level: u8) -> u32 { Map::get(self, x, z, level) } }

const SEARCH: i32 = 128;
const HALF: i32 = SEARCH / 2;
const RING: usize = 4096;
const DEFAULT_DISTANCE: i32 = 99_999_999;
const SRC_DIRECTION: i8 = 99;
const ALT_LOWEST_COST: i32 = 1000;
const ALT_SEEK_RANGE: i32 = 100;
const ALT_DISTANCE: i32 = 10;

// engine DirectionFlag: where to step to go back towards the source
const NORTH: i8 = 0x1;
const EAST: i8 = 0x2;
const SOUTH: i8 = 0x4;
const WEST: i8 = 0x8;
const SOUTH_WEST: i8 = 0xc;
const NORTH_WEST: i8 = 0x9;
const SOUTH_EAST: i8 = 0x6;
const NORTH_EAST: i8 = 0x3;

/// LocShape values used by the reach strategies
pub mod shape {
    pub const WALL_STRAIGHT: i32 = 0;
    pub const WALL_L: i32 = 2;
    pub const WALLDECOR_DIAGONAL_OFFSET: i32 = 6;
    pub const WALLDECOR_DIAGONAL_NOOFFSET: i32 = 7;
    pub const WALLDECOR_DIAGONAL_BOTH: i32 = 8;
    pub const WALL_DIAGONAL: i32 = 9;
}
/// LocAngle
const ANGLE_WEST: i32 = 0;
const ANGLE_NORTH: i32 = 1;
const ANGLE_EAST: i32 = 2;

#[inline]
fn can_move(tile: u32, block: u32) -> bool { tile & block == OPEN } // CollisionType.NORMAL

/// `StepValidator.canTravel` for size 1, extra flag `extra`, CollisionType.NORMAL
pub fn can_travel<M: Flags + ?Sized>(m: &M, y: u8, x: i32, z: i32, dx: i32, dz: i32, extra: u32) -> bool {
    let f = |x: i32, z: i32| m.get(x, z, y);
    match (dx, dz) {
        (0, -1) => can_move(f(x, z - 1), BLOCK_SOUTH | extra),
        (0, 1) => can_move(f(x, z + 1), BLOCK_NORTH | extra),
        (-1, 0) => can_move(f(x - 1, z), BLOCK_WEST | extra),
        (1, 0) => can_move(f(x + 1, z), BLOCK_EAST | extra),
        (-1, -1) => can_move(f(x - 1, z - 1), BLOCK_SOUTH_WEST | extra) && can_move(f(x - 1, z), BLOCK_WEST | extra) && can_move(f(x, z - 1), BLOCK_SOUTH | extra),
        (-1, 1) => can_move(f(x - 1, z + 1), BLOCK_NORTH_WEST | extra) && can_move(f(x - 1, z), BLOCK_WEST | extra) && can_move(f(x, z + 1), BLOCK_NORTH | extra),
        (1, -1) => can_move(f(x + 1, z - 1), BLOCK_SOUTH_EAST | extra) && can_move(f(x + 1, z), BLOCK_EAST | extra) && can_move(f(x, z - 1), BLOCK_SOUTH | extra),
        (1, 1) => can_move(f(x + 1, z + 1), BLOCK_NORTH_EAST | extra) && can_move(f(x + 1, z), BLOCK_EAST | extra) && can_move(f(x, z + 1), BLOCK_NORTH | extra),
        _ => false,
    }
}

#[inline]
fn rotate(angle: i32, a: i32, b: i32) -> i32 { if angle & 1 != 0 { b } else { a } }
#[inline]
fn rotate_flags(angle: i32, f: i32) -> i32 { if angle == 0 { f } else { ((f << angle) & 0xf) | ((f as u32) >> (4 - angle)) as i32 } }
#[inline]
fn collides(sx: i32, sz: i32, dx: i32, dz: i32, sw: i32, sh: i32, dw: i32, dh: i32) -> bool {
    if sx >= dx + dw || sx + sw <= dx { return false; }
    sz < dz + dh && dz < sh + sz
}

// BlockAccessFlag
const BA_NORTH: i32 = 0x1;
const BA_EAST: i32 = 0x2;
const BA_SOUTH: i32 = 0x4;
const BA_WEST: i32 = 0x8;

fn reach_rectangle1<M: Flags + ?Sized>(m: &M, y: u8, sx: i32, sz: i32, dx: i32, dz: i32, w: i32, h: i32, ba: i32) -> bool {
    let east = dx + w - 1;
    let north = dz + h - 1;
    let f = m.get(sx, sz, y);
    if sx == dx - 1 && sz >= dz && sz <= north && f & WALL_EAST == OPEN && ba & BA_WEST == 0 { return true; }
    if sx == east + 1 && sz >= dz && sz <= north && f & WALL_WEST == OPEN && ba & BA_EAST == 0 { return true; }
    if sz + 1 == dz && sx >= dx && sx <= east && f & WALL_NORTH == OPEN && ba & BA_SOUTH == 0 { return true; }
    sz == north + 1 && sx >= dx && sx <= east && f & WALL_SOUTH == OPEN && ba & BA_NORTH == 0
}

#[derive(PartialEq)]
enum Exit { Wall, WallDecor, Rectangle, None, RectangleExclusive }
fn exit_strategy(shape: i32) -> Exit {
    if shape == -2 { return Exit::RectangleExclusive; }
    if shape == -1 { return Exit::None; }
    if (0..=3).contains(&shape) || shape == 9 { return Exit::Wall; }
    if shape < 9 { return Exit::WallDecor; }
    if (10..=11).contains(&shape) || shape == 22 { return Exit::Rectangle; }
    Exit::None
}

/// `ReachStrategy.reached` for a size-1 source
pub fn reached<M: Flags + ?Sized>(m: &M, y: u8, sx: i32, sz: i32, dx: i32, dz: i32, dw: i32, dh: i32, angle: i32, shape: i32, ba: i32) -> bool {
    let ex = exit_strategy(shape);
    if ex != Exit::RectangleExclusive && sx == dx && sz == dz { return true; }
    match ex {
        Exit::Wall => reach_wall1(m, y, sx, sz, dx, dz, shape, angle),
        Exit::WallDecor => reach_wall_decor1(m, y, sx, sz, dx, dz, shape, angle),
        Exit::Rectangle | Exit::RectangleExclusive => {
            let (rw, rh, rba) = (rotate(angle, dw, dh), rotate(angle, dh, dw), rotate_flags(angle, ba));
            let hit = collides(sx, sz, dx, dz, 1, 1, rw, rh);
            if ex == Exit::Rectangle { hit || reach_rectangle1(m, y, sx, sz, dx, dz, rw, rh, rba) } else { !hit && reach_rectangle1(m, y, sx, sz, dx, dz, rw, rh, rba) }
        }
        Exit::None => false,
    }
}

fn reach_wall1<M: Flags + ?Sized>(m: &M, y: u8, sx: i32, sz: i32, dx: i32, dz: i32, shape: i32, angle: i32) -> bool {
    if sx == dx && sz == dz { return true; }
    let f = m.get(sx, sz, y);
    let o = |b: u32| f & b == OPEN;
    if shape == shape::WALL_STRAIGHT {
        return match angle {
            ANGLE_WEST => (sx == dx - 1 && sz == dz) || (sx == dx && sz == dz + 1 && o(BLOCK_NORTH)) || (sx == dx && sz == dz - 1 && o(BLOCK_SOUTH)),
            ANGLE_NORTH => (sx == dx && sz == dz + 1) || (sx == dx - 1 && sz == dz && o(BLOCK_WEST)) || (sx == dx + 1 && sz == dz && o(BLOCK_EAST)),
            ANGLE_EAST => (sx == dx + 1 && sz == dz) || (sx == dx && sz == dz + 1 && o(BLOCK_NORTH)) || (sx == dx && sz == dz - 1 && o(BLOCK_SOUTH)),
            _ => (sx == dx && sz == dz - 1) || (sx == dx - 1 && sz == dz && o(BLOCK_WEST)) || (sx == dx + 1 && sz == dz && o(BLOCK_EAST)),
        };
    }
    if shape == shape::WALL_L {
        return match angle {
            ANGLE_WEST => (sx == dx - 1 && sz == dz) || (sx == dx && sz == dz + 1) || (sx == dx + 1 && sz == dz && o(BLOCK_EAST)) || (sx == dx && sz == dz - 1 && o(BLOCK_SOUTH)),
            ANGLE_NORTH => (sx == dx - 1 && sz == dz && o(BLOCK_WEST)) || (sx == dx && sz == dz + 1) || (sx == dx + 1 && sz == dz) || (sx == dx && sz == dz - 1 && o(BLOCK_SOUTH)),
            ANGLE_EAST => (sx == dx - 1 && sz == dz && o(BLOCK_WEST)) || (sx == dx && sz == dz + 1 && o(BLOCK_NORTH)) || (sx == dx + 1 && sz == dz) || (sx == dx && sz == dz - 1),
            _ => (sx == dx - 1 && sz == dz) || (sx == dx && sz == dz + 1 && o(BLOCK_NORTH)) || (sx == dx + 1 && sz == dz && o(BLOCK_EAST)) || (sx == dx && sz == dz - 1),
        };
    }
    if shape == shape::WALL_DIAGONAL {
        return (sx == dx && sz == dz + 1 && o(WALL_SOUTH)) || (sx == dx && sz == dz - 1 && o(WALL_NORTH)) || (sx == dx - 1 && sz == dz && o(WALL_EAST)) || (sx == dx + 1 && sz == dz && o(WALL_WEST));
    }
    false
}

fn reach_wall_decor1<M: Flags + ?Sized>(m: &M, y: u8, sx: i32, sz: i32, dx: i32, dz: i32, shape: i32, angle: i32) -> bool {
    if sx == dx && sz == dz { return true; }
    let f = m.get(sx, sz, y);
    let o = |b: u32| f & b == OPEN;
    if shape == shape::WALLDECOR_DIAGONAL_OFFSET || shape == shape::WALLDECOR_DIAGONAL_NOOFFSET {
        let rot = if shape == 7 { (angle + 2) & 3 } else { angle };
        return match rot {
            ANGLE_WEST => (sx == dx + 1 && sz == dz && o(WALL_WEST)) || (sx == dx && sz == dz - 1 && o(WALL_NORTH)),
            ANGLE_NORTH => (sx == dx - 1 && sz == dz && o(WALL_EAST)) || (sx == dx && sz == dz - 1 && o(WALL_NORTH)),
            ANGLE_EAST => (sx == dx - 1 && sz == dz && o(WALL_EAST)) || (sx == dx && sz == dz + 1 && o(WALL_SOUTH)),
            _ => (sx == dx + 1 && sz == dz && o(WALL_WEST)) || (sx == dx && sz == dz + 1 && o(WALL_SOUTH)),
        };
    }
    if shape == shape::WALLDECOR_DIAGONAL_BOTH {
        return (sx == dx && sz == dz + 1 && o(WALL_SOUTH)) || (sx == dx && sz == dz - 1 && o(WALL_NORTH)) || (sx == dx - 1 && sz == dz && o(WALL_EAST)) || (sx == dx + 1 && sz == dz && o(WALL_WEST));
    }
    false
}

/// What a click is aimed at: a tile (shape -1), an entity (-2), or a loc (its shape, angle, size, forceapproach).
#[derive(Clone, Copy, Debug)]
pub struct Target { pub x: i32, pub z: i32, pub w: i32, pub h: i32, pub angle: i32, pub shape: i32, pub block_access: i32 }
impl Target {
    pub fn tile(x: i32, z: i32) -> Self { Target { x, z, w: 1, h: 1, angle: 0, shape: -1, block_access: 0 } }
}

/// Reusable BFS state (one per thread: 128×128 + ring buffer)
pub struct PathFinder { dirs: Vec<i8>, dist: Vec<i32>, qx: Vec<i32>, qz: Vec<i32>, r: usize, wr: usize, cx: i32, cz: i32 }

impl Default for PathFinder { fn default() -> Self { Self::new() } }

impl PathFinder {
    pub fn new() -> Self {
        let n = (SEARCH * SEARCH) as usize;
        PathFinder { dirs: vec![0; n], dist: vec![DEFAULT_DISTANCE; n], qx: vec![0; RING], qz: vec![0; RING], r: 0, wr: 0, cx: 0, cz: 0 }
    }
    #[inline]
    fn idx(x: i32, z: i32) -> usize { (x * SEARCH + z) as usize }
    #[inline]
    fn append(&mut self, x: i32, z: i32, dir: i8, d: i32) {
        let i = Self::idx(x, z);
        self.dirs[i] = dir;
        self.dist[i] = d;
        self.qx[self.wr] = x;
        self.qz[self.wr] = z;
        self.wr = (self.wr + 1) & (RING - 1);
    }

    /// The server's move-click path: `GameMap.findPath` = findPath(level, src, dest, 1, 1, 1, 0, -1, moveNear true,
    /// 0, 25, NORMAL). Waypoints (turn points) in walking order; empty = no path.
    pub fn move_click<M: Flags + ?Sized>(&mut self, m: &M, y: u8, src: (i32, i32), dest: (i32, i32)) -> Vec<(i32, i32)> {
        self.find_path(m, y, src, Target::tile(dest.0, dest.1), true, 25)
    }

    /// `PathFinder.findPath` for srcSize 1, CollisionType.NORMAL.
    pub fn find_path<M: Flags + ?Sized>(&mut self, m: &M, y: u8, src: (i32, i32), t: Target, move_near: bool, max_waypoints: usize) -> Vec<(i32, i32)> {
        self.dirs.fill(0);
        self.dist.fill(DEFAULT_DISTANCE);
        self.r = 0;
        self.wr = 0;
        let (bx, bz) = (src.0 - HALF, src.1 - HALF);
        let (lsx, lsz) = (src.0 - bx, src.1 - bz);
        let (ldx, ldz) = (t.x - bx, t.z - bz);
        self.append(lsx, lsz, SRC_DIRECTION, 0);
        let found = self.bfs1(m, bx, bz, y, t);
        if !found {
            if !move_near { return vec![]; }
            if !self.closest_approach(ldx, ldz, rotate(t.angle, t.w, t.h), rotate(t.angle, t.h, t.w)) { return vec![]; }
        }
        let mut wps: std::collections::VecDeque<(i32, i32)> = std::collections::VecDeque::new();
        let mut next = self.dirs[Self::idx(self.cx, self.cz)];
        let mut curr: i8 = -1;
        for _ in 0..self.dirs.len() {
            if self.cx == lsx && self.cz == lsz { break; }
            if curr != next {
                curr = next;
                if wps.len() >= max_waypoints { wps.pop_back(); }
                wps.push_front((bx + self.cx, bz + self.cz));
            }
            if curr & EAST != 0 { self.cx += 1; } else if curr & WEST != 0 { self.cx -= 1; }
            if curr & NORTH != 0 { self.cz += 1; } else if curr & SOUTH != 0 { self.cz -= 1; }
            next = self.dirs[Self::idx(self.cx, self.cz)];
        }
        wps.into_iter().collect()
    }

    fn bfs1<M: Flags + ?Sized>(&mut self, m: &M, bx: i32, bz: i32, y: u8, t: Target) -> bool {
        let rel = SEARCH - 1;
        let f = |x: i32, z: i32| m.get(bx + x, bz + z, y);
        while self.wr != self.r {
            self.cx = self.qx[self.r];
            self.cz = self.qz[self.r];
            self.r = (self.r + 1) & (RING - 1);
            let (cx, cz) = (self.cx, self.cz);
            if reached(m, y, cx + bx, cz + bz, t.x, t.z, t.w, t.h, t.angle, t.shape, t.block_access) { return true; }
            let nd = self.dist[Self::idx(cx, cz)] + 1;
            let open = |s: &Self, x: i32, z: i32| s.dirs[Self::idx(x, z)] == 0;
            if cx > 0 && open(self, cx - 1, cz) && can_move(f(cx - 1, cz), BLOCK_WEST) { self.append(cx - 1, cz, EAST, nd); }
            if cx < rel && open(self, cx + 1, cz) && can_move(f(cx + 1, cz), BLOCK_EAST) { self.append(cx + 1, cz, WEST, nd); }
            if cz > 0 && open(self, cx, cz - 1) && can_move(f(cx, cz - 1), BLOCK_SOUTH) { self.append(cx, cz - 1, NORTH, nd); }
            if cz < rel && open(self, cx, cz + 1) && can_move(f(cx, cz + 1), BLOCK_NORTH) { self.append(cx, cz + 1, SOUTH, nd); }
            if cx > 0 && cz > 0 && open(self, cx - 1, cz - 1) && can_move(f(cx - 1, cz - 1), BLOCK_SOUTH_WEST) && can_move(f(cx - 1, cz), BLOCK_WEST) && can_move(f(cx, cz - 1), BLOCK_SOUTH) {
                self.append(cx - 1, cz - 1, NORTH_EAST, nd);
            }
            if cx < rel && cz > 0 && open(self, cx + 1, cz - 1) && can_move(f(cx + 1, cz - 1), BLOCK_SOUTH_EAST) && can_move(f(cx + 1, cz), BLOCK_EAST) && can_move(f(cx, cz - 1), BLOCK_SOUTH) {
                self.append(cx + 1, cz - 1, NORTH_WEST, nd);
            }
            if cx > 0 && cz < rel && open(self, cx - 1, cz + 1) && can_move(f(cx - 1, cz + 1), BLOCK_NORTH_WEST) && can_move(f(cx - 1, cz), BLOCK_WEST) && can_move(f(cx, cz + 1), BLOCK_NORTH) {
                self.append(cx - 1, cz + 1, SOUTH_EAST, nd);
            }
            if cx < rel && cz < rel && open(self, cx + 1, cz + 1) && can_move(f(cx + 1, cz + 1), BLOCK_NORTH_EAST) && can_move(f(cx + 1, cz), BLOCK_EAST) && can_move(f(cx, cz + 1), BLOCK_NORTH) {
                self.append(cx + 1, cz + 1, SOUTH_WEST, nd);
            }
        }
        false
    }

    fn closest_approach(&mut self, ldx: i32, ldz: i32, w: i32, h: i32) -> bool {
        let mut lowest = ALT_LOWEST_COST;
        let mut max_alt = ALT_SEEK_RANGE;
        for x in ldx - ALT_DISTANCE..=ldx + ALT_DISTANCE {
            for z in ldz - ALT_DISTANCE..=ldz + ALT_DISTANCE {
                if !(0..SEARCH).contains(&x) || !(0..SEARCH).contains(&z) || self.dist[Self::idx(x, z)] >= ALT_SEEK_RANGE { continue; }
                let dx = if x < ldx { ldx - x } else if x > ldx + w - 1 { x - (w + ldx - 1) } else { 0 };
                let dz = if z < ldz { ldz - z } else if z > ldz + h - 1 { z - (h + ldz - 1) } else { 0 };
                let cost = dx * dx + dz * dz;
                let d = self.dist[Self::idx(x, z)];
                if cost < lowest || (cost == lowest && max_alt > d) {
                    self.cx = x;
                    self.cz = z;
                    lowest = cost;
                    max_alt = d;
                }
            }
        }
        lowest != ALT_LOWEST_COST
    }

}

/// Can a player at `from` walk (doors as booted, closed) to a tile beside the entity at `to` and operate it? The server's
/// route for a click on an npc: a mark behind a shut door or a fence is "I can't reach that!" however near it stands.
pub fn entity_reachable<M: Flags + ?Sized>(m: &M, y: u8, from: (i32, i32), to: (i32, i32)) -> bool {
    thread_local! { static PF: std::cell::RefCell<PathFinder> = std::cell::RefCell::new(PathFinder::new()); }
    if reached(m, y, from.0, from.1, to.0, to.1, 1, 1, 0, -2, 0) { return true; }
    if (from.0 - to.0).abs().max((from.1 - to.1).abs()) >= HALF { return false; }
    let t = Target { x: to.0, z: to.1, w: 1, h: 1, angle: 0, shape: -2, block_access: 0 };
    PF.with(|pf| !pf.borrow_mut().find_path(m, y, from, t, false, 25).is_empty())
}

/// Can a player at `from` walk (doors as booted) onto the tile `to`? A pile behind a fence is "I can't reach that" however near it lies.
pub fn tile_reachable<M: Flags + ?Sized>(m: &M, y: u8, from: (i32, i32), to: (i32, i32)) -> bool {
    thread_local! { static PF: std::cell::RefCell<PathFinder> = std::cell::RefCell::new(PathFinder::new()); }
    if from == to { return true; }
    if (from.0 - to.0).abs().max((from.1 - to.1).abs()) >= HALF { return false; }
    PF.with(|pf| !pf.borrow_mut().find_path(m, y, from, Target::tile(to.0, to.1), false, 25).is_empty())
}

/// The tiles a player walks along waypoints, the way `PathingEntity.takeStep` does (one tile per step towards the
/// current waypoint, diagonal while both axes differ). Starts after `from`.
pub fn walk_tiles(from: (i32, i32), waypoints: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let mut out = vec![];
    let mut c = from;
    for &w in waypoints {
        while c != w {
            c = (c.0 + (w.0 - c.0).signum(), c.1 + (w.1 - c.1).signum());
            out.push(c);
        }
    }
    out
}
