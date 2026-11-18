//! Diagnostic (ignored): the extents of Draynor Manor's closed pockets. cargo test --test manor_pockets -- --ignored --nocapture
use std::collections::{HashSet, VecDeque};
use swarm::webwalk::pathfinder::can_travel;

fn flood(level: u8, x: i32, z: i32) -> HashSet<(i32, i32)> {
    let g = swarm::webwalk::graph().expect("map data");
    let mut seen = HashSet::new();
    let mut q = VecDeque::from([(x, z)]);
    seen.insert((x, z));
    while let Some((x, z)) = q.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (x + dx, z + dz);
            if !seen.contains(&n) && can_travel(&g.map, level, x, z, dx, dz, 0) { seen.insert(n); q.push_back(n); }
        }
        if seen.len() > 5000 { break; }
    }
    seen
}

#[test]
#[ignore]
fn pockets() {
    for (name, l, x, z) in [("secret", 0u8, 3094, 3360), ("closet", 0, 3111, 3367), ("oil room", 0, 3092, 9755), ("ladder room R7", 0, 3116, 9754)] {
        let s = flood(l, x, z);
        let (x0, x1) = (s.iter().map(|p| p.0).min().unwrap(), s.iter().map(|p| p.0).max().unwrap());
        let (z0, z1) = (s.iter().map(|p| p.1).min().unwrap(), s.iter().map(|p| p.1).max().unwrap());
        println!("{name}: {} tiles, x {x0}..={x1}, z {z0}..={z1}", s.len());
    }
}
