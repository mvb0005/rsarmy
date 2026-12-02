//! The Ranged trainer (autonomy iteration 9a, docs/AUTONOMY.md): serves the Greenwardens' `train ranged 0 -> 50 (ranged_50)` order, the
//! magic longbow's wield requirement (`levelrequire/scripts/tier50.rs2`).
//!
//! - **Route** (content, skill_combat/scripts/player/player_ranged.rs2): a shot is 5-6 ticks and the damage dealt (capped at the npc's hp) is
//!   the xp; an arrow is destroyed one time in five (`^dropammo_chance = 5`), else it lands on the npc's tile and can be picked up. **Ammo is
//!   gated by the bow**: an arrow whose `levelrequire` is above the bow's is refused ("Your bow isn't powerful enough"). A shortbow is
//!   level 1, so only bronze and iron arrows (level 1) fire from it; steel is 5. [`AMMO`] is that list.
//! - **Who**: control "orders" `{train, skill: "ranged", house: "greenwardens"}`; rcarmy.rs deals one online east-side Woodcutter of the
//!   Greenwardens (the wood pod; never the Bowyer, a crew member or a steward), saved in `.tui/ranger.json` like the mage. It stays a
//!   Woodcutter on disk: `fleet::plan` hands its thinking to [`plan`].
//! - **Station**: Fred's chicken coop west of Lumbridge (5 chickens at 3185-3191, 3277-3279, webwalk risk 0 from the Falador east bank,
//!   nobody else's pen: farm.rs is the Lumbridge pens, the mage the Falador farm). Chickens hit 0 for a low-hp bot.
//! - **Supply**: a shortbow, iron arrows and food by hand-over into the bank (steward.py `ranger_moves`); the pack holds one batch.
//! - **Safety gates** (user rule, rune-training-safety): food first (no shooting under FOOD_MIN pieces), one batch of arrows, the refuge is
//!   the bank (`survive::refuge`), the trigger out of food at FLEE_HP or the tick-eater's flee, no shooting without a bank look, and it
//!   waits at the bank when the bank lacks a bow, arrows or food.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;

use crate::army::{self, Routes, Shared};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::quest::survive;
use crate::webwalk::render::Goal;
use crate::world::{Region, World};

pub const HOUSE: &str = "greenwardens";
pub const SKILL: &str = "ranged";
pub const STAT_RANGED: u8 = 4;
const STAT_HP: u8 = 3;
pub const SHORTBOW: u16 = 841;
pub const IRON_ARROW: u16 = 884;
pub const BRONZE_ARROW: u16 = 882;
/// the arrows a level-1 bow fires, best first (steel, 886, needs a bow of level 5: refused by `player_ranged_check_ammo`)
pub const AMMO: [u16; 2] = [IRON_ARROW, BRONZE_ARROW];
pub const SWORDFISH: u16 = 373;
/// Fred's chicken coop (chickens 3185-3191, 3277-3279; the gate is the door at 3189,3279)
pub const PEN: (i32, i32) = (3188, 3278);
const NPC_CHICKEN: u16 = 41;
/// Falador east bank (fleet BANKS): webwalk risk 0 to the pen for a 10-hp bot, ~85 s
const BANK: (u16, i32, i32) = (2213, 3011, 3354);
/// arrows in one batch (user: never too many at once), the least to shoot with, and food pieces carried / the least to shoot with
pub const ARROW_BATCH: u32 = 200;
pub const AMMO_MIN: u32 = 30;
pub const FOOD_CARRY: u32 = 5;
const FOOD_MIN: u32 = 3;
/// out of food at this hp or less: off to the refuge
const FLEE_HP: u8 = 4;
const SKIP_FOR: Duration = Duration::from_secs(30);
const TAKE_AGAIN: Duration = Duration::from_secs(25);
const LOOK_EVERY: Duration = Duration::from_secs(120);
/// the pen's radius for targets and for the arrows worth walking to
const PEN_R: i32 = 9;
static LOOKED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
pub const DWELL: Duration = crate::altar::DWELL;

