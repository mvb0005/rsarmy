//! Generic quest runner: quests compiled from the content's RuneScript instead of a hand-written spec (user,
//! 2026-11-19: "a generic quest builder that can run on all quests ... we have web walking, so route to each place").
//!
//! `bots/tools/gen-quest-graph.py` statically walks every interaction handler (opnpcN, oplocN, oplocu, opnpcu, opheld*,
//! npc deaths, ...) through its @label jumps, queues and procs and writes `bots/data/quest-graph.json`: per quest, the
//! progress values each journal stage covers, every transition of the progress varp (trigger, target id + spawn
//! positions, the p_choice options on the path, the items the path checks for, the used item of a *u trigger), and an
//! item-source index (quest-internal handler paths first, then shops, npc drops, ground spawns, gathering handlers).
//!
//! The runner is a `Quest` like the hand specs (stage from the journal as usual), whose step is:
//! - the transitions out of the current stage's progress values; the one with the fewest missing items wins;
//! - every item it needs held → do it (talk with the choices, use the item on the npc/loc, op the loc, kill the npc);
//! - otherwise backward-chain the first missing item: the bank, then its sources, one or two levels deep (a source's
//!   used item / needs first), each source turned into the existing `Do` steps (Buy, TakeAt, OpLocAny, UseOnLoc, ...).
//! Travel, doors, survival and the quest role's failure budget are the hand specs' (quest::plan around `step`).
//!
//! Overrides: a puzzle the static graph can't express (a randomized culprit, a maze) goes in `OVERRIDES`: a fn that
//! sees (quest id, stage, World) first and returns Some(step) to take over, None to let the graph run.
//!
//! Registered as "auto:<id>" (quest::quest resolves it), so `questbot --quest auto:cook` runs the compiled graph next
//! to the hand spec "cook" without touching it.
//!
//! Status (2026-11-21, handoff): not production-ready; nothing in `quest::role::ORDER` is an `auto:` quest. Local batch
//! runs (`bots/tools/auto-batch.py`, teleport mode, Steel stats; table in `docs/quest-auto-coverage.md`, 2026-11-19,
//! before the qg/to/requires graph fields: re-run auto-batch.py before ranking quests by it) completed only quests that already have hand specs (cook 315 s,
//! romeojuliet 711 s on foot) and 0 of the 44 quests without one. What's missing, by batch blocker:
//! - dead stages (15 quests): a stage with no transition out. Stage 0 of upass and elemental_workshop has 0 transitions
//!   (unverified: progress isn't one plain varp, bit-packed or several varps?); legends/death stage 0 and arthur 1,2,4 likewise;
//!   mid-quest dead stages (blackarmgang 1, crest 4, hazeelcult 4, ikov 2, itexam 2, itwatchtower 2, scorpcatcher 3,
//!   tree 4) are progress set by a path the walker doesn't follow (unverified guess: timers, login triggers, other varps).
//! - dialogue (dragon, grail, murder, tbwt, troll): the path's p_choice text isn't on screen (conditional options,
//!   multi-page menus, an option chosen earlier in the same chat); the runner needs to re-plan per menu, not per path.
//! - targets (arena, biohazard, desertrescue, fluffs, priestperil, itgronigen, zanaris): npc op / use-on-npc time out
//!   with the npc not visible: script-spawned npcs, instanced or wrong-floor spawns; the graph has no position for them.
//! - item sources (druidspirit silver_sickle, hero lava_eel, eadgar thistle potion, totem tribal_totem): multi-step
//!   crafts the source index doesn't chain (more than two levels, or skill steps).
//! - `requires` overmatches: any other quest's varp the quest's handlers read counts (elena lists biohazard), so it's a
//!   hint, not a prerequisite list.
//! - never run on foot in a batch, and never run under quest::role's failure budget / MAX_STAGE.
//! Next useful step: pick the 2–3 quests not in ORDER that got furthest (viking 2/2 stuck on its last talk, crest 4/4
//! and hazeelcult 4/4 at a dead last stage), fix those blockers, re-run `auto-batch.py` for them, and only then add `auto:<id>` to ORDER.
//! Alternatively use the graph as a draft generator for hand specs (ids, tiles, choices) rather than as the runtime.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

