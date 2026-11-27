//! Slayer for the Iron Oath (docs/factions/features/slayer.md, "Season 1 scope"): a mode of the Steels' fighter loop
//! (farm.rs), not a job beside it. A Slayer Steel gets a task from a master, fights it in the pen that serves the task
//! (`pen`, which `farm::pen_of` asks first), and goes back for a new one when the game says the task is done.
//! It learns everything as a player does: the master's line ("Your new task is to kill N X."), the enchanted gem's
//! Check ("You're assigned to kill X[ in the Wilderness]; only N more to go."), and the completion message ("...;
//! return to a Slayer master."). It never reads a varp (the Slayer varps aren't transmitted anyway).
//!
//! Control (rcarmy control file): "slayer": ["Ned Steel", ...] or "slayer": N (the first N fighters by name).
//! "slayer_test": true is for TEST WORLDS ONLY (cheats; refused on port 43594): after each assignment the harness
//! (1) asks again (`::setvar slayer_task 0`) when the task has no pen here or repeats the last finished one, standing
//! in for Turael's reassignment (tier 1), and (2) shrinks the count to 3 (`::setvar slayer_count 3`) so three tasks fit
//! in a test run. The bot still reads both from the game (the gem's Check).
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::exec::{Action, Cond};
use crate::farm::{Pen, BONES, BIG_BONES};
use crate::webwalk::render::Goal;
use crate::world::World;

/// content ids (server/content `slayer`): they move when the orchestrator merges other owners' pack lines
pub const VANNAKA: u16 = 1361; // npc377_1597, imported
pub const KRYSTILIA: u16 = 1360;
pub const GEM: u16 = 3894; // obj377_4155, imported
/// where a bot stands to talk: Vannaka at 3146,9913 (Edgeville Dungeon), Krystilia at 3110,3512 (Edgeville guardhouse)
pub const VANNAKA_AT: (i32, i32) = (3146, 9912);
pub const KRYSTILIA_AT: (i32, i32) = (3110, 3513);

/// Krystilia's low-Wilderness pens near Edgeville (spawn clusters from the content's jm2 NPC sections; webwalk from
/// Edgeville bank 23-58 s, risk 0, 2026-11-27). No food: their monsters are level 13-25 and a Slayer Steel is 60+.
pub const WILD_SKELETONS: Pen = Pen { name: "wild skeletons", npcs: &[90, 92], zone: (3005, 3581, 3028, 3605), camp: (3016, 3593), loot: 0, cap: 8,
    bones: BONES, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "" };
pub const WILD_ZOMBIES: Pen = Pen { name: "wild zombies", npcs: &[74, 75], zone: (3149, 3655, 3185, 3689), camp: (3168, 3674), loot: 0, cap: 8,
    bones: BONES, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "" };
pub const WILD_SCORPIONS: Pen = Pen { name: "wild scorpions", npcs: &[107], zone: (3022, 3552, 3065, 3584), camp: (3044, 3570), loot: 0, cap: 8,
    bones: 0, min_hp: 0, min_att: 0, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "" };
const _: u16 = BIG_BONES;

/// (task name as the game prints it, Krystilia's task?, the pen). Tasks without a row are worked from the fighter's
/// usual pen until a pen is added (they are listed in the report with their webwalk checks).
pub const PENS: [(&str, bool, &Pen); 5] = [
    ("hill giants", false, &crate::farm::GIANTS),
    ("hobgoblins", false, &crate::farm::HOBGOBLINS),
    ("skeletons", true, &WILD_SKELETONS),
    ("zombies", true, &WILD_ZOMBIES),
    ("scorpions", true, &WILD_SCORPIONS),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Task { pub name: String, pub left: u32, pub wild: bool }

#[derive(Default)]
struct St { task: Option<Task>, asked: u16, check_due: bool, seq: u64, chat_seen: u64, done: Vec<(String, bool, Instant)>,
    last_check: Option<Instant>, xp0: Option<(u32, Instant)>, status_at: Option<Instant>, shrunk: bool, test_seq: u32 }

static ST: LazyLock<Mutex<HashMap<String, St>>> = LazyLock::new(Default::default);
static NAMES: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
static COUNT: LazyLock<Mutex<Option<usize>>> = LazyLock::new(Default::default);
static FIGHTERS: LazyLock<Mutex<std::collections::BTreeSet<String>>> = LazyLock::new(Default::default);
static TEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PORT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// rcarmy's world port (the test cheats refuse 43594, world-0)
pub fn set_port(p: u16) { PORT.store(p, std::sync::atomic::Ordering::Relaxed); }
/// the control file's "slayer" (names or a count) and "slayer_test"
pub fn set_control(v: &serde_json::Value, test: &serde_json::Value) {
    if let Some(a) = v.as_array() { *NAMES.lock().unwrap() = a.iter().filter_map(|x| x.as_str().map(String::from)).collect(); *COUNT.lock().unwrap() = None; }
    else if let Some(n) = v.as_u64() { NAMES.lock().unwrap().clear(); *COUNT.lock().unwrap() = Some(n as usize); }
    else { NAMES.lock().unwrap().clear(); *COUNT.lock().unwrap() = None; }
    TEST.store(*test == true && PORT.load(std::sync::atomic::Ordering::Relaxed) != 43594, std::sync::atomic::Ordering::Relaxed);
}
fn test_mode() -> bool { TEST.load(std::sync::atomic::Ordering::Relaxed) }

pub fn enabled(name: &str) -> bool {
    if NAMES.lock().unwrap().contains(name) { return true; }
    let Some(n) = *COUNT.lock().unwrap() else { return false };
    FIGHTERS.lock().unwrap().iter().take(n).any(|f| f == name)
}

/// the pen serving this fighter's task (farm::pen_of asks this first, ahead of its deal and re-deals)
pub fn pen(name: &str) -> Option<&'static Pen> {
    if !enabled(name) { return None; }
    let st = ST.lock().unwrap();
    let t = st.get(name)?.task.as_ref()?;
    PENS.iter().find(|(n, wild, _)| *n == t.name && *wild == t.wild).map(|(_, _, p)| *p)
}
pub fn task(name: &str) -> Option<Task> { ST.lock().unwrap().get(name).and_then(|s| s.task.clone()) }

