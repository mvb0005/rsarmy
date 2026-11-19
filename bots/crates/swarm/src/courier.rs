//! The generic courier (docs/COURIER.md): `Job::Carrier`, about 3 accounts (user, 2026-11-18). By default they farm law
//! runes (the Ardougne chaos-druid tower); otherwise they deliver items across the world, only in large quantities.
//! `Job::Courier` is the RC bank pipeline's note carrier (army.rs), to be folded in later.
//!
//! Phase 1, here: abilities. A courier starts as a Thieving-49 thief (hp 10, combat 3), and the druids ignore only
//! combat > 26 (Npc.ts: huntmode `ranged`, check_nottoostrong outside the wilderness; vislevel 13). Magic 50 alone
//! takes a 10-hp account to combat 27 (world.rs combat_level), and Magic 37 unlocks Falador Teleport, the risk-0
//! loaded leg from Ardougne. So it trains Magic first: strike spells on the Falador-farm chickens (max hit 0) with a
//! staff of air from Zaff (no air runes), other runes from Betty in Port Sarim.
//!
//! The user's rules for anything training with runes (2026-11-18), as hard gates here:
//! - never take too many runes at once: a batch is RUNE_BATCH casts, bought only when the last is spent;
//! - always have food: no casting under FOOD_MIN pieces; the cooks' dropped shrimps at the Rimmington range;
//! - always have an escape plan: the tick-eater runs every frame (think), and out of food at low hp → the nearest bank.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, LazyLock};

use crate::army::{Member, Routes, Shared};
use crate::exec::{Action, Cond, Exec};
use crate::ids::COINS;
use crate::net::Out;
use crate::quest::survive;
use crate::webwalk::render::Goal;
use crate::world::World;

pub const STAT_MAGIC: u8 = 6;
pub const STAT_HP: u8 = 3;

pub const STAFF_OF_AIR: u16 = 1381;
pub const AIR: u16 = 556;
pub const WATER: u16 = 555;
pub const EARTH: u16 = 557;
pub const FIRE: u16 = 554;
pub const MIND: u16 = 558;
pub const LAW: u16 = 563;
pub const SHRIMPS: u16 = 315;

const NPC_CHICKEN: u16 = 41;
const NPC_BETTY: u16 = 583;
const NPC_ZAFF: u16 = 546;
/// the Falador farm's chicken pen (spawns 3015-3019, 3283-3294; chickens hit 0)
const CHICKENS: (i32, i32) = (3017, 3289);
/// Betty's rune shop, Port Sarim (port_sarim.inv magicshop: fire 0, water 1, air 2, earth 3, mind 4)
const BETTY: (i32, i32) = (3013, 3258);
/// Zaff's staffs, Varrock (varrock.inv staffshop: staff_of_air in slot 2, 1,500 gp)
const ZAFF: (i32, i32) = (3203, 3433);
const STAFF_PRICE: u32 = 1500;

/// casts per rune batch (user: never too many runes at once)
pub const RUNE_BATCH: u32 = 100;
/// food pieces to carry, and the least to cast with
const FOOD_CARRY: u32 = 5;
const FOOD_MIN: u32 = 3;
/// out of food at this hp or less: off to the nearest bank (the escape plan)
const FLEE_HP: u8 = 4;
/// Magic the couriers train to: combat 27 at hp 10 (the druids' too-strong line), and Falador Teleport on the way
pub const MAGIC_GOAL: u8 = 50;

