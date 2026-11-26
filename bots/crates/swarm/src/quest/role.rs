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
pub const ORDER: &[&str] = &["romeojuliet", "cook", "runemysteries", "sheep", "hetty", "priest", "imp", "druid", "vampire", "haunted", "hunt", "prince", "gobdip", "demon", "drunkmonk", "fortress", "squire", "waterfall", "murder", "fluffs", "elena", "mcannon", "ball", "sheepherder", "priestperil", "auto:hazeelcult", "biohazard", "auto:junglepotion", "death", "troll"];
const MAX_FAILS: u32 = 6;
/// at most this many Steels on a quest at once; the next one takes its following quest and comes back later. Imp Catcher
/// hunts the three imps south of Falador for four rare bead drops: more hunters only queue for the same kills (user,
/// 2026-11-18). Witch's House: the shed door refuses the key while anyone is inside (quest_ball.rs2 oplocu,witchsheddoor:
/// "I can hear someone inside!"), and a second Steel would wait it out on the strip in the witch's reach.
fn cap(id: &str) -> Option<usize> { match id { "imp" => Some(2), "ball" => Some(1), _ => None } }
#[cfg(test)]
pub(crate) fn cap_of(id: &str) -> Option<usize> { cap(id) }
const MAX_STAGE: Duration = Duration::from_secs(45 * 60);
/// a quest given up (STUCK) is tried again after this: fixes ship all the time, and "all done" used to retire a Steel
/// that had merely failed most quests (Eli, Ivo, Ora, Sol, Tam, Ula, Wyn, Zed: "all done (12 quests tried)", 2026-11-18)
const RETRY: Duration = Duration::from_secs(30 * 60);
/// nothing open (the rest stuck-pending, or only capped quests left): fight this long, then look again. Waiting with an
/// empty plan kept the Steel "active", which gates its combat, recovery and stranded check: Gus, Ned, Bo stood frozen
/// with only Imp Catcher left and its two slots taken (2026-11-18)
const REST: Duration = Duration::from_secs(5 * 60);
/// a stage that is a long hunt by design: Imp Catcher's four beads (5/128 a kill each, ~53 kills expected, imps teleport)
/// and Prince Ali's stage 2, the gather: imprint + bronze bar (Rimmington mine, Falador furnace), wig (wool, dye from
/// Aggie), paste (Port Sarim, imps' ashes), Varrock's skirt: qpa1 took ~1 h for the whole quest on foot; 17 STUCKs
/// "stage 2 for 45 min" (2026-11-18)
/// + stages that gather and cook their own supplies: Demon Slayer 3 (10 food, then Delrith), Waterfall (food, runes, rope),
/// The Knight's Sword (the redberry pie, the ice dungeon's food): "stage 3 for 45 min" for Kit and Zed, "stage 2 for 45
/// min" for Vic, all still working (2026-11-19)
/// Imp Catcher's bead hunt: 4 beads at 5/128 a kill (~53 kills), imps teleport mid-fight, at most 2 hunters; Rex Steel
/// hunted the whole 120 min with no loop, only imps "gone or timed out" (2026-11-19): 300 min
fn max_stage(id: &str) -> Duration {
    match id {
        "imp" => Duration::from_secs(300 * 60),
        "prince" | "demon" | "waterfall" | "squire" | "ball" => Duration::from_secs(120 * 60),
        _ => MAX_STAGE,
    }
}

/// Quests a bot has really completed: green in some drafted Steel's quest list (every account here is a bot, so a green
/// entry is a bot's live completion). Steels take these first; the rest only get SCOUTS at a time, so a quest that was
/// never finished (new, or broken) is tested by a few while the fleet does quests known to work (user, 2026-11-18).
/// Rebuilt from the quest lists every login sends, so it needs no file.
static CONFIRMED: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Default::default);
/// at most this many Steels at once on a quest nobody has completed yet
const SCOUTS: usize = 2;
/// the quests confirmed so far (status JSON, tests)
pub fn confirmed() -> HashSet<&'static str> { CONFIRMED.lock().unwrap().clone() }

/// one-shot steps (finish in one trip) planned more than this many times in a row: a loop (role: `repeat`)
const MAX_REPEAT: u32 = 12;
fn one_shot(d: &super::Do) -> bool {
    use super::Do::*;
    matches!(d, Withdraw { .. } | WithdrawN { .. } | Wear { .. } | Unwield { .. } | Buy { .. } | BuyN { .. } | MakeRoom { .. })
}

/// control "quest_hold": quest ids no Steel takes (one on it drops it at its next think); absent / empty = none
pub static HOLD: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
fn held(q: &str) -> bool { let h = HOLD.lock().unwrap(); !h.is_empty() && (h.contains(q) || h.contains(super::qkey(q))) }

/// control "steel_quests"
pub static TARGET: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct Bot {
    run: Option<Run>,
    /// quests completed (green / complete journal), this process
    done: HashSet<&'static str>,
    /// quests given up (STUCK) → when: retried after RETRY
    stuck: HashMap<&'static str, Instant>,
    fails: u32,
    stage: Option<(usize, Instant)>,
    /// every quest completed: back to combat for good
    finished: bool,
    /// nothing open right now: combat until then (not `active`)
    rest_until: Option<Instant>,
    /// what the bot was last seen doing on this quest (refreshed every think): the STUCK report (user, 2026-11-18)
    seen: String,
    /// a trip failed "no path": maybe the fare (web walking plans a boat only when we can pay it). The next plan, short of
    /// FARE_COINS, gets coins first and retries; with the coins the failure counts as usual.
    no_path: bool,
    /// the last plan was another quest's escape (role::plan's pocket checks), not this quest's step: its "no path" is no
    /// fare problem and the fare check (after the escapes) never runs for it, so it counts as an ordinary failure, here
    /// and in rcarmy's relog count (Cy, Fen Steel retried a misplaced Waterfall escape uncounted, 2026-11-21)
    escaping: bool,
    /// coins were fetched for that fare (bank or treasury): the next check with the fare in hand is the retry, not a failure
    fare_fetched: bool,
    /// the last one-shot step planned and how many times in a row (repeat guard, `loops`)
    repeat: Option<(super::Do, u32)>,
    /// a no-path with the fare in hand: carrying food raises a sturdy bot's risk budget (webwalk Caps::risk_budget), so
    /// get PATH_FOOD first and retry once before it counts. 1 = fetching, 2 = tried with food (the STUCK reason says so)
    path_food: u8,
    /// nothing open, a quest waiting on a skill (quest::missing): training toward it (quest::train). Run is the planner's
    /// scratch for `act`; the label is what quest::status shows
    train: Option<(Run, String)>,
    train_fails: u32,
    /// the total xp at the last training step: any gain since (a log cut, a fire lit, a fish netted) is progress and
    /// starts the failure count over. Before, only a level of the trained skill did, so Firemaking's ~20 chops per load
    /// at 25% a roll (bronze axe, woodcut.rs2) piled up 6 timed-out chops between levels (Kit Steel, 2026-11-22)
    train_xp: u32,
    /// the training chop's gather loop state (task::gather, train::chop_actions): its claimed tree among the Steels
    gather: crate::task::gather::State,
    /// training-tree chop timeouts since the last counted one (chop_quiet: 1 in CHOP_QUIET counts)
    chop_quiet: u32,
    /// the placeholder left in BOTS while `plan` runs with this bot's state taken out: the quest (ORDER id) it was on,
    /// so the other Steels' cap counts still see it
    planning: Option<&'static str>,
}

impl Bot {
    /// the ORDER id of the quest this bot is on (counted against `cap` and SCOUTS)
    fn on_quest(&self) -> Option<&'static str> { self.run.as_ref().map(|r| order_id(r.quest.id)).or(self.planning) }
}

/// The ORDER id of a running quest. A Run carries the spec's id, which for "auto:<id>" is the bare `<id>` (the compiled
/// runner keys quests.json by it), while `done`, `stuck` and the cap counts are keyed by ORDER ids. Mixing the two froze
/// the swarm (2026-11-22): Mae Steel completed Hazeel Cult, `Plan::Done` put "hazeelcult" in `done`, `pick` looked for
/// "auto:hazeelcult", re-picked it, got Done again, and spun forever with BOTS held: 13 crash-restarts in 50 min.
fn order_id(qid: &'static str) -> &'static str {
    ORDER.iter().copied().find(|o| super::qkey(o) == qid).unwrap_or(qid)
}

/// where BOTS was last taken (the FREEZE line names it: locks.rs)
pub(crate) static BOTS_SITE: crate::locks::Site = crate::locks::Site::new();
/// BOTS, with the caller's file:line recorded for the freeze report
#[track_caller]
fn lock_bots() -> std::sync::MutexGuard<'static, HashMap<String, Bot>> {
    let g = BOTS.lock().unwrap_or_else(|e| e.into_inner());
    BOTS_SITE.mark();
    g
}

/// a bot's state taken out of BOTS for one plan (`plan` runs the quest planner with the map released): put back on drop,
/// a panic included
struct Taken<'a> { name: &'a str, b: Option<Bot> }
impl Drop for Taken<'_> {
    fn drop(&mut self) {
        if let Some(b) = self.b.take() { lock_bots().insert(self.name.to_string(), b); }
    }
}

/// the most passes `plan_bot`'s loop makes in one think: each pass either returns or ends one quest (STUCK, done), so
/// more than ORDER's length means a pass that changes nothing (the 2026-11-22 freeze): rest instead of spinning
const MAX_PASSES: usize = ORDER.len() + 8;

