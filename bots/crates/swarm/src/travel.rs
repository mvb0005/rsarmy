//! `Action::Travel`: go anywhere. The render service (webwalk::service) answers from its cache or renders in the
//! background; the trip is compiled into a tick timeline (sched::Timeline) with this bot's own energy, and driven one
//! frame at a time. Stuck → re-plan from where the bot actually is (a cache join or a fresh render), twice, then fail
//! (the role holds and calls for help, never wanders off).
//!
//! Every finished trip logs `TRAVEL <bot>: <from> → <goal>: predicted Nt, actual Mt (±d) · …` and feeds the measured
//! ticks back to the cache, so the ETA a trip quotes is calibrated by the bots that walked it.
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::exec::Status;
use crate::net::Out;
use crate::sched::{Act, Event, TStatus, Timeline, Until};
use crate::webwalk::eta::Mover;
use crate::webwalk::graph::Caps;
use crate::webwalk::render::{Avoid, Goal, Render, Step};
use crate::webwalk::service::{Lookup, Service};
use crate::world::World;

/// re-plans after a stuck timeline before the action fails
const MAX_REPLANS: u32 = 2;
/// waiting for a render longer than this fails the action (renders take 0-300 ms, but a hot reload sends the whole
/// fleet at once: ~100 renders queue on the worker)
const RENDER_WAIT: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct State {
    render: Option<Arc<Render>>,
    tl: Option<Timeline>,
    asked: Option<Instant>,
    replans: u32,
    /// first frame of the trip, and the predicted ticks when it started (for the TRAVEL line)
    start_f: Option<u64>,
    predicted: u32,
    from: Option<(u8, i32, i32)>,
    key: String,
    /// msg_seq when the current timeline was compiled / last retried: chance-fail messages count only after it
    mark: u64,
    /// chance-fail retries this trip (capped, so a bad streak can't loop forever)
    chances: u32,
    pub last_line: Option<String>,
}

impl State {
    /// what the bot is doing right now, for the status line
    pub fn label(&self, w: &World) -> String {
        match &self.tl {
            Some(tl) => format!("travel: {} (eta {}t)", tl.label(), tl.eta_left(w.frames)),
            None => "travel: rendering".into(),
        }
    }
    /// ticks left (None until rendered)
    pub fn eta_left(&self, w: &World) -> Option<u32> { self.tl.as_ref().map(|t| t.eta_left(w.frames)) }
    /// the trip being walked and how far along it is (paint): the render and the current step index
    pub fn progress(&self) -> Option<(Arc<Render>, usize)> { Some((self.render.clone()?, self.tl.as_ref().map(|t| t.k).unwrap_or(0))) }
    /// for the executor's deadline: the predicted ticks of the trip (0 before it is rendered)
    pub fn predicted(&self) -> u32 { self.predicted }
}

