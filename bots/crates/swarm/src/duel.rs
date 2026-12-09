//! The combat family ("<Given> Steel", docs/COMBAT.md): Attack/Strength/Defence training on the Lumbridge farm pens
//! (farm.rs), between quests (quest/role.rs). This module holds what every fighter shares: the weapon ladder, attack
//! styles (train the lowest; Defence trails by DEF_LAG), base levels from xp, and the fleet's combat stats.
//!
//! Killed 2026-11-21 (user, dead code): Duel Arena dueling and the Falador guard pack (guards.rs). `duel_mode` had been
//! "farm" since 2026-11-17 with no duel or guard activity in 24 h of logs. git history has both.
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use parking_lot::Mutex;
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
    /// name → the FLICK status (flick_frame): mode and the window's counts
    pub flick: HashMap<String, serde_json::Value>,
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
            "pray": self.prayer.get(k).map(|p| p.0).unwrap_or(0), "pray_gained": self.prayer.get(k).map(|p| p.0.saturating_sub(p.1)).unwrap_or(0),
            // the pen it is dealt (a hunt's name serves its order: bots/tools/orders.py), and whether it is on a quest instead
            "pen": crate::farm::pen_of(k).map(|p| p.name), "quest": crate::quest::role::active(k)})).collect();
        bots.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        // fleet combat xp per minute, last 30 minutes (from the 10 s samples)
        let at = |t: u64| self.samples.iter().rev().find(|(ts, _)| *ts <= t).map(|s| s.1);
        let now = self.samples.back().map(|s| s.0).unwrap_or(0);
        let per_min: Vec<u64> = (0..30u64).rev().map(|i| match (at(now.saturating_sub((i + 1) * 60)), at(now.saturating_sub(i * 60))) { (Some(a), Some(b)) => b.saturating_sub(a), _ => 0 }).collect();
        let pray_gained: u64 = self.prayer.values().map(|p| p.0.saturating_sub(p.1)).sum();
        serde_json::json!({ "mode": "farm", "flick": self.flick, "prayer_gained": pray_gained, "xph_fleet_10m": self.xp_rate(600).round(), "xph_fleet_60m": self.xp_rate(3600).round(),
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
    /// farm.rs: where we stood and since when, while attacking a target we never get to
    pub g_still: Option<((i32, i32), Instant)>,
    pub g_wait: Option<Instant>, pub g_follow: Option<Instant>, pub g_op_seq: u64,
    pub g_loot_tile: Option<(i32, i32)>, pub g_bad_tiles: Vec<((i32, i32), Instant)>,
    /// Prayer (farm.rs bones): our target's last tile (the npc has left the list by the time we see it gone), our
    /// confirmed kills' tiles and when, the bones we picked up and still owe a bury (only those are buried: a Steel
    /// can hold Demon Slayer's bones), the held count last think, and the last bone pickup / bury op
    pub g_target_at: Option<(i32, i32)>, pub g_kills: Vec<((i32, i32), Instant)>,
    pub g_bones_owed: u32, pub g_bones_held: u32, pub g_bone_take: Option<Instant>, pub g_bury: Option<Instant>, pub g_buried: u32,
    /// kills confirmed by farm.rs (its kill check), for the FLICK line's kills per hour
    pub g_kill_n: u64,
    /// the frame farm.rs last sent a delaying op (bury, eat): flick_frame skips the next frame
    pub g_busy_frame: Option<u64>,
    /// combat prayers at zero drain (flick_frame, docs/PRAYER.md)
    pub flick: Flick, pub flick_io: FlickIo,
    /// a questing Steel (rcarmy, every frame): the npc its quest step fights (quest::fight_target), which flick_frame runs
    /// the same controller on, anywhere
    pub questing: bool, pub q_target: Option<u16>,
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
/// pickaxe styles (combat_pickaxe; pack/interface.pack 5576 = pickaxe0, 5577 = pickaxe3, 5579 = pickaxe1; combat.dbrow
/// weapon_pickaxe_table: 0 accurate stab, 1 aggressive stab, 2 aggressive crush, 3 defensive stab)
const COM_PICK_ACCURATE: u16 = 5576;
const COM_PICK_AGGRESSIVE: u16 = 5579;
const COM_PICK_DEFENSIVE: u16 = 5577;
/// the button for a combat-shift fighter's style (farm::shift_train), by what it wields: unarmed (`bare`), a pickaxe (a Digger's
/// worn tool, `pick`), a scimitar, or a stab sword
fn shift_style(t: crate::farm::Train, weapon: Option<u16>, bare: bool, pick: bool) -> u16 {
    use crate::farm::Train::*;
    let slash = weapon.is_some_and(|o| SCIMITARS.contains(&o));
    if pick && weapon.is_none() { return match t { Attack => COM_PICK_ACCURATE, Strength => COM_PICK_AGGRESSIVE, Defence => COM_PICK_DEFENSIVE }; }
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
    let mut s = sh.lock();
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
        let mut s = sh.lock();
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
    // a combat-shift fighter (a Fisher or Digger, farm.rs shifts) trains Attack 5, Defence 5, then the lowest; bare-handed on the unarmed tab
    let right = crate::gear::worn_index("righthand").and_then(|i| w.worn.slots.get(i).copied().flatten()).map(|(o, _)| o);
    let (bare, pick) = (right.is_none(), right.is_some_and(|o| crate::fleet::PICKAXES.contains(&o)));
    let want = if crate::farm::on_shift(name) { shift_style(crate::farm::shift_train(att, str_, def), weapon, bare, pick) } else { style_for(att, str_, def, weapon) };
    if c.style != Some(want) { out.if_button(want); c.style = Some(want); }
    let hp_now = w.stats.get(&HITPOINTS).map(|x| x.1).unwrap_or(hp);
    crate::farm::tick(name, w, out, c, hp_now, hp)
}

// ---- Combat prayers at zero drain: Protect from Melee + attack / strength / defence (docs/PRAYER.md; every number is from
// the rev-274 source) ----

/// prayer index i (0..15, skill_prayer/configs/prayers.constant order) ↔ varp %prayer<i> = 83 + i (pack/varp.pack) ↔ button
/// prayer:prayer_<name> = 5609 + i (pack/interface.pack). Every button's script runs if_close, then (when p_finduid passes:
/// not busy) p_clearpendingaction, which drops our attack (target = null): every batch re-sends OPNPC2 after its buttons
pub const PRAYER_VARP0: u16 = 83;
pub const PRAYER_BTN0: u16 = 5609;
pub const N_PRAYERS: u8 = 15;
pub const P_PROTECT_MELEE: u8 = 14;
pub const PROTECT_MELEE_BTN: u16 = PRAYER_BTN0 + P_PROTECT_MELEE as u16;
pub const VARP_PROTECT_MELEE: u16 = PRAYER_VARP0 + P_PROTECT_MELEE as u16;
pub const PROTECT_MELEE_LEVEL: u8 = 43;
/// (index, level, short name), best first (prayers.dbrow; a tier deactivates the other tiers of its kind). Attack and strength
/// multiply the roll and max hit (player_combat_stat.rs2: 105 / 110 / 115 %), recomputed by ~player_combat_stat on every
/// activate and deactivate, i.e. in processClientsIn, before our roll (processPlayers) and the npc's (processNpcs)
pub const ATTACK_PRAYERS: [(u8, u8, &str); 3] = [(11, 34, "incredible"), (5, 16, "improved"), (2, 7, "clarity")];
pub const STRENGTH_PRAYERS: [(u8, u8, &str); 3] = [(10, 31, "ultimate"), (4, 13, "superhuman"), (1, 4, "burst")];
pub const DEFENCE_PRAYERS: [(u8, u8, &str); 3] = [(9, 28, "steelskin"), (3, 10, "rockskin"), (0, 1, "thickskin")];
pub const fn bit(i: u8) -> u16 { 1 << i }
const PROTECT: u16 = bit(P_PROTECT_MELEE);
/// Protect from Magic (i 12, level 37) and from Missiles (i 13, level 40), prayers.dbrow. The engine checks an npc's hit
/// against the one for its style: melee %prayer14, ranged %prayer13, magic %prayer12 (player_combat_stat.rs2
/// check_protect_prayer). Each deactivates the other two, so a set holds at most one
const PROTECT_MAGIC: u16 = bit(12);
const PROTECT_MISSILES: u16 = bit(13);
const PROTECTS: u16 = PROTECT | PROTECT_MAGIC | PROTECT_MISSILES;

/// how an npc attacks (bots/data/npc_attack.json, from its ai scripts: bots/tools/gen-npc-combat.py)
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style { Melee, Ranged, Magic, Mixed }
/// an attackable npc: its style, attack rate (ticks) and attack seqs (the anim played in the tick its hit is checked)
#[derive(Debug, Clone, serde::Deserialize)]
pub struct NpcAttack { pub style: Style, pub rate: u64, pub seqs: Vec<u16> }
/// npc type → how it attacks, every npc with an Attack op (bots/data/npc_attack.json)
pub fn npc_attack(ntype: u16) -> Option<&'static NpcAttack> {
    static T: std::sync::OnceLock<HashMap<u16, NpcAttack>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let here = std::path::PathBuf::from("bots/data/npc_attack.json");
        let p = if here.exists() { here } else { std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/npc_attack.json")) };
        let raw: HashMap<String, NpcAttack> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        raw.into_iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect()
    }).get(&ntype)
}
/// the protect prayer against `style` at base Prayer `level`; 0 below its level, or for an npc with two styles (no one
/// protect covers it: the offensive prayers only)
pub fn protect_for(style: Style, level: u8) -> u16 {
    match style {
        Style::Melee if level >= PROTECT_MELEE_LEVEL => PROTECT,
        Style::Ranged if level >= 40 => PROTECT_MISSILES,
        Style::Magic if level >= 37 => PROTECT_MAGIC,
        _ => 0,
    }
}
fn best(level: u8, table: &[(u8, u8, &str)]) -> u16 { table.iter().find(|p| level >= p.1).map_or(0, |p| bit(p.0)) }
fn defence_bits() -> u16 { DEFENCE_PRAYERS.iter().fold(0, |m, p| m | bit(p.0)) }

/// The prayers a fighter keeps up at base Prayer `level` against an npc of `style` (None: no npc): the protect prayer for
/// that style when the level allows it (protect_for: Melee 43, Missiles 40, Magic 37) and, with `boost`, the best attack and
/// strength prayers. Without a protect, the best defence prayer too (with one every hit of that style is already 0). At
/// most 3, so a re-arm fits the server's 5 USER_EVENTs per tick (FlickCmd).
pub fn prayer_choice(level: u8, style: Option<Style>, boost: bool) -> u16 {
    let prot = style.map_or(0, |s| protect_for(s, level));
    let mut m = prot;
    if boost {
        m |= best(level, &ATTACK_PRAYERS) | best(level, &STRENGTH_PRAYERS);
        if prot == 0 { m |= best(level, &DEFENCE_PRAYERS); }
    }
    m
}
/// the prayer that stays up through a two-tick re-arm (FlickCmd::Prep): the protect prayer, else the defence prayer. Both
/// guard the npc's roll; the attack and strength prayers only matter on our swing tick, which the Prep tick avoids
pub fn anchor(mask: u16) -> u16 {
    let d = mask & defence_bits();
    let p = mask & PROTECTS;
    if p != 0 { p & p.wrapping_neg() } else { d & d.wrapping_neg() }
}
/// "protect+ultimate+incredible", "-" for none ("protect" is Protect from Melee)
pub fn prayer_names(mask: u16) -> String {
    let all = ATTACK_PRAYERS.iter().chain(STRENGTH_PRAYERS.iter()).chain(DEFENCE_PRAYERS.iter());
    let mut v: Vec<&str> = [(PROTECT, "protect"), (PROTECT_MISSILES, "protect_missiles"), (PROTECT_MAGIC, "protect_magic")]
        .iter().filter(|p| mask & p.0 != 0).map(|p| p.1).collect();
    v.extend(all.filter(|p| mask & bit(p.0) != 0).map(|p| p.2));
    if v.is_empty() { "-".into() } else { v.join("+") }
}
/// %prayer0..14 as a bit mask
pub fn prayer_mask(w: &World) -> u16 {
    (0..N_PRAYERS).filter(|i| w.varps.get(&(PRAYER_VARP0 + *i as u16)).copied().unwrap_or(0) == 1).fold(0, |m, i| m | bit(i))
}

