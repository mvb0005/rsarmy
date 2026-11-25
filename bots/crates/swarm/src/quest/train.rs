//! Training toward the skill levels that alone block a quest (user 2026-11-21: "train whatever skill blocks a quest").
//! quest::role runs it while nothing else is open (`train_step`): `missing` says what a quest lacks, `train` picks the
//! step for the first skill short of its level, one method per skill:
//! - Fishing: small net shrimps at Rimmington (fleet site fish_rimmington, the gather loop's Spot source); a net from
//!   Gerrant (Port Sarim).
//! - Fletching: arrow shafts from normal logs (fleet's fletch recipe, Action::Fletch) cut west of Lumbridge castle; an
//!   axe from Bob. The knife must be held or banked: the only F2P knife spawn is the Cutler's (Varrock, fleet knife
//!   desk), and no shop the Steels reach stocks one (karamja junglestore is Shilo, gutanoth is Gu'Tanoth).
//! - Firemaking: normal logs from the same trees, lit with a tinderbox (Lumbridge general store) on the field beside them.
//! - Thieving: men and women at Lumbridge (fleet::earn_fare, the Thieves' mark and op).
//! - Agility: laps of the Gnome Stronghold course (skill_agility/scripts/gnome_course.rs2), 86.5 xp a lap; in through
//!   the Stronghold's south gate (gen-webwalk CURATED gnomegate-n/-s), answering Femi's boxes chat on a first entry.
//! - Crafting: leather (skill_crafting/scripts/leather/leather.rs2): cowhides from the Lumbridge east cows (farm::COWS),
//!   tanned at Al Kharid (tanner.rs2, 1 gp a hide, "tan all"), sewn with a needle and thread from Dommik (Al Kharid) into
//!   the best item the level makes (gloves 13.8 xp … chaps 27), dropped after each load. Toward Crafting 20 (Elemental
//!   Workshop; 18 Nature Spirit), which also covers Regicide 10 and Shades of Mort'ton 12.
//! - Herblore: no method (herbs are members drops, no shop the Steels reach sells them), so a quest that needs it isn't
//!   trained for at all.
//!
//! Every step of one skill, tool fetches included, carries the same label "training <Skill> n/m": quest::role restarts
//! its failure count on a label change.
use super::Do;
use crate::world::World;

pub const STAT_WOODCUTTING: u8 = 8;
pub const STAT_FLETCHING: u8 = 9;
pub const STAT_FISHING: u8 = 10;
pub const STAT_FIREMAKING: u8 = 11;
pub const STAT_CRAFTING: u8 = 12;
pub const STAT_SMITHING: u8 = 13;
pub const STAT_MINING: u8 = 14;
pub const STAT_HERBLORE: u8 = 15;
pub const STAT_AGILITY: u8 = 16;
pub const STAT_THIEVING: u8 = 17;
const STAT_HITPOINTS: u8 = 3;

/// Skill levels each quest checks in its content (quest::auto quests, not hand specs). Source per line.
pub const REQS: &[(&str, &[(u8, u8)])] = &[
    // fishingcompo_journal.rs2 `stat_base(fishing) < 10`, hemenster_fishing.rs2 `stat(fishing) < 10`
    ("auto:fishingcompo", &[(STAT_FISHING, 10)]),
    // desertrescue_journal.rs2 fletching 10 / smithing 20, quest_desertrescue.rs2:603/655
    ("auto:desertrescue", &[(STAT_FLETCHING, 10), (STAT_SMITHING, 20)]),
    // quest_seaslug.rs2:40 `stat(firemaking) < 30`
    ("auto:seaslug", &[(STAT_FIREMAKING, 30)]),
    // quest_troll.rs2 `stat(agility) < 15` (and a level-113 troll)
    ("auto:troll", &[(STAT_AGILITY, 15)]),
    // area_digsite.rs2:617 agility 10, itexam_chemistry.rs2 herblore 10, digsite_workman.rs2:62 thieving 25
    ("auto:itexam", &[(STAT_AGILITY, 10), (STAT_HERBLORE, 10), (STAT_THIEVING, 25)]),
    // ikov_dungeon.rs2:158 `stat(thieving) >= 42`
    ("auto:ikov", &[(STAT_THIEVING, 42)]),
    // quest_grandtree.rs2:25 `stat(agility) < 25` (King Narnode's start: the only skill check)
    ("auto:grandtree", &[(STAT_AGILITY, 25)]),
    // elemental_workshop_journal.rs2:68-80 mining / smithing / crafting 20 (quest_elemental_workshop.rs2:172/186/252)
    ("auto:elemental_workshop", &[(STAT_MINING, 20), (STAT_SMITHING, 20), (STAT_CRAFTING, 20)]),
    // druidspirit_journal.rs2:37 `stat_base(crafting) >= 18`
    ("auto:druidspirit", &[(STAT_CRAFTING, 18)]),
    // quest_mortton.rs2:76 `stat(crafting) < 12`
    ("auto:mortton", &[(STAT_CRAFTING, 12)]),
    // regicide_journal.rs2:16/21 agility 56, crafting 10
    ("auto:regicide", &[(STAT_AGILITY, 56), (STAT_CRAFTING, 10)]),
    // zanaris_journal.rs2:10/15 crafting 31, woodcutting 36
    ("auto:zanaris", &[(STAT_CRAFTING, 31), (STAT_WOODCUTTING, 36)]),
];

/// The quests outside ORDER that the Steels train toward, nearest to runnable first (docs/quest-auto-coverage.md:
/// fishingcompo 2/5, desertrescue, seaslug 3/10, grandtree 5/15: Agility 25 is the one level that alone blocks a quest).
/// Not troll (a level-113 troll), itexam (Herblore has no method) or ikov (dead stage 2: 47k Thieving xp toward a quest
/// that can't run would replace the Steels' combat). Crafting: Elemental Workshop (20, the cheapest of the seven quests
/// Crafting blocks: 4 stages; it also needs Mining and Smithing 20), else Nature Spirit (18) for a Steel short of Mining.
/// Both are level targets only: their auto runs don't complete yet (docs/quest-auto-coverage.md: elemental_workshop
/// 0/4 dead stage, druidspirit 0/21 on the silver sickle); the levels are the user's goal in themselves.
/// Not regicide (Agility 56), mortton or zanaris (their levels come with these, or need Woodcutting 36).
pub const TRAIN_FOR: &[&str] = &["auto:fishingcompo", "auto:desertrescue", "auto:seaslug", "auto:grandtree", "auto:elemental_workshop", "auto:druidspirit"];

pub fn reqs(id: &str) -> Option<&'static [(u8, u8)]> { REQS.iter().find(|(q, _)| *q == id).map(|(_, r)| *r) }

pub fn skill_name(stat: u8) -> &'static str {
    match stat {
        STAT_WOODCUTTING => "Woodcutting", STAT_FLETCHING => "Fletching", STAT_FISHING => "Fishing", STAT_FIREMAKING => "Firemaking",
        STAT_SMITHING => "Smithing", STAT_CRAFTING => "Crafting", STAT_MINING => "Mining", STAT_HERBLORE => "Herblore", STAT_AGILITY => "Agility", STAT_THIEVING => "Thieving", _ => "a skill",
    }
}

/// the skills of `id` this bot is short of: (stat, level wanted, level now). Unknown stats (before the login burst) count
/// as short, so a quest isn't taken before the server sent them.
fn short(id: &str, w: &World) -> Vec<(u8, u8, u8)> {
    reqs(id).unwrap_or(&[]).iter().filter_map(|&(s, l)| {
        let now = w.stats.get(&s).map(|v| v.1).unwrap_or(0);
        (now < l).then_some((s, l, now))
    }).collect()
}

/// quest::missing for the REQS quests
pub fn missing(id: &str, w: &World) -> Option<String> {
    let s = short(id, w);
    if s.is_empty() { return None; }
    Some(s.iter().map(|(st, l, n)| format!("{} {l} (have {n})", skill_name(*st))).collect::<Vec<_>>().join(", "))
}

/// The next training step toward `id`'s levels: (label, step). None: nothing short, a short skill without a method (the
/// quest can't be unlocked by training), or no method can run now (its tool's shop is sold out, too hurt to pickpocket).
pub fn train(id: &str, w: &World, _seed: usize) -> Option<(String, Do)> {
    let s = short(id, w);
    if s.is_empty() || s.iter().any(|(st, _, _)| !has_method(*st)) { return None; }
    s.iter().filter(|(st, _, _)| w.stats.contains_key(st)).find_map(|&(st, goal, now)| {
        method(st, w).map(|d| (format!("training {} {now}/{goal}", skill_name(st)), d))
    })
}

