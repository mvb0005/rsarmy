//! Everything the renderer walks over besides plain tiles: doors (opened in place by their op), transports (loc
//! ops such as stairs and ladders, boats, teleport spells, jewelry; `transports.json` from gen-webwalk.mts), the
//! danger layer (hostile spawns, planning no-go boxes, the wilderness) and what a bot can use (`Caps`).
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use parking_lot::Mutex;

use super::map::{expand, pack, Map};
use super::pathfinder::Flags;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorKind { Door, Special }

#[derive(Clone, Debug)]
pub struct Door {
    pub id: u16, pub level: u8, pub x: i32, pub z: i32, pub kind: DoorKind,
    /// the open variant the door's script puts down (loc id, x, z): op1 on it closes the door again (gen 9+)
    pub open: Option<(u16, i32, i32)>,
}

#[derive(Clone, Debug, Default)]
pub struct Req {
    /// (stat id, level)
    pub stat: Vec<(u8, u8)>,
    /// (varp id, minimum value, transmitted to the client: a bot can only know transmitted varps, or ones it learned
    /// itself: swarm::known, e.g. a courier that read the Plague City scroll)
    pub varp: Vec<(u16, i32, bool)>,
    /// (obj, count) carried
    pub items: Vec<(u16, u32)>,
    /// carry any one of these (jewelry charge stages)
    pub any_of: Vec<u16>,
    /// wear these (climbing boots for Death Plateau's rocks and the troll rocks): never `items`, a worn glory can't be rubbed
    pub worn: Vec<u16>,
    pub magic: u8,
    pub runes: Vec<(u16, u32)>,
    pub coins: u32,
}

