// Planner checks for the body-rune switch (docs/BODY.md): what a bot plans at a given spot, no server needed.
use swarm::army::{plan, stage, Job, Member};
use swarm::world::World;

fn bot(x: i32, z: i32, inv: &[(u16, u32)]) -> World {
    let mut w = World::default();
    w.me.pos = Some((x, z, 0));
    w.inv.slots = vec![None; 28];
    for (i, it) in inv.iter().enumerate() { w.inv.slots[i] = Some(*it); }
    w
}

#[test]
fn ferry_at_falador_switches_to_edgeville() {
    let rt = swarm::routes::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/routes.json")).unwrap();
    swarm::site::set(Some("body"));
    let m = Member { name: "T".into(), job: Job::BankFerry, stage: stage::DONE, retired: false, site: None, anvil: None };
    for (x, z, inv) in [(3013, 3356, vec![(1438u16, 1u32)]), (2983, 3288, vec![(1438, 1), (1436, 27)]), (3013, 3356, vec![(1438, 1), (1436, 27)]), (3094, 3491, vec![(1438, 1), (1436, 27)]), (3094, 3491, vec![(1446, 1), (1436, 27)])] {
        let p = plan(&m, &bot(x, z, &inv), &rt);
        println!("{x},{z} {inv:?}: {:?}", p.iter().map(|a| a.label()).collect::<Vec<_>>());
    }
    let c = Member { name: "C".into(), job: Job::Crafter, stage: stage::DONE, retired: false, site: None, anvil: None };
    let c2 = Member { stage: 2, ..c.clone() }; // Runelord's real stage
    println!("crafter stage 2 with body talisman at Lumbridge: {:?}", plan(&c2, &bot(3220, 3237, &[(556, 1000), (1446, 1)]), &rt).iter().map(|a| a.label()).collect::<Vec<_>>());
    for (x, z) in [(2983, 3288), (3050, 3442)] { println!("crafter {x},{z}: {:?}", plan(&c, &bot(x, z, &[(556, 1000)]), &rt).iter().map(|a| a.label()).collect::<Vec<_>>()); }
}