/// Skills a Steel with no quest open and nothing to train for works on instead of standing in a full pen (2026-11-22: 16 Steels
/// "resting, combat meanwhile" at two saturated pens for 30 min). Each is trained to `IDLE_CAP`, the lowest first.
const IDLE_SKILLS: &[u8] = &[STAT_AGILITY, STAT_FISHING, STAT_FIREMAKING, STAT_FLETCHING, STAT_CRAFTING];
pub const IDLE_CAP: u8 = 30;
/// The next idle training step: the lowest of `IDLE_SKILLS` under `IDLE_CAP` that has a method now (rotated by `seed` on ties).
pub fn idle_train(w: &World, seed: usize) -> Option<(String, Do)> {
    let n = IDLE_SKILLS.len();
    let mut order: Vec<u8> = (0..n).map(|k| IDLE_SKILLS[(seed + k) % n]).filter(|st| w.stats.contains_key(st)).collect();
    order.sort_by_key(|st| w.stats.get(st).map(|v| v.1).unwrap_or(0)); // stable: ties keep the rotation
    order.into_iter().filter(|st| w.stats.get(st).is_some_and(|v| v.1 < IDLE_CAP))
        .find_map(|st| { let now = w.stats[&st].1; method(st, w).map(|d| (format!("training {} {now}/{IDLE_CAP}", skill_name(st)), d)) })
}

pub fn has_method(stat: u8) -> bool { matches!(stat, STAT_FISHING | STAT_FLETCHING | STAT_FIREMAKING | STAT_THIEVING | STAT_AGILITY | STAT_CRAFTING) }

fn method(stat: u8, w: &World) -> Option<Do> {
    match stat {
        STAT_FISHING => fish(w),
        STAT_FLETCHING => fletch(w),
        STAT_FIREMAKING => firemake(w),
        STAT_THIEVING => thieve(w),
        STAT_AGILITY => Some(Do::Agility),
        STAT_CRAFTING => craft(w),
        _ => None,
    }
}

// ---------- tools (prince::pickaxe's pattern: held → nothing; bank unseen or holding it → withdraw; else buy) ----------

const BOOTH: (u16, i32, i32) = crate::ids::LOC_BANK_BOOTH_DRAYNOR;

fn held_any(w: &World, objs: &[u16]) -> bool { objs.iter().any(|o| w.inv.count(*o) > 0 || w.worn.count(*o) > 0) }

/// the step that gets one of `objs` (the first is bought), or None when one is held. A sold-out shop: Err (skip the skill)
fn tool(w: &World, objs: &'static [u16], npc: u16, at: (u8, i32, i32), slot: usize) -> Result<Option<Do>, ()> {
    if held_any(w, objs) { return Ok(None); }
    if let Some(o) = objs.iter().find(|o| !w.bank_seen || w.bank.count(**o) > 0) { return Ok(Some(Do::Withdraw { obj: *o, booth: BOOTH })); }
    if super::shop_out(npc) { return Err(()); }
    if w.free_slots() == 0 { return Ok(Some(Do::MakeRoom { slots: 1, also: &[] })); }
    Ok(Some(Do::Buy { npc, at, obj: objs[0], slot }))
}

/// room for a load: the pack's other items to the bank when fewer than this many slots are free and none holds the
/// training's own products (a full pack of products is dropped or processed instead)
const LOAD_ROOM: usize = 8;
fn room(w: &World, products: &[u16]) -> Option<Do> {
    (w.free_slots() < LOAD_ROOM && !products.iter().any(|o| w.has(*o))).then_some(Do::MakeRoom { slots: LOAD_ROOM * 2, also: &[] })
}

// ---------- Fishing ----------

pub const NET: u16 = crate::fleet::NET;
pub const GERRANT: u16 = crate::fleet::NPC_GERRANT;
/// fleet-sites.json gerrant (Port Sarim fishing shop); port_sarim.inv [fishingshop] stock1=net → slot 0
pub const AT_GERRANT: (u8, i32, i32) = (0, 3014, 3225);
const GERRANT_NET_SLOT: usize = 0;
/// fleet-sites.json fish_rimmington: npc 325 (op1 Net), every tile it moves between
pub const SHRIMP_SPOT: u16 = 325;
pub const SHRIMP_TILES: &[(i32, i32)] = &[(2986, 3177), (2986, 3176), (2990, 3169), (2996, 3159), (2996, 3158), (2996, 3157), (2996, 3156), (2996, 3155)];
pub const RAW_SHRIMPS: u16 = 317;
pub const RAW_ANCHOVIES: u16 = 321;
const FISH: &[u16] = &[RAW_SHRIMPS, RAW_ANCHOVIES];

fn fish(w: &World) -> Option<Do> {
    if let Some(d) = tool(w, &[NET], GERRANT, AT_GERRANT, GERRANT_NET_SLOT).ok()? { return Some(d); }
    // power-fishing: a full pack drops the catch (116 shrimps from 1 to 10)
    if w.free_slots() == 0 && FISH.iter().any(|o| w.has(*o)) { return Some(Do::DropAll { objs: FISH }); }
    if let Some(d) = room(w, FISH) { return Some(d); }
    Some(Do::FishSpot { ntype: SHRIMP_SPOT, at: SHRIMP_TILES })
}

// ---------- logs (Fletching, Firemaking) ----------

pub const LOGS: u16 = crate::fleet::LOGS;
pub const KNIFE: u16 = crate::fleet::KNIFE;
pub const TINDERBOX: u16 = crate::fleet::TINDERBOX;
/// every axe a Steel may hold (bronze first: the one Bob sells, lumbridge.inv [axeshop] stock2 → slot 1)
pub const AXES: &[u16] = &[crate::fleet::AXE, 1349, 1353, 1361, 1355, 1357, 1359];
const BOB_AXE_SLOT: usize = 1;
/// lumbridge.inv [generalshop1] stock5=tinderbox → slot 4
const LUMBRIDGE_TINDERBOX_SLOT: usize = 4;
/// normal trees (loc 1278) near the fire field west of Lumbridge castle, from the generated fleet-sites.json
/// trees_normal (gen-fleet-sites.py: only trees clear of hostile spawns that webwalk reaches), near Bob and the general
/// store. Replaced the hand list (2026-11-22): it kept 3183,3238 after the site filter dropped it (a hostile spawn
/// nearby). 3200,3255 is in the generated list: its timeouts were the bronze axe's misses (CHOP_SECS), not the tree. Every tree falls after one log (120-200 ticks:
/// woodcut.rs2 get_logs), so take every one within TREE_R, of every normal-tree id (the 1276s too: task::gather ops
/// each loc by its own id; OpLocAny took one id only). The farthest (3217,3231 / 3217,3269) cost a ~70-tick trip.
const TREE_AT: (i32, i32) = (3192, 3248);
const TREE_R: i32 = 25;
pub fn trees() -> &'static [crate::claims::Key] {
    static T: std::sync::OnceLock<Vec<crate::claims::Key>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        if crate::fleet::try_sites().is_none() {
            // questbot and the unit tests don't load the sites at startup (rcarmy does)
            for p in ["bots/data/fleet-sites.json", concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")] {
                if std::path::Path::new(p).exists() && crate::fleet::load_sites(p).is_ok() { break; }
            }
        }
        trees_near(crate::fleet::try_sites().and_then(|s| s.site("trees_normal")).map(|s| s.locs.as_slice()).unwrap_or(&[]))
    })
}
fn trees_near(locs: &[[i32; 3]]) -> Vec<crate::claims::Key> {
    locs.iter().filter(|l| (l[1] - TREE_AT.0).abs().max((l[2] - TREE_AT.1).abs()) <= TREE_R)
        .map(|l| (l[0] as u16, l[1], l[2])).collect()
}

/// which Steel cuts which training tree (task::gather's claims, one Steel a tree). Quest-side: the fleet's table lives
/// in Shared, which the quest planner doesn't see, and the fleet's cutters work their own sites, not this field.
static CLAIMS: std::sync::LazyLock<std::sync::Mutex<crate::claims::Claims>> = std::sync::LazyLock::new(Default::default);