use serde::Deserialize;

use super::{Do, Done, Quest};
use crate::world::World;

#[derive(Deserialize)]
struct Graph { quests: HashMap<String, Q> }

#[derive(Deserialize)]
struct Q {
    stages: Vec<Vec<i64>>,
    trans: Vec<T>,
    #[serde(default)] items: HashMap<String, Vec<Src>>,
    #[serde(default)] objs: HashMap<String, Option<u16>>,
}

#[derive(Deserialize, Clone)]
struct T {
    frm: i64,
    #[serde(default)] to: i64,
    /// the path checks the progress varp (false: it "opens" from any value, so it's a last resort)
    #[serde(default = "yes")] qg: bool,
    kind: String,
    #[serde(default)] choices: Vec<String>,
    #[serde(default)] needs: HashMap<String, u32>,
    id: Option<u16>,
    #[serde(default)] at: Vec<(u8, i32, i32)>,
    #[serde(default)] used: Option<String>,
    #[serde(default)] msgs: Vec<String>,
    #[serde(default)] guards: Vec<serde_json::Value>,
}

fn yes() -> bool { true }

#[derive(Deserialize, Clone)]
struct Src {
    how: String,
    #[serde(default)] kind: Option<String>,
    #[serde(default)] id: Option<u16>,
    #[serde(default)] slot: Option<usize>,
    #[serde(default)] at: Vec<(u8, i32, i32)>,
    #[serde(default)] used: Option<String>,
    #[serde(default)] choices: Vec<String>,
    #[serde(default)] needs: HashMap<String, u32>,
    #[serde(default)] frm: Option<Vec<i64>>,
}

fn graph() -> Option<&'static Graph> {
    static G: OnceLock<Option<Graph>> = OnceLock::new();
    G.get_or_init(|| {
        let here = std::path::PathBuf::from("bots/data/quest-graph.json");
        let p = if here.exists() { here } else { std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/quest-graph.json")) };
        let t = std::fs::read_to_string(&p).ok()?;
        serde_json::from_str(&t).map_err(|e| eprintln!("[quest::auto] {}: {e}", p.display())).ok()
    }).as_ref()
}

/// Recipes: items made through an interface button (spinning, the mill's hopper) the static graph can't follow from a
/// handler. obj name → (want n, World) → the next step toward holding n, or None to fall back to the graph's sources.
pub type Recipe = fn(u32, &World) -> Option<Do>;
const RECIPES: &[(&str, Recipe)] = &[("ball_of_wool", recipe_wool), ("pot_flour", recipe_flour)];

/// a pot, grain from the wheat field, the Lumbridge mill (quest::cook's MILL chain)
fn recipe_flour(n: u32, w: &World) -> Option<Do> {
    use super::cook::*;
    if w.inv.count(FLOUR) >= n { return None; }
    if !w.has(POT) { return Some(Do::Take { obj: POT, spots: POT_SPOTS }); }
    if !w.has(GRAIN) { return Some(Do::OpLocAny { loc: WHEAT, op: 2, at: WHEAT_AT, gives: GRAIN }); }
    Some(Do::Chain(MILL))
}

/// shears → shear the sheep → spin at the Lumbridge castle wheel (quest::sheep's batch without the hand-in)
fn recipe_wool(n: u32, w: &World) -> Option<Do> {
    use super::sheep::*;
    let (balls, wool) = (w.inv.count(BALL), w.inv.count(WOOL));
    if balls >= n { return None; }
    if wool > 0 && (balls + wool >= n || w.free_slots() == 0) { return Some(Do::UseOnLocAll { loc: SPINNING_WHEEL, at: AT_WHEEL, stand: STAND_WHEEL, obj: WOOL }); }
    if !w.has(SHEARS) { return Some(Do::Take { obj: SHEARS, spots: SHEARS_SPOTS }); }
    Some(Do::UseOnNpcOnce { npc: SHEEP, obj: SHEARS, at: AT_SHEEP, r: 10 })
}