#[derive(Clone, Debug)]
pub enum Act {
    /// op a loc from the approach tile (stairs, ladders, trapdoors, walk-through doors), or use an item on it
    /// (`use_obj`: a talisman on its ruins; `pre`: the closed variant's id, op1'd in place first: a trapdoor)
    Loc { id: u16, x: i32, z: i32, op: u8, use_obj: Option<u16>, pre: Option<u16> },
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

/// Base hitpoints level below which a bot is fragile: every hostile spawn counts once, every no-go box applies (the
/// wilderness included) and the risk cap holds. At FRAGILE_HP or more the danger layer is level-relative (`Danger::view`).
pub const FRAGILE_HP: u8 = 25;

/// What a bot can use (from its World): checked against transport requirements, and hashed into the cache key.
/// (Serialized: the webwalk service renders from it, webwalk/remote.rs.)
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Caps {
    pub coins: u32,
    pub items: HashMap<u16, u32>,
    /// what it wears (Req.worn)
    #[serde(default)]
    pub worn: Vec<u16>,
    pub levels: HashMap<u8, u8>,
    pub varps: HashMap<u16, i32>,
    /// base hitpoints under FRAGILE_HP: every hostile spawn and every no-go box applies
    pub fragile: bool,
    /// base hitpoints and combat level (sturdy bots: which monsters attack it and how many max hits it lasts).
    /// hp 0 on a sturdy bot = no danger layer at all (WEBWALK_STURDY, `webwalk --sturdy`)
    pub hp: u8,
    pub combat: u8,
    /// hitpoints the carried food heals in all (quest::survive::FOOD): a sturdy bot's risk budget grows with it
    pub food: u16,
    /// minimum travel (the RC army, user 2026-11-17): no soft danger cost and no risk cap; the no-go boxes stay
    pub fast: bool,
    /// one escape trip of a boxed-in bot (docs/RECOVERY.md "Boxed in", travel::grant_dash): the risk cap is lifted, the
    /// danger costs stay, so the trip is still the least exposed way out
    #[serde(default)]
    pub dash: bool,
}

impl Caps {
    pub fn level(&self, stat: u8) -> u8 { self.levels.get(&stat).copied().unwrap_or(1) }
    pub fn has(&self, obj: u16, n: u32) -> bool { self.items.get(&obj).copied().unwrap_or(0) >= n }
    /// Requirements a transport needs to be usable at all (fares are checked cumulatively by the renderer)
    pub fn meets(&self, r: &Req) -> bool {
        r.stat.iter().all(|(s, l)| self.level(*s) >= *l)
            && r.varp.iter().all(|(v, min, tx)| (*tx || self.varps.contains_key(v)) && self.varps.get(v).copied().unwrap_or(0) >= *min)
            && r.items.iter().all(|(o, n)| self.has(*o, *n))
            && (r.any_of.is_empty() || r.any_of.iter().any(|o| self.has(*o, 1)))
            && r.worn.iter().all(|o| self.worn.contains(o))
            && self.level(MAGIC) >= r.magic
            && r.runes.iter().all(|(o, n)| self.has(*o, *n))
    }
    /// The most danger (render `risk`) a trip may carry. Fragile: MAX_RISK. Sturdy: MAX_RISK scaled by the hitpoints it
    /// can spend, its own plus what its food heals (Waterfall's dungeon legs were refused at 375 and 421 for an hp-38 Steel
    /// that carries food and eats on the hit tick, quest::survive, 2026-11-18).
    pub fn risk_budget(&self) -> i32 {
        let max = super::render::MAX_RISK;
        if self.dash { return i32::MAX / 2; }
        if self.fragile || self.hp == 0 { max } else { max * (self.hp as i32 + self.food as i32) / self.hp as i32 }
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
        // Base levels (from xp), not current: a hit must not flip a bot to fragile mid-trip (new cache key, re-plan).
        // WEBWALK_STURDY=1 (tests: A/B against the old routes on the same paths) ignores the danger layer
        // (the current hitpoints level drops with every hit: a Steel knocked to 22 hp mid-trip turned fragile and lost its
        // route home, The Knight's Sword, Catherby, 2026-11-18)
        let sturdy_env = std::env::var("WEBWALK_STURDY").is_ok();
        let hp = w.base_level(3);
        let fragile = hp < FRAGILE_HP && !sturdy_env;
        let worn = w.worn.slots.iter().flatten().map(|(o, _)| *o).collect();
        Caps { coins: items.get(&crate::ids::COINS).copied().unwrap_or(0), items, worn, levels, varps, fragile, hp: if sturdy_env { 0 } else { hp }, combat: w.combat_level(), food: food_heal(&w.inv.slots), fast: false, dash: false }
    }
}

pub const MAGIC: u8 = 6;

/// total hitpoints the food in these inventory slots heals
pub fn food_heal(slots: &[Option<(u16, u32)>]) -> u16 {
    let heal = |o: u16| crate::quest::survive::FOOD.iter().find(|(f, _)| *f == o).map_or(0, |(_, h)| *h as u32);
    slots.iter().flatten().map(|(o, n)| heal(*o) * n).sum::<u32>().min(u16::MAX as u32) as u16
}

/// One npc type (bots/data/danger-npcs.json from gen-danger-npcs.py: [name, vislevel, maxhit, nottoostrong, huntmode,
/// reach, size, wall])
#[derive(Clone, Copy, Debug)]
pub struct Npc { pub level: u16, pub maxhit: u16, pub too_strong: bool, pub wall: bool }

/// A spawn's weight on a sturdy bot is ⌊16·maxhit / hp⌋ per tile in its reach: 16 = one max hit kills, 0 = it takes over
/// 16 max hits (goblins, chickens on a Steel: "the cheap monsters don't count", user via the quester, 2026-11-18).
/// Weights add per tile, so eight black knights cost eight times one.
pub const HIT_SCALE: u32 = 16;
/// a no-go box holds for a sturdy bot when a spawn inside it weighs this much (dies in ≤ 8 max hits) and attacks it
pub const BOX_WEIGHT: u8 = 2;
/// weight of a spawn whose npc isn't in danger-npcs.json (unknown = dangerous)
const UNKNOWN_WEIGHT: u8 = 16;
/// index of the wilderness in AVOID: a fragile-only box (user, 2026-11-18: "PvP isn't an issue, just the monsters there
/// that could kill"; sturdy bots weigh the wilderness monsters like any others, which ignore combat levels there)
const WILD_BOX: usize = 7;

/// the engine's Player.isInWilderness
pub fn in_wilderness(x: i32, z: i32) -> bool { (2944..3392).contains(&x) && ((3520..6400).contains(&z) || (9920..12800).contains(&z)) }

type Grid = HashMap<(i32, i32), Box<[u8; 4096]>>;

/// The danger layer as one bot sees it: per tile the summed weight of the spawns that would attack it, and which no-go
/// boxes hold. Fragile: every spawn weighs 1 and every box holds (the model before 2026-11-18, unchanged).
pub struct View {
    grid: Grid,
    boxes: Vec<bool>,
    /// cache-key part: 0 = no danger layer, 1 = fragile, else a hash of the per-npc weights
    pub key: u64,
    /// nothing in this view costs or blocks (the renderer skips the risk cap)
    pub empty: bool,
}

impl View {
    /// summed weight of the spawns in reach of this tile that attack this bot (level 0 only: the spawn table is level 0)
    #[inline]
    pub fn spawns(&self, level: u8, x: i32, z: i32) -> u8 {
        if level != 0 { return 0; }
        self.grid.get(&(x >> 6, z >> 6)).map(|sq| sq[(((x & 63) << 6) | (z & 63)) as usize]).unwrap_or(0)
    }
    /// inside a no-go box that holds for this bot (surface, level 0)
    #[inline]
    pub fn no_go(&self, level: u8, x: i32, z: i32) -> bool { self.no_go_but(level, x, z, None) }
    /// no_go, with one box (the trip's goal box) not counted
    #[inline]
    pub fn no_go_but(&self, level: u8, x: i32, z: i32, skip: Option<usize>) -> bool {
        level == 0 && z < 6400 && AVOID.iter().zip(&self.boxes).enumerate()
            .any(|(i, ((x0, z0, x1, z1), on))| *on && Some(i) != skip && x >= *x0 && x <= *x1 && z >= *z0 && z <= *z1)
    }
    /// the holding box this tile is in, if any. A trip whose goal is inside a box walks into that box on purpose
    /// (Black Knights' Fortress's door at 3016,3514 is in the fortress box: Cy and Ned Steel, hp 30-32, "no path"
    /// forever while hp ≥ 33 Steels did the quest, 2026-11-18); its spawns still cost risk against the budget
    pub fn box_of(&self, level: u8, x: i32, z: i32) -> Option<usize> {
        if level != 0 || z >= 6400 { return None; }
        AVOID.iter().zip(&self.boxes).position(|((x0, z0, x1, z1), on)| *on && x >= *x0 && x <= *x1 && z >= *z0 && z <= *z1)
    }
}

fn add(grid: &mut Grid, sx: i32, sz: i32, r: i32, w: u8, only: Option<fn(i32, i32) -> bool>) {
    for x in sx - r..=sx + r {
        for z in sz - r..=sz + r {
            if only.is_some_and(|f| !f(x, z)) { continue; }
            let sq = grid.entry((x >> 6, z >> 6)).or_insert_with(|| Box::new([0; 4096]));
            let c = &mut sq[(((x & 63) << 6) | (z & 63)) as usize];
            *c = c.saturating_add(w);
        }
    }
}

/// Hostile spawns (bots/data/danger.json from gen-fleet-sites.py: [x, z, reach, npc], level 0), what each npc can do
/// (danger-npcs.json), and the planning no-go boxes. `view(caps)` is the layer one bot walks over.
pub struct Danger {
    spawns: Vec<[i32; 4]>,
    /// level-0 tiles walled by a wall npc's spawn
    walls: std::collections::HashSet<(i32, i32)>,
    npcs: HashMap<u16, Npc>,
    fragile: Arc<View>,
    none: Arc<View>,
    views: Mutex<HashMap<u64, Arc<View>>>,
}

/// No-go boxes for low-level bots (copied from gen-routes.mts AVOID, with its sources): dark wizards south of Varrock,
/// highwaymen on the tower → air ruins road, Al Kharid mine scorpions, giant spiders, dark/brown bears, the aggressive
/// black knights, and the whole wilderness (z ≥ 3520 on the surface: no route crosses the ditch; fragile bots only).
/// The brown bear (3230,3500) is penned in a pit (x 3225-3234, z 3498-3505; every other tile of its old 29×29 box is
/// reachable from it only by a ladder), so its box is the pit ±1. The old box covered the Varrock palace kitchen and
/// made Demon Slayer unwalkable for fragile bots (2026-11-18).
/// For a sturdy bot a box holds only while a spawn inside it weighs BOX_WEIGHT and attacks it.
/// Karamja (2026-11-26): the two jungle-spider nests on the walks to the nature ruins (danger.json npc 62; 8 of crafter 2's
/// 10-hp haulers died in them in 40 min): west of the Musa Point path (spawns 2796-2799, 3104-3116) and south of the
/// Brimhaven dock (2767-2768, 3204-3210), each spawn box ±6. A third nest sits north of the landing approach (spawns
/// 2844-2853, 3054-3063; fleeing a snake pushed Quartz into it, 2026-11-27): ±6 again, which ends 21 tiles north of the landing.
pub const AVOID: [(i32, i32, i32, i32); 11] = [(3205, 3348, 3250, 3392), (2990, 3260, 3027, 3297), (3279, 3266, 3318, 3327),
    (3134, 3467, 3160, 3493), (3141, 3498, 3172, 3523), (3224, 3497, 3235, 3506), (3007, 3490, 3043, 3532), (2940, 3520, 3400, 3967),
    (2790, 3098, 2805, 3122), (2761, 3198, 2774, 3216), (2838, 3048, 2859, 3069)];

impl Danger {
    pub fn load(path: &Path) -> Danger {
        let spawns: Vec<[i32; 4]> = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let npath = path.with_file_name("danger-npcs.json");
        let raw: HashMap<String, serde_json::Value> = std::fs::read_to_string(&npath).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let npcs: HashMap<u16, Npc> = raw.iter().filter_map(|(k, v)| Some((k.parse().ok()?, Npc {
            level: v[1].as_u64()? as u16, maxhit: v[2].as_u64()?.max(1) as u16, too_strong: v[3].as_u64()? == 1, wall: v[7].as_u64()? == 1 }))).collect();
        if npcs.is_empty() && !spawns.is_empty() {
            eprintln!("[webwalk] WARNING: {} missing or empty: every hostile spawn weighs {UNKNOWN_WEIGHT} for sturdy bots (run bots/tools/gen-danger-npcs.py)", npath.display());
        }
        let mut grid = Grid::new();
        for [sx, sz, r, _] in &spawns { add(&mut grid, *sx, *sz, *r, 1, None); }
        let fragile = Arc::new(View { grid, boxes: vec![true; AVOID.len()], key: 1, empty: spawns.is_empty() && AVOID.is_empty() });
        let none = Arc::new(View { grid: Grid::new(), boxes: vec![false; AVOID.len()], key: 0, empty: true });
        // npcs that wall their own tile, which the static collision map can't see: blockwalk=all + moverestrict=nomove
        // (World.ts addNpc: changeBlockCollision), so the server never lets a player onto it (the Brimhaven fly traps,
        // the Draynor Manor and Mort Myre nasty trees). A route through 2761,3155 left Ula Steel walking 1 tile into a
        // fly trap for 5 min, beside it, until it killed her (fishingcompo training, 2026-11-22). Only hostile spawns
        // are in danger.json: a harmless wall npc (Gertrude's kittens) isn't walled here.
        let walls = spawns.iter().filter(|s| npcs.get(&(s[3] as u16)).is_some_and(|n| n.wall)).map(|s| (s[0], s[1])).collect();
        Danger { spawns, walls, npcs, fragile, none, views: Mutex::new(HashMap::new()) }
    }
    /// a wall npc's spawn stands here: no step onto it, whatever the bot's profile (level 0: the spawn table is level 0)
    #[inline]
    pub fn wall(&self, level: u8, x: i32, z: i32) -> bool { level == 0 && !self.walls.is_empty() && self.walls.contains(&(x, z)) }
    /// (weight, attacks it outside the wilderness) of npc `id` on a sturdy bot
    fn threat(&self, id: u16, hp: u8, combat: u8) -> (u8, bool) {
        match self.npcs.get(&id) {
            None => (UNKNOWN_WEIGHT, true),
            Some(n) => ((HIT_SCALE * n.maxhit as u32 / hp.max(1) as u32).min(255) as u8, !n.too_strong || combat as u16 <= 2 * n.level),
        }
    }
    /// hash of a sturdy profile's per-npc threats: bots with the same threats share a view and cached renders
    fn profile_key(&self, hp: u8, combat: u8) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut ids: Vec<u16> = self.spawns.iter().map(|s| s[3] as u16).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for id in ids { let t = self.threat(id, hp, combat); if t.0 > 0 { (id, t).hash(&mut h); } }
        h.finish() | 2
    }
    /// cache-key part of the danger layer this bot walks over
    pub fn key(&self, c: &Caps) -> u64 {
        if c.fragile && c.hp == 0 { 1 } else if c.hp == 0 { 0 } else if c.fragile { self.profile_key(c.hp, 255) ^ 1 << 62 } else { self.profile_key(c.hp, c.combat) }
    }
    /// The danger layer for this bot: fragile → every spawn once and every box; hp 0 → none; else level-relative
    /// (built once per distinct profile)
    pub fn view(&self, c: &Caps) -> Arc<View> {
        let key = self.key(c);
        match key { 1 => return self.fragile.clone(), 0 => return self.none.clone(), _ => {} }
        if let Some(v) = self.views.lock().get(&key) { return v.clone(); }
        let mut grid = Grid::new();
        let mut boxes = vec![c.fragile; AVOID.len()];
        for &[sx, sz, r, id] in &self.spawns {
            let (mut w, mut outside) = self.threat(id as u16, c.hp, c.combat);
            // a fragile bot (hp < FRAGILE_HP): every spawn attacks it and costs at least one, a big hitter costs its
            // share of the bot's hitpoints: overlapping throwers add up (2026-11-26, five thrower trolls weighed one)
            if c.fragile { w = w.max(1); outside = true; }
            if w == 0 { continue; }
            // the too-strong skip doesn't apply in the wilderness: there it attacks anyone
            add(&mut grid, sx, sz, r, w, if outside { None } else { Some(in_wilderness) });
            if !c.fragile && w >= BOX_WEIGHT && (outside || in_wilderness(sx, sz)) {
                for (b, (x0, z0, x1, z1)) in AVOID.iter().enumerate() {
                    if b != WILD_BOX && sx >= *x0 && sx <= *x1 && sz >= *z0 && sz <= *z1 { boxes[b] = true; }
                }
            }
        }
        let v = Arc::new(View { empty: grid.is_empty() && !boxes.iter().any(|b| *b), grid, boxes, key });
        self.views.lock().insert(key, v.clone());
        v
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
            let open = d.get(10).and_then(|o| o.as_array()).filter(|o| o.len() == 3).map(|o| (i(&o[0]) as u16, i(&o[1]), i(&o[2])));
            doors.push(Door { id: i(&d[0]) as u16, level, x: i(&d[2]), z: i(&d[3]), kind, open });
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
                worn: r["worn"].as_array().into_iter().flatten().map(|v| i(v) as u16).collect(),
                magic: r["magic"].as_u64().unwrap_or(0) as u8,
                runes: r["runes"].as_array().into_iter().flatten().map(|v| (i(&v[0]) as u16, i(&v[1]) as u32)).collect(),
                coins: r["coins"].as_u64().unwrap_or(0) as u32,
            };
            let act = if let Some(l) = t["loc"].as_array() { Act::Loc { id: i(&l[0]) as u16, x: i(&l[1]), z: i(&l[2]), op: i(&l[3]) as u8, use_obj: t["useobj"].as_u64().map(|o| o as u16), pre: t["pre"].as_u64().map(|o| o as u16) } }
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

#[cfg(test)]
mod danger_tests {
    use super::*;
    fn danger(spawns: &str, npcs: Option<&str>) -> Danger {
        // a dir per call: tests run in parallel, and two with the same data shared one dir, one's remove_file racing the
        // other's load (a different danger test failed on each run)
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ww-danger-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("danger.json"), spawns).unwrap();
        let _ = std::fs::remove_file(dir.join("danger-npcs.json"));
        if let Some(n) = npcs { std::fs::write(dir.join("danger-npcs.json"), n).unwrap(); }
        Danger::load(&dir.join("danger.json"))
    }
    fn caps(hp: u8, combat: u8) -> Caps { Caps { fragile: hp < FRAGILE_HP, hp, combat, ..Default::default() } }