/// The drain is a 5-tick timer (prayer.rs2 [timer,prayer_drain]), started when the first prayer goes on and cleared when the
/// last one goes off. All off + all on in one tick clears and re-sets it, with every prayer on again before the npcs and
/// players act. Re-armed every 4 frames it never fires: 0 points with the prayers always up. Sent on frame f, read at tick
/// f+1, the timer is due at f+6 (processPlayers); the re-arm sent on f+4 is read at f+5, and a tick late (f+6, in
/// processClientsIn) is still in time. 4 is one re-arm per 5-tick drain period with that one tick of slack.
pub const REFLICK_EVERY: u64 = 4;
/// frames a finished fight's set stays up untouched, waiting for the farm's next target (no buttons meanwhile)
const GRACE: u64 = 3;
/// the drain timer's interval: prayers up longer than this past their last arm may have paid a point (mode "hold")
const DRAIN_TICKS: u64 = 5;
/// the server's per-tick cap on USER_EVENT packets (ClientGameProtCategory.ts; IF_BUTTON, OPNPC, OPHELD…). The rest wait a tick
pub const MAX_USER_EVENTS: usize = 5;
/// toggles the server dropped in a row (busy: the script's p_finduid needs canAccess) before pausing them, and the pause
const MAX_DROPS: u32 = 3;
const DROP_PAUSE: u64 = 5;
/// after a point drains with attack/strength/defence up (a dropped re-arm: 3 prayers held cost 3 points / 5 ticks), keep
/// only Protect for this many frames. Points don't come back (no altar stop yet), so the boosts fall back to off, not "hold"
const BOOST_COOLDOWN: u64 = 100;
/// prayer potions, smallest dose first (obj.pack 143/141/139/2434 = 1..4 dose prayer restore)
pub const PRAYER_POTIONS: [u16; 4] = [143, 141, 139, 2434];
/// drink one below this many points, if carried (a re-arm costs 0 but needs 1 point: prayer_checks)
pub const PRAYER_LOW: u8 = 8;


/// `"flick": "off"` in the control file turns every combat prayer off for every fighter (the A/B baseline); anything else = on
pub static FLICK_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// `"flick_offense": "off"`: Protect only, no attack / strength / defence prayers (the boosts' A/B); anything else = on
pub static FLICK_OFFENSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// One batch of prayer buttons (bit masks over the 15 prayers). Each button flips its prayer, so a command only names prayers
/// in the other state. The batch is the buttons in `buttons()` order, then OPNPC2 last (`batch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlickCmd {
    None,
    /// `off` off, then `on` on (a fight starting or ending, the set changing)
    Set { off: u16, on: u16 },
    /// a one-tick re-arm of 1-2 prayers: all off (the last one clears the drain timer), all on (a fresh timer). 2k buttons
    Rearm { mask: u16 },
    /// tick 1 of a 3-prayer re-arm (2 x 3 buttons + OPNPC2 is 7, over the cap of 5): the two that aren't the anchor go off.
    /// The anchor keeps the timer running and guards the npc's roll; the tick is chosen so that no swing of ours rolls in it
    Prep { off: u16 },
    /// tick 2: the anchor off (the timer clears), then the anchor and the others on (a fresh timer). 4 buttons
    Arm { anchor: u16, on: u16 },
}
fn bits(m: u16) -> impl Iterator<Item = u8> { (0..N_PRAYERS).filter(move |i| m & bit(*i) != 0) }
impl FlickCmd {
    /// the prayer buttons, in send order
    pub fn buttons(&self) -> Vec<u16> {
        let b = |m: u16| bits(m).map(|i| PRAYER_BTN0 + i as u16).collect::<Vec<_>>();
        match *self {
            FlickCmd::None => vec![],
            FlickCmd::Set { off, on } => [b(off), b(on)].concat(),
            FlickCmd::Rearm { mask } => [b(mask), b(mask)].concat(),
            FlickCmd::Prep { off } => b(off),
            FlickCmd::Arm { anchor, on } => [b(anchor), b(anchor), b(on & !anchor)].concat(),
        }
    }
    /// the prayers on once it has run, from `on` before it
    pub fn after(&self, on: u16) -> u16 {
        match *self {
            FlickCmd::None => on,
            FlickCmd::Set { off, on: o } => (on & !off) | o,
            FlickCmd::Rearm { mask } => mask,
            FlickCmd::Prep { off } => on & !off,
            FlickCmd::Arm { on: o, .. } => o,
        }
    }
}
/// a packet of a flick batch
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pkt { Button(u16), OpNpc2(u16) }
/// the batch for `cmd`: its buttons, then OPNPC2 on our target LAST, so the attack the buttons cleared is set again in the
/// same processClientsIn and our swing (processPlayers, %action_delay) runs on time
pub fn batch(cmd: FlickCmd, attack: Option<u16>) -> Vec<Pkt> {
    let mut v: Vec<Pkt> = cmd.buttons().into_iter().map(Pkt::Button).collect();
    if let (false, Some(n)) = (v.is_empty(), attack) { v.push(Pkt::OpNpc2(n)); }
    v
}

/// one frame of what the controller sees
#[derive(Debug, Clone, Copy, Default)]
pub struct FlickIn {
    pub frame: u64,
    /// may pray: control on, 1+ point
    pub able: bool,
    /// fighting (our close target, or a melee npc attacking us)
    pub fighting: bool,
    /// no window up that the buttons' if_close would shut (trade, bank)
    pub can_toggle: bool,
    /// %prayer0..14 as of this frame
    pub on: u16,
    /// the prayers to keep up while fighting (prayer_choice)
    pub want: u16,
    /// our last swing's tick on the current target and the swing interval (from its hitsplats): Prep avoids a predicted
    /// swing tick
    pub swing: Option<(u64, u64)>,
    /// our attack anim is in this frame: we swung in this tick, so the next tick (Prep's) has no swing of ours
    pub swung_now: bool,
    /// our last swing on any npc and the interval: the swing timer runs across targets, so no swing before s + r
    pub last_any: Option<(u64, u64)>,
    /// a bury / eat op went out last frame: its p_delay makes the server drop buttons read in the next tick
    pub busy: bool,
}
fn swing_at(swing: Option<(u64, u64)>, t: u64) -> bool {
    swing.is_some_and(|(s, r)| r > 0 && t > s && t <= s + 3 * r && (t - s) % r == 0)
}
/// tick t can't hold a swing of ours: off the current target's phase, or (a new target, phase unknown) before our
/// %action_delay from the last swing on any npc runs out
fn no_swing_at(i: &FlickIn, t: u64) -> bool {
    match (i.swing, i.last_any) {
        (Some(_), _) => !swing_at(i.swing, t),
        (None, Some((s, r))) => t < s + r,
        (None, None) => false,
    }
}

