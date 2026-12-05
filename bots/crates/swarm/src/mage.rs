//! The Magic trainer (autonomy iteration 8, docs/AUTONOMY.md): serves the ninth altar's `train magic 0 -> 56 (water_orb)` order.
//!
//! - **Route** (content, skill_magic/skill_combat dbrows; xp in tenths): Magic 56 is 184,040 xp. Wind strike (1, mind + air, 5.5 xp) to 17,
//!   then wind bolt (17, chaos + 2 air, 13.5 xp) all the way: ~13,500 casts, 13.5k chaos and 27k air. Air is the house's (8.4M banked); chaos
//!   is 16.7k across the army (no producer: the chaos altar, a missing line); fire/water/earth bolts are left alone: fire is owed to the
//!   keystone (18,000 firerune), and the bolts' xp per chaos rune would only be better by spending it. A cast takes 5 ticks (`%action_delay`).
//! - **Who**: control "orders" `{train, skill: "magic", house: "ninth-altar"}`; rcarmy.rs deals one online Miner of the RC pod (the potter's
//!   pattern: saved in `.tui/mage.json`, rides `Job::Altar`).
//! - **Station**: the Falador farm's chicken pen (and the cows beside it: hit 1), the courier's own training ground (courier.rs).
//! - **Materials**: runes and food by hand-over into the bank (steward.py `mage_moves`), never carried by the pile: **the pack holds one
//!   batch** (RUNE_BATCH casts) and the rest stays banked.
//! - **Safety gates** (user rule, rune-training-safety): food first (no casting under FOOD_MIN pieces: bank, else wait there), a batch of
//!   runes only, the refuge is the bank (`survive::refuge`) and the trigger is out of food at FLEE_HP or the tick-eater's flee (`tick`).
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;

use crate::army::{self, Routes, Shared};
use crate::courier::{AIR, CHAOS, MIND};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::quest::survive;
use crate::webwalk::render::Goal;
use crate::world::{Region, World};

pub const HOUSE: &str = "ninth-altar";
pub const SKILL: &str = "magic";
pub const STAT_MAGIC: u8 = 6;
const STAT_HP: u8 = 3;
pub const SWORDFISH: u16 = 373;
/// the Falador farm: chickens (hit 0) and the cows beside the pen (hit 1, 8 hp)
const CHICKENS: (i32, i32) = (3017, 3289);
const COWS: (i32, i32) = (3033, 3306);
const NPC_CHICKEN: u16 = 41;
const NPC_COW: u16 = 81;
const PID_FACE: u16 = 32768;
/// Falador east bank: the nearest to the pen (fleet BANKS)
const BANK: (u16, i32, i32) = (2213, 3011, 3354);
/// casts in one rune batch (user: never too many runes at once)
pub const RUNE_BATCH: u32 = 100;
/// food pieces carried, and the least to cast with
pub const FOOD_CARRY: u32 = 5;
const FOOD_MIN: u32 = 3;
/// out of food at this hp or less: off to the refuge
const FLEE_HP: u8 = 4;
const SKIP_FOR: Duration = Duration::from_secs(30);
const LOOK_EVERY: Duration = Duration::from_secs(120);
static LOOKED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
pub const DWELL: Duration = crate::altar::DWELL;

/// (min level, magic-tab component, rune, runes a cast, air a cast, xp in tenths): courier.rs SPELLS' strike and bolt rows (live components)
pub struct Spell { pub lvl: u8, pub com: u16, pub rune: u16, pub n: u32, pub air: u32, pub xp10: u32 }
pub const SPELLS: [Spell; 2] = [
    Spell { lvl: 17, com: 1160, rune: CHAOS, n: 1, air: 2, xp10: 135 },   // wind bolt
    Spell { lvl: 1, com: 1152, rune: MIND, n: 1, air: 1, xp10: 55 },      // wind strike
];
/// the best spell the level allows
pub fn spell(level: u8) -> &'static Spell { SPELLS.iter().find(|s| level >= s.lvl).unwrap_or(&SPELLS[1]) }
/// casts the pack allows for a spell
pub fn casts(w: &World, s: &Spell) -> u32 { (w.inv.count(s.rune) / s.n).min(w.inv.count(AIR) / s.air) }
fn bank_casts(w: &World, s: &Spell) -> u32 { ((w.bank.count(s.rune) + w.inv.count(s.rune)) / s.n).min((w.bank.count(AIR) + w.inv.count(AIR)) / s.air) }

