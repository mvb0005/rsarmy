//! Every quest room and pocket box in one registry, checked against the webwalk collision map.
//!
//! A quest's `in_<room>()` helper names a set of tiles by coordinates. When those tiles reach past the room (the street,
//! the building next door, a neighbouring cave), a bot standing there plans the room's escape or door step from the
//! wrong side and fails or loops (elena::in_bravek_room 586aeb2, waterfall::in_dungeon dde62bb, elena::in_rehnisons
//! c67a694). So every box is an [`Area`] here, registered in its module's `BOXES`, and the `in_*` fns test it with
//! [`Area::at`]. The tests below check every registered box against `bots/data/webwalk/collision.bin`:
//!
//! - **seeds:** each seed tile (a landing, a stand tile) is a standable tile inside the box;
//! - **leak:** no standable tile in the box has a walkable step (doors closed, 8 directions) to a standable tile outside
//!   it: the box's edge never cuts open floor;
//! - **one room:** for a [`Kind::Room`], the box's standable tiles a bot can get onto form one connected component per
//!   level (closed doors are walls, the same as the graph's), the one holding the seeds. A [`Kind::Region`] spans
//!   rooms by design (a city, a cave system) and states why; only the leak rule and the seeds apply to it.
//!
//! A new box goes here and through the tests: add it to its module's `BOXES` and to [`ALL`].
use crate::world::World;