/// The controller: frame in, command out. Primary path: the prayers on for the whole fight, re-armed every REFLICK_EVERY
/// frames (3 prayers: Prep + Arm on two ticks). Fallback (consistency first): a toggle that didn't land is retried only after
/// 2 frames, after MAX_DROPS in a row the buttons pause, and a point drained with boosts up keeps only Protect for
/// BOOST_COOLDOWN frames. Protect simply stays on meanwhile ("hold", 1 point / 5 ticks).
#[derive(Debug, Clone, Default)]
pub struct Flick {
    last_frame: Option<u64>,
    /// frame we last sent a full arm (Set from nothing, Rearm, Arm): the drain timer starts the tick after
    armed: Option<u64>,
    /// a batch in flight: (frame sent, the prayers it should leave on)
    pending: Option<(u64, u16)>,
    drops_run: u32, paused_until: u64, boost_off_until: u64,
    /// the frame of the last batch sent (one per frame: pre_attack runs after step in the same frame)
    sent_frame: Option<u64>,
    /// the last fighting frame and its set (the grace after a kill)
    fight: Option<(u64, u16)>,
    /// the last frame a point drained (a dropped re-arm is invisible in the varps: the drain shows it)
    drained_at: Option<u64>,
    /// the last frames step sent nothing for a reason other than "not due" (frame, why): the FLICK DRAIN line's evidence
    pub skips: VecDeque<(u64, &'static str)>,
    pub toggles: u64, pub drops: u64, pub lag: u64,
}

impl Flick {
    /// "off"; "hold" (up, but paying points: a point drained in the last 10 frames, the buttons paused, or no re-arm within
    /// the timer's interval); "flick" (up for 0 points)
    pub fn mode(&self, i: &FlickIn) -> &'static str {
        let paying = self.drained_at.is_some_and(|d| i.frame <= d + 10) || i.frame < self.paused_until
            || self.armed.is_none_or(|a| i.frame > a + DRAIN_TICKS);
        if i.on == 0 { "off" } else if paying { "hold" } else { "flick" }
    }
    /// a point drained while `on` was up: with a boost among them, fall back to Protect only for a while
    pub fn armed_at(&self) -> Option<u64> { self.armed }
    /// may the farm send a delaying op (bury, eat: p_delay drops our buttons in the tick after) on `frame`? Only when
    /// nothing is in flight and the next re-arm can't fall in the skipped frame: right after an arm, or with nothing on
    pub fn may_delay(&self, frame: u64, on: u16) -> bool {
        on == 0 || (self.pending.is_none() && self.armed.is_some_and(|a| frame + 1 < a + REFLICK_EVERY - 1))
    }
    fn skip(&mut self, frame: u64, why: &'static str) { self.skips.push_back((frame, why)); if self.skips.len() > 6 { self.skips.pop_front(); } }
    pub fn note_drain(&mut self, frame: u64, on: u16) {
        self.drained_at = Some(frame);
        if on & !PROTECTS != 0 { self.boost_off_until = frame + BOOST_COOLDOWN; }
    }
    /// farm.rs is about to send OPNPC2 on a new target: the prayers go on in the same batch, before it (the first swing can
    /// roll in the tick that attack is read). Only from a settled state (nothing in flight, no pause); takes this frame's turn
    pub fn pre_attack(&mut self, i: &FlickIn) -> FlickCmd {
        let want = if i.able && i.frame >= self.boost_off_until { i.want } else { i.want & PROTECTS };
        // flick_frame has already stepped this frame (it runs before the think): only a frame where it sent nothing. A batch
        // sent last frame (the last fight's Off) is still in flight: build on the state it leaves, since the server reads
        // ours after it (one TCP stream). Anything older is a drop for step's slow retry to sort out.
        // never on top of a batch in flight: buttons flip, and one the server dropped (busy) would invert the next
        if self.pending.is_some() { return FlickCmd::None; }
        let base = i.on;
        if !i.able || !i.can_toggle || i.frame < self.paused_until || base == want || self.sent_frame.is_some_and(|l| i.frame <= l) { return FlickCmd::None; }
        // a full re-arm when it fits (every prayer that's on off, then the set on: the timer clears and restarts). Live
        // 2026-11-26: Fen Steel's Prep landed (only Steel Skin on), the next frame was skipped (eat), and a plain diff Set
        // here turned the boosts back on without re-arming: the timer fired 3 points later
        let rearm = base != 0 && (base.count_ones() + want.count_ones()) as usize + 1 <= MAX_USER_EVENTS;
        let (off, on) = if rearm { (base, want) } else { (base & !want, want & !base) };
        if (off.count_ones() + on.count_ones()) as usize + 1 > MAX_USER_EVENTS { return FlickCmd::None; }
        let cmd = FlickCmd::Set { off, on };
        self.last_frame = Some(i.frame); self.sent_frame = Some(i.frame);
        if (base == 0 || rearm) && on != 0 { self.armed = Some(i.frame); }
        self.toggles += 1; self.pending = Some((i.frame, cmd.after(base)));
        cmd
    }
    pub fn step(&mut self, i: &FlickIn) -> FlickCmd {
        if self.last_frame.is_some_and(|l| i.frame <= l) { return FlickCmd::None; }
        if self.last_frame.is_some_and(|l| i.frame > l + 1) { self.lag += 1; }
        self.last_frame = Some(i.frame);
        if let Some((f, want)) = self.pending {
            if i.on == want { self.pending = None; self.drops_run = 0; }
            else if i.frame < f + 2 { self.skip(i.frame, "in flight"); return FlickCmd::None; }
            else {
                self.pending = None; self.drops += 1; self.drops_run += 1;
                if self.drops_run >= MAX_DROPS { self.drops_run = 0; self.paused_until = i.frame + DROP_PAUSE; self.boost_off_until = i.frame + BOOST_COOLDOWN; }
            }
        }
        if !i.can_toggle || i.frame < self.paused_until || i.busy {
            self.skip(i.frame, if !i.can_toggle { "window" } else if i.busy { "busy" } else { "paused" });
            return FlickCmd::None;
        }
        if i.able && i.fighting { self.fight = Some((i.frame, i.want)); }
        // the fight just ended (a kill): hold the set GRACE frames untouched, no buttons (a loot walk is safe). The farm's
        // next target usually comes in that time, and then nothing needs to flip for its first swing
        let grace = self.fight.filter(|(f, _)| i.able && !i.fighting && i.frame <= f + GRACE).map(|(_, w)| w);
        let mut want = if i.able && i.fighting { i.want } else { grace.unwrap_or(0) };
        if i.frame < self.boost_off_until { want &= PROTECTS; }
        let a = anchor(want);
        let cmd = if want != 0 && i.on == want {
            let due = |n: u64| self.armed.is_none_or(|a| i.frame >= a + n);
            if grace.is_some() && want.count_ones() <= 2 {
                // between fights: re-arm as usual (no OPNPC2 without a target), so the next target finds the set up
                if due(REFLICK_EVERY) { FlickCmd::Rearm { mask: want } } else { FlickCmd::None }
            } else if grace.is_some() {
                if due(REFLICK_EVERY - 1) { FlickCmd::Prep { off: want & !a } } else { FlickCmd::None }
            } else if want.count_ones() <= 2 {
                if due(REFLICK_EVERY) { FlickCmd::Rearm { mask: want } } else { FlickCmd::None }
            } else if due(REFLICK_EVERY - 1) || (due(2) && (i.swung_now || no_swing_at(i, i.frame + 1))) {
                // Prep read at armed+3 or +4, so the Arm is read by +5 with a tick of slack (the timer fires at +6): measured
                // live, a Prep forced at +4 left none and every late frame paid 1-3 points
                // read at frame+1, which isn't one of our swing ticks: the boosts are off only there. First choice: the reply
                // to the frame showing our swing (the weapon's 4+ ticks to the next); else the predictor; forced at 4
                FlickCmd::Prep { off: want & !a }
            } else { FlickCmd::None }
        } else if want.count_ones() == 3 && a != 0 && i.on == a {
            FlickCmd::Arm { anchor: a, on: want }
        } else if i.on != want {
            let (off, on) = (i.on & !want, want & !i.on);
            // more than the cap with OPNPC2: the offs first, the ons next frame
            if (off.count_ones() + on.count_ones()) as usize + 1 > MAX_USER_EVENTS {
                FlickCmd::Set { off, on: 0 }
            } else { FlickCmd::Set { off, on } }
        } else { FlickCmd::None };
        match cmd {
            FlickCmd::None => {}
            FlickCmd::Rearm { .. } | FlickCmd::Arm { .. } => self.armed = Some(i.frame),
            FlickCmd::Set { on, .. } => {
                if cmd.after(i.on) == 0 { self.armed = None; } else if i.on == 0 && on != 0 { self.armed = Some(i.frame); }
            }
            FlickCmd::Prep { .. } => {}
        }
        if cmd != FlickCmd::None { self.toggles += 1; self.pending = Some((i.frame, cmd.after(i.on))); self.sent_frame = Some(i.frame); }
        cmd
    }
}

/// per-fighter measurement for the FLICK line: one window per control setting (an A/B flips it)
#[derive(Debug, Clone, Default)]
pub struct FlickIo {
    window: Option<(bool, bool)>, f0: u64, frame: u64, in_pen: u64,
    prev_pts: Option<u8>, prev_hp: Option<u8>, prev_food: Option<u32>, prev_kills: u64,
    /// last frame's prayer mask: the drain that empties the points also turns every prayer off in the same tick
    /// (prayer.rs2 [timer,prayer_drain] → ~prayer_deactivate_all), so that frame's own mask reads 0
    prev_on: u16,
    /// prayer points (stat 5 current level) at the window's first frame: the FLICK line's "points a→b"
    pub pts0: Option<u8>,
    pub blocked: u64, pub unprotected: u64, pub hits: u64, pub drained: u64, pub dmg: u64, pub food: u64, pub kills: u64,
    /// npc nid → the anim_n we last saw (an attack is a new anim with the attack seq)
    anim_n: HashMap<u16, u32>,
    /// our swings, from our target's hitsplats (one per swing, a miss splats 0): count, damage, max, the intervals between two
    /// swings on one npc (ticks → count), boosts wanted at the swing tick and how many of those had them all on, and slow
    /// intervals (above the window's shortest) with a flick batch read in between
    pub swings: u64, pub swing_dmg: u64, pub max_hit: u8, pub intervals: std::collections::BTreeMap<u64, u64>,
    pub boost_swings: u64, pub boosted: u64, pub slow_after_batch: u64,
    /// unboosted swings that were the first on their npc; batches sent with the farm's first attack (prayers_before_attack)
    pub unboosted_first: u64, pub pre_attacks: u64,
    /// diagnostics for unboosted swings: our last batches (sent frame, what), lines to log, lines logged this window
    cmd_log: VecDeque<(u64, String)>, misses: Vec<String>, miss_logs: u32, drain_logs: u32,
    hit_frame: u64, last_swing: Option<(u64, u16)>, rate: Option<u64>, recent_iv: VecDeque<u64>,
    /// our attack anim: the seq we played in the tick of a confirmed swing (a splat on our target the tick after)
    swing_seq: Option<u16>,
    /// the last frames' (frame, prayers on, prayers wanted): the swing tick's state (its varps arrive before its PLAYER_INFO)
    ring: VecDeque<(u64, u16, u16)>,
    /// ticks at which a batch of ours was read (sent frame + 1)
    reads: VecDeque<u64>,
    targets: (Option<u16>, Option<u16>),
    /// the last non-empty set wanted (the FLICK line's "prayers")
    want: u16,
    logged: Option<Instant>, probes: u32, potion: Option<Instant>,
    /// frames fighting outside a pen (quest fights), the quest fight in progress and its last frame (its FLICK quest line)
    pub in_fight: u64, qfight: Option<QFight>, q_last: u64,
}
/// a quest fight's start: its npc, first frame and points, the set it wanted, and the window's counters then
#[derive(Debug, Clone, Copy)]
struct QFight { ntype: u16, f0: u64, pts0: u8, want: u16, blocked: u64, unprotected: u64, hits: u64, dmg: u64, food: u64 }

/// how far from us an npc of this style attacks (tiles to its south-west tile): melee 3 (Dad is size 3), ranged / magic 10
fn reach(s: Style) -> i32 { if s == Style::Melee { 3 } else { 10 } }
/// npc attacks aimed at us that this World shows and we haven't counted, each as the protect prayer its style needs (0: a
/// mixed npc): an attackable npc's attack anim (a new anim_n with one of its attack seqs), facing us or our target, in reach
fn attacks_on_me(w: &World, target: Option<u16>, seen: &mut HashMap<u16, u32>) -> Vec<u16> {
    let me = w.pid.map(|p| p + 32768);
    let mut v = vec![];
    for n in &w.npcs.list {
        let Some(a) = npc_attack(n.ntype) else { continue };
        let prev = seen.insert(n.nid, n.anim_n);
        if prev.is_some_and(|p| p != n.anim_n) && a.seqs.contains(&n.anim) && (Some(n.face) == me || Some(n.nid) == target) && w.dist(n.x, n.z) <= reach(a.style) {
            v.push(protect_for(a.style, u8::MAX));
        }
    }
    seen.retain(|nid, _| w.npcs.list.iter().any(|n| n.nid == *nid));
    v
}

/// our swings since the last call: splats on our target (or the one before: the kill's splat can come after farm.rs moved on)
/// at frame h are swings at tick h-1. Updates the swing counters and the predictor (last swing, shortest recent interval).
fn swings_seen(w: &World, io: &mut FlickIo) -> u32 {
    let mut n = 0;
    let hits: Vec<(u64, u16, u8)> = w.npc_hits.iter().copied().filter(|h| h.0 > io.hit_frame).collect();
    for (h, nid, d) in hits {
        io.hit_frame = io.hit_frame.max(h);
        if Some(nid) != io.targets.0 && Some(nid) != io.targets.1 { continue; }
        let s = h.saturating_sub(1);
        // two splats in one tick (hit2), or one within 2 ticks of our swing (someone else's, poison): not a swing of ours.
        // Melee is 4+ ticks (combat.param attackrate default 4)
        if io.last_swing.is_some_and(|(p, pn)| pn == nid && s < p + 3) { continue; }
        n += 1;
        io.swings += 1; io.swing_dmg += d as u64; io.max_hit = io.max_hit.max(d);
        if let Some(&(_, a)) = w.my_anims.iter().find(|a| a.0 == s) { io.swing_seq = Some(a); }
        if let Some(&(_, on, want)) = io.ring.iter().find(|r| r.0 == s) {
            let boosts = want & !PROTECTS;
            if boosts != 0 {
                io.boost_swings += 1;
                if on & boosts == boosts { io.boosted += 1; } else {
                    let first = io.last_swing.is_none_or(|(_, pn)| pn != nid);
                    if first { io.unboosted_first += 1; }
                    // the first 40 of a process, with the frames around it and our recent batches (where the boost went)
                    if io.miss_logs < 40 {
                        io.miss_logs += 1;
                        let ring: Vec<String> = io.ring.iter().filter(|r| r.0 + 4 >= s && r.0 <= s).map(|r| format!("f{} on {} want {}", r.0, prayer_names(r.1), prayer_names(r.2))).collect();
                        let cmds: Vec<String> = io.cmd_log.iter().map(|(f, c)| format!("f{f} {c}")).collect();
                        let anims: Vec<String> = w.my_anims.iter().filter(|a| a.0 + 6 >= s && a.0 <= h).map(|a| format!("f{} {}", a.0, a.1)).collect();
                        io.misses.push(format!("unboosted swing t{s} on npc {nid} (first {first}) splat f{h} · my anims {} (swing seq {:?}) · {} · batches {}", anims.join(" "), io.swing_seq, ring.join(", "), cmds.join(", ")));
                    }
                }
            }
        }
        if let Some((p, pn)) = io.last_swing {
            let iv = s - p;
            if pn == nid && iv <= 12 {
                *io.intervals.entry(iv).or_default() += 1;
                io.recent_iv.push_back(iv); if io.recent_iv.len() > 8 { io.recent_iv.pop_front(); }
                io.rate = io.recent_iv.iter().copied().min();
                let fastest = io.intervals.keys().next().copied().unwrap_or(iv);
                if iv > fastest && io.reads.iter().any(|&r| r > p && r <= s) { io.slow_after_batch += 1; }
            }
        }
        io.last_swing = Some((s, nid));
    }
    n
}

/// A questing Steel's fight, for flick_frame (rcarmy, every frame): the npc its quest step attacks (Do::Kill, KillAny, Fight,
/// Clear: the executor's op2), or, while the step waits (Do::Kill's "something is hitting us": auto-retaliate fights it), an
/// attackable npc on us in reach. Nothing else counts: a hop's loc op or a walk would be cut by the buttons.
pub fn quest_target(w: &World, exec: &crate::exec::Exec) -> Option<u16> {
    if let Some(n) = exec.attack_nid() { return Some(n); }
    if !exec.waiting() { return None; }
    let me = w.pid.map(|p| p + 32768);
    w.npcs.list.iter().filter(|n| Some(n.face) == me && npc_attack(n.ntype).is_some_and(|a| w.dist(n.x, n.z) <= reach(a.style)))
        .min_by_key(|n| w.dist(n.x, n.z)).map(|n| n.nid)
}

/// a target this close (tiles) counts as our fight, the walk to it included
const FIGHT_RANGE: i32 = 10;

/// every prayer that's on, off (a hot reload's handover: no process re-arms during the gap). Max 5 buttons in a tick; the
/// set is at most 3
pub fn prayers_off(w: &World, out: &mut Out, c: &DuelCtl) {
    // from the state our batch in flight leaves (buttons flip: re-flipping its offs would turn them back on)
    let on = c.flick.pending.map_or(prayer_mask(w), |(_, after)| after);
    for b in (FlickCmd::Set { off: on, on: 0 }).buttons().into_iter().take(MAX_USER_EVENTS) { out.if_button(b); }
}

/// farm.rs, right before it sends OPNPC2 on `nid`: the prayers for that fight go on in the same batch, ahead of the attack
pub fn prayers_before_attack(w: &World, out: &mut Out, c: &mut DuelCtl, nid: u16) {
    use std::sync::atomic::Ordering;
    let Some(pts) = w.stats.get(&PRAYER).map(|s| s.1) else { return };
    let ctl_on = FLICK_ON.load(Ordering::Relaxed);
    let Some(n) = w.npcs.list.iter().find(|n| n.nid == nid) else { return };
    let want = if ctl_on { prayer_choice(w.base_level(PRAYER), npc_attack(n.ntype).map(|a| a.style), FLICK_OFFENSE.load(Ordering::Relaxed)) } else { 0 };
    let i = FlickIn { frame: w.frames, able: ctl_on && pts >= 1, fighting: true, can_toggle: w.main_if.is_none(), on: prayer_mask(w), want, swing: None, swung_now: false, last_any: None, busy: false };
    let cmd = c.flick.pre_attack(&i);
    for b in cmd.buttons() { out.if_button(b); }
    if cmd != FlickCmd::None {
        let io = &mut c.flick_io;
        io.reads.push_back(w.frames + 1); io.pre_attacks += 1;
        io.cmd_log.push_back((w.frames, format!("pre {cmd:?}"))); if io.cmd_log.len() > 6 { io.cmd_log.pop_front(); }
    } else if want != 0 {
        let io = &mut c.flick_io;
        io.cmd_log.push_back((w.frames, format!("pre refused (on {})", prayer_names(prayer_mask(w))))); if io.cmd_log.len() > 6 { io.cmd_log.pop_front(); }
    }
}

/// Combat prayers for one fighter, on every read batch (rcarmy's frame branch: outside the think gates, so a fighter whose
/// farm tick is skipped still turns them off). Returns true when it queued packets (flush them).
pub fn flick_frame(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, c: &mut DuelCtl) -> bool {
    use std::sync::atomic::Ordering;
    let Some(pts) = w.stats.get(&PRAYER).map(|s| s.1) else { return false };
    let on = prayer_mask(w);
    let ctl_on = FLICK_ON.load(Ordering::Relaxed);
    let boost_on = FLICK_OFFENSE.load(Ordering::Relaxed);
    let level = w.base_level(PRAYER);
    // a new window when a control setting flips (the A/B), counters from zero
    if c.flick_io.window != Some((ctl_on, boost_on)) {
        let probes = c.flick_io.probes;
        c.flick_io = FlickIo { window: Some((ctl_on, boost_on)), f0: w.frames, frame: w.frames, probes, prev_kills: c.g_kill_n,
            hit_frame: w.npc_hits.back().map_or(0, |h| h.0), ..Default::default() };
        c.flick = Flick::default();
    }
    let io = &mut c.flick_io;
    let pen = crate::farm::in_pen(w);
    // a quest step's fight, anywhere (rcarmy sets q_target from the quest's executor: its attack's npc, or the npc on us
    // while it waits for a drop); else the farm's target from its first op on, walk included (prayers_before_attack turned
    // them on with that op)
    let quest_npc = c.q_target.and_then(|t| w.npcs.list.iter().find(|n| n.nid == t));
    let fight_npc = quest_npc.or_else(|| c.g_target.and_then(|t| w.npcs.list.iter().find(|n| n.nid == t)).filter(|n| pen && w.dist(n.x, n.z) <= FIGHT_RANGE && c.last_op.is_some()));
    let target = quest_npc.map(|n| n.nid).or(c.g_target);
    let me = w.pid.map(|p| p + 32768);
    let attacker = w.npcs.list.iter().filter(|_| pen).find_map(|n| npc_attack(n.ntype).filter(|a| Some(n.face) == me && w.dist(n.x, n.z) <= reach(a.style)));
    // the protect prayer for our target's style (npc_attack.json; melee, missiles or magic), else for the npc on us
    let style = fight_npc.and_then(|n| npc_attack(n.ntype)).or(attacker).map(|a| a.style);
    let want = if ctl_on { prayer_choice(level, style, boost_on) } else { 0 };
    // an npc on us with no target of ours (looting, burying) counts only for a protect prayer: a boosts-only set would just
    // cancel the loot walk (every button runs p_clearpendingaction) for no gain
    let fighting = fight_npc.is_some() || (attacker.is_some() && want & PROTECTS != 0);
    if target != io.targets.0 { io.targets = (target, io.targets.0); }
    // the hits checked against our prayer: the varps of this frame are what the npc saw (buttons run before npcs).
    // "unprotected" only where that npc's protect was meant to be up; below its level they're plain hits
    let atts = attacks_on_me(w, target, &mut io.anim_n);
    let att = atts.len();
    for p in atts {
        if p != 0 && on & p != 0 { io.blocked += 1 } else if p != 0 && want & p != 0 { io.unprotected += 1 } else { io.hits += 1 }
    }
    let new_frame = w.frames > io.frame;
    if new_frame {
        if pen { io.in_pen += w.frames - io.frame; } else if fighting { io.in_fight += w.frames - io.frame; }
        io.frame = w.frames;
        io.ring.push_back((w.frames, on, if fighting { want } else { 0 })); if io.ring.len() > 16 { io.ring.pop_front(); }
        io.pts0.get_or_insert(pts);
        // every point lost counts (only the drain timer takes prayer points from a fighter); the frame's own mask is 0 when
        // the drain emptied them, so the previous frame's is the one that paid
        if let Some(p) = io.prev_pts { if pts < p {
            io.drained += (p - pts) as u64; c.flick.note_drain(w.frames, on | io.prev_on);
            if io.drain_logs < 100 {
                io.drain_logs += 1;
                let cmds: Vec<String> = io.cmd_log.iter().map(|(f, c)| format!("f{f} {c}")).collect();
                io.misses.push(format!("DRAIN {} pts at f{} on {} (now {pts}) · armed {:?} · fighting {fighting} in pen {pen} window {:?} · batches {} · skips {}", p - pts, w.frames, prayer_names(on), c.flick.armed_at(), w.main_if, cmds.join(", "),
                    c.flick.skips.iter().map(|(f, y)| format!("f{f} {y}")).collect::<Vec<_>>().join(", ")));
            }
        } }
        io.prev_pts = Some(pts); io.prev_on = on;
        let hp = w.stats.get(&HITPOINTS).map(|s| s.1).unwrap_or(0);
        if let Some(p) = io.prev_hp { if hp < p && (pen || fighting) { io.dmg += (p - hp) as u64; } }
        io.prev_hp = Some(hp);
        let food = crate::quest::survive::food_count(w);
        if let Some(p) = io.prev_food { if food < p && (pen || fighting) && w.main_if.is_none() { io.food += (p - food) as u64; } }
        io.prev_food = Some(food);
        io.kills += c.g_kill_n.saturating_sub(io.prev_kills); io.prev_kills = c.g_kill_n;
    }
    if want != 0 && fighting { io.want = want; }
    let swung = swings_seen(w, io);
    let last_any = io.last_swing.map(|(s, _)| (s, io.rate.unwrap_or(4)));
    let swung_now = io.swing_seq.is_some() && w.my_anims.back().is_some_and(|a| a.0 == w.frames && Some(a.1) == io.swing_seq);
    let swing = io.last_swing.filter(|(_, n)| Some(*n) == target).map(|(s, _)| (s, io.rate.unwrap_or(4)));
    // a questing Steel's open chat outside a fight is the quest's dialog (Dad's "I'll be going now."): the buttons' if_close
    // would shut it, so nothing toggles until it closes. In a fight it's a level-up box, harmless to close (as on the farm)
    let quest_chat = c.questing && quest_npc.is_none() && w.chat.is_some();
    let i = FlickIn { frame: w.frames, able: ctl_on && pts >= 1, fighting, can_toggle: w.main_if.is_none() && !quest_chat, on, want, swing, swung_now, last_any, busy: c.g_busy_frame.is_some_and(|f| w.frames == f + 1) };
    let cmd = c.flick.step(&i);
    // OPNPC2 after the buttons on the quest's npc (the buttons also clear an auto-retaliate), else the farm's once it attacked
    let attack = quest_npc.or(fight_npc.filter(|_| c.last_op.is_some())).map(|n| n.nid);
    let pkts = batch(cmd, attack);
    for p in &pkts {
        match *p { Pkt::Button(b) => out.if_button(b), Pkt::OpNpc2(n) => out.op_npc(2, n) }
    }
    let mut sent = !pkts.is_empty();
    if cmd != FlickCmd::None { io.cmd_log.push_back((w.frames, format!("{cmd:?}"))); if io.cmd_log.len() > 6 { io.cmd_log.pop_front(); } }
    if !io.misses.is_empty() { let m: Vec<String> = io.misses.drain(..).collect(); let mut s = sh.lock(); for l in m { s.event(format!("{name}: FLICK {l}")); } }
    if sent { io.reads.push_back(w.frames + 1); if io.reads.len() > 8 { io.reads.pop_front(); } }
    // low on points with a potion in the pack: drink one (no supply yet: docs/PRAYER.md); never in a flick batch's frame (the
    // OPHELD would take one of the tick's 5 USER_EVENTs)
    if !sent && i.able && fighting && want != 0 && pts < PRAYER_LOW && io.potion.is_none_or(|t| t.elapsed().as_secs() >= 3) {
        if let Some((o, slot)) = PRAYER_POTIONS.iter().find_map(|o| w.inv.first_slot(*o).map(|s| (*o, s))) { out.op_held1(o, slot); io.potion = Some(Instant::now()); sent = true; }
    }
    let mode = if ctl_on { c.flick.mode(&i) } else { "disabled" };
    // each quest fight's own line, once its prayers are off again (or 30 frames on: a dialog kept them up): the npc, how long,
    // the prayers, points before → after, the hits checked against us and the damage taken
    if let Some(n) = quest_npc {
        let q = io.qfight.get_or_insert(QFight { ntype: n.ntype, f0: w.frames, pts0: pts, want: 0, blocked: io.blocked, unprotected: io.unprotected, hits: io.hits, dmg: io.dmg, food: io.food });
        if want != 0 { q.want = want; }
        io.q_last = w.frames;
    } else if let Some(q) = io.qfight.filter(|_| w.frames > io.q_last + GRACE && (on == 0 || w.frames > io.q_last + 30)) {
        io.qfight = None;
        sh.lock().event(format!("{name}: FLICK quest fight npc {} · {:.0} s · prayers {} (on {}) · points {}→{pts}/{level} · blocked {} · unprotected {} · hits {} · dmg {} · food {}",
            q.ntype, (io.q_last - q.f0 + 1) as f64 * 0.6, prayer_names(q.want), prayer_names(on), q.pts0, io.blocked - q.blocked, io.unprotected - q.unprotected, io.hits - q.hits, io.dmg - q.dmg, io.food - q.food));
    }
    // probe: the first 30 batches of a process, frame-exact (send frame, prayers, points, attacks, our swing and own anim)
    if (cmd != FlickCmd::None || swung > 0) && io.probes < 30 {
        io.probes += 1;
        let my = w.my_anims.back().filter(|a| a.0 == w.frames).map(|a| a.1);
        sh.lock().event(format!("{name}: FLICK probe f{} {cmd:?} on {} want {} pts {pts} att {att} swing {:?} my_anim {my:?} target {:?}",
            w.frames, prayer_names(on), prayer_names(want), io.last_swing, target));
    }
    // the status: every 5 minutes with pen time in the window, into the log and the status json
    if new_frame && (io.in_pen > 0 || io.in_fight > 0) && io.logged.is_none_or(|t| t.elapsed().as_secs() >= 300) {
        io.logged = Some(Instant::now());
        let h = (w.frames - io.f0).max(1) as f64 * 0.6 / 3600.0;
        let ph = |n: u64| (n as f64 / h).round();
        let f = &c.flick;
        let per_swing = if io.swings > 0 { io.swing_dmg as f64 / io.swings as f64 } else { 0.0 };
        let ivs = io.intervals.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join(" ");
        let pr = prayer_names(if ctl_on { io.want } else { 0 });
        let guard = if level >= PROTECT_MELEE_LEVEL { format!("blocked {} · unprotected {} · hits {}", io.blocked, io.unprotected, io.hits) } else { format!("hits {}", io.hits) };
        let line = format!("{name}: FLICK mode {mode} · prayers {pr} (on {}) · {:.0} min ({:.0}% in pen, {:.1} min in quest fights) · {guard} · points {}→{pts}/{level} · drained {} pts ({}/h) · dmg {}/h · kills {}/h · food {}/h · swings {} dmg/swing {per_swing:.2} max {} · boosted {}/{} ({} misses on a first swing, {} pre-attack) · interval {ivs} (slow after a batch {}) · toggles {} drops {} lag {}",
            prayer_names(on), h * 60.0, io.in_pen as f64 * 100.0 / (w.frames - io.f0).max(1) as f64, io.in_fight as f64 * 0.6 / 60.0, io.pts0.unwrap_or(pts), io.drained, ph(io.drained), ph(io.dmg), ph(io.kills), ph(io.food),
            io.swings, io.max_hit, io.boosted, io.boost_swings, io.unboosted_first, io.pre_attacks, io.slow_after_batch, f.toggles, f.drops, f.lag);
        let js = serde_json::json!({"mode": mode, "prayers": pr, "on": prayer_names(on), "min": (h * 60.0).round(), "in_pen_pct": (io.in_pen as f64 * 100.0 / (w.frames - io.f0).max(1) as f64).round(), "quest_fight_min": (io.in_fight as f64 * 0.6 / 6.0).round() / 10.0,
            "blocked": io.blocked, "unprotected": io.unprotected, "hits": io.hits, "drained": io.drained, "drained_h": ph(io.drained), "dmg_h": ph(io.dmg),
            "kills_h": ph(io.kills), "food_h": ph(io.food), "swings": io.swings, "swing_dmg": io.swing_dmg, "max_hit": io.max_hit,
            "intervals": io.intervals.iter().map(|(k, v)| (k.to_string(), *v)).collect::<HashMap<_, _>>(), "slow_after_batch": io.slow_after_batch,
            "boost_swings": io.boost_swings, "boosted": io.boosted, "unboosted_first": io.unboosted_first, "pre_attacks": io.pre_attacks, "toggles": f.toggles, "drops": f.drops, "lag": f.lag, "points": pts, "points_start": io.pts0.unwrap_or(pts), "level": level});
        let mut s = sh.lock();
        s.duel.flick.insert(name.to_string(), js);
        s.event(line);
    }
    sent
}

#[cfg(test)]
mod flick_tests {
    /// a combat-shift Digger wearing its pickaxe uses the pickaxe tab's buttons (the stab sword's aren't on it): accurate,
    /// aggressive stab, defensive; a sword or bare hands keep theirs
    #[test]
    fn shift_style_by_weapon() {
        use crate::farm::Train::*;
        assert_eq!([Attack, Strength, Defence].map(|t| shift_style(t, None, false, true)), [5576, 5579, 5577]);
        assert_eq!([Attack, Strength, Defence].map(|t| shift_style(t, None, true, false)), [COM_PUNCH, COM_KICK, COM_BLOCK]);
        assert_eq!(shift_style(Defence, Some(BRONZE_SWORD), false, false), COM_STAB_DEFENSIVE);
        assert_eq!(shift_style(Attack, Some(BRONZE_SWORD), false, false), COM_STAB_ACCURATE);
    }
    use super::*;
    const MELEE3: u16 = PROTECT | bit(10) | bit(11); // Prayer 43: protect + ultimate + incredible
    fn fin(frame: u64, on: u16, want: u16) -> FlickIn { FlickIn { frame, able: true, fighting: true, can_toggle: true, on, want, swing: None, swung_now: false, last_any: None, busy: false } }