    /// five thrower trolls (max 10) overlapping weigh five times one, for a fragile bot as for a sturdy one (2026-11-26)
    #[test]
    fn overlapping_throwers_add_up() {
        let npcs = r#"{"1130": ["troll_thrower1", 68, 10, 0, "aggressive_ranged", 8, 1, 0], "9": ["goblin", 2, 1, 1, "cowardly", 1, 1, 0]}"#;
        let d = danger("[[2890, 3700, 8, 1130], [2891, 3700, 8, 1130], [2892, 3700, 8, 1130], [2893, 3700, 8, 1130], [2894, 3700, 8, 1130], [3100, 3300, 1, 9]]", Some(npcs));
        let f = d.view(&caps(10, 3));
        assert_eq!((f.spawns(0, 2890, 3700), f.spawns(0, 2902, 3700), f.spawns(0, 3100, 3300)), (80, 16, 1), "hp 10: 16 per thrower, a goblin 1");
        let s = d.view(&caps(40, 30));
        assert_eq!((s.spawns(0, 2890, 3700), s.spawns(0, 2902, 3700)), (20, 4), "hp 40: 4 per thrower");
    }

    #[test]
    fn worn_requirements_read_the_worn_slots_only() {
        // the troll rocks from z 3611 need climbing boots worn; carried boots don't count, and worn items never fill `items`
        let r = Req { worn: vec![3105], ..Default::default() };
        let mut w = crate::world::World::default();
        w.inv.slots = vec![Some((3105, 1))];
        w.worn.slots = vec![None; 14];
        assert!(!Caps::of(&w).meets(&r), "carried, not worn");
        w.inv.slots = vec![None];
        w.worn.slots[10] = Some((3105, 1));
        let c = Caps::of(&w);
        assert!(c.meets(&r) && !c.has(3105, 1), "worn");
    }
    // an aggressive black knight (lvl 33, max 4, too-strong skip) in its box, and a goblin-like (lvl 2, max 1) one
    const SPAWNS: &str = "[[3030, 3510, 2, 179], [3100, 3300, 2, 9], [3100, 3600, 2, 9], [3200, 3200, 2, 4242]]";
    const NPCS: &str = r#"{"179": ["aggressive_black_knight", 33, 4, 1, "cowardly", 1, 1, 0], "9": ["goblin", 2, 1, 1, "cowardly", 1, 1, 0]}"#;

