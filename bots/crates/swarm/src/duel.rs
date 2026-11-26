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
            "pray": self.prayer.get(k).map(|p| p.0).unwrap_or(0), "pray_gained": self.prayer.get(k).map(|p| p.0.saturating_sub(p.1)).unwrap_or(0)})).collect();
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
    pub g_wait: Option<Instant>, pub g_follow: Option<Instant>, pub g_op_seq: u64,
    pub g_loot_tile: Option<(i32, i32)>, pub g_bad_tiles: Vec<((i32, i32), Instant)>,
    /// Prayer (farm.rs bones): our target's last tile (the npc has left the list by the time we see it gone), our
    /// confirmed kills' tiles and when, the bones we picked up and still owe a bury (only those are buried: a Steel
    /// can hold Demon Slayer's bones), the held count last think, and the last bone pickup / bury op
    pub g_target_at: Option<(i32, i32)>, pub g_kills: Vec<((i32, i32), Instant)>,
    pub g_bones_owed: u32, pub g_bones_held: u32, pub g_bone_take: Option<Instant>, pub g_bury: Option<Instant>, pub g_buried: u32,
    /// kills confirmed by farm.rs (its kill check), for the FLICK line's kills per hour
    pub g_kill_n: u64,
    /// Protect from Melee (flick_frame, docs/PRAYER.md)
    pub flick: Flick, pub flick_io: FlickIo,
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

// ---- Protect from Melee (docs/PRAYER.md: every number below is from the rev-274 source) ----

/// prayer:prayer_protectfrommelee (content pack/interface.pack 5623). Its script toggles %prayer14 and runs
/// p_clearpendingaction, which drops our attack (target = null): every toggle batch re-sends OPNPC2 after the buttons
pub const PROTECT_MELEE_BTN: u16 = 5623;
/// %prayer14 (pack/varp.pack 97, transmit=yes): written in the tick the button ran, before that tick's PLAYER_INFO
pub const VARP_PROTECT_MELEE: u16 = 97;
pub const PROTECT_MELEE_LEVEL: u8 = 43;
/// The drain is a 5-tick timer (prayer.rs2 [timer,prayer_drain]), started when the first prayer goes on and cleared when the
/// last one goes off. Off + on in one batch clears and re-sets it with no tick unprotected (both buttons run in
/// processClientsIn, before the npcs). Re-armed every 4 frames, it never fires: 0 points with the prayer always up.
/// Sent on frame f, read at tick f+1, the timer is due at f+6 (processPlayers); the re-arm sent on f+4 is read at f+5, and a
/// tick late (f+6, processClientsIn) is still in time.
pub const REFLICK_EVERY: u64 = 4;
/// the drain timer's interval: a prayer up longer than this past its last arm may have paid a point (mode "hold")
const DRAIN_TICKS: u64 = 5;
/// toggles the server dropped in a row (busy: the script's p_finduid needs canAccess) before pausing them, and the pause
const MAX_DROPS: u32 = 3;
const DROP_PAUSE: u64 = 5;
/// prayer potions, smallest dose first (obj.pack 143/141/139/2434 = 1..4 dose prayer restore)
pub const PRAYER_POTIONS: [u16; 4] = [143, 141, 139, 2434];
/// drink one below this many points, if carried (a re-arm costs 0 but needs 1 point: prayer_checks)
pub const PRAYER_LOW: u8 = 8;

/// a melee npc we protect against: its attack seq (npc_default_attack plays it in the tick the hit is checked) and attack rate
pub struct MeleeNpc { pub ntype: u16, pub attack_seq: u16, pub rate: u64 }
/// giant (npc.pack 117; all.npc attackrate 6, giant_attack = seq.pack 128), hobgoblin_unarmed (122; no attackrate param, so
/// combat.param's default 4; hobgoblin_attackunarmed = seq 164)
pub const MELEE_NPCS: [MeleeNpc; 2] = [MeleeNpc { ntype: 117, attack_seq: 128, rate: 6 }, MeleeNpc { ntype: 122, attack_seq: 164, rate: 4 }];
pub fn melee_npc(ntype: u16) -> Option<&'static MeleeNpc> { MELEE_NPCS.iter().find(|m| m.ntype == ntype) }