/// A strike spell: (min level, magic-tab component, runes per cast besides air, Betty's slot of each)
struct Spell { lvl: u8, com: u16, runes: &'static [(u16, u32, usize)] }
const SPELLS: &[Spell] = &[
    Spell { lvl: 13, com: 1158, runes: &[(MIND, 1, 4), (FIRE, 3, 0)] },  // fire strike, 11.5 xp
    Spell { lvl: 9, com: 1156, runes: &[(MIND, 1, 4), (EARTH, 2, 3)] },  // earth strike, 9.5 xp
    Spell { lvl: 5, com: 1154, runes: &[(MIND, 1, 4), (WATER, 1, 1)] },  // water strike, 7.5 xp
    Spell { lvl: 1, com: 1152, runes: &[(MIND, 1, 4)] },                 // wind strike, 5.5 xp
];
fn spell(lvl: u8) -> &'static Spell { SPELLS.iter().find(|s| lvl >= s.lvl).unwrap_or(&SPELLS[SPELLS.len() - 1]) }
fn casts(w: &World, sp: &Spell) -> u32 { sp.runes.iter().map(|(o, n, _)| w.inv.count(*o) / n).min().unwrap_or(0) }
/// what a batch costs at Betty's (her price is the obj cost: air/water/earth/fire 4, mind 3)
fn batch_price(sp: &Spell) -> u32 { sp.runes.iter().map(|(o, n, _)| RUNE_BATCH * n * if *o == MIND { 3 } else { 4 }).sum() }

/// what the courier is doing, for the status JSON (fleet.status → "carriers")
#[derive(Clone, Default, serde::Serialize)]
pub struct Row { pub phase: String, pub magic: u8, pub magic_xp: u32, pub hp: u8, pub combat: u8, pub food: u32, pub casts_left: u32 }
static ROWS: LazyLock<Mutex<HashMap<String, Row>>> = LazyLock::new(Default::default);
pub fn rows() -> HashMap<String, Row> { ROWS.lock().unwrap().clone() }
fn note(m: &Member, w: &World, phase: &str, casts_left: u32) {
    ROWS.lock().unwrap().insert(m.name.clone(), Row { phase: phase.into(), magic: w.level(STAT_MAGIC), magic_xp: w.xp(STAT_MAGIC),
        hp: w.level(STAT_HP), combat: w.combat_level(), food: survive::food_count(w), casts_left });
}

/// the objs a courier keeps (anything else is dropped: bones, feathers, raw chicken)
fn keep() -> Vec<u16> {
    let mut k = vec![COINS, STAFF_OF_AIR, AIR, WATER, EARTH, FIRE, MIND, LAW];
    k.extend(survive::FOOD.iter().map(|(o, _)| *o));
    k
}

/// The courier's plan. None: no way there (fleet.rs `lost`).
pub fn plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let food = survive::food_count(w);
    // the escape plan: out of food and low → the nearest bank, rest there (1 hp a minute) until fed or healed
    if food == 0 && w.level(STAT_HP) <= FLEE_HP {
        note(m, w, "escape: low hp, no food", 0);
        let (l, x, z) = survive::refuge(w, None);
        if w.dist(x, z) > 3 { return Some(vec![Action::Travel(Goal::near(l, x, z, 3))]); }
        return Some(vec![Action::Wait { until: Cond::HpAtLeast(FLEE_HP + 3), timeout: 300 }]);
    }
    if w.inv.slots.iter().flatten().any(|(o, _)| !keep().contains(o)) { return Some(vec![Action::Drop { keep: keep() }]); }
    if w.level(STAT_MAGIC) < MAGIC_GOAL { return train(m, w, rt, sh); }
    // trained: law farming and deliveries come next (docs/COURIER.md build order 2-3); hold at the bank meanwhile
    note(m, w, "trained: waiting for the law-farm phase", 0);
    let (l, x, z) = survive::refuge(w, None);
    Some(if w.dist(x, z) > 3 { vec![Action::Travel(Goal::near(l, x, z, 3))] } else { vec![Action::Wait { until: Cond::Msg("never"), timeout: 60 }] })
}

