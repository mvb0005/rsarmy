//! Everything the renderer walks over besides plain tiles: doors (opened in place by their op), transports (loc
//! ops such as stairs and ladders, boats, teleport spells, jewelry; `transports.json` from gen-webwalk.mts), the
//! danger layer (hostile spawns, planning no-go boxes, the wilderness) and what a bot can use (`Caps`).
use std::collections::HashMap;
use std::path::Path;

use super::map::{expand, pack, Map};
use super::pathfinder::Flags;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorKind { Door, Special }

#[derive(Clone, Debug)]
pub struct Door { pub id: u16, pub level: u8, pub x: i32, pub z: i32, pub kind: DoorKind }

#[derive(Clone, Debug, Default)]
pub struct Req {
    /// (stat id, level)
    pub stat: Vec<(u8, u8)>,
    /// (varp id, minimum value, transmitted to the client: a bot can only know transmitted varps)
    pub varp: Vec<(u16, i32, bool)>,
    /// (obj, count) carried
    pub items: Vec<(u16, u32)>,
    /// carry any one of these (jewelry charge stages)
    pub any_of: Vec<u16>,
    pub magic: u8,
    pub runes: Vec<(u16, u32)>,
    pub coins: u32,
}

#[derive(Clone, Debug)]
pub enum Act {
    /// op a loc from the approach tile (stairs, ladders, trapdoors, walk-through doors), or use an item on it
    /// (`use_obj`: a talisman on its ruins)
    Loc { id: u16, x: i32, z: i32, op: u8, use_obj: Option<u16> },
    /// talk to the sailor, pick the choices (fare, sail), get off the deck by the plank
    Boat { npc: u16, choices: Vec<String>, deck: (u8, i32, i32), plank: (u16, i32, i32) },
    /// a teleport spell: one IF_BUTTON on the spellbook
    Spell { button: u16 },
    /// rub a carried item (opheld) and pick the place
    Item { objs: Vec<u16>, op: u8, choices: Vec<String> },
}

#[derive(Clone, Debug)]
pub struct TEdge { pub from: (i32, i32), pub to: (u8, i32, i32) }

#[derive(Clone, Debug)]
pub struct Transport {
    pub id: String,
    pub name: String,
    /// level of the approach tiles (-1: anywhere)
    pub level: i8,
    pub edges: Vec<TEdge>,
    /// ticks from the op being read to the first click that counts at the landing
    pub ticks: u32,
    /// the landing is within this many tiles of `to` (map_findsquare)
    pub radius: i32,
    /// usable from any tile (spells, jewelry): the renderer only uses them at the start of a trip
    pub anywhere: bool,
    pub act: Act,
    pub req: Req,
    /// what using it spends besides coins: (obj, count); count 0 = one charge of `obj`'s value
    pub consume: Vec<(u16, u32)>,
    pub coins: u32,
}

/// Hitpoints level below which a bot is fragile (danger cost, no-go boxes, risk cap)
pub const FRAGILE_HP: u8 = 25;

/// What a bot can use (from its World): checked against transport requirements, and hashed into the cache key.
#[derive(Clone, Debug, Default)]
pub struct Caps {
    pub coins: u32,
    pub items: HashMap<u16, u32>,
    pub levels: HashMap<u8, u8>,
    pub varps: HashMap<u16, i32>,
    /// the bot's combat level is low: hostile spawns and the no-go boxes apply
    pub fragile: bool,
    /// minimum travel (the RC army, user 2026-11-17): no soft danger cost and no risk cap; the no-go boxes stay
    pub fast: bool,
}