    /// The server, tick by tick (World.ts order): processClientsIn reads at most MAX_USER_EVENTS of our packets (a button flips
    /// its prayer and clears our target; the activate sets the drain timer when none runs, the last deactivate clears it;
    /// OPNPC2 sets the target), then the npc's roll (every `npc_rate` ticks), then processPlayers (the drain timer fires 5
    /// ticks after it was set; with a target and %action_delay due, our swing rolls and sets the next one `rate` ticks on).
    /// The bot answers each frame; its packets arrive for the next tick. The splat of a swing at tick s shows at frame s+1.
    struct Sim { rate: u64, npc_rate: u64, drop: Option<fn(u64, &Pkt) -> bool>, predict: bool, late_every: Option<u64> }
    #[derive(Debug, Default)]
    struct Res { swings: Vec<u64>, unboosted: u64, unprotected: u64, npc_rolls: u64, drained: u64, spilled: u64, cmds: Vec<(u64, FlickCmd)>, max_batch: usize }
    impl Sim {
        fn run(&self, fl: &mut Flick, want: u16, ticks: u64) -> Res {
            let mut r = Res::default();
            // the fight's first swing after the first batch is read (tick 2)
            let (mut on, mut timer, mut target, mut delay) = (0u16, None::<u64>, true, 3u64);
            let mut queue: VecDeque<Pkt> = VecDeque::new();
            let mut held: Vec<Pkt> = vec![]; // a late frame's batch: it reaches the server a tick later
            let mut last_swing: Option<u64> = None;
            for t in 1..ticks {
                // processClientsIn
                let late_now = std::mem::take(&mut held);
                queue.extend(late_now);
                for _ in 0..MAX_USER_EVENTS {
                    let Some(p) = queue.pop_front() else { break };
                    if self.drop.is_some_and(|d| d(t, &p)) { continue; }
                    match p {
                        Pkt::Button(b) => {
                            let i = (b - PRAYER_BTN0) as u8;
                            target = false; // p_clearpendingaction
                            on ^= bit(i);
                            if on & bit(i) != 0 { if timer.is_none() { timer = Some(t); } } else if on == 0 { timer = None; }
                        }
                        Pkt::OpNpc2(_) => target = true,
                    }
                }
                if !queue.is_empty() { r.spilled += 1; }
                // processNpcs: the npc's roll checks %prayer14
                if want & PROTECT != 0 && t % self.npc_rate == 3 { r.npc_rolls += 1; if on & PROTECT == 0 { r.unprotected += 1; } }
                // processPlayers: the drain timer, then our interaction
                if let Some(c) = timer { if t >= c + 5 { r.drained += 1; timer = Some(t); fl.note_drain(t, on); } }
                if target && t >= delay {
                    r.swings.push(t); last_swing = Some(t); delay = t + self.rate;
                    let boosts = want & !PROTECT & !defence_bits();
                    if on & boosts != boosts { r.unboosted += 1; }
                }
                // frame t: the bot sees the varps of tick t and the splats of tick t-1's swing
                let swing = last_swing.filter(|s| *s < t).map(|s| (s, self.rate)).filter(|_| self.predict);
                let c = fl.step(&FlickIn { swing, swung_now: last_swing == Some(t), last_any: last_swing.filter(|s| *s < t).map(|s| (s, self.rate)).filter(|_| self.predict), ..fin(t, on, want) });
                let b = batch(c, Some(1));
                r.max_batch = r.max_batch.max(b.len());
                if c != FlickCmd::None { r.cmds.push((t, c)); }
                if self.late_every.is_some_and(|n| t % n == 0) { held.extend(b); } else { queue.extend(b); }
            }
            r
        }
    }