/// One log from the training trees, through the fleet's gather loop (task::gather: the nearest unclaimed standing tree,
/// web-walk beside it when out of sight). Every tree falls after one log, and before this (Do::OpLocAny, no claims)
/// the Steels queued on one tree: Sol and Ada walked to 3187,3239 together, one got the log, the other waited out the
/// 15 s on the stump, and six of those in a row stopped the training (Pip, Sol, Zed, Mae, Ned, Ora, Kit, Vic Steel,
/// 2026-11-22). The claimed tree felled (a stump, World::loc_changed): wait for its respawn with no op (an op on the
/// stump only times out, and 6 timeouts relog). Empty: wait.
pub fn chop_actions(who: &str, w: &World, st: &mut crate::task::gather::State) -> Vec<crate::exec::Action> {
    use crate::task::gather::{Full, Gather, Source};
    let g = Gather { task: "train", source: Source::Locs { locs: trees().to_vec(), per: 1, home: None }, full: Full::Caller };
    let v = crate::task::gather::step(&g, who, w, st, &mut CLAIMS.lock().unwrap_or_else(|e| e.into_inner()));
    match v.first() {
        Some(crate::exec::Action::OpLoc { id, x, z, .. }) if w.loc_changed(*x, *z).is_some_and(|c| c != *id) => vec![],
        // a bronze axe at level 1 rolls 64..200/256 (trees.dbrow successchance), ~25% every 4 ticks: gather's 15 s (with
        // the walk in it) left ~5 rolls, a log missed 1 time in 4, every one a "FAIL op1 loc … timed out" (Fen, Kit,
        // Mae, Ned Steel, 2026-11-22). CHOP_SECS gives ~12 rolls (3% miss)
        _ => v.into_iter().map(|a| match a {
            crate::exec::Action::OpLoc { op, id, x, z, until, resend, .. } => crate::exec::Action::OpLoc { op, id, x, z, until, timeout: CHOP_SECS, resend },
            a => a,
        }).collect(),
    }
}
pub const CHOP_SECS: u64 = 30;
/// a training chop timed out on one of the training trees: expected (a missed roll, the tree felled under someone
/// else), not a failure (rcarmy and role::failed skip it, as fleet.rs does its own loc timeouts)
pub fn chop_timed_out(f: &crate::exec::Fail) -> bool {
    f.kind == crate::exec::FailKind::Timeout && f.loc().is_some_and(|l| trees().contains(&l) || course_loc(l.0))
}
/// a Gnome course obstacle: another Steel on it (or its busy pipe/log) makes our op time out, expected
pub fn course_loc(l: u16) -> bool { l == LOG.loc || l == NET_UP.loc || l == BRANCH.loc || l == ROPE.loc || l == TREE_DOWN.loc || l == NET_OVER.loc || PIPES.iter().any(|p| p.loc == l) }
/// the open field between the trees and the castle (x0, z0, x1, z1) where the logs are lit: quest::Do::Light picks a
/// free tile in it (standable, no interactive loc on it, no fire burning there)
pub const FIRE_FIELD: (i32, i32, i32, i32) = (3189, 3228, 3199, 3250);

/// a fire (or any loc the server added) burns on this tile now: world.rs's loc changes, u16::MAX = deleted
fn loc_added(w: &World, x: i32, z: i32) -> bool { w.locs.get(&(x, z)).is_some_and(|v| v.iter().any(|(_, id)| *id != u16::MAX)) }

/// the map refuses a fire here: not standable, or an interactive loc covers it (firemaking.rs2 area_allow_loc_add:
/// map_locaddunsafe = any active loc's footprint, map_blocked). The field is full of 2x2 trees (webwalk locs.json:
/// 1276s at 3192,3238 / 3196,3242 / 3198,3236 …). Without the graph (unit tests) nothing is known: the refusal decides.
fn map_refuses(x: i32, z: i32) -> bool {
    let Some(g) = crate::webwalk::graph() else { return false };
    if !g.map.standable(x, z, 0) { return true; }
    (-3..=0).any(|dx| (-3..=0).any(|dz| g.locs.get(&(0, x + dx, z + dz)).is_some_and(|v| v.iter().any(|&(_, wd, ln, angle, _, _)| {
        let (wd, ln) = if angle == 1 || angle == 3 { (ln, wd) } else { (wd, ln) };
        -dx < wd && -dz < ln
    }))))
}

/// a fire can go here as far as we know: inside `field`, the map allows it, nothing burns there
pub fn fire_ok(w: &World, field: (i32, i32, i32, i32), x: i32, z: i32) -> bool {
    let (x0, z0, x1, z1) = field;
    (x0..=x1).contains(&x) && (z0..=z1).contains(&z) && !loc_added(w, x, z) && !map_refuses(x, z)
}

/// The tile to light the next log on: where we stand (fire_ok allows it and the last try wasn't refused there), else
/// the nearest other allowed tile of `field` (the adjacent ones first, rotated by time among equals so two Steels
/// don't pick one). `refused`: the last firemaking message was "You can't light a fire here." The step always lights
/// after moving, so the refusal is never read twice (the old step walked tile to tile on one refusal forever: Zed
/// Steel bounced 3197,3245 ↔ 3198,3230 for 22 min, 2026-11-22). None: no allowed tile left in the field.
pub fn fire_spot(w: &World, field: (i32, i32, i32, i32), refused: bool) -> Option<(i32, i32)> {
    let (px, pz, _) = w.pos()?;
    if !refused && fire_ok(w, field, px, pz) { return Some((px, pz)); }
    let (x0, z0, x1, z1) = field;
    let mut c: Vec<(i32, i32, i32)> = (x0..=x1).flat_map(|x| (z0..=z1).map(move |z| (x, z)))
        .filter(|&(x, z)| (x, z) != (px, pz) && fire_ok(w, field, x, z)).map(|(x, z)| (w.dist(x, z), x, z)).collect();
    let best = c.iter().map(|t| t.0).min()?;
    c.retain(|t| t.0 == best);
    let t = c[(w.frames as usize / 7) % c.len()];
    Some((t.1, t.2))
}

fn axe(w: &World) -> Result<Option<Do>, ()> { tool(w, AXES, super::prince::BOB, super::prince::AT_BOB, BOB_AXE_SLOT) }

/// None: no trees (fleet sites missing), so no logs to fletch or burn
fn chop() -> Option<Do> { (!trees().is_empty()).then_some(Do::Chop) }

/// headless arrows (arrows.rs2 make_headless_arrows: a feather on a shaft, 15 a use, 1 xp each, no delay)
pub const HEADLESS_ARROW: u16 = 53;
pub const FEATHER: u16 = crate::farm::FEATHER;
/// shafts that make a feather withdrawal worth the bank trip
const FEATHER_LOAD: u32 = 150;

fn fletch(w: &World) -> Option<Do> {
    // shafts and feathers: headless arrows first (15 xp a use on top of the shafts' 5 per log: the feathers the Steels
    // loot, or one brought by a PM meet when none are banked: chatmarket::meet_tick)
    let shafts = w.inv.count(crate::fleet::ARROW_SHAFT);
    if shafts > 0 && w.has(FEATHER) { return Some(Do::UseOnHeld { obj: FEATHER, onto: crate::fleet::ARROW_SHAFT, done: super::Done::Msg("You attach") }); }
    if shafts >= FEATHER_LOAD && w.bank_seen && w.bank.count(FEATHER) > 0 { return Some(Do::Withdraw { obj: FEATHER, booth: BOOTH }); }
    // the knife: held, else banked (see the module header: no source the Steels reach)
    if !held_any(w, &[KNIFE]) {
        return (!w.bank_seen || w.bank.count(KNIFE) > 0).then_some(Do::Withdraw { obj: KNIFE, booth: BOOTH });
    }
    if let Some(d) = axe(w).ok()? { return Some(d); }
    // a full load of logs: shafts (one Make X for the load; the shafts stack in one slot)
    if w.free_slots() == 0 && w.has(LOGS) { return Some(Do::Fletch { log: LOGS }); }
    if let Some(d) = room(w, &[LOGS, crate::fleet::ARROW_SHAFT, HEADLESS_ARROW]) { return Some(d); }
    chop()
}

/// burning, not cutting: the last woodcut/firemaking message was a fire's (stateless hysteresis: a full load is burnt
/// to the end, not one log cut per log lit)
fn burning(w: &World) -> bool {
    w.recent.iter().rev().find_map(|(_, m)| {
        if m.starts_with("You get some") { Some(false) }
        else if m.starts_with("The fire catches") || m.contains("can't light a fire") || m.starts_with("You attempt to light") { Some(true) }
        else { None }
    }).unwrap_or(false)
}