/// (level, x0, x1, z0, z1), inclusive; level -1 = any level
pub type Rect = (i8, i32, i32, i32, i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// one room: its tiles are one component with closed doors as walls
    Room,
    /// several rooms by design; the reason is written here
    Region(&'static str),
}

#[derive(Debug)]
pub struct Area {
    /// `module::in_fn` (the helper that tests it)
    pub name: &'static str,
    pub rects: &'static [Rect],
    /// tiles taken out again (a fence notch, another area's tiles)
    pub minus: &'static [Rect],
    /// tiles that must be in it, in its main component: (level, x, z)
    pub seeds: &'static [(u8, i32, i32)],
    pub kind: Kind,
    /// tiles where the leak rule is waived, with the reason in a comment at the box (a one-way ledge, a script zone)
    pub leak_ok: &'static [(u8, i32, i32)],
}

fn in_rect(r: &Rect, x: i32, z: i32, l: u8) -> bool {
    (r.0 < 0 || r.0 as u8 == l) && (r.1..=r.2).contains(&x) && (r.3..=r.4).contains(&z)
}

impl Area {
    pub const fn room(name: &'static str, rects: &'static [Rect], seeds: &'static [(u8, i32, i32)]) -> Area {
        Area { name, rects, minus: &[], seeds, kind: Kind::Room, leak_ok: &[] }
    }
    pub const fn region(name: &'static str, rects: &'static [Rect], seeds: &'static [(u8, i32, i32)], why: &'static str) -> Area {
        Area { name, rects, minus: &[], seeds, kind: Kind::Region(why), leak_ok: &[] }
    }
    pub const fn minus(self, minus: &'static [Rect]) -> Area { Area { minus, ..self } }
    pub const fn leak_ok(self, leak_ok: &'static [(u8, i32, i32)]) -> Area { Area { leak_ok, ..self } }

    pub fn has(&self, x: i32, z: i32, l: u8) -> bool {
        self.rects.iter().any(|r| in_rect(r, x, z, l)) && !self.minus.iter().any(|r| in_rect(r, x, z, l))
    }
    /// the bot stands in it
    pub fn at(&self, w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| self.has(x, z, l)) }
}

/// Islands that aren't rectangles (a radius round an officer, a one-sided bound), as a tile test over a bounding
/// rect: none of their tiles may be reachable on foot from the mainland (every door open, no transports).
pub const ISLANDS: &[(&str, Rect, fn(i32, i32, u8) -> bool)] = &[
    ("role::on_karamja", (0, 2700, 3000, 2860, 3280), super::role::karamja_at),
    ("hunt::on_karamja", (0, 2700, 3000, 2860, 3280), super::hunt::karamja_at),
];

/// every module's boxes
pub const ALL: &[&[&Area]] = &[
    super::auto::hazeel::BOXES, super::auto::jungle::BOXES,
    super::ball::BOXES, super::biohazard::BOXES, super::elena::BOXES, super::haunted::BOXES, super::hunt::BOXES,
    super::manor::BOXES, super::mcannon::BOXES, super::fluffs::BOXES, super::squire::BOXES, super::prince::BOXES,
    super::priestperil::BOXES, super::sheepherder::BOXES, super::waterfall::BOXES, super::train::BOXES,
    super::death::BOXES, super::troll::BOXES,
];

/// the bot stands in some quest room or pocket box (a deliverer can't walk in: web walking has no path)
pub fn in_any_box(w: &World) -> bool { ALL.iter().flat_map(|g| g.iter()).any(|a| a.at(w)) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webwalk::{graph::Graph, pathfinder::can_travel};
    use std::collections::{HashMap, HashSet, VecDeque};

    const DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
    type Tile = (u8, i32, i32);

    fn levels(a: &Area) -> Vec<u8> {
        if a.rects.iter().any(|r| r.0 < 0) { (0..4).collect() } else {
            let mut v: Vec<u8> = a.rects.iter().map(|r| r.0 as u8).collect();
            v.sort();
            v.dedup();
            v
        }
    }
    /// the box's standable tiles
    fn tiles(g: &Graph, a: &Area) -> Vec<Tile> {
        let mut v = vec![];
        for l in levels(a) {
            for r in a.rects.iter().filter(|r| r.0 < 0 || r.0 as u8 == l) {
                for x in r.1..=r.2 {
                    for z in r.3..=r.4 {
                        if a.has(x, z, l) && g.map.standable(x, z, l) && !v.contains(&(l, x, z)) { v.push((l, x, z)); }
                    }
                }
            }
        }
        v
    }
    /// the box's components, closed doors as walls
    fn components(m: &dyn crate::webwalk::pathfinder::Flags, ts: &[Tile]) -> Vec<Vec<Tile>> {
        let set: HashSet<Tile> = ts.iter().copied().collect();
        let mut seen = HashSet::new();
        let mut out = vec![];
        for &t in ts {
            if !seen.insert(t) { continue; }
            let mut c = vec![t];
            let mut q = VecDeque::from([t]);
            while let Some((l, x, z)) = q.pop_front() {
                for (dx, dz) in DIRS {
                    let n = (l, x + dx, z + dz);
                    if set.contains(&n) && !seen.contains(&n) && can_travel(m, l, x, z, dx, dz, 0) {
                        seen.insert(n);
                        c.push(n);
                        q.push_back(n);
                    }
                }
            }
            out.push(c);
        }
        out
    }
    /// The map with every door open, the quest and special doors too (`AllOpen` opens only the in-place doors): their
    /// wall bits from doors.json, removed
    struct EveryDoorOpen { g: &'static Graph, mask: HashMap<Tile, u16> }
    impl EveryDoorOpen {
        fn load(g: &'static Graph) -> EveryDoorOpen {
            let t = std::fs::read_to_string(crate::webwalk::data_dir().join("doors.json")).expect("doors.json");
            let dj: Vec<serde_json::Value> = serde_json::from_str(&t).expect("doors.json");
            let i = |v: &serde_json::Value| v.as_i64().unwrap_or(0) as i32;
            let mut mask: HashMap<Tile, u16> = HashMap::new();
            for d in &dj {
                for b in d[8].as_array().into_iter().flatten() {
                    *mask.entry((i(&d[1]) as u8, i(&b[0]), i(&b[1]))).or_default() |= crate::webwalk::map::pack(b[2].as_u64().unwrap_or(0) as u32) & 0x1ff;
                }
            }
            EveryDoorOpen { g, mask }
        }
    }
    impl crate::webwalk::pathfinder::Flags for EveryDoorOpen {
        fn get(&self, x: i32, z: i32, level: u8) -> u32 {
            let p = self.g.map.packed(x, z, level);
            match self.mask.get(&(level, x, z)) {
                Some(m) if p != crate::webwalk::map::UNALLOCATED => crate::webwalk::map::expand(p & !m),
                _ => crate::webwalk::map::expand(p),
            }
        }
    }

    fn every_door_open(g: &'static Graph) -> &'static EveryDoorOpen {
        static O: std::sync::OnceLock<EveryDoorOpen> = std::sync::OnceLock::new();
        O.get_or_init(|| EveryDoorOpen::load(g))
    }

    /// The tiles a bot can get onto at all: from Lumbridge, every spell and jewelry landing and every box seed (quest
    /// teleports the graph doesn't have), on foot with every door open (a door's tile steps to any neighbour), and over
    /// every transport (requirements ignored). Underground and upper-floor map squares are mostly open "void" floor around the real rooms, standable
    /// in the collision but out of anyone's reach: those don't count as rooms, and a box edge into them doesn't leak.
    fn reachable(g: &'static Graph) -> &'static Vec<bool> {
        static R: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
        R.get_or_init(|| {
            let t0 = std::time::Instant::now();
            let m = &g.map;
            let open = every_door_open(g);
            let mut seen = vec![false; m.nodes()];
            let mut q: VecDeque<Tile> = VecDeque::new();
            let mut push = |seen: &mut Vec<bool>, q: &mut VecDeque<Tile>, t: Tile| {
                if let Some(n) = m.node(t.1, t.2, t.0) {
                    if !seen[n as usize] && m.standable(t.1, t.2, t.0) { seen[n as usize] = true; q.push_back(t); }
                }
            };
            // transports by approach tile
            let mut from: HashMap<Tile, Vec<(Tile, i32)>> = HashMap::new();
            for t in &g.transports {
                for e in &t.edges {
                    if t.anywhere { push(&mut seen, &mut q, e.to); continue; }
                    for l in 0..4u8 {
                        if t.level < 0 || t.level as u8 == l { from.entry((l, e.from.0, e.from.1)).or_default().push((e.to, t.radius)); }
                    }
                }
            }
            push(&mut seen, &mut q, (0, 3222, 3218));
            for a in ALL.iter().flat_map(|m| m.iter()) { for &s in a.seeds { push(&mut seen, &mut q, s); } }
            while let Some((l, x, z)) = q.pop_front() {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if can_travel(open, l, x, z, dx, dz, 0) { push(&mut seen, &mut q, (l, x + dx, z + dz)); }
                }
                if let Some(v) = from.get(&(l, x, z)) {
                    for &((tl, tx, tz), r) in v {
                        for ox in -r..=r { for oz in -r..=r { push(&mut seen, &mut q, (tl, tx + ox, tz + oz)); } }
                    }
                }
            }
            eprintln!("[boxes] reachable: {} tiles in {} ms", seen.iter().filter(|b| **b).count(), t0.elapsed().as_millis());
            seen
        })
    }
    fn real(g: &'static Graph, (l, x, z): Tile) -> bool { g.map.node(x, z, l).is_some_and(|n| reachable(g)[n as usize]) }
    /// a bot can get onto this component
    fn enterable(g: &'static Graph, c: &[Tile]) -> bool { c.iter().any(|&t| real(g, t)) }
    fn span(c: &[Tile]) -> String {
        let (x0, x1) = (c.iter().map(|t| t.1).min().unwrap(), c.iter().map(|t| t.1).max().unwrap());
        let (z0, z1) = (c.iter().map(|t| t.2).min().unwrap(), c.iter().map(|t| t.2).max().unwrap());
        format!("{} tiles on level {}, x {x0}..{x1} z {z0}..{z1}, e.g. {},{}", c.len(), c[0].0, c[0].1, c[0].2)
    }

    /// What's wrong with one box (empty: it passes)
    fn check(g: &'static Graph, a: &Area) -> Vec<String> {
        let mut bad = vec![];
        let ts = tiles(g, a);
        if ts.is_empty() { return vec!["no standable tiles".into()]; }
        // without a seed, a box no graph transport reaches (a quest pocket) would pass unchecked
        if a.seeds.is_empty() { bad.push("no seed tile".into()); }
        for &(l, x, z) in a.seeds {
            if !a.has(x, z, l) { bad.push(format!("seed {l},{x},{z} is outside the box")); }
            else if !g.map.standable(x, z, l) {
                let near = ts.iter().filter(|t| t.0 == l && real(g, **t)).min_by_key(|t| (t.1 - x).abs().max((t.2 - z).abs()));
                bad.push(format!("seed {l},{x},{z} isn't standable (nearest: {near:?})"));
            }
        }
        // leak: an in-box tile with a step to an out-of-box tile
        let mut leaks = vec![];
        for &(l, x, z) in &ts {
            if a.leak_ok.contains(&(l, x, z)) { continue; }
            for (dx, dz) in DIRS {
                let (nx, nz) = (x + dx, z + dz);
                if !a.has(nx, nz, l) && real(g, (l, nx, nz)) && real(g, (l, x, z)) && can_travel(&g.map, l, x, z, dx, dz, 0) {
                    leaks.push(format!("{l},{x},{z}→{nx},{nz}"));
                    break;
                }
            }
        }
        if !leaks.is_empty() {
            let n = leaks.len();
            leaks.truncate(if std::env::var("FULL").is_ok() { 1000 } else { 8 });
            bad.push(format!("its edge cuts open floor at {n} tiles: {}", leaks.join(" ")));
        }
        // Room: doors closed; Region: every door open (its rooms join through their doors)
        let cs = match a.kind { Kind::Room => components(&g.map, &ts), Kind::Region(_) => components(every_door_open(g), &ts) };
        // per level, the component(s) holding a seed (else the largest one a bot can enter)
        let mut main: HashMap<u8, Vec<usize>> = HashMap::new();
        for (i, c) in cs.iter().enumerate() {
            if a.seeds.iter().any(|s| c.contains(s)) { main.entry(c[0].0).or_default().push(i); }
        }
        for (l, v) in &main {
            if a.kind == Kind::Room && v.len() > 1 {
                bad.push(format!("seeds in {} rooms on level {l}: {}", v.len(), v.iter().map(|&i| span(&cs[i])).collect::<Vec<_>>().join(" | ")));
            }
        }
        for (i, c) in cs.iter().enumerate() {
            let l = c[0].0;
            let m = main.entry(l).or_insert_with(|| {
                vec![(0..cs.len()).filter(|&k| cs[k][0].0 == l).max_by_key(|&k| (enterable(g, &cs[k]), cs[k].len())).unwrap()]
            });
            if !m.contains(&i) && enterable(g, c) {
                bad.push(format!("{}: {}", match a.kind { Kind::Room => "a second room", Kind::Region(_) => "not joined to its seeds by doors" }, span(c)));
            }
        }
        bad
    }

    fn graph() -> Option<&'static Graph> {
        let g = crate::webwalk::graph();
        if g.is_none() { eprintln!("SKIPPED: no webwalk data (scripts/gen-webwalk.sh)"); }
        g
    }

    #[test]
    fn every_box_is_its_room() {
        let Some(g) = graph() else { return };
        let mut fails = vec![];
        let mut names = HashSet::new();
        for a in ALL.iter().flat_map(|m| m.iter()) {
            assert!(names.insert(a.name), "{} registered twice", a.name);
            for b in check(g, a) { fails.push(format!("{}: {b}", a.name)); }
        }
        eprintln!("{} boxes checked", names.len());
        assert!(fails.is_empty(), "{} problems:\n{}", fails.len(), fails.join("\n"));
    }

    /// Draw one box and its surroundings (debug): `BOX=elena::in_west [LEVEL=0] [MARGIN=4] cargo test --release -p swarm
    /// --lib quest::boxes::tests::draw -- --ignored --nocapture`. Inside the box: a letter per component (A = the seeds'
    /// or the largest), `-` a component nobody can enter, `#` not standable, `S` a seed. Outside: `+` the seeds' room (doors closed), `.` standable, `,` standable but unreachable (void), ` ` not.
    /// `D` marks a door's tile. A tile's letter is lower case where its edge leaks. `|` and `-` between tiles: a wall
    /// (COMPACT=1 leaves them out).
    #[test]
    #[ignore]
    fn draw() {
        let Some(g) = graph() else { return };
        let name = std::env::var("BOX").unwrap_or_default();
        let Some(a) = ALL.iter().flat_map(|m| m.iter()).find(|a| a.name == name) else { panic!("no box {name:?}") };
        let m: i32 = std::env::var("MARGIN").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
        // COMPACT=1: one character per tile, no walls (big regions)
        let compact = std::env::var("COMPACT").is_ok();
        let only: Option<u8> = std::env::var("LEVEL").ok().and_then(|v| v.parse().ok());
        let ts = tiles(g, a);
        let mut cs = match a.kind { Kind::Room => components(&g.map, &ts), Kind::Region(_) => components(every_door_open(g), &ts) };
        cs.sort_by_key(|c| (!a.seeds.iter().any(|s| c.contains(s)), std::cmp::Reverse(c.len())));
        let mut label: HashMap<Tile, char> = HashMap::new();
        let mut next = b'A';
        for c in &cs {
            let ch = if enterable(g, c) { let ch = next as char; next = if next == b'Z' { b'A' } else { next + 1 }; ch } else { '-' };
            for t in c { label.insert(*t, ch); }
        }
        let doors: HashSet<Tile> = g.doors.iter().map(|d| (d.level, d.x, d.z)).collect();
        for l in levels(a) {
            if only.is_some_and(|o| o != l) { continue; }
            let rs: Vec<_> = a.rects.iter().filter(|r| r.0 < 0 || r.0 as u8 == l).collect();
            let (x0, x1) = (rs.iter().map(|r| r.1).min().unwrap() - m, rs.iter().map(|r| r.2).max().unwrap() + m);
            let (z0, z1) = (rs.iter().map(|r| r.3).min().unwrap() - m, rs.iter().map(|r| r.4).max().unwrap() + m);
            println!("{} level {l}: x {x0}..{x1} (left to right), z {z1}..{z0} (top to bottom)", a.name);
            // outside the box, what the seeds' room reaches with the doors closed (within the drawing): `+`
            let mut room: HashSet<(i32, i32)> = HashSet::new();
            let mut q: VecDeque<(i32, i32)> = cs.first().map(|c| c.iter().filter(|t| t.0 == l).map(|t| (t.1, t.2)).collect()).unwrap_or_default();
            room.extend(q.iter().copied());
            while let Some((x, z)) = q.pop_front() {
                for (dx, dz) in DIRS {
                    let n = (x + dx, z + dz);
                    if n.0 < x0 || n.0 > x1 || n.1 < z0 || n.1 > z1 || room.contains(&n) || !g.map.standable(n.0, n.1, l) { continue; }
                    if can_travel(&g.map, l, x, z, dx, dz, 0) { room.insert(n); q.push_back(n); }
                }
            }
            let mut head = String::from("     ");
            for x in x0..=x1 { head.push_str(&format!("{} ", x % 10)); }
            if !compact { println!("{head}"); }
            for z in (z0..=z1).rev() {
                let mut row = format!("{z} ");
                let mut under = String::from("     ");
                for x in x0..=x1 {
                    let sx = g.map.standable(x, z, l);
                    under.push(if !sx || !g.map.standable(x, z - 1, l) { ' ' } else if can_travel(&g.map, l, x, z, 0, -1, 0) { ' ' } else { '-' });
                    under.push(' ');
                    let inb = a.has(x, z, l);
                    let ch = if doors.contains(&(l, x, z)) { 'D' }
                        else if inb && a.seeds.contains(&(l, x, z)) { 'S' }
                        else if inb { match label.get(&(l, x, z)) {
                            Some(&c) => {
                                let leaks = DIRS.iter().any(|&(dx, dz)| !a.has(x + dx, z + dz, l) && real(g, (l, x + dx, z + dz)) && real(g, (l, x, z)) && can_travel(&g.map, l, x, z, dx, dz, 0));
                                if leaks { c.to_ascii_lowercase() } else { c }
                            }
                            None => '#',
                        } }
                        else if room.contains(&(x, z)) { '+' } else if real(g, (l, x, z)) { '.' } else if g.map.standable(x, z, l) { ',' } else { ' ' };
                    row.push(ch);
                    if !compact { row.push(if !sx || !g.map.standable(x + 1, z, l) { ' ' } else if can_travel(&g.map, l, x, z, 1, 0, 0) { ' ' } else { '|' }); }
                }
                println!("{row}");
                if !compact { println!("{under}"); }
            }
        }
    }

    /// the tiles reachable on foot from Lumbridge: every door open, no transports
    fn on_foot(g: &'static Graph) -> &'static Vec<bool> {
        static R: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
        R.get_or_init(|| {
            let (m, open) = (&g.map, every_door_open(g));
            let mut seen = vec![false; m.nodes()];
            let start = (3222, 3218);
            seen[m.node(start.0, start.1, 0).unwrap() as usize] = true;
            let mut q = VecDeque::from([start]);
            while let Some((x, z)) = q.pop_front() {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let Some(n) = m.node(x + dx, z + dz, 0) else { continue };
                    if !seen[n as usize] && m.standable(x + dx, z + dz, 0) && can_travel(open, 0, x, z, dx, dz, 0) {
                        seen[n as usize] = true;
                        q.push_back((x + dx, z + dz));
                    }
                }
            }
            seen
        })
    }

    #[test]
    fn islands_are_off_the_mainland() {
        let Some(g) = graph() else { return };
        let foot = on_foot(g);
        let mut fails = vec![];
        for (name, r, at) in ISLANDS {
            let l = r.0 as u8;
            let mut v = vec![];
            for x in r.1..=r.2 { for z in r.3..=r.4 {
                if at(x, z, l) && g.map.node(x, z, l).is_some_and(|n| foot[n as usize]) { v.push(format!("{x},{z}")); }
            } }
            if !v.is_empty() { fails.push(format!("{name}: {} mainland tiles, e.g. {}", v.len(), v.iter().take(8).cloned().collect::<Vec<_>>().join(" "))); }
        }
        // recovery::on_karamja: within 40 of each boat spot's customs officer (bots/data/routes.json)
        let spots = crate::recovery::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/routes.json"));
        for b in spots.iter().filter_map(|s| s.boat.as_ref()) {
            let (ox, oz) = b.officer;
            let n = (ox - 40..=ox + 40).flat_map(|x| (oz - 40..=oz + 40).map(move |z| (x, z)))
                .filter(|&(x, z)| g.map.node(x, z, 0).is_some_and(|n| foot[n as usize])).count();
            if n > 0 { fails.push(format!("recovery::on_karamja: {n} mainland tiles within 40 of the officer at {ox},{oz}")); }
        }
        // the predicate before 9496c3f (no x bound) took in Mudskipper Point
        let old = |x: i32, z: i32, l: u8| l == 0 && z > 2880 && z < 3200 && x < 2990;
        assert!((2700..=3000).any(|x| (2860..=3280).any(|z| old(x, z, 0) && g.map.node(x, z, 0).is_some_and(|n| foot[n as usize]))), "the old Karamja test passes");
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }

    /// position helpers that aren't boxes, and why
    const NOT_BOXES: &[(&str, &str)] = &[
        ("ball::in_property", "a union of registered boxes"),
        ("biohazard::in_pocket", "a union of registered boxes"),
        ("biohazard::in_west", "a union of registered boxes"),
        ("elena::in_pocket", "a union of registered boxes"),
        ("death::in_pocket", "a union of registered boxes"),
        ("troll::in_pocket", "a union of registered boxes (troll::spot)"),
        ("troll::in_corridor", "a split of the registered LOWER box (troll::spot) by tile row, beside troll::east_of_rocks"),
        ("priestperil::in_pocket", "a union of registered boxes (area())"),
        ("waterfall::in_pocket", "a union of registered boxes"),
        ("drunkmonk::in_cave", "any underground tile (z >= 6400)"),
        ("fortress::in_fortress", "the fortress's no-go box for zone(), whose rooms are tile lists"),
        ("sheepherder::in_gate_zone", "the content's pen gate zone, where a prod jumps a sheep in"),
        ("waterfall::in_throw_zone", "the content's inzone for Hudon and the rope"),
        ("waterfall::on_south_door_tile", "one tile"),
        ("role::on_ernest", "not a position"),
    ];

    /// every `in_*` / `on_*` / `at_*` position helper in quest/ is a registered box or island, or listed in NOT_BOXES
    #[test]
    fn every_box_is_registered() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/quest");
        let mut names: Vec<&str> = ALL.iter().flat_map(|m| m.iter()).map(|a| a.name).collect();
        names.extend(ISLANDS.iter().map(|i| i.0));
        names.extend(NOT_BOXES.iter().map(|n| n.0));
        let (mut missing, mut seen) = (vec![], 0);
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            let module = path.file_stem().unwrap().to_string_lossy().to_string();
            if module == "boxes" { continue; }
            let src = std::fs::read_to_string(&path).unwrap();
            for line in src.lines() {
                let Some(i) = line.find("fn ") else { continue };
                let rest = &line[i + 3..];
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if !(name.starts_with("in_") || name.starts_with("on_") || name.starts_with("at_")) { continue; }
                // a position test: takes the World or a tile
                if !(rest.contains("(w: &World") || rest.contains("(x: i32, z: i32")) { continue; }
                seen += 1;
                let ok = names.iter().any(|n| n.starts_with(&format!("{module}::")) && n.ends_with(&format!("::{name}")));
                if !ok { missing.push(format!("{module}::{name}")); }
            }
        }
        assert!(seen > 40, "only {seen} position helpers found: the scan is broken");
        assert!(missing.is_empty(), "unregistered position helpers (add an Area to the module's BOXES, or a reason to NOT_BOXES): {missing:?}");
    }

    /// Suggest a box (debug): `BOX=elena::in_wood cargo test --release -p swarm --lib quest::boxes::tests::fit --
    /// --ignored --nocapture` floods from the box's seeds over the map (a Room with the doors closed, a Region with every
    /// door open, each level on its own) and prints rects covering that flood and no other reachable tile: per row the
    /// flood's runs, gaps of tiles nobody reaches bridged, equal runs on consecutive rows merged.
    #[test]
    #[ignore]
    fn fit() {
        let Some(g) = graph() else { return };
        let name = std::env::var("BOX").unwrap_or_default();
        let Some(a) = ALL.iter().flat_map(|m| m.iter()).find(|a| a.name == name) else { panic!("no box {name:?}") };
        // CLOSED=1: doors closed for a region too
        let closed = a.kind == Kind::Room || std::env::var("CLOSED").is_ok();
        let flags: &dyn crate::webwalk::pathfinder::Flags = if closed { &g.map } else { every_door_open(g) };
        let mut flood: HashSet<Tile> = a.seeds.iter().copied().collect();
        let mut q: VecDeque<Tile> = flood.iter().copied().collect();
        while let Some((l, x, z)) = q.pop_front() {
            if flood.len() > 20000 { println!("over 20000 tiles: not a closed area"); return; }
            for (dx, dz) in DIRS {
                let n = (l, x + dx, z + dz);
                if !flood.contains(&n) && g.map.standable(n.1, n.2, l) && can_travel(flags, l, x, z, dx, dz, 0) { flood.insert(n); q.push_back(n); }
            }
        }
        println!("{}: {} tiles", a.name, flood.len());
        let mut levels: Vec<u8> = flood.iter().map(|t| t.0).collect();
        levels.sort();
        levels.dedup();
        for l in levels {
            let zs: Vec<i32> = { let mut v: Vec<i32> = flood.iter().filter(|t| t.0 == l).map(|t| t.2).collect(); v.sort(); v.dedup(); v };
            let mut rows: Vec<(i32, Vec<(i32, i32)>)> = vec![];
            for z in zs {
                let mut xs: Vec<i32> = flood.iter().filter(|t| t.0 == l && t.2 == z).map(|t| t.1).collect();
                xs.sort();
                let mut runs: Vec<(i32, i32)> = vec![];
                for x in xs {
                    match runs.last_mut() {
                        // bridge a gap when nothing in it is a reachable tile of another area
                        Some(r) if (r.1 + 1..x).all(|gx| !real(g, (l, gx, z))) => r.1 = x,
                        _ => runs.push((x, x)),
                    }
                }
                rows.push((z, runs));
            }
            let mut rects: Vec<Rect> = vec![];
            let mut open: Vec<Rect> = vec![];
            for (z, runs) in rows {
                let mut next = vec![];
                for (x0, x1) in runs {
                    if let Some(i) = open.iter().position(|r| r.1 == x0 && r.2 == x1 && r.4 == z - 1) {
                        let mut r = open.remove(i);
                        r.4 = z;
                        next.push(r);
                    } else { next.push((l as i8, x0, x1, z, z)); }
                }
                rects.extend(open.drain(..));
                open = next;
            }
            rects.extend(open);
            println!("level {l}: {} rects", rects.len());
            println!("{}", rects.iter().map(|r| format!("({}, {}, {}, {}, {})", r.0, r.1, r.2, r.3, r.4)).collect::<Vec<_>>().join(", "));
        }
    }

    /// the three boxes that broke live must fail the check
    #[test]
    fn old_boxes_fail() {
        let Some(g) = graph() else { return };
        let old = [
            Area::room("old elena::in_bravek_room", &[(0, 2530, 2539, 3309, 3319)], &[(0, 2536, 3314)]),
            Area::region("old waterfall::in_dungeon", &[(0, 2555, 2615, 9850, 9925)], &[(0, 2575, 9861)], "rooms"),
            Area::room("old elena::in_rehnisons", &[(0, 2525, 2535, 3329, 3336)], &[(0, 2531, 3333)]),
        ];
        for a in &old {
            let bad = check(g, a);
            eprintln!("{}: {bad:?}", a.name);
            assert!(!bad.is_empty(), "{} passes", a.name);
        }
    }
}