/// a per-quest puzzle override: Some(step) takes the stage over
pub type Override = fn(&str, usize, &World) -> Option<Do>;
const OVERRIDES: &[(&str, Override)] = &[("cog", override_cog)];
/// items an override needs kept (not banked by the bank-first rule)
const OVERRIDE_KEEP: &[(&str, &[u16])] = &[("cog", &[1925, 1929])];

/// Clock Tower, placing the four cogs (progress 1..=4). What the static graph can't see:
/// - which spindles already have a cog: `%cog_bits`, but the journal lists each ("I have successfully placed the Blue
///   Cog on its spindle"), so the journal decides;
/// - one cog at a time ("The cogs are too heavy to carry more than one"): place the held cog, or drop it when its
///   spindle is done (a respawned spare);
/// - the black cog is red hot (`[opobj3,blackcog]` needs `%cog_bits` cooled or worn ice gloves): pour a bucket of water
///   on it first (`[opobju,blackcog]`), the bucket filled at the nearest sink.
fn override_cog(_id: &str, stage: usize, w: &World) -> Option<Do> {
    const BUCKET: u16 = 1925;
    const WATER: u16 = 1929;
    const SINK: (u16, i32, i32) = (874, 2591, 3188); // sink2 east of the tower
    // (colour, cog, spindle loc, spindle spot, cog spawn): gen-quest-graph's positions
    const COGS: [(&str, u16, u16, (u8, i32, i32), (u8, i32, i32)); 4] = [
        ("blue", 22, 32, (1, 2569, 3240), (0, 2574, 9633)),
        ("white", 20, 31, (2, 2567, 3241), (0, 2577, 9655)),
        ("red", 23, 29, (0, 2568, 3243), (0, 2583, 9613)),
        ("black", 21, 30, (0, 2570, 9642), (0, 2613, 9639)),
    ];
    const DROP: [&[u16]; 4] = [&[22], &[20], &[23], &[21]];
    if stage != 1 { return None; }
    let j = super::db().map(|d| super::journal_text(w, d)).unwrap_or_default();
    // the journal's interface text may be gone (closed since it was read): then nothing counts as placed yet, the cogs
    // go blue → white → red → black, and a spindle that's already done says so ("already placed": the spare is dropped
    // once the journal shows it). Bailing out here let the graph pick the hot black cog first on a fresh account.
    let placed = |c: &str| j.contains(&format!("successfully placed the {c} cog"));
    // holding a cog: onto its spindle, or drop a spare
    for (i, (c, cog, pole, pole_at, _)) in COGS.iter().enumerate() {
        if w.has(*cog) {
            let spare = placed(c) || (w.recent.iter().rev().take(4).any(|(_, t)| t.contains("already placed a cog")));
            return Some(if spare { Do::DropAll { objs: DROP[i] } } else { Do::UseOnLoc { obj: *cog, loc: *pole, at: *pole_at } });
        }
    }
    // the refusal and the cooling are mesboxes (interface text, not game messages): look in both
    let recent = |m: &str| w.recent.iter().rev().take(12).any(|(_, t)| t.contains(m)) || w.texts.values().any(|t| t.contains(m));
    for (c, cog, _, _, spawn) in COGS.iter() {
        if placed(c) { continue; }
        // the hot cog: water on it once the take was refused (and not since cooled)
        if *c == "black" && recent("red hot") && !recent("cools down") {
            if w.has(WATER) { return Some(Do::UseOnObj { obj: WATER, onto: *cog, at: *spawn, done: Done::Msg("cools down") }); }
            if w.has(BUCKET) { return Some(Do::UseOnLocAt { obj: BUCKET, loc: SINK.0, x: SINK.1, z: SINK.2, at: (0, SINK.1, SINK.2 + 1), r: 2, done: Done::Has(WATER) }); }
            return Some(Do::Withdraw { obj: BUCKET, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR });
        }
        return Some(Do::TakeAt { obj: *cog, at: *spawn });
    }
    None
}