/// `"flick": "off"` in the control file turns it off for every fighter (the A/B baseline); anything else = on
pub static FLICK_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlickCmd { None, On, Off, /** off + on in one batch: re-arms the drain timer */ Rearm }

/// one frame of what the controller sees
#[derive(Debug, Clone, Copy, Default)]
pub struct FlickIn {
    pub frame: u64,
    /// may pray: control on, base Prayer 43+, 1+ point
    pub able: bool,
    /// fighting a melee npc (our close target, or one attacking us)
    pub fighting: bool,
    /// no window up that the button's if_close would shut (trade, bank)
    pub can_toggle: bool,
    /// %prayer14 as of this frame
    pub on: bool,
}

/// The controller: frame in, command out. Primary path: on for the whole fight, re-armed every REFLICK_EVERY frames.
/// Fallback (consistency first): a toggle that didn't land is retried only after 2 frames, and after MAX_DROPS in a row the
/// buttons pause; the prayer simply stays on meanwhile ("hold", drains 1 point / 5 ticks).
#[derive(Debug, Clone, Default)]
pub struct Flick {
    last_frame: Option<u64>,
    /// frame we last sent an On / Rearm (the drain timer starts the tick after)
    armed: Option<u64>,
    /// a toggle in flight: (frame sent, the varp it should give)
    pending: Option<(u64, bool)>,
    drops_run: u32, paused_until: u64,
    /// the last frame a point drained (a dropped re-arm is invisible in the varp, which stays 1: the drain shows it)
    drained_at: Option<u64>,
    pub toggles: u64, pub drops: u64, pub lag: u64,
}

impl Flick {
    /// "off"; "hold" (up, but paying points: a point drained in the last 10 frames, the buttons paused, or no re-arm within
    /// the timer's interval); "flick" (up for 0 points)
    pub fn mode(&self, i: &FlickIn) -> &'static str {
        let paying = self.drained_at.is_some_and(|d| i.frame <= d + 10) || i.frame < self.paused_until
            || self.armed.is_none_or(|a| i.frame > a + DRAIN_TICKS);
        if !i.on { "off" } else if paying { "hold" } else { "flick" }
    }
    pub fn note_drain(&mut self, frame: u64) { self.drained_at = Some(frame); }
    pub fn step(&mut self, i: &FlickIn) -> FlickCmd {
        if self.last_frame.is_some_and(|l| i.frame <= l) { return FlickCmd::None; }
        if self.last_frame.is_some_and(|l| i.frame > l + 1) { self.lag += 1; }
        self.last_frame = Some(i.frame);
        if let Some((f, want)) = self.pending {
            if i.on == want { self.pending = None; self.drops_run = 0; }
            else if i.frame < f + 2 { return FlickCmd::None; }
            else {
                self.pending = None; self.drops += 1; self.drops_run += 1;
                if self.drops_run >= MAX_DROPS { self.drops_run = 0; self.paused_until = i.frame + DROP_PAUSE; }
            }
        }
        if !i.can_toggle || i.frame < self.paused_until { return FlickCmd::None; }
        let cmd = match (i.able && i.fighting, i.on) {
            (true, false) => FlickCmd::On,
            (true, true) if self.armed.is_none_or(|a| i.frame >= a + REFLICK_EVERY) => FlickCmd::Rearm,
            (false, true) => FlickCmd::Off,
            _ => FlickCmd::None,
        };
        match cmd {
            FlickCmd::On | FlickCmd::Rearm => { self.armed = Some(i.frame); self.pending = Some((i.frame, true)); }
            FlickCmd::Off => { self.armed = None; self.pending = Some((i.frame, false)); }
            FlickCmd::None => {}
        }
        if cmd != FlickCmd::None { self.toggles += 1; }
        cmd
    }
}