/// Paint (spectate map): every bot's live trip, written every 2 s to `.tui/webwalk-paths-<pid>.json` (or
/// `$WEBWALK_PAINT`): `{"updated": ms, "paths": {id: [level, x, z, …]}, "bots": [[name, id, next point, eta ticks]]}`.
/// Trips are deduplicated by render (many bots share one); scripts/spectate-feed.py merges the files and POSTs them to
/// spectate-web's /paths, which the dashboard's map draws.
pub mod paint {
    use std::collections::HashMap;
    use std::sync::{Arc, Once};
    use parking_lot::Mutex;
    use crate::webwalk::render::Render;
    struct Entry { r: Arc<Render>, k: usize, eta: u32, at: std::time::Instant }
    static LIVE: Mutex<Option<HashMap<String, Entry>>> = Mutex::new(None);
    static WRITER: Once = Once::new();
    pub fn set(name: &str, r: &Arc<Render>, k: usize, eta: u32) {
        WRITER.call_once(start);
        LIVE.lock().get_or_insert_with(HashMap::new).insert(name.to_string(), Entry { r: r.clone(), k, eta, at: std::time::Instant::now() });
    }
    pub fn clear(name: &str) { if let Some(m) = LIVE.lock().as_mut() { m.remove(name); } }
    /// the poly point a bot walks towards: step k's end, counted the way Render::poly counts (doors have no end)
    fn next_point(r: &Render, k: usize) -> usize { 1 + r.steps.iter().take(k).filter(|s| s.end().is_some()).count() }
    pub fn snapshot() -> serde_json::Value {
        let mut g = LIVE.lock();
        // a trip the role replaced (exec.set) never reports finishing: drop entries not updated for 10 s
        if let Some(m) = g.as_mut() { m.retain(|_, e| e.at.elapsed() < std::time::Duration::from_secs(10)); }
        let mut paths = serde_json::Map::new();
        let mut bots = vec![];
        for (name, e) in g.iter().flatten() {
            let id = format!("{:x}", Arc::as_ptr(&e.r) as usize);
            if !paths.contains_key(&id) {
                let flat: Vec<i32> = e.r.poly().iter().flat_map(|(l, x, z)| [*l as i32, *x, *z]).collect();
                paths.insert(id.clone(), serde_json::json!(flat));
            }
            bots.push(serde_json::json!([name, id, next_point(&e.r, e.k), e.eta]));
        }
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        serde_json::json!({ "updated": ms, "paths": paths, "bots": bots })
    }
    fn start() {
        let path = std::env::var("WEBWALK_PAINT").unwrap_or_else(|_| format!(".tui/webwalk-paths-{}.json", std::process::id()));
        let _ = std::thread::Builder::new().name("webwalk-paint".into()).spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let v = snapshot();
            if let Some(dir) = std::path::Path::new(&path).parent() { let _ = std::fs::create_dir_all(dir); }
            let tmp = format!("{path}.tmp");
            if std::fs::write(&tmp, v.to_string()).is_ok() { let _ = std::fs::rename(&tmp, &path); }
            // and to the webwalk service, which merges every pod's trips for the spectate map
            if let Some(r) = crate::webwalk::remote::active() {
                let src = std::env::var("HOSTNAME").unwrap_or_else(|_| format!("pid{}", std::process::id()));
                r.fire(serde_json::json!({ "op": "paint", "source": src, "paint": v }));
            }
        });
    }
}

/// chance-fail retries per trip before the action fails, and the hp percent below which we eat or hand back to the job
const MAX_CHANCE: u32 = 12;
const LOW_HP_PCT: u32 = 30;

/// Messages the content prints when a roll against Agility (or similar) fails: shortcuts.rs2, quest_troll.rs2,
/// agility_dungeon.rs2, upass_obstacles.rs2 ... The fail also costs hp (a few %) and may move us to a fail tile.
const CHANCE_MSGS: &[&str] = &["You fall and hurt yourself", "You slip and fall", "You slip off", "You slip a little", "You slip and tumble", "You lose your footing",
    "You miss the hand hold", "You missed a hand hold", "You wrench your arm", "You take a nasty fall", "You fall!", "You stumbled", "You fall onto the spikes",
    "You try to swing but fall", "You nearly drown", "You are washed downstream", "You're being washed down the river", "You feel like you're drowning"];

/// the chance-fail message that arrived after `mark`, if any (deterministic failures print none of these)
pub fn chance_fail(w: &World, mark: u64) -> Option<String> {
    w.recent.iter().rev().take_while(|(s, _)| *s > mark).find(|(_, m)| CHANCE_MSGS.iter().any(|c| m.contains(c))).map(|(_, m)| m.clone())
}

/// a transport stuck this many times within `FAIL_WINDOW` (any bots) is avoided by everyone until the failures age off
/// (nav.rs BLOCK_FAILS: one bot interrupted mid-dialog must not close the boats for the fleet)
const FAIL_BLOCK: usize = 3;
const FAIL_WINDOW: Duration = Duration::from_secs(600);