const SAVE_PATH: &str = ".tui/ranger.json";
static TRAINERS: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(|| Mutex::new(std::fs::read_to_string(SAVE_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()));
static SEEN: Mutex<Option<(u8, Instant)>> = Mutex::new(None);

pub fn is(name: &str) -> bool { TRAINERS.lock().contains(name) }
pub fn trainers() -> BTreeSet<String> { TRAINERS.lock().clone() }
/// the trainer has seen its bank (it has worked): the deal keeps it even while a hand-over feeds it
pub fn started(name: &str) -> bool { VIEWS.lock().get(name).is_some_and(|v| v.bank_arrows.is_some()) }
pub fn set_trainers(t: BTreeSet<String>) -> Option<String> {
    let mut cur = TRAINERS.lock();
    if *cur == t { return None; }
    let line = format!("orders: ranged trainer → {:?}", t);
    let _ = std::fs::write(SAVE_PATH, serde_json::to_string(&t).unwrap_or_default());
    *cur = t;
    Some(line)
}
/// the Ranged level the house's open order wants now, or the last one inside the dwell
pub fn wanted() -> Option<u8> {
    let order = crate::fleet::train_target(HOUSE, SKILL);
    let mut seen = SEEN.lock();
    if let Some(l) = order { *seen = Some((l, Instant::now())); }
    crate::potter::wanted_with(order, seen.map(|(l, t)| (l, t.elapsed())))
}

/// the arrows in the quiver and the pack
fn quiver(w: &World) -> u32 { AMMO.iter().map(|a| w.worn.count(*a)).sum() }
fn packed(w: &World) -> u32 { AMMO.iter().map(|a| w.inv.count(*a)).sum() }
pub fn ammo(w: &World) -> u32 { quiver(w) + packed(w) }
fn bow_have(w: &World) -> bool { w.worn.count(SHORTBOW) > 0 || w.inv.count(SHORTBOW) > 0 }
/// the arrows the bank (and the pack) hold of the type the trainer shoots: the one in the quiver, else the best banked
fn arrow_type(w: &World) -> u16 {
    AMMO.iter().copied().find(|a| w.worn.count(*a) > 0).or_else(|| AMMO.iter().copied().find(|a| w.inv.count(*a) + w.bank.count(*a) >= AMMO_MIN)).unwrap_or(IRON_ARROW)
}
fn bank_arrows(w: &World) -> u32 { AMMO.iter().map(|a| w.bank.count(*a)).sum::<u32>() + ammo(w) }

/// why the trainer can't shoot now (status `want`): None when it has what it needs
pub fn waiting_for(w: &World) -> Option<&'static str> {
    if !w.bank_seen { return None; }
    if !bow_have(w) && w.bank.count(SHORTBOW) == 0 { return Some("a shortbow"); }
    if bank_arrows(w) < AMMO_MIN { return Some("arrows"); }
    if survive::food_count(w) < FOOD_MIN && w.bank.count(SWORDFISH) < FOOD_CARRY { return Some("food"); }
    None
}

/// the bank visit: junk in (the pack's arrows too: they are wielded into the quiver on the way out), food, a bow if none, one batch of arrows out
pub fn bank_ops(w: &World) -> Vec<BankOp> {
    let mut ops = crate::fleet::deposit_junk(w);
    ops.push(BankOp::WithdrawN { obj: SWORDFISH, n: FOOD_CARRY });
    if !bow_have(w) { ops.push(BankOp::WithdrawOne(SHORTBOW)); }
    let a = arrow_type(w);
    let n = ARROW_BATCH.saturating_sub(w.worn.count(a));
    if n > 0 { ops.push(BankOp::WithdrawN { obj: a, n }); }
    ops
}

