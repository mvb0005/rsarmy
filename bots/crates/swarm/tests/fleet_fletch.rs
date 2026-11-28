//! Fletching (user, 2026-11-20): the tier swaps between normal trees (shafts), oaks and willows, on the real site data.
use swarm::army::{Job, Live, Member, Shared};
use swarm::fleet;

fn load() { let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data"); let _ = fleet::load_sites(&format!("{data}/fleet-sites.json")); }

fn site_of(tier: usize) -> String {
    fleet::sites().sites.iter().find(|x| x.kind == "wc" && fleet::wc_tier(x) == tier).map(|x| x.name.clone()).unwrap()
}

fn bot(s: &mut Shared, name: &str, site: &str, wc: u8, fletch: Option<u8>) {
    // (fletch_swaps saves the roster: keep it out of the source tree)
    s.roster_path = std::env::temp_dir().join("fleet_fletch_roster.json").to_string_lossy().into_owned();
    s.roster.push(Member { name: name.into(), job: Job::Woodcutter, stage: 0, retired: false, site: Some(site.into()), anvil: None });
    s.live.insert(name.into(), Live { online: true, ..Default::default() });
    s.fleet.stats.insert(name.into(), ([wc, 1, 1, 1, 1, 1], [0; 6]));
    if let Some(f) = fletch { s.fleet.fletch.insert(name.into(), f); }
}
fn site(s: &Shared, name: &str) -> String { s.roster.iter().find(|m| m.name == name).unwrap().site.clone().unwrap() }

/// a shaft maker with Fletching 20 trades places with the oak cutter with the least Fletching; nobody moves while
/// nobody qualifies, and once nobody lower is left the normal trees keep their shaft makers
#[test]
fn shaft_crew_moves_up_one_for_one() {
    load();
    let (normal, oak, willow) = (site_of(0), site_of(1), site_of(2));
    let mut s = Shared::default();
    bot(&mut s, "Ada Hewer", &normal, 20, Some(19));
    bot(&mut s, "Bo Hewer", &oak, 25, Some(1));
    bot(&mut s, "Cy Hewer", &oak, 25, None);
    bot(&mut s, "Dee Hewer", &willow, 40, Some(1));
    let mut moves = 0;
    fleet::fletch_swaps_for_test(&mut s, &mut moves);
    assert_eq!(moves, 0, "Fletching 19: not yet");
    s.fleet.fletch.insert("Ada Hewer".into(), 20);
    fleet::fletch_swaps_for_test(&mut s, &mut moves);
    assert_eq!(site(&s, "Ada Hewer"), oak, "up to the oaks");
    assert_eq!(site(&s, "Bo Hewer"), normal, "Bo (Fletching 1, sorted first by name over Cy's unknown 1) takes the place");
    assert_eq!(site(&s, "Dee Hewer"), willow, "willows untouched: nobody at the oaks has 35");
    // everyone at the oaks with 20+, the shaft maker too: nobody lower to swap in, the normal trees stay staffed
    let mut s = Shared::default();
    bot(&mut s, "Ada Hewer", &normal, 40, Some(30));
    bot(&mut s, "Bo Hewer", &oak, 40, Some(25));
    let mut moves = 0;
    fleet::fletch_swaps_for_test(&mut s, &mut moves);
    assert_eq!((moves, site(&s, "Ada Hewer")), (0, normal), "Bo has 20+: no swap, Ada keeps making shafts");
}

/// a woodcutter needs the next tier's Woodcutting too
#[test]
fn swap_needs_the_woodcutting() {
    load();
    let (normal, oak) = (site_of(0), site_of(1));
    let mut s = Shared::default();
    bot(&mut s, "Ada Hewer", &normal, 14, Some(30));
    bot(&mut s, "Bo Hewer", &oak, 25, Some(1));
    let mut moves = 0;
    fleet::fletch_swaps_for_test(&mut s, &mut moves);
    assert_eq!(moves, 0, "Woodcutting 14 can't cut oaks");
}

/// tree tiers (user, 2026-11-20: "assign the bot to trees, sites are less important"): two woodcutters standing in one
/// place claim two different normal trees; one far from every tree web-walks to its claimed tree first
#[test]
fn tier_woodcutters_claim_their_own_trees() {
    load();
    let rt: std::collections::HashMap<String, swarm::routes::Route> = Default::default();
    let mut s = Shared::default();
    s.roster_path = std::env::temp_dir().join("fleet_fletch_tiers.json").to_string_lossy().into_owned();
    // a mainland tree: one west of White Wolf Mountain sends a coinless woodcutter to earn its boat fare first (05c6d38),
    // and the tier's first tree is there since the hostile-reach filter (e5a472a) reordered the catalog
    let t = *fleet::sites().site("trees_normal").unwrap().locs.iter().find(|l| l[1] >= 2970).unwrap();
    let mk = |n: &str| Member { name: n.into(), job: Job::Woodcutter, stage: swarm::army::stage::DONE, retired: false, site: Some("trees_normal".into()), anvil: None };
    let (a, b) = (mk("Ada Hewer"), mk("Bo Hewer"));
    s.roster = vec![a.clone(), b.clone()];
    let sh = std::sync::Arc::new(parking_lot::Mutex::new(s));
    let w = |x: i32, z: i32| { let mut w = swarm::world::World::default(); w.me.pos = Some((x, z, 0)); w.inv.slots = vec![None; 28];
        w.inv.slots[0] = Some((1353, 1)); /* steel axe: the best Woodcutting 10 can use, else the real map plans the upgrade trip to the Draynor bank */ w.stats.insert(fleet::STAT_WOODCUTTING, (0, 10)); w.stats.insert(fleet::STAT_FISHING, (0, 1));
        // their poison food held (fleet::food_trip): else the plan is the trip to the Rimmington cooks
        w.inv.slots[1] = Some((315, 1)); w.inv.slots[2] = Some((315, 1)); w };
    let target = |p: &[swarm::exec::Action]| match p.first() { Some(swarm::exec::Action::OpLoc { x, z, .. }) => Some((*x, *z)), _ => None };
    let pa = fleet::plan(&a, &w(t[1] + 1, t[2]), &rt, &mut fleet::Rot::default(), &sh);
    let pb = fleet::plan(&b, &w(t[1] + 1, t[2]), &rt, &mut fleet::Rot::default(), &sh);
    assert!(target(&pa).is_some() && target(&pb).is_some(), "{pa:?} / {pb:?}");
    assert_ne!(target(&pa), target(&pb), "one bot per normal tree");
    // far from any tree (the middle of the Lumbridge castle courtyard is ~?): whatever it claims, a far one is walked to
    let pc = fleet::plan(&mk("Cy Hewer"), &w(3210, 3215), &rt, &mut fleet::Rot::default(), &sh);
    assert!(matches!(pc.first(), Some(swarm::exec::Action::OpLoc { .. }) | Some(swarm::exec::Action::Travel(_))), "{pc:?}");
}