/// Training (nothing open, a quest only blocked by a skill: quest::train), one step. None: nothing to train, or the
/// training failed MAX_FAILS actions in a row (then rest and fight; the next rest's end tries again).
fn train_step(name: &str, b: &mut Bot, w: &World, rt: &HashMap<String, Route>, seed: usize) -> Option<Vec<Action>> {
    train_progress(b, w);
    if b.train_fails >= MAX_FAILS {
        log(format!("{name}: QUEST training stopped: {MAX_FAILS} failed actions in a row ({})", b.train.as_ref().map(|t| t.1.as_str()).unwrap_or("?")));
        b.train = None; b.train_fails = 0;
        return None;
    }
    // collecting coins at the treasury (a control-key test or a training NeedCoins): stand there, the desk runs in the session
    if coin_ask(name).is_some() { if let Some(v) = coin_trip(name, w) { return Some(v); } }
    let done = |q: &str| b.done.contains(q) || super::db().and_then(|d| d.quests.get(super::qkey(q))).and_then(|q| super::qstate(w, q.com)) == Some(super::QState::Done);
    // a guest trains only for its own quest: Mira Tanner (a courier, Plague City given up at a sold-out shop) went to
    // collect The Knight's Sword's iron bars from the fleet's keeper (2026-11-20)
    let only = guest_of(name);
    let mine = |q: &&&str| only.is_none_or(|g| g == **q);
    // ORDER's quests first, then the ones outside it that only a skill blocks (quest::train::TRAIN_FOR), rotated by the
    // bot's draft offset: in list order every Steel took the first one with a step, so all 17 trained Firemaking for
    // Sea Slug and none Agility or Crafting (16 min after 2f62d5b, 2026-11-22)
    let targets = ORDER.iter().chain(train_for(seed).into_iter().filter(|q| !ORDER.contains(q)));
    let found = targets.filter(|q| mine(q)).filter(|q| !done(q)).find_map(|q| super::train(q, w, seed).map(|(l, d)| (*q, l, d)));
    let (id, label, d) = match found { Some(f) => f, None => {
        // trained as far as the Steel can: what's left comes from the fleet (iron bars)
        if let Some(v) = bar_trip(name, w, only) {
            if let Some((_, l)) = b.train.take() { log(format!("{name}: QUEST training done ({l} was the last)")); }
            if bar_ask(name).is_some() && b.seen != "collecting iron bars at the bar desk" {
                log(format!("{name}: QUEST iron bars from the fleet's keeper (holding {})", w.inv.count(crate::fleet::IRON_BAR)));
                b.seen = "collecting iron bars at the bar desk".into();
            }
            return Some(v);
        }
        // every open quest is full or done: train a general skill rather than stand in a saturated pen (guests keep to their quest)
        let idle = if only.is_none() { super::train::idle_train(w, seed) } else { None };
        let Some((label, d)) = idle else {
            if let Some((_, l)) = b.train.take() { log(format!("{name}: QUEST training done ({l} was the last)")); }
            return None;
        };
        let Some(&id) = super::train::TRAIN_FOR.first() else { return None };
        (id, label, d)
    } };
    let fresh = b.train.as_ref().is_none_or(|t| t.1.split(' ').nth(1) != label.split(' ').nth(1));
    if fresh { log(format!("{name}: QUEST {id}: {label} (nothing else open)")); }
    // a level gained is progress: the failure count starts over
    if b.train.as_ref().is_some_and(|t| t.1 != label) { b.train_fails = 0; }
    let q = super::quest(id)?;
    // a new target quest: its own Run (MakeRoom keeps that quest's items, not the last target's)
    if b.train.as_ref().is_some_and(|t| t.0.quest.id != q.id) { b.train = None; }
    let (run, l) = b.train.get_or_insert_with(|| (Run::new(q), label.clone()));
    *l = label.clone();
    b.seen = format!("{label}: {d:?} at {:?}", w.pos());
    if d == super::Do::Chop { return Some(super::train::chop_actions(name, w, &mut b.gather)); }
    match super::act(run, w, rt, &label, d) {
        Plan::Act(v) => Some(v),
        Plan::Stuck(why) => { b.train_fails += 1; log(format!("{name}: QUEST {label}: {why}")); Some(vec![]) }
        // coins (Crafting's tanner and thread) with none banked: the treasury, as a quest's NeedCoins does
        Plan::NeedCoins => {
            if let Some(why) = refused(name) { b.train_fails += 1; log(format!("{name}: QUEST {label}: no coins in the bank and none from the treasury ({why})")); return Some(vec![]); }
            if coin_ask(name).is_none() { log(format!("{name}: QUEST {label}: out of coins: to the treasury for {QUEST_COINS}")); }
            match coin_trip(name, w) {
                Some(v) => Some(v),
                None => { b.train_fails += 1; Some(vec![]) }
            }
        }
        _ => Some(vec![]),
    }
}

/// quest::train::TRAIN_FOR from this bot's offset on (each Steel starts on a different skill target, the rest after it)
fn train_for(seed: usize) -> Vec<&'static &'static str> {
    let t = super::train::TRAIN_FOR;
    (0..t.len()).map(|k| &t[(seed + k) % t.len()]).collect()
}

/// xp gained since the last training step: the failure count starts over (see `Bot::train_xp`)
fn train_progress(b: &mut Bot, w: &World) {
    let xp: u32 = w.stats.values().map(|s| s.0).sum();
    if xp > b.train_xp { b.train_fails = 0; }
    b.train_xp = xp;
}

/// what this Steel is training now (quest::status), if anything
pub fn training(name: &str) -> Option<String> {
    if let Some(n) = bar_ask(name) { return Some(format!("collecting {n} iron bars at the bar desk")); }
    lock_bots().get(name).and_then(|b| b.train.as_ref()).map(|t| t.1.clone())
}

/// A training chop timed out on a training tree (train::chop_timed_out): a missed bronze-axe roll or a tree felled
/// under someone else, expected, so rcarmy logs no FAIL and counts it nowhere, except 1 in CHOP_QUIET (as fleet.rs
/// does its loc timeouts) so a chop that never lands still ends in the relog / training stop. Before, every one
/// counted: Fen Steel relogged on 6 in a row, then stopped Firemaking on 6 more (2026-11-22). true: skip it.
pub const CHOP_QUIET: u32 = 5;
pub fn chop_quiet(name: &str, f: &crate::exec::Fail) -> bool {
    let mut bots = lock_bots();
    let Some(b) = bots.get_mut(name) else { return false };
    if b.run.is_some() || b.train.is_none() || !super::train::chop_timed_out(f) { return false; }
    b.chop_quiet += 1;
    if b.chop_quiet >= CHOP_QUIET { b.chop_quiet = 0; return false; }
    true
}

/// food a sturdy Steel fetches before retrying a trip that failed "no path" with the fare in hand
pub(crate) const PATH_FOOD: u32 = 6;
/// coins a questing Steel carries before a trip that failed "no path" is tried again (boat fares are 30 each way)
pub const FARE_COINS: u32 = 60;

/// Karamja (recovery.rs: within 40 of the island's customs officer, level 0)
/// + Musa Point: recovery's spots only know the Brimhaven officer, so a Steel at Luthas's plantation (2942,3151) wasn't
/// "on Karamja", never earned its fare, and failed every quest with "no path" (Vic Steel, 2026-11-18). Officers from the
/// maps' NPC sections (customs_officer: 2772,3231 Brimhaven; 2953,3147 Musa Point).
/// west of this x is Karamja's side of the strait (its land ends ≈ 2972; Mudskipper Point's starts ≈ 2984)
pub const KARAMJA_EAST_X: i32 = 2980;
/// the mainland's shore south of Rimmington and Port Sarim (x 2936..2979 down to z 3189, reachable on foot from
/// Lumbridge): Karamja's north coast east of x 2930 ends below z 3160 (quest::boxes islands_are_off_the_mainland, 2026-11-22)
pub fn mainland_shore(x: i32, z: i32) -> bool { x >= 2930 && z >= 3170 }
pub fn on_karamja(w: &World) -> bool {
    crate::recovery::on_karamja(w).is_some() || w.pos().is_some_and(|(x, z, l)| karamja_at(x, z, l))
}
/// on_karamja's own test of a tile (quest::boxes checks that no tile of it is reachable on foot from the mainland)
pub fn karamja_at(x: i32, z: i32, l: u8) -> bool {
    const OFFICERS: [(i32, i32); 2] = [(2772, 3231), (2953, 3147)];
    // + the island's south and middle as a box (x 2740..=2990, z 2870..=3195; the mainland's Rimmington/Port Sarim are
    // z ≥ 3200): Vic Steel at (2909,3157), 44 from the Musa Point officer, wasn't "on Karamja" and walked into "no path"
    // forever (2026-11-18)
    // - the mainland's Mudskipper Point strip south of Port Sarim (x ≥ 2984, z 3160..3195): 34 from the Musa officer
    // and inside the box, so Tam Steel (2987,3176, 0 coins) "earned the fare" at banana trees he could only reach by
    // boat: 63 "no path" an hour (2026-11-22). Karamja's land ends at x ≈ 2972 (webwalk route grid, 2026-11-22).
    l == 0 && z < 6400 && x < KARAMJA_EAST_X && !mainland_shore(x, z)
        && (OFFICERS.iter().any(|(ox, oz)| (x - ox).abs().max((z - oz).abs()) <= 40) || ((2740..=2990).contains(&x) && (2870..=3195).contains(&z)))
}

/// Stranded on Karamja without the 30-coin fare (Vic Steel, 2026-11-18): Luthas pays exactly 30 for a crate of 10
/// bananas (scripts/areas/area_karamja luthas.rs2). Pick 10, take the job, fill the crate, collect.
fn earn_karamja_fare(w: &World) -> super::Do {
    use super::hunt::*;
    use super::{Do, Link, Until};
    if w.inv.count(BANANA) < 10 { return Do::OpLocAny { loc: BANANA_TREE_FULL, op: 1, at: BANANA_TREES, gives: BANANA }; }
    Do::Chain(&[
        // employed already (a Pirate's Treasure crate left half full, Vic Steel 2026-11-18): Luthas only asks about the
        // crate, "No, the crate isn't full yet." Fill it and collect, as hunt.rs does
        Link::Talk { npc: LUTHAS, at: AT_LUTHAS, choices: &["Could you offer me employment", "Will you pay me for another", "the crate isn't full yet"] },
        // a half-full crate takes fewer than 10: "The crate is already full." ends the filling too (banana_crate.rs2)
        Link::UseOnLoc { obj: BANANA, loc: BANANA_CRATE, at: AT_BANANA_CRATE, until: Until::LacksOrMsg(BANANA, "already full") },
        Link::Talk { npc: LUTHAS, at: AT_LUTHAS, choices: &["I'll be on my way"] },
    ])
}

/// The fare chore as actions, for any job (recovery.rs: a Miner a random event left on Karamja with no coins sailed
/// nowhere and relogged forever, 2026-11-19). A full pack is emptied first (10 bananas need 10 slots; coins stay).
pub fn karamja_fare_actions(w: &World, rt: &HashMap<String, Route>) -> Option<Vec<Action>> {
    use super::hunt::BANANA;
    if w.inv.count(BANANA) < 10 && w.free_slots() < 10 {
        let mut keep = vec![crate::ids::COINS, BANANA];
        keep.sort(); keep.dedup();
        return Some(vec![Action::Drop { keep }]);
    }
    let mut run = Run::new(&super::QUESTS[0]);
    match super::act(&mut run, w, rt, "the Karamja fare", earn_karamja_fare(w)) {
        Plan::Act(v) if !v.is_empty() => Some(v),
        _ => None,
    }
}

/// The observed state for a STUCK report: stage, step, where we stand, what's open, the last game messages.
fn observe(run: &Run, w: &World) -> String {
    let msgs: Vec<&str> = w.recent.iter().rev().take(4).map(|(_, m)| m.as_str()).collect();
    format!("stage {:?}, step {:?}, at {:?}, chat {:?}, main if {:?}, hp {}, inv {}/28, last msgs {:?}",
        run.stage, run.last, w.pos(), w.chat, w.main_if, w.level(3), w.inv.used(), msgs)
}

