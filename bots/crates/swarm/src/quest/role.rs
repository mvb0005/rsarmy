//! The combat family does quests too (user 2026-11-18: "use each of our combat accounts to also do quests").
//!
//! Control file `"steel_quests": N` drafts up to N Steels (Job::Duelist), first by sorted name so a hot reload drafts the
//! same bots. 0 or absent = off. A drafted Steel works through `ORDER`, skipping a quest that's done (quest list green,
//! or the journal's complete branch) or stuck for it, then goes back to its combat mode (`finished`). Never drafted: the
//! body-talisman collector. A Steel carrying talismans finishes that hand-off first (army::plan runs body.rs ahead of
//! this), because the quest planner banks everything a quest doesn't need.
//!
//! While a Steel quests (`active`), the session skips its combat ticks (duel/guard/farm fights, hide trades), recovery's
//! "a fighter upstairs is lost", and the stranded check: quests go upstairs, into cellars and far from the combat sites.
//!
//! Failure budget: `MAX_FAILS` executor failures in a row on one quest, or `MAX_STAGE` on one stage, marks the quest
//! stuck for that bot (logged), and it moves on. Without it a planner that keeps re-planning a dead step (a pickup it
//! can't reach, a closed door) would hold a Steel for hours.
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use super::{Plan, Run};
use crate::army::{Job, Shared};
use crate::exec::Action;
use crate::routes::Route;
use crate::world::World;

/// Best-verified first. Doric is left out: its spec only talks to Doric (the ores come from the fleet's Quartermaster
/// kits), so a Steel without a kit would loop.
pub const ORDER: &[&str] = &["romeojuliet", "cook", "runemysteries", "sheep", "hetty", "priest", "imp", "druid", "vampire", "haunted"];
const MAX_FAILS: u32 = 6;
const MAX_STAGE: Duration = Duration::from_secs(45 * 60);

/// control "steel_quests"
pub static TARGET: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct Bot {
    run: Option<Run>,
    /// quests done (green / complete journal) or given up, this process
    skip: HashSet<&'static str>,
    fails: u32,
    stage: Option<(usize, Instant)>,
    finished: bool,
}

static DRAFT: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
static BOTS: LazyLock<Mutex<HashMap<String, Bot>>> = LazyLock::new(Default::default);
/// lines for the army event log, drained by `events`
static LOG: LazyLock<Mutex<Vec<String>>> = LazyLock::new(Default::default);

fn log(l: String) { eprintln!("[rcarmy] {l}"); LOG.lock().unwrap().push(l); }
/// QUEST lines since the last call (the control poll puts them in the army events)
pub fn events() -> Vec<String> { std::mem::take(&mut *LOG.lock().unwrap()) }

/// Re-deal the draft from the roster (every control poll).
pub fn refresh(s: &Shared) {
    let n = TARGET.load(Ordering::Relaxed);
    let collector = crate::body::collector();
    let mut names: Vec<&str> = s.roster.iter()
        .filter(|m| m.job == Job::Duelist && !m.retired && collector.as_deref() != Some(m.name.as_str()))
        .map(|m| m.name.as_str()).collect();
    names.sort();
    let bots = BOTS.lock().unwrap();
    // a bot that finished every quest gives its slot to the next one
    let pick: HashSet<String> = names.into_iter().filter(|n| !bots.get(*n).is_some_and(|b| b.finished)).take(n).map(String::from).collect();
    *DRAFT.lock().unwrap() = pick;
}

/// This Steel is questing now (the session skips its combat ticks, recovery and the stranded check).
pub fn active(name: &str) -> bool {
    DRAFT.lock().unwrap().contains(name) && !BOTS.lock().unwrap().get(name).is_some_and(|b| b.finished)
}

/// The quest planner for a drafted Steel; None = not questing (the combat planner runs).
pub fn plan(name: &str, w: &World, rt: &HashMap<String, Route>) -> Option<Vec<Action>> {
    if !active(name) { return None; }
    let mut bots = BOTS.lock().unwrap();
    let b = bots.entry(name.to_string()).or_default();
    loop {
        if b.run.is_none() {
            let Some(id) = ORDER.iter().find(|q| !b.skip.contains(*q)) else {
                b.finished = true;
                log(format!("{name}: QUEST all done ({} quests tried), back to combat", ORDER.len()));
                return None;
            };
            let Some(q) = super::quest(id) else { b.skip.insert(id); continue; };
            b.run = Some(Run::new(q));
            b.fails = 0;
            b.stage = None;
        }
        let run = b.run.as_mut().unwrap();
        let id = run.quest.id;
        match super::plan(run, w, rt) {
            Plan::Act(v) => {
                let st = run.stage;
                match (st, b.stage) {
                    (Some(s), Some((was, _))) if s == was => {}
                    (Some(s), prev) => {
                        if prev.is_some() { log(format!("{name}: QUEST {id} stage {s}")); } else { log(format!("{name}: QUEST {id} start at stage {s}")); }
                        b.stage = Some((s, Instant::now()));
                        b.fails = 0;
                    }
                    _ => {}
                }
                if b.stage.is_some_and(|(_, t)| t.elapsed() > MAX_STAGE) {
                    give_up(name, b, id, &format!("stage {:?} for {} min", st, MAX_STAGE.as_secs() / 60));
                    continue;
                }
                return Some(v);
            }
            Plan::Wait => return Some(vec![]),
            Plan::Done => {
                if b.stage.is_some() { log(format!("{name}: QUEST {id} COMPLETE")); }
                b.skip.insert(id);
                b.run = None;
            }
            Plan::Stuck(why) => { give_up(name, b, id, &why); }
        }
    }
}

fn give_up(name: &str, b: &mut Bot, id: &'static str, why: &str) {
    log(format!("{name}: QUEST {id} STUCK, skipping it: {why}"));
    b.skip.insert(id);
    b.run = None;
    b.stage = None;
    b.fails = 0;
}

/// The session's executor failed an action of a questing Steel.
pub fn failed(name: &str, why: &str) {
    let mut bots = BOTS.lock().unwrap();
    let Some(b) = bots.get_mut(name) else { return };
    let Some(id) = b.run.as_ref().map(|r| r.quest.id) else { return };
    b.fails += 1;
    if b.fails >= MAX_FAILS { give_up(name, b, id, &format!("{MAX_FAILS} failed actions in a row, last: {why}")); }
}

/// what a questing Steel is on, for the status line
pub fn label(name: &str) -> Option<String> {
    let bots = BOTS.lock().unwrap();
    let b = bots.get(name)?;
    let r = b.run.as_ref()?;
    Some(format!("quest {} stage {}", r.quest.id, r.stage.map(|s| s.to_string()).unwrap_or_else(|| "?".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_is_known_quests() {
        for id in ORDER { assert!(super::super::quest(id).is_some(), "{id} has no spec"); }
        assert!(!ORDER.contains(&"doric"));
    }
}