impl Caps {
    pub fn level(&self, stat: u8) -> u8 { self.levels.get(&stat).copied().unwrap_or(1) }
    pub fn has(&self, obj: u16, n: u32) -> bool { self.items.get(&obj).copied().unwrap_or(0) >= n }
    /// Requirements a transport needs to be usable at all (fares are checked cumulatively by the renderer)
    pub fn meets(&self, r: &Req) -> bool {
        r.stat.iter().all(|(s, l)| self.level(*s) >= *l)
            && r.varp.iter().all(|(v, min, tx)| *tx && self.varps.get(v).copied().unwrap_or(0) >= *min)
            && r.items.iter().all(|(o, n)| self.has(*o, *n))
            && (r.any_of.is_empty() || r.any_of.iter().any(|o| self.has(*o, 1)))
            && self.level(MAGIC) >= r.magic
            && r.runes.iter().all(|(o, n)| self.has(*o, *n))
    }
    /// From the bot's world model: inventory (coins, runes, jewelry, keys), levels, transmitted varps.
    pub fn of(w: &crate::world::World) -> Caps {
        let mut items: HashMap<u16, u32> = HashMap::new();
        for (o, n) in w.inv.slots.iter().flatten() { *items.entry(*o).or_default() += *n; }
        let levels = w.stats.iter().map(|(s, (_, l))| (*s, *l)).collect();
        let varps = w.varps.clone();
        // fragile = few hitpoints (user, 2026-11-18): a bot with FRAGILE_HP or more survives running past hostiles (dark
        // wizards, palace guards), whatever its attack level. The old rule (combat < 40) kept the combat family (hp 29-38,
        // combat ~30-37) out of the Varrock palace and away from Captain Rovin: Demon Slayer couldn't be walked.
        // WEBWALK_STURDY=1 (tests: A/B against the old routes on the same paths) ignores the danger layer
        // the BASE hitpoints level: the current one drops with every hit, and a Steel knocked to 22 hp mid-trip turned
        // fragile and lost its route home (The Knight's Sword, Catherby, 2026-11-18)
        let fragile = crate::duel::base_level(w.xp(3)) < FRAGILE_HP && std::env::var("WEBWALK_STURDY").is_err();
        Caps { coins: items.get(&crate::ids::COINS).copied().unwrap_or(0), items, levels, varps, fragile, fast: false }
    }
}

pub const MAGIC: u8 = 6;

/// Hostile spawns (bots/data/danger.json from gen-fleet-sites.py: [x, z, reach, npc], level 0) counted per tile, plus
/// planning no-go boxes and the wilderness.
pub struct Danger {
    count: HashMap<(i32, i32), Box<[u8; 4096]>>,
    avoid: Vec<(i32, i32, i32, i32)>,
}

/// No-go boxes for low-level bots (copied from gen-routes.mts AVOID, with its sources): dark wizards south of Varrock,
/// highwaymen on the tower → air ruins road, Al Kharid mine scorpions, giant spiders, dark/brown bears, the aggressive
/// black knights, and the whole wilderness (z ≥ 3520 on the surface: no route crosses the ditch).
/// The brown bear (3230,3500) is penned in a pit (x 3225-3234, z 3498-3505; every other tile of its old 29×29 box is
/// reachable from it only by a ladder), so its box is the pit ±1. The old box covered the Varrock palace kitchen and
/// made Demon Slayer unwalkable for fragile bots (2026-11-18).
pub const AVOID: [(i32, i32, i32, i32); 8] = [(3205, 3348, 3250, 3392), (2990, 3260, 3027, 3297), (3279, 3266, 3318, 3327),
    (3134, 3467, 3160, 3493), (3141, 3498, 3172, 3523), (3224, 3497, 3235, 3506), (3007, 3490, 3043, 3532), (2940, 3520, 3400, 3967)];

impl Danger {
    pub fn load(path: &Path) -> Danger {
        let mut count: HashMap<(i32, i32), Box<[u8; 4096]>> = HashMap::new();
        let v: Vec<[i32; 4]> = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        for [sx, sz, r, _] in v {
            for x in sx - r..=sx + r {
                for z in sz - r..=sz + r {
                    let sq = count.entry((x >> 6, z >> 6)).or_insert_with(|| Box::new([0; 4096]));
                    let c = &mut sq[(((x & 63) << 6) | (z & 63)) as usize];
                    *c = c.saturating_add(1);
                }
            }
        }
        Danger { count, avoid: AVOID.to_vec() }
    }
    /// hostile spawns whose reach covers this tile (level 0 only: the spawn table is level 0)
    #[inline]
    pub fn spawns(&self, level: u8, x: i32, z: i32) -> u8 {
        if level != 0 { return 0; }
        self.count.get(&(x >> 6, z >> 6)).map(|sq| sq[(((x & 63) << 6) | (z & 63)) as usize]).unwrap_or(0)
    }
    /// inside a planning no-go box (surface, level 0)
    #[inline]
    pub fn no_go(&self, level: u8, x: i32, z: i32) -> bool {
        level == 0 && z < 6400 && self.avoid.iter().any(|(x0, z0, x1, z1)| x >= *x0 && x <= *x1 && z >= *z0 && z <= *z1)
    }
}