thread_local! { static CURRENT: RefCell<&'static str> = const { RefCell::new("") }; }
/// quest::plan sets this before calling a quest's step (the step fn has no id argument)
pub fn set_current(id: &'static str) { CURRENT.with(|c| *c.borrow_mut() = id); }

/// "auto:<id>" → a Quest whose step runs the compiled graph (leaked once per id)
pub fn quest(id: &str) -> Option<&'static Quest> {
    static Q: LazyLock<Mutex<HashMap<String, &'static Quest>>> = LazyLock::new(Default::default);
    graph()?.quests.get(id)?;
    let mut m = Q.lock().unwrap();
    Some(*m.entry(id.to_string()).or_insert_with(|| {
        let id: &'static str = Box::leak(id.to_string().into_boxed_str());
        Box::leak(Box::new(Quest { id, step }))
    }))
}

/// every obj this quest's graph knows (needed, used, a source's input): the bank-first rule keeps them
pub fn keep(id: &str) -> &'static [u16] {
    static K: LazyLock<Mutex<HashMap<String, &'static [u16]>>> = LazyLock::new(Default::default);
    let Some(q) = graph().and_then(|g| g.quests.get(id)) else { return &[] };
    let mut m = K.lock().unwrap();
    m.entry(id.to_string()).or_insert_with(|| {
        let mut v: Vec<u16> = q.objs.values().flatten().copied().collect();
        // + what an override uses (Clock Tower's bucket: banked by the bank-first rule, withdrawn again, 25 times)
        if let Some((_, k)) = OVERRIDE_KEEP.iter().find(|(q, _)| *q == id) { v.extend_from_slice(k); }
        Box::leak(v.into_boxed_slice())
    })
}

/// `&'static` strings/slices for the Do steps, leaked once each
fn s(x: &str) -> &'static str {
    static S: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Default::default);
    let mut m = S.lock().unwrap();
    m.entry(x.to_string()).or_insert_with(|| Box::leak(x.to_string().into_boxed_str()))
}
fn ss(v: &[String]) -> &'static [&'static str] {
    static S: LazyLock<Mutex<HashMap<Vec<String>, &'static [&'static str]>>> = LazyLock::new(Default::default);
    let key = v.to_vec();
    if let Some(x) = S.lock().unwrap().get(&key) { return x; }
    let leaked: &'static [&'static str] = Box::leak(v.iter().map(|x| s(x)).collect::<Vec<_>>().into_boxed_slice());
    S.lock().unwrap().insert(key, leaked);
    leaked
}
fn spots(v: &[(u8, i32, i32)]) -> &'static [(u8, i32, i32)] {
    static S: LazyLock<Mutex<HashMap<Vec<(u8, i32, i32)>, &'static [(u8, i32, i32)]>>> = LazyLock::new(Default::default);
    let key = v.to_vec();
    if let Some(x) = S.lock().unwrap().get(&key) { return x; }
    let leaked: &'static [(u8, i32, i32)] = Box::leak(v.to_vec().into_boxed_slice());
    S.lock().unwrap().insert(key, leaked);
    leaked
}

/// the spawn nearest to us (same level first)
fn nearest(w: &World, at: &[(u8, i32, i32)]) -> Option<(u8, i32, i32)> {
    let me = w.pos().unwrap_or((3222, 3218, 0));
    at.iter().copied().min_by_key(|(l, x, z)| ((*l != me.2) as i32 * 100_000) + (x - me.0).abs().max((z - me.1).abs()))
}

fn obj_id(q: &Q, name: &str) -> Option<u16> { q.objs.get(name).copied().flatten() }

fn missing(q: &Q, w: &World, needs: &HashMap<String, u32>, used: &Option<String>) -> Vec<String> { missing_x(q, w, needs, used, 1) }
fn missing_x(q: &Q, w: &World, needs: &HashMap<String, u32>, used: &Option<String>, k: u32) -> Vec<String> {
    let mut m: Vec<String> = needs.iter().filter(|(o, n)| obj_id(q, o).is_none_or(|i| w.inv.count(i) < **n * k)).map(|(o, _)| o.clone()).collect();
    if let Some(u) = used { if obj_id(q, u).is_none_or(|i| !w.has(i)) && !m.contains(u) { m.push(u.clone()); } }
    m.sort();
    m
}