/// per-fighter measurement for the FLICK line: one window per control setting (an A/B flips it)
#[derive(Debug, Clone, Default)]
pub struct FlickIo {
    window_on: Option<bool>, f0: u64, frame: u64, in_pen: u64,
    prev_pts: Option<u8>, prev_hp: Option<u8>, prev_food: Option<u32>, prev_kills: u64,
    pub blocked: u64, pub unprotected: u64, pub drained: u64, pub dmg: u64, pub food: u64, pub kills: u64,
    /// npc nid → the anim_n we last saw (an attack is a new anim with the attack seq)
    anim_n: HashMap<u16, u32>,
    logged: Option<Instant>, probes: u32, potion: Option<Instant>,
}

/// npc attacks aimed at us that this World shows and we haven't counted: a melee npc's attack anim (new anim_n), facing us
/// or our target, within 2 tiles (a giant is size 2)
fn attacks_on_me(w: &World, target: Option<u16>, seen: &mut HashMap<u16, u32>) -> u32 {
    let me = w.pid.map(|p| p + 32768);
    let mut n_att = 0;
    for n in &w.npcs.list {
        let Some(m) = melee_npc(n.ntype) else { continue };
        let prev = seen.insert(n.nid, n.anim_n);
        if prev.is_some_and(|p| p != n.anim_n) && n.anim == m.attack_seq && (Some(n.face) == me || Some(n.nid) == target) && w.dist(n.x, n.z) <= 2 { n_att += 1; }
    }
    seen.retain(|nid, _| w.npcs.list.iter().any(|n| n.nid == *nid));
    n_att
}

