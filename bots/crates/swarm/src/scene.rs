//! Staged scenes (the lore engine, docs/LORE-ENGINE.md): a cast of bots gathers at one place and speaks a script in
//! public chat on a wall clock, then goes back to work. The first is a council of the faction leaders at the Edgeville
//! bank; the script is written by the Chronicler (bots/tools/council.py, a local LLM) and validated before it gets here.
//!
//!   `"scene": {"id": "council-1", "gather_at": 1764200000, "start_at": 1764200360, "end_at": 1764200600,
//!              "cast": {"Runelord": [3094, 3492], "Ada Smith": [3096, 3492]},
//!              "lines": [{"who": "Runelord", "at": 0, "say": "The Ninth Altar is here."}]}`
//!
//! Cross-pod like handover.rs: the cast lives in three pods (swarm, swarm-rc, swarm-wood), so the same entry goes into
//! every pod's control file and each bot acts on its own clock. Nothing waits for "everyone present": every line has a
//! fixed time (`start_at + at`), so the pods never drift apart. The pods share the node's clock.
//! - **Gather** (`gather_at` ≤ now): at a safe moment (no trade, no fight) the bot drops its plan, leaves an altar if it
//!   is in one, and travels to its mark.
//! - **Speak:** a line is said at its time if the bot is within VIEW tiles of its mark (the others can see it). A line
//!   more than LATE seconds overdue is skipped and logged, never said out of order. At most one line per SPACING.
//! - **Release** (`end_at` ≤ now, or the entry left the control file): the plan is dropped and the job planner resumes.
//! - Said lines are kept in `.tui/scene.json` (the volume survives deploys and hot reloads), so no line is said twice.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::exec::{Action, Exec, Status};
use crate::net::Out;
use crate::world::World;

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Line { pub who: String, pub at: u64, pub say: String }

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Scene {
    pub id: String,
    pub gather_at: u64,
    pub start_at: u64,
    pub end_at: u64,
    /// each cast member's mark (x, z) on level 0
    pub cast: BTreeMap<String, (i32, i32)>,
    pub lines: Vec<Line>,
    /// remote voices: they say their lines where they stand and never leave their job (Runelord, sworn to keep crafting,
    /// speaks from the altar while his representatives attend; user 2026-11-26)
    #[serde(default)]
    pub remote: Vec<String>,
}

/// a line is said only within this many tiles of the speaker's mark (others in the council can see it)
pub const VIEW: i32 = 10;
/// a line overdue by more than this is skipped (a late arrival never speaks out of order)
pub const LATE: u64 = 20;
/// at most one line per bot per this (two ticks; the server drops a second public message in one tick)
pub const SPACING: Duration = Duration::from_millis(1300);
/// a scene can't hold the cast longer than this after its gather (a bad entry never parks the leaders for good)
pub const MAX_SPAN: u64 = 30 * 60;
const SAID_PATH: &str = ".tui/scene.json";

static SCENE: Mutex<Option<Scene>> = Mutex::new(None);
static SAID: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| {
    Mutex::new(std::fs::read_to_string(SAID_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
});
/// bots that took the stage (dropped their plan) and must be released
static ACTIVE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
static LAST_SAY: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
static LOGGED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// failed trips per "scene|bot", and the bots that gave up on a scene ("away")
static FAILS: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
static AWAY: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
/// this many failed trips and the bot is away for the scene
pub const MAX_FAILS: u32 = 3;

/// parse the control key; a malformed scene (or one longer than MAX_SPAN) is dropped
pub fn parse(v: &serde_json::Value) -> Option<Scene> {
    let s: Scene = serde_json::from_value(v.clone()).ok()?;
    (s.gather_at <= s.start_at && s.start_at < s.end_at && s.end_at - s.gather_at <= MAX_SPAN).then_some(s)
}

pub fn set_control(v: &serde_json::Value) { *SCENE.lock().unwrap() = parse(v); }

pub fn now_unix() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// the key of a said (or skipped) line
pub fn key(sc: &Scene, i: usize) -> String { format!("{}#{i}", sc.id) }

#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// not in this scene (or not yet time): the job runs
    Off,
    /// walk to the mark
    Gather(i32, i32),
    /// at the mark: stand still
    Hold,
    /// say line i now
    Say(usize),
    /// line i is overdue by more than LATE: skip it
    Skip(usize),
    /// the scene is over
    Release,
}

