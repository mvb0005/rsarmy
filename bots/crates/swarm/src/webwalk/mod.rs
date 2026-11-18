//! Web walking: point-to-point travel over the whole map (every level, doors, stairs, boats, teleports), rendered
//! off the session task, cached on disk, and executed as a tick schedule (`crate::sched`).
//!
//! Data: `scripts/gen-webwalk.sh` exports the engine's own collision and transports (bots/tools/gen-webwalk.mts).
//! The server re-paths every move click itself (a BFS in a 128×128 box, ≤ 25 turn points), so legs are certified
//! with an exact port of that BFS (`pathfinder.rs`, golden-tested against the engine): a leg we accept is a leg the
//! server walks the same way, in the same number of ticks.
pub mod map;
pub mod pathfinder;

use std::path::PathBuf;

/// Where the generated data lives: `bots/data/webwalk/` from the repo root (rcarmy's cwd), else next to this crate.
pub fn data_dir() -> PathBuf {
    let here = PathBuf::from("bots/data/webwalk");
    if here.join("collision.bin").exists() { return here; }
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/webwalk"))
}