const SAVE_PATH: &str = ".tui/mage.json";
static TRAINERS: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(|| Mutex::new(std::fs::read_to_string(SAVE_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()));
static SEEN: Mutex<Option<(u8, Instant)>> = Mutex::new(None);

pub fn is(name: &str) -> bool { TRAINERS.lock().contains(name) }
pub fn trainers() -> BTreeSet<String> { TRAINERS.lock().clone() }
/// the trainer has seen its bank (it has worked): the deal keeps it even while a hand-over feeds it
pub fn started(name: &str) -> bool { VIEWS.lock().get(name).is_some_and(|v| v.bank_air.is_some()) || STARTED.lock().contains(name) }
/// trainers that have seen their bank, kept across a restart: a deploy empties VIEWS, and a trainer fed by a hand-over then read as
/// "never started" and was re-dealt (Finn Scoria, Magic 39, to Cinnabar at the swarm-rc deploy of 2026-12-02)
const STARTED_PATH: &str = ".tui/mage-started.json";
static STARTED: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(|| Mutex::new(std::fs::read_to_string(STARTED_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()));
fn note_started(name: &str) {
    let mut s = STARTED.lock();
    if s.insert(name.to_string()) { let _ = std::fs::write(STARTED_PATH, serde_json::to_string(&*s).unwrap_or_default()); }
}
pub fn set_trainers(t: BTreeSet<String>) -> Option<String> {
    let mut cur = TRAINERS.lock();
    if *cur == t { return None; }
    let line = format!("orders: magic trainer → {:?}", t);
    let _ = std::fs::write(SAVE_PATH, serde_json::to_string(&t).unwrap_or_default());
    *cur = t;
    Some(line)
}
/// the Magic level the house's open order wants now, or the last one inside the dwell
pub fn wanted() -> Option<u8> {
    let order = crate::fleet::train_target(HOUSE, SKILL);
    let mut seen = SEEN.lock();
    if let Some(l) = order { *seen = Some((l, Instant::now())); }
    crate::potter::wanted_with(order, seen.map(|(l, t)| (l, t.elapsed())))
}

/// why the trainer can't cast now (status `want`): None when it has what it needs
pub fn waiting_for(w: &World) -> Option<&'static str> {
    let s = spell(w.level(STAT_MAGIC));
    if !w.bank_seen { return None; }
    if bank_casts(w, s) == 0 { return Some(if w.bank.count(AIR) + w.inv.count(AIR) < s.air { "air runes" } else if s.rune == CHAOS { "chaos runes" } else { "mind runes" }); }
    if survive::food_count(w) < FOOD_MIN && w.bank.count(SWORDFISH) < FOOD_CARRY { return Some("food"); }
    None
}

/// the bank visit: everything in (runes too), then food and one batch of runes out. The pack never holds more than the batch.
pub fn bank_ops(w: &World) -> Vec<BankOp> {
    let s = spell(w.level(STAT_MAGIC));
    let mut ops = crate::fleet::deposit_junk(w);
    ops.push(BankOp::WithdrawN { obj: SWORDFISH, n: FOOD_CARRY });
    ops.push(BankOp::WithdrawN { obj: s.rune, n: RUNE_BATCH * s.n });
    ops.push(BankOp::WithdrawN { obj: AIR, n: RUNE_BATCH * s.air });
    ops
}

// the cast loop's memory: (trainer → (npc, xp) of its last cast), ((trainer, npc) → when a cast on it gained nothing)
static TRIED: LazyLock<Mutex<HashMap<String, (u16, u32)>>> = LazyLock::new(Default::default);
static SKIP: LazyLock<Mutex<HashMap<(String, u16), Instant>>> = LazyLock::new(Default::default);

/// The trainer's planner. Empty = stand.
pub fn plan(name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    // right after a login the stats haven't arrived (hp reads 1): hold
    if w.xp(STAT_HP) == 0 { return vec![Action::Wait { until: Cond::HpAtLeast(2), timeout: 10 }]; }
    let food = survive::food_count(w);
    // the escape plan: out of food and low -> the refuge, rest there until healed
    if food == 0 && w.level(STAT_HP) <= FLEE_HP {
        let (l, x, z) = survive::refuge(w, None);
        if w.dist(x, z) > 3 { return vec![Action::Travel(Goal::near(l, x, z, 3))]; }
        return vec![Action::Wait { until: Cond::HpAtLeast(FLEE_HP + 3), timeout: 400 }];
    }
    let sp = spell(w.level(STAT_MAGIC));
    let have = casts(w, sp);
    // the bank: no food, no runes, or a pile of them in the pack (a hand-over lands there): in, one batch out
    if food < FOOD_MIN || have == 0 || have > RUNE_BATCH + 20 || w.inv.count(AIR) > RUNE_BATCH * sp.air + 20 {
        if w.dist(BANK.1, BANK.2) > 3 { return crate::altar::to_bank(w, rt, (BANK.1, BANK.2)); }
        // nothing to take (the last look is fresh): wait here, and look again every LOOK_EVERY (a hand-over may have banked)
        let fresh = LOOKED.lock().get(name).is_some_and(|t| t.elapsed() < LOOK_EVERY);
        if waiting_for(w).is_some() && fresh { return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }]; }
        LOOKED.lock().insert(name.to_string(), Instant::now());
        return vec![Action::BankOps { booth: BANK, ops: bank_ops(w), timeout: 90 }];
    }
    // at the pen
    if w.dist(CHICKENS.0, CHICKENS.1) > 14 { return crate::altar::go(w, rt, CHICKENS, 5, "the chicken pen"); }
    let me = w.pos().map(|p| (p.0, p.1)).unwrap_or(CHICKENS);
    let mine = w.pid.map(|p| p.wrapping_add(PID_FACE));
    let near = |n: &&rs_proto::npc::Npc, c: (i32, i32)| (n.x - c.0).abs().max((n.z - c.1).abs()) <= 8;
    let target = |n: &&rs_proto::npc::Npc| (n.ntype == NPC_CHICKEN && near(n, CHICKENS)) || (n.ntype == NPC_COW && near(n, COWS));
    // a cast that gained no xp failed (taken, or out of sight across the fence): skip that npc a while
    if let Some((nid, xp)) = TRIED.lock().remove(name) { if w.xp(STAT_MAGIC) == xp { SKIP.lock().insert((name.to_string(), nid), Instant::now()); } }
    let skip = |n: &&rs_proto::npc::Npc| SKIP.lock().get(&(name.to_string(), n.nid)).is_some_and(|t| t.elapsed() < SKIP_FOR);
    let pick = w.npcs.list.iter().filter(target).filter(|n| !skip(n)).find(|n| Some(n.face) == mine)
        .or_else(|| w.npcs.list.iter().filter(target).filter(|n| !skip(n)).filter(|n| n.face == 0xffff || n.face < PID_FACE || Some(n.face) == mine)
            .min_by_key(|n| ((n.x - me.0).abs().max((n.z - me.1).abs()), n.nid)));
    let Some(c) = pick else { return vec![Action::WalkNear(CHICKENS.0, CHICKENS.1, 4)] };
    TRIED.lock().insert(name.to_string(), (c.nid, w.xp(STAT_MAGIC)));
    vec![Action::CastOnNpc { spell: sp.com, nid: c.nid, until: Cond::CountBelow(sp.rune, w.inv.count(sp.rune)), timeout: 15 }]
}