/// "Your new task is to kill 52 hill giants." → (52, "hill giants")
pub fn parse_assignment(text: &str) -> Option<(u32, String)> {
    let i = text.find("Your new task is to kill ")? + "Your new task is to kill ".len();
    let rest = &text[i..];
    let rest = &rest[..rest.find('.')?];
    let (n, name) = rest.split_once(' ')?;
    Some((n.parse().ok()?, name.trim().to_string()))
}
/// "You're assigned to kill hill giants in the Wilderness; only 37 more to go." → task
pub fn parse_check(m: &str) -> Option<Task> {
    let i = m.find("You're assigned to kill ")? + "You're assigned to kill ".len();
    let (what, rest) = m[i..].split_once("; only ")?;
    let left = rest.split_whitespace().next()?.parse().ok()?;
    let (name, wild) = match what.strip_suffix(" in the Wilderness") { Some(n) => (n, true), None => (what, false) };
    Some(Task { name: name.to_string(), left, wild })
}

/// Every frame, for every fighter: read the game's Slayer lines (messages by sequence number, so rcarmy's per-frame
/// drain of `w.messages` doesn't hide them, and the master's chat page while the dialogue runs).
pub fn observe(name: &str, w: &World) {
    FIGHTERS.lock().unwrap().insert(name.to_string());
    if !enabled(name) { return; }
    let mut all = ST.lock().unwrap();
    let st = all.entry(name.to_string()).or_default();
    for (seq, m) in w.recent.iter() {
        if *seq <= st.seq { continue; }
        st.seq = *seq;
        if let Some(t) = parse_check(m) {
            if st.task.as_ref() != Some(&t) { eprintln!("[rcarmy] SLAYER {name}: gem says {} {}{} left", t.left, t.name, if t.wild { " (Wilderness)" } else { "" }); }
            st.task = Some(t);
        } else if m.contains("You need something new to hunt.") {
            st.task = None;
        } else if m.contains("You've completed") && m.contains("return to a Slayer master") {
            if let Some(t) = st.task.take() {
                eprintln!("[rcarmy] SLAYER {name}: TASK COMPLETE {} ({}): {m}", t.name, if t.wild { "Krystilia, Wilderness" } else { "Vannaka" });
                st.done.push((t.name, t.wild, Instant::now()));
            }
        }
    }
    if w.chat.is_some() && w.chat_seq != st.chat_seen {
        let txt = w.chat_text();
        if let Some((n, t)) = parse_assignment(&txt) {
            st.chat_seen = w.chat_seq;
            let wild = st.asked == KRYSTILIA;
            eprintln!("[rcarmy] SLAYER {name}: ASSIGNED {n} {t} by {}", if wild { "Krystilia" } else { "Vannaka" });
            st.task = Some(Task { name: t, left: n, wild });
            st.check_due = true; st.shrunk = false;
        } else if txt.contains("too weak to take on my tasks") || txt.contains("not experienced enough for my tasks") {
            st.chat_seen = w.chat_seq;
            eprintln!("[rcarmy] SLAYER {name}: refused: {}", txt.chars().take(140).collect::<String>());
        }
    }
    // the 5-minute status line: task, kills left, tasks done, Slayer xp/h
    let xp = w.stats.get(&18).map(|s| s.0).unwrap_or(0);
    let (x0, t0) = *st.xp0.get_or_insert((xp, Instant::now()));
    if st.status_at.is_none_or(|t| t.elapsed() > Duration::from_secs(300)) {
        st.status_at = Some(Instant::now());
        let h = t0.elapsed().as_secs_f64() / 3600.0;
        let rate = if h > 0.01 { (xp.saturating_sub(x0)) as f64 / h } else { 0.0 };
        eprintln!("[rcarmy] SLAYER {name}: task {:?}, done {}, Slayer xp {xp} ({rate:.0}/h)", st.task.as_ref().map(|t| (t.name.clone(), t.left, t.wild)), st.done.len());
    }
}

