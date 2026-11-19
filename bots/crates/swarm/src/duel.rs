//! Combat family ("<Given> Steel", docs/COMBAT.md): melee training by dueling each other in the Duel Arena.
//! Both duelists are reset to full stats after every duel (content minigames/game_duelarena/scripts/
//! duel_arena_finish.rs2 `~duel_reset_all` → `~stat_reset_all`), so fighting to the death costs no food and no items.
//! Defence was never trained (user decision 2026-11-15); since 2026-11-18 it trails attack/strength by `DEF_LAG` (docs/COMBAT.md
//! training plan: duels are the only method that scales, Defence there costs the partner ~30% accuracy). No armour.
//!
//! Flow (duel_arena.rs2): both send OPPLAYER1 (challenge) at once → the second op opens duel_select_type for both →
//! both click accept → duel_confirm → both accept → teleported into a fight arena, 4-tick countdown → OPPLAYER2
//! ("Fight") until one dies → both teleported to the lobby with full stats; the winner gets the duel_win screen.
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::army::Shared;
use crate::net::Out;
use crate::world::World;

pub const FAMILY: &str = "Steel";
pub const DEFAULT_COUNT: usize = 20;

// pack/interface.pack
pub const IF_DUEL_SELECT: u16 = 6575;
pub const COM_DUEL_SELECT_ACCEPT: u16 = 6674;
/// rule toggle: both duelists start on adjacent tiles (duel_arena_start.rs2), so no walking before the first hit
pub const COM_DUEL_NO_MOVEMENT: u16 = 6722;
pub const IF_DUEL_CONFIRM: u16 = 6412;
pub const COM_DUEL_CONFIRM_ACCEPT: u16 = 6520;
pub const IF_DUEL_WIN: u16 = 6733;
/// "Dueling with: <name>" on the rule screen: who the server actually paired us with
const COM_DUEL_OTHERPLAYER: u16 = 6671;
// combat tab style buttons (skill_combat/scripts/player/player_attackstyles.rs2; style table configs/combat.dbrow):
// stab swords: 0 accurate (attack), 1 aggressive (strength); slash (scimitars): 0 accurate, 1 aggressive
const COM_STAB_ACCURATE: u16 = 2282;
const COM_STAB_AGGRESSIVE: u16 = 2285;
const COM_HACK_ACCURATE: u16 = 2429;
const COM_HACK_AGGRESSIVE: u16 = 2432;
// pack/obj.pack
pub const BRONZE_SWORD: u16 = 1277;
pub const WOODEN_SHIELD: u16 = 1171;
const SCIMITARS: [u16; 4] = [1321, 1323, 1325, 1329];
/// one-handed weapons best first by strength bonus (max hit is what speeds kills; skill_combat/configs/melee/*.obj):
/// mithril scimitar/sword, steel scimitar 14, steel sword 12, iron scimitar 9, iron sword 7, bronze scimitar 6, bronze sword 5,
/// iron dagger 4 (stab +5: a wash with the bronze sword, so only a fallback), bronze dagger 3. Longswords hit slower.
pub const WEAPONS: [u16; 11] = [1329, 1285, 1325, 1281, 1323, 1279, 1321, BRONZE_SWORD, 1207, 1203, 1205];
fn rank(o: u16) -> Option<usize> { WEAPONS.iter().position(|&x| x == o) }

const ATTACK: u8 = 0;
const DEFENCE: u8 = 1;
const STRENGTH: u8 = 2;
const HITPOINTS: u8 = 3;

/// The duel challenge area (duelarena.dbrow duel_arena_zones: 0_52_50_0_3 .. 0_53_51_1_61)
pub fn in_duel_area(w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| l == 0 && (3328..=3393).contains(&x) && (3203..=3325).contains(&z)) }
/// One of the three plain fight arenas (duel_arena_fight_zones)
const ARENAS: [(i32, i32, i32, i32); 3] = [(3333, 3244, 3357, 3258), (3364, 3225, 3388, 3239), (3333, 3206, 3357, 3220)];
pub fn in_fight_arena(w: &World) -> bool { arena_middle(w).is_some() }
/// the middle tile of the fight arena we stand in
fn arena_middle(w: &World) -> Option<(i32, i32)> {
    let (x, z, l) = w.pos()?;
    if l != 0 { return None; }
    ARENAS.iter().find(|&&(x0, z0, x1, z1)| (x0..=x1).contains(&x) && (z0..=z1).contains(&z)).map(|&(x0, z0, x1, z1)| ((x0 + x1) / 2, (z0 + z1) / 2))
}
/// Post-duel teleport zone, right next to the arenas: where duelists wait and challenge
pub const LOBBY: (i32, i32) = (3365, 3272);