    /// the generated npc data (gen-danger-npcs.py): attack reach and the wall flag read from the content
    #[test]
    fn generated_npc_reach_and_walls() {
        let raw: HashMap<String, serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/danger-npcs.json")).unwrap()).unwrap();
        let f = |id: &str, i: usize| raw[id][i].as_u64().unwrap();
        assert!(f("172", 5) >= 4 && f("174", 5) >= 4, "dark wizards cast from attackrange 5");
        assert_eq!(f("917", 5), 1, "a jail guard hits from next to you");
        assert_eq!((f("151", 7), f("152", 7), f("1226", 7)), (1, 1, 1), "fly trap, nasty trees: walls");
        assert_eq!(f("917", 7), 0, "a wandering npc isn't a wall");
    }

    #[test]
    fn wall_npcs_wall_their_tile_only() {
        // the walls come from the generated data, not the fixture
        let npcs = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/danger-npcs.json")).unwrap();
        let d = danger("[[2761, 3155, 1, 151], [3107, 3337, 1, 152], [3030, 3510, 2, 179]]", Some(&npcs));
        assert!(d.wall(0, 2761, 3155), "flytrap");
        assert!(d.wall(0, 3107, 3337), "nasty tree");
        assert!(!d.wall(0, 2761, 3154), "its neighbour is reach, not a wall");
        assert!(!d.wall(1, 2761, 3155), "level 0 only");
        assert!(!d.wall(0, 3030, 3510), "a walking npc isn't a wall");
    }