/// Dynamic avoid layer: deaths that make no-go tiles (fleet death_at: a tile near DEATHS_BLOCK of them) and transports
/// that kept failing. Only what changes the render goes in (it keys the cache): an isolated death doesn't.
pub fn avoid() -> Avoid {
    use crate::webwalk::render::DEATH_R;
    let all = crate::nav::recent_deaths();
    let mut deaths: Vec<(i32, i32)> = all.iter().copied().filter(|d| all.iter().filter(|o| (o.0 - d.0).abs().max((o.1 - d.1).abs()) <= 2 * DEATH_R).count() >= 2).collect();
    deaths.sort();
    let mut f = FAILED.lock();
    f.retain(|(_, _, t)| t.elapsed() < FAIL_WINDOW);
    let transports = blocked_transports(&f);
    {
        // (logged on change: 2026-12-09 the ban on the Karamja boat was never visible, and sent six Cooks "no safe path")
        static LAST: parking_lot::Mutex<Vec<String>> = parking_lot::Mutex::new(Vec::new());
        let mut l = LAST.lock();
        if *l != transports { eprintln!("[rcarmy] TRAVEL avoid transports now {transports:?} (was {:?})", *l); *l = transports.clone(); }
    }
    Avoid { deaths, transports }
}
/// Transports with `FAIL_BLOCK` failures from at least two different bots: one bot's own stuck dialog (its 3 attempts of one trip,
/// Kit Slater at Brimhaven, 2026-12-09) closed the Ardougne boat for the fleet and left Karamja and east-side bots with no safe path.
fn blocked_transports(f: &[(String, String, Instant)]) -> Vec<String> {
    let mut t: Vec<String> = f.iter().map(|(id, _, _)| id.clone())
        .filter(|id| {
            let of: Vec<&str> = f.iter().filter(|(o, _, _)| o == id).map(|(_, b, _)| b.as_str()).collect();
            of.len() >= FAIL_BLOCK && of.iter().any(|b| *b != of[0])
        }).collect();
    t.sort();
    t.dedup();
    t
}
static FAILED: parking_lot::Mutex<Vec<(String, String, Instant)>> = parking_lot::Mutex::new(Vec::new());

/// One-trip passes for boxed-in bots (docs/RECOVERY.md "Boxed in"): (bot, goal key, granted). While a pass is live, the
/// bot's Travel to that goal is rendered with the risk cap lifted (Caps::dash); the trip's end, either way, spends it.
static DASH: parking_lot::Mutex<Vec<(String, String, Instant)>> = parking_lot::Mutex::new(Vec::new());
const DASH_FOR: Duration = Duration::from_secs(900);
pub fn grant_dash(name: &str, goal: &Goal) {
    let mut d = DASH.lock();
    d.retain(|e| e.0 != name && e.2.elapsed() < DASH_FOR);
    d.push((name.to_string(), goal.key(), Instant::now()));
}
pub fn dashing(name: &str, goal: &Goal) -> bool { let k = goal.key(); DASH.lock().iter().any(|e| e.0 == name && e.1 == k && e.2.elapsed() < DASH_FOR) }
fn spend_dash(name: &str) { DASH.lock().retain(|e| e.0 != name); }

/// Ask the render service for this bot's trip to `goal` the way the army's planners do (`fast`, the live avoid layer),
/// so a planner's check and the Travel that follows share one cache key. None: no map data, or no position.
pub fn ask(w: &World, goal: &Goal) -> Option<Lookup> {
    let svc = Service::get()?;
    let p = w.pos()?;
    let mut caps = Caps::of(w);
    caps.fast = !crate::army::mountain_fragile(w); // a fragile bot west of White Wolf Mountain keeps the danger layer (Bo Pebble died on bats and bears to Ardougne, 2026-11-25)
    Some(svc.lookup((p.2, p.0, p.1), goal, &caps, &avoid()))
}

/// Frames of patience on top of the sail step's prediction: the customs officer's search dialog (3 choices, ~10 pages at 2 frames
/// each) plus the 7-tick ship_journey delay take 25-33 frames, and the old budget (12 late + 3 resends x 5) timed out at 28: Brimhaven
/// and Karamja boats stuck "3 retries" for several bots in a row, then worked after a re-plan (2026-12-09).
const BOAT_SAIL_SLACK: u32 = 16;