// ---------------------------------------------------------------- status and the role loop
#[derive(Clone, Default, Serialize)]
pub struct View { pub level: u8, pub xp: u32, pub xp_gained: u32, pub xp_h: u32, pub bank_chaos: Option<u32>, pub bank_air: Option<u32>, pub bank_mind: Option<u32>,
                  pub bank_food: Option<u32>, pub pack_casts: u32, pub food: u32, pub want: Option<String>, pub spell: &'static str }
static VIEWS: LazyLock<Mutex<BTreeMap<String, View>>> = LazyLock::new(Default::default);
static START: LazyLock<Mutex<BTreeMap<String, (u32, u64)>>> = LazyLock::new(Default::default);
static EATERS: LazyLock<Mutex<HashMap<String, survive::Eater>>> = LazyLock::new(Default::default);

/// status JSON `mages`: {account: View} for the dealt trainers
pub fn status() -> serde_json::Value {
    let v = VIEWS.lock();
    serde_json::json!(trainers().into_iter().map(|n| { let view = v.get(&n).cloned().unwrap_or_default(); (n, view) }).collect::<BTreeMap<_, _>>())
}

/// every frame: the tick-eater and the escape (out of food under attack: off to the refuge); and the view
pub fn tick(name: &str, w: &World, out: &mut crate::net::Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>) {
    if let survive::Tick::Flee(why) = EATERS.lock().entry(name.to_string()).or_default().tick(w, out) {
        sh.lock().event(format!("{name}: MAGE escape: {why}"));
        let (l, x, z) = survive::refuge(w, None);
        exec.set(vec![Action::Travel(Goal::near(l, x, z, 3))]);
    }
    let (xp, level) = (w.xp(STAT_MAGIC), w.level(STAT_MAGIC));
    let now = army::epoch();
    let (start_xp, start_at) = *START.lock().entry(name.to_string()).or_insert((xp, now));
    let gained = xp.saturating_sub(start_xp);
    let xph = if now > start_at + 120 { (gained as f64 * 3600.0 / (now - start_at) as f64) as u32 } else { 0 };
    let sp = spell(level);
    let seen = w.bank_seen;
    let mut v = VIEWS.lock();
    let e = v.entry(name.to_string()).or_default();
    let prev_level = e.level;
    let held = |o: u16| seen.then(|| w.bank.count(o) + w.inv.count(o));
    let want = waiting_for(w).map(String::from);
    if seen { note_started(name); }
    *e = View { level, xp, xp_gained: gained, xp_h: xph, bank_chaos: held(CHAOS), bank_air: held(AIR), bank_mind: held(MIND), bank_food: held(SWORDFISH),
                pack_casts: casts(w, sp), food: survive::food_count(w), want: want.clone(), spell: if sp.rune == CHAOS { "wind bolt" } else { "wind strike" } };
    if level != prev_level && prev_level != 0 {
        drop(v);
        sh.lock().event(format!("{name}: MAGE Magic {level} ({xp} xp, +{gained}, {xph} xp/h), {}{}", sp.com, want.map(|x| format!(", wants {x}")).unwrap_or_default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world(at: (i32, i32), magic_xp: u32) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.stats.insert(STAT_MAGIC, (magic_xp, crate::world::level_for_xp(magic_xp)));
        w.stats.insert(STAT_HP, (1154, 10));
        w.me.pos = Some((at.0, at.1, 0));
        w
    }
    fn put(w: &mut World, obj: u16, n: u32) { let i = w.inv.slots.iter().position(|s| s.is_none()).unwrap(); w.inv.slots[i] = Some((obj, n)); }
    fn bank(w: &mut World, items: &[(u16, u32)]) { w.bank_seen = true; w.bank.slots = items.iter().map(|i| Some(*i)).collect(); }

    #[test]
    fn strike_to_seventeen_then_the_bolt() {
        assert_eq!(spell(1).com, 1152);
        assert_eq!(spell(16).com, 1152);
        assert_eq!(spell(17).com, 1160);
        assert_eq!(spell(56).com, 1160);
        // 184,040 xp to 56 at 13.5 xp a bolt past 17 (1,358 xp)
        assert!((184_040u32 - 1_358) * 10 / SPELLS[0].xp10 > 13_000);
    }

    #[test]
    fn the_bank_visit_takes_food_and_one_batch() {
        let mut w = world((3011, 3354), 5000);
        bank(&mut w, &[(CHAOS, 9000), (AIR, 40000), (SWORDFISH, 20)]);
        put(&mut w, CHAOS, 900); put(&mut w, 1436, 5);
        let ops = bank_ops(&w);
        assert!(ops.contains(&BankOp::DepositAll(CHAOS)) && ops.contains(&BankOp::DepositAll(1436)), "all in: {ops:?}");
        assert!(ops.contains(&BankOp::WithdrawN { obj: CHAOS, n: RUNE_BATCH }));
        assert!(ops.contains(&BankOp::WithdrawN { obj: AIR, n: RUNE_BATCH * 2 }));
        assert!(ops.contains(&BankOp::WithdrawN { obj: SWORDFISH, n: FOOD_CARRY }));
        // a pile in the pack goes back to the bank rather than being cast from
        let rt = Routes::new();
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::BankOps { .. }]));
    }