pub fn names() -> Vec<String> { crate::army::GIVEN.iter().take(DEFAULT_COUNT).map(|g| format!("{g} {FAMILY}")).collect() }

/// Fleet-wide duel bookkeeping (in Shared)
#[derive(Default)]
pub struct DuelBoard {
    /// waiting in the lobby, unpaired: name → last seen ready (entries expire)
    pub ready: HashMap<String, Instant>,
    /// name → (partner, paired at); always both ways
    pub pairs: HashMap<String, (String, Instant)>,
    /// finished duels: (winner, loser, setup s, fight s)
    pub done: VecDeque<(String, String, f32, f32)>,
    pub duels: u64,
    /// name → (attack, strength, defence, hitpoints levels, total combat xp)
    pub stats: HashMap<String, (u8, u8, u8, u8, u64)>,
    /// combat xp when this process first saw each duelist: gains are measured from here (a new account's
    /// starting xp is not a gain)
    pub base: HashMap<String, u64>,
    /// (epoch s, combat xp gained by all duelists) every ~10 s
    pub samples: VecDeque<(u64, u64)>,
    /// guard pack: the guard everyone hits (nid, last seen), and body talismans picked up
    pub guard_target: Option<(u16, Instant)>,
    pub talismans: u64,
    /// guard pack: the shared moment for the first attack on a new target (all on one tick)
    pub attack_at: Option<Instant>,
    /// guard pack: kills (a shared target that vanished), recent kill times, current hitpoints per fighter
    pub kills: u64,
    pub kill_times: VecDeque<Instant>,
    pub hp_now: HashMap<String, u8>,
    /// guards some bot couldn't reach ("I can't reach that"): nid → when; skipped by the pack for 2 min
    pub unreachable: HashMap<u16, Instant>,
}

impl DuelBoard {
    fn partner(&self, name: &str) -> Option<String> { self.pairs.get(name).map(|p| p.0.clone()) }
    fn unpair(&mut self, name: &str) {
        if let Some((p, _)) = self.pairs.remove(name) { if self.pairs.get(&p).is_some_and(|q| q.0 == name) { self.pairs.remove(&p); } }
    }
    /// mark `name` ready; pair it with the ready duelist closest in level (a lopsided duel ends fast, wasting the setup)
    fn ready(&mut self, name: &str, lvl: u32) -> Option<String> {
        if let Some(p) = self.partner(name) { return Some(p); }
        self.ready.insert(name.to_string(), Instant::now());
        self.ready.retain(|_, t| t.elapsed().as_secs() < 5);
        let lv = |n: &str, s: &HashMap<String, (u8, u8, u8, u8, u64)>| s.get(n).map(|x| x.0 as u32 + x.1 as u32 + x.3 as u32).unwrap_or(0);
        let best = self.ready.keys().filter(|n| n.as_str() != name && !self.pairs.contains_key(*n))
            .min_by_key(|n| (lv(n, &self.stats) as i64 - lvl as i64).abs()).cloned()?;
        let now = Instant::now();
        self.ready.remove(name); self.ready.remove(&best);
        self.pairs.insert(name.to_string(), (best.clone(), now));
        self.pairs.insert(best.clone(), (name.to_string(), now));
        Some(best)
    }
    pub fn xp_rate(&self, secs: u64) -> f64 {
        let Some(&(t1, x1)) = self.samples.back() else { return 0.0 };
        let Some(&(t0, x0)) = self.samples.iter().find(|(t, _)| t1.saturating_sub(*t) <= secs) else { return 0.0 };
        if t1 <= t0 { 0.0 } else { (x1.saturating_sub(x0)) as f64 * 3600.0 / (t1 - t0) as f64 }
    }
    pub fn json(&self) -> serde_json::Value {
        let n = self.done.len().max(1) as f32;
        let mut bots: Vec<_> = self.stats.iter().map(|(k, v)| serde_json::json!({"name": k, "att": v.0, "str": v.1, "def": v.2, "hp": v.3, "xp": v.4,
            "hp_now": self.hp_now.get(k).copied().unwrap_or(v.3), "gained": v.4.saturating_sub(self.base.get(k).copied().unwrap_or(v.4))})).collect();
        bots.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        // fleet combat xp per minute, last 30 minutes (from the 10 s samples)
        let at = |t: u64| self.samples.iter().rev().find(|(ts, _)| *ts <= t).map(|s| s.1);
        let now = self.samples.back().map(|s| s.0).unwrap_or(0);
        let per_min: Vec<u64> = (0..30u64).rev().map(|i| match (at(now.saturating_sub((i + 1) * 60)), at(now.saturating_sub(i * 60))) { (Some(a), Some(b)) => b.saturating_sub(a), _ => 0 }).collect();
        let kills_10m = self.kill_times.iter().filter(|t| t.elapsed().as_secs() < 600).count();
        serde_json::json!({
            "duels": self.duels, "pairs": self.pairs.len() / 2,
            "mode": if crate::farm::on() { "farm" } else if crate::guards::on() { "guards" } else { "duel" }, "talismans": self.talismans,
            "avg_setup_s": self.done.iter().map(|d| d.2).sum::<f32>() / n, "avg_fight_s": self.done.iter().map(|d| d.3).sum::<f32>() / n,
            "xph_fleet_10m": self.xp_rate(600).round(), "xph_fleet_60m": self.xp_rate(3600).round(),
            "kills": self.kills, "kills_10m": kills_10m, "target": self.guard_target.map(|t| t.0),
            "xp_per_min_30": per_min,
            "bots": bots,
        })
    }
}