/// Magic training: staff, food, a rune batch, then strike the chickens one cast at a time.
fn train(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    // the staff of air: wielded, else bought at Zaff's with treasury coins
    if w.worn.count(STAFF_OF_AIR) == 0 {
        if w.has(STAFF_OF_AIR) { note(m, w, "wielding the staff", 0); return Some(vec![Action::Wield { obj: STAFF_OF_AIR, until: Cond::Worn(STAFF_OF_AIR), timeout: 10 }]); }
        if w.inv.count(COINS) < STAFF_PRICE { note(m, w, "coins for a staff of air", 0); return crate::fleet::want_coins(m, w, rt, sh, STAFF_PRICE + 50); }
        note(m, w, "buying a staff of air (Zaff)", 0);
        let v = crate::fleet::go(rt, w, ZAFF, &[], 3)?;
        if !v.is_empty() { return Some(v); }
        return Some(vec![Action::Shop { npc: NPC_ZAFF, sell: vec![], buy: Some((STAFF_OF_AIR, 2)), until: Cond::Has(STAFF_OF_AIR), timeout: 60 }]);
    }
    // food: never cast without it. The cooks drop their cooked shrimps at the Rimmington range: pick some up
    let food = survive::food_count(w);
    if food < FOOD_MIN || (food < FOOD_CARRY && near_cooks(w)) {
        note(m, w, "fetching food (Rimmington cooks' shrimps)", 0);
        let (room, wait) = cooks()?;
        let v = crate::fleet::go(rt, w, wait, &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let shrimp = w.objs.iter().filter(|((x, z), v)| *x >= room[0] && *x <= room[2] && *z >= room[1] && *z <= room[3] && v.iter().any(|(o, _)| *o == SHRIMPS))
            .map(|(p, _)| *p).min_by_key(|(x, z)| w.dist(*x, *z));
        return Some(match shrimp {
            Some((x, z)) => vec![Action::TakeObj { x, z, obj: SHRIMPS, timeout: 20 }],
            None => vec![Action::Wait { until: Cond::ObjNear(SHRIMPS, 6), timeout: 30 }],
        });
    }
    let sp = spell(w.level(STAT_MAGIC));
    let left = casts(w, sp);
    // a rune batch, only when the last is spent (user: never too many runes at once)
    if left == 0 {
        let price = batch_price(sp);
        if w.inv.count(COINS) < price { note(m, w, "coins for a rune batch", 0); return crate::fleet::want_coins(m, w, rt, sh, price + 20); }
        note(m, w, "buying a rune batch (Betty)", 0);
        let v = crate::fleet::go(rt, w, BETTY, &[], 3)?;
        if !v.is_empty() { return Some(v); }
        return Some(sp.runes.iter().map(|(o, n, slot)| Action::Shop { npc: NPC_BETTY, sell: vec![], buy: Some((*o, *slot)),
            until: Cond::AtLeast(*o, RUNE_BATCH * n), timeout: 120 }).collect());
    }
    // cast: the nearest chicken in the pen, one cast per action (done when a mind rune is used)
    note(m, w, &format!("training magic (spell {})", sp.com), left);
    let v = crate::fleet::go(rt, w, CHICKENS, &[], 5)?;
    if !v.is_empty() { return Some(v); }
    let me = w.pos().map(|p| (p.0, p.1)).unwrap_or(CHICKENS);
    let Some(c) = w.npcs.list.iter().filter(|n| n.ntype == NPC_CHICKEN && (n.x - CHICKENS.0).abs().max((n.z - CHICKENS.1).abs()) <= 8)
        .min_by_key(|n| ((n.x - me.0).abs().max((n.z - me.1).abs()), n.nid)) else {
        return Some(vec![Action::Wait { until: Cond::Msg("never"), timeout: 5 }]);
    };
    Some(vec![Action::CastOnNpc { spell: sp.com, nid: c.nid, until: Cond::CountBelow(MIND, w.inv.count(MIND)), timeout: 15 }])
}

/// the cooks' room and the courier's waiting tile in it (fleet-sites.json: the first fishing site with a cook room)
fn cooks() -> Option<([i32; 4], (i32, i32))> {
    let s = crate::fleet::sites().sites.iter().find(|x| x.cook_room.is_some())?;
    let room = s.cook_room?;
    let wait = s.cook_wait.or(s.cook_idle).map(|[x, z]| (x, z)).unwrap_or(((room[0] + room[2]) / 2, (room[1] + room[3]) / 2));
    Some((room, wait))
}
fn near_cooks(w: &World) -> bool { cooks().is_some_and(|(_, (x, z))| w.dist(x, z) <= 8) }

/// Every frame (fleet think): the tick-eater; out of food under attack → drop the action and escape to the nearest bank
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>) {
    static EATERS: LazyLock<Mutex<HashMap<String, survive::Eater>>> = LazyLock::new(Default::default);
    let r = EATERS.lock().unwrap().entry(name.to_string()).or_default().tick(w, out);
    if let survive::Tick::Flee(why) = r {
        sh.lock().unwrap().event(format!("{name}: COURIER escape: {why}"));
        let (l, x, z) = survive::refuge(w, None);
        exec.set(vec![Action::Travel(Goal::near(l, x, z, 3))]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spells_by_level() {
        assert_eq!(spell(1).com, 1152);
        assert_eq!(spell(4).com, 1152);
        assert_eq!(spell(5).com, 1154);
        assert_eq!(spell(12).com, 1156);
        assert_eq!(spell(40).com, 1158);
    }
    #[test]
    fn a_batch_is_small() {
        // fire strike: 100 mind (300 gp) + 300 fire (1,200 gp)
        assert_eq!(batch_price(spell(13)), 1500);
        assert!(SPELLS.iter().all(|s| s.runes.iter().all(|(_, n, _)| RUNE_BATCH * n <= 300)));
    }
}