fn firemake(w: &World) -> Option<Do> {
    if let Some(d) = tool(w, &[TINDERBOX], super::vampire::LUMBRIDGE_SHOPKEEPER, super::vampire::AT_LUMBRIDGE_SHOP, LUMBRIDGE_TINDERBOX_SLOT).ok()? { return Some(d); }
    if w.has(LOGS) && (w.free_slots() == 0 || burning(w)) { return Some(Do::Light { log: LOGS, field: FIRE_FIELD }); }
    if let Some(d) = axe(w).ok()? { return Some(d); }
    if let Some(d) = room(w, &[LOGS]) { return Some(d); }
    chop()
}

// ---------- Thieving ----------

/// below this many hitpoints a failed pick (1 damage, 8-tick stun) is too close: no thieving (the role rests and fights)
const THIEVE_MIN_HP: u8 = 10;
fn thieve(w: &World) -> Option<Do> {
    let hp = w.stats.get(&STAT_HITPOINTS).map(|s| s.1).unwrap_or(0);
    (hp >= THIEVE_MIN_HP).then_some(Do::Pickpocket)
}

// ---------- Crafting (leather) ----------

/// Lumbridge east cow field (farm::COWS: cow 81 spawns x 3243-3261, z 3258-3295), next to the Al Kharid gate
pub const COW: u16 = 81;
pub const AT_COWS: (u8, i32, i32) = (0, crate::farm::COWS.camp.0, crate::farm::COWS.camp.1);
pub const COW_HIDE: u16 = crate::farm::COW_HIDE;
/// pack/obj.pack 1741=leather, 1733=needle, 1734=thread (both stackable, crafting.obj)
pub const LEATHER: u16 = 1741;
pub const NEEDLE: u16 = 1733;
pub const THREAD: u16 = 1734;
/// Ellis (npc 804 tanner, maps: 3276,3193 Al Kharid; the other spawn is the members-only Crafting Guild's): op3 opens the
/// tanner interface (pack/interface.pack 679), com_93 (8686) tans every hide we hold at 1 gp each, as many as our coins pay
pub const TANNER: u16 = 804;
pub const AT_TANNER: (u8, i32, i32) = (0, 3276, 3193);
pub const IF_TANNER: u16 = 679;
pub const TAN_ALL_SOFT: u16 = 8686;
/// Dommik (npc 545, 3322,3194): alkharid.inv craftingshop2(_free) stock5=needle → slot 4, stock6=thread → slot 5
pub const DOMMIK: u16 = 545;
pub const AT_DOMMIK: (u8, i32, i32) = (0, 3322, 3194);
const DOMMIK_NEEDLE_SLOT: usize = 4;
const DOMMIK_THREAD_SLOT: usize = 5;
/// the needle on leather opens leather_crafting (pack/interface.pack 2311)
pub const IF_LEATHER: u16 = 2311;
/// (level, product, its "make 10" button) best first: leather.dbrow levels, leather.rs2 [if_button,leather_crafting:com_N]
/// ×10 buttons (chaps com_123, body com_111, vambraces com_120, cowl com_129, boots com_117, gloves com_114)
pub const GEAR: [(u8, u16, u16); 6] = [(18, 1095, 8645), (14, 1129, 8633), (11, 1063, 8642), (9, 1167, 8651), (7, 1061, 8639), (1, 1059, 8636)];
pub const PRODUCTS: [u16; 6] = [1095, 1129, 1063, 1167, 1061, 1059];
/// one reel sews five items (%thread_used): a load of ≤ 25 leather takes 5; below this many we restock to THREAD_BUY
const THREAD_LOAD: u32 = 6;
const THREAD_BUY: u32 = 15;
/// coins held before the hides: the tanner takes 1 a hide (a load is ≤ 25), and a full pack can't take a withdraw
const COINS_LOAD: u32 = 40;

/// the "make 10" button for the best item `lvl` can sew
pub fn leather_button(lvl: u8) -> u16 { GEAR.iter().find(|(l, _, _)| lvl >= *l).map(|g| g.2).unwrap_or(GEAR[5].2) }

/// thread for a load: held, else banked, else Dommik's. Err: his shop is sold out
fn thread(w: &World) -> Result<Option<Do>, ()> {
    if w.inv.count(THREAD) >= THREAD_LOAD { return Ok(None); }
    if w.bank_seen && w.bank.count(THREAD) > 0 { return Ok(Some(Do::Withdraw { obj: THREAD, booth: BOOTH })); }
    if super::shop_out(DOMMIK) { return Err(()); }
    Ok(Some(Do::BuyN { npc: DOMMIK, at: AT_DOMMIK, obj: THREAD, slot: DOMMIK_THREAD_SLOT, n: THREAD_BUY }))
}

/// One load: kill cows to a full pack of hides, tan them all, sew them all, drop the products. The needle, thread and
/// coins come first, while the pack has room (a full pack's withdraw or purchase would bank the hides).
fn craft(w: &World) -> Option<Do> {
    let hides = w.inv.count(COW_HIDE);
    let leather = w.inv.count(LEATHER);
    if leather > 0 {
        if let Some(d) = tool(w, &[NEEDLE], DOMMIK, AT_DOMMIK, DOMMIK_NEEDLE_SLOT).ok()? { return Some(d); }
        if w.inv.count(THREAD) == 0 { return thread(w).ok()?; }
        return Some(Do::CraftLeather { button: leather_button(w.level(STAT_CRAFTING)) });
    }
    if PRODUCTS.iter().any(|o| w.has(*o)) { return Some(Do::DropAll { objs: &PRODUCTS }); }
    if hides > 0 && w.free_slots() == 0 && w.inv.count(crate::ids::COINS) > 0 {
        return Some(Do::NpcButton { npc: TANNER, op: 3, at: AT_TANNER, main: IF_TANNER, button: TAN_ALL_SOFT, done: super::Done::Lacks(COW_HIDE) });
    }
    if hides == 0 { if let Some(d) = room(w, &[]) { return Some(d); } }
    if let Some(d) = tool(w, &[NEEDLE], DOMMIK, AT_DOMMIK, DOMMIK_NEEDLE_SLOT).ok()? { return Some(d); }
    if let Some(d) = thread(w).ok()? { return Some(d); }
    // every banked coin (none banked: the treasury, Plan::NeedCoins)
    if w.inv.count(crate::ids::COINS) < COINS_LOAD { return Some(Do::Withdraw { obj: crate::ids::COINS, booth: BOOTH }); }
    Some(Do::KillAny { npc: COW, at: AT_COWS, drops: &[COW_HIDE] })
}

// ---------- Agility (Gnome Stronghold course, skill_agility/scripts/gnome_course.rs2) ----------