/// varp `dueloptions` (configs/duelarena.varp, transmit=yes; id from pack/varp.pack) and its `^no_movement` bit
const VARP_DUELOPTIONS: u16 = 286;
const DUEL_NO_MOVEMENT_BIT: u32 = 1;

/// Per-bot duel state (lives in the session loop)
#[derive(Default)]
pub struct DuelCtl {
    pub last_op: Option<Instant>,
    last_btn: Option<Instant>,
    /// combat xp total when we last saw it change, and when
    pub xp_seen: (u64, Option<Instant>),
    style: Option<u16>,
    paired_at: Option<Instant>,
    fight_at: Option<Instant>,
    /// who we're fighting (the pair is gone by the time the winner reports: the loser may unpair first)
    opponent: Option<String>,
    was_fighting: bool,
    msg_seq: u64,
    /// the rule screen we already toggled "No movement" on (by partner + time): toggle once per window
    rules_set: Option<Instant>,
    /// last time a duel window (rules / confirm) was open
    window_at: Option<Instant>,
    /// opponent unknown in the arena (a hot reload wipes pairings): adjacent duelists tried so far
    guess_n: usize,
    /// last walk toward the arena middle (unstick)
    last_walk: Option<Instant>,
    /// the duel_win screen opened since the last fight
    won: bool,
    select_at: Option<Instant>,
    select_logged: bool,
    first_window: Option<Instant>,
    repairs: u32,
    n_select: u32,
    n_toggle: u32,
    confirm_at: Option<Instant>,
    // guard pack (guards.rs)
    pub g_close: Option<Instant>, pub g_eat: Option<Instant>, pub g_loot: Option<Instant>, pub g_walk: Option<Instant>,
    pub g_tal: u32, pub g_target: Option<u16>,
    pub g_wait: Option<Instant>, pub g_follow: Option<Instant>, pub g_op_seq: u64,
    pub g_loot_tile: Option<(i32, i32)>, pub g_bad_tiles: Vec<((i32, i32), Instant)>,
}