/// drafted Steels → their start offset in ORDER (sorted-name index): spread over the quests, so each quest's bugs show
/// on two bots at once instead of the whole family hitting the first quest's (user, 2026-11-18)
static DRAFT: LazyLock<Mutex<HashMap<String, usize>>> = LazyLock::new(Default::default);
/// Guest questers: a bot of another job doing one quest through this role (a courier's Plague City for Ardougne Teleport,
/// courier.rs). Not re-dealt by `refresh`; the owner adds and removes it.
static GUESTS: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Default::default);
/// `name` does quest `id` through this role from now on (rcarmy's session hooks follow `active`)
pub fn guest(name: &str, id: &'static str) { GUESTS.lock().unwrap().insert(name.to_string(), id); }
pub fn unguest(name: &str) { GUESTS.lock().unwrap().remove(name); }
fn guest_of(name: &str) -> Option<&'static str> { GUESTS.lock().unwrap().get(name).copied() }
static BOTS: LazyLock<Mutex<HashMap<String, Bot>>> = LazyLock::new(Default::default);
/// lines for the army event log, drained by `events`
static LOG: LazyLock<Mutex<Vec<String>>> = LazyLock::new(Default::default);

// ---- coins from the treasury (fleet.rs Job::Treasurer, the coin_out desk; user 2026-11-18)
/// a questing Steel short of coins is topped up to this many
pub const QUEST_COINS: u32 = 300;
/// pack/interface.pack 8134=questjournal_scroll: the journal the quest planner opens to read the stage
pub const QUEST_JOURNAL_IF: u16 = 8134;
/// name → coins it is collecting at the treasury (the session registers it in fleet.coin_need and runs the desk)
static COIN_ASK: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
/// name → when the treasury last couldn't pay it, and why (the quest gives up until COIN_RETRY has passed)
static COIN_REFUSED: LazyLock<Mutex<HashMap<String, (Instant, String)>>> = LazyLock::new(Default::default);
const COIN_RETRY: Duration = Duration::from_secs(600);
/// the coins this Steel is collecting at the treasury now, if any
pub fn coin_ask(name: &str) -> Option<u32> { COIN_ASK.lock().unwrap().get(name).copied() }
/// control key `coin_test`: put this Steel on the treasury's book as if a quest lacked fare money (toolkit 09 phase 2 test)
pub fn coins_want(name: &str) { COIN_ASK.lock().unwrap().insert(name.to_string(), QUEST_COINS); }
/// topped up (or the ask ended): stop collecting
pub fn coins_done(name: &str) { COIN_ASK.lock().unwrap().remove(name); }
/// the treasury can't pay now: the next plan gives the quest up (retried later like any stuck quest)
pub fn coins_refused(name: &str, why: &str) {
    COIN_ASK.lock().unwrap().remove(name);
    COIN_REFUSED.lock().unwrap().insert(name.to_string(), (Instant::now(), why.to_string()));
}
fn refused(name: &str) -> Option<String> {
    COIN_REFUSED.lock().unwrap().get(name).filter(|(t, _)| t.elapsed() < COIN_RETRY).map(|(_, why)| why.clone())
}
// ---- iron bars from the fleet (fleet.rs bar_out desk, the iron smiths' keeper; The Knight's Sword, user 2026-11-18)
/// name → (bars it must hold, when it started waiting)
static BAR_ASK: LazyLock<Mutex<HashMap<String, (u32, Instant)>>> = LazyLock::new(Default::default);
/// name → when a wait at the bar desk ran out (no keeper, no bars): not again for BAR_RETRY
static BAR_REFUSED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const BAR_WAIT: Duration = Duration::from_secs(10 * 60);
const BAR_RETRY: Duration = Duration::from_secs(30 * 60);
/// the bars this Steel is collecting at the bar desk now, if any
pub fn bar_ask(name: &str) -> Option<u32> { BAR_ASK.lock().unwrap().get(name).map(|(n, _)| *n) }
/// holding them (or the ask ended): stop collecting
pub fn bars_done(name: &str) { BAR_ASK.lock().unwrap().remove(name); }
/// A step toward the bars the quest's requirements still lack (quest::wants): to the bar desk and wait there; None when
/// nothing is wanted, or the last wait ran out within BAR_RETRY.
fn bar_trip(name: &str, w: &World, only: Option<&'static str>) -> Option<Vec<Action>> {
    let Some((obj, n)) = ORDER.iter().filter(|q| only.is_none_or(|g| g == **q)).find_map(|q| super::wants(q, w)) else { bars_done(name); return None };
    if obj != crate::fleet::IRON_BAR { return None; }
    if BAR_REFUSED.lock().unwrap().get(name).is_some_and(|t| t.elapsed() < BAR_RETRY) { return None; }
    let target = w.inv.count(obj) + n;
    let since = {
        let mut a = BAR_ASK.lock().unwrap();
        let e = a.entry(name.to_string()).or_insert((target, Instant::now()));
        e.0 = e.0.max(target);
        e.1
    };
    if since.elapsed() > BAR_WAIT {
        log(format!("{name}: QUEST no iron bars from the fleet in {} min; combat meanwhile, again in {} min", BAR_WAIT.as_secs() / 60, BAR_RETRY.as_secs() / 60));
        bars_done(name);
        BAR_REFUSED.lock().unwrap().insert(name.to_string(), Instant::now());
        return None;
    }
    let (x, z) = crate::fleet::BAR_SPOT;
    if w.pos().is_some_and(|p| p.2 == 0) && w.dist(x, z) <= 20 {
        // standing in the desk's radius, modal-free (an open interface blocks the trade, as at the treasury)
        if w.main_if.is_some() && !crate::army::in_trade(w) {
            return Some(vec![Action::Dialog { choices: vec![], until: crate::exec::Cond::Lacks(u16::MAX), timeout: 5 }]);
        }
        return Some(vec![]);
    }
    Some(vec![Action::Travel(crate::webwalk::render::Goal::near(0, x, z, 3))])
}

/// to the treasury (the coin desk runs in the session once we stand there)
fn coin_trip(name: &str, w: &World) -> Option<Vec<Action>> {
    let (x, z) = crate::fleet::treasury_spot()?;
    // the desk can't pay into a full pack ("no free slot for coins", Mae Steel ×6, 2026-11-19): room first
    if let Some(v) = super::room_trip(w, crate::ids::COINS) { return Some(v); }
    COIN_ASK.lock().unwrap().entry(name.to_string()).or_insert(QUEST_COINS);
    // anywhere inside the coin desk counts as there, as for fleet workers (fleet.rs at_treasury: radius 25). At "≤ 3" a
    // Steel nudged off the spot (the danger guard stepping away from a pickpocketed man, a random event) planned the
    // walk back every think: the exec was never idle for the desk's partner side, and each move click closed the
    // Treasurer's trade window ("trade aborted (we closed it)"): 1 grant in 324 coin_out turns (2026-11-18)
    let desk = crate::fleet::coin_out_desk();
    if w.pos().is_some_and(|p| p.2 == 0) && w.dist(x, z) <= desk.radius - 5 { return Some(vec![]); }
    Some(vec![Action::Travel(crate::webwalk::render::Goal::near(0, x, z, 3))])
}

/// one line in the army events (Shared::event prints it to the log too)
fn log(l: String) { LOG.lock().unwrap().push(l); }
/// QUEST lines since the last call (the control poll puts them in the army events)
pub fn events() -> Vec<String> { std::mem::take(&mut *LOG.lock().unwrap()) }

/// Re-deal the draft from the roster (every control poll).
pub fn refresh(s: &Shared) {
    let n = TARGET.load(Ordering::Relaxed);
    let mut names: Vec<&str> = s.roster.iter()
        .filter(|m| m.job == Job::Duelist && !m.retired)
        .map(|m| m.name.as_str()).collect();
    names.sort();
    let bots = lock_bots();
    // a bot that finished every quest gives its slot to the next one
    let pick: HashMap<String, usize> = names.into_iter().filter(|n| !bots.get(*n).is_some_and(|b| b.finished)).take(n)
        .enumerate().map(|(i, n)| (n.to_string(), i % ORDER.len())).collect();
    *DRAFT.lock().unwrap() = pick;
}

/// This Steel is questing now (the session skips its combat ticks, recovery and the stranded check).
pub fn active(name: &str) -> bool {
    (DRAFT.lock().unwrap().contains_key(name) || guest_of(name).is_some())
        && !lock_bots().get(name).is_some_and(|b| b.finished || b.rest_until.is_some_and(|t| Instant::now() < t))
}

/// Claim `id` for `name` against the live counts under the BOTS lock: false when other Steels already fill its cap (or its
/// scout slots while unconfirmed). On success the bot's placeholder holds the quest for the others' counts.
fn reserve(name: &str, id: &'static str, confirmed: &HashSet<&'static str>) -> bool {
    let mut bots = lock_bots();
    let n = bots.iter().filter(|(o, b)| o.as_str() != name && b.on_quest() == Some(id)).count();
    let limit = cap(id).or(if confirmed.contains(id) { None } else { Some(SCOUTS) });
    if limit.is_some_and(|c| n >= c) { return false; }
    bots.entry(name.to_string()).or_default().planning = Some(id);
    true
}

/// What a Steel takes next.
#[derive(Debug, PartialEq)]
enum Pick { Quest(&'static str), Rest, Finished }

/// The next quest in this bot's order (from `offset`): not completed, not given up within RETRY, not full (cap: `on` =
/// other Steels per quest). None open: Finished once every quest is completed, else Rest.
fn pick(b: &Bot, offset: usize, on: &HashMap<&'static str, usize>, now: Instant, confirmed: &HashSet<&'static str>, ok: impl Fn(&str) -> bool) -> Pick {
    let n_on = |q: &str| on.get(q).copied().unwrap_or(0);
    let open = |q: &&'static str| !b.done.contains(q) && ok(q)
        && b.stuck.get(q).is_none_or(|t| now.duration_since(*t) >= RETRY)
        && cap(q).is_none_or(|c| n_on(q) < c);
    let rot = || (0..ORDER.len()).map(|k| ORDER[(offset + k) % ORDER.len()]);
    // confirmed quests first (still spread by offset); then an unconfirmed one if it has a scout slot free
    let first = rot().filter(|q| confirmed.contains(q)).find(|q| open(q))
        .or_else(|| rot().filter(|q| !confirmed.contains(q)).find(|q| open(q) && n_on(q) < SCOUTS));
    match first {
        Some(id) => Pick::Quest(id),
        None if ORDER.iter().all(|q| b.done.contains(q)) => Pick::Finished,
        None => Pick::Rest,
    }
}

/// This Steel's current quest is Ernest the Chicken (its own steps handle the manor pockets).
pub fn on_ernest(name: &str) -> bool {
    lock_bots().get(name).and_then(|b| b.run.as_ref()).is_some_and(|r| r.quest.id == "haunted")
}

/// This Steel's quest is taking its gear off right now (its last planned step is an Unwield), or keeps it off on the way
/// to Glarial's tomb (`waterfall::gear_off`: the bank trip after the Unwield isn't one).
pub fn unwielding(name: &str, w: &World) -> bool {
    lock_bots().get(name).and_then(|b| b.run.as_ref()).is_some_and(|r| gear_off(r, w))
}

pub(super) fn gear_off(r: &super::Run, w: &World) -> bool {
    matches!(r.last, Some(super::Do::Unwield { .. }))
        || (r.quest.id == "waterfall" && r.stage.is_some_and(|s| super::waterfall::gear_off(s, w)))
}

/// Is quest `id` one this Steel does at all? Death Plateau (and Troll Stronghold after it) only for death::PICKED.
pub fn for_bot(id: &str, name: &str) -> bool {
    match id { "death" | "troll" => super::death::PICKED.contains(&name), _ => true }
}

/// Drafted for quests (resting or not): the eater covers its walks to and from the combat sites too.
pub fn drafted(name: &str) -> bool { DRAFT.lock().unwrap().contains_key(name) || guest_of(name).is_some() }

/// This Steel's current quest id, if it's on one.
pub fn current(name: &str) -> Option<&'static str> {
    lock_bots().get(name).and_then(|b| b.run.as_ref()).map(|r| r.quest.id)
}

/// A way out of another quest's closed pocket (none of them is in web walking), checked before every quest step.
fn escape_plan(name: &str, w: &World, cur: Option<&'static str>) -> Option<Vec<Action>> {
    // stranded in one of Draynor Manor's closed pockets (closet, hidden room, oil room: quest/haunted.rs escape) while on
    // another quest: every trip from there fails, so out first. Ernest's own step handles them itself.
    let on_ernest = cur == Some("haunted");
    if !on_ernest { if let Some(v) = super::haunted::escape_actions(name, w) { return Some(v); } }
    // on Ernest but somewhere in the lever basement other than the ladder room / oil room (an interrupted puzzle, a
    // reload mid-way): back to the ladder room, where the puzzle starts over from the reset (haunted OIL_PUZZLE)
    if on_ernest && matches!(super::manor::room_of(w), Some(r) if r != super::manor::Room::S && r != super::manor::Room::Oil) {
        if let Some(v) = super::manor::toward(name, w, super::manor::Room::S) { return Some(v); }
    }
    // and Aubury's rune essence mine (Priest in Peril's fifty essence): web walking has no way out, since the portal
    // lands where the teleporting wizard stands (essence_mine.rs2 %exit_essence_mine_coord, per player), so no fixed
    // transport fits. A Steel there on another quest (a reload resumed Ada Steel on ball at 28/28 essence, 2026-11-22:
    // "no path from (0, 2926, 4818) … (825 tiles searched)") takes the nearest portal. Priest in Peril's own
    // Do::Essence mines, then leaves the same way.
    if cur != Some("priestperil") { if let Some(v) = mine_escape(w) { return Some(v); } }
    // the same for the Waterfall Quest's pockets (island, rock, ledge, Golrie's room, the dungeon)
    let on_waterfall = cur == Some("waterfall");
    if !on_waterfall { if let Some(v) = super::waterfall::escape_actions(w) { return Some(v); } }
    // and out of the Witch's House or its cellar (a relog or a STUCK left the Steel in there on another quest)
    let on_ball = cur == Some("ball");
    if !on_ball { if let Some(v) = super::ball::escape_actions(w) { return Some(v); } }
    // and Prince Ali's cell (its door opens from inside only; web walking can't leave it)
    let on_prince = cur == Some("prince");
    if !on_prince { if let Some(v) = super::prince::escape_actions(w) { return Some(v); } }
    // and Gertrude's Cat's lumber mill yard (its broken fence is the only way in or out)
    let on_fluffs = cur == Some("fluffs");
    if !on_fluffs { if let Some(v) = super::fluffs::escape_actions(w) { return Some(v); } }
    // and Plague City's (West Ardougne, the sewer, McGrubor's Wood: none of their ways out is in web walking)
    // and Biohazard's (the mourner HQ and its yard, Varrock's east pocket); on Biohazard, West Ardougne is where the quest
    // is, so Plague City's escape (the manhole) doesn't pull it out either
    let on_biohazard = cur == Some("biohazard");
    if !on_biohazard { if let Some(v) = super::biohazard::escape_actions(w) { return Some(v); } }
    let on_elena = cur == Some("elena");
    if !on_elena && !on_biohazard { if let Some(v) = super::elena::escape_actions(w) { return Some(v); } }
    // and Priest in Peril's temple, cell and mausoleum rooms (quest doors and gates)
    let on_pip = cur == Some("priestperil");
    if !on_pip { if let Some(v) = super::priestperil::escape_actions(w) { return Some(v); } }
    // and Hazeel Cult's hideout and sewer islands (rafts only: quest::auto::hazeel)
    let on_hazeel = cur == Some("hazeelcult");
    if !on_hazeel { if let Some(v) = super::auto::hazeel::escape_actions(w) { return Some(v); } }
    // and Jungle Potion's Rogue's Purse cave (quest::auto::jungle)
    let on_jungle = BOTS.lock().unwrap().get(name).and_then(|b| b.run.as_ref()).is_some_and(|r| r.quest.id == "junglepotion");
    if !on_jungle { if let Some(v) = super::auto::jungle::escape_actions(w) { return Some(v); } }
    // and Death Plateau's (Saba's cave, Tenzing's hut and yard, the secret way, Harold's room: quest::death::leave)
    // (the two quests share Tenzing's hut, yard and the secret way, and each walks them itself: neither escape on either)
    let law = matches!(cur, Some("death" | "troll"));
    if !law { if let Some(v) = super::death::leave(w).and_then(|d| super::escape_plan(w, d)) { return Some(v); } }
    // and Troll Stronghold's way (troll country, the stronghold, the prison: quest::troll::leave walks it home)
    if !law { if let Some(v) = super::troll::leave(w).and_then(|d| super::escape_plan(w, d)) { return Some(v); } }
    // on the Gnome course's upper platforms or inside the pipes' tube, whatever the bot is doing: the next obstacle
    if let Some(v) = super::train::pocket_actions(w) { return Some(v); }
    None
}

/// Out of the essence mine through its nearest exit portal (the RC army's way, army::nearest_portal).
fn mine_escape(w: &World) -> Option<Vec<Action>> {
    use crate::{exec::Cond, world::Region};
    if w.region() != Region::Mine { return None; }
    let p = crate::army::nearest_portal(w);
    Some(vec![Action::OpLoc { op: 1, id: p.0, x: p.1, z: p.2, until: Cond::NotRegion(Region::Mine), timeout: 40, resend: 10 }])
}

/// The last plan was an escape (rcarmy counts its "no path" toward the relog like any failure).
pub fn escaping(name: &str) -> bool { lock_bots().get(name).is_some_and(|b| b.escaping) }

/// The quest planner for a drafted Steel; None = not questing (the combat planner runs).
pub fn plan(name: &str, w: &World, rt: &HashMap<String, Route>) -> Option<Vec<Action>> {
    if !active(name) { return None; }
    // the quest it's on (one BOTS lock for the escape checks below)
    let cur = current(name);
    let esc = escape_plan(name, w, cur);
    if let Some(b) = lock_bots().get_mut(name) { b.escaping = esc.is_some(); }
    if esc.is_some() { return esc; }
    let offset = DRAFT.lock().unwrap().get(name).copied().unwrap_or(0);
    // this Steel's quest list: every green entry is a confirmed completion
    if let Some(d) = super::db() {
        let mut c = CONFIRMED.lock().unwrap();
        for id in ORDER {
            if !c.contains(id) && d.quests.get(super::qkey(id)).and_then(|q| super::qstate(w, q.com)) == Some(super::QState::Done) {
                c.insert(id);
                log(format!("{name}: QUEST {id} confirmed completable (green in a Steel's quest list): the fleet takes it"));
            }
        }
    }
    let confirmed = confirmed();
    // how many other Steels are on each quest right now (cap), then this bot's state out of BOTS: the planner below runs
    // with the map released (it held BOTS for the whole call, so one spinning planner parked every tokio worker on it,
    // the status writer's included: the 2026-11-22 freeze). A placeholder keeps its quest in the others' cap counts.
    let (on, b) = {
        let mut bots = lock_bots();
        let mut on: HashMap<&'static str, usize> = HashMap::new();
        for (n, o) in bots.iter() { if n != name { if let Some(q) = o.on_quest() { *on.entry(q).or_default() += 1; } } }
        let e = bots.entry(name.to_string()).or_default();
        let b = std::mem::take(e);
        e.planning = b.on_quest();
        (on, b)
    };
    let mut taken = Taken { name, b: Some(b) };
    plan_bot(name, taken.b.as_mut().unwrap(), w, rt, offset, &on, &confirmed)
}

/// `plan` for one bot's state (taken out of BOTS): pick a quest, plan its step, account for the result.
fn plan_bot(name: &str, b: &mut Bot, w: &World, rt: &HashMap<String, Route>, offset: usize, on: &HashMap<&'static str, usize>,
    confirmed: &HashSet<&'static str>) -> Option<Vec<Action>> {
    // quests only a few picked Steels do (the law talisman's two, death::PICKED): done as far as the rest are concerned,
    // so they finish the rotation and go back to farming instead of resting or idle-training
    for q in ORDER { if !for_bot(q, name) { b.done.insert(q); } }
    // control "quest_hold": drop a held quest's run (no progress lost: the game state stays, the quest resumes when unheld)
    if let Some(id) = b.run.as_ref().map(|r| r.quest.id).filter(|id| held(id)) {
        log(format!("{name}: QUEST hold: {name} leaves {id}"));
        b.run = None;
        b.stage = None;
        b.fails = 0;
    }
    for pass in 0..MAX_PASSES {
        if b.run.is_none() {
            // a quest just ended (done or STUCK) inside a pocket only its own steps leave: out first, before the next
            // quest's first trip. `plan` checked the escapes with that quest still current, so its own pocket was
            // skipped: Pip and Rex Steel finished Priest in Peril at Drezel downstairs and the next trip failed "no path
            // from (0, 3439, 9896) … (41 tiles searched)" (2026-11-22)
            if pass > 0 {
                if let Some(v) = escape_plan(name, w, None) { b.escaping = true; return Some(v); }
            }
            let only = guest_of(name);
            // `on` is a snapshot from before this (slow) plan: several Steels planning at once (every Steel after a reload)
            // all saw ball empty and all started it (cap 1: Mae, Ada, Cy, Eli, 2026-11-22). The pick is claimed under the
            // BOTS lock (`reserve`); a refusal marks the quest full in this local copy and re-picks.
            let mut live = on.clone();
            let picked = loop {
                let p = pick(b, offset, &live, Instant::now(), confirmed, |q| !held(q) && only.is_none_or(|g| g == q) && super::eligible(q, w) && super::missing(q, w).is_none());
                match p {
                    Pick::Quest(id) if !reserve(name, id, confirmed) => { live.insert(id, usize::MAX / 2); }
                    p => break p,
                }
            };
            let id = match picked {
                Pick::Quest(id) => id,
                Pick::Finished => {
                    // every ORDER quest done: still train toward the quests outside it (quest::train::TRAIN_FOR)
                    if let Some(v) = train_step(name, b, w, rt, offset) { return Some(v); }
                    b.finished = true;
                    log(format!("{name}: QUEST all done ({} quests completed), back to combat", ORDER.len()));
                    return None;
                }
                Pick::Rest => {
                    // a quest only waiting on a skill: train it (every think re-picks first, so a quest that opens wins)
                    if let Some(v) = train_step(name, b, w, rt, offset) { return Some(v); }
                    b.rest_until = Some(Instant::now() + REST);
                    log(format!("{name}: QUEST resting {} min, combat meanwhile ({} completed, {} stuck for retry, the rest full)",
                        REST.as_secs() / 60, b.done.len(), b.stuck.len()));
                    return None;
                }
            };
            b.rest_until = None;
            b.train = None;
            let Some(q) = super::quest(id) else { b.done.insert(id); continue; };
            b.run = Some(Run::new(q));
            b.fails = 0;
            b.stage = None;
            b.path_food = 0;
        }
        let run = b.run.as_mut().unwrap();
        let id = run.quest.id;
        // stranded on Karamja without the fare: earn it (web walking then plans the boat home itself)
        if on_karamja(w) && w.inv.count(crate::ids::COINS) < crate::recovery::FARE {
            // a full pack can't take the bananas (Lux Steel, 28/28 of Jungle Potion herbs, 20 min idle, 2026-11-22): drop first
            if let Some(v) = karamja_fare_actions(w, rt).filter(|v| matches!(v.first(), Some(Action::Drop { .. }))) { return Some(v); }
            let d = earn_karamja_fare(w);
            if !b.seen.starts_with("earning the Karamja fare") { log(format!("{name}: QUEST {id} on Karamja with {} coins: earning the fare at Luthas", w.inv.count(crate::ids::COINS))); }
            b.seen = format!("earning the Karamja fare: {d:?} at {:?}", w.pos());
            match super::act(run, w, rt, "the Karamja fare", d) {
                Plan::Act(v) => return Some(v),
                Plan::Stuck(why) => { give_up(name, b, id, &format!("stranded on Karamja: {why}")); continue; }
                _ => return Some(vec![]),
            }
        }
        // collecting coins at the treasury: only stand there, modal-free. The quest planner re-read the journal every think
        // (button → questjournal 8134 open), and an open main interface blocks the Treasurer's trade: eight Steels sat at
        // the spot with "desk coin_out: <name> timed out (12 s); back in line" over and over (2026-11-18)
        if coin_ask(name).is_some() {
            if let Some(mut v) = coin_trip(name, w) {
                // only the quest journal: a trade window is a main interface too, and closing it ended the Treasurer's trade
                if v.is_empty() && w.main_if == Some(QUEST_JOURNAL_IF) && !crate::army::in_trade(w) {
                    v.push(Action::Dialog { choices: vec![], until: crate::exec::Cond::Lacks(u16::MAX), timeout: 5 });
                }
                return Some(v);
            }
        }
        // quest supplies (crate::questsupply): what the spec declares (quest::needs) comes from a producer's desk by trade;
        // the spec gathers it itself only once that falls back (user, 2026-11-26: "why is ivo steel cooking?")
        {
            let mut lines = vec![];
            // (and the stage's food ration from the food desks, courier.rs food: user, 2026-11-26, "he should be getting
            // better food than bananas (and not obtaining it himself)"; the own bank only once that falls back)
            let mut needs = super::needs(id, w);
            if !run.food_waived {
                let k = super::food_short(id, run.stage, if b.path_food == 1 { PATH_FOOD } else { 0 }, w);
                if k > 0 { needs.push((crate::questsupply::FOOD, k)); }
            }
            let t = crate::questsupply::trip(name, id, &needs, w, &mut lines);
            for l in lines { log(l); }
            match t {
                Some(crate::questsupply::Trip::Room(n)) => {
                    b.seen = format!("room for {n} quest supplies at {:?}", w.pos());
                    // (never on to the spec's step from here: that is the fallback's fishing; the supply wait still runs out)
                    return Some(match super::act(run, w, rt, "room for the quest supplies", super::Do::MakeRoom { slots: n, also: super::spare(id) }) { Plan::Act(v) => v, _ => vec![] });
                }
                Some(crate::questsupply::Trip::Go(v)) => { b.seen = format!("quest supplies at a producer's desk: {:?}", w.pos()); return Some(v); }
                None => {}
            }
        }
        // food for a trip the risk budget refused (path_food 1): then the trip again
        if b.path_food == 1 {
            let n = super::survive::Need { food: PATH_FOOD, safe: (0, 0, 0), pocket: |_| false };
            match super::survive::supply(w, &n) {
                Some(d) => match super::act(run, w, rt, "food for the trip", d) {
                    Plan::Act(v) => return Some(v),
                    _ => { b.path_food = 2; }
                },
                None => { b.path_food = 2; }
            }
        }
        // a trip failed "no path" and we're short of a fare: coins first (bank, else the treasury), then the trip again
        if b.no_path {
            let have = w.inv.count(crate::ids::COINS);
            if have >= FARE_COINS {
                b.no_path = false;
                // the fare just fetched: retry. Cy Steel (2026-11-18) fetched 300 from the treasury and gave up at once,
                // "trips with no path though we carry the fare": the fare-caused failure counted as ordinary here
                let sturdy = w.base_level(3) >= crate::webwalk::graph::FRAGILE_HP;
                if std::mem::take(&mut b.fare_fetched) {
                    // the fare just fetched: the retry, not a failure
                } else if b.path_food == 0 && sturdy && super::survive::food_count(w) < PATH_FOOD {
                    // not the fare: maybe the risk budget (food raises it). Food first, then the trip again
                    log(format!("{name}: QUEST {id} no path with the fare in hand: {PATH_FOOD} food first (raises the risk budget), then again"));
                    b.path_food = 1;
                    continue;
                } else {
                    b.fails += 1; // an ordinary failure
                }
                if b.fails >= MAX_FAILS {
                    give_up(name, b, id, no_path_why(b.path_food, super::survive::food_count(w)));
                    continue;
                }
            } else if w.bank_seen && w.bank.count(crate::ids::COINS) >= FARE_COINS - have {
                log(format!("{name}: QUEST {id} no path with {have} coins: fare money from the bank"));
                b.no_path = false;
                b.fare_fetched = true;
                match super::act(run, w, rt, "fare money", super::Do::Withdraw { obj: crate::ids::COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }) {
                    Plan::Act(v) => return Some(v),
                    _ => {}
                }
            } else {
                if let Some(why) = refused(name) { give_up(name, b, id, &format!("no path with {have} coins and none from the treasury ({why})")); continue; }
                if coin_ask(name).is_none() { log(format!("{name}: QUEST {id} no path with {have} coins: fare money from the treasury")); }
                b.fare_fetched = true;
                match coin_trip(name, w) {
                    Some(v) => { if coin_ask(name).is_some() && w.inv.count(crate::ids::COINS) >= FARE_COINS { b.no_path = false; } return Some(v); }
                    None => { b.no_path = false; }
                }
            }
        }
        let p = super::plan(run, w, rt);
        for n in std::mem::take(&mut run.notes) { log(format!("{name}: QUEST {id} {n}")); }
        // every food withdraw from its own bank is logged with the desks' state (the fallback, the low-hp gate): "no Steel
        // withdraws food while a desk has stock" is then a grep
        if let (Some(super::Do::WithdrawN { obj, n, .. }), Plan::Act(_)) = (&run.last, &p) {
            if super::survive::FOOD.iter().any(|(o, _)| o == obj) { crate::questsupply::log_bank_food(name, &format!("QUEST {id}"), run.gated, *obj, *n, &mut |l| log(l)); }
        }
        b.seen = observe(b.run.as_ref().unwrap(), w);
        let run = b.run.as_ref().unwrap();
        match p {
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
                // a one-shot step (a withdraw, a wear, an unwield, a buy, making room) planned over and over: a loop that
                // changes the inventory each time, so neither the failure count nor the livelock check sees it. Tam and
                // Lux Steel cycled a food withdraw for 2 h, Ora an unwield (2026-11-19)
                if let Some(last) = run.last.clone().filter(one_shot) {
                    match &mut b.repeat {
                        Some((d, n)) if *d == last => *n += 1,
                        r => *r = Some((last, 1)),
                    }
                    if let Some((d, n)) = b.repeat.as_ref().filter(|(_, n)| *n > MAX_REPEAT) {
                        let why = format!("loop: {d:?} planned {n} times in a row");
                        b.repeat = None;
                        give_up(name, b, id, &why);
                        continue;
                    }
                } else { b.repeat = None; }
                if b.stage.is_some_and(|(_, t)| t.elapsed() > max_stage(id)) {
                    give_up(name, b, id, &format!("stage {:?} for {} min", st, max_stage(id).as_secs() / 60));
                    continue;
                }
                // every quest bank trip in the log: Mae Steel looped a food WithdrawN 13× with a full pack and nothing
                // showed what each trip did (2026-11-19)
                for a in &v {
                    if let Action::BankOps { ops, .. } = a {
                        log(format!("{name}: QUEST {id} bank: {ops:?} (inv {}/28, food {})", w.inv.used(), super::survive::food_count(w)));
                    }
                }
                return Some(v);
            }
            Plan::Wait => return Some(vec![]),
            Plan::NeedCoins => {
                if let Some(why) = refused(name) { give_up(name, b, id, &format!("no coins in the bank and none from the treasury ({why})")); continue; }
                // the whole count the step is short of (Harold's dice: up to 1100), never under the default
                let want = super::NEED_COINS.with(|c| c.replace(0)).max(QUEST_COINS);
                if coin_ask(name).is_none() { log(format!("{name}: QUEST {id} out of coins: to the treasury for {want}")); COIN_ASK.lock().unwrap().insert(name.to_string(), want); }
                match coin_trip(name, w) {
                    Some(v) => return Some(v),
                    None => { give_up(name, b, id, "no coins in the bank and no treasury spot"); continue; }
                }
            }
            Plan::Done => {
                // done means the quest list went green (or the game just said so: the colour follows within a tick or
                // two). A spec's step saying Done while the quest is still yellow is a bug, not a completion: Waterfall's
                // "lost the amulet, no pebble" returned Done and Ula Steel logged COMPLETE over and over (2026-11-19)
                let green = super::db().and_then(|d| d.quests.get(super::qkey(id))).and_then(|q| super::qstate(w, q.com)) == Some(super::QState::Done);
                let said = w.recent.iter().rev().take(20).any(|(_, m)| m.to_ascii_lowercase().contains("quest complete"));
                if !green && !said {
                    give_up(name, b, id, &format!("the spec reported done but the quest list isn't green (stage {:?})", b.run.as_ref().and_then(|r| r.stage)));
                    continue;
                }
                if b.stage.is_some() { log(format!("{name}: QUEST {id} COMPLETE")); }
                b.done.insert(order_id(id));
                b.stuck.remove(order_id(id));
                b.run = None;
                // leftovers only the finished quest used (Jungle Potion's herbs filled a pack to 28/28)
                if id == "junglepotion" && super::auto::jungle::HERB_OBJS.iter().any(|o| w.has(*o)) {
                    let mut keep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !super::auto::jungle::HERB_OBJS.contains(o)).collect();
                    keep.sort(); keep.dedup();
                    return Some(vec![Action::Drop { keep }]);
                }
            }
            Plan::Stuck(why) => { give_up(name, b, id, &why); }
        }
    }
    // every pass ended a quest and the next pick changed nothing: a bug (a key mismatch like 2026-11-22's), never a spin
    b.run = None;
    b.rest_until = Some(Instant::now() + REST);
    log(format!("{name}: QUEST planner made {MAX_PASSES} passes without a step (last seen: {}): resting {} min, combat meanwhile",
        b.seen, REST.as_secs() / 60));
    None
}

