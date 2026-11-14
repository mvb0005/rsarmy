//! Routes precomputed by bots/tools/gen-routes.mts with the engine's own collision + PathFinder.
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Step { Walk(i32, i32), Door { id: u16, x: i32, z: i32 } }

#[derive(Debug, Clone)]
pub struct Route { pub level: u8, pub steps: Vec<Step>, pub target: (i32, i32), pub from: (i32, i32), /** maze: waypoints are exact tiles; resume only from a tile we stand on */ pub exact: bool }

/// Engine-verified approach tiles for loc interactions: (loc id, x, z) → tile to MOVE_OPCLICK to.
/// Air Altar queue tiles (tools/gen-altar-queue.mts): index 0 is next to the crafter, then wrapping around the altar.
pub fn load_altar_queue(path: &str) -> Vec<(i32, i32)> {
    let Ok(t) = std::fs::read_to_string(path) else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { return vec![] };
    v["_altar_queue"].as_array().map(|a| a.iter().filter_map(|p| Some((p[0].as_i64()? as i32, p[1].as_i64()? as i32))).collect()).unwrap_or_default()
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