/// Protect from Melee for one fighter, on every read batch (rcarmy's frame branch: outside the think gates, so a fighter
/// whose farm tick is skipped still turns it off). Returns true when it queued packets (flush them).
pub fn flick_frame(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, c: &mut DuelCtl) -> bool {
    use std::sync::atomic::Ordering;
    let Some(pts) = w.stats.get(&PRAYER).map(|s| s.1) else { return false };
    let on = w.varps.get(&VARP_PROTECT_MELEE).copied().unwrap_or(0) == 1;
    let ctl_on = FLICK_ON.load(Ordering::Relaxed);
    let level_ok = w.base_level(PRAYER) >= PROTECT_MELEE_LEVEL;
    if !level_ok && !on { return false; }
    let io = &mut c.flick_io;
    // a new window when the control setting flips (the A/B), counters from zero
    if io.window_on != Some(ctl_on) {
        *io = FlickIo { window_on: Some(ctl_on), f0: w.frames, frame: w.frames, probes: io.probes, ..Default::default() };
        c.flick = Flick::default();
        let io = &mut c.flick_io;
        io.prev_kills = c.g_kill_n;
    }
    let io = &mut c.flick_io;
    let fight_npc = c.g_target.and_then(|t| w.npcs.list.iter().find(|n| n.nid == t)).filter(|n| melee_npc(n.ntype).is_some() && w.dist(n.x, n.z) <= 3);
    let pen = crate::farm::in_pen(w);
    let me = w.pid.map(|p| p + 32768);
    let attacker = pen && w.npcs.list.iter().any(|n| melee_npc(n.ntype).is_some() && Some(n.face) == me && w.dist(n.x, n.z) <= 2);
    let fighting = pen && (fight_npc.is_some() || attacker);
    // the hits checked against our prayer: %prayer14 of this frame is what the npc saw (buttons run before npcs)
    let att = attacks_on_me(w, c.g_target, &mut io.anim_n);
    if on { io.blocked += att as u64 } else { io.unprotected += att as u64 }
    let new_frame = w.frames > io.frame;
    if new_frame {
        if pen { io.in_pen += w.frames - io.frame; }
        io.frame = w.frames;
        if let Some(p) = io.prev_pts { if pts < p && on { io.drained += (p - pts) as u64; c.flick.note_drain(w.frames); } }
        io.prev_pts = Some(pts);
        let hp = w.stats.get(&HITPOINTS).map(|s| s.1).unwrap_or(0);
        if let Some(p) = io.prev_hp { if hp < p && pen { io.dmg += (p - hp) as u64; } }
        io.prev_hp = Some(hp);
        let food = crate::quest::survive::food_count(w);
        if let Some(p) = io.prev_food { if food < p && pen && w.main_if.is_none() { io.food += (p - food) as u64; } }
        io.prev_food = Some(food);
        io.kills += c.g_kill_n.saturating_sub(io.prev_kills); io.prev_kills = c.g_kill_n;
    }
    let i = FlickIn { frame: w.frames, able: ctl_on && level_ok && pts >= 1, fighting, can_toggle: w.main_if.is_none(), on };
    let cmd = c.flick.step(&i);
    let mut sent = false;
    match cmd {
        FlickCmd::On | FlickCmd::Off => { out.if_button(PROTECT_MELEE_BTN); sent = true; }
        FlickCmd::Rearm => { out.if_button(PROTECT_MELEE_BTN); out.if_button(PROTECT_MELEE_BTN); sent = true; }
        FlickCmd::None => {}
    }
    // the button cleared our attack: re-send it in the same batch (read in the same tick, after the buttons)
    if sent { if let (Some(n), true) = (fight_npc, c.last_op.is_some()) { out.op_npc(2, n.nid); } }
    // low on points with a potion in the pack: drink one (no supply yet: docs/PRAYER.md)
    if i.able && fighting && pts < PRAYER_LOW && io.potion.is_none_or(|t| t.elapsed().as_secs() >= 3) {
        if let Some((o, slot)) = PRAYER_POTIONS.iter().find_map(|o| w.inv.first_slot(*o).map(|s| (*o, s))) { out.op_held1(o, slot); io.potion = Some(Instant::now()); sent = true; }
    }
    let mode = if ctl_on { c.flick.mode(&i) } else { "disabled" };
    // probe: the first 30 toggles of a process, frame-exact (send frame, varp, points, attacks this frame)
    if cmd != FlickCmd::None && io.probes < 30 {
        io.probes += 1;
        sh.lock().unwrap().event(format!("{name}: FLICK probe f{} {cmd:?} varp {} pts {pts} att {att} fighting {fighting} target {:?}", w.frames, on as u8, c.g_target));
    }
    // the status: every 5 minutes with pen time in the window, into the log and the status json
    if new_frame && io.in_pen > 0 && io.logged.is_none_or(|t| t.elapsed().as_secs() >= 300) {
        io.logged = Some(Instant::now());
        let h = (w.frames - io.f0).max(1) as f64 * 0.6 / 3600.0;
        let ph = |n: u64| (n as f64 / h).round();
        let f = &c.flick;
        let line = format!("{name}: FLICK mode {mode} · {:.0} min ({:.0}% in pen) · blocked {} · unprotected {} · drained {} pts ({}/h) · dmg {}/h · kills {}/h · food {}/h · toggles {} drops {} lag {}",
            h * 60.0, io.in_pen as f64 * 100.0 / (w.frames - io.f0).max(1) as f64, io.blocked, io.unprotected, io.drained, ph(io.drained), ph(io.dmg), ph(io.kills), ph(io.food), f.toggles, f.drops, f.lag);
        let js = serde_json::json!({"mode": mode, "min": (h * 60.0).round(), "in_pen_pct": (io.in_pen as f64 * 100.0 / (w.frames - io.f0).max(1) as f64).round(),
            "blocked": io.blocked, "unprotected": io.unprotected, "drained": io.drained, "drained_h": ph(io.drained), "dmg_h": ph(io.dmg),
            "kills_h": ph(io.kills), "food_h": ph(io.food), "toggles": f.toggles, "drops": f.drops, "lag": f.lag, "points": pts});
        let mut s = sh.lock().unwrap();
        s.duel.flick.insert(name.to_string(), js);
        s.event(line);
    }
    sent
}