    /// Ula Steel at 2761,3154 beside the Brimhaven fly trap, re-planned "walk 1 → 2761,3155" (the trap's tile) for 5 min
    /// until it killed her (2026-11-22): every trip to the Ardougne south bank from there, and from her start at
    /// 2876,3120, now goes round the traps
    #[test]
    fn trips_never_step_onto_a_fly_trap() {
        let Some(g) = crate::webwalk::graph() else { return };
        let steel = Caps { hp: 38, combat: 33, coins: 300, items: [(995, 300)].into_iter().collect(), ..Default::default() };
        // no danger layer (hp 0): the shortest way, whose 60-tile leg from 2876,3120 ended on 2761,3155 before the wall npcs
        let sturdy = Caps { hp: 0, fragile: false, ..steel.clone() };
        let goal = g.loc_goal(crate::ids::LOC_BANK_BOOTH, 0, 2656, 3283).expect("Ardougne south booth");
        let mut s = super::super::render::Search::new(g);
        for (from, caps) in [(0, 2761, 3154), (0, 2876, 3120), (0, 2756, 3157)].into_iter().flat_map(|f| [(f, &steel), (f, &sturdy)]) {
            let r = s.render(g, from, &goal, caps, &super::super::render::Avoid::default()).unwrap_or_else(|e| panic!("{from:?}: {e}"));
            let ends = r.poly();
            assert!(ends.iter().all(|(l, x, z)| !g.danger.wall(*l, *x, *z)), "{from:?}: a leg ends on a trap: {ends:?}");
        }
    }