    #[test]
    fn prayer_choice_per_level() {
        let n = |l: u8, p: bool, b: bool| prayer_names(prayer_choice(l, p.then_some(Style::Melee), b));
        assert_eq!(n(1, true, true), "thickskin");
        assert_eq!(n(4, true, true), "burst+thickskin");
        assert_eq!(n(7, true, true), "clarity+burst+thickskin");
        assert_eq!(n(10, true, true), "clarity+burst+rockskin");
        assert_eq!(n(16, true, true), "improved+superhuman+rockskin");
        assert_eq!(n(28, true, true), "improved+superhuman+steelskin");
        assert_eq!(n(31, true, true), "improved+ultimate+steelskin");
        assert_eq!(n(34, true, true), "incredible+ultimate+steelskin");
        assert_eq!(n(42, true, true), "incredible+ultimate+steelskin", "Protect needs 43");
        assert_eq!(prayer_choice(43, Some(Style::Melee), true), MELEE3, "Protect replaces the defence prayer");
        assert_eq!(n(43, false, true), "incredible+ultimate+steelskin", "no melee npc: no Protect");
        assert_eq!(n(43, true, false), "protect", "flick_offense off: Protect only");
        assert_eq!(prayer_choice(37, Some(Style::Melee), false), 0);
        let styles = [None, Some(Style::Melee), Some(Style::Ranged), Some(Style::Magic), Some(Style::Mixed)];
        for l in 1..=99 { for p in styles { for b in [false, true] {
            let m = prayer_choice(l, p, b);
            assert!(m.count_ones() <= 3);
            assert!((m & PROTECTS).count_ones() <= 1, "one protect at most (each deactivates the others)");
        } } }
        assert_eq!(anchor(MELEE3), PROTECT);
        assert_eq!(anchor(prayer_choice(31, Some(Style::Melee), true)), bit(9));
        assert_eq!(anchor(bit(10) | bit(11)), 0);
        // the ids: varp 83 + i, button 5609 + i (Protect from Melee = 97 / 5623, the ones PRAYER.md verified)
        assert_eq!((VARP_PROTECT_MELEE, PROTECT_MELEE_BTN), (97, 5623));
    }