/// one course obstacle: op1 on loc `loc` at (x, z), done when `done` holds
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle { pub name: &'static str, pub loc: u16, pub x: i32, pub z: i32, pub done: super::Done }
use super::Done as D;
/// [oploc1,gnome_log_balance1] (2474,3435; locs.json lists it on level 1, a bridge tile: the player is on 0): forcemove
/// 7 south from the approach (2474,3436 → 2474,3429), then "...You make it safely to the other side."
pub const LOG: Obstacle = Obstacle { name: "log balance", loc: 2295, x: 2474, z: 3435, done: D::Msg("You make it safely") };
/// [oploc1,obstical_net2] (2471/2473/2475,3425): from the north only (coordz > the loc's), climbs to level 1, z - 2
pub const NET_UP: Obstacle = Obstacle { name: "obstacle net up", loc: 2285, x: 2473, z: 3425, done: D::Level(1) };
/// [oploc1,gnome_tree_branch_1] (1,2473,3422): to level 2 at the loc + (0, -2), 2473,3420
pub const BRANCH: Obstacle = Obstacle { name: "tree branch", loc: 2313, x: 2473, z: 3422, done: D::Level(2) };
/// [oploc1,balancing_rope] (2,2478,3420): forcemove 6 east, 2477 → 2483
pub const ROPE: Obstacle = Obstacle { name: "balancing rope", loc: 2312, x: 2478, z: 3420, done: D::Near(2483, 3420, 1) };
/// [oploc1,climbing_tree2] (2,2487,3420) → @climbdown_gnome_tree_branch: down to 0_38_53_55_28 = 2487,3420
pub const TREE_DOWN: Obstacle = Obstacle { name: "tree down", loc: 2315, x: 2487, z: 3420, done: D::Level(0) };
/// [oploc1,obstical_net3] (2483/2485/2487,3426): from the south only, lands z + 2 (3425 → 3427) on our x
pub const NET_OVER: Obstacle = Obstacle { name: "obstacle net over", loc: 2286, x: 2485, z: 3426, done: D::Near(2485, 3427, 1) };
/// [oploc1,gnome_obstacle_pipe] / [oploc1,loc_154] (2487,3431 / 2484,3431, the z 3435 ends refuse "can't enter the
/// pipe from this side"): in from loc + (0, -1), out at loc + (0, 6) (exactmove +3, teleport +1, exactmove +3, 3437).
/// Busy 12 ticks after anyone enters ("The pipe is being used"): the other pipe then.
pub const PIPES: [Obstacle; 2] = [
    Obstacle { name: "obstacle pipe", loc: 4058, x: 2487, z: 3431, done: D::Near(2487, 3437, 0) },
    Obstacle { name: "obstacle pipe", loc: 154, x: 2484, z: 3431, done: D::Near(2484, 3437, 0) },
];
/// the course's ground (x0, z0, x1, z1), every level: on it, the next obstacle is op'd from where we stand (the server
/// walks to it); off it, a trip to the log
pub const COURSE: (i32, i32, i32, i32) = (2466, 3412, 2492, 3442);
/// the log balance's approach tile
pub const COURSE_START: (u8, i32, i32) = (0, 2474, 3436);
/// the Stronghold's south gate (gnome_areagate 190, 5x2 at 2459,3383): its south entrance tile, where its op lands us
/// (loc + (2, 2)), and how near the south tile we cross ourselves instead of web walking it (Femi's chat)
pub const GATE: (u16, i32, i32) = (190, 2459, 3383);
pub const GATE_SOUTH: (i32, i32) = (2461, 3382);
pub const GATE_NORTH: (i32, i32) = (2461, 3385);
const GATE_NEAR: i32 = 12;
/// gnome_gate.rs2: a first entry from the south (%femi_help = 0) with Femi (grandtree_femi, she spawns at 2459,3382)
/// within 6 opens @grandtree_femi_boxes instead. "OK then." sets %femi_help = 2 (she also sneaks a Grand Tree quester in
/// for free later; "Sorry, I'm a bit busy." would cost 1000 coins then), forcewalks us to 2461,3380, and the next op crosses.
pub const FEMI_CHOICE: &str = "OK then.";

use super::boxes::Area;
/// this module's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&TUBE];
/// The pipes' tube: 2483..2488 x 3432..3435 (20 tiles) between the pipe locs. Sealed by
/// the collision map on every side (web walking: "no path ... 20 tiles searched", Cy/Gus Steel 2026-11-22): a relog or a
/// deploy mid-pipe leaves us inside. Out through the far loc at z 3435 (its script only refuses from z > the loc's:
/// forcewalk to z 3434, then exactmove to 3437).
pub const TUBE: Area = Area::room("train::in_tube", &[(0, 2483, 2488, 3432, 3435)], &[(0, 2485, 3433)]);

fn in_box(b: (i32, i32, i32, i32), x: i32, z: i32) -> bool { (b.0..=b.2).contains(&x) && (b.1..=b.3).contains(&z) }

/// The obstacle to take from (level, x, z): by level, then the ground boxes between the obstacles. None: off the course.
pub fn obstacle(w: &World) -> Option<Obstacle> {
    let (x, z, l) = w.pos()?;
    if !in_box(COURSE, x, z) { return None; }
    if TUBE.has(x, z, l) {
        return Some(if x <= 2485 { Obstacle { name: "pipe from inside", loc: 154, x: 2484, z: 3435, done: D::Near(2484, 3437, 0) } }
            else { Obstacle { name: "pipe from inside", loc: 4058, x: 2487, z: 3435, done: D::Near(2487, 3437, 0) } });
    }
    Some(match l {
        2 if x >= 2483 => TREE_DOWN,
        2 => ROPE,
        1 => BRANCH,
        _ if (2480..=2492).contains(&x) && z <= 3425 => NET_OVER,
        _ if (2480..=2492).contains(&x) && (3426..=3430).contains(&z) => {
            // the nearer pipe, the other one while the last op said it's in use
            let busy = w.recent.iter().rev().take(3).any(|(_, m)| m.contains("The pipe is being used"));
            let near = if (x - PIPES[0].x).abs() <= (x - PIPES[1].x).abs() { 0 } else { 1 };
            PIPES[if busy { 1 - near } else { near }]
        }
        _ if (2466..=2479).contains(&x) && (3426..=3430).contains(&z) => NET_UP,
        // the log is crossed from its approach tile (2474,3436) and ends at 3429: 3431..3435 is the log itself (a timeout
        // at 2474,3433 was an op from mid-way, Rex Steel 2026-11-22) and the pipes' exits are east: walk to the start
        _ if z >= COURSE_START.2 && (2470..=2478).contains(&x) => LOG,
        _ => return None,
    })
}

/// Stranded in the course (an upper platform, or the pipes' tube) whatever the bot is doing: the next obstacle from where
/// it stands, never a web walk (none leaves these spots). Used by the role's escapes and by recovery.
pub fn pocket_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
    let (x, z, l) = w.pos()?;
    if l == 0 && !TUBE.has(x, z, l) { return None; }
    let o = obstacle(w)?;
    Some(vec![crate::exec::Action::OpLoc { op: 1, id: o.loc, x: o.x, z: o.z, until: o.done.cond(), timeout: 30, resend: 20 }])
}

