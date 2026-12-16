//! Swarm library: networking, a per-bot world model, a generic step executor, and the RC army orchestration.
//! Binaries: `rsbot` (single bot / simple swarm, src/main.rs) and `rcarmy` (src/bin/rcarmy.rs).
pub mod altar;
pub mod mage;
pub mod ranger;
pub mod potter;
pub mod army;
pub mod chatmarket;
pub mod claims;
pub mod locks;
pub mod login_watch;
pub mod kube_bots;
pub mod keeper;
pub mod armour_flow;
pub mod barflow;
pub mod courier;
pub mod crafter2;
pub mod known;
pub mod duel;
pub mod recovery;
pub mod events;
pub mod farm;
pub mod fed;
pub mod hunts;
pub mod exec;
pub mod fleet;
pub mod handover;
pub mod gear;
pub mod ids;
pub mod metrics;
pub mod minetrain;
pub mod mule;
pub mod pantry;
pub mod nav;
pub mod oath;
pub mod quest;
pub mod questsupply;
pub mod line;
pub mod desk;
pub mod architect;
pub mod deliver;
pub mod dispatch;
pub mod net;
pub mod prof;
pub mod routes;
pub mod scene;
pub mod sched;
pub mod task;
pub mod site;
pub mod slayer;
pub mod stock;
pub mod supply;
pub mod toll;
pub mod tollpile;
pub mod travel;
pub mod webwalk;
pub mod wood;
pub mod casket;
pub mod world;

/// The main checkout, where `server/` and the runtime state live (worktrees have no `server/`): `RSARMY_HOME`, else
/// `~/rsarmy`.
pub fn rsarmy_home() -> String {
    std::env::var("RSARMY_HOME").unwrap_or_else(|_| format!("{}/rsarmy", std::env::var("HOME").unwrap_or_default()))
}