    #[test]
    fn fragile_counts_every_spawn_and_box_and_weighs_hits() {
        let d = danger(SPAWNS, Some(NPCS));
        let v = d.view(&caps(10, 3));
        assert!(v.key > 1, "a fragile profile with hitpoints has its own view");
        assert_eq!(d.view(&caps(0, 0)).key, 1, "no hitpoints known: every spawn once");
        assert_eq!(v.spawns(0, 3030, 3510), 6, "hp 10: the knight (max 4) weighs 16*4/10, whatever its level");
        assert_eq!(v.spawns(0, 3100, 3300), 1);
        assert!(v.no_go(0, 3030, 3510) && v.no_go(0, 3100, 3700), "every box, the wilderness included");
    }

    #[test]
    fn sturdy_weighs_by_max_hits_and_aggression() {
        let d = danger(SPAWNS, Some(NPCS));
        // hp 29, combat 33: the knight weighs ⌊16·4/29⌋ = 2 and attacks (33 ≤ 66): its box holds
        let v = d.view(&caps(29, 33));
        assert_eq!(v.spawns(0, 3030, 3510), 2);
        assert!(v.no_go(0, 3030, 3510));
        // the goblin: ⌊16/29⌋ = 0, doesn't count anywhere (and is too weak to attack combat 33 outside the wilderness)
        assert_eq!(v.spawns(0, 3100, 3300), 0);
        assert_eq!(v.spawns(0, 3100, 3600), 0);
        assert!(!v.no_go(0, 3100, 3700), "no wilderness box for sturdy bots");
        // an npc missing from danger-npcs.json: unknown = dangerous
        assert_eq!(v.spawns(0, 3200, 3200), UNKNOWN_WEIGHT);
        // hp 38: the knight weighs 1, below BOX_WEIGHT: it costs but doesn't block
        let v = d.view(&caps(38, 37));
        assert_eq!(v.spawns(0, 3030, 3510), 1);
        assert!(!v.no_go(0, 3030, 3510));
        // combat 70 > 2·33 outside the wilderness: the knight doesn't attack at all
        assert_eq!(d.view(&caps(38, 70)).spawns(0, 3030, 3510), 0);
    }