/// the actions of one agility step: the next obstacle, else the trip to the course (inside the Stronghold), else the
/// gate (near its south side), else the trip to the gate
pub fn agility_actions(w: &World) -> Vec<crate::exec::Action> {
    use crate::exec::{Action, Cond};
    use crate::webwalk::render::Goal;
    if let Some(o) = obstacle(w) {
        return vec![Action::OpLoc { op: 1, id: o.loc, x: o.x, z: o.z, until: o.done.cond(), timeout: 30, resend: 20 }];
    }
    let Some((x, z, l)) = w.pos() else { return vec![] };
    // the Stronghold's walls: x 2380..2500 north of the gate (Baxtorian Falls, 2511,3463, is outside)
    let inside = l == 0 && z >= GATE_NORTH.1 && (2380..=2500).contains(&x) && z <= 3520;
    if inside || l > 0 { return vec![Action::Travel(Goal::near(COURSE_START.0, COURSE_START.1, COURSE_START.2, 0))]; }
    if w.dist(GATE_SOUTH.0, GATE_SOUTH.1) <= GATE_NEAR && z < GATE.2 {
        // through, or Femi's chat (answered; the next step's op crosses)
        return vec![
            Action::OpLoc { op: 1, id: GATE.0, x: GATE.1, z: GATE.2, until: Cond::Any(vec![Cond::ChatOpen, Cond::Near(GATE_NORTH.0, GATE_NORTH.1, 0)]), timeout: 30, resend: 10 },
            Action::Dialog { choices: vec![FEMI_CHOICE], until: Cond::Lacks(u16::MAX), timeout: 30 },
        ];
    }
    vec![Action::Travel(Goal::near(0, GATE_SOUTH.0, GATE_SOUTH.1 - 1, 1))]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lvl(l: u8) -> u32 { (0..14_000_000u32).step_by(25).find(|x| crate::world::level_for_xp(*x) >= l).unwrap_or(0) }
    fn steel(stats: &[(u8, u8)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.bank_seen = true;
        for (s, l) in [(0u8, 45u8), (2, 42), (1, 30), (STAT_HITPOINTS, 38), (7, 20), (13, 29), (14, 20)].into_iter().chain(stats.iter().copied()) {
            w.stats.insert(s, (lvl(l), l));
        }
        w
    }
    fn give(w: &mut World, obj: u16, n: usize) {
        for _ in 0..n { if let Some(s) = w.inv.slots.iter_mut().find(|s| s.is_none()) { *s = Some((obj, 1)); } }
    }
    fn label(id: &str, w: &World) -> String { train(id, w, 0).map(|(l, _)| l).unwrap_or_default() }

    #[test]
    fn missing_reads_the_levels() {
        let w = steel(&[(STAT_FISHING, 5)]);
        assert_eq!(missing("auto:fishingcompo", &w).as_deref(), Some("Fishing 10 (have 5)"));
        assert_eq!(super::super::missing("auto:fishingcompo", &w).as_deref(), Some("Fishing 10 (have 5)"), "quest::missing gates it");
        assert_eq!(missing("auto:fishingcompo", &steel(&[(STAT_FISHING, 10)])), None);
        // desert rescue's smithing 20 is met at 29: only fletching
        assert_eq!(missing("auto:desertrescue", &steel(&[(STAT_FLETCHING, 3)])).as_deref(), Some("Fletching 10 (have 3)"));
        assert_eq!(missing("romeojuliet", &w), None);
    }

    #[test]
    fn fishing_buys_a_net_then_nets_shrimps() {
        let mut w = steel(&[(STAT_FISHING, 4)]);
        let (l, d) = train("auto:fishingcompo", &w, 0).unwrap();
        assert_eq!(l, "training Fishing 4/10");
        assert_eq!(d, Do::Buy { npc: GERRANT, at: AT_GERRANT, obj: NET, slot: 0 });
        w.bank_seen = false;
        assert_eq!(train("auto:fishingcompo", &w, 0).unwrap().1, Do::Withdraw { obj: NET, booth: BOOTH }, "an unseen bank is looked in first");
        w.bank_seen = true;
        give(&mut w, NET, 1);
        assert_eq!(train("auto:fishingcompo", &w, 0).unwrap().1, Do::FishSpot { ntype: SHRIMP_SPOT, at: SHRIMP_TILES });
        give(&mut w, RAW_SHRIMPS, 27);
        assert_eq!(train("auto:fishingcompo", &w, 0).unwrap().1, Do::DropAll { objs: FISH }, "a full pack drops the catch only");
        assert_eq!(train("auto:fishingcompo", &steel(&[(STAT_FISHING, 10)]), 0), None, "met: nothing to train");
    }

    #[test]
    fn a_pack_full_of_other_things_is_banked_first() {
        let mut w = steel(&[(STAT_FISHING, 4)]);
        give(&mut w, NET, 1);
        give(&mut w, 2142, 25);
        assert!(matches!(train("auto:fishingcompo", &w, 0).unwrap().1, Do::MakeRoom { .. }));
    }

    #[test]
    fn fletching_needs_a_knife_then_an_axe_then_logs() {
        // empty_pickaxe_shop_moves_training_on marks Bob (519, axes too) sold out meanwhile: no axe to buy, None below
        let _g = super::super::SHOP_OUT_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let mut w = steel(&[(STAT_FLETCHING, 1)]);
        assert_eq!(train("auto:desertrescue", &w, 0), None, "no knife held or banked: nothing (no source)");
        w.bank.slots = vec![Some((KNIFE, 1))];
        assert_eq!(train("auto:desertrescue", &w, 0).unwrap().1, Do::Withdraw { obj: KNIFE, booth: BOOTH });
        w.bank.slots = vec![];
        give(&mut w, KNIFE, 1);
        let (l, d) = train("auto:desertrescue", &w, 0).unwrap();
        assert_eq!(l, "training Fletching 1/10");
        assert_eq!(d, Do::Buy { npc: super::super::prince::BOB, at: super::super::prince::AT_BOB, obj: crate::fleet::AXE, slot: 1 });
        give(&mut w, 1353, 1); // a steel axe will do
        assert_eq!(Some(train("auto:desertrescue", &w, 0).unwrap().1), chop());
        give(&mut w, LOGS, 26);
        assert_eq!(train("auto:desertrescue", &w, 0).unwrap().1, Do::Fletch { log: LOGS });
    }

    #[test]
    fn fletching_makes_headless_arrows_from_shafts_and_feathers() {
        let mut w = steel(&[(STAT_FLETCHING, 5)]);
        give(&mut w, KNIFE, 1);
        give(&mut w, crate::fleet::AXE, 1);
        let stack = |w: &mut World, obj: u16, n: u32| { if let Some(s) = w.inv.slots.iter_mut().find(|s| s.is_none()) { *s = Some((obj, n)); } };
        stack(&mut w, crate::fleet::ARROW_SHAFT, 200);
        assert_eq!(Some(train("auto:desertrescue", &w, 0).unwrap().1), chop(), "no feathers anywhere: shafts as before (the meet asks for some)");
        w.bank.slots = vec![Some((FEATHER, 5000))];
        assert_eq!(train("auto:desertrescue", &w, 0).unwrap().1, Do::Withdraw { obj: FEATHER, booth: BOOTH }, "a load of shafts: the banked feathers");
        stack(&mut w, FEATHER, 5000);
        assert_eq!(train("auto:desertrescue", &w, 0).unwrap().1, Do::UseOnHeld { obj: FEATHER, onto: crate::fleet::ARROW_SHAFT, done: super::super::Done::Msg("You attach") });
    }

    #[test]
    fn firemaking_cuts_a_load_then_burns_it_all() {
        // empty_tinderbox_shop_skips_firemaking marks the shop sold out meanwhile
        let _g = super::super::SHOP_OUT_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let mut w = steel(&[(STAT_FIREMAKING, 1)]);
        assert_eq!(label("auto:seaslug", &w), "training Firemaking 1/30");
        assert_eq!(train("auto:seaslug", &w, 0).unwrap().1, Do::Buy { npc: 520, at: (0, 3209, 3247), obj: TINDERBOX, slot: 4 });
        give(&mut w, TINDERBOX, 1);
        assert!(matches!(train("auto:seaslug", &w, 0).unwrap().1, Do::Buy { obj: crate::fleet::AXE, .. }));
        give(&mut w, crate::fleet::AXE, 1);
        give(&mut w, LOGS, 3);
        w.recent.push_back((1, "You get some logs.".into()));
        assert_eq!(Some(train("auto:seaslug", &w, 0).unwrap().1), chop(), "cutting until the pack is full");
        give(&mut w, LOGS, 23);
        assert_eq!(train("auto:seaslug", &w, 0).unwrap().1, Do::Light { log: LOGS, field: FIRE_FIELD });
        w.inv.slots[5] = None; // one lit: still burning
        w.recent.push_back((2, "The fire catches and the logs begin to burn.".into()));
        assert_eq!(train("auto:seaslug", &w, 0).unwrap().1, Do::Light { log: LOGS, field: FIRE_FIELD });
    }

    #[test]
    fn empty_tinderbox_shop_skips_firemaking() {
        let _g = super::super::SHOP_OUT_TEST.lock().unwrap_or_else(|e| e.into_inner());
        struct Restock;
        impl Drop for Restock { fn drop(&mut self) { super::super::SHOP_OUT.lock().unwrap().remove(&520); } }
        let _r = Restock;
        let w = steel(&[(STAT_FIREMAKING, 1)]);
        super::super::note_failure("shop at npc 520: out of stock");
        assert_eq!(train("auto:seaslug", &w, 0), None);
    }

    #[test]
    fn thieving_picks_pockets_unless_hurt() {
        let w = steel(&[(STAT_THIEVING, 20)]);
        assert_eq!(train("auto:ikov", &w, 0), Some(("training Thieving 20/42".into(), Do::Pickpocket)));
        let mut hurt = steel(&[(STAT_THIEVING, 20)]);
        hurt.stats.insert(STAT_HITPOINTS, (lvl(38), 6));
        assert_eq!(train("auto:ikov", &hurt, 0), None);
    }

    #[test]
    fn a_skill_without_a_method_trains_nothing_for_that_quest() {
        // itexam: thieving is trainable but agility and herblore aren't, so training can't unlock it
        let w = steel(&[(STAT_AGILITY, 1), (STAT_HERBLORE, 1), (STAT_THIEVING, 5)]);
        assert_eq!(train("auto:itexam", &w, 0), None);
        // troll is Agility only (not in TRAIN_FOR, for its level-113 troll, but trainable)
        assert_eq!(train("auto:troll", &w, 0), Some(("training Agility 1/15".into(), Do::Agility)));
    }

    #[test]
    fn idle_training_picks_the_lowest_skill_under_the_cap() {
        let w = steel(&[(STAT_AGILITY, 12), (STAT_FISHING, 30), (STAT_FIREMAKING, 30), (STAT_FLETCHING, 30), (STAT_CRAFTING, 30)]);
        assert_eq!(idle_train(&w, 0), Some(("training Agility 12/30".into(), Do::Agility)));
        assert_eq!(idle_train(&w, 3), Some(("training Agility 12/30".into(), Do::Agility)), "the lowest, whatever the rotation");
        let all = steel(&[(STAT_AGILITY, 30), (STAT_FISHING, 30), (STAT_FIREMAKING, 30), (STAT_FLETCHING, 30), (STAT_CRAFTING, 30)]);
        assert_eq!(idle_train(&all, 0), None, "every skill at the cap: back to the pens");
    }

    #[test]
    fn grandtree_trains_agility_to_25() {
        let w = steel(&[(STAT_AGILITY, 7)]);
        assert_eq!(missing("auto:grandtree", &w).as_deref(), Some("Agility 25 (have 7)"));
        assert_eq!(train("auto:grandtree", &w, 0), Some(("training Agility 7/25".into(), Do::Agility)));
        assert_eq!(train("auto:grandtree", &steel(&[(STAT_AGILITY, 25)]), 0), None);
    }

    fn pos_l(x: i32, z: i32, l: u8) -> World { let mut w = World::default(); w.me.pos = Some((x, z, l)); w }
    fn op_of(v: &[crate::exec::Action]) -> Option<(u16, i32, i32)> {
        match v.first() { Some(crate::exec::Action::OpLoc { id, x, z, .. }) => Some((*id, *x, *z)), _ => None }
    }

    /// one obstacle per landing, in the course's order (gnome_course.rs2's movecoords)
    #[test]
    fn the_course_goes_obstacle_by_obstacle_from_where_we_stand() {
        let o = |x, z, l| obstacle(&pos_l(x, z, l));
        assert_eq!(o(2474, 3436, 0), Some(LOG), "the start");
        assert_eq!(o(2474, 3429, 0), Some(NET_UP), "after the log");
        assert_eq!(o(2473, 3424, 1), Some(BRANCH), "up the net");
        assert_eq!(o(2473, 3420, 2), Some(ROPE), "up the branch");
        assert_eq!(o(2483, 3420, 2), Some(TREE_DOWN), "across the rope");
        assert_eq!(o(2487, 3420, 0), Some(NET_OVER), "down the tree");
        assert_eq!(o(2486, 3427, 0), Some(PIPES[0]), "over the net: the nearer pipe");
        assert_eq!(o(2483, 3427, 0), Some(PIPES[1]));
        assert_eq!(o(2487, 3437, 0), None, "out of the pipe: walk back to the log start for the next lap");
        assert_eq!(o(2461, 3386, 0), None, "inside the gate: off the course");
        // each landing meets its own obstacle's done (and not the one before's start)
        let lands = [(LOG, (2474, 3429, 0)), (NET_UP, (2473, 3424, 1)), (BRANCH, (2473, 3420, 2)), (ROPE, (2483, 3420, 2)),
            (TREE_DOWN, (2487, 3420, 0)), (NET_OVER, (2486, 3427, 0)), (PIPES[0], (2487, 3437, 0)), (PIPES[1], (2484, 3437, 0))];
        for (ob, (x, z, l)) in lands {
            if let D::Msg(_) = ob.done { continue; }
            assert!(ob.done.cond().eval(&pos_l(x, z, l), 0), "{} landing {x},{z},{l}", ob.name);
        }
        assert!(!NET_OVER.done.cond().eval(&pos_l(2486, 3425, 0), 0), "the net's start isn't its landing");
        assert!(!ROPE.done.cond().eval(&pos_l(2477, 3420, 2), 0));
    }

    #[test]
    fn course_pockets_get_the_obstacle_chain_not_a_trip() {
        use crate::exec::Action;
        let op = |x, z, l| pocket_actions(&pos_l(x, z, l)).and_then(|v| op_of(&v));
        // the upper platform, doing anything: the rope; across it the tree down
        assert_eq!(op(2473, 3420, 2), Some((ROPE.loc, ROPE.x, ROPE.z)));
        assert_eq!(op(2483, 3420, 2), Some((TREE_DOWN.loc, TREE_DOWN.x, TREE_DOWN.z)));
        // inside the pipes' tube (Cy Steel 2487,3433): the far loc at z 3435, from either side
        assert_eq!(op(2487, 3433, 0), Some((4058, 2487, 3435)));
        assert_eq!(op(2484, 3433, 0), Some((154, 2484, 3435)));
        let v = pocket_actions(&pos_l(2487, 3433, 0)).unwrap();
        assert!(matches!(v.as_slice(), [Action::OpLoc { until, .. }] if until.eval(&pos_l(2487, 3437, 0), 0)));
        assert_eq!(op_of(&agility_actions(&pos_l(2487, 3433, 0))), op_of(&v));
        // the ground is webwalked as before
        assert!(pocket_actions(&pos_l(2487, 3437, 0)).is_none());
        assert!(pocket_actions(&pos_l(2474, 3436, 0)).is_none());
    }

    #[test]
    fn a_busy_pipe_takes_the_other() {
        let mut w = pos_l(2486, 3427, 0);
        w.recent.push_back((1, "The pipe is being used".into()));
        assert_eq!(obstacle(&w), Some(PIPES[1]));
    }

    #[test]
    fn agility_gets_there_through_the_gate() {
        use crate::exec::Action;
        // the course: the obstacle op alone
        assert_eq!(op_of(&agility_actions(&pos_l(2473, 3420, 2))), Some((ROPE.loc, ROPE.x, ROPE.z)));
        // far away (Lumbridge): to the gate's south side, not through it (Femi)
        let v = agility_actions(&pos_l(3222, 3218, 0));
        assert!(matches!(v.as_slice(), [Action::Travel(g)] if g.center() == (0, GATE_SOUTH.0, GATE_SOUTH.1 - 1)), "{v:?}");
        // at the gate (or where Femi's boxes left us): its op, then her chat answered
        for (x, z) in [GATE_SOUTH, (2461, 3380)] {
            let v = agility_actions(&pos_l(x, z, 0));
            assert_eq!(op_of(&v), Some(GATE), "{x},{z}");
            assert!(matches!(&v[1], Action::Dialog { choices, .. } if choices == &vec![FEMI_CHOICE]));
        }
        // inside: to the log
        let v = agility_actions(&pos_l(GATE_NORTH.0, GATE_NORTH.1, 0));
        assert!(matches!(v.as_slice(), [Action::Travel(g)] if g.center() == COURSE_START), "{v:?}");
        // at the log's start: the log; mid-log (2474,3433) or at a pipe's exit: back to the start tile, never an op from there
        assert_eq!(op_of(&agility_actions(&pos_l(2474, 3436, 0))), Some((LOG.loc, LOG.x, LOG.z)));
        for (x, z) in [(2474, 3433), (2487, 3437)] {
            let v = agility_actions(&pos_l(x, z, 0));
            assert!(matches!(v.as_slice(), [Action::Travel(g)] if g.center() == COURSE_START), "{x},{z}: {v:?}");
        }
        // a busy obstacle's timeout is a wait, not a failure
        let f = crate::exec::Fail::new("op1 loc 2295 at 2474,3435: timed out at Some((2474, 3433, 0))".into(), agility_actions(&pos_l(2474, 3436, 0)).first().cloned());
        assert!(chop_timed_out(&f));
        // Baxtorian Falls (east of the Stronghold wall) is outside
        let v = agility_actions(&pos_l(2511, 3463, 0));
        assert!(matches!(v.as_slice(), [Action::Travel(g)] if g.center().1 == GATE_SOUTH.0), "{v:?}");
    }

    #[test]
    fn crafting_kills_cows_tans_the_load_then_sews_it() {
        let _g = super::super::SHOP_OUT_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let ew = "auto:elemental_workshop";
        let mut w = steel(&[(STAT_CRAFTING, 1)]);
        let (l, d) = train(ew, &w, 0).unwrap();
        assert_eq!(l, "training Crafting 1/20");
        assert_eq!(d, Do::Buy { npc: DOMMIK, at: AT_DOMMIK, obj: NEEDLE, slot: 4 }, "the needle first, while the pack has room");
        give(&mut w, NEEDLE, 1);
        assert_eq!(train(ew, &w, 0).unwrap().1, Do::BuyN { npc: DOMMIK, at: AT_DOMMIK, obj: THREAD, slot: 5, n: 15 });
        w.bank.slots = vec![Some((THREAD, 30))];
        assert_eq!(train(ew, &w, 0).unwrap().1, Do::Withdraw { obj: THREAD, booth: BOOTH }, "banked thread before the shop");
        w.bank.slots = vec![];
        w.inv.slots[1] = Some((THREAD, 15));
        assert_eq!(train(ew, &w, 0).unwrap().1, Do::Withdraw { obj: crate::ids::COINS, booth: BOOTH }, "coins for the tanner first");
        w.inv.slots[2] = Some((crate::ids::COINS, 100));
        let kill = Do::KillAny { npc: COW, at: AT_COWS, drops: &[COW_HIDE] };
        assert_eq!(train(ew, &w, 0).unwrap().1, kill);
        give(&mut w, COW_HIDE, 10);
        assert_eq!(train(ew, &w, 0).unwrap().1, kill, "hides to a full pack");
        give(&mut w, COW_HIDE, 15);
        assert_eq!(w.free_slots(), 0);
        assert_eq!(train(ew, &w, 0).unwrap().1, Do::NpcButton { npc: TANNER, op: 3, at: AT_TANNER, main: IF_TANNER, button: TAN_ALL_SOFT, done: super::super::Done::Lacks(COW_HIDE) });
        for s in w.inv.slots.iter_mut() { if *s == Some((COW_HIDE, 1)) { *s = Some((LEATHER, 1)); } }
        assert_eq!(train(ew, &w, 0).unwrap().1, Do::CraftLeather { button: 8636 }, "gloves at level 1");
        w.stats.insert(STAT_CRAFTING, (lvl(14), 14));
        assert_eq!(train(ew, &w, 0).unwrap().1, Do::CraftLeather { button: 8633 }, "a body at 14");
        for s in w.inv.slots.iter_mut() { if *s == Some((LEATHER, 1)) { *s = Some((1129, 1)); } }
        assert_eq!(train(ew, &w, 0).unwrap().1, Do::DropAll { objs: &PRODUCTS }, "the load's products dropped");
        // no thread left mid-load: the shop (or the bank), not the sewing
        for s in w.inv.slots.iter_mut() { if *s == Some((1129, 1)) { *s = Some((LEATHER, 1)); } }
        w.inv.slots[1] = None;
        assert!(matches!(train(ew, &w, 0).unwrap().1, Do::BuyN { obj: THREAD, .. }));
    }

    #[test]
    fn crafting_trains_to_18_for_a_steel_short_of_mining_and_stops_at_20() {
        let mut w = steel(&[(STAT_CRAFTING, 5), (STAT_MINING, 19)]);
        assert_eq!(label("auto:elemental_workshop", &w), "", "Mining has no method: not for Elemental Workshop");
        assert_eq!(label("auto:druidspirit", &w), "training Crafting 5/18");
        w.stats.insert(STAT_CRAFTING, (lvl(20), 20));
        w.stats.insert(STAT_MINING, (lvl(20), 20));
        assert!(train("auto:elemental_workshop", &w, 0).is_none() && train("auto:druidspirit", &w, 0).is_none());
        assert_eq!(leather_button(20), 8645, "chaps from 18");
        assert_eq!(leather_button(10), 8651, "a cowl at 9-10");
    }

    #[test]
    fn every_target_is_a_compiled_quest_with_requirements() {
        for id in TRAIN_FOR {
            assert!(reqs(id).is_some(), "{id}");
            assert!(super::super::quest(id).is_some(), "{id}: no quest-graph entry");
        }
    }

    #[test]
    fn trees_come_from_the_generated_site_list() {
        let t = trees();
        assert!(t.len() >= 6, "{t:?}");
        let gen: Vec<crate::claims::Key> = crate::fleet::sites().site("trees_normal").unwrap().locs.iter().map(|l| (l[0] as u16, l[1], l[2])).collect();
        for k in t { assert!(gen.contains(k), "{k:?} not a generated trees_normal"); }
        // dropped by the site filter (hostile spawns near): never chopped
        assert!(!t.iter().any(|&(_, x, z)| (x, z) == (3183, 3238)));
        assert_eq!(trees_near(&[[1278, 3185, 3241], [1276, 3187, 3254], [1278, 3300, 3241]]), vec![(1278, 3185, 3241), (1276, 3187, 3254)], "every id within TREE_R only");
    }

    fn at(x: i32, z: i32) -> World { let mut w = World::default(); w.me.pos = Some((x, z, 0)); w }

    fn op_at(v: &[crate::exec::Action]) -> Option<crate::claims::Key> {
        match v.first() { Some(crate::exec::Action::OpLoc { id, x, z, .. }) => Some((*id, *x, *z)), _ => None }
    }

    /// two Steels by the same trees chop two trees (claims), and a claimed tree felled is waited on, not op'd: Sol and
    /// Ada Steel both walked to 3187,3239 and one waited out 15 s on the stump, six in a row (2026-11-22)
    #[test]
    fn steels_chop_different_trees_and_wait_on_a_stump() {
        let t = trees();
        let &(id, x, z) = t.first().expect("trees_normal");
        let mut w = at(x - 1, z);
        w.inv.slots = vec![None; 28];
        let (mut a, mut b) = (crate::task::gather::State::default(), crate::task::gather::State::default());
        let ta = op_at(&chop_actions("TestA Steel", &w, &mut a));
        let tb = op_at(&chop_actions("TestB Steel", &w, &mut b));
        assert!(ta.is_some() && tb.is_some() && ta != tb, "{ta:?} {tb:?}");
        assert_eq!(op_at(&chop_actions("TestA Steel", &w, &mut a)), ta, "a Steel keeps its standing tree");
        // A's tree is a stump now (felled: the next loc stage): no op on it
        let (_, sx, sz) = ta.unwrap();
        w.locs.insert((sx, sz), vec![(0, 1342)]);
        let v = chop_actions("TestA Steel", &w, &mut a);
        assert!(op_at(&v).is_none_or(|k| (k.1, k.2) != (sx, sz)), "op'd the stump: {v:?}");
        let _ = id;
    }

    #[test]
    fn a_chop_waits_out_a_bronze_axe_and_its_timeout_is_no_failure() {
        let w = at(3190, 3250);
        let v = chop_actions("TestC Steel", &w, &mut crate::task::gather::State::default());
        let Some(crate::exec::Action::OpLoc { id, x, z, timeout, .. }) = v.first().cloned() else { panic!("no chop: {v:?}") };
        assert_eq!(timeout, CHOP_SECS);
        let f = crate::exec::Fail::new(format!("op1 loc {id} at {x},{z}: timed out at None"), v.first().cloned());
        assert!(chop_timed_out(&f));
        let door = crate::exec::Action::OpLoc { op: 1, id: 1530, x: 3190, z: 3250, until: crate::exec::Cond::InvFull, timeout: 15, resend: 5 };
        assert!(!chop_timed_out(&crate::exec::Fail::new("op1 loc 1530 at 3190,3250: timed out".into(), Some(door))), "a quest loc's timeout counts");
        assert!(!chop_timed_out(&crate::exec::Fail::new(format!("op1 loc {id} at {x},{z}: I can't reach that"), v.first().cloned())));
    }

    #[test]
    fn a_fire_goes_where_we_stand_unless_refused_or_burning() {
        let mut w = at(3195, 3240);
        assert_eq!(fire_spot(&w, FIRE_FIELD, false), Some((3195, 3240)), "a free tile: light here");
        let s = fire_spot(&w, FIRE_FIELD, true).unwrap();
        assert!(s != (3195, 3240) && w.dist(s.0, s.1) == 1, "refused: an adjacent tile, {s:?}");
        // a fire on our tile (LOC_ADD_CHANGE seen): move; a fire next to us: not that tile
        w.locs.insert((3195, 3240), vec![(10, 2732)]);
        let s = fire_spot(&w, FIRE_FIELD, false).unwrap();
        assert!(s != (3195, 3240) && w.dist(s.0, s.1) == 1);
        for x in 3194..=3196 { for z in 3239..=3241 { if (x, z) != (3195, 3240) { w.locs.insert((x, z), vec![(10, 2732)]); } } }
        let s = fire_spot(&w, FIRE_FIELD, false).unwrap();
        assert_eq!(w.dist(s.0, s.1), 2, "ring 1 all burning: ring 2, {s:?}");
        // a burnt-out fire (LOC_DEL) is free again
        w.locs.insert((3195, 3240), vec![(10, u16::MAX)]);
        assert_eq!(fire_spot(&w, FIRE_FIELD, false), Some((3195, 3240)));
        // outside the field (at the trees): to the field
        let w = at(3186, 3256);
        let (x, z) = fire_spot(&w, FIRE_FIELD, false).unwrap();
        assert!(fire_ok(&w, FIRE_FIELD, x, z));
    }
}