    #[test]
    fn no_food_means_no_casting_and_missing_runes_wait_at_the_bank() {
        let rt = Routes::new();
        // runes in the pack, no food: the bank, not the pen
        let mut w = world(CHICKENS, 5000);
        put(&mut w, CHAOS, 50); put(&mut w, AIR, 100);
        assert!(!matches!(plan("T", &w, &rt).as_slice(), [Action::CastOnNpc { .. }]));
        // food and a batch, at the pen, no npc in view: walk to the pen
        let mut w = world(CHICKENS, 5000);
        put(&mut w, CHAOS, 50); put(&mut w, AIR, 100); put(&mut w, SWORDFISH, 5);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::WalkNear(..)]));
        // the bank holds no chaos: it says so and waits
        let mut w = world((BANK.1, BANK.2), 5000);
        bank(&mut w, &[(AIR, 9000), (SWORDFISH, 9)]);
        assert_eq!(waiting_for(&w), Some("chaos runes"));
        assert!(matches!(plan("W", &w, &rt).as_slice(), [Action::BankOps { .. }]), "a first look at the bank");
        assert!(matches!(plan("W", &w, &rt).as_slice(), [Action::Wait { .. }]), "then wait, looking again every LOOK_EVERY");
        // low hp and no food: the refuge
        let mut w = world(CHICKENS, 5000);
        w.stats.insert(STAT_HP, (1154, 3));
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::Travel(_)]));
    }
}