/// Give up a quest for this bot: report why and the last observed state (army events + `.tui/quest-stuck.jsonl`), then
/// the next think picks the next quest in its order.
/// The STUCK reason for a trip that kept failing "no path" with the fare in hand. "and food" only when the food is in
/// the pack: path_food 2 means the food fetch was tried, not that it worked (Ada Steel's "fare and food" at food 0 in
/// the essence mine, where the bank trip for the food failed too, 2026-11-22).
fn no_path_why(path_food: u8, food: u32) -> &'static str {
    if food >= PATH_FOOD {
        "trips with no path though we carry the fare and food (not coins, not the risk budget: a no-go box, a missing transport, or reach)"
    } else if path_food == 2 {
        "trips with no path though we carry the fare (not coins); the food for the risk budget couldn't be fetched either (no food in the bank, or no path to it: a pocket the graph can't leave?)"
    } else {
        "trips with no path though we carry the fare (not coins)"
    }
}

fn give_up(name: &str, b: &mut Bot, id: &'static str, why: &str) {
    log(format!("{name}: QUEST {id} STUCK, next quest. Why: {why}. Last seen: {}", b.seen));
    let line = serde_json::json!({ "t": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        "bot": name, "quest": id, "why": why, "seen": b.seen });
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(".tui/quest-stuck.jsonl") { let _ = writeln!(f, "{line}"); }
    b.stuck.insert(order_id(id), Instant::now());
    b.run = None;
    b.stage = None;
    b.fails = 0;
}