static TRIED: LazyLock<Mutex<HashMap<String, (u16, u32)>>> = LazyLock::new(Default::default);
static SKIP: LazyLock<Mutex<HashMap<(String, u16), Instant>>> = LazyLock::new(Default::default);
static TAKEN: LazyLock<Mutex<HashMap<(i32, i32), Instant>>> = LazyLock::new(Default::default);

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
    // the kit on: the bow in hand, the arrows into the quiver (picked-up arrows land in the pack, and only the quiver fires:
    // Cond::Worn would read true for an arrow stack already in the quiver, so the arrows wait for the pack to lose them)
    if w.inv.count(SHORTBOW) > 0 && w.worn.count(SHORTBOW) == 0 { return vec![Action::Wield { obj: SHORTBOW, until: Cond::Worn(SHORTBOW), timeout: 8 }]; }
    if let Some(a) = AMMO.iter().copied().find(|a| w.inv.count(*a) > 0 && (w.worn.count(*a) > 0 || quiver(w) == 0)) {
        return vec![Action::Wield { obj: a, until: Cond::Lacks(a), timeout: 8 }];
    }
    // the bank: no food, no bow, no arrows (a pack of other ammo or a pile of arrows in the pack: a hand-over lands there)
    if food < FOOD_MIN || !bow_have(w) || ammo(w) < AMMO_MIN || packed(w) > ARROW_BATCH + 20 {
        if w.dist(BANK.1, BANK.2) > 3 { return crate::altar::to_bank(w, rt, (BANK.1, BANK.2)); }
        // nothing to take (the last look is fresh): wait here, and look again every LOOK_EVERY (a hand-over may have banked)
        let fresh = LOOKED.lock().get(name).is_some_and(|t| t.elapsed() < LOOK_EVERY);
        if waiting_for(w).is_some() && fresh { return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }]; }
        LOOKED.lock().insert(name.to_string(), Instant::now());
        return vec![Action::BankOps { booth: BANK, ops: bank_ops(w), timeout: 90 }];
    }
    // at the pen
    if w.dist(PEN.0, PEN.1) > 14 { return crate::altar::go(w, rt, PEN, 3, "Fred's chickens"); }
    let me = w.pos().map(|p| (p.0, p.1)).unwrap_or(PEN);
    // our arrows on the ground (a shot that hit lands on the npc's tile): take them, the stack nearest first
    if w.free_slots() > 0 {
        TAKEN.lock().retain(|_, t| t.elapsed() < TAKE_AGAIN);
        let taken = TAKEN.lock().clone();
        let spot = w.objs.iter().filter(|((x, z), _)| (x - PEN.0).abs().max((z - PEN.1).abs()) <= PEN_R && !taken.contains_key(&(*x, *z)))
            .flat_map(|((x, z), v)| v.iter().filter(|(o, _)| AMMO.contains(o)).map(move |(o, _)| (*x, *z, *o)))
            .min_by_key(|(x, z, _)| ((x - me.0).abs().max((z - me.1).abs()), *x, *z));
        if let Some((x, z, obj)) = spot {
            TAKEN.lock().insert((x, z), Instant::now());
            return vec![Action::TakeObj { x, z, obj, timeout: 12 }];
        }
    }
    let mine = w.pid.map(|p| p.wrapping_add(PID_FACE));
    let near = |n: &&rs_proto::npc::Npc| (n.x - PEN.0).abs().max((n.z - PEN.1).abs()) <= PEN_R;
    let target = |n: &&rs_proto::npc::Npc| n.ntype == NPC_CHICKEN && near(n);
    // a shot that gained no xp failed (taken, or out of sight across the fence): skip that npc a while
    if let Some((nid, xp)) = TRIED.lock().remove(name) { if w.xp(STAT_RANGED) == xp { SKIP.lock().insert((name.to_string(), nid), Instant::now()); } }
    let skip = |n: &&rs_proto::npc::Npc| SKIP.lock().get(&(name.to_string(), n.nid)).is_some_and(|t| t.elapsed() < SKIP_FOR);
    let pick = w.npcs.list.iter().filter(target).filter(|n| !skip(n)).find(|n| Some(n.face) == mine)
        .or_else(|| w.npcs.list.iter().filter(target).filter(|n| !skip(n)).filter(|n| n.face == 0xffff || n.face < PID_FACE || Some(n.face) == mine)
            .min_by_key(|n| ((n.x - me.0).abs().max((n.z - me.1).abs()), n.nid)));
    let Some(c) = pick else { return vec![Action::WalkNear(PEN.0, PEN.1, 4)] };
    TRIED.lock().insert(name.to_string(), (c.nid, w.xp(STAT_RANGED)));
    // (a kill removes the npc: NpcIdGone is the success, never a failure that counts towards a relog)
    vec![Action::OpNpcId { op: 2, nid: c.nid, until: Cond::Any(vec![Cond::NpcIdGone(c.nid), Cond::Msg("no ammo left"), Cond::Msg("isn't powerful enough")]), timeout: 25 }]
}
const PID_FACE: u16 = 32768;