#[cfg(test)]
mod flick_tests {
    use super::*;
    fn fin(frame: u64, on: bool) -> FlickIn { FlickIn { frame, able: true, fighting: true, can_toggle: true, on } }
    /// run frames start..end against a server model: a button sent on frame f is read at tick f+1 (applied before that tick's
    /// npcs and its PLAYER_INFO), the drain timer re-arms on each activation and fires 5 ticks later. Returns (ticks
    /// protected, points drained, commands)
    fn sim(fl: &mut Flick, frames: std::ops::Range<u64>, drop_every: Option<u64>) -> (u64, u64, Vec<(u64, FlickCmd)>) {
        let (mut on, mut timer, mut drained, mut prot, mut sent): (bool, Option<u64>, u64, u64, Option<(u64, FlickCmd)>) = (false, None, 0, 0, None);
        let mut cmds = vec![];
        for t in frames {
            // tick t: processClientsIn reads last frame's packets
            if let Some((f, c)) = sent.take() {
                let dropped = drop_every.is_some_and(|d| f % d == 0);
                if !dropped {
                    match c {
                        FlickCmd::On | FlickCmd::Off => { on = !on; timer = if on { Some(t) } else { None }; }
                        FlickCmd::Rearm => { timer = Some(t); } // off clears, on sets it again: same tick
                        FlickCmd::None => {}
                    }
                }
            }
            if on { prot += 1; }
            // processPlayers: the drain timer
            if let Some(c) = timer { if t >= c + 5 { drained += 1; timer = Some(t); } }
            // frame t arrives: the bot answers
            let c = fl.step(&fin(t, on));
            if c != FlickCmd::None { sent = Some((t, c)); cmds.push((t, c)); }
        }
        (prot, drained, cmds)
    }

    #[test]
    fn rearm_every_four_frames_protects_every_tick_for_zero_points() {
        let mut fl = Flick::default();
        let (prot, drained, cmds) = sim(&mut fl, 0..600, None);
        assert_eq!(cmds[0], (0, FlickCmd::On));
        assert_eq!(prot, 599, "every tick after the first read is protected");
        assert_eq!(drained, 0, "the drain timer never fires");
        // re-armed exactly every REFLICK_EVERY frames: on frame 0, then 4, 8, ...
        assert!(cmds.iter().skip(1).all(|(f, c)| *c == FlickCmd::Rearm && f % REFLICK_EVERY == 0), "{:?}", &cmds[..5]);
    }

    #[test]
    fn a_rearm_read_one_tick_late_is_still_in_time() {
        // the timer set at tick a fires in processPlayers of a+5; a re-arm read in processClientsIn of a+5 resets it first
        let mut timer = 1u64; // armed at tick 1 (sent frame 0)
        let rearm_read = 0 + REFLICK_EVERY + 1 + 1; // sent frame 4, read a tick late at 6
        assert!(rearm_read <= timer + DRAIN_TICKS, "re-arm at tick {rearm_read} before the timer's tick {}", timer + DRAIN_TICKS);
        timer = rearm_read; let _ = timer;
    }

    #[test]
    fn hold_fallback_when_rearms_are_dropped() {
        // every re-arm dropped (busy): the prayer stays on, so every hit is still protected, and it drains like held
        let mut fl = Flick::default();
        let (prot, drained, cmds) = sim_drop_rearms(&mut fl, 0..200);
        assert_eq!(prot, 199, "the fallback keeps protection");
        assert_eq!(drained, 199 / 5, "and pays the held rate: 1 point / 5 ticks");
        assert_eq!(fl.mode(&fin(199, true)), "hold", "the drain shows the dropped re-arms");
        // no storm: re-arms stay on their 4-frame schedule (1 On + 49 re-arms over 200 frames)
        assert_eq!(cmds, 1 + 199 / REFLICK_EVERY as usize);
        let mut ok = Flick::default();
        let _ = sim(&mut ok, 0..200, None);
        assert_eq!(ok.mode(&fin(199, true)), "flick");
    }
    /// sim, but the server drops every re-arm (the first On lands); drains are reported back like flick_frame does
    fn sim_drop_rearms(fl: &mut Flick, frames: std::ops::Range<u64>) -> (u64, u64, usize) {
        let (mut on, mut timer, mut drained, mut prot, mut sent, mut cmds) = (false, None::<u64>, 0u64, 0u64, None::<FlickCmd>, 0usize);
        for t in frames {
            if sent.take() == Some(FlickCmd::On) { on = true; timer = Some(t); }
            if on { prot += 1; }
            if let Some(c) = timer { if t >= c + 5 { drained += 1; timer = Some(t); fl.note_drain(t); } }
            let c = fl.step(&fin(t, on));
            if c != FlickCmd::None { sent = Some(c); cmds += 1; }
        }
        (prot, drained, cmds)
    }