/// a transition we can act on now: its trigger turned into a step
fn act(q: &Q, w: &World, t: &T) -> Option<Do> {
    let id = t.id?;
    // a held item needs no place (opheld*: use it where we stand)
    let here = w.pos().map(|(x, z, l)| (l, x, z)).unwrap_or((0, 3222, 3218));
    let at = if t.kind.starts_with("opheld") { here } else { nearest(w, &t.at)? };
    let used = t.used.as_deref().and_then(|u| obj_id(q, u));
    let done = t.msgs.last().map(|m| Done::Msg(s(&m.chars().take(40).collect::<String>()))).unwrap_or(Done::Chat);
    let op = |k: &str| k.trim_start_matches(|c: char| c.is_alphabetic()).parse::<u8>().unwrap_or(1);
    Some(match t.kind.as_str() {
        "opnpc1" | "apnpc1" | "opnpc3" | "opnpc4" | "opnpc5" => Do::Talk { npc: id, at, choices: ss(&t.choices) },
        // op2 is "Attack" on a fighting npc but often "Talk-to" on a quest npc: fight only what has combat stats and no
        // dialogue on the path (the batch: Fight Arena's, Chompy Bird's, Tourist Trap's op2 npcs timed out as kills)
        "opnpc2" if !t.choices.is_empty() || !super::survive::combat().contains_key(&id) => Do::Fight { npc: id, at, choices: ss(&t.choices) },
        "opnpc2" | "ai_queue3" => Do::Clear { npc: id, at, r: 8 },
        "opnpcu" | "apnpcu" => Do::UseOnNpcOnce { npc: id, obj: used?, at, r: 8 },
        // UseOnLoc walks to the loc's own reach (UseOnLocAt stood on the loc's tile: Clock Tower's red pole timed out)
        "oplocu" | "aplocu" => Do::UseOnLoc { obj: used?, loc: id, at },
        k if k.starts_with("oploc") || k == "aploc1" => Do::OpLocOnce { loc: id, op: op(k), at, timeout: 12 },
        k if k.starts_with("opobj") => Do::TakeAt { obj: id, at },
        "opheldu" => Do::UseOnHeld { obj: used?, onto: id, done },
        k if k.starts_with("opheld") => Do::OpHeld { obj: id, at: None, r: 0, done },
        _ => return None,
    })
}