    #[test]
    fn every_batch_ends_with_the_attack_and_fits_one_tick() {
        let cmds = [FlickCmd::Rearm { mask: PROTECT }, FlickCmd::Rearm { mask: bit(10) | bit(11) }, FlickCmd::Prep { off: bit(10) | bit(11) },
            FlickCmd::Arm { anchor: PROTECT, on: MELEE3 }, FlickCmd::Set { off: 0, on: MELEE3 }, FlickCmd::Set { off: bit(9), on: PROTECT }];
        for c in cmds {
            let b = batch(c, Some(42));
            assert_eq!(b.last(), Some(&Pkt::OpNpc2(42)), "{c:?}: the attack goes last");
            assert!(b[..b.len() - 1].iter().all(|p| matches!(p, Pkt::Button(_))), "{c:?}");
            assert!(b.len() <= MAX_USER_EVENTS, "{c:?}: {} packets", b.len());
        }
        // Arm: the anchor off (all off: the timer clears), the anchor on (a fresh timer), then the boosts
        assert_eq!(FlickCmd::Arm { anchor: PROTECT, on: MELEE3 }.buttons(), vec![5623, 5623, 5619, 5620]);
        assert_eq!(FlickCmd::Rearm { mask: PROTECT }.buttons(), vec![5623, 5623]);
        assert_eq!(batch(FlickCmd::None, Some(42)), vec![], "no buttons, no re-attack");
        assert_eq!(batch(FlickCmd::Set { off: MELEE3, on: 0 }, None), vec![Pkt::Button(5619), Pkt::Button(5620), Pkt::Button(5623)]);
    }

    #[test]
    fn zero_drain_full_protection_and_every_swing_boosted_and_on_time() {
        // every set size, weapon speeds 4-6 (scimitar / sword 4, longsword 5, 2h 7 is past the drain period: still fine)
        for want in [PROTECT, bit(10) | bit(11), MELEE3, prayer_choice(31, Some(Style::Melee), true), prayer_choice(10, Some(Style::Melee), true)] {
            for rate in [4, 5, 6, 7] {
                let mut fl = Flick::default();
                let r = Sim { rate, npc_rate: 6, drop: None, predict: true, late_every: None }.run(&mut fl, want, 1200);
                let ctx = format!("{} rate {rate}", prayer_names(want));
                assert_eq!(r.drained, 0, "{ctx}: the drain timer never fires");
                assert_eq!(r.unprotected, 0, "{ctx}: Protect up at every npc roll ({})", r.npc_rolls);
                assert_eq!(r.unboosted, 0, "{ctx}: attack and strength up at every swing ({})", r.swings.len());
                assert!(r.swings.windows(2).all(|w| w[1] - w[0] == rate), "{ctx}: every swing at the weapon speed: {:?}", &r.swings[..10]);
                assert_eq!(r.spilled, 0, "{ctx}: no batch over the 5 per tick");
                assert!(r.max_batch <= MAX_USER_EVENTS);
                assert_eq!(fl.drops, 0);
                assert_eq!(fl.mode(&fin(1199, want, want)), "flick", "{ctx}");
                // one re-arm per drain period: no more batches than frames / 4 (+ the Preps of a 3-set)
                let arms = r.cmds.iter().filter(|(_, c)| matches!(c, FlickCmd::Rearm { .. } | FlickCmd::Arm { .. })).count() as u64;
                // (a 3-set re-arms every 3-4 frames to keep a tick of slack, still 0 points)
                let most = if want.count_ones() == 3 { 1200 / 3 } else { 1200 / REFLICK_EVERY };
                assert!(arms <= most && arms >= 1200 / (DRAIN_TICKS + 1), "{ctx}: {arms} re-arms");
            }
        }
    }

    #[test]
    fn a_batch_a_tick_late_still_costs_nothing() {
        // every 7th frame's batch reaches the server a tick late (a slow bot frame, a busy tick): the slack absorbs it
        for want in [PROTECT, bit(10) | bit(11), MELEE3, prayer_choice(31, Some(Style::Melee), true)] {
            let mut fl = Flick::default();
            let r = Sim { rate: 4, npc_rate: 6, drop: None, predict: true, late_every: Some(7) }.run(&mut fl, want, 1200);
            assert_eq!((r.drained, r.unprotected), (0, 0), "{}", prayer_names(want));
        }
    }

    #[test]
    fn our_swing_anim_alone_times_the_prep() {
        // no splat-based predictor (a new target's first swings): the attack anim in the swing's own frame is enough
        // (every melee weapon a Steel uses is 4: scimitars and swords take combat.param's default; slower weapons need the
        // predictor to dodge the forced Prep)
        for rate in [4] {
            let mut fl = Flick::default();
            let r = Sim { rate, npc_rate: 6, drop: None, predict: false, late_every: None }.run(&mut fl, MELEE3, 1200);
            assert_eq!((r.unboosted, r.drained, r.unprotected), (0, 0, 0), "rate {rate}");
            assert!(r.swings.windows(2).all(|w| w[1] - w[0] == rate));
        }
    }

    #[test]
    fn prep_lands_between_our_swings() {
        let mut fl = Flick::default();
        let r = Sim { rate: 4, npc_rate: 6, drop: None, predict: true, late_every: None }.run(&mut fl, MELEE3, 400);
        let preps: Vec<u64> = r.cmds.iter().filter(|(_, c)| matches!(c, FlickCmd::Prep { .. })).map(|(f, _)| f + 1).collect();
        assert!(preps.len() > 50);
        assert!(preps.iter().all(|t| !r.swings.contains(t)), "a Prep tick (boosts off) is never a swing tick");
    }

    #[test]
    fn hold_fallback_when_rearms_are_dropped() {
        // every re-arm dropped (busy): Protect stays on, so every npc roll is still protected, and it drains like held
        let mut fl = Flick::default();
        let drop: fn(u64, &Pkt) -> bool = |t, _| t > 2;
        let r = Sim { rate: 4, npc_rate: 6, drop: Some(drop), predict: true, late_every: None }.run(&mut fl, PROTECT, 200);
        assert_eq!(r.unprotected, 0, "the fallback keeps protection");
        assert!(r.drained >= 199 / 5 - 1, "and pays the held rate: 1 point / 5 ticks ({})", r.drained);
        assert_eq!(fl.mode(&fin(199, PROTECT, PROTECT)), "hold");
        // no storm: at most one batch every 2 frames
        assert!(r.cmds.len() <= 100, "{}", r.cmds.len());
    }