    #[test]
    fn dropped_toggles_retry_slowly_and_pause() {
        // the server drops every On (busy): retry only 2 frames later, and pause after MAX_DROPS in a row
        let mut fl = Flick::default();
        let sends: Vec<u64> = (0..30u64).filter(|f| fl.step(&fin(*f, false)) == FlickCmd::On).collect();
        assert_eq!(sends[..3], [0, 2, 4], "a retry waits a frame for the varp");
        assert_eq!(sends[3], 6 + DROP_PAUSE, "three drops in a row: {DROP_PAUSE} frames' pause");
        assert!(fl.drops >= 3);
    }

    #[test]
    fn off_when_the_fight_ends_and_nothing_while_a_window_is_up() {
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(0, false)), FlickCmd::On);
        assert_eq!(fl.step(&fin(1, true)), FlickCmd::None);
        let mut i = fin(2, true); i.fighting = false;
        assert_eq!(fl.step(&i), FlickCmd::Off);
        let mut i = fin(3, false); i.fighting = false;
        assert_eq!(fl.step(&i), FlickCmd::None);
        let mut i = fin(4, false); i.can_toggle = false;
        assert_eq!(fl.step(&i), FlickCmd::None, "a trade or bank window: the button's if_close would shut it");
        let mut i = fin(5, false); i.able = false;
        assert_eq!(fl.step(&i), FlickCmd::None, "no points, below 43, or control off: never on");
        let mut i = fin(6, true); i.able = false;
        assert_eq!(fl.step(&i), FlickCmd::Off, "control off (the A/B baseline) turns it off");
    }

    #[test]
    fn once_per_frame_and_lag_counted() {
        let mut fl = Flick::default();
        assert_eq!(fl.step(&fin(10, false)), FlickCmd::On);
        assert_eq!(fl.step(&fin(10, false)), FlickCmd::None, "a second read batch in the same frame sends nothing");
        assert_eq!(fl.step(&fin(13, true)), FlickCmd::None);
        assert_eq!(fl.lag, 1, "frames 11-12 came in one batch");
        assert_eq!(fl.step(&fin(14, true)), FlickCmd::Rearm);
    }

    #[test]
    fn attacks_count_only_our_npcs_new_attack_anims() {
        let mut w = World::default();
        w.pid = Some(7); w.me.pos = Some((3112, 9836, 0));
        let giant = |nid, x, anim, anim_n, face| rs_proto::npc::Npc { nid, ntype: 117, x, z: 9836, anim, anim_n, face };
        let mut seen = HashMap::new();
        w.npcs.list = vec![giant(1, 3113, 128, 4, 7 + 32768), giant(2, 3114, 128, 9, 0xffff)];
        assert_eq!(attacks_on_me(&w, Some(1), &mut seen), 0, "first sight: no baseline");
        w.npcs.list = vec![giant(1, 3113, 128, 5, 7 + 32768), giant(2, 3114, 128, 10, 0xffff)];
        assert_eq!(attacks_on_me(&w, Some(1), &mut seen), 1, "ours attacked; the other giant faces someone else");
        w.npcs.list = vec![giant(1, 3113, 129, 6, 7 + 32768)];
        assert_eq!(attacks_on_me(&w, Some(1), &mut seen), 0, "a block anim (our hit) is not an attack");
        assert!(!seen.contains_key(&2), "npcs out of view are forgotten");
        assert_eq!(melee_npc(117).map(|m| m.rate), Some(6));
        assert_eq!(melee_npc(122).map(|m| m.rate), Some(4));
    }
}