/// The session's executor failed an action of a questing Steel.
pub fn failed(name: &str, why: &str) {
    let mut bots = lock_bots();
    let Some(b) = bots.get_mut(name) else { return };
    super::note_failure(why);
    // (an empty shop isn't the training's fault: train() moves on to the next skill while the shop restocks)
    if b.run.is_none() && b.train.is_some() { if !why.ends_with("out of stock") { b.train_fails += 1; } return; }
    let Some(id) = b.run.as_ref().map(|r| r.quest.id) else { return };
    // one failed trip re-fails "no path" every re-plan until the fare check runs: count it once (Cy Steel's 4 repeats
    // plus the check's own count made MAX_FAILS, 2026-11-18)
    if why.contains("no path") && !b.escaping { b.no_path = true; return; }
    b.fails += 1;
    if b.fails >= MAX_FAILS { give_up(name, b, id, &format!("{MAX_FAILS} failed actions in a row, last: {why}")); }
}

/// A livelock (rcarmy's ladder: actions finishing with no change for 5 min, then 10) while questing counts as
/// LIVELOCK_FAILS failed actions on the current quest, so a loop ends in a STUCK report and the next quest. Before, the
/// ladder only dropped the plan or relogged: Ada, Bo, Ned, Ora Steel looped in Sedridor's basement ~10 times each over
/// an hour with nothing in quest-stuck.jsonl (2026-11-18). Training's failure count takes it the same way.
pub const LIVELOCK_FAILS: u32 = 3;
pub fn livelock(name: &str, why: &str) {
    let mut bots = lock_bots();
    let Some(b) = bots.get_mut(name) else { return };
    if b.run.is_none() && b.train.is_some() { b.train_fails += LIVELOCK_FAILS; return; }
    let Some(id) = b.run.as_ref().map(|r| r.quest.id) else { return };
    b.fails += LIVELOCK_FAILS;
    if b.fails >= MAX_FAILS { give_up(name, b, id, &format!("livelock: {why}")); }
}