// ---------------------------------------------------------------- status and the role loop
#[derive(Clone, Default, Serialize)]
pub struct View { pub level: u8, pub xp: u32, pub xp_gained: u32, pub xp_h: u32, pub bank_arrows: Option<u32>, pub bank_bow: Option<u32>, pub bank_food: Option<u32>,
                  pub quiver: u32, pub food: u32, pub want: Option<String>, pub ammo_type: &'static str }
static VIEWS: LazyLock<Mutex<BTreeMap<String, View>>> = LazyLock::new(Default::default);
static START: LazyLock<Mutex<BTreeMap<String, (u32, u64)>>> = LazyLock::new(Default::default);
static EATERS: LazyLock<Mutex<HashMap<String, survive::Eater>>> = LazyLock::new(Default::default);

/// status JSON `rangers`: {account: View} for the dealt trainers
pub fn status() -> serde_json::Value {
    let v = VIEWS.lock();
    serde_json::json!(trainers().into_iter().map(|n| { let view = v.get(&n).cloned().unwrap_or_default(); (n, view) }).collect::<BTreeMap<_, _>>())
}

/// every frame: the tick-eater and the escape (out of food under attack: off to the refuge); and the view
pub fn tick(name: &str, w: &World, out: &mut crate::net::Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>) {
    if let survive::Tick::Flee(why) = EATERS.lock().entry(name.to_string()).or_default().tick(w, out) {
        sh.lock().event(format!("{name}: RANGER escape: {why}"));
        let (l, x, z) = survive::refuge(w, None);
        exec.set(vec![Action::Travel(Goal::near(l, x, z, 3))]);
    }
    let (xp, level) = (w.xp(STAT_RANGED), w.level(STAT_RANGED));
    let now = army::epoch();
    let (start_xp, start_at) = *START.lock().entry(name.to_string()).or_insert((xp, now));
    let gained = xp.saturating_sub(start_xp);
    let xph = if now > start_at + 120 { (gained as f64 * 3600.0 / (now - start_at) as f64) as u32 } else { 0 };
    let seen = w.bank_seen;
    let mut v = VIEWS.lock();
    let e = v.entry(name.to_string()).or_default();
    let prev_level = e.level;
    let want = waiting_for(w).map(String::from);
    let a = arrow_type(w);
    *e = View { level, xp, xp_gained: gained, xp_h: xph, bank_arrows: seen.then(|| bank_arrows(w)), bank_bow: seen.then(|| w.bank.count(SHORTBOW) + w.inv.count(SHORTBOW) + w.worn.count(SHORTBOW)),
                bank_food: seen.then(|| w.bank.count(SWORDFISH) + w.inv.count(SWORDFISH)), quiver: ammo(w), food: survive::food_count(w), want: want.clone(),
                ammo_type: if a == IRON_ARROW { "iron arrows" } else { "bronze arrows" } };
    if level != prev_level && prev_level != 0 {
        drop(v);
        sh.lock().event(format!("{name}: RANGER Ranged {level} ({xp} xp, +{gained}, {xph} xp/h){}", want.map(|x| format!(", wants {x}")).unwrap_or_default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world(at: (i32, i32), xp: u32) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.worn.slots = vec![None; 14];
        w.stats.insert(STAT_RANGED, (xp, crate::world::level_for_xp(xp)));
        w.stats.insert(STAT_HP, (1154, 10));
        w.me.pos = Some((at.0, at.1, 0));
        w
    }
    fn put(w: &mut World, obj: u16, n: u32) { let i = w.inv.slots.iter().position(|s| s.is_none()).unwrap(); w.inv.slots[i] = Some((obj, n)); }
    fn wear(w: &mut World, obj: u16, n: u32) { let i = w.worn.slots.iter().position(|s| s.is_none()).unwrap(); w.worn.slots[i] = Some((obj, n)); }
    fn bank(w: &mut World, items: &[(u16, u32)]) { w.bank_seen = true; w.bank.slots = items.iter().map(|i| Some(*i)).collect(); }
    fn npc(nid: u16, x: i32, z: i32) -> rs_proto::npc::Npc { rs_proto::npc::Npc { nid, ntype: NPC_CHICKEN, x, z, anim: 0, anim_n: 0, face: 0xffff } }
    /// a trainer at the pen with food, the bow worn and arrows in the quiver
    fn ready(at: (i32, i32)) -> World {
        let mut w = world(at, 5000);
        put(&mut w, SWORDFISH, 5); wear(&mut w, SHORTBOW, 1); wear(&mut w, IRON_ARROW, 150);
        w
    }

    #[test]
    fn a_level_one_bow_fires_only_bronze_and_iron() {
        // levelrequire (arrows.obj): bronze 1, iron 1, steel 5, mithril 20; shortbow 1 (bows.obj, tier1.rs2): player_ranged_check_ammo refuses ammo above the bow's
        assert_eq!(AMMO, [884, 882]);
        assert!(!AMMO.contains(&886), "steel arrows (5) are refused by a level-1 bow");
        assert_eq!(SKILL, "ranged");
    }

    #[test]
    fn the_bank_visit_takes_food_a_bow_and_one_batch() {
        let mut w = world(BANK_AT, 5000);
        bank(&mut w, &[(IRON_ARROW, 9000), (SHORTBOW, 3), (SWORDFISH, 20)]);
        put(&mut w, 1436, 5);
        let ops = bank_ops(&w);
        assert!(ops.contains(&BankOp::DepositAll(1436)));
        assert!(ops.contains(&BankOp::WithdrawN { obj: SWORDFISH, n: FOOD_CARRY }));
        assert!(ops.contains(&BankOp::WithdrawOne(SHORTBOW)), "no bow held: one comes out");
        assert!(ops.contains(&BankOp::WithdrawN { obj: IRON_ARROW, n: ARROW_BATCH }));
        // a bow worn and 150 arrows in the quiver: top up to the batch, no second bow
        let mut w = ready(BANK_AT);
        bank(&mut w, &[(IRON_ARROW, 9000), (SHORTBOW, 3), (SWORDFISH, 20)]);
        let ops = bank_ops(&w);
        assert!(!ops.contains(&BankOp::WithdrawOne(SHORTBOW)));
        assert!(ops.contains(&BankOp::WithdrawN { obj: IRON_ARROW, n: ARROW_BATCH - 150 }));
        let rt = Routes::new();
        let mut w = world(BANK_AT, 5000);
        bank(&mut w, &[(IRON_ARROW, 9000), (SHORTBOW, 3), (SWORDFISH, 20)]);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::BankOps { .. }]), "no kit: the bank");
    }
    const BANK_AT: (i32, i32) = (BANK.1, BANK.2);

