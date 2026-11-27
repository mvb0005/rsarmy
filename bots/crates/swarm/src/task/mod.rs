//! The bot toolkit's tasks (docs/TOOLKIT.md). A task is a reusable unit of bot behaviour with two halves, both pure
//! over (World, spec, its own state, the shared tables it needs):
//! - `step`: the next actions to run, from where the bot really is;
//! - `on_*`: what an outcome (a typed `exec::Fail`, a server refusal, a Done) means for the task's state.
//!
//! Callers (roles) choose the spec and hand outcomes back. They never parse exec text or keep their own copy of
//! the loop. Every task measures itself (`yields`).
pub mod farming;
pub mod gather;
pub mod yields;
