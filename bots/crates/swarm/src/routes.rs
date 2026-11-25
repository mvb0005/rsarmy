//! Routes precomputed by bots/tools/gen-routes.mts with the engine's own collision + PathFinder.
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Step { Walk(i32, i32), Door { id: u16, x: i32, z: i32 } }

#[derive(Debug, Clone)]
pub struct Route { pub level: u8, pub steps: Vec<Step>, pub target: (i32, i32), pub from: (i32, i32), /** maze: waypoints are exact tiles; resume only from a tile we stand on */ pub exact: bool }

/// White Wolf Mountain's wolves and ice warriors (x 2840-2870, z 3440-3520): the box no fragile bot may walk through.
pub const MOUNTAIN: ((i32, i32), (i32, i32)) = ((2840, 2870), (3440, 3520));

pub fn in_mountain(x: i32, z: i32) -> bool { let ((x0, x1), (z0, z1)) = MOUNTAIN; (x0..=x1).contains(&x) && (z0..=z1).contains(&z) }

/// A straight walk from `from` to `to` that enters the box. Starting inside it is not entering: a bot there walks out.
pub fn segment_enters_mountain(from: (i32, i32), to: (i32, i32)) -> bool {
    if in_mountain(from.0, from.1) { return false; }
    let n = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
    (0..=n).any(|i| in_mountain(from.0 + (to.0 - from.0) * i / n, from.1 + (to.1 - from.1) * i / n))
}

/// The exec guard's predicate (exec.rs tick): a ground bot in the mountain's region with a risk budget under 340 (a fragile bot) is
/// kept out of the box. Shared so the planners (gather's tree pick) and the guard can't disagree.
pub fn guarded(w: &crate::world::World) -> bool {
    w.pos().is_some_and(|p| p.2 == 0 && (2700..3000).contains(&p.0) && (3340..3620).contains(&p.1)) && crate::webwalk::graph::Caps::of(w).risk_budget() < 340
}

/// A loc the guard would refuse a click toward from `from`: the straight walk enters the box, or the loc stands within 2 tiles of it
/// (its approach tile is in the box: Kai Glazer at 2873,3495 clicked 2870,3520 for the tree at 2871,3521 until it relogged).
pub fn loc_blocked(from: (i32, i32), loc: (i32, i32)) -> bool {
    let ((x0, x1), (z0, z1)) = MOUNTAIN;
    if in_mountain(from.0, from.1) { return false; }
    segment_enters_mountain(from, loc) || ((x0 - 2..=x1 + 2).contains(&loc.0) && (z0 - 2..=z1 + 2).contains(&loc.1))
}

impl Route {
    /// Does a ground route's walk (its start and each leg, straight lines) pass through the mountain box?
    pub fn crosses_mountain(&self) -> bool {
        if self.level != 0 { return false; }
        let ((x0, x1), (z0, z1)) = MOUNTAIN;
        let inside = |x: i32, z: i32| (x0..=x1).contains(&x) && (z0..=z1).contains(&z);
        let mut prev = self.from;
        for st in &self.steps {
            if let Step::Walk(x, z) = st {
                let n = (x - prev.0).abs().max((z - prev.1).abs()).max(1);
                if (0..=n).step_by(3).any(|i| inside(prev.0 + (x - prev.0) * i / n, prev.1 + (z - prev.1) * i / n)) || inside(*x, *z) { return true; }
                prev = (*x, *z);
            }
        }
        false
    }
}

/// Engine-verified approach tiles for loc interactions: (loc id, x, z) → tile to MOVE_OPCLICK to.
/// Air Altar queue tiles (tools/gen-altar-queue.mts): index 0 is next to the crafter, then wrapping around the altar.
pub fn load_altar_queue(path: &str, key: &str) -> Vec<(i32, i32)> {
    let Ok(t) = std::fs::read_to_string(path) else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { return vec![] };
    v[key].as_array().map(|a| a.iter().filter_map(|p| Some((p[0].as_i64()? as i32, p[1].as_i64()? as i32))).collect()).unwrap_or_default()
}

pub fn load_approach(path: &str) -> anyhow::Result<HashMap<(u16, i32, i32), (i32, i32)>> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let mut out = HashMap::new();
    if let Some(a) = v["_approach"].as_object() {
        for (k, e) in a {
            if !e["ok"].as_bool().unwrap_or(false) { continue; }
            let (id, xz) = k.split_once('@').unwrap();
            let (x, z) = xz.split_once(',').unwrap();
            out.insert((id.parse()?, x.parse()?, z.parse()?), (e["tile"][0].as_i64().unwrap() as i32, e["tile"][1].as_i64().unwrap() as i32));
        }
    }
    Ok(out)
}

pub fn load(path: &str) -> anyhow::Result<HashMap<String, Route>> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let mut out = HashMap::new();
    for (name, r) in v.as_object().unwrap() {
        if name.starts_with('_') || !r["ok"].as_bool().unwrap_or(false) { continue; }
        let p = |j: &serde_json::Value| (j[0].as_i64().unwrap() as i32, j[1].as_i64().unwrap() as i32);
        let steps = r["steps"].as_array().unwrap().iter().map(|s| {
            if let Some(w) = s.get("walk") { let (x, z) = p(w); Step::Walk(x, z) }
            else { let d = &s["door"]; Step::Door { id: d["id"].as_u64().unwrap() as u16, x: d["x"].as_i64().unwrap() as i32, z: d["z"].as_i64().unwrap() as i32 } }
        }).collect();
        out.insert(name.clone(), Route { level: r["level"].as_u64().unwrap() as u8, steps, target: p(&r["target"]), from: p(&r["from"]), exact: r["exact_doors"].as_bool().unwrap_or(false) });
    }
    Ok(out)
}
