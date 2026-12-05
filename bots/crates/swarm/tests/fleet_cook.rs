// The fish desk's idle cooks (fleet.rs Job::Cook): what a cook with nothing to cook plans round the Rimmington range
// room, no server needed. 2026-11-17: Nils Tanner, Tove Hewer and Wren Mason sat "thinking" at 2968,3218 for 30+ min,
// at the fishers' arrival tile outside the room's north door: the plan walked them there and then had nothing to do.
use std::sync::Arc;
use parking_lot::Mutex;
use swarm::army::{Job, Member, Shared};
use swarm::world::World;

fn bot(x: i32, z: i32) -> World {
    let mut w = World::default();
    w.me.pos = Some((x, z, 0));
    w.inv.slots = vec![None; 28];
    w
}

#[test]
fn idle_cook_walks_into_the_range_room() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    swarm::fleet::load_sites(&format!("{data}/fleet-sites.json")).unwrap();
    // the RC routes plus the fleet's, as rcarmy loads them
    let mut rt = swarm::routes::load(&format!("{data}/routes.json")).unwrap();
    rt.extend(swarm::routes::load(&format!("{data}/fleet-routes.json")).unwrap());
    // a cook has a station only while it's on the roster
    let m = Member { name: "Nils Tanner".into(), job: Job::Cook, stage: 0, retired: false, site: Some("fish_rimmington".into()), anvil: None };
    let sh = Arc::new(Mutex::new(Shared::default()));
    sh.lock().roster.push(m.clone());
    let plan = |x: i32, z: i32| -> Vec<String> {
        swarm::fleet::plan(&m, &bot(x, z), &rt, &mut Default::default(), &sh).iter().map(|a| a.label()).collect()
    };
    // at the door (cook_wait 2969,3218, and the tile next to it where the three sat): in, to cook_idle. The server paths
    // the click through the north door and down the x 2968 corridor (engine findPath, NODE_CLIENT_ROUTEFINDER=false)
    for (x, z) in [(2968, 3218), (2969, 3218)] { assert_eq!(plan(x, z), ["walk to 2969,3209"], "idle cook at {x},{z}"); }
    // in the room off the idle tile: to it; on it: nothing (the fish desk takes over)
    assert_eq!(plan(2968, 3212), ["walk to 2969,3209"]);
    assert!(plan(2969, 3209).is_empty());
    // outside the east wall (x 2971): round to the door first, then in (a web-walk Travel to the door tile since the
    // fleet cutover, 2026-11-17; the old route graph's "walk near" only without map data)
    let round = plan(2971, 3209);
    assert!(round == ["travel to 0,2969,3218~1"] || round == ["walk near 2969,3218 (≤1)"], "{round:?}");
    // at the fishing spot: on the way to the door, not a click across the map
    let far = plan(2991, 3168);
    assert!(!far.is_empty() && far[0] != "walk to 2969,3209", "from the fishing spot: {far:?}");
}