fn cheb(a: (i32, i32), b: (i32, i32)) -> i32 { (a.0 - b.0).abs().max((a.1 - b.1).abs()) }

/// what `name` does now. Pure: the clock, the position and the said set come in.
pub fn step(sc: &Scene, name: &str, now: u64, pos: Option<(i32, i32)>, said: &HashSet<String>) -> Do {
    if sc.remote.iter().any(|r| r == name) { return remote_step(sc, name, now, said); }
    let Some(&mark) = sc.cast.get(name) else { return Do::Off };
    if now < sc.gather_at { return Do::Off; }
    if now >= sc.end_at { return Do::Release; }
    let d = pos.map_or(i32::MAX, |p| cheb(p, mark));
    let next = sc.lines.iter().enumerate().find(|(i, l)| l.who == name && !said.contains(&key(sc, *i)));
    if let Some((i, l)) = next {
        let due = sc.start_at + l.at;
        if now >= due {
            if now - due > LATE { return Do::Skip(i); }
            if d <= VIEW { return Do::Say(i); }
        }
    }
    if d > 1 { Do::Gather(mark.0, mark.1) } else { Do::Hold }
}

/// a remote voice: only Say (due, on time), Skip (over LATE late) or Off; never Gather, Hold or Release
fn remote_step(sc: &Scene, name: &str, now: u64, said: &HashSet<String>) -> Do {
    if now < sc.start_at || now >= sc.end_at { return Do::Off; }
    let next = sc.lines.iter().enumerate().find(|(i, l)| l.who == name && !said.contains(&key(sc, *i)));
    match next {
        Some((i, l)) if now >= sc.start_at + l.at => if now - (sc.start_at + l.at) > LATE { Do::Skip(i) } else { Do::Say(i) },
        _ => Do::Off,
    }
}

fn mark_said(k: String) {
    let mut s = SAID.lock().unwrap();
    s.insert(k);
    if let Ok(b) = serde_json::to_vec(&*s) { let _ = std::fs::write(SAID_PATH, b); }
}

fn log_every(sh: &std::sync::Arc<Mutex<crate::army::Shared>>, name: &str, what: &str, every: Duration, line: String) {
    let k = format!("{name}|{what}");
    // (no Shared lock while LOGGED's guard lives: the lock-order rule, bots/tools/lock-order.py)
    let due = {
        let mut l = LOGGED.lock().unwrap();
        let due = l.get(&k).is_none_or(|t| t.elapsed() > every);
        if due { l.insert(k, Instant::now()); }
        due
    };
    if due { sh.lock().unwrap().event(line); }
}

/// is `name` cast in a scene that holds it now (gather to end)? (for gates that must stay quiet)
pub fn holds(name: &str) -> bool { ACTIVE.lock().unwrap().contains(name) }