/// the items this Steel's current quest needs (never dropped as junk, never banked)
pub fn keeps(name: &str) -> &'static [u16] {
    lock_bots().get(name).and_then(|b| b.run.as_ref()).map(|r| super::keep_items(r.quest.id)).unwrap_or(&[])
}

/// The survival need (quest::survive) of the stage this Steel is on, if it tanks monsters.
pub fn survival(name: &str) -> Option<super::survive::Need> {
    let bots = lock_bots();
    let r = bots.get(name)?.run.as_ref()?;
    super::survive::need(r.quest.id, r.stage?)
}

static EATERS: LazyLock<Mutex<HashMap<String, super::survive::Eater>>> = LazyLock::new(Default::default);

/// name → the running trip (goal key) that started inside a quest box holding its goal, and that box
static POCKET_TRIPS: LazyLock<Mutex<HashMap<String, (String, &'static super::boxes::Area)>>> = LazyLock::new(Default::default);

/// A trip planned inside a quest pocket (quest::boxes) to a goal in that pocket is moot once the bot is out of it: the
/// Witch's catch (witch.rs2 p_teleport 0_45_54_49_0, by the boy) took Eli and Zed Steel out of the garden mid-trip to the
/// back door, the walk leg re-clicked 2901,3465 from outside (the server walked them round to 2899,3465, the nearest
/// tile), then the re-plan failed "no path from (0, 2899, 3465) to 0,2901,3465~0" (2026-11-22). Drop the plan (not a
/// failure): the next plan starts from where the bot is. True when it dropped.
pub fn pocket_trip_tick(name: &str, w: &World, exec: &mut crate::exec::Exec) -> bool {
    let mut trips = POCKET_TRIPS.lock().unwrap();
    let (Some(Action::Travel(g)), Some((x, z, l))) = (&exec.current, w.pos()) else { trips.remove(name); return false };
    let key = g.key();
    match trips.get(name) {
        Some((k, a)) if *k == key => {
            if a.has(x, z, l) { return false; }
            let a = a.name;
            trips.remove(name);
            drop(trips);
            log(format!("{name}: QUEST left {a} mid-trip to {key} (at {x},{z},{l}): dropping the plan"));
            exec.set(vec![]);
            true
        }
        _ => {
            let (gl, gx, gz) = g.center();
            match super::boxes::ALL.iter().flat_map(|m| m.iter()).find(|a| a.has(gx, gz, gl) && a.has(x, z, l)) {
                Some(a) => { trips.insert(name.to_string(), (key, *a)); }
                None => { trips.remove(name); }
            }
            false
        }
    }
}

/// Every frame for a questing Steel: tick-eat on a stage that tanks monsters. Out of food under attack → the current
/// action is dropped and the bot travels to safety (survive::refuge); not a failed action: the gate heals it first.
/// True when it sent an eat or a cure (their p_delay drops the prayer buttons read in the next tick: duel::DuelCtl g_busy_frame).
pub fn survival_tick(name: &str, w: &World, out: &mut crate::net::Out, exec: &mut crate::exec::Exec) -> bool {
    // any questing Steel carrying food tick-eats, not only on a stage that tanks: web walking's sturdy budget counts the
    // food we carry as heal (Caps::risk_budget), so a trip it let through only because of that food has to eat it. The
    // Knight's Sword pie-dish trip over White Wolf Mountain (exposed 411 > 330 without food) killed Steels 34 times with
    // the food uneaten in the pack (2026-11-19)
    if pocket_trip_tick(name, w, exec) { return false; }
    let n = survival(name);
    // (not while attacked: with no food the eater's flee rules are all that's left. Bo Steel, food 0, stood by Trufitus
    // at 2801,3094 in a livelock with the aggressive jungle spiders (npc 62) wandering in from 2796-2799,3104-3116 and
    // DIED there, never fleeing, 2026-11-22)
    if n.is_none() && super::survive::food_count(w) == 0 && super::survive::poison_cure(w).is_none() && !super::survive::under_attack(w) { return false; }
    // also with no quest run: a recovery walk back from a random event's teleport (Ora Steel, Ardougne Monastery →
    // "walk rec_35" over White Wolf Mountain) or the gap between quests is just as deadly (DIED at 2863,3446, 2026-11-19)
    // poisoned within reach of death: an antipoison, the strange fruit or food, any quest (Ned Steel died of poison in
    // fishingcompo, where only junglepotion's override drank, 2026-11-22). Poison takes hp to 0 (survive::poison_peril)
    let mut eaters = EATERS.lock().unwrap();
    let eater = eaters.entry(name.to_string()).or_default();
    if eater.cure(w, out) {
        drop(eaters);
        log(format!("{name}: QUEST SURVIVAL poisoned at hp {} with ~{} poison due: cure/eat", w.level(3), w.poison_left()));
        return true;
    }
    let r = eater.tick(w, out);
    drop(eaters);
    if let super::survive::Tick::Flee(why) = &r {
        log(format!("{name}: QUEST SURVIVAL flee: {why}"));
        // the stage's safe spot when near, else the nearest bank (survive::refuge). Not a failed action: the next plan
        // eats, banks for food or rests (survive::gate) and the fight resumes; the stage timer still bounds a loop
        let (l, x, z) = super::survive::refuge(w, n.map(|n| n.safe));
        exec.set(vec![Action::Travel(crate::webwalk::render::Goal::near(l, x, z, 3))]);
    }
    matches!(r, super::survive::Tick::Ate)
}

/// what a questing Steel is on, for the status line
pub fn label(name: &str) -> Option<String> {
    let bots = lock_bots();
    let b = bots.get(name)?;
    let r = b.run.as_ref()?;
    Some(format!("quest {} stage {}", r.quest.id, r.stage.map(|s| s.to_string()).unwrap_or_else(|| "?".into())))
}

#[cfg(test)]
mod tests {
    /// Death Plateau and Troll Stronghold share Tenzing's hut, yard and the secret way: on either quest neither one's escape
    /// pulls the Steel out (each walks them itself); on any other quest one does
    #[test]
    fn law_quests_keep_their_shared_pockets() {
        for (x, z) in [(2821, 3556), (2818, 3560), (2817, 3570), (2850, 3620)] {
            let mut w = crate::world::World::default();
            w.inv.slots = vec![None; 28];
            w.me.pos = Some((x, z, 0));
            assert!(super::escape_plan("Ned Steel", &w, Some("death")).is_none(), "death at {x},{z}");
            assert!(super::escape_plan("Ned Steel", &w, Some("troll")).is_none(), "troll at {x},{z}");
            assert!(super::escape_plan("Ned Steel", &w, Some("cook")).is_some(), "cook at {x},{z}");
        }
    }

    /// ball's shapeshifter fight (4 forms, flee to eat, bank trips) outlasts 45 min: Eli Steel, stage 3, 2026-11-22
    #[test]
    fn ball_fight_gets_a_long_stage_budget() {
        assert_eq!(super::max_stage("ball"), std::time::Duration::from_secs(120 * 60));
    }


    #[test]
    fn steels_start_on_different_training_targets() {
        let t = super::super::train::TRAIN_FOR;
        let firsts: std::collections::HashSet<&str> = (0..t.len()).map(|s| *super::train_for(s)[0]).collect();
        assert_eq!(firsts.len(), t.len(), "each offset leads with another target");
        for s in 0..2 * t.len() {
            let v = super::train_for(s);
            assert_eq!(v.len(), t.len());
            assert!(t.iter().all(|q| v.iter().any(|x| **x == *q)), "every target still follows");
        }
    }

    #[test]
    fn a_log_cut_while_training_restarts_the_failure_count() {
        let mut b = super::Bot::default();
        let mut w = World::default();
        w.stats.insert(super::super::train::STAT_WOODCUTTING, (0, 1));
        super::train_progress(&mut b, &w);
        b.train_fails = 5;
        super::train_progress(&mut b, &w);
        assert_eq!(b.train_fails, 5, "no xp, no progress");
        w.stats.insert(super::super::train::STAT_WOODCUTTING, (250, 1));
        super::train_progress(&mut b, &w);
        assert_eq!(b.train_fails, 0, "a log (25 xp) is progress");
    }

    #[test]
    fn a_training_chop_timeout_counts_one_in_five() {
        let name = "Test Chop Steel";
        let mut b = super::Bot::default();
        b.train = Some((super::Run::new(&super::super::QUESTS[0]), "training Woodcutting".into()));
        super::lock_bots().insert(name.into(), b);
        let w = World::default();
        let v = super::super::train::chop_actions(name, &w, &mut Default::default());
        let (id, x, z) = super::super::train::trees()[0];
        let op = crate::exec::Action::OpLoc { op: 1, id, x, z, until: crate::exec::Cond::InvFull, timeout: 30, resend: 5 };
        let f = crate::exec::Fail::new(format!("op1 loc {id} at {x},{z}: timed out"), Some(op));
        let quiet: Vec<bool> = (0..super::CHOP_QUIET).map(|_| super::chop_quiet(name, &f)).collect();
        assert_eq!(quiet, vec![true, true, true, true, false], "{v:?}");
        // on a quest (not training) every timeout counts
        super::lock_bots().get_mut(name).unwrap().run = Some(super::Run::new(&super::super::QUESTS[0]));
        assert!(!super::chop_quiet(name, &f));
        super::lock_bots().remove(name);
    }

    #[test]
    fn a_pocket_trip_is_dropped_once_the_bot_is_out_of_the_pocket() {
        let name = "Test Pocket Steel";
        let mut exec = crate::exec::Exec::new(Default::default(), Default::default());
        let mut w = World::default();
        let back_door = || Action::Travel(crate::webwalk::render::Goal::near(0, 2901, 3465, 0));
        exec.set(vec![back_door()]);
        exec.current = exec.queue.pop_front();
        w.me.pos = Some((2920, 3463, 0)); // the garden corridor, walking to the back door
        assert!(!super::pocket_trip_tick(name, &w, &mut exec));
        w.me.pos = Some((2915, 3463, 0));
        assert!(!super::pocket_trip_tick(name, &w, &mut exec) && exec.busy(), "still in the garden: the trip runs");
        w.me.pos = Some((2929, 3456, 0)); // caught: the witch's teleport, outside
        assert!(super::pocket_trip_tick(name, &w, &mut exec) && !exec.busy(), "out of the garden: the plan is dropped");
        // a trip from outside into the property (the front door) is not a pocket trip
        exec.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, 2903, 3472, 0))]);
        exec.current = exec.queue.pop_front();
        w.me.pos = Some((2899, 3465, 0));
        assert!(!super::pocket_trip_tick(name, &w, &mut exec));
        w.me.pos = Some((2900, 3473, 0));
        assert!(!super::pocket_trip_tick(name, &w, &mut exec) && exec.busy());
    }

    #[test]
    fn a_full_pack_on_karamja_drops_the_herbs_then_earns_the_fare() {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for i in 0..18 { w.inv.slots[i] = Some((1527, 1)); }
        for i in 18..27 { w.inv.slots[i] = Some((super::super::hunt::BANANA, 1)); }
        w.inv.slots[27] = Some((crate::ids::COINS, 28));
        w.me.pos = Some((2917, 3170, 0));
        let rt = Default::default();
        let v = super::karamja_fare_actions(&w, &rt).expect("a drop, never an empty plan");
        match v.as_slice() {
            [Action::Drop { keep }] => { assert!(!keep.contains(&1527)); assert!(keep.contains(&crate::ids::COINS) && keep.contains(&super::super::hunt::BANANA)); }
            o => panic!("{o:?}"),
        }
        // the herbs gone: the chore itself
        for i in 0..18 { w.inv.slots[i] = None; }
        let v = super::karamja_fare_actions(&w, &rt);
        assert!(!matches!(v.as_deref(), Some([Action::Drop { .. }])), "{v:?}");
    }

    #[test]
    fn mudskipper_point_is_not_karamja() {
        let mut w = World::default();
        w.me.pos = Some((2987, 3176, 0)); // Tam Steel, 2026-11-22: mainland, walks to Falador with 0 coins
        assert!(!super::on_karamja(&w));
        assert!(!super::super::hunt::on_karamja(&w));
        w.me.pos = Some((2967, 3142, 0)); // Karamja's east shore by Musa Point
        assert!(super::on_karamja(&w));
        w.me.pos = Some((2909, 3157, 0)); // Vic Steel's tile (2026-11-18)
        assert!(super::on_karamja(&w));
        assert!(super::super::hunt::on_karamja(&w));
    }
    use super::*;

    #[test]
    fn coin_ask_and_refusal() {
        let n = "Test Coins Steel";
        assert_eq!(coin_ask(n), None);
        // (coin_trip needs the fleet sites, which unit tests don't load: the ask it makes is what the session reads)
        COIN_ASK.lock().unwrap().insert(n.to_string(), QUEST_COINS);
        assert_eq!(coin_ask(n), Some(QUEST_COINS));
        coins_refused(n, "Talc holds 0");
        assert_eq!(coin_ask(n), None, "a refusal ends the ask");
        assert_eq!(refused(n).as_deref(), Some("Talc holds 0"));
        coins_done(n);
    }

    fn bot(done: &[&'static str], stuck: &[&'static str]) -> Bot {
        let mut b = Bot::default();
        b.done = done.iter().copied().collect();
        b.stuck = stuck.iter().map(|q| (*q, Instant::now())).collect();
        b
    }

    /// done, stuck and the cap counts are keyed by ORDER ids; a Run's quest id maps back to exactly one
    #[test]
    fn order_ids_round_trip() {
        for o in ORDER {
            let run_id = super::super::quest(o).map(|q| q.id).unwrap_or(super::super::qkey(o));
            assert_eq!(order_id(run_id), *o, "{o}: its Run's id {run_id:?} maps back");
            assert_eq!(ORDER.iter().filter(|p| super::super::qkey(p) == super::super::qkey(o)).count(), 1, "{o}: one ORDER entry per quest");
        }
        assert_eq!(order_id("hazeelcult"), "auto:hazeelcult");
    }

    /// The 2026-11-22 freeze: Mae Steel's Hazeel Cult (ORDER "auto:hazeelcult", Run id "hazeelcult") went green, Done
    /// marked "hazeelcult" done, pick re-picked "auto:hazeelcult", Done again: an endless loop with BOTS held. Now the
    /// next quest gets its step. On a thread with a timeout, so a regression fails instead of hanging the test run.
    #[test]
    fn a_completed_auto_quest_moves_on() {
        let Some(d) = super::super::db() else { return }; // no quests.json in this checkout
        if super::super::quest("auto:hazeelcult").is_none() { return; } // no compiled quest graph
        let name = "test hazeel done Steel";
        DRAFT.lock().unwrap().insert(name.to_string(), ORDER.iter().position(|q| *q == "auto:hazeelcult").unwrap());
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((3222, 3218, 0));
        w.if_colours.insert(d.quests["hazeelcult"].com, super::super::GREEN_FOR_TESTS);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || { let r = plan(name, &w, &HashMap::new()); let _ = tx.send(r); });
        let r = rx.recv_timeout(Duration::from_secs(10)).expect("plan returned (no endless loop)");
        let bots = lock_bots();
        let b = &bots[name];
        assert!(b.done.contains("auto:hazeelcult"), "done under its ORDER id: {:?}", b.done);
        let next = b.run.as_ref().map(|r| r.quest.id);
        assert!(r.is_some_and(|v| !v.is_empty()) && next.is_some_and(|q| q != "hazeelcult"), "the next quest's step: {next:?}");
        assert!(b.planning.is_none(), "the bot's own state back in BOTS, not the placeholder");
    }

    /// Pip and Rex Steel finished Priest in Peril downstairs by Drezel (a pocket behind two quest gates): the same plan
    /// went straight on to the next quest's trip, "no path … (41 tiles searched)". Now the escape comes first.
    #[test]
    fn the_essence_mine_escapes_by_the_nearest_portal() {
        use crate::exec::Cond;
        use crate::world::Region;
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((2926, 4818, 0)); // Ada Steel's tile (ball, 28/28 essence, 2026-11-22)
        let v = escape_plan("test mine Steel", &w, Some("ball")).expect("the mine is a pocket the graph can't leave");
        assert!(matches!(v[..], [Action::OpLoc { op: 1, id: crate::ids::LOC_MINE_PORTAL, x: 2933, z: 4815, until: Cond::NotRegion(Region::Mine), .. }]), "{v:?}");
        // Priest in Peril's own essence step mines there, then leaves itself
        assert!(escape_plan("test mine Steel", &w, Some("priestperil")).is_none());
        // outside the mine: nothing
        w.me.pos = Some((3253, 3401, 0));
        assert!(mine_escape(&w).is_none());
    }

    #[test]
    fn the_no_path_why_says_food_only_when_carried() {
        assert!(no_path_why(2, 0).ends_with("a pocket the graph can't leave?)"), "food fetch tried, none carried: {}", no_path_why(2, 0));
        assert!(!no_path_why(2, 0).contains("fare and food"));
        assert!(no_path_why(2, PATH_FOOD).contains("fare and food"));
        assert!(no_path_why(0, 6).contains("fare and food"));
        assert_eq!(no_path_why(0, 0), "trips with no path though we carry the fare (not coins)");
    }

    #[test]
    fn a_quest_done_in_its_pocket_escapes_first() {
        let Some(d) = super::super::db() else { return }; // no quests.json in this checkout
        let name = "test pip done Steel";
        DRAFT.lock().unwrap().insert(name.to_string(), 0);
        lock_bots().entry(name.to_string()).or_default().run = Some(Run::new(super::super::quest("priestperil").unwrap()));
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((3439, 9896, 0));
        w.if_colours.insert(d.quests["priestperil"].com, super::super::GREEN_FOR_TESTS);
        let want = super::super::priestperil::escape_actions(&w).expect("Drezel's room is a pocket");
        let r = plan(name, &w, &HashMap::new());
        assert_eq!(format!("{r:?}"), format!("{:?}", Some(want)), "the gate out, not the next quest's trip");
        let bots = lock_bots();
        let b = &bots[name];
        assert!(b.done.contains("priestperil") && b.escaping, "done, and the plan is an escape: {:?}", b.done);
    }

    #[test]
    fn an_escapes_no_path_counts() {
        let name = "test escape no-path Steel";
        {
            let mut bots = lock_bots();
            let b = bots.entry(name.to_string()).or_default();
            b.run = Some(Run::new(super::super::quest("runemysteries").unwrap()));
        }
        let np = "webwalk: no path from (0, 2570, 9850) to 0,2575,9862~3";
        failed(name, np);
        { let bots = lock_bots(); let b = &bots[name]; assert!(b.no_path && b.fails == 0, "a quest trip's no path: the fare check's"); }
        lock_bots().get_mut(name).unwrap().no_path = false;
        lock_bots().get_mut(name).unwrap().escaping = true;
        assert!(escaping(name));
        for _ in 0..MAX_FAILS { failed(name, np); }
        let bots = lock_bots();
        let b = &bots[name];
        assert!(!b.no_path && b.run.is_none() && b.stuck.contains_key("runemysteries"), "an escape's no path counts: STUCK at MAX_FAILS");
    }

    #[test]
    fn two_livelocks_make_a_stuck_quest() {
        // a name no other test uses: BOTS is shared
        let name = "test livelock Steel";
        {
            let mut bots = lock_bots();
            let b = bots.entry(name.to_string()).or_default();
            b.run = Some(Run::new(super::super::quest("runemysteries").unwrap()));
        }
        livelock(name, "20 actions in 300 s with no change (exec dialogue)");
        assert!(lock_bots()[name].run.is_some(), "one livelock: keep trying");
        livelock(name, "no progress for 600 s (exec dialogue)");
        let bots = lock_bots();
        let b = &bots[name];
        assert!(b.run.is_none() && b.stuck.contains_key("runemysteries"), "the second: STUCK, next quest");
        assert_eq!(MAX_FAILS, 2 * LIVELOCK_FAILS);
    }

    #[test]
    fn stuck_quests_are_retried_not_retired() {
        let now = Instant::now();
        let all: HashSet<&'static str> = ORDER.iter().copied().collect();
        let none = HashMap::new();
        // everything but imp completed, imp just given up: rest (fight), not "all done"
        let rest: Vec<&'static str> = ORDER.iter().copied().filter(|q| *q != "imp").collect();
        assert_eq!(pick(&bot(&rest, &["imp"]), 0, &none, now, &all, |_| true), Pick::Rest);
        // after RETRY the stuck quest is open again
        assert_eq!(pick(&bot(&rest, &["imp"]), 0, &none, now + RETRY + Duration::from_secs(1), &all, |_| true), Pick::Quest("imp"));
        // all completed: finished
        assert_eq!(pick(&bot(ORDER, &[]), 0, &none, now, &all, |_| true), Pick::Finished);
    }

    #[test]
    fn full_cap_rests_instead_of_freezing() {
        let now = Instant::now();
        let all: HashSet<&'static str> = ORDER.iter().copied().collect();
        let rest: Vec<&'static str> = ORDER.iter().copied().filter(|q| *q != "imp").collect();
        let mut on = HashMap::new();
        on.insert("imp", 2usize);
        // only imp left and its two slots taken: Rest (combat runs, recovery works), not an empty plan forever
        assert_eq!(pick(&bot(&rest, &[]), 0, &on, now, &all, |_| true), Pick::Rest);
        on.insert("imp", 1);
        assert_eq!(pick(&bot(&rest, &[]), 0, &on, now, &all, |_| true), Pick::Quest("imp"));
    }

    #[test]
    fn confirmed_quests_first_unconfirmed_only_scouts() {
        let now = Instant::now();
        let mut on = HashMap::new();
        // only waterfall and squire confirmed: an offset-0 Steel skips romeojuliet (unconfirmed, scouts free) for them
        let conf: HashSet<&'static str> = ["waterfall", "squire"].into_iter().collect();
        let b = bot(&[], &[]);
        let first_conf = ORDER.iter().copied().find(|q| conf.contains(q)).unwrap();
        assert_eq!(pick(&b, 0, &on, now, &conf, |_| true), Pick::Quest(first_conf));
        // the confirmed ones done: scout the first unconfirmed quest
        let b = bot(&["waterfall", "squire"], &[]);
        assert_eq!(pick(&b, 0, &on, now, &conf, |_| true), Pick::Quest(ORDER[0]));
        // its scout slots full: the next unconfirmed one
        on.insert(ORDER[0], SCOUTS);
        assert_eq!(pick(&b, 0, &on, now, &conf, |_| true), Pick::Quest(ORDER[1]));
        // every unconfirmed quest full of scouts, nothing confirmed open: rest (combat), not freeze
        for q in ORDER { on.insert(q, SCOUTS); }
        assert_eq!(pick(&b, 0, &on, now, &conf, |_| true), Pick::Rest);
        // a confirmed quest has no scout limit
        let b = bot(&["squire"], &[]);
        assert_eq!(pick(&b, 0, &on, now, &conf, |_| true), Pick::Quest("waterfall"));
    }

    /// Four Steels all picking ball at once (each planning with an empty snapshot): only `cap` keep it.
    #[test]
    fn the_cap_holds_for_simultaneous_picks() {
        let conf: HashSet<&'static str> = ORDER.iter().copied().collect();
        for n in ["cap a Steel", "cap b Steel", "cap c Steel", "cap d Steel"] { lock_bots().remove(n); }
        let won: Vec<bool> = ["cap a Steel", "cap b Steel", "cap c Steel", "cap d Steel"].iter().map(|n| reserve(n, "ball", &conf)).collect();
        assert_eq!(won.iter().filter(|x| **x).count(), cap("ball").unwrap(), "{won:?}");
        for n in ["cap a Steel", "cap b Steel", "cap c Steel", "cap d Steel"] { lock_bots().remove(n); }
    }

    /// Lux Steel on Karamja: two banana trees equally near, the pick rotating by time, so the walk flipped between them
    /// for 21 min. The spot chosen stays while it gives.
    #[test]
    fn the_fare_chore_keeps_its_tree() {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((2917, 3169, 0));
        let mut run = Run::new(&super::super::QUESTS[0]);
        let rt = HashMap::new();
        w.frames = 0;
        super::super::act(&mut run, &w, &rt, "fare", earn_karamja_fare(&w));
        let first = run.any_at.expect("a tree chosen");
        for f in [10, 20, 30, 40] {
            w.frames = f;
            super::super::act(&mut run, &w, &rt, "fare", earn_karamja_fare(&w));
            assert_eq!(run.any_at, Some(first), "frame {f}");
        }
    }

    #[test]
    fn order_is_known_quests() {
        for id in ORDER { assert!(super::super::quest(id).is_some(), "{id} has no spec"); }
        assert!(!ORDER.contains(&"doric"));
    }

    /// quest_hold: a Steel on troll with the hold drops it (combat, not troll); without the hold it resumes troll.
    #[test]
    fn quest_hold_drops_and_resumes_a_quest() {
        let Some(q) = crate::quest::quest("troll") else { return }; // no quests.json in this checkout
        let name = "Ivo Steel";
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((3222, 3218, 0));
        let rest: Vec<&'static str> = ORDER.iter().copied().filter(|x| *x != "troll").collect();
        let mut b = Bot { run: Some(Run::new(q)), ..Default::default() };
        b.done.extend(rest.iter().copied());
        HOLD.lock().unwrap().insert("troll".to_string());
        let on = HashMap::new();
        let conf: HashSet<&'static str> = ORDER.iter().copied().collect();
        let _ = plan_bot(name, &mut b, &w, &HashMap::new(), 0, &on, &conf);
        assert!(b.run.as_ref().is_none_or(|r| r.quest.id != "troll"), "held: off troll");
        assert!(LOG.lock().unwrap().iter().any(|l| l.contains("QUEST hold: Ivo Steel leaves troll")));
        HOLD.lock().unwrap().clear();
        assert!(held("troll") == false && matches!(pick(&Bot { done: rest.iter().copied().collect(), ..Default::default() }, 0, &on, Instant::now(), &conf, |q| !held(q)), Pick::Quest("troll")));
        let mut b = Bot { run: Some(Run::new(q)), ..Default::default() };
        b.done.extend(rest.iter().copied());
        let _ = plan_bot(name, &mut b, &w, &HashMap::new(), 0, &on, &conf);
        assert_eq!(b.run.as_ref().map(|r| r.quest.id), Some("troll"), "unheld: resumes troll");
    }
}


/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, BOTS);
    crate::held!(v, DRAFT);
    crate::held!(v, LOG);
    crate::held!(v, EATERS);
    crate::held!(v, COIN_ASK);
    crate::held!(v, BAR_ASK);
    crate::held!(v, CONFIRMED);
}