    #[test]
    fn the_goal_box_does_not_block() {
        let d = danger(SPAWNS, Some(NPCS));
        let v = d.view(&caps(29, 33));
        let b = v.box_of(0, 3030, 3510);
        assert!(b.is_some(), "the knight's box holds for hp 29");
        assert!(!v.no_go_but(0, 3030, 3510, b), "a trip into this box isn't blocked by it");
        assert!(v.no_go_but(0, 3030, 3510, None));
        assert_eq!(v.box_of(0, 3100, 3300), None);
    }

    #[test]
    fn wilderness_ignores_the_too_strong_skip() {
        // a weak hunter (lvl 2, max 4) on the wilderness line: combat 60 is too strong for it outside, not inside
        let d = danger("[[3100, 3520, 3, 9]]", Some(r#"{"9": ["x", 2, 4, 1, "cowardly", 1, 1, 0]}"#));
        let v = d.view(&caps(30, 60));
        assert_eq!(v.spawns(0, 3100, 3519), 0);
        assert_eq!(v.spawns(0, 3100, 3521), 2);
    }

    #[test]
    fn same_threats_share_a_view_and_key() {
        let d = danger(SPAWNS, Some(NPCS));
        // hp 30 and 31 both weigh the knight 2 and the goblin 0: one view, one cache key
        assert_eq!(d.key(&caps(30, 33)), d.key(&caps(31, 33)));
        assert_ne!(d.key(&caps(30, 33)), d.key(&caps(40, 33)));
        assert_eq!(d.key(&Caps { fragile: false, hp: 0, ..Default::default() }), 0, "hp 0 = no danger layer");
        assert!(d.view(&Caps::default()).empty);
    }

    #[test]
    fn food_raises_a_sturdy_risk_budget_only() {
        let max = crate::webwalk::render::MAX_RISK;
        assert_eq!(caps(10, 3).risk_budget(), max, "fragile: fixed");
        assert_eq!(caps(38, 36).risk_budget(), max, "sturdy, no food");
        // 10 lobsters (12 each): (38 + 120) / 38
        let c = Caps { food: food_heal(&[Some((379, 10))]), ..caps(38, 36) };
        assert_eq!(c.food, 120);
        assert_eq!(c.risk_budget(), max * 158 / 38);
        assert_eq!(Caps { food: 120, ..caps(10, 3) }.risk_budget(), max, "fragile bots get no food credit");
        assert!(Caps { dash: true, ..caps(10, 3) }.risk_budget() > max * 1000, "a boxed-in bot's one dash has no cap");
    }

    #[test]
    fn missing_npc_file_counts_everything() {
        let d = danger(SPAWNS, None);
        let v = d.view(&caps(60, 60));
        assert_eq!(v.spawns(0, 3100, 3300), UNKNOWN_WEIGHT);
        assert!(v.no_go(0, 3030, 3510));
    }
}
