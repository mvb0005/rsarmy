// Fleet site workers never loop on a node they can't work (2026-11-17: woodcutters and Diggers re-clicked one tree or
// rock for 30+ minutes with no xp: no axe and no coins, a level under the site's after an xp rollback, a home rock they
// couldn't mine). What fleet::plan does in each case, no server needed.
use std::sync::{Arc, Mutex};
use std::time::Instant;

use swarm::army::{stage, Job, Member, Shared};
use swarm::exec::Action;
use swarm::fleet::{self, Rot};
use swarm::world::World;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
type Routes = std::collections::HashMap<String, swarm::routes::Route>;

fn routes() -> Routes {
    fleet::load_sites(&format!("{DATA}/fleet-sites.json")).unwrap();
    let mut rt = swarm::routes::load(&format!("{DATA}/routes.json")).unwrap();
    rt.extend(swarm::routes::load(&format!("{DATA}/fleet-routes.json")).unwrap());
    rt
}
fn member(name: &str, job: Job, site: &str) -> Member { Member { name: name.into(), job, stage: stage::DONE, retired: false, site: Some(site.into()), anvil: None } }
fn shared(roster: Vec<Member>, tag: &str) -> Arc<Mutex<Shared>> {
    let path = std::env::temp_dir().join(format!("fleet-dead-nodes-{tag}-{}.json", std::process::id()));
    Arc::new(Mutex::new(Shared { roster, roster_path: path.to_string_lossy().into_owned(), ..Default::default() }))
}
/// a bot on `at` with these (stat, level)s and inventory
fn bot(at: [i32; 2], stats: &[(u8, u8)], inv: &[(u16, u32)]) -> World {
    let mut w = World::default();
    w.me.pos = Some((at[0], at[1], 0));
    w.inv.slots = vec![None; 28];
    for (i, it) in inv.iter().enumerate() { w.inv.slots[i] = Some(*it); }
    w.stats.insert(fleet::STAT_FISHING, (0, 1));
    for (s, l) in stats { w.stats.insert(*s, (0, *l)); }
    w
}
fn center(site: &str) -> [i32; 2] { fleet::sites().site(site).unwrap().center }
fn locs(site: &str) -> Vec<(u16, i32, i32)> { fleet::sites().site(site).unwrap().locs.iter().map(|l| (l[0] as u16, l[1], l[2])).collect() }
fn oploc(p: &[Action]) -> Option<(u16, i32, i32)> { match p.first() { Some(Action::OpLoc { id, x, z, .. }) => Some((*id, *x, *z)), _ => None } }
fn site_of(sh: &Arc<Mutex<Shared>>, name: &str) -> Option<String> { sh.lock().unwrap().roster.iter().find(|m| m.name == name).and_then(|m| m.site.clone()) }

const PICK: (u16, u32) = (swarm::ids::BRONZE_PICKAXE, 1);
const MINING: u8 = swarm::ids::STAT_MINING;

/// One Digger per rock; a home rock out of reach or timed out is skipped (rotation over the rocks nobody owns), and one
/// mark never shifts the other Diggers' rocks.
#[test]
fn digger_home_rock_falls_back() {
    let rt = routes();
    let site = "iron_zoo";
    let rocks = locs(site);
    let (a, b) = (member("A Digger", Job::Digger, site), member("B Digger", Job::Digger, site));
    let sh = shared(vec![a.clone(), b.clone()], "home");
    let w = bot(center(site), &[(MINING, 20)], &[PICK]);
    // healthy: the n-th Digger by name works the n-th rock and remembers it as home
    let mut ra = Rot::default();
    assert_eq!(oploc(&fleet::plan(&a, &w, &rt, &mut ra, &sh)), Some(rocks[0]));
    assert_eq!(ra.gather.home, Some(rocks[0]));
    assert_eq!(oploc(&fleet::plan(&b, &w, &rt, &mut Rot::default(), &sh)), Some(rocks[1]));
    // a rock given up on earlier (before ranks shifted) is not this home rock
    ra.gather.home_dead = Some((rocks[5], Instant::now()));
    assert_eq!(oploc(&fleet::plan(&a, &w, &rt, &mut ra, &sh)), Some(rocks[0]));
    // given up on (think: HOME_FAILS timeouts in a row): a rock no Digger owns (index ≥ 2), not home
    ra.gather.home_dead = Some((rocks[0], Instant::now()));
    for _ in 0..5 {
        let r = oploc(&fleet::plan(&a, &w, &rt, &mut ra, &sh)).expect("an op on another rock");
        assert!(rocks[2..].contains(&r), "{r:?} is A's or B's rock");
        assert_eq!(ra.gather.home, None, "not home while it's skipped");
    }
    // one bot's "can't reach" is no proof (a click mid-walk): A still works its rock
    assert!(!sh.lock().unwrap().fleet.claims.refuse("X", rocks[0]));
    assert_eq!(oploc(&fleet::plan(&a, &w, &rt, &mut Rot::default(), &sh)), Some(rocks[0]));
    // a second bot's too: out of reach fleet-wide, A works another rock, and B keeps its own
    assert!(sh.lock().unwrap().fleet.claims.refuse("Y", rocks[0]));
    let r = oploc(&fleet::plan(&a, &w, &rt, &mut Rot::default(), &sh)).unwrap();
    assert!(rocks[2..].contains(&r), "{r:?}");
    assert_eq!(oploc(&fleet::plan(&b, &w, &rt, &mut Rot::default(), &sh)), Some(rocks[1]), "a mark shifted B's rock");
}