pub struct Graph {
    pub map: Map,
    pub doors: Vec<Door>,
    /// per tile: the packed bits of in-place doors (open state = flags & !mask)
    door_mask: HashMap<(u8, i32, i32), u16>,
    /// per tile: the in-place doors with bits there
    door_at: HashMap<(u8, i32, i32), Vec<u32>>,
    /// (door, tile) → that door's own packed bits there (removed when it opens)
    bits_of: HashMap<(u32, u8, i32, i32), u16>,
    /// (door, tile) → bits its open variant adds (gen-webwalk.mts simulates the door script)
    added_of: HashMap<(u32, u8, i32, i32), u16>,
    pub transports: Vec<Transport>,
    /// approach tile → (transport, edge)
    from_index: HashMap<(u8, i32, i32), Vec<(u32, u32)>>,
    pub anywhere: Vec<u32>,
    pub prices: HashMap<u16, u32>,
    pub danger: Danger,
    /// the export this graph came from (meta.json: engine/content SHAs, generated time)
    pub version: String,
    /// interactive locs (locs.json): (level, x, z) → [(id, width, length, angle, shape, forceapproach)]
    pub locs: HashMap<(u8, i32, i32), Vec<(u16, i32, i32, i32, i32, i32)>>,
}

/// The map with some doors open (their bits removed): what the server sees once the bot has opened them.
pub struct Open<'a> { pub g: &'a Graph, pub doors: &'a [u32] }
impl Flags for Open<'_> {
    #[inline]
    fn get(&self, x: i32, z: i32, level: u8) -> u32 {
        let p = self.g.map.packed(x, z, level);
        let mut f = expand(p);
        if let Some(ds) = self.g.door_at.get(&(level, x, z)) {
            for d in ds { if self.doors.contains(d) { f = expand((pack(f) & !self.g.door_bits(*d, level, x, z)) | self.g.door_added(*d, level, x, z)); } }
        }
        f
    }
}
/// The map with every in-place door open: used to find steps that need a door
pub struct AllOpen<'a> { pub g: &'a Graph }
impl Flags for AllOpen<'_> {
    #[inline]
    fn get(&self, x: i32, z: i32, level: u8) -> u32 {
        let p = self.g.map.packed(x, z, level);
        match self.g.door_mask.get(&(level, x, z)) { Some(m) if p != super::map::UNALLOCATED => expand(p & !m), _ => expand(p) }
    }
}