/// Compile a render into a timeline for a bot starting as `m` on frame `now`.
pub fn compile(r: &Render, m: &mut Mover, now: u64) -> Timeline {
    let mut ev: Vec<Event> = vec![];
    for (i, s) in r.steps.iter().enumerate() {
        let within = |l: &(u8, i32, i32), r: i32| Until::Within { level: l.0, x: l.1, z: l.2, r };
        match s {
            Step::Walk { level, to, tiles } => {
                let mut e = Event::new(Act::Move { x: to.0, z: to.1 }, Until::At { level: *level, x: to.0, z: to.1 }, m.walk(*tiles as u32), s.label());
                // walking to a door: if another bot opened it, its open variant may stand where we were going
                if let Some(Step::Door { x, z, level, .. }) = r.steps.get(i + 1) { e.door = Some((*level, *x, *z)); }
                ev.push(e);
            }
            // the op is read next tick and opens the door in place; we can't see locs, so the next click goes out
            // one frame later, on schedule
            Step::Door { id, x, z, .. } => ev.push(Event::new(Act::OpLoc { op: 1, id: *id, x: *x, z: *z }, Until::Blind(1), 1, s.label())),
            Step::Loc { id, x, z, op, land, ticks, use_obj, pre, .. } => {
                // a closed trapdoor: the first op opens it in place (read next tick), the climb goes out a frame later
                if let Some(c) = pre { ev.push(Event::new(Act::OpLoc { op: 1, id: *c, x: *x, z: *z }, Until::Blind(1), 1, format!("{} (open)", s.label()))); }
                let act = match use_obj { Some(o) => Act::UseOnLoc { id: *id, x: *x, z: *z, obj: *o }, None => Act::OpLoc { op: *op, id: *id, x: *x, z: *z } };
                // where we stand when the op goes out: a walk-through door's approach tile is next to its landing, so
                // "within 2 of the landing" held before the op did anything, the next move click went out at once and
                // cut the door script (teleport, p_delay, teleport) short: Draynor Manor's back door, every Steel on
                // Ernest stuck outside at 3121,3352 (2026-11-18). Then only the landing tile itself counts.
                let from = r.steps[..i].iter().rev().find_map(|p| p.end()).unwrap_or(r.from);
                let near = from.0 == land.0 && (from.1 - land.1).abs().max((from.2 - land.2).abs()) <= 2;
                let until = if near { Until::At { level: land.0, x: land.1, z: land.2 } } else { within(land, 2) };
                ev.push(Event::new(act, until, *ticks as u32, s.label()))
            }
            Step::Boat { npc, choices, deck, plank, land, ticks, .. } => {
                let t = *ticks as u32;
                ev.push(Event::new(Act::OpNpc { op: 1, ntype: *npc }, Until::ChatOpen, 2, format!("{}: talk", s.label())));
                ev.push(Event::new(Act::Dialog { choices: choices.clone() }, Until::Level(deck.0), t.saturating_sub(6).max(1) + BOAT_SAIL_SLACK, format!("{}: sail", s.label())));
                ev.push(Event::new(Act::OpLoc { op: 1, id: plank.0, x: plank.1, z: plank.2 }, within(land, 2), 4, format!("{}: plank", s.label())));
            }
            Step::Spell { button, land, radius, ticks, .. } => ev.push(Event::new(Act::Button(*button), within(land, radius + 1), *ticks as u32, s.label())),
            Step::Item { objs, op, choices, land, radius, ticks, .. } => {
                ev.push(Event::new(Act::OpHeld { objs: objs.clone(), op: *op }, Until::ChatOpen, 1, format!("{}: rub", s.label())));
                ev.push(Event::new(Act::Dialog { choices: choices.clone() }, within(land, radius + 1), (*ticks as u32).saturating_sub(1).max(1), s.label()));
            }
        }
    }
    Timeline::new(ev, now)
}