    #[test]
    fn boosts_fall_back_to_off_after_a_drain() {
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(0, 0, MELEE3)), FlickCmd::Set { off: 0, on: MELEE3 });
        fl.note_drain(3, MELEE3);
        assert_eq!(fl.step(&fin(4, MELEE3, MELEE3)), FlickCmd::Set { off: bit(10) | bit(11), on: 0 }, "Protect only");
        assert_eq!(fl.step(&fin(5, PROTECT, MELEE3)), FlickCmd::Rearm { mask: PROTECT }, "Protect keeps its zero-drain re-arm (due: armed at 0)");
        assert_eq!(fl.step(&fin(6, PROTECT, MELEE3)), FlickCmd::None);
        assert_eq!(fl.step(&fin(9, PROTECT, MELEE3)), FlickCmd::Rearm { mask: PROTECT });
        assert_eq!(fl.step(&fin(3 + BOOST_COOLDOWN, PROTECT, MELEE3)), FlickCmd::Arm { anchor: PROTECT, on: MELEE3 }, "boosts back after the cooldown (an Arm: it re-arms too)");
    }

    #[test]
    fn prayers_go_on_ahead_of_the_farms_first_attack() {
        let mut fl = Flick::default();
        let mut i = fin(5, 0, MELEE3); i.fighting = false;
        assert_eq!(fl.step(&i), FlickCmd::None, "flick_frame ran first this frame: no fight yet");
        assert_eq!(fl.pre_attack(&fin(5, 0, MELEE3)), FlickCmd::Set { off: 0, on: MELEE3 }, "the farm's first attack, same frame");
        assert_eq!(fl.step(&fin(5, 0, MELEE3)), FlickCmd::None, "it took this frame's turn");
        assert_eq!(fl.pre_attack(&fin(6, 0, MELEE3)), FlickCmd::None, "in flight, and already what we want: nothing more");
        assert_eq!(fl.step(&fin(6, MELEE3, MELEE3)), FlickCmd::None, "landed; armed at 5");
        assert_eq!(fl.step(&fin(7, MELEE3, MELEE3)), FlickCmd::None, "no swing seen, no phase known: wait for the forced frame");
        assert_eq!(fl.step(&fin(8, MELEE3, MELEE3)), FlickCmd::Prep { off: bit(10) | bit(11) }, "re-armed on schedule (armed + 3)");
        let mut i = fin(9, 0, MELEE3); i.able = false;
        assert_eq!(Flick::default().pre_attack(&i), FlickCmd::None, "control off or no points");
        // a kill, the next target within the grace: the set stays up, the farm's attack goes alone
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(0, 0, MELEE3)), FlickCmd::Set { off: 0, on: MELEE3 });
        assert_eq!(fl.step(&fin(1, MELEE3, MELEE3)), FlickCmd::None);
        let mut i = fin(2, MELEE3, MELEE3); i.fighting = false;
        assert_eq!(fl.step(&i), FlickCmd::None, "grace: no Off");
        assert_eq!(fl.pre_attack(&fin(2, MELEE3, MELEE3)), FlickCmd::None, "already up: nothing to flip for the first swing");
        assert_eq!(fl.step(&fin(4, MELEE3, MELEE3)), FlickCmd::Prep { off: bit(10) | bit(11) }, "the new fight re-arms on schedule");
        // the grace keeps re-arming; once it's over the Off goes out, and an attack while it's in flight waits a frame
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(0, 0, MELEE3)), FlickCmd::Set { off: 0, on: MELEE3 });
        assert_eq!(fl.step(&fin(1, MELEE3, MELEE3)), FlickCmd::None);
        let g = |f: u64, on: u16| { let mut i = fin(f, on, MELEE3); i.fighting = false; i };
        assert_eq!(fl.step(&g(2, MELEE3)), FlickCmd::None);
        assert_eq!(fl.step(&g(3, MELEE3)), FlickCmd::Prep { off: bit(10) | bit(11) }, "a re-arm due in the grace (no target: no OPNPC2)");
        assert_eq!(fl.step(&g(4, PROTECT)), FlickCmd::Arm { anchor: PROTECT, on: MELEE3 });
        assert_eq!(fl.step(&g(5, MELEE3)), FlickCmd::Set { off: MELEE3, on: 0 }, "the grace is over: off");
        assert_eq!(fl.pre_attack(&fin(5, MELEE3, MELEE3)), FlickCmd::None, "never on top of a batch in flight (a dropped Off would invert it)");
        assert_eq!(fl.step(&fin(6, 0, MELEE3)), FlickCmd::Set { off: 0, on: MELEE3 }, "the next frame: on");
        // the farm's OPNPC2 follows the buttons: [buttons…, attack] like every other batch
        assert!(FlickCmd::Set { off: 0, on: MELEE3 }.buttons().len() + 1 <= MAX_USER_EVENTS);
    }

    #[test]
    fn bury_and_eat_wait_for_a_safe_frame() {
        let mut fl = Flick::default();
        assert!(fl.may_delay(0, 0), "nothing on: any time");
        assert_eq!(fl.step(&fin(0, 0, MELEE3)), FlickCmd::Set { off: 0, on: MELEE3 });
        assert!(!fl.may_delay(0, MELEE3), "in flight");
        assert_eq!(fl.step(&fin(1, MELEE3, MELEE3)), FlickCmd::None);
        assert!(fl.may_delay(1, MELEE3), "right after the arm");
        assert!(!fl.may_delay(2, MELEE3), "the skipped frame 3 could hold the Prep");
        let mut i = fin(2, MELEE3, MELEE3); i.busy = true;
        assert_eq!(fl.step(&i), FlickCmd::None, "the tick after a bury: buttons would be dropped");
        assert_eq!(fl.step(&fin(4, MELEE3, MELEE3)), FlickCmd::Prep { off: bit(10) | bit(11) }, "still on schedule");
    }

    #[test]
    fn dropped_toggles_retry_slowly_and_pause() {
        // the server drops every On (busy): retry only 2 frames later, and pause after MAX_DROPS in a row
        let mut fl = Flick::default();
        let sends: Vec<u64> = (0..30u64).filter(|f| fl.step(&fin(*f, 0, PROTECT)) != FlickCmd::None).collect();
        assert_eq!(sends[..3], [0, 2, 4], "a retry waits a frame for the varp");
        assert_eq!(sends[3], 6 + DROP_PAUSE, "three drops in a row: {DROP_PAUSE} frames' pause");
        assert!(fl.drops >= 3);
    }

    #[test]
    fn off_when_the_fight_ends_and_nothing_while_a_window_is_up() {
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(0, 0, MELEE3)), FlickCmd::Set { off: 0, on: MELEE3 });
        assert_eq!(fl.step(&fin(1, MELEE3, MELEE3)), FlickCmd::None);
        assert_eq!(fl.step(&fin(4, MELEE3, MELEE3)), FlickCmd::Prep { off: bit(10) | bit(11) });
        assert_eq!(fl.step(&fin(5, PROTECT, MELEE3)), FlickCmd::Arm { anchor: PROTECT, on: MELEE3 });
        for f in 6..=7 { let mut i = fin(f, MELEE3, MELEE3); i.fighting = false; assert_eq!(fl.step(&i), FlickCmd::None, "grace {f}"); }
        let mut i = fin(8, MELEE3, MELEE3); i.fighting = false;
        assert_eq!(fl.step(&i), FlickCmd::Prep { off: bit(10) | bit(11) }, "grace: the re-arm goes on");
        let mut i = fin(9, PROTECT, MELEE3); i.fighting = false;
        assert_eq!(fl.step(&i), FlickCmd::Set { off: PROTECT, on: 0 }, "off once the grace is over");
        let mut i = fin(10, 0, MELEE3); i.fighting = false;
        assert_eq!(fl.step(&i), FlickCmd::None);
        let mut i = fin(11, 0, MELEE3); i.can_toggle = false;
        assert_eq!(fl.step(&i), FlickCmd::None, "a trade or bank window: the buttons' if_close would shut it");
        let mut i = fin(12, 0, MELEE3); i.able = false;
        assert_eq!(fl.step(&i), FlickCmd::None, "no points or control off: never on");
        let mut i = fin(13, PROTECT | bit(4), MELEE3); i.able = false;
        assert_eq!(fl.step(&i), FlickCmd::Set { off: PROTECT | bit(4), on: 0 }, "control off turns every prayer off, ones we didn't set too");
        // a lower tier left on (by hand): swapped for the best one
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(0, bit(4), MELEE3)), FlickCmd::Set { off: bit(4), on: MELEE3 });
    }

    #[test]
    fn once_per_frame_and_lag_counted() {
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(10, 0, PROTECT)), FlickCmd::Set { off: 0, on: PROTECT });
        assert_eq!(fl.step(&fin(10, 0, PROTECT)), FlickCmd::None, "a second read batch in the same frame sends nothing");
        assert_eq!(fl.step(&fin(13, PROTECT, PROTECT)), FlickCmd::None);
        assert_eq!(fl.lag, 1, "frames 11-12 came in one batch");
        assert_eq!(fl.step(&fin(14, PROTECT, PROTECT)), FlickCmd::Rearm { mask: PROTECT });
    }

    #[test]
    fn swings_come_from_our_targets_splats() {
        let mut w = World::default();
        let mut io = FlickIo { targets: (Some(5), Some(4)), ..Default::default() };
        // swings at ticks 10, 14, 18 on npc 5 (splats at 11, 15, 19); another fighter's npc 9 is ignored; a hit2 splat in
        // the same frame is one swing
        w.npc_hits = [(11, 5, 3), (12, 9, 7), (15, 5, 0), (15, 5, 2), (19, 5, 8)].into_iter().collect();
        io.ring = [(10, MELEE3, MELEE3), (14, PROTECT, MELEE3), (18, MELEE3, MELEE3)].into_iter().collect();
        io.reads = [16].into_iter().collect();
        assert_eq!(swings_seen(&w, &mut io), 3);
        assert_eq!((io.swings, io.swing_dmg, io.max_hit), (3, 11, 8));
        assert_eq!(io.intervals.get(&4), Some(&2));
        assert_eq!((io.boosted, io.boost_swings), (2, 3), "the tick-14 swing had the boosts off");
        assert_eq!(io.last_swing, Some((18, 5)));
        assert_eq!(swings_seen(&w, &mut io), 0, "each splat once");
        w.npc_hits.push_back((25, 5, 1));
        swings_seen(&w, &mut io);
        assert_eq!(io.slow_after_batch, 0, "the read at 16 is outside 18..24");
        io.reads.push_back(27);
        w.npc_hits.push_back((31, 5, 1));
        swings_seen(&w, &mut io);
        assert_eq!(io.slow_after_batch, 1, "a 6-tick interval with a batch read inside it");
    }

    #[test]
    fn attacks_count_only_our_npcs_new_attack_anims() {
        let mut w = World::default();
        w.pid = Some(7); w.me.pos = Some((3112, 9836, 0));
        let giant = |nid, x, anim, anim_n, face| rs_proto::npc::Npc { nid, ntype: 117, x, z: 9836, anim, anim_n, face };
        let mut seen = HashMap::new();
        w.npcs.list = vec![giant(1, 3113, 128, 4, 7 + 32768), giant(2, 3114, 128, 9, 0xffff)];
        assert_eq!(attacks_on_me(&w, Some(1), &mut seen), Vec::<u16>::new(), "first sight: no baseline");
        w.npcs.list = vec![giant(1, 3113, 128, 5, 7 + 32768), giant(2, 3114, 128, 10, 0xffff)];
        assert_eq!(attacks_on_me(&w, Some(1), &mut seen), vec![PROTECT], "ours attacked; the other giant faces someone else");
        w.npcs.list = vec![giant(1, 3113, 129, 6, 7 + 32768)];
        assert_eq!(attacks_on_me(&w, Some(1), &mut seen), Vec::<u16>::new(), "a block anim (our hit) is not an attack");
        assert!(!seen.contains_key(&2), "npcs out of view are forgotten");
    }

    /// bots/data/npc_attack.json (gen-npc-combat.py, from the npcs' ai scripts): the pens' and Troll Stronghold's npcs
    #[test]
    fn npc_styles_from_content() {
        let a = |t: u16| npc_attack(t).map(|a| (a.style, a.rate, a.seqs.clone()));
        assert_eq!(a(117), Some((Style::Melee, 6, vec![128])), "hill giant: giant_attack");
        assert_eq!(a(122), Some((Style::Melee, 4, vec![164])), "hobgoblin: combat.param's default rate");
        assert_eq!(a(1125), Some((Style::Melee, 8, vec![284, 1158])), "Dad: troll_attack and his troll_treetrunk_attack knockback");
        for g in [1115, 1116, 1117] { assert_eq!(a(g).map(|x| (x.0, x.1)), Some((Style::Melee, 4)), "troll general {g}"); }
        for t in [1128, 1126] { assert_eq!(a(t).map(|x| x.0), Some(Style::Melee), "Twig asleep and awake ({t})"); }
        assert_eq!(a(1130).map(|x| x.0), Some(Style::Ranged), "Death Plateau's rock throwers (death_troll_thrower.rs2)");
        assert_eq!(a(174).map(|x| x.0), Some(Style::Magic), "young dark wizard (water strike)");
        assert_eq!(npc_attack(0xfffe).map(|a| a.style), None);
        // the protect for each style, by level
        assert_eq!(prayer_names(prayer_choice(40, Some(Style::Ranged), true)), "protect_missiles+incredible+ultimate");
        assert_eq!(prayer_names(prayer_choice(39, Some(Style::Ranged), true)), "incredible+ultimate+steelskin", "Missiles needs 40");
        assert_eq!(prayer_names(prayer_choice(37, Some(Style::Magic), true)), "protect_magic+incredible+ultimate");
        assert_eq!(prayer_names(prayer_choice(99, Some(Style::Mixed), true)), "incredible+ultimate+steelskin", "two styles: no protect, the offensive set");
        assert_eq!(anchor(prayer_choice(40, Some(Style::Ranged), true)), PROTECT_MISSILES, "the protect anchors the 3-prayer re-arm");
        assert_eq!(FlickCmd::Rearm { mask: PROTECT_MAGIC }.buttons(), vec![5621, 5621]);
    }

    /// What one frame of flick_frame sent: IF_BUTTON and OPNPC2 are both 2-byte bodies (opcode + nid / com), decoded with
    /// the same ISAAC stream the Out encodes with
    fn sent(isaac: &mut rs_proto::isaac::Isaac, out: &mut Out) -> Vec<Pkt> {
        let b = std::mem::take(&mut out.buf);
        b.chunks(3).map(|c| {
            let op = c[0].wrapping_sub(isaac.next_int() as u8);
            let v = u16::from_be_bytes([c[1], c[2]]);
            if op == rs_proto::prot::client::IF_BUTTON { Pkt::Button(v) } else { assert_eq!(op, rs_proto::prot::client::OPNPC2, "only buttons and attacks"); Pkt::OpNpc2(v) }
        }).collect()
    }

    /// The user, 2026-11-26: "the quest combat isn't flicking". A quest Fight (Dad, Troll Stronghold) runs the same controller:
    /// the executor's attack is the target, the batches are the farm's (buttons, then OPNPC2 on Dad), the drain timer never
    /// fires, the spec sends no buttons of its own, nothing toggles while the quest's dialog is open, and the fight's end
    /// turns every prayer off.
    #[test]
    fn a_quest_fight_drives_the_flick_controller() {
        use crate::exec::{Action, Cond, Exec};
        let sh = Arc::new(Mutex::new(Shared::default()));
        let seed = [0i32, 0, 0, 0];
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&seed));
        let mut dec = rs_proto::isaac::Isaac::new(&seed);
        let mut c = DuelCtl { questing: true, ..Default::default() };
        let mut w = World::default();
        w.pid = Some(7); w.me.pos = Some((2911, 3611, 0));
        assert!(!crate::farm::in_pen(&w), "the troll arena is no farm pen");
        w.stats.insert(PRAYER, (crate::world::xp_for_level(43), 43));
        let dad = rs_proto::npc::Npc { nid: 30, ntype: crate::quest::troll::DAD, x: 2911, z: 3612, anim: 0, anim_n: 0, face: 7 + 32768 };
        w.npcs.list = vec![dad.clone()];
        // the quest's executor: its attack on Dad (Do::Fight's OpNpc resolves to a nid; OpNpcId is the same op)
        let mut exec = Exec::new(Arc::new(Default::default()), Arc::new(Default::default()));
        exec.set(vec![Action::OpNpcId { op: 2, nid: 30, until: Cond::ChatOpen, timeout: 300 }]);
        let mut xo = Out::new(rs_proto::isaac::Isaac::new(&seed));
        exec.tick(&w, &mut xo);
        assert_eq!(quest_target(&w, &exec), Some(30));
        // the server: buttons flip their varp (read in the next tick); the drain timer starts on the first prayer on, clears
        // on the last off, and fires 5 ticks after it was set
        let (mut on, mut timer, mut drained, mut batches) = (0u16, None::<u64>, 0, 0);
        let mut frame = |w: &mut World, c: &mut DuelCtl, exec: &Exec, on: &mut u16| -> Vec<Pkt> {
            w.frames += 1;
            for i in 0..N_PRAYERS { w.varps.insert(PRAYER_VARP0 + i as u16, ((*on >> i) & 1) as i32); }
            c.q_target = if c.questing { quest_target(w, exec) } else { None };
            flick_frame("Ned Steel", w, &mut out, &sh, c);
            sent(&mut dec, &mut out)
        };
        let mut serve = |t: u64, pkts: &[Pkt], on: &mut u16, timer: &mut Option<u64>, drained: &mut u32| {
            for p in pkts { if let Pkt::Button(b) = *p {
                let i = (b - PRAYER_BTN0) as u8;
                *on ^= bit(i);
                if *on & bit(i) != 0 { if timer.is_none() { *timer = Some(t); } } else if *on == 0 { *timer = None; }
            } }
            if let Some(c0) = *timer { if t >= c0 + 5 { *drained += 1; *timer = Some(t); } }
        };
        for f in 1..=60u64 {
            let p = frame(&mut w, &mut c, &exec, &mut on);
            if f == 1 { assert_eq!(p, vec![Pkt::Button(5619), Pkt::Button(5620), Pkt::Button(5623), Pkt::OpNpc2(30)], "protect + ultimate + incredible, then the attack"); }
            if !p.is_empty() {
                batches += 1;
                assert_eq!(p.last(), Some(&Pkt::OpNpc2(30)), "frame {f}: every batch re-attacks Dad last: {p:?}");
                assert!(p.len() <= MAX_USER_EVENTS);
            }
            serve(f + 1, &p, &mut on, &mut timer, &mut drained);
            if f > 1 { assert!(on & PROTECT != 0, "frame {f}: Protect from Melee up at every tick of the fight"); }
        }
        assert_eq!(drained, 0, "zero drain");
        assert!((26..=32).contains(&batches), "a 3-prayer re-arm (Prep + Arm) every 4 frames ({batches})");
        assert_eq!(c.flick.drops, 0);
        // Dad gives up: the quest's dialog opens ("I'll be going now."), the executor moves on. No button while it's open
        exec.set(vec![]);
        w.chat = Some(4882);
        w.npcs.list[0].face = 0xffff;
        for f in 61..=66 { let p = frame(&mut w, &mut c, &exec, &mut on); assert_eq!(p, vec![], "frame {f}: the buttons' if_close would shut the dialog"); serve(f + 1, &p, &mut on, &mut timer, &mut drained); }
        // the dialog closes: every prayer off, no attack
        w.chat = None;
        let p = frame(&mut w, &mut c, &exec, &mut on);
        assert!(!p.is_empty() && p.iter().all(|x| matches!(x, Pkt::Button(_))), "off, without OPNPC2: {p:?}");
        serve(68, &p, &mut on, &mut timer, &mut drained);
        assert_eq!(on, 0, "leaving the fight turns everything off");
        for f in 68..=75 { let p = frame(&mut w, &mut c, &exec, &mut on); assert_eq!(p, vec![], "frame {f}: nothing more"); }
        let ev: Vec<String> = sh.lock().events.iter().cloned().collect();
        let line = ev.iter().find(|l| l.contains("FLICK quest fight npc 1125")).unwrap_or_else(|| panic!("the fight's line: {ev:?}"));
        assert!(line.contains("points 43→43/43") && line.contains("prayers protect+incredible+ultimate"), "{line}");
    }

    /// A quest step that isn't a fight (a hop's loc op, a walk) is never a target, even with an npc on us (the buttons'
    /// p_clearpendingaction would cut the op); a Wait with an npc on us is (Do::Kill's auto-retaliate)
    #[test]
    fn quest_target_only_for_attacks_and_waits() {
        use crate::exec::{Action, Cond, Exec};
        let mut w = World::default();
        w.pid = Some(7); w.me.pos = Some((2831, 10086, 2));
        w.npcs.list = vec![rs_proto::npc::Npc { nid: 9, ntype: crate::quest::troll::GENERAL, x: 2832, z: 10086, anim: 0, anim_n: 0, face: 7 + 32768 }];
        let mut e = Exec::new(Arc::new(Default::default()), Arc::new(Default::default()));
        let mut o = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        assert_eq!(quest_target(&w, &e), None, "idle");
        e.set(vec![Action::OpLoc { op: 1, id: 1, x: 2840, z: 10090, until: Cond::Msg("never"), timeout: 30, resend: 3 }]);
        e.tick(&w, &mut o);
        assert_eq!(quest_target(&w, &e), None, "a loc op with a general on us: not a fight");
        e.set(vec![Action::Wait { until: Cond::Msg("never"), timeout: 8 }]);
        e.tick(&w, &mut o);
        assert_eq!(quest_target(&w, &e), Some(9), "waiting with a general on us: auto-retaliate fights it");
        e.set(vec![Action::OpNpcId { op: 1, nid: 9, until: Cond::ChatOpen, timeout: 30 }]);
        e.tick(&w, &mut o);
        assert_eq!(quest_target(&w, &e), None, "talking is no attack");
    }

    /// the FLICK counter reads the real points (stat 5's current level) every frame: a drop counts whatever the frame's mask,
    /// including the last point, whose fire also turns every prayer off in the same tick (~prayer_deactivate_all)
    #[test]
    fn drained_counts_every_point_lost_even_the_one_that_empties_them() {
        let sh = Arc::new(Mutex::new(Shared::default()));
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        let mut c = DuelCtl::default();
        let mut w = World::default();
        w.me.pos = Some((3200, 3200, 0));
        let base = crate::world::xp_for_level(37);
        let frame = |w: &mut World, c: &mut DuelCtl, out: &mut Out, pts: u8, on: u16| {
            w.frames += 1;
            w.stats.insert(PRAYER, (base, pts));
            for i in 0..N_PRAYERS { w.varps.insert(PRAYER_VARP0 + i as u16, ((on >> i) & 1) as i32); }
            flick_frame("T", w, out, &sh, c);
        };
        frame(&mut w, &mut c, &mut out, 3, bit(9) | bit(10) | bit(11));
        frame(&mut w, &mut c, &mut out, 3, bit(9) | bit(10) | bit(11));
        frame(&mut w, &mut c, &mut out, 2, bit(9) | bit(10) | bit(11));
        assert_eq!(c.flick_io.drained, 1);
        frame(&mut w, &mut c, &mut out, 0, 0); // 2 points in one fire, and the prayers off with them
        assert_eq!(c.flick_io.drained, 3, "the drain to 0 counts: the previous frame's prayers paid it");
        frame(&mut w, &mut c, &mut out, 37, 0); // the altar
        assert_eq!((c.flick_io.drained, c.flick_io.pts0), (3, Some(3)), "a refill is no drain; the window started on 3");
    }

    /// Fen Steel, 2026-11-26: the Prep landed (anchor only), step skipped the Arm's frame (an eat), and the farm's first attack
    /// on a new target came next. Its Set must be a full re-arm (anchor off, anchor + boosts on), not just the boosts back on
    #[test]
    fn pre_attack_from_a_landed_prep_re_arms() {
        let def3 = bit(9) | bit(10) | bit(11); // steelskin + ultimate + incredible (anchor: steelskin)
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(0, 0, def3)), FlickCmd::Set { off: 0, on: def3 });
        assert_eq!(fl.step(&fin(1, def3, def3)), FlickCmd::None);
        assert_eq!(fl.step(&fin(3, def3, def3)), FlickCmd::Prep { off: bit(10) | bit(11) });
        assert_eq!(fl.step(&FlickIn { busy: true, ..fin(4, bit(9), def3) }), FlickCmd::None, "the eat's frame");
        assert_eq!(fl.skips.back(), Some(&(4, "busy")));
        let cmd = fl.pre_attack(&fin(4, bit(9), def3));
        assert_eq!(cmd, FlickCmd::Set { off: bit(9), on: def3 }, "steelskin off (all off: the timer clears), all three on");
        assert_eq!(batch(cmd, Some(1)).len(), MAX_USER_EVENTS, "4 buttons + OPNPC2");
        assert_eq!(fl.armed_at(), Some(4), "a fresh timer");
        assert_eq!(fl.step(&fin(5, def3, def3)), FlickCmd::None, "landed; next re-arm on schedule from 4");
        assert_eq!(fl.step(&fin(7, def3, def3)), FlickCmd::Prep { off: bit(10) | bit(11) });
    }
}