/// who the duel screen says we're dueling ("Dueling with: Ada Steel")
fn window_opponent(w: &World) -> Option<String> {
    w.texts.get(&COM_DUEL_OTHERPLAYER).and_then(|t| t.strip_prefix("Dueling with: ")).map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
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

/// Drive a duelist. Returns true while it owns the bot (in the duel area); false = let the planner walk it there.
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
const COM_STAB_DEFENSIVE: u16 = 2284;
const COM_HACK_DEFENSIVE: u16 = 2430;
/// train the lower of attack/strength (strength on ties: max hit is what speeds kills), and defence once it trails
/// that by more than DEF_LAG
fn style_for(att: u8, str_: u8, def: u8, weapon: Option<u16>) -> u16 {
    let slash = weapon.is_some_and(|o| SCIMITARS.contains(&o));
    if def.saturating_add(DEF_LAG) < att.min(str_) { return if slash { COM_HACK_DEFENSIVE } else { COM_STAB_DEFENSIVE }; }
    match (str_ <= att, slash) { (true, false) => COM_STAB_AGGRESSIVE, (false, false) => COM_STAB_ACCURATE, (true, true) => COM_HACK_AGGRESSIVE, (false, true) => COM_HACK_ACCURATE }
}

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
        let now = crate::army::epoch();
        if s.duel.samples.back().is_none_or(|b| now >= b.0 + 10) {
            let tot = s.duel.stats.iter().map(|(n, v)| v.4.saturating_sub(s.duel.base.get(n).copied().unwrap_or(v.4))).sum();
            s.duel.samples.push_back((now, tot));
            while s.duel.samples.len() > 400 { s.duel.samples.pop_front(); }
        }
    }
    if xp != c.xp_seen.0 { c.xp_seen = (xp, Some(Instant::now())); }
    // farm mode (farm.rs): finish a running duel first, then each fighter works its own npc in its Lumbridge pen
    if crate::farm::on() && !in_fight_arena(w) {
        sh.lock().unwrap().duel.unpair(name);
        crate::guards::hold_off(name);
        let weapon = wield(w, out, c);
        let want = style_for(att, str_, def, weapon);
        if c.style != Some(want) { out.if_button(want); c.style = Some(want); }
        let hp_now = w.stats.get(&HITPOINTS).map(|x| x.1).unwrap_or(hp);
        return crate::farm::tick(name, w, out, c, hp_now, hp);
    }
    // guard pack mode (guards.rs): finish a running duel first, then fight guards at the Falador camp
    if crate::guards::on() && !in_fight_arena(w) {
        sh.lock().unwrap().duel.unpair(name);
        let weapon = wield(w, out, c);
        let want = style_for(att, str_, def, weapon);
        if c.style != Some(want) { out.if_button(want); c.style = Some(want); }
        let hp_now = w.stats.get(&HITPOINTS).map(|x| x.1).unwrap_or(hp);
        if !crate::guards::in_camp(w) && w.main_if.is_none() { crate::guards::travel_tick(name, w, out, sh, c); }
        else { crate::guards::hold_off(name); c.g_follow = None; }
        return crate::guards::tick(name, w, out, sh, c, hp_now, hp);
    }
    if !in_duel_area(w) { sh.lock().unwrap().duel.unpair(name); return false; }
    let throttle = |t: &Option<Instant>, ms: u128| t.is_none_or(|t| t.elapsed().as_millis() >= ms);

    let weapon = wield(w, out, c);

    // the winner's "You are victorious!" screen
    if w.main_if == Some(IF_DUEL_WIN) { c.won = true; if throttle(&c.last_btn, 600) { out.close_modal(); c.last_btn = Some(Instant::now()); } return true; }

    let fighting = in_fight_arena(w);
    if fighting {
        if !c.was_fighting { c.fight_at = Some(Instant::now()); c.was_fighting = true; c.style = None; }
        if c.opponent.is_none() { c.opponent = window_opponent(w).or_else(|| sh.lock().unwrap().duel.partner(name)); }
        // train the lower of attack/strength (strength on ties: max hit is what speeds kills); never defence
        let want = style_for(att, str_, def, weapon);
        if c.style != Some(want) { out.if_button(want); c.style = Some(want); }
        // keep attacking: re-send "Fight" when nothing happened for a while (countdown, a dropped op)
        // the opponent from the duel screen, not the board: a stale board entry must never leave a duel unfought
        let pid = c.opponent.as_ref().and_then(|p| sh.lock().unwrap().live.get(p).and_then(|l| l.pid));
        let quiet = c.xp_seen.1.is_none_or(|t| t.elapsed().as_millis() > 3600) && w.hurt_at.is_none_or(|t| t.elapsed().as_millis() > 3600);
        // unstuck: nothing landed either way for 6 s (opponent out of sight, a duel with movement allowed, or the
        // opponent unknown after a hot reload): walk to the arena middle, where both sides of a pair meet (user idea,
        // 2026-11-15). In a no-movement duel the walk is refused by the server and costs nothing.
        let stuck = c.xp_seen.1.is_none_or(|t| t.elapsed().as_secs() >= 6) && w.hurt_at.is_none_or(|t| t.elapsed().as_secs() >= 6)
            && c.fight_at.is_some_and(|t| t.elapsed().as_secs() >= 6);
        if stuck && throttle(&c.last_walk, 4000) {
            if let Some((mx, mz)) = arena_middle(w) { if w.dist(mx, mz) > 2 { out.move_click(mx, mz, true); c.last_walk = Some(Instant::now()); } }
        }
        if let Some(pid) = pid { if quiet && throttle(&c.last_op, 1200) { out.op_player(2, pid); c.last_op = Some(Instant::now()); } }
        else if quiet && throttle(&c.last_op, 2400) {
            // nobody known (a hot reload wiped the pairing; the window text is gone): try the duelists next to us in
            // turn ("You can only attack your opponent!" from the wrong one is harmless).
            let s = sh.lock().unwrap();
            let me = w.pos();
            let mut near: Vec<(i32, u16)> = s.roster.iter().filter(|m| m.job == crate::army::Job::Duelist && m.name != name)
                .filter_map(|m| s.live.get(&m.name)).filter(|l| l.online)
                .filter_map(|l| l.pos.zip(me).map(|((x, z, _), (mx, mz, _))| (x - mx).abs().max((z - mz).abs())).filter(|d| *d <= 3).zip(l.pid))
                .collect();
            near.sort();
            if !near.is_empty() { out.op_player(2, near[c.guess_n % near.len()].1); c.guess_n += 1; c.last_op = Some(Instant::now()); }
        }
        return true;
    }
    if c.was_fighting {
        // back in the lobby: the duel is over (both sides reset to full stats)
        c.was_fighting = false;
        // (the kill message is one of 11 random lines in pvp_combat.rs2: only the winner's duel_win screen is reliable)
        let won = std::mem::take(&mut c.won) || w.msg_since(c.msg_seq, "You have defeated");
        let mut s = sh.lock().unwrap();
        if won {
            let loser = c.opponent.take().unwrap_or_default();
            let setup = match (c.paired_at, c.fight_at) { (Some(p), Some(f)) => f.duration_since(p).as_secs_f32(), _ => 0.0 };
            let to_win = match (c.paired_at, c.first_window) { (Some(p), Some(f)) => f.duration_since(p).as_secs_f32(), _ => -1.0 };
            let fight = c.fight_at.map(|f| f.elapsed().as_secs_f32()).unwrap_or(0.0);
            s.duel.duels += 1;
            s.duel.done.push_back((name.to_string(), loser.clone(), setup, fight));
            while s.duel.done.len() > 50 { s.duel.done.pop_front(); }
            s.event(format!("DUEL {name} beat {loser}: setup {setup:.1} s (first window {to_win:.1} s, re-pairs {}, rule screens {}, toggles {}, confirm at {:.1} s) · fight {fight:.1} s · {name} att {att} str {str_} hp {hp}", c.repairs, c.n_select, c.n_toggle, match (c.paired_at, c.confirm_at) { (Some(p), Some(f)) => f.duration_since(p).as_secs_f32(), _ => -1.0 }));
        }
        s.duel.unpair(name);
        c.first_window = None; c.repairs = 0; c.n_select = 0; c.n_toggle = 0; c.confirm_at = None;
        c.paired_at = None; c.fight_at = None; c.msg_seq = w.msg_seq; c.opponent = None; c.window_at = None;
    }

    // the two accept screens: accept (idempotent; re-sent in case the partner's first accept reset nothing yet)
    if matches!(w.main_if, Some(IF_DUEL_SELECT) | Some(IF_DUEL_CONFIRM)) {
        // a window is open: the pairing is real now. Pin it (both ways) from the server's own text.
        c.window_at = Some(Instant::now());
        if c.first_window.is_none() { c.first_window = Some(Instant::now()); }
        if let Some(o) = window_opponent(w) {
            c.opponent = Some(o.clone());
            let mut s = sh.lock().unwrap();
            if s.duel.partner(name).as_deref() != Some(o.as_str()) { s.duel.unpair(name); s.duel.unpair(&o); let now = Instant::now(); s.duel.pairs.insert(name.to_string(), (o.clone(), now)); s.duel.pairs.insert(o, (name.to_string(), now)); }
        }
    }
    if w.main_if == Some(IF_DUEL_SELECT) {
        // the alphabetically first of the pair sets "No movement" (each challenge starts with every rule off;
        // a toggle resets the other side's accept, which it re-sends below)
        // read the rule from the transmitted varp, never toggle blind: the old "once per pairing" toggle skipped duels
        // (a window opened by the partner's challenge, a double toggle), and pairs started apart and fought nobody (2026-11-15).
        // Both sides read the same shared options; the leader turns it on, then waits for the varp to show it.
        let no_move = w.varps.get(&VARP_DUELOPTIONS).is_some_and(|v| v & (1 << DUEL_NO_MOVEMENT_BIT) != 0);
        let lead = window_opponent(w).or_else(|| sh.lock().unwrap().duel.partner(name)).is_some_and(|p| name < p.as_str());
        if c.select_at.is_none() { c.select_at = Some(Instant::now()); c.n_select += 1; }
        if c.select_at.is_some_and(|t| t.elapsed().as_secs() >= 8) && !c.select_logged {
            c.select_logged = true;
            let bp = sh.lock().unwrap().duel.partner(name);
            let m = format!("{name}: rules screen 8 s: varp286 {:?} no_move {no_move} lead {lead} window_opp {:?} board {:?} status {:?}", w.varps.get(&VARP_DUELOPTIONS), window_opponent(w), bp, w.texts.get(&6684));
            sh.lock().unwrap().event(m);
        }
        if !no_move {
            if lead && c.rules_set.is_none_or(|t| t.elapsed().as_millis() > 1800) { out.if_button(COM_DUEL_NO_MOVEMENT); c.rules_set = Some(Instant::now()); c.n_toggle += 1; }
            return true; // don't accept a duel without the rule
        }
        if throttle(&c.last_btn, 1200) { out.if_button(COM_DUEL_SELECT_ACCEPT); c.last_btn = Some(Instant::now()); }
        return true;
    }
    c.select_at = None; c.select_logged = false;
    if w.main_if == Some(IF_DUEL_CONFIRM) && c.confirm_at.is_none() { c.confirm_at = Some(Instant::now()); }
    if w.main_if == Some(IF_DUEL_CONFIRM) { if throttle(&c.last_btn, 1200) { out.if_button(COM_DUEL_CONFIRM_ACCEPT); c.last_btn = Some(Instant::now()); } return true; }
    if w.main_if.is_some() { return true; }

    // lobby: find a partner and challenge it (both sides at once: whichever op runs second opens the window)
    let partner = sh.lock().unwrap().duel.ready(name, att as u32 + str_ as u32 + hp as u32);
    let Some(p) = partner else { c.paired_at = None; return true; };
    let since = *c.paired_at.get_or_insert_with(Instant::now);
    if since.elapsed().as_secs() > 20 && c.window_at.is_none_or(|t| t.elapsed().as_secs() > 20) {
        // never got a window (partner busy, offline, stuck in a dialog): split up and try someone else
        let mut s = sh.lock().unwrap();
        let pl = s.live.get(&p).map(|l| (l.pos, l.pid, l.online, l.state.clone()));
        let recent: Vec<&String> = w.recent.iter().rev().take(4).map(|(_, m)| m).collect();
        s.event(format!("{name}: duel with {p} never opened; re-pairing (me {:?} if {:?} chat {:?}; partner {pl:?}; msgs {recent:?})", w.pos(), w.main_if, w.chat));
        s.duel.unpair(name);
        c.paired_at = None; c.repairs += 1;
        return true;
    }
    let target = { let s = sh.lock().unwrap(); s.live.get(&p).and_then(|l| l.pid.zip(l.pos)) };
    if let Some((pid, (x, z, _))) = target {
        // the engine drops an op on a player our client can't see (OpPlayerHandler: rsbuf.hasPlayer), and the post-duel
        // teleport scatters the lobby over ~25 tiles: walk toward the partner first, challenge once it's close
        // never in the frame between the rule and confirm screens (no window up for a tick): a challenge sent there
        // cancelled the duel and reopened the rules, up to 131 times per duel (2026-11-15). Same bug as the crafter's trade gap.
        let window_gap = c.window_at.is_some_and(|t| t.elapsed().as_millis() < 2500);
        if !window_gap && throttle(&c.last_op, 1800) {
            if w.dist(x, z) > 8 { out.move_click(x, z, false); } else { out.op_player(1, pid); c.msg_seq = w.msg_seq; }
            c.last_op = Some(Instant::now());
        }
    }
    true
}