    #[test]
    fn the_kit_goes_on_before_anything_else() {
        let rt = Routes::new();
        // a bow in the pack: wield it; arrows in the pack with none in the quiver: wield them (until the pack loses them)
        let mut w = world(PEN, 5000);
        put(&mut w, SWORDFISH, 5); put(&mut w, SHORTBOW, 1); put(&mut w, IRON_ARROW, 100);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::Wield { obj: SHORTBOW, .. }]));
        let mut w = world(PEN, 5000);
        put(&mut w, SWORDFISH, 5); wear(&mut w, SHORTBOW, 1); put(&mut w, IRON_ARROW, 100);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::Wield { obj: IRON_ARROW, until: Cond::Lacks(IRON_ARROW), .. }]));
        // picked-up arrows join the quiver the same way
        let mut w = ready(PEN); put(&mut w, IRON_ARROW, 7);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::Wield { obj: IRON_ARROW, .. }]));
    }

    #[test]
    fn it_shoots_a_chicken_picks_the_arrows_up_and_never_without_food_or_ammo() {
        let rt = Routes::new();
        // kit and food at the pen, a chicken in view: shoot it (the kill is the success)
        let mut w = ready(PEN);
        w.npcs.list.push(npc(4, 3189, 3278));
        match plan("T", &w, &rt).as_slice() {
            [Action::OpNpcId { op: 2, nid: 4, until: Cond::Any(c), .. }] => assert!(c.iter().any(|x| matches!(x, Cond::NpcIdGone(4)))),
            p => panic!("{p:?}"),
        }
        // an arrow of ours on the ground within the pen goes first
        let mut w = ready(PEN);
        w.npcs.list.push(npc(5, 3189, 3278));
        w.objs.insert((3190, 3279), vec![(IRON_ARROW, 1)]);
        assert!(matches!(plan("T2", &w, &rt).as_slice(), [Action::TakeObj { x: 3190, z: 3279, obj: IRON_ARROW, .. }]));
        // (the same tile is not retried at once)
        assert!(matches!(plan("T2", &w, &rt).as_slice(), [Action::OpNpcId { .. }]));
        // no chicken in view: walk to the pen
        let w = ready(PEN);
        assert!(matches!(plan("T3", &w, &rt).as_slice(), [Action::WalkNear(..)]));
        // out of food: to the bank, not the chicken
        let mut w = world(PEN, 5000);
        wear(&mut w, SHORTBOW, 1); wear(&mut w, IRON_ARROW, 150);
        w.npcs.list.push(npc(4, 3189, 3278));
        assert!(!matches!(plan("T4", &w, &rt).as_slice(), [Action::OpNpcId { .. }]));
        // under AMMO_MIN arrows: to the bank
        let mut w = world(PEN, 5000);
        put(&mut w, SWORDFISH, 5); wear(&mut w, SHORTBOW, 1); wear(&mut w, IRON_ARROW, 10);
        w.npcs.list.push(npc(4, 3189, 3278));
        assert!(!matches!(plan("T5", &w, &rt).as_slice(), [Action::OpNpcId { .. }]));
    }

    #[test]
    fn missing_arrows_wait_at_the_bank_and_low_hp_without_food_flees() {
        let rt = Routes::new();
        let mut w = world(BANK_AT, 5000);
        bank(&mut w, &[(SHORTBOW, 3), (SWORDFISH, 9)]);
        assert_eq!(waiting_for(&w), Some("arrows"));
        assert!(matches!(plan("W", &w, &rt).as_slice(), [Action::BankOps { .. }]), "a first look at the bank");
        assert!(matches!(plan("W", &w, &rt).as_slice(), [Action::Wait { .. }]), "then wait, looking again every LOOK_EVERY");
        // steel arrows are no ammo here: a bank of them only still reads "arrows"
        let mut w = world(BANK_AT, 5000);
        bank(&mut w, &[(886, 5000), (SHORTBOW, 3), (SWORDFISH, 9)]);
        assert_eq!(waiting_for(&w), Some("arrows"));
        let mut w = world(PEN, 5000);
        w.stats.insert(STAT_HP, (1154, 3));
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::Travel(_)]));
        // the bank has no bow: it says so
        let mut w = world(BANK_AT, 5000);
        bank(&mut w, &[(IRON_ARROW, 900), (SWORDFISH, 9)]);
        assert_eq!(waiting_for(&w), Some("a shortbow"));
    }
}