/// a step toward holding `o` (bank, then its sources), or None
fn get(q: &Q, w: &World, vals: &[i64], o: &str, depth: u8) -> Option<Do> { get_n(q, w, vals, o, 1, depth) }
fn get_n(q: &Q, w: &World, vals: &[i64], o: &str, n: u32, depth: u8) -> Option<Do> {
    let oid = obj_id(q, o)?;
    if !w.bank_seen || w.bank.count(oid) > 0 {
        return Some(Do::Withdraw { obj: oid, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR });
    }
    if let Some((_, r)) = RECIPES.iter().find(|(name, _)| *name == o) {
        if let Some(d) = r(n, w) { return Some(d); }
    }
    let srcs = q.items.get(o)?;
    // quest-internal sources open at this stage first; then buy (coins), take, gather/use, kill
    // cost = tiles to the nearest spawn + a per-kind cost (a kill or a gather takes a while; quest-internal first)
    let me = w.pos().unwrap_or((3222, 3218, 0));
    let dist = |s: &Src| s.at.iter().map(|(l, x, z)| (x - me.0).abs().max((z - me.1).abs()) + if *l as i32 != me.2 as i32 { 30 } else { 0 })
        .min().unwrap_or(100_000);
    let rank = |s: &Src| dist(s) + match s.how.as_str() {
        "quest" => 0, "buy" => 30, "take" => 20, "kill" => 150,
        _ if s.used.is_some() => 40, _ => 60,
    };
    let mut order: Vec<&Src> = srcs.iter()
        .filter(|s| s.how != "quest" || s.frm.as_ref().is_none_or(|f| f.iter().any(|v| vals.contains(v))))
        .collect();
    order.sort_by_key(|s| rank(s));
    for src in order {
        // what this source itself needs: its used item and checked items, one or two levels down
        let need = missing(q, w, &src.needs, &src.used);
        if let Some(n) = need.first() {
            if depth >= 2 || n == o { continue; }
            if let Some(d) = get(q, w, vals, n, depth + 1) { return Some(d); }
            continue;
        }
        let held = src.how.starts_with("opheld") || src.kind.as_deref().is_some_and(|k| k.starts_with("opheld"));
        let here = w.pos().map(|(x, z, l)| (l, x, z)).unwrap_or((0, 3222, 3218));
        let Some(at) = (if held { Some(here) } else { nearest(w, &src.at) }) else { continue };
        let used = src.used.as_deref().and_then(|u| obj_id(q, u));
        let d = match src.how.as_str() {
            "buy" if n > 1 => Do::BuyN { npc: src.id?, at, obj: oid, slot: src.slot.unwrap_or(0), n },
            "buy" => Do::Buy { npc: src.id?, at, obj: oid, slot: src.slot.unwrap_or(0) },
            "take" => Do::TakeAt { obj: oid, at },
            "kill" => Do::Kill { npc: src.id?, at, drop: oid },
            "quest" => match src.kind.as_deref().unwrap_or("") {
                k if k.contains("npcu") => Do::UseOnNpcOnce { npc: src.id?, obj: used?, at, r: 8 },
                k if k.contains("npc") => Do::Talk { npc: src.id?, at, choices: ss(&src.choices) },
                k if k.contains("locu") => Do::UseOnLocAt { obj: used?, loc: src.id?, x: at.1, z: at.2, at, r: 1, done: Done::Has(oid) },
                k if k.contains("loc") => Do::OpLocAny { loc: src.id?, op: 1, at: spots(&[at]), gives: oid },
                "opheldu" => Do::UseOnHeld { obj: used?, onto: src.id?, done: Done::Has(oid) },
                _ => continue,
            },
            k if k.starts_with("oploc") => Do::OpLocAny { loc: src.id?, op: k[5..].parse().unwrap_or(1), at: spots(&src.at), gives: oid },
            k if k.starts_with("oplocu") || k.starts_with("aplocu") => Do::UseOnLocAt { obj: used?, loc: src.id?, x: at.1, z: at.2, at, r: 1, done: Done::Has(oid) },
            k if k.starts_with("opnpcu") => Do::UseOnNpc { obj: used?, npc: src.id?, at, gives: oid },
            k if k.starts_with("opnpc") => Do::Talk { npc: src.id?, at, choices: ss(&src.choices) },
            "opheldu" => Do::UseOnHeld { obj: used?, onto: src.id?, done: Done::Has(oid) },
            _ => continue,
        };
        return Some(d);
    }
    None
}

/// (quest, stage) → how often each step was planned at it: a step planned over and over without the stage moving is
/// failing (Clock Tower's red-hot black cog: "take timed out" forever while three other cogs waited), so after
/// TRIES it's skipped for a while and the next candidate gets a turn
static TRIED: LazyLock<Mutex<HashMap<(String, usize), (std::time::Instant, HashMap<String, u32>)>>> = LazyLock::new(Default::default);
const TRIES: u32 = 8;
const RESET: std::time::Duration = std::time::Duration::from_secs(600);
fn tried(id: &str, stage: usize, d: &Do) -> u32 {
    let k = format!("{d:?}");
    TRIED.lock().unwrap().get(&(id.to_string(), stage)).and_then(|(_, m)| m.get(&k).copied()).unwrap_or(0)
}
fn note(id: &str, stage: usize, d: Do) -> Do {
    let mut m = TRIED.lock().unwrap();
    let e = m.entry((id.to_string(), stage)).or_insert_with(|| (std::time::Instant::now(), HashMap::new()));
    if e.0.elapsed() > RESET { *e = (std::time::Instant::now(), HashMap::new()); }
    *e.1.entry(format!("{d:?}")).or_default() += 1;
    d
}