impl Graph {
    pub fn load(dir: &Path) -> anyhow::Result<Graph> {
        let t0 = std::time::Instant::now();
        let map = Map::load(&dir.join("collision.bin"))?;
        let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("meta.json"))?)?;
        // the render cache keys on this: same engine + content + generator → same graph
        let short = |k: &str| meta[k].as_str().unwrap_or("?").get(..10).unwrap_or("?").to_string();
        // + the renderer's own semantics (bump RENDER_VERSION when what a render means changes: cached renders of the
        // old meaning are dropped, 2026-11-17: renders ending where an older arrival rule said "arrived" were joined)
        let version = format!("{}/{}/g{}/r{}", short("content"), short("engine"), meta["gen"].as_u64().unwrap_or(0), super::render::RENDER_VERSION);
        // stale data: warn loudly, don't refuse (a peer's content commit must not stop every Travel); the maps rarely change
        let head = |repo: &str| std::process::Command::new("git").args(["-C", repo, "rev-parse", "HEAD"]).output().ok()
            .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        for repo in ["server/content", concat!(env!("CARGO_MANIFEST_DIR"), "/../../../server/content")] {
            if let Some(h) = head(repo) {
                if meta["content"].as_str() != Some(h.as_str()) {
                    eprintln!("[webwalk] WARNING: map data is from content {} but server/content is at {}: re-run scripts/gen-webwalk.sh", short("content"), h.get(..10).unwrap_or(&h));
                }
                break;
            }
        }
        let dj: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(dir.join("doors.json"))?)?;
        let i = |v: &serde_json::Value| v.as_i64().unwrap_or(0) as i32;
        let mut doors = vec![];
        let mut door_mask: HashMap<(u8, i32, i32), u16> = HashMap::new();
        let mut door_at: HashMap<(u8, i32, i32), Vec<u32>> = HashMap::new();
        let mut bits_of: HashMap<(u32, u8, i32, i32), u16> = HashMap::new();
        let mut added_of: HashMap<(u32, u8, i32, i32), u16> = HashMap::new();
        for d in &dj {
            let kind = if d[6].as_str() == Some("door") { DoorKind::Door } else { DoorKind::Special };
            let k = doors.len() as u32;
            let level = i(&d[1]) as u8;
            doors.push(Door { id: i(&d[0]) as u16, level, x: i(&d[2]), z: i(&d[3]), kind });
            if kind != DoorKind::Door { continue; }
            for b in d[8].as_array().into_iter().flatten() {
                let (x, z, bits) = (i(&b[0]), i(&b[1]), b[2].as_u64().unwrap_or(0) as u32);
                let pb = pack(bits) & 0x1ff; // wall + loc bits only
                *door_mask.entry((level, x, z)).or_default() |= pb;
                door_at.entry((level, x, z)).or_default().push(k);
                bits_of.insert((k, level, x, z), pb);
            }
            for b in d[9].as_array().into_iter().flatten() {
                let (x, z, bits) = (i(&b[0]), i(&b[1]), b[2].as_u64().unwrap_or(0) as u32);
                let pb = pack(bits) & 0x7ff;
                if pb == 0 { continue; }
                added_of.insert((k, level, x, z), pb);
                let v = door_at.entry((level, x, z)).or_default();
                if !v.contains(&k) { v.push(k); }
            }
        }
        let tj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("transports.json"))?)?;
        let mut transports = vec![];
        let mut from_index: HashMap<(u8, i32, i32), Vec<(u32, u32)>> = HashMap::new();
        let mut anywhere = vec![];
        let strs = |v: &serde_json::Value| v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default();
        for t in tj["transports"].as_array().into_iter().flatten() {
            let r = &t["req"];
            let stat_id = |n: &str| STATS.iter().position(|s| *s == n).map(|p| p as u8);
            let req = Req {
                stat: r["stat"].as_array().into_iter().flatten().filter_map(|s| Some((stat_id(s[0].as_str()?)?, s[1].as_u64()? as u8))).collect(),
                varp: r["varp"].as_array().into_iter().flatten().map(|v| (i(&v[1]) as u16, i(&v[2]), v[3].as_bool().unwrap_or(false))).collect(),
                items: r["items"].as_array().into_iter().flatten().map(|v| (i(&v[0]) as u16, i(&v[1]) as u32)).collect(),
                any_of: r["anyOf"].as_array().into_iter().flatten().map(|v| i(v) as u16).collect(),
                magic: r["magic"].as_u64().unwrap_or(0) as u8,
                runes: r["runes"].as_array().into_iter().flatten().map(|v| (i(&v[0]) as u16, i(&v[1]) as u32)).collect(),
                coins: r["coins"].as_u64().unwrap_or(0) as u32,
            };
            let act = if let Some(l) = t["loc"].as_array() { Act::Loc { id: i(&l[0]) as u16, x: i(&l[1]), z: i(&l[2]), op: i(&l[3]) as u8, use_obj: t["useobj"].as_u64().map(|o| o as u16) } }
                else if let Some(n) = t["npc"].as_array() {
                    let (d, p) = (&t["deck"], &t["plank"]);
                    Act::Boat { npc: i(&n[0]) as u16, choices: strs(&t["choices"]), deck: (i(&d[0]) as u8, i(&d[1]), i(&d[2])), plank: (i(&p[0]) as u16, i(&p[1]), i(&p[2])) }
                } else if let Some(b) = t["button"].as_u64() { Act::Spell { button: b as u16 } }
                else if let Some(h) = t["opheld"].as_array() { Act::Item { objs: h[0].as_array().into_iter().flatten().map(|o| i(o) as u16).collect(), op: i(&h[1]) as u8, choices: strs(&t["choices"]) } }
                else { continue };
            let edges: Vec<TEdge> = t["edges"].as_array().into_iter().flatten().map(|e| TEdge { from: (i(&e[0]), i(&e[1])), to: (i(&e[2]) as u8, i(&e[3]), i(&e[4])) }).collect();
            let k = transports.len() as u32;
            let level = t["level"].as_i64().unwrap_or(0) as i8;
            let any = t["anywhere"].as_bool().unwrap_or(false);
            if any { anywhere.push(k); } else {
                for (ei, e) in edges.iter().enumerate() { from_index.entry((level as u8, e.from.0, e.from.1)).or_default().push((k, ei as u32)); }
            }
            transports.push(Transport {
                id: t["id"].as_str().unwrap_or("").into(), name: t["name"].as_str().unwrap_or("").into(), level, edges,
                ticks: t["ticks"].as_u64().unwrap_or(2) as u32, radius: i(&t["radius"]), anywhere: any, act, req,
                consume: t["consume"].as_array().into_iter().flatten().map(|v| (i(&v[0]) as u16, i(&v[1]) as u32)).collect(),
                coins: t["coins"].as_u64().unwrap_or(0) as u32,
            });
        }
        let prices = tj["prices"].as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_u64()? as u32))).collect()).unwrap_or_default();
        let danger_path = dir.join("../danger.json");
        let danger = Danger::load(&danger_path);
        // locs.json (gen-webwalk v5): absent in older exports, then loc steps travel near the tile as before
        let mut locs: HashMap<(u8, i32, i32), Vec<(u16, i32, i32, i32, i32, i32)>> = HashMap::new();
        if let Ok(t) = std::fs::read_to_string(dir.join("locs.json")) {
            let v: Vec<[i32; 9]> = serde_json::from_str(&t).unwrap_or_default();
            for [id, l, x, z, w, h, a, s, fa] in v { locs.entry((l as u8, x, z)).or_default().push((id as u16, w, h, a, s, fa)); }
        }
        let g = Graph { map, doors, door_mask, door_at, bits_of, added_of, transports, from_index, anywhere, prices, danger, version, locs };
        eprintln!("[webwalk] graph {} loaded in {:.2} s: {} zones, {} doors, {} transports", g.version, t0.elapsed().as_secs_f32(), g.map.zones, g.doors.len(), g.transports.len());
        Ok(g)
    }

    /// the packed bits door `d` sets on (level, x, z)
    pub fn door_bits(&self, d: u32, level: u8, x: i32, z: i32) -> u16 { self.bits_of.get(&(d, level, x, z)).copied().unwrap_or(0) }
    /// the packed bits door `d`'s open variant adds on (level, x, z)
    pub fn door_added(&self, d: u32, level: u8, x: i32, z: i32) -> u16 { self.added_of.get(&(d, level, x, z)).copied().unwrap_or(0) }
    /// would door `d`, once open, stand on this tile (so a bot can't wait there for it)?
    pub fn blocked_when_open(&self, d: u32, level: u8, x: i32, z: i32) -> bool { self.door_added(d, level, x, z) & 0x700 != 0 }
    /// in-place doors whose bits touch any of these tiles
    /// Where loc `id` at (level, x, z) can be operated from: the engine's reachedLoc (size, rotation, shape,
    /// forceapproach) as a travel goal. None = not an interactive loc we know of there.
    pub fn loc_goal(&self, id: u16, level: u8, x: i32, z: i32) -> Option<super::render::Goal> {
        let &(_, w, h, angle, shape, fa) = self.locs.get(&(level, x, z))?.iter().find(|e| e.0 == id)?;
        Some(super::render::Goal::Loc { level, x, z, w, h, angle, shape, block_access: fa })
    }
    pub fn doors_near(&self, level: u8, tiles: &[(i32, i32)]) -> Vec<u32> {
        let mut v: Vec<u32> = tiles.iter().filter_map(|(x, z)| self.door_at.get(&(level, *x, *z))).flatten().copied().collect();
        v.sort();
        v.dedup();
        v
    }
    pub fn has_door_bits(&self, level: u8, x: i32, z: i32) -> bool { self.door_mask.contains_key(&(level, x, z)) }
    /// transports whose approach tiles include this one
    pub fn transports_from(&self, level: u8, x: i32, z: i32) -> &[(u32, u32)] { self.from_index.get(&(level, x, z)).map(|v| v.as_slice()).unwrap_or(&[]) }
    /// what one use costs in coins: the fare plus the store value of what it consumes
    pub fn spend(&self, t: &Transport) -> u32 {
        let mut c = t.coins;
        for (o, n) in &t.consume { c += self.prices.get(o).copied().unwrap_or(0) * if *n == 0 { 1 } else { *n } / if *n == 0 { 4 } else { 1 }; }
        for (o, n) in &t.req.runes { c += self.prices.get(o).copied().unwrap_or(0) * n; }
        c
    }
}

/// stat names in the engine's order (PlayerStat): the transport requirements name them
pub const STATS: [&str; 21] = ["attack", "defence", "strength", "hitpoints", "ranged", "prayer", "magic", "cooking", "woodcutting", "fletching",
    "fishing", "firemaking", "crafting", "smithing", "mining", "herblore", "agility", "thieving", "stat18", "stat19", "runecraft"];