/// The master for the next task. Ours: Krystilia (her list is all low-to-mid Wilderness monsters with no combat
/// gate) once the bot has Slayer 2 (she refuses Slayer 1), combat 60 and 50 hitpoints; Vannaka otherwise.
pub fn master_for(w: &World) -> u16 {
    let slayer = w.stats.get(&18).map(|s| s.1).unwrap_or(1);
    let hp = w.stats.get(&3).map(|s| crate::duel::base_level(s.0)).unwrap_or(10);
    if slayer >= 2 && w.combat_level() >= 60 && hp >= 50 { KRYSTILIA } else { VANNAKA }
}

/// The Slayer part of the fighter plan (farm::fighter_plan asks first): buy a gem, get a task, check it with the gem.
/// None: fight (farm's pen logic, with `pen` serving the task).
pub fn plan(name: &str, w: &World) -> Option<Vec<Action>> {
    if !enabled(name) || w.region() == crate::world::Region::TutorialIsland { return None; }
    let mut all = ST.lock().unwrap();
    let st = all.entry(name.to_string()).or_default();
    // the gem: 1 coin from Krystilia, next to Edgeville bank (Vannaka's Trade is op4; Action::Shop sends op3)
    if !w.has(GEM) && w.inv.count(crate::ids::COINS) >= 1 {
        return Some(vec![Action::Travel(Goal::near(0, KRYSTILIA_AT.0, KRYSTILIA_AT.1, 2)),
            Action::Shop { npc: KRYSTILIA, sell: vec![], buy: Some((GEM, 0)), until: Cond::Has(GEM), timeout: 40 }]);
    }
    let Some(t) = st.task.clone() else {
        let m = master_for(w);
        st.asked = m;
        let at = if m == KRYSTILIA { KRYSTILIA_AT } else { VANNAKA_AT };
        return Some(vec![Action::Travel(Goal::near(0, at.0, at.1, 2)),
            Action::OpNpc { op: 1, ntype: m, until: Cond::ChatOpen, timeout: 20 },
            Action::Dialog { choices: vec!["another assignment", "I understand I must kill it", "okay, great"], until: Cond::All(vec![]), timeout: 60 }]);
    };
    if test_mode() && st.check_due {
        let repeat = st.done.last().is_some_and(|(n, wild, _)| *n == t.name && *wild == t.wild);
        let served = PENS.iter().any(|(n, wild, _)| *n == t.name && *wild == t.wild);
        if repeat || !served {
            eprintln!("[rcarmy] SLAYER {name}: TEST asks again ({} {}: {})", t.left, t.name, if repeat { "same as the last task" } else { "no pen here" });
            st.task = None; st.check_due = false; st.test_seq += 1;
            return Some(vec![Action::Cheat { cmd: "setvar slayer_task 0".into(), until: Cond::Msg("set slayer_task"), timeout: 10 }]);
        }
        if !st.shrunk {
            st.shrunk = true;
            eprintln!("[rcarmy] SLAYER {name}: TEST shrinks {} {} to 3", t.left, t.name);
            return Some(vec![Action::Cheat { cmd: "setvar slayer_count 3".into(), until: Cond::Msg("set slayer_count"), timeout: 10 },
                Action::Wield { obj: GEM, until: Cond::Any(vec![Cond::Msg("more to go"), Cond::Msg("something new to hunt")]), timeout: 10 }]);
        }
    }
    // the gem's Check after an assignment and every 5 minutes on the task (the bot's own count of truth)
    if st.check_due || st.last_check.is_none_or(|c| c.elapsed() > Duration::from_secs(300)) {
        st.check_due = false; st.last_check = Some(Instant::now());
        return Some(vec![Action::Wield { obj: GEM, until: Cond::Any(vec![Cond::Msg("more to go"), Cond::Msg("something new to hunt")]), timeout: 10 }]);
    }
    None
}

/// completed tasks so far: (task, Krystilia's?)
pub fn done(name: &str) -> Vec<(String, bool)> { ST.lock().unwrap().get(name).map(|s| s.done.iter().map(|(n, w, _)| (n.clone(), *w)).collect()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_the_game_lines() {
        assert_eq!(parse_assignment("Vannaka Excellent, you're doing great. Your new task is to kill 52 hill giants."), Some((52, "hill giants".into())));
        assert_eq!(parse_check("You're assigned to kill hill giants; only 37 more to go."), Some(Task { name: "hill giants".into(), left: 37, wild: false }));
        assert_eq!(parse_check("You're assigned to kill skeletons in the Wilderness; only 3 more to go."), Some(Task { name: "skeletons".into(), left: 3, wild: true }));
        assert_eq!(parse_check("You need something new to hunt."), None);
    }
}
