//! Lines: bots waiting their turn at a desk stand in order on precomputed tiles, the way the RC army waits round the
//! altar (army.rs `altar_queue`). Position k stands on tile k (0 = the head, next to whoever serves the line), so the
//! next in line is always the nearest and moving up is one step. Tiles come from bots/tools/gen-lines.mts
//! (fleet-routes.json "_lines"; definitions in fleet-routes-def.json "lines", written by gen-fleet-sites.py).
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::net::Out;
use crate::world::World;

fn lines() -> &'static HashMap<String, Vec<(i32, i32)>> {
    static L: OnceLock<HashMap<String, Vec<(i32, i32)>>> = OnceLock::new();
    L.get_or_init(|| {
        let t = ["bots/data/fleet-routes.json", concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-routes.json")].iter().find_map(|p| std::fs::read_to_string(p).ok());
        let v: serde_json::Value = t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        v["_lines"].as_object().map(|o| o.iter().map(|(k, a)| (k.clone(),
            a.as_array().map(|a| a.iter().filter_map(|p| Some((p[0].as_i64()? as i32, p[1].as_i64()? as i32))).collect()).unwrap_or_default())).collect())
            .unwrap_or_default()
    })
}

/// The tile for position `k` in line `name` (past the end: the last tile, they stack there)
pub fn tile(name: &str, k: usize) -> Option<(i32, i32)> { let t = lines().get(name)?; t.get(k.min(t.len().checked_sub(1)?)).copied() }

/// Stand on our place in the line: one move click when we're off it, at most every 1.2 s (the server walks us there;
/// a click per think would re-path every frame). Returns whether we're on it.
pub fn stand(name: &str, k: usize, w: &World, out: &mut Out, moved: &mut Option<Instant>) -> bool {
    let Some((x, z)) = tile(name, k) else { return false };
    if w.dist(x, z) == 0 { return true; }
    if moved.is_none_or(|t| t.elapsed() > Duration::from_millis(1200)) { out.move_click(x, z, false); *moved = Some(Instant::now()); }
    false
}
