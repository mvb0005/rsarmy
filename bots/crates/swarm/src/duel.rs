//! The combat family ("<Given> Steel", docs/COMBAT.md): Attack/Strength/Defence training on the Lumbridge farm pens
//! (farm.rs), between quests (quest/role.rs). This module holds what every fighter shares: the weapon ladder, attack
//! styles (train the lowest; Defence trails by DEF_LAG), base levels from xp, and the fleet's combat stats.
//!
//! Killed 2026-11-21 (user, dead code): Duel Arena dueling and the Falador guard pack (guards.rs). `duel_mode` had been
//! "farm" since 2026-11-17 with no duel or guard activity in 24 h of logs. git history has both.
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::army::Shared;
use crate::net::Out;
use crate::world::World;

pub const FAMILY: &str = "Steel";
pub const DEFAULT_COUNT: usize = 20;
const COM_STAB_ACCURATE: u16 = 2282;
const COM_STAB_AGGRESSIVE: u16 = 2285;
const COM_HACK_ACCURATE: u16 = 2429;
const COM_HACK_AGGRESSIVE: u16 = 2432;
pub const BRONZE_SWORD: u16 = 1277;
pub const WOODEN_SHIELD: u16 = 1171;
const SCIMITARS: [u16; 5] = [1321, 1323, 1325, 1329, 1331];
/// one-handed weapons best first by strength bonus (max hit is what speeds kills; skill_combat/configs/melee/*.obj):
/// rune sword 39 (Attack 40, stab: the stab buttons; bought by the Steel itself at Scavvo's in the Champions' Guild, supply.rs
/// guild_plan. Not the rune longsword: bots/tools/combat-model.py puts the sword ahead at every level 40-60 (1.35 vs 1.21 dps at
/// 50 vs hill giants: attackrate 4 against 5), it costs 20,800 to 32,000 and restocks every 10,000 ticks to 14,000), adamant scimitar 28 (Attack 30, smithed from the stock's adamant: slice 4), mithril scimitar/sword, steel scimitar 14, steel sword 12,
/// iron scimitar 9, iron sword 7, bronze scimitar 6, bronze sword 5, iron dagger 4 (stab +5: a wash with the bronze sword, so only a
/// fallback), bronze dagger 3. Longswords hit slower. (Not the adamant sword: slash+strength 42 against the mithril scimitar's 41, for
/// a Buyer trip to a shop that stocks 2.)
pub const WEAPONS: [u16; 13] = [1289, 1331, 1329, 1285, 1325, 1281, 1323, 1279, 1321, BRONZE_SWORD, 1207, 1203, 1205];
fn rank(o: u16) -> Option<usize> { WEAPONS.iter().position(|&x| x == o) }
const ATTACK: u8 = 0;
const DEFENCE: u8 = 1;
const STRENGTH: u8 = 2;
const HITPOINTS: u8 = 3;
pub const PRAYER: u8 = 5;
pub fn names() -> Vec<String> { crate::army::GIVEN.iter().take(DEFAULT_COUNT).map(|g| format!("{g} {FAMILY}")).collect() }

/// Fleet-wide combat bookkeeping (in Shared): levels and xp gained, for the status page
#[derive(Default)]
pub struct DuelBoard {
    /// name → (attack, strength, defence, hitpoints levels, total combat xp)
    pub stats: HashMap<String, (u8, u8, u8, u8, u64)>,
    /// combat xp when this process first saw each fighter: gains are measured from here
    pub base: HashMap<String, u64>,
    /// (epoch s, combat xp gained by all fighters) every ~10 s
    pub samples: VecDeque<(u64, u64)>,
    /// current hitpoints per fighter
    pub hp_now: HashMap<String, u8>,
    /// name → (prayer xp now, prayer xp when this process first saw the fighter): farm.rs buries its kills' bones
    pub prayer: HashMap<String, (u64, u64)>,
}