/// Under the site's level (the 18:23 rollback: Mining 16 → 14 at an iron site): reassigned, never a click on the rock.
#[test]
fn under_level_worker_is_reassigned() {
    let rt = routes();
    let site = "iron_zoo";
    let m = member("C Digger", Job::Digger, site);
    let sh = shared(vec![m.clone()], "level");
    let p = fleet::plan(&m, &bot(center(site), &[(MINING, 14)], &[PICK]), &rt, &mut Rot::default(), &sh);
    assert!(oploc(&p).is_none(), "clicked a rock it can't mine: {p:?}");
    let now = site_of(&sh, "C Digger").expect("a site");
    assert_ne!(now, site);
    assert!(fleet::sites().site(&now).unwrap().min <= 14, "dealt {now}");
}

/// Every loc of the site marked out of reach (false marks did this to all 9 willow_rimmington willows): try them all
/// anyway, never an empty plan that leaves the worker "thinking" on the spot.
#[test]
fn site_with_every_loc_marked_tries_them_all() {
    let rt = routes();
    let site = "iron_fight_arena";
    let m = member("D Digger", Job::Digger, site);
    let sh = shared(vec![m.clone()], "empty");
    { let mut s = sh.lock().unwrap(); for l in locs(site) { s.fleet.claims.refuse("X", l); s.fleet.claims.refuse("Y", l); } }
    let p = fleet::plan(&m, &bot(center(site), &[(MINING, 20)], &[PICK]), &rt, &mut Rot::default(), &sh);
    assert!(oploc(&p).is_some_and(|l| locs(site).contains(&l)), "{p:?}");
    assert_eq!(site_of(&sh, "D Digger").as_deref(), Some(site));
}

/// No axe, no coins, an empty bank, nothing to sell (a broken axe from the lost-axe event sells for nothing): off to earn
/// the price at the Lumbridge thieving spot, never clicking trees without the tool; at the spot with no mark in sight, wait.
#[test]
fn broke_woodcutter_without_axe_earns_the_price() {
    let rt = routes();
    let site = "trees_normal";
    let m = member("E Cutter", Job::Woodcutter, site);
    let sh = shared(vec![m.clone()], "axe");
    let mut w = bot(center(site), &[(fleet::STAT_WOODCUTTING, 14)], &[(494, 1)]);
    w.bank_seen = true;
    let p = fleet::plan(&m, &w, &rt, &mut Rot::default(), &sh);
    assert!(!p.is_empty() && oploc(&p).is_none(), "{p:?}");
    assert!(!p.iter().any(|a| matches!(a, Action::Shop { .. })), "tried to sell the broken axe: {p:?}");
    let thieve = fleet::sites().sites.iter().find(|s| s.kind == "thieve").unwrap().center;
    let mut w2 = bot(thieve, &[(fleet::STAT_WOODCUTTING, 14)], &[]);
    w2.bank_seen = true;
    let p = fleet::plan(&m, &w2, &rt, &mut Rot::default(), &sh);
    assert!(matches!(p.as_slice(), [Action::WalkNear(x, z, _)] if [*x, *z] == thieve), "{p:?}");
    // exactly the list price (16) isn't enough while Bob's stock is low (17-18): keep picking pockets, not off to Bob's
    let mut w3 = bot(thieve, &[(fleet::STAT_WOODCUTTING, 14)], &[(swarm::ids::COINS, 16)]);
    w3.bank_seen = true;
    let p = fleet::plan(&m, &w3, &rt, &mut Rot::default(), &sh);
    assert!(matches!(p.as_slice(), [Action::WalkNear(..)]), "with 16 coins: {p:?}");
    // with the margin: buy (a trip to Bob's or the shop itself, never a click on a tree)
    let mut w4 = bot(thieve, &[(fleet::STAT_WOODCUTTING, 14)], &[(swarm::ids::COINS, 20)]);
    w4.bank_seen = true;
    let p = fleet::plan(&m, &w4, &rt, &mut Rot::default(), &sh);
    assert!(!p.is_empty() && oploc(&p).is_none() && !matches!(p.as_slice(), [Action::WalkNear(x, z, _)] if [*x, *z] == thieve), "with 20 coins: {p:?}");
}
