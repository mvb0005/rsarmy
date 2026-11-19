//! Swarm library: networking, a per-bot world model, a generic step executor, and the RC army orchestration.
//! Binaries: `rsbot` (single bot / simple swarm, src/main.rs) and `rcarmy` (src/bin/rcarmy.rs).
pub mod army;
pub mod courier;
pub mod body;
pub mod duel;
pub mod guards;
pub mod recovery;
pub mod events;
pub mod farm;
pub mod exec;
pub mod fleet;
pub mod ids;
pub mod metrics;
pub mod mule;
pub mod nav;
pub mod quest;
pub mod line;
pub mod desk;
pub mod dispatch;
pub mod net;
pub mod prof;
pub mod routes;
pub mod sched;
pub mod site;
pub mod travel;
pub mod webwalk;
pub mod world;