impl DuelBoard {
    pub fn xp_rate(&self, secs: u64) -> f64 {
        let Some(&(t1, x1)) = self.samples.back() else { return 0.0 };
        let Some(&(t0, x0)) = self.samples.iter().find(|(t, _)| t1.saturating_sub(*t) <= secs) else { return 0.0 };
        if t1 <= t0 { 0.0 } else { (x1.saturating_sub(x0)) as f64 * 3600.0 / (t1 - t0) as f64 }
    }
    pub fn json(&self) -> serde_json::Value {
        let mut bots: Vec<_> = self.stats.iter().map(|(k, v)| serde_json::json!({"name": k, "att": v.0, "str": v.1, "def": v.2, "hp": v.3, "xp": v.4,
            "hp_now": self.hp_now.get(k).copied().unwrap_or(v.3), "gained": v.4.saturating_sub(self.base.get(k).copied().unwrap_or(v.4)),
            "pray": self.prayer.get(k).map(|p| p.0).unwrap_or(0), "pray_gained": self.prayer.get(k).map(|p| p.0.saturating_sub(p.1)).unwrap_or(0)})).collect();
        bots.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        // fleet combat xp per minute, last 30 minutes (from the 10 s samples)
        let at = |t: u64| self.samples.iter().rev().find(|(ts, _)| *ts <= t).map(|s| s.1);
        let now = self.samples.back().map(|s| s.0).unwrap_or(0);
        let per_min: Vec<u64> = (0..30u64).rev().map(|i| match (at(now.saturating_sub((i + 1) * 60)), at(now.saturating_sub(i * 60))) { (Some(a), Some(b)) => b.saturating_sub(a), _ => 0 }).collect();
        let pray_gained: u64 = self.prayer.values().map(|p| p.0.saturating_sub(p.1)).sum();
        serde_json::json!({ "mode": "farm", "prayer_gained": pray_gained, "xph_fleet_10m": self.xp_rate(600).round(), "xph_fleet_60m": self.xp_rate(3600).round(),
            "xp_per_min_30": per_min, "bots": bots })
    }
}

/// Per-fighter state (lives in the session loop; farm.rs uses the timers)
#[derive(Default)]
pub struct DuelCtl {
    pub last_op: Option<Instant>,
    last_btn: Option<Instant>,
    /// combat xp total when we last saw it change, and when
    pub xp_seen: (u64, Option<Instant>),
    style: Option<u16>,
    pub g_close: Option<Instant>, pub g_eat: Option<Instant>, pub g_loot: Option<Instant>, pub g_walk: Option<Instant>,
    pub g_tal: u32, pub g_target: Option<u16>,
    pub g_wait: Option<Instant>, pub g_follow: Option<Instant>, pub g_op_seq: u64,
    pub g_loot_tile: Option<(i32, i32)>, pub g_bad_tiles: Vec<((i32, i32), Instant)>,
    /// Prayer (farm.rs bones): our target's last tile (the npc has left the list by the time we see it gone), our
    /// confirmed kills' tiles and when, the bones we picked up and still owe a bury (only those are buried: a Steel
    /// can hold Demon Slayer's bones), the held count last think, and the last bone pickup / bury op
    pub g_target_at: Option<(i32, i32)>, pub g_kills: Vec<((i32, i32), Instant)>,
    pub g_bones_owed: u32, pub g_bones_held: u32, pub g_bone_take: Option<Instant>, pub g_bury: Option<Instant>, pub g_buried: u32,
}

fn combat_xp(w: &World) -> u64 { [ATTACK, STRENGTH, DEFENCE, HITPOINTS].iter().map(|s| w.stats.get(s).map(|x| x.0 as u64).unwrap_or(0)).sum() }
/// the base (unboosted, undamaged) level for this much xp
pub fn base_level(xp: u32) -> u8 {
    let mut pts = 0f64;
    for lvl in 1..99u32 {
        pts += (lvl as f64 + 300.0 * 2f64.powf(lvl as f64 / 7.0)).floor();
        if (pts / 4.0).floor() as u32 > xp { return lvl as u8; }
    }
    99
}