/// The step for this stage of an auto quest (the quest id comes from `set_current`).
pub fn step(stage: usize, w: &World) -> Do {
    let id = CURRENT.with(|c| *c.borrow());
    let wait = Do::Wait { done: Done::Chat, timeout: 5 };
    if let Some((_, f)) = OVERRIDES.iter().find(|(q, _)| *q == id) {
        if let Some(d) = f(id, stage, w) { return d; }
    }
    let Some(q) = graph().and_then(|g| g.quests.get(id)) else { return wait };
    let Some(vals) = q.stages.get(stage) else { return wait };
    // the transitions out of this stage that we can reach (a target with an id and a spawn)
    let lacks_ok = |t: &T| t.guards.iter().all(|g| {
        g.get(0).and_then(|k| k.as_str()) != Some("lacks")
            || g.get(1).and_then(|o| o.as_str()).and_then(|o| obj_id(q, o)).is_none_or(|i| !w.has(i))
    });
    let open: Vec<&T> = q.trans.iter().filter(|t| vals.contains(&t.frm) && t.id.is_some() && (!t.at.is_empty() || t.kind.starts_with("opheld")) && lacks_ok(t)).collect();
    // a counter: the same trigger with the same single need at several values of this stage (hand in one per value);
    // gather them all before going (the npc takes every one we carry in one talk)
    let reps = |t: &T| -> u32 {
        if t.needs.len() != 1 || t.needs.values().next() != Some(&1) { return 1; }
        open.iter().filter(|u| u.kind == t.kind && u.id == t.id && u.needs == t.needs).count().clamp(1, 27) as u32
    };
    let mut cands: Vec<(&T, Vec<String>, u32)> = open.iter().map(|t| { let k = reps(t); (*t, missing_x(q, w, &t.needs, &t.used, k), k) }).collect();
    // fewest missing items first; then the shortest dialogue (a longer path is usually a detour)
    // fewest missing items; a transition that checks the progress varp before one that doesn't; the smallest jump
    // (a late-stage kill "open" from every value isn't the next step); the shortest dialogue
    cands.sort_by_key(|(t, m, _)| (m.len(), !t.qg, (t.to - t.frm).max(0), t.choices.len()));
    // two passes: skip steps that keep failing at this stage; if every candidate does, take the first anyway
    for pass in 0..2 {
        for (t, m, k) in &cands {
            let d = if m.is_empty() { act(q, w, t) }
                else { m.iter().filter_map(|o| get_n(q, w, vals, o, t.needs.get(o).copied().unwrap_or(1) * k, 0)).find(|d| pass == 1 || tried(id, stage, d) < TRIES) };
            if let Some(d) = d {
                if pass == 1 || tried(id, stage, &d) < TRIES { return note(id, stage, d); }
            }
        }
    }
    wait
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_ids_resolve_for_the_role() {
        // quest::role can put "auto:<id>" in ORDER: it resolves to the compiled runner, keyed as "<id>" in quests.json
        assert_eq!(super::super::qkey("auto:cog"), "cog");
        assert_eq!(super::super::qkey("cook"), "cook");
        if graph().is_none() { return; } // no compiled graph in this checkout
        let q = super::super::quest("auto:cog").expect("auto:cog");
        assert_eq!(q.id, "cog");
        assert!(super::super::db().is_some_and(|d| d.quests.contains_key(q.id)));
    }

    #[test]
    fn cook_compiles_to_talk_then_ingredients() {
        let Some(q) = quest("cook") else { return }; // no graph in this checkout (gitignored data): nothing to test
        set_current(q.id);
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        // stage 0: the cook, "What's wrong?" → "Yes, I'll help you."
        match (q.step)(0, &w) { Do::Talk { choices, .. } => assert!(choices.iter().any(|c| c.contains("help you")), "{choices:?}"), d => panic!("{d:?}") }
        // stage 1 with nothing: the bank first, then a source per ingredient
        assert!(matches!((q.step)(1, &w), Do::Withdraw { .. }));
        w.bank_seen = true;
        let d = (q.step)(1, &w);
        assert!(!matches!(d, Do::Wait { .. }), "an ingredient source: {d:?}");
    }
}