/// Drive a Travel action one frame. `running` is the executor's run toggle (40/10 hysteresis).
pub fn tick(st: &mut State, name: &str, goal: &Goal, w: &World, out: &mut Out, running: bool, fast: bool) -> Status {
    let Some(p) = w.pos() else { return Status::Running };
    let here = (p.2, p.0, p.1);
    if goal.reached_pos(here) && st.tl.as_ref().is_none_or(|t| t.k >= t.events.len()) { return finish(st, name, w, true); }
    let Some(svc) = Service::get() else { return Status::Failed("webwalk: no map data (scripts/gen-webwalk.sh)".into()) };
    if st.tl.is_none() {
        let mut caps = Caps::of(w);
        caps.fast = fast && !crate::army::mountain_fragile(w); // fragile west-side bots: danger layer on (Bo Pebble, 2026-11-25)
        caps.dash = dashing(name, goal);
        match svc.lookup(here, goal, &caps, &avoid()) {
            Lookup::Pending => {
                let t = *st.asked.get_or_insert_with(Instant::now);
                if t.elapsed() > RENDER_WAIT { return Status::Failed(format!("webwalk: no render after {} s", RENDER_WAIT.as_secs()).into()); }
                return Status::Running;
            }
            Lookup::Failed(e) => return Status::Failed(format!("webwalk: {e}").into()),
            Lookup::Ready(r) => {
                let mut m = Mover::of(w, running);
                let tl = compile(&r, &mut m, w.frames);
                if st.start_f.is_none() {
                    st.start_f = Some(w.frames);
                    // (a +1 here over-corrected: 1,277 of 1,881 fleet trips then came in one tick under, 2026-11-17)
                    st.predicted = tl.due_end().saturating_sub(w.frames) as u32;
                    st.from = Some(here);
                    st.key = format!("{},{},{}>{}", here.0, here.1, here.2, goal.key());
                }
                st.mark = w.msg_seq;
                st.render = Some(r);
                st.tl = Some(tl);
                st.asked = None;
            }
        }
    }
    let tl = st.tl.as_mut().unwrap();
    if std::env::var("TRAVEL_TRACE").is_ok() { eprintln!("[trace] {name}: {}", tl.frame_line(w)); }
    if let Some(r) = st.render.as_ref() { paint::set(name, r, tl.k, tl.eta_left(w.frames)); }
    match tl.on_frame(w, out, running) {
        TStatus::Running => Status::Running,
        TStatus::Done => {
            if goal.reached_pos(here) { return finish(st, name, w, true); }
            // the last leg ended short of the goal (a moved npc, a teleport landing off by a tile): re-plan from here
            replan(st, name, w, "ended short of the goal")
        }
        TStatus::Stuck(why) => {
            // a chance fail (agility slip, a fall, "You fall and hurt yourself") is not evidence the transport is broken:
            // no ban mark, no re-plan count; eat or give up (the job's survive rules take over) when hp runs low
            if let Some(m) = chance_fail(w, st.mark) {
                st.chances += 1;
                let hp = w.level(3) as u32;
                let max = (w.base_level(3) as u32).max(1);
                if st.chances > MAX_CHANCE || hp * 100 < max * LOW_HP_PCT {
                    if let Some(slot) = crate::quest::survive::FOOD.iter().find_map(|(o, _)| w.inv.slots.iter().position(|s| s.is_some_and(|(x, _)| x == *o)).map(|sl| (*o, sl))).filter(|_| st.chances <= MAX_CHANCE) {
                        out.op_held1(slot.0, slot.1);
                        return Status::Running;
                    }
                    paint::clear(name);
                    let line = format!("TRAVEL {name}: FAILED {} → chance fails ({m}), hp {hp}/{max}, {} tries", st.key, st.chances);
                    st.last_line = Some(line.clone());
                    return Status::Failed(line.into());
                }
                let on = st.render.as_ref().and_then(|r| step_of(r, tl.k)).and_then(|s| Service::get().and_then(|svc| transport_id(svc.graph(), s))).unwrap_or_else(|| "?".into());
                let line = format!("TRAVEL {name}: chance fail on {on}; retry ({m})");
                eprintln!("[rcarmy] {line}");
                st.last_line = Some(line);
                st.mark = w.msg_seq;
                st.tl = None;
                st.render = None;
                return Status::Running;
            }
            // a transport that failed repeatedly is avoided for 10 minutes by every bot
            if let (Some(step), Some(svc)) = (st.render.as_ref().and_then(|r| step_of(r, tl.k)), Service::get()) {
                if let Some(id) = transport_id(svc.graph(), step) { FAILED.lock().push((id, name.to_string(), Instant::now())); }
            }
            replan(st, name, w, &why)
        }
    }
}

fn replan(st: &mut State, name: &str, w: &World, why: &str) -> Status {
    st.replans += 1;
    if st.replans > MAX_REPLANS {
        paint::clear(name);
        if let Some(svc) = Service::get() { svc.measured(&st.key, 0, false); }
        let line = format!("TRAVEL {name}: FAILED {} → after {} re-plans: {why}", st.key, MAX_REPLANS);
        st.last_line = Some(line.clone());
        return Status::Failed(line.into());
    }
    eprintln!("[rcarmy] TRAVEL {name}: re-plan {} from {:?}: {why}", st.replans, w.pos());
    st.tl = None;
    st.render = None;
    Status::Running
}