/// wield the best sword (the starter kit has it in the inventory); never the shield: no defence trained or worn
fn wield(w: &World, out: &mut Out, c: &mut DuelCtl) -> Option<u16> {
    let weapon = w.worn.slots.iter().flatten().map(|(o, _)| *o).find(|o| rank(*o).is_some());
    // the best one we carry, if it beats what we wear (picked-up upgrades, or a weapon withdrawn after a death)
    let best = WEAPONS.iter().find(|o| w.has(**o)).copied();
    let wear = match (best, weapon) { (Some(b), None) => Some(b), (Some(b), Some(cur)) if rank(b) < rank(cur) => Some(b), _ => None };
    // a shield: the bronze sword is one-handed, every fighter has the tutorial's wooden shield banked
    let shield = w.worn.slots.iter().flatten().any(|(o, _)| *o == WOODEN_SHIELD);
    let want = wear.or_else(|| (!shield && w.has(WOODEN_SHIELD)).then_some(WOODEN_SHIELD));
    if let Some(o) = want {
        if c.last_btn.is_none_or(|t| t.elapsed().as_millis() >= 1800) { if let Some(slot) = w.inv.first_slot(o) { out.wield_slot(o, slot); c.last_btn = Some(Instant::now()); } }
    }
    weapon
}
/// Defence trails the lower of attack/strength by this many levels (docs/COMBAT.md training plan, 2026-11-18: Defence
/// trains in duels at about -30% accuracy for the partner, the only method that scales; replaces "never defence")
pub const DEF_LAG: u8 = 10;
/// defensive style buttons (player_attackstyles.rs2: set_attackstyle(n) → the weapon's style table; stab swords
/// accurate/aggressive/defensive = stab0..2, scimitars accurate/aggressive/controlled/defensive = hack0..3)
/// (stab2 is the stab table's second aggressive style, lunge: combat.dbrow weapon_stab_table is accurate, aggressive,
/// aggressive, defensive, so defensive is stab3, 2283. 2284 trained Strength, not Defence)
const COM_STAB_DEFENSIVE: u16 = 2283;
/// unarmed (no weapon: combat_unarmed, weapon_unarmed_table accurate/aggressive/defensive = unarmed0..2; pack/interface.pack)
const COM_PUNCH: u16 = 5860;
const COM_KICK: u16 = 5862;
const COM_BLOCK: u16 = 5861;
/// the button for a combat-shift fighter's style (farm::shift_train), by what it wields: unarmed (`bare`), a scimitar, or a stab sword
fn shift_style(t: crate::farm::Train, weapon: Option<u16>, bare: bool) -> u16 {
    use crate::farm::Train::*;
    let slash = weapon.is_some_and(|o| SCIMITARS.contains(&o));
    match (t, bare, slash) {
        (Attack, true, _) => COM_PUNCH, (Strength, true, _) => COM_KICK, (Defence, true, _) => COM_BLOCK,
        (Attack, _, true) => COM_HACK_ACCURATE, (Strength, _, true) => COM_HACK_AGGRESSIVE, (Defence, _, true) => COM_HACK_DEFENSIVE,
        (Attack, _, false) => COM_STAB_ACCURATE, (Strength, _, false) => COM_STAB_AGGRESSIVE, (Defence, _, false) => COM_STAB_DEFENSIVE,
    }
}
const COM_HACK_DEFENSIVE: u16 = 2430;
/// train the lower of attack/strength (strength on ties: max hit is what speeds kills), and defence once it trails
/// that by more than DEF_LAG
fn style_for(att: u8, str_: u8, def: u8, weapon: Option<u16>) -> u16 {
    let slash = weapon.is_some_and(|o| SCIMITARS.contains(&o));
    if def.saturating_add(DEF_LAG) < att.min(str_) { return if slash { COM_HACK_DEFENSIVE } else { COM_STAB_DEFENSIVE }; }
    match (str_ <= att, slash) { (true, false) => COM_STAB_AGGRESSIVE, (false, false) => COM_STAB_ACCURATE, (true, true) => COM_HACK_AGGRESSIVE, (false, true) => COM_HACK_ACCURATE }
}

