//! The Rust port of the engine's route finder (swarm::webwalk::pathfinder) against the engine itself.
//! tests/data/webwalk-golden.json is written by scripts/gen-webwalk.sh from the same collision export the bots load:
//! `canTravel` on (tile, direction) samples on every level, and `findPath` for move clicks (moveNear, 25 waypoints),
//! a third of them past the 128-tile search box. Every sample must match exactly.
use swarm::webwalk::{data_dir, map::Map, pathfinder::{can_travel, PathFinder}};

fn load() -> Option<(Map, serde_json::Value)> {
    let dir = data_dir();
    let golden = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/webwalk-golden.json");
    let Ok(m) = Map::load(&dir.join("collision.bin")) else {
        eprintln!("SKIPPED: no {}/collision.bin (run scripts/gen-webwalk.sh)", dir.display());
        return None;
    };
    let g: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(golden).expect("golden fixtures")).unwrap();
    // the fixtures must come from the same export (same engine/content commit)
    let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("meta.json")).unwrap()).unwrap();
    assert_eq!(g["meta"]["content"], meta["content"], "golden fixtures and collision.bin are from different content commits: re-run scripts/gen-webwalk.sh");
    Some((m, g))
}

#[test]
fn can_travel_matches_engine() {
    let Some((m, g)) = load() else { return };
    let mut n = 0;
    for s in g["travel"].as_array().unwrap() {
        let v: Vec<i64> = s.as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect();
        let (y, x, z, dx, dz, want) = (v[0] as u8, v[1] as i32, v[2] as i32, v[3] as i32, v[4] as i32, v[5] == 1);
        assert_eq!(can_travel(&m, y, x, z, dx, dz, 0), want, "canTravel level {y} ({x},{z}) step ({dx},{dz})");
        n += 1;
    }
    assert!(n >= 1000, "only {n} samples");
}

#[test]
fn find_path_matches_engine() {
    let Some((m, g)) = load() else { return };
    let mut pf = PathFinder::new();
    let (mut n, mut nonempty) = (0, 0);
    for s in g["paths"].as_array().unwrap() {
        let a = s.as_array().unwrap();
        let i = |k: usize| a[k].as_i64().unwrap() as i32;
        let (y, src, dest) = (i(0) as u8, (i(1), i(2)), (i(3), i(4)));
        let want: Vec<(i32, i32)> = a[5].as_array().unwrap().iter().map(|p| (p[0].as_i64().unwrap() as i32, p[1].as_i64().unwrap() as i32)).collect();
        let got = pf.move_click(&m, y, src, dest);
        assert_eq!(got, want, "findPath level {y} {src:?} → {dest:?}");
        n += 1;
        if !want.is_empty() { nonempty += 1; }
    }
    assert!(n >= 300 && nonempty >= 100, "{n} paths, {nonempty} non-empty");
}