fn finish(st: &mut State, name: &str, w: &World, ok: bool) -> Status {
    paint::clear(name);
    // (a dash cut short, by a flee or a blocked step, keeps its pass till it expires: the next try is the same escape)
    if ok { spend_dash(name); crate::recovery::unboxed(name); }
    // a trip that arrived over a transport proves it works: its earlier failures (a sail dialog that needed a second try, five bots
    // at the Karamja boat, 2026-12-09) no longer ban it for everyone
    if ok { if let (Some(r), Some(svc)) = (st.render.as_ref(), Service::get()) {
        let used: Vec<String> = r.steps.iter().filter_map(|s| transport_id(svc.graph(), s)).collect();
        if !used.is_empty() { FAILED.lock().retain(|(id, _, _)| !used.contains(id)); }
    } }
    if let (Some(s), Some(svc)) = (st.start_f, Service::get()) {
        let actual = w.frames.saturating_sub(s);
        svc.measured(&st.key, actual, ok);
        let d = actual as i64 - st.predicted as i64;
        let line = format!("TRAVEL {name}: {} predicted {}t actual {}t ({:+}) · {} replans{}", st.key, st.predicted, actual, d, st.replans,
            st.tl.as_ref().map(|t| format!(" · {}", t.trace())).unwrap_or_default());
        eprintln!("[rcarmy] {line}");
        st.last_line = Some(line);
    }
    Status::Done
}

/// the graph id of the transport a step uses (failures are avoided by id)
fn transport_id(g: &crate::webwalk::graph::Graph, s: &Step) -> Option<String> {
    use crate::webwalk::graph::Act as G;
    g.transports.iter().find(|t| match (&t.act, s) {
        (G::Loc { id, x, z, op, .. }, Step::Loc { id: i, x: lx, z: lz, op: o, .. }) => id == i && x == lx && z == lz && op == o,
        (G::Boat { npc, plank, .. }, Step::Boat { npc: n, plank: p, .. }) => npc == n && plank == p,
        (G::Spell { button }, Step::Spell { button: b, .. }) => button == b,
        (G::Item { choices, .. }, Step::Item { choices: c, .. }) => choices == c,
        _ => false,
    }).map(|t| t.id.clone())
}

/// the render step that timeline event `k` belongs to (boats/jewelry compile to several events)
fn step_of(r: &Render, k: usize) -> Option<&Step> {
    let mut e = 0;
    for s in &r.steps {
        let n = match s { Step::Boat { .. } => 3, Step::Item { .. } => 2, _ => 1 };
        if k < e + n { return Some(s); }
        e += n;
    }
    None
}

impl Goal {
    /// reached from a bot position (level, x, z): within the radius, or on a tile from which the loc can be operated
    pub fn reached_pos(&self, p: (u8, i32, i32)) -> bool {
        match Service::get() {
            Some(svc) => self.reached(svc.graph(), p.0, p.1, p.2),
            None => { let c = self.center(); c.0 == p.0 && (c.1 - p.1).abs().max((c.2 - p.2).abs()) <= 1 }
        }
    }
}

#[cfg(test)]
mod chance_tests {
    use super::*;
    #[test]
    fn chance_messages_classify_and_deterministic_ones_do_not() {
        let mut w = World::default();
        for (i, m) in ["You need an Agility level of 5 to climb this.", "I can't reach that!", "The door is locked."].iter().enumerate() { w.recent.push_back((i as u64 + 1, m.to_string())); }
        assert!(chance_fail(&w, 0).is_none());
        w.recent.push_back((4, "You fall and hurt yourself.".into()));
        assert_eq!(chance_fail(&w, 0).as_deref(), Some("You fall and hurt yourself."));
        assert!(chance_fail(&w, 4).is_none(), "a message from before the retry mark is old news");
        w.recent.push_back((5, "You lose your footing and fall into the water.".into()));
        assert!(chance_fail(&w, 4).is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(v: &[(&str, &str)]) -> Vec<(String, String, Instant)> { v.iter().map(|(i, b)| (i.to_string(), b.to_string(), Instant::now())).collect() }
    #[test]
    fn one_bots_failures_do_not_block_a_transport() {
        assert!(blocked_transports(&f(&[("boat:A", "Kit"), ("boat:A", "Kit"), ("boat:A", "Kit")])).is_empty());
    }
    #[test]
    fn three_failures_from_two_bots_block_it() {
        assert_eq!(blocked_transports(&f(&[("boat:A", "Kit"), ("boat:A", "Kit"), ("boat:A", "Otto"), ("boat:B", "Kit")])), vec!["boat:A".to_string()]);
    }
}