/// Publish a fighter's levels from the World's own skills (base levels from xp). Called every frame from rcarmy, trip or not:
/// `tick` is skipped during a trip, so a reload left every Steel stat-less and farm::refresh re-dealt them pens (2026-11-25).
pub fn publish_levels(name: &str, w: &World, sh: &Arc<Mutex<Shared>>) {
    if w.stats.get(&ATTACK).is_none() { return; }
    let lv = |s: u8| w.stats.get(&s).map(|x| base_level(x.0)).unwrap_or(1);
    let xp = combat_xp(w);
    let mut s = sh.lock().unwrap();
    s.duel.stats.insert(name.to_string(), (lv(ATTACK), lv(STRENGTH), lv(DEFENCE), lv(HITPOINTS).max(10), xp));
    s.duel.base.entry(name.to_string()).or_insert(xp);
}

/// Drive a fighter: publish its levels, then farm (farm.rs). Returns true while farm owns the bot.
pub fn tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, c: &mut DuelCtl) -> bool {
    // publish levels (base levels from xp: hitpoints drop during a fight)
    let lv = |s: u8| w.stats.get(&s).map(|x| base_level(x.0)).unwrap_or(1);
    let (att, str_, def, hp) = (lv(ATTACK), lv(STRENGTH), lv(DEFENCE), lv(HITPOINTS).max(10));
    let xp = combat_xp(w);
    {
        let mut s = sh.lock().unwrap();
        s.duel.stats.insert(name.to_string(), (att, str_, def, hp, xp));
        s.duel.base.entry(name.to_string()).or_insert(xp);
        if let Some(h) = w.stats.get(&HITPOINTS) { s.duel.hp_now.insert(name.to_string(), h.1); }
        // prayer xp, and a log line on the first bury that landed and every 10th after (the server applied it, not just the op)
        if let Some(p) = w.stats.get(&PRAYER).map(|x| x.0 as u64) {
            let e = s.duel.prayer.entry(name.to_string()).or_insert((p, p));
            let prev = e.0; e.0 = p;
            if p > prev && c.g_bury.is_some_and(|t| t.elapsed().as_secs() < 5) {
                c.g_buried += 1;
                if c.g_buried % 10 == 1 { s.event(format!("{name}: FARM buried bones (#{} this session): prayer xp {prev} -> {p}", c.g_buried)); }
            }
        }
        let now = crate::army::epoch();
        if s.duel.samples.back().is_none_or(|b| now >= b.0 + 10) {
            let tot = s.duel.stats.iter().map(|(n, v)| v.4.saturating_sub(s.duel.base.get(n).copied().unwrap_or(v.4))).sum();
            s.duel.samples.push_back((now, tot));
            while s.duel.samples.len() > 400 { s.duel.samples.pop_front(); }
        }
    }
    if xp != c.xp_seen.0 { c.xp_seen = (xp, Some(Instant::now())); }
    let weapon = wield(w, out, c);
    // a combat-shift fighter (a Fisher, farm.rs shifts) trains Attack 5, Defence 5, then the lowest; bare-handed on the unarmed tab
    let bare = crate::gear::worn_index("righthand").is_none_or(|i| w.worn.slots.get(i).copied().flatten().is_none());
    let want = if crate::farm::on_shift(name) { shift_style(crate::farm::shift_train(att, str_, def), weapon, bare) } else { style_for(att, str_, def, weapon) };
    if c.style != Some(want) { out.if_button(want); c.style = Some(want); }
    let hp_now = w.stats.get(&HITPOINTS).map(|x| x.1).unwrap_or(hp);
    crate::farm::tick(name, w, out, c, hp_now, hp)
}