/// One think for `name`. `safe`: may the bot leave its job now (no trade, no fight). Returns true while the scene owns
/// the bot: the caller then runs nothing else this think (this has already ticked the exec).
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &std::sync::Arc<Mutex<crate::army::Shared>>, safe: bool) -> bool {
    let sc = SCENE.lock().unwrap().clone();
    let active = ACTIVE.lock().unwrap().contains(name);
    let Some(sc) = sc else {
        if active { ACTIVE.lock().unwrap().remove(name); exec.set(vec![]); sh.lock().unwrap().event(format!("{name}: SCENE released (no scene in the control file)")); }
        return false;
    };
    let pos = w.pos().map(|(x, z, _)| (x, z));
    let d = { let said = SAID.lock().unwrap(); step(&sc, name, now_unix(), pos, &said) };
    let tag = format!("SCENE {}", sc.id);
    // a remote voice speaks where it stands and keeps its job: never owns the bot
    if sc.remote.iter().any(|r| r == name) {
        match d {
            Do::Say(i) => {
                let due = { let mut ls = LAST_SAY.lock().unwrap(); let due = ls.get(name).is_none_or(|t| t.elapsed() >= SPACING); if due { ls.insert(name.to_string(), Instant::now()); } due };
                if due {
                    let text = &sc.lines[i].say;
                    out.say(text);
                    mark_said(key(&sc, i));
                    sh.lock().unwrap().event(format!("{name}: {tag}: speaks from where it stands [{i}] \"{text}\" at {pos:?} ({:?})", w.region()));
                }
            }
            Do::Skip(i) => { mark_said(key(&sc, i)); sh.lock().unwrap().event(format!("{name}: {tag}: skipped [{i}] (over {LATE} s late)")); }
            _ => {}
        }
        return false;
    }
    match d {
        Do::Off => {
            if active { ACTIVE.lock().unwrap().remove(name); exec.set(vec![]); sh.lock().unwrap().event(format!("{name}: {tag}: released (not cast)")); }
            return false;
        }
        Do::Release => {
            if active { ACTIVE.lock().unwrap().remove(name); exec.set(vec![]); sh.lock().unwrap().event(format!("{name}: {tag}: over; back to work")); }
            return false;
        }
        _ => {}
    }
    if !active {
        // a bot whose trips kept failing (a dungeon webwalk has no way out of: Ned Steel in a troll cave at 2835,10085,2,
        // 2026-11-26) is away for this scene: its job resumes and knows its own way out
        if AWAY.lock().unwrap().contains(&format!("{}|{name}", sc.id)) { return false; }
        if !safe || crate::army::in_trade(w) {
            log_every(sh, name, "notsafe", Duration::from_secs(20), format!("{name}: {tag}: called, not now (safe {safe}, region {:?}, trading {})", w.region(), crate::army::in_trade(w)));
            return false;
        }
        ACTIVE.lock().unwrap().insert(name.to_string());
        exec.set(vec![]);
        if w.main_if.is_some() || w.chat.is_some() { out.close_modal(); }
        let mark = sc.cast[name];
        sh.lock().unwrap().event(format!("{name}: {tag}: called to the council at {},{} from {:?} ({:?})", mark.0, mark.1, pos, w.region()));
    }
    // inside an altar (Runelord): out through the portal first; webwalk plans on the surface
    if crate::site::in_altar(w) {
        if !exec.busy() { exec.set(vec![crate::site::exit_altar(w)]); }
    } else {
        match d {
            Do::Gather(x, z) => { if !exec.busy() { exec.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, x, z, 1))]); } }
            Do::Hold => { if exec.busy() { exec.set(vec![]); } }
            Do::Say(i) => {
                let mut ls = LAST_SAY.lock().unwrap();
                if ls.get(name).is_none_or(|t| t.elapsed() >= SPACING) {
                    ls.insert(name.to_string(), Instant::now()); drop(ls);
                    let text = &sc.lines[i].say;
                    out.say(text);
                    mark_said(key(&sc, i));
                    sh.lock().unwrap().event(format!("{name}: {tag}: says [{i}] \"{text}\" at {pos:?}"));
                }
            }
            Do::Skip(i) => {
                mark_said(key(&sc, i));
                sh.lock().unwrap().event(format!("{name}: {tag}: skipped [{i}] (over {LATE} s late, at {pos:?}, mark {:?})", sc.cast[name]));
            }
            Do::Off | Do::Release => unreachable!(),
        }
    }
    if let Status::Failed(why) = exec.tick(w, out) {
        let k = format!("{}|{name}", sc.id);
        let mut f = FAILS.lock().unwrap();
        let n = f.entry(k.clone()).or_insert(0);
        *n += 1;
        let n = *n;
        drop(f);
        if n >= MAX_FAILS {
            AWAY.lock().unwrap().insert(k);
            ACTIVE.lock().unwrap().remove(name);
            exec.set(vec![]);
            sh.lock().unwrap().event(format!("{name}: {tag}: away ({MAX_FAILS} failed trips, last: {why}); back to work"));
            return false;
        }
        sh.lock().unwrap().event(format!("{name}: {tag}: {why}; retrying ({n}/{MAX_FAILS})"));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        serde_json::from_value(serde_json::json!({
            "id": "c1", "gather_at": 100, "start_at": 400, "end_at": 600,
            "cast": {"Runelord": [3094, 3492], "Ada Smith": [3096, 3492]},
            "lines": [
                {"who": "Runelord", "at": 0, "say": "a"},
                {"who": "Ada Smith", "at": 5, "say": "b"},
                {"who": "Runelord", "at": 10, "say": "c"}
            ]})).unwrap()
    }
    const AT: Option<(i32, i32)> = Some((3094, 3492));

    #[test]
    fn off_before_gather_and_for_others() {
        let s = scene(); let none = HashSet::new();
        assert_eq!(step(&s, "Runelord", 99, AT, &none), Do::Off);
        assert_eq!(step(&s, "Lux Carter", 400, AT, &none), Do::Off);
    }

    #[test]
    fn gathers_then_holds_then_speaks_in_order() {
        let s = scene(); let mut said = HashSet::new();
        assert_eq!(step(&s, "Runelord", 100, Some((2944, 3368)), &said), Do::Gather(3094, 3492));
        assert_eq!(step(&s, "Runelord", 300, AT, &said), Do::Hold);
        assert_eq!(step(&s, "Runelord", 400, AT, &said), Do::Say(0));
        said.insert(key(&s, 0));
        // its next line (c, at 410) isn't due: hold; Ada's line is not his
        assert_eq!(step(&s, "Runelord", 405, AT, &said), Do::Hold);
        assert_eq!(step(&s, "Runelord", 410, AT, &said), Do::Say(2));
    }

    #[test]
    fn speaks_in_view_but_not_from_afar() {
        let s = scene(); let none = HashSet::new();
        assert_eq!(step(&s, "Runelord", 401, Some((3100, 3496)), &none), Do::Say(0));
        assert_eq!(step(&s, "Runelord", 401, Some((3060, 3450)), &none), Do::Gather(3094, 3492));
    }

    #[test]
    fn late_lines_are_skipped_not_said_out_of_order() {
        let s = scene(); let none = HashSet::new();
        assert_eq!(step(&s, "Runelord", 421, Some((3000, 3400)), &none), Do::Skip(0));
        assert_eq!(step(&s, "Runelord", 421, AT, &none), Do::Skip(0));
    }

    #[test]
    fn a_remote_voice_speaks_where_it_stands_and_never_gathers() {
        let mut s = scene();
        s.remote = vec!["Runelord".into()];
        s.cast.remove("Runelord");
        let mut said = HashSet::new();
        let altar = Some((2523, 4833));
        assert_eq!(step(&s, "Runelord", 300, altar, &said), Do::Off, "no gathering before the start");
        assert_eq!(step(&s, "Runelord", 400, altar, &said), Do::Say(0), "says it at the altar");
        said.insert(key(&s, 0));
        assert_eq!(step(&s, "Runelord", 405, altar, &said), Do::Off, "between lines: its job runs");
        assert_eq!(step(&s, "Runelord", 431, altar, &said), Do::Skip(2), "late: skipped, not said");
        assert_eq!(step(&s, "Runelord", 600, altar, &said), Do::Off, "never a Release: it never left");
    }

    #[test]
    fn released_at_end() {
        let s = scene(); let none = HashSet::new();
        assert_eq!(step(&s, "Runelord", 600, AT, &none), Do::Release);
    }

    #[test]
    fn parse_rejects_bad_clocks_and_long_scenes() {
        let mut v = serde_json::json!({"id": "x", "gather_at": 100, "start_at": 400, "end_at": 600, "cast": {}, "lines": []});
        assert!(parse(&v).is_some());
        v["end_at"] = 300.into(); assert!(parse(&v).is_none());
        v["end_at"] = (100 + MAX_SPAN + 1).into(); assert!(parse(&v).is_none());
        assert!(parse(&serde_json::Value::Null).is_none());
    }
}
