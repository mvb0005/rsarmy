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
//! - Agility, Herblore: no method (the Gnome course has no web walking path; herbs are members drops), so a quest that
//!   needs them isn't trained for at all.
//!
//! Every step of one skill, tool fetches included, carries the same label "training <Skill> n/m": quest::role restarts
//! its failure count on a label change.
use super::Do;
use crate::world::World;

pub const STAT_WOODCUTTING: u8 = 8;
pub const STAT_FLETCHING: u8 = 9;
pub const STAT_FISHING: u8 = 10;
pub const STAT_FIREMAKING: u8 = 11;
pub const STAT_SMITHING: u8 = 13;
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
];

/// The quests outside ORDER that the Steels train toward, nearest to runnable first (docs/quest-auto-coverage.md:
/// fishingcompo 2/5, desertrescue, seaslug 3/10). Not troll (a level-113 troll; Agility has no method), itexam (Agility,
/// Herblore) or ikov (dead stage 2: 47k Thieving xp toward a quest that can't run would replace the Steels' combat).
pub const TRAIN_FOR: &[&str] = &["auto:fishingcompo", "auto:desertrescue", "auto:seaslug"];

pub fn reqs(id: &str) -> Option<&'static [(u8, u8)]> { REQS.iter().find(|(q, _)| *q == id).map(|(_, r)| *r) }

pub fn skill_name(stat: u8) -> &'static str {
    match stat {
        STAT_WOODCUTTING => "Woodcutting", STAT_FLETCHING => "Fletching", STAT_FISHING => "Fishing", STAT_FIREMAKING => "Firemaking",
        STAT_SMITHING => "Smithing", STAT_HERBLORE => "Herblore", STAT_AGILITY => "Agility", STAT_THIEVING => "Thieving", _ => "a skill",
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

pub fn has_method(stat: u8) -> bool { matches!(stat, STAT_FISHING | STAT_FLETCHING | STAT_FIREMAKING | STAT_THIEVING) }

fn method(stat: u8, w: &World) -> Option<Do> {
    match stat {
        STAT_FISHING => fish(w),
        STAT_FLETCHING => fletch(w),
        STAT_FIREMAKING => firemake(w),
        STAT_THIEVING => thieve(w),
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
    f.kind == crate::exec::FailKind::Timeout && f.loc().is_some_and(|l| trees().contains(&l))
}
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

fn fletch(w: &World) -> Option<Do> {
    // the knife: held, else banked (see the module header: no source the Steels reach)
    if !held_any(w, &[KNIFE]) {
        return (!w.bank_seen || w.bank.count(KNIFE) > 0).then_some(Do::Withdraw { obj: KNIFE, booth: BOOTH });
    }
    if let Some(d) = axe(w).ok()? { return Some(d); }
    // a full load of logs: shafts (one Make X for the load; the shafts stack in one slot)
    if w.free_slots() == 0 && w.has(LOGS) { return Some(Do::Fletch { log: LOGS }); }
    if let Some(d) = room(w, &[LOGS, crate::fleet::ARROW_SHAFT]) { return Some(d); }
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
        assert_eq!(train("auto:troll", &w, 0), None);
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
