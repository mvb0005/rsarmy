//! Farm mode (user 2026-11-17): the combat family ("<Given> Steel", Job::Duelist) stops fighting the Falador guards
//! and splits over two Lumbridge pens: half kill cows (loot: cow hides), half kill chickens (loot: feathers, kept for
//! fishing later; they stack, so they never fill an inventory). Two **hide runners** (Job::HideRunner, taken from the
//! surplus RC Miners) hold a trade desk in the cow field (HIDE_DESK, on the shared trade engine swarm::desk) and walk
//! full loads to the Draynor bank (rev 274 has no Lumbridge bank).
//!
//! Always on (the only combat mode since dueling and the guard pack were deleted, 2026-11-21); `"hide_runners": N`
//! (default 2) sets the runner count.
//!
//! Combat in both pens is single-way (content `player_combat.rs2`: "Someone else is fighting that." within 8 ticks of
//! another player's hit; neither pen is in maps/multiway.csv), so unlike the guard pack every fighter claims its own
//! npc. Cows respawn after 90 ticks, chickens after 50 (npc configs): kills are respawn-limited.
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use crate::army::{in_trade, Job, Shared};
use crate::desk::{DeskCtl, DeskSpec, Flow, Load, Requeue};
use crate::duel::DuelCtl;
use crate::exec::{Action, BankOp, Exec};
use crate::net::Out;
use crate::army::Routes;
use crate::world::{Region, World};

pub const COW_HIDE: u16 = 1739;
pub const FEATHER: u16 = 314;
const FOOD: [u16; 3] = [315, 319, 2309]; // shrimp, anchovies (combat shifts), bread (tutorial kit)
/// Prayer (2026-11-21): cows and chickens drop bones (skill_combat npc_combat.param death_drop, default bones); a
/// fighter takes its own kills' bones and buries them (skill_prayer bury_bone.rs2: opheld1 "Bury", one tick, 4.5 xp),
/// only in the respawn gap (bone_step)
pub const BONES: u16 = 526;
/// how long we look for a kill's bones: drops last 200 ticks (drop tables lootdrop.constant) and are the killer's
/// alone for the first 100 (World.ts reveal), so 55 s stays inside the private window
const BONES_FOR: Duration = Duration::from_secs(55);

pub struct Pen {
    pub name: &'static str,
    pub npcs: &'static [u16],
    /// x0, z0, x1, z1 (level 0): the fenced field, with a tile of margin
    pub zone: (i32, i32, i32, i32),
    /// route end inside the field; fighters idle here when nothing is alive
    pub camp: (i32, i32),
    pub loot: u16,
    /// most fighters assigned here: about half the spawn count (a fighter kills faster than a spawn respawns, so
    /// 5-7 claimants on 2-3 live npcs stood idle 30+ min, 2026-11-23)
    pub cap: usize,
    /// the bones this pen's npcs drop (bury them in the respawn gap)
    pub bones: u16,
    /// who can fight here: base hitpoints and the better of attack/strength (0 = anyone)
    pub min_hp: u8, pub min_att: u8,
    /// recruits only: a fighter whose better of attack/strength is above this works elsewhere (0 = no ceiling; chickens and
    /// cows are level-3 food, and all 20 Steels (combat 48+) farmed them, 1,072 chickens and 563 cows an hour, 2026-11-25)
    pub max_att: u8,
    /// food pieces a fighter must carry in (0 = none needed): it fetches them from the Draynor bank first, eats them in the fight
    pub food: u32,
    /// route names into the pen from: Lumbridge spawn, the tower ladder, the Falador west bank (the guard camp's bank)
    pub from_spawn: &'static str, pub from_tower: &'static str, pub from_fal: &'static str,
    /// base Prayer a fighter needs here (0 = none): the protect prayer that makes the pen's npcs survivable (hunts.rs)
    pub min_prayer: u8,
    /// the pen whose loot runner (courier.rs loot) takes this pen's loads ("" = none: the Steels bank it themselves)
    pub runner: &'static str,
    /// the underground area around the pen and the way in (x0, z0, x1, z1, level 0; z >= 6400 reads as Region::Elsewhere):
    /// a fighter there is not "lost" (in_dungeon). NO_UNDER: a surface pen
    pub under: (i32, i32, i32, i32),
}
pub const NO_UNDER: (i32, i32, i32, i32) = (0, 0, -1, -1);
impl Pen {
    pub fn contains(&self, x: i32, z: i32) -> bool { (self.zone.0..=self.zone.2).contains(&x) && (self.zone.1..=self.zone.3).contains(&z) }
    /// within `m` tiles of the zone (a fighter at the fence edge, e.g. goblins at x 3242, still works the pen)
    pub fn near(&self, w: &World, m: i32) -> bool {
        w.pos().is_some_and(|(x, z, l)| l == 0 && (self.zone.0 - m..=self.zone.2 + m).contains(&x) && (self.zone.1 - m..=self.zone.3 + m).contains(&z))
    }
    pub fn here(&self, w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| l == 0 && self.contains(x, z)) }
}

/// Lumbridge east cow field: cow (81) / cow2 (397) spawns x 3243-3261, z 3258-3295 (content maps, 10 cows)
pub const COWS: Pen = Pen { name: "cows", npcs: &[81, 397], zone: (3240, 3254, 3266, 3300), camp: (3253, 3280), loot: COW_HIDE, cap: 5, bones: BONES, min_hp: 0, min_att: 0, max_att: RECRUIT_MAX, food: 0,
    from_spawn: "spawn_to_cows", from_tower: "tower_to_cows", from_fal: "fal_west_bank_to_cows", min_prayer: 0, runner: "", under: NO_UNDER };
/// Lumbridge farm chickens (41): spawns x 3225-3235, z 3297-3300 (9 chickens)
pub const CHICKENS: Pen = Pen { name: "chickens", npcs: &[41], zone: (3222, 3293, 3238, 3303), camp: (3230, 3298), loot: FEATHER, cap: 4, bones: BONES, min_hp: 0, min_att: 0, max_att: RECRUIT_MAX, food: 0,
    from_spawn: "spawn_to_chickens", from_tower: "tower_to_chickens", from_fal: "fal_west_bank_to_chickens", min_prayer: 0, runner: "", under: NO_UNDER };
/// Overflow sites (no named routes: `from_spawn` empty = `Action::Travel` there; loot 0 = no loot, bones only via bone_step).
/// Spawns from content/maps NPC sections: goblin (100/101/102) x 3244-3260, z 3233-3252 (16); al_kharid_warrior (18)
/// x 3282-3301, z 3168-3177 (9). Both are reachable from the pens (webwalk, risk 0), low-level npcs a Steel (hp 40+) outclasses.
/// The zone starts at x 3247: the spawns at x 3244-3246 stand inside the fenced hut at the pen's west edge ("I can't reach that!",
/// Ora/Fen Steel stood at 3244,3242 for 10 min, 2026-11-23); webwalk finds no route to the old camp 3252,3243 or to 3246,3245.
pub const GOBLINS: Pen = Pen { name: "goblins", npcs: &[100, 101, 102], zone: (3247, 3232, 3262, 3253), camp: (3249, 3243), loot: 0, cap: 7, bones: BONES, min_hp: 0, min_att: 0, max_att: 0, food: 0,
    from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: NO_UNDER };
pub const WARRIORS: Pen = Pen { name: "warriors", npcs: &[18], zone: (3279, 3165, 3304, 3180), camp: (3292, 3172), loot: 0, cap: 5, bones: BONES, min_hp: 0, min_att: 0, max_att: 0, food: 0,
    from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: NO_UNDER };
/// Edgeville dungeon hill giants (npc 117 `giant`, level 28, max hit 4, drops big bones): content/maps m48_153 spawns
/// x 3099-3122, z 9827-9850 (12). Reached through the Edgeville trapdoor (webwalk `pre` transport) and back by the ladder at
/// 3096,9867. Below 50 base hp the danger layer counts every corridor spawn (exposed ~500 vs the 330 cap, measured
/// 2026-11-23); the risk budget grows with the food carried (330 x (hp + heal) / hp), so a 40+ hp fighter goes in with 6
/// lobsters and turns back at 2 (the way out then still fits the budget).
pub const GIANTS: Pen = Pen { name: "giants", npcs: &[117], zone: (3098, 9826, 3123, 9851), camp: (3112, 9836), loot: 0, cap: 8, bones: BIG_BONES,
    min_hp: 40, min_att: 25, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "giants", under: (3085, 9820, 3160, 9925) };
pub const BIG_BONES: u16 = 532;
/// Talismans (content obj.pack): every kind a fighter sees on its own kill tiles is picked up (any pen) and banked. Law and
/// nature are the rare ones (user 2026-11-25: "put some of our combat bots focused on getting law and nature talismans"):
/// held, they send the fighter to the nearest bank at once; the rest go with the next loot trip.
pub const LAW_TALISMAN: u16 = 1458;
pub const NATURE_TALISMAN: u16 = 1462;
pub const TALISMANS: [(u16, &str); 11] = [(1438, "air"), (1440, "earth"), (1442, "fire"), (1444, "water"), (1446, "body"), (1448, "mind"),
    (1452, "chaos"), (1454, "cosmic"), (1456, "death"), (LAW_TALISMAN, "law"), (NATURE_TALISMAN, "nature")];
pub fn talisman(o: u16) -> Option<&'static str> { TALISMANS.iter().find(|(t, _)| *t == o).map(|(_, n)| *n) }
/// The nature talisman farm: the Wilderness hobgoblin mine (Wilderness 28-32, single-way, no other npc within 25 tiles).
/// No npc drops a law talisman in rev 274 (only Troll Stronghold and Dunstan's re-gift give one), and the nature talisman
/// comes only from the gem table `randomjewel` (shared_droptables.rs2: 4/128, and only on the surface: z > 6400 gives
/// chaos, so the Edgeville dungeon giants never drop one). hobgoblin_unarmed (122, level 28, hp 29, respawn 60 s) calls it
/// 2/128 per kill: 1/2048. 26 spawns x 3075-3107, z 3742-3774 (wanderrange 15); a mithril Steel kills one in ~28 s
/// (combat-model), ~115 kills/h, so a cap of 6 leaves room (the spawns absorb ~9) for ~0.34 talismans/h. They hunt
/// every player in the Wilderness and hit ~3 hp a kill, hence food like the giants; route from Edgeville bank 79 s, risk 187.
pub const HOBGOBLINS: Pen = Pen { name: "hobgoblins", npcs: &[122], zone: (3064, 3734, 3116, 3782), camp: (3088, 3758), loot: NATURE_TALISMAN, cap: 6,
    bones: BONES, min_hp: 40, min_att: 25, max_att: 0, food: 6, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "hobgoblins", under: NO_UNDER };
/// The fire and water talisman pen (the altar line, altar.rs): bearded dark wizards (npc 172, level 20, max hit 6) at the
/// Varrock stone circle, content m50_52 spawns x 3223-3232, z 3363-3374 (two bearded among nine young, 174, whose table
/// has no talisman). dark_wizard.rs2: fire 2/128 and water 2/128 a kill; no other pen's npc drops either (saves
/// 2026-11-28: 0 fire and 0 water talismans held, 172 earth). A talisman is never used up, so one drop each opens an
/// altar. Webwalk: Varrock east bank → the circle 48 ticks, risk 0 for a 70-hp Steel. Talismans are taken on any pen and
/// banked (loot_bank_plan); the pen's own loot is none.
pub const DARK_WIZARDS: Pen = Pen { name: "wizards", npcs: &[172], zone: (3216, 3356, 3240, 3382), camp: (3224, 3370), loot: 0, cap: 2,
    bones: BONES, min_hp: 40, min_att: 25, max_att: 0, food: 0, from_spawn: "", from_tower: "", from_fal: "", min_prayer: 0, runner: "", under: NO_UNDER };
/// The wizards pen's cap: both spawns camped (2) while the ninth altar wants a fire or water talisman nobody holds (an open order that is
/// not `ready`), and for the dwell after; else 1 (it still takes the other talismans).
pub fn wizard_cap() -> usize {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let need = ["fire", "water"].iter().any(|s| crate::fleet::order_bots_for(crate::altar::ORDER_HOUSE, s).is_some() && crate::fleet::order_bots_ready(crate::altar::ORDER_HOUSE, s).is_none());
    let mut l = LAST.lock();
    if need { *l = Some(Instant::now()); }
    wizard_cap_with(need, l.map(|t| t.elapsed()))
}
pub fn wizard_cap_with(need: bool, ago: Option<Duration>) -> usize {
    if need || ago.is_some_and(|a| a < crate::hunts::DWELL) { DARK_WIZARDS.cap } else { 1 }
}
/// the bank a food pen's fighter retreats to and fetches its food at: Edgeville (the RC group's site bank) for the
/// Wilderness pens (the hobgoblins, and the Oath hunts: hunts.rs), Draynor for the giants (unchanged)
pub fn food_bank(pen: &Pen) -> ((i32, i32), (u16, i32, i32)) {
    if crate::hunts::wild(pen) { (crate::site::BODY.bank, crate::site::BODY.booth) } else { (DRAYNOR_BANK, DRAYNOR_BOOTH) }
}
/// The giants' food is the fleet's own cooked shrimps from the Rimmington cooks' food desk (no bank holds lobsters; user
/// 2026-11-25: cheap fleet fish for training). Shrimps heal 3 (content consume_normal.dbrow heal_3); a hill giant (strength 22,
/// attack rate 6 ticks) hits up to 4, about 3-4 hp lost per kill, so 18 shrimps (54 hp) last ~15 kills; a fighter goes for more
/// below two thirds of that.
pub const GIANT_FOOD: u32 = 18;
pub const GIANT_HEAL: u32 = GIANT_FOOD * 3;
/// the cows and chickens are for fighters up to this Attack/Strength; stronger ones take the goblins, warriors or giants
pub const RECRUIT_MAX: u8 = 20;
/// every site, in fill order: the giants first (only for fighters who can take them), then the pens with a hide desk and
/// chickens (they keep their half of the old split)
/// (the talisman pen first: its cap is the user's ask; the giants take the next strong fighters)
/// (the Oath hunts before both, 2026-11-28: hunts.rs; their Prayer gates keep everyone else out, and their caps are 3)
pub const PENS: [&Pen; 9] = [&crate::hunts::FIRE_GIANTS, &crate::hunts::DRAGONS, &HOBGOBLINS, &GIANTS, &DARK_WIZARDS, &COWS, &CHICKENS, &GOBLINS, &WARRIORS];
/// a pen's dungeon (and the chaos druids' Wilderness dungeon, a Slayer pen: slayer.rs) (the Edgeville dungeon around the giants, the deep Wilderness dungeon around the fire giants) and the way in
/// (level 0, z >= 6400 reads as Region::Elsewhere): not "lost"
pub fn in_dungeon(w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| l == 0 && PENS.iter().any(|p| crate::hunts::under(p, x, z)) || (l == 0 && (3085..=3160).contains(&x) && (9820..=9950).contains(&z))) }

/// Draynor bank: stand tile and a booth (pack/loc.pack 2213 at 3091,3242-3245)
pub const DRAYNOR_BANK: (i32, i32) = (3093, 3243);
pub const DRAYNOR_BOOTH: (u16, i32, i32) = crate::ids::LOC_BANK_BOOTH_DRAYNOR;
/// where the desk-holding runner stands in the cow field
pub const DESK: (i32, i32) = COWS.camp;
/// The hide desk on the shared trade engine (swarm::desk): a cow fighter hands the runner every hide it holds.
/// Radius 26 from the desk covers the whole field (z 3254-3300): a queued fighter anywhere in it stays in line, and on
/// its turn desk::partner_tick walks it to the runner before it asks. (The legacy army desk let a fighter ask from
/// where it stood: the server drops an op on a player outside the 15-tile view (OpPlayerHandler, rsbuf.hasPlayer), so
/// a fighter at the field's south end asked forever and was never heard; 2,930 timeouts to 91 trades, 2026-11-17.)
pub const HIDE_DESK: DeskSpec = DeskSpec { level: 0, name: "hides", flow: Flow::ToOwner, at: DESK, radius: 26, timeout: Duration::from_secs(12), requeue: Requeue::IfHolding };

/// a cow fighter carries at most this many hides (it stops looting them), and hands them over from GIVE_AT. A runner
/// heads to the bank once it has fewer free slots than HIDE_CAP, so any fighter's load always fits.
pub const HIDE_CAP: u32 = 13;
pub const GIVE_AT: u32 = 10;

pub static RUNNERS: AtomicUsize = AtomicUsize::new(2);
pub fn runners_target() -> usize { RUNNERS.load(Ordering::Relaxed) }

/// name → pen, refreshed from the roster (sorted duelist names alternate cows, chickens: stable across hot reloads)
static ASSIGN: LazyLock<Mutex<HashMap<String, &'static Pen>>> = LazyLock::new(Default::default);
pub fn refresh(s: &Shared) {
    // a reload's first control poll runs before any frame published levels (duel::publish_levels): dealing now sends every Steel to a
    // recruit pen, and the next refresh moves them again (~10 min of walking, 2026-11-25). Keep the empty deal until levels exist.
    if s.duel.stats.is_empty() && ASSIGN.lock().is_empty() { return; }
    let mut names: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Duelist && !m.retired).map(|m| m.name.as_str()).collect();
    names.sort();
    // a Slayer Steel on a task works the task's pen (pen_of asks slayer::pen first): it holds no slot in the deal. Dealt, Ada and Bo (rogues,
    // demons) kept two of the giants' 8 on paper while 5 Steels farmed goblins and warriors at 1.7-4.8k xp/h against 9-11k there (2026-12-15)
    let (names, tasked) = split_tasked(names, &|n| crate::slayer::pen(n).is_some());
    // ...and until every online Steel has: the first poll after one Steel published dealt the rest open pens (gated pens fill in
    // name order), and their long trips there outlived the corrected deal 2 s later (Mae, Rex and Ned Steel left the giants
    // pen for the goblins/warriors after each reload, 2026-11-25)
    if deal_waits(s, &names, !ASSIGN.lock().is_empty()) { return; }
    let mut a = ASSIGN.lock();
    // a fighter already at a gated pen keeps it 5 hp / 5 levels below the gate (no flip-flop on a level-up's rounding)
    let old = a.clone();
    let stats = |n: &str| s.duel.stats.get(n).map(|v| (v.0, v.1, v.2, v.3));
    let prayer = |n: &str| s.duel.prayer.get(n).map(|e| crate::duel::base_level(e.0 as u32)).unwrap_or(1);
    let rank = |n: &str| if prayer(n) >= PROTECT_PRAYER { 0 } else if old.get(n).is_some_and(|o| o.name == GIANTS.name) { 1 } else { 2 };
    // (a Steel on a quest holds no hunt slot: the hunt's order wants it hunting, and the quest in progress is not cut short)
    *a = assign_sticky(&names, &PENS, &|n, p| {
        if crate::hunts::is_hunt(p) && crate::quest::role::active(n) { return false; }
        // no levels published yet (duel::tick is skipped while a trip runs, so a reload leaves every Steel stat-less): never a recruit
        // pen, which sent Steels of attack 47-63 on the long walk to the cows after each deploy (2026-11-25)
        // (one that lost its levels mid-run keeps its pen: dropping it from a gated pen shifts every later name)
        let Some((att, str_, _, hp)) = stats(n) else { return old.get(n).map_or(p.min_hp == 0 && p.max_att == 0, |o| o.name == p.name) };
        let slack = if old.get(n).is_some_and(|o| o.name == p.name) { 5 } else { 0 };
        crate::hunts::fits(p, hp, att.max(str_), prayer(n), slack) && recruit_ok(p, att.max(str_).saturating_sub(slack))
    }, &rank, &crate::hunts::cap, &|n| old.get(n).filter(|o| o.name == DARK_WIZARDS.name).map(|o| o.name));
    // combat-shift fighters (Fishers on shift) share the pens' caps and claims, dealt after the Steels so the Steels never move
    let mut shift: Vec<String> = ON.lock().keys().cloned().collect();
    shift.sort();
    let names: Vec<&str> = shift.iter().map(|n| n.as_str()).collect();
    let lvl = |n: &str| stats(n).map(|v| v.0.max(v.1)).unwrap_or(1);
    // the load counts only Steels that farm now: a questing Steel, or one with no stats yet (16 of 20 right after a reload),
    // is dealt a pen by round-robin but stands nowhere near it, and filled the recruit pens on paper (2026-11-25)
    let farming: HashMap<String, &'static Pen> = a.iter().filter(|(n, _)| stats(n).is_some() && !crate::quest::role::active(n)).map(|(n, p)| (n.clone(), *p)).collect();
    let dealt = assign_shift(&names, &PENS, &farming, &|n| old.get(n).map(|p| p.name), &lvl);
    a.extend(dealt);
    // (a tasked Steel keeps its last deal as the pen to fall back to when the task ends, until the next refresh deals it for real)
    for n in &tasked { if let Some(p) = old.get(*n) { a.entry(n.to_string()).or_insert(p); } }
    let mut load: Vec<(&str, usize)> = vec![]; for p in a.values() { match load.iter_mut().find(|e| e.0 == p.name) { Some(e) => e.1 += 1, None => load.push((p.name, 1)) } }
    load.sort();
    let sig = format!("{load:?}");
    { static LAST: Mutex<String> = Mutex::new(String::new()); let mut l = LAST.lock(); if *l != sig { eprintln!("[rcarmy] FARM deal: {sig} (Steels on a Slayer task hold no slot: {})", tasked.len()); *l = sig; } }
}
/// the Steels the deal counts (`names` less those on a Slayer task, `tasked(name)`), and the ones it leaves out
pub fn split_tasked<'a>(names: Vec<&'a str>, tasked: &dyn Fn(&str) -> bool) -> (Vec<&'a str>, Vec<&'a str>) { names.into_iter().partition(|n| !tasked(n)) }
/// the first deal after a reload (nothing assigned yet) waits while an online Steel has no levels published
pub fn deal_waits(s: &Shared, names: &[&str], assigned: bool) -> bool {
    !assigned && names.iter().any(|n| s.live.get(*n).is_some_and(|l| l.online) && !s.duel.stats.contains_key(*n))
}
/// Deal the shift fighters over the open pens (no hp gate): the recruit pens (cows, chickens) first while the fighter is a
/// recruit, the least loaded relative to its cap (the Steels already in `base` count), never one over its cap while another
/// has room. A fighter keeps its last pen while that has room (`prev`), so a reload or a new shift doesn't shuffle the rest.
pub fn assign_shift(names: &[&str], pens: &[&'static Pen], base: &HashMap<String, &'static Pen>, prev: &dyn Fn(&str) -> Option<&'static str>, lvl: &dyn Fn(&str) -> u8) -> Vec<(String, &'static Pen)> {
    let mut load: HashMap<&str, usize> = HashMap::new();
    for p in base.values() { *load.entry(p.name).or_default() += 1; }
    let mut out = vec![];
    for name in names {
        let open: Vec<&'static Pen> = pens.iter().copied().filter(|p| p.min_hp == 0 && recruit_ok(p, lvl(name))).collect();
        let recruit: Vec<&'static Pen> = open.iter().copied().filter(|p| p.max_att > 0).collect();
        let room = |p: &Pen, load: &HashMap<&str, usize>| load.get(p.name).copied().unwrap_or(0) < p.cap;
        // the recruit pens with room, else any open pen with room, else the recruit pens anyway (least loaded)
        let with_room = |v: &Vec<&'static Pen>| v.iter().copied().filter(|p| room(p, &load)).collect::<Vec<_>>();
        let cands = [with_room(&recruit), with_room(&open), recruit.clone(), open.clone()].into_iter().find(|v| !v.is_empty()).unwrap_or_default();
        let keep = prev(name).and_then(|pn| cands.iter().copied().find(|p| p.name == pn && room(p, &load)));
        let pick = keep.or_else(|| cands.iter().copied().min_by_key(|p| { let l = load.get(p.name).copied().unwrap_or(0); (!room(p, &load), l * 1000 / spawns(p).max(1)) }));
        if let Some(p) = pick { *load.entry(p.name).or_default() += 1; out.push((name.to_string(), p)); }
    }
    out
}
/// Spawns inside a pen's zone (content maps m50_50, m51_49): the goblins' 11 (the hut's excluded) and the warriors' 9. Others: twice the cap
/// (the rule the caps follow). A shift fighter is dealt to the pen with the fewest fighters per spawn: the goblin pen held 9 fighters on 11
/// spawns (about 12 kills/h each, "FARM no target ... barred 6") while the warriors had 3 on 9 and gave a fighter 4x the xp (2026-12-11).
pub fn spawns(p: &Pen) -> usize { match p.name { "goblins" => 11, "warriors" => 9, _ => p.cap * 2 } }
/// Sorted names deal round-robin over the pens, skipping a full one (at most `cap` each); when every pen is full the
/// rest still deal round-robin (never leave a fighter unassigned). Stable across hot reloads.
/// a fighter of this Attack/Strength may work `p` (the recruit pens have a ceiling)
pub fn recruit_ok(p: &Pen, lvl: u8) -> bool { p.max_att == 0 || lvl <= p.max_att }
pub fn assign(names: &[&str], pens: &[&'static Pen]) -> HashMap<String, &'static Pen> { assign_by(names, pens, &|_, _| true) }
/// `ok(name, pen)`: can this fighter take that pen. Gated pens (min_hp > 0) fill first, from the fighters who can take
/// them, up to their cap; everyone else deals round-robin over the open pens.
pub fn assign_by(names: &[&str], pens: &[&'static Pen], ok: &dyn Fn(&str, &Pen) -> bool) -> HashMap<String, &'static Pen> { assign_ranked(names, pens, ok, &|_| 2) }
/// `assign_by` with a priority for the gated pens' first pass: lower `rank` fills first (stable within a rank, so name order).
/// refresh ranks Prayer 43+ Steels 0 (they take no melee damage at the giants), current holders of the pen 1 (hysteresis: only a
/// 43+ Steel displaces one, a lower Steel never swaps with another), the rest 2. The round-robin over the open pens keeps name order.
pub fn assign_ranked(names: &[&str], pens: &[&'static Pen], ok: &dyn Fn(&str, &Pen) -> bool, rank: &dyn Fn(&str) -> u8) -> HashMap<String, &'static Pen> {
    assign_capped(names, pens, ok, rank, &|p| p.cap)
}
/// `assign_ranked` with the pens' caps given (the Oath hunts' follow their orders, hunts::cap)
pub fn assign_capped(names: &[&str], pens: &[&'static Pen], ok: &dyn Fn(&str, &Pen) -> bool, rank: &dyn Fn(&str) -> u8, cap: &dyn Fn(&Pen) -> usize) -> HashMap<String, &'static Pen> {
    assign_sticky(names, pens, ok, rank, cap, &|_| None)
}
/// `assign_capped` where `keep(name)` names a pen the fighter holds now: it keeps that gated pen (while it still fits and has room)
/// before any other deal, so no earlier pen or a Prayer-43 rank pulls it off (the wizards pen, 2026-12-01: its holders flipped away).
pub fn assign_sticky(names: &[&str], pens: &[&'static Pen], ok: &dyn Fn(&str, &Pen) -> bool, rank: &dyn Fn(&str) -> u8, cap: &dyn Fn(&Pen) -> usize,
                     keep: &dyn Fn(&str) -> Option<&'static str>) -> HashMap<String, &'static Pen> {
    let mut n = vec![0usize; pens.len()];
    let mut out: HashMap<String, &'static Pen> = HashMap::new();
    for name in names {
        let Some(want) = keep(name) else { continue };
        if let Some(i) = (0..pens.len()).find(|&i| pens[i].name == want && pens[i].min_hp > 0) {
            if n[i] < cap(pens[i]) && ok(name, pens[i]) { n[i] += 1; out.insert(name.to_string(), pens[i]); }
        }
    }
    let mut first: Vec<&&str> = names.iter().filter(|nm| rank(nm) < 2).collect();
    first.sort_by_key(|nm| rank(nm));
    // ranks 0 and 1 try the giants before any other gated pen (PENS lists the hobgoblins first, which filled with the 43+ Steels);
    // a Protect from Melee pen (the fire giants, hunts.rs) before the giants, so the giants' 8 don't take every 43+ Steel
    let flick: Vec<usize> = (0..pens.len()).filter(|&i| pens[i].min_prayer >= PROTECT_PRAYER).chain(pens.iter().position(|p| p.name == GIANTS.name)).collect();
    for name in first {
        if out.contains_key(*name) { continue; }
        if let Some(g) = flick.iter().copied().find(|&g| n[g] < cap(pens[g]) && ok(name, pens[g])) { n[g] += 1; out.insert(name.to_string(), pens[g]); }
    }
    for name in names {
        if out.contains_key(*name) { continue; }
        if let Some(i) = (0..pens.len()).find(|&i| pens[i].min_hp > 0 && n[i] < cap(pens[i]) && ok(name, pens[i])) { n[i] += 1; out.insert(name.to_string(), pens[i]); }
    }
    let open: Vec<usize> = (0..pens.len()).filter(|&i| pens[i].min_hp == 0).collect();
    let mut at = 0;
    let rest: Vec<&&str> = names.iter().filter(|nm| !out.contains_key(**nm)).collect();
    for name in rest {
        // the open pens this fighter may take (a recruit pen turns a strong fighter away); none fit: every open pen
        let fits: Vec<usize> = open.iter().copied().filter(|&i| ok(name, pens[i])).collect();
        let fits = if fits.is_empty() { open.clone() } else { fits };
        let rot = |k: usize| open[(at + k) % open.len()];
        let pick = (0..open.len()).map(rot).filter(|i| fits.contains(i)).find(|&i| n[i] < cap(pens[i]))
            .unwrap_or_else(|| (0..open.len()).map(rot).find(|i| fits.contains(i)).unwrap());
        n[pick] += 1; at = open.iter().position(|&i| i == pick).unwrap() + 1;
        out.insert(name.to_string(), pens[pick]);
    }
    out
}
pub fn pen_of(name: &str) -> Option<&'static Pen> {
    if let Some(p) = crate::slayer::pen(name) { return Some(p); } // a Slayer Steel's task pen comes first, ahead of re-deals (slayer.rs)
    if let Some((p, until)) = MOVED.lock().get(name) { if Instant::now() < *until { return Some(p); } }
    ASSIGN.lock().get(name).copied()
}
/// fighters re-dealt to another pen after idling with no pickable target (goblins wander in and out of the fenced
/// hut at x 3244-3246, so a pen's zone alone can't keep a fighter busy, 2026-11-23): name -> (pen, until)
static MOVED: LazyLock<Mutex<HashMap<String, (&'static Pen, Instant)>>> = LazyLock::new(Default::default);
static IDLE: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
pub const IDLE_REDEAL: Duration = Duration::from_secs(60);
/// the wizards pen has two spawns and a 60 s respawn (m50_52 npc 172, respawnrate 100): after a kill the fighters wait at the spawns
/// longer than that, or the pen empties while they are re-dealt (every "no target" there was right after a kill, 2026-12-01)
pub const WIZARD_IDLE: Duration = Duration::from_secs(240);
pub fn idle_redeal(p: &Pen) -> Duration { if p.name == DARK_WIZARDS.name { WIZARD_IDLE } else { IDLE_REDEAL } }
pub const REDEAL_FOR: Duration = Duration::from_secs(15 * 60);
/// the open pen (not gated) other than `cur` with room and the fewest fighters
pub fn redeal_pick(cur: &Pen, lvl: u8, load: &dyn Fn(&Pen) -> usize) -> Option<&'static Pen> {
    PENS.iter().copied().filter(|p| p.min_hp == 0 && recruit_ok(p, lvl) && p.name != cur.name && load(p) < p.cap).min_by_key(|p| load(p))
}
/// after IDLE_REDEAL with no target, moves the fighter to another pen for REDEAL_FOR
fn idle_note(name: &str, cur: &Pen, lvl: u8, idle: bool) {
    if crate::slayer::pen(name).is_some() { return; } // a Slayer task's pen is not re-dealt
    let mut t = IDLE.lock();
    if !idle { t.remove(name); return; }
    let since = *t.entry(name.to_string()).or_insert_with(Instant::now);
    if since.elapsed() < idle_redeal(cur) { return; }
    t.remove(name);
    drop(t);
    let load = |p: &Pen| { let a = ASSIGN.lock(); let m = MOVED.lock();
        a.iter().filter(|(n, home)| m.get(*n).filter(|(_, u)| Instant::now() < *u).map(|(q, _)| q.name == p.name).unwrap_or(home.name == p.name)).count() };
    if let Some(p) = redeal_pick(cur, lvl, &load) {
        eprintln!("[rcarmy] {name}: FARM idle {}s in {}, re-dealt to {} for {} min", idle_redeal(cur).as_secs(), cur.name, p.name, REDEAL_FOR.as_secs() / 60);
        MOVED.lock().insert(name.to_string(), (p, Instant::now() + REDEAL_FOR));
    }
}
/// the pen this fighter works right now: its assignment, except a food pen whose fighter is short of food with none in
/// the bank (already looked: `bank_seen`) works the goblins until the bank has some
pub fn pen_for(name: &str, w: &World) -> Option<&'static Pen> {
    let p = pen_of(name)?;
    if food_need(p, w) > 0 && !p.here(w) && !in_dungeon(w) && food_held(w) < p.food * 2 / 3 && !can_fetch(name, w) && !crate::questsupply::food_desk_ok(name) && !cooks_ok(name) { return Some(&GOBLINS); }
    Some(p)
}
/// A trip to a pen's camp that is no longer this fighter's pen (the deal moved, or its food came back): the pen it was
/// headed to. A Travel runs to its end, so after every reload half the Steels finished 400-tick walks to pens they had
/// been dealt for a second (Cy Steel left the hobgoblins' loot meet for the goblins, 2026-11-25).
pub fn stale_trip(name: &str, w: &World, label: &str) -> Option<&'static str> {
    if !label.starts_with("travel to 0,") { return None; }
    let to = PENS.iter().find(|p| label == format!("travel to 0,{},{}~3", p.camp.0, p.camp.1))?;
    (pen_for(name, w)?.name != to.name).then_some(to.name)
}
/// the bank may still give this fighter food: not looked yet, or it holds some and our last trip there (more than 20 s
/// ago, so it has finished) did bring food
fn can_fetch(name: &str, w: &World) -> bool {
    let has = !w.bank_seen || crate::quest::survive::FOOD.iter().any(|(o, _)| w.bank.count(*o) > 0);
    let failed = FETCHED.lock().get(name).is_some_and(|(t, f)| t.elapsed() > Duration::from_secs(20) && t.elapsed() < Duration::from_secs(600) && food_held(w) <= *f);
    has && !failed
}
/// food healing carried (hp), by survive::FOOD's heal values
fn heal_held(w: &World) -> u32 { crate::quest::survive::FOOD.iter().map(|(o, h)| w.inv.count(*o) * *h as u32).sum() }
/// a giants fighter off in the world and short of food (under two thirds of GIANT_HEAL): to the cooks' food desk
fn cook_hungry(pen: &Pen, w: &World) -> bool { food_need(pen, w) > 0 && !in_dungeon(w) && !pen.here(w) && heal_held(w) < GIANT_HEAL * 2 / 3 }
/// per fighter at the cooks' desk: (since when it has stood there, the food pieces it held then)
static COOK_AT: LazyLock<Mutex<HashMap<String, (Instant, u32)>>> = LazyLock::new(Default::default);
/// fighter → (do not try the cooks until, after a service: not again until). The desk gave nothing in COOK_WAIT: COOK_OFF_NONE off
/// (goblins meanwhile); it gave food: 10 min before the next trip (a short stock must not loop the fighter back at once)
static COOK_OFF: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const COOK_WAIT: Duration = Duration::from_secs(150);
/// (5 min since 2026-11-25: the starved giants Steels sat 20 min on the goblins between tries)
const COOK_OFF_NONE: Duration = Duration::from_secs(5 * 60);
const COOK_OFF_FED: Duration = Duration::from_secs(10 * 60);
fn cooks_ok(name: &str) -> bool { COOK_OFF.lock().get(name).is_none_or(|t| Instant::now() >= *t) }
/// Every think of a Steel that is hungry for a food pen and stands at the cooks' food desk: ask the owner cook for shrimps
/// (swarm::desk, the same desk the gatherers use). Served or not in COOK_WAIT, it goes on (cooks_ok / COOK_OFF).
pub fn cook_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, exec_busy: bool) {
    let Some(pen) = pen_of(name).filter(|p| p.food > 0) else { return };
    let spec = crate::fleet::cook_food_desk();
    let at = w.region() == Region::Surface && w.dist(spec.at.0, spec.at.1) <= spec.radius;
    let trading = in_trade(w);
    let held = food_held(w);
    let since = COOK_AT.lock().get(name).copied();
    if !(at && (trading || cook_hungry(pen, w))) {
        // done (or never here): a service that brought food ends the stay with the fed pause
        if let Some((_, h0)) = since {
            if trading { return }
            COOK_AT.lock().remove(name);
            crate::desk::leave(sh, &spec, name);
            if held > h0 { COOK_OFF.lock().insert(name.to_string(), Instant::now() + COOK_OFF_FED); sh.lock().event(format!("{name}: FARM food from the cooks: {h0} -> {held}")); }
        }
        return;
    }
    let (t0, h0) = *COOK_AT.lock().entry(name.to_string()).or_insert_with(|| (Instant::now(), held));
    if !trading && held > h0 {
        // some food landed: enough or not, go (a short stock re-asks after the pause)
        COOK_AT.lock().remove(name);
        crate::desk::leave(sh, &spec, name);
        COOK_OFF.lock().insert(name.to_string(), Instant::now() + COOK_OFF_FED);
        sh.lock().event(format!("{name}: FARM food from the cooks: {h0} -> {held}"));
        return;
    }
    if !trading && t0.elapsed() > COOK_WAIT {
        COOK_AT.lock().remove(name);
        crate::desk::leave(sh, &spec, name);
        COOK_OFF.lock().insert(name.to_string(), Instant::now() + COOK_OFF_NONE);
        sh.lock().event(format!("{name}: FARM no food from the cooks in {} s: goblins for {} min", COOK_WAIT.as_secs(), COOK_OFF_NONE.as_secs() / 60));
        return;
    }
    let owner = crate::fleet::cook_food_owner(&sh.lock());
    if let Some(o) = owner { if trading || !exec_busy { crate::desk::partner_tick(name, &o, &spec, &vec![], w, out, sh, ctl); } }
}
/// fighter → (when it last went to the bank for food, the food it held then)
static FETCHED: LazyLock<Mutex<HashMap<String, (Instant, u32)>>> = LazyLock::new(Default::default);
/// how long a bar lasts: (-1, nid) someone else's fight 10 s; (-2, nid) unreachable (a fence does not move) 10 min; a loot tile 2 min
fn bar_secs(k: i32) -> u64 { match k { -1 => 10, -2 => 600, _ => 120 } }
/// a re-plan within 20 s of the trip start keeps the first stamp, or a bank that gives nothing re-arms the check forever
/// (Fen/Ada Steel livelocked at the Draynor booth, 2026-11-23)
fn note_fetch(name: &str, held: u32) {
    let mut m = FETCHED.lock();
    if m.get(name).is_some_and(|(t, _)| t.elapsed() <= Duration::from_secs(20)) { return; }
    m.insert(name.to_string(), (Instant::now(), held));
}
/// the food a Steel needs at `pen`: none at the giants from PROTECT_PRAYER (Protect from Melee flicked: 0 damage, Ivo 531 blocked)
fn food_need(pen: &Pen, w: &World) -> u32 { if pen.name == GIANTS.name && w.base_level(crate::duel::PRAYER) >= PROTECT_PRAYER { 0 } else { pen.food } }
fn food_held(w: &World) -> u32 { crate::quest::survive::food_count(w) }
/// a food pen's fighter that is out of food, or down to 2 pieces and hurt: go bank for more (the way out is only planned
/// while the carried food still covers its risk)
fn retreat(pen: &Pen, w: &World) -> bool {
    food_need(pen, w) > 0 && pen.here(w) && (food_held(w) == 0 || (food_held(w) <= 2 && w.level(3) as u32 * 10 < w.base_level(3) as u32 * 7))
}
/// in either pen (the stranded check counts both as work)
pub fn in_pen(w: &World) -> bool { PENS.iter().any(|p| p.near(w, 4)) }

/// npc nid → (fighter, last confirmed): one fighter per npc. A claim nobody refreshed for 5 s is free.
static CLAIMS: LazyLock<Mutex<HashMap<u16, (String, Instant)>>> = LazyLock::new(Default::default);
/// per (fighter, item): the loot tile being tried, since when, and how many of the item we held then
static LOOT_TRY: LazyLock<Mutex<HashMap<(String, u16), ((i32, i32), Instant, u32)>>> = LazyLock::new(Default::default);
/// A pile we keep clicking that never lands (a stale obj, or one we can't path to without a message): true once we
/// have tried `tile` for 10 s without the held count of `obj` changing (8 tiles of walking is ~5 s); the caller bars it.
/// 2026-11-17: all 10 cow fighters stood still clicking hide tiles for 10+ min.
fn stale_pile(name: &str, obj: u16, tile: (i32, i32), held: u32) -> bool {
    let mut tries = LOOT_TRY.lock();
    let key = (name.to_string(), obj);
    let e = tries.entry(key.clone()).or_insert((tile, Instant::now(), held));
    if e.0 != tile || held != e.2 { *e = (tile, Instant::now(), held); }
    if e.1.elapsed() > Duration::from_secs(10) { tries.remove(&key); return true; }
    false
}

/// what a fighter does for Prayer in the respawn gap
#[derive(Debug, PartialEq)]
pub enum BoneStep { Bury(usize), Take(i32, i32) }
/// Prayer in the respawn gap (call it only when there is nothing to fight): bury a bone the farm picked up (`c.g_bones_owed`;
/// never with `keep` set, a quest that keeps bones), else take the bones on one of our own recent kill tiles (within
/// a tile: a cow is 2x2) that isn't barred, with a free slot.
pub fn bone_step(w: &World, pen: &Pen, c: &DuelCtl, keep: bool) -> Option<BoneStep> {
    if c.g_target.is_some() { return None; }
    if !keep && c.g_bones_owed > 0 { if let Some(slot) = w.inv.first_slot(pen.bones) { return Some(BoneStep::Bury(slot)); } }
    if w.free_slots() == 0 { return None; }
    let bad = |t: (i32, i32)| c.g_bad_tiles.iter().any(|(b, _)| *b == t);
    let mine = |t: (i32, i32)| c.g_kills.iter().any(|(k, at)| at.elapsed() < BONES_FOR && (k.0 - t.0).abs().max((k.1 - t.1).abs()) <= 1);
    w.objs.iter().filter(|(t, v)| pen.contains(t.0, t.1) && w.dist(t.0, t.1) <= 12 && v.iter().any(|(o, _)| *o == pen.bones) && !bad(**t) && mine(**t))
        .map(|(t, _)| *t).min_by_key(|t| (w.dist(t.0, t.1), *t)).map(|(x, z)| BoneStep::Take(x, z))
}
/// each runner's hide count on its last think (a drop to 0 at the bank = a banked load)
static HIDES_SEEN: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);

/// counters for the status file
#[derive(Default)]
pub struct FarmStats { pub kills: HashMap<&'static str, u64>, pub kill_times: Vec<(Instant, &'static str)>, pub hides_banked: u64, pub trips: u64,
    /// fighter → its kills' times (the last hour: kills per hour per Steel)
    pub by_fighter: HashMap<String, Vec<Instant>>,
    /// talismans by kind: seen dropped on our kill tiles, picked up, banked, lost (gone from the pack away from a bank: a death)
    pub tal_dropped: HashMap<&'static str, u64>, pub tal_picked: HashMap<&'static str, u64>, pub tal_banked: HashMap<&'static str, u64>, pub tal_lost: HashMap<&'static str, u64> }
pub static STATS: LazyLock<Mutex<FarmStats>> = LazyLock::new(Default::default);
pub fn json(s: &Shared) -> serde_json::Value {
    let mut st = STATS.lock();
    st.kill_times.retain(|(t, _)| t.elapsed() < Duration::from_secs(3600));
    for v in st.by_fighter.values_mut() { v.retain(|t| t.elapsed() < Duration::from_secs(3600)); }
    let per = |p: &str, secs: u64| st.kill_times.iter().filter(|(t, n)| *n == p && t.elapsed().as_secs() < secs).count();
    serde_json::json!({ "on": true, "kills": st.kills, "cows_10m": per("cows", 600), "chickens_10m": per("chickens", 600),
        "cows_60m": per("cows", 3600), "chickens_60m": per("chickens", 3600), "hides_banked": st.hides_banked, "runner_trips": st.trips,
        "kills_60m": PENS.iter().map(|p| (p.name, per(p.name, 3600))).collect::<HashMap<_, _>>(),
        "fighter_kills_60m": st.by_fighter.iter().map(|(n, v)| (n.clone(), v.iter().filter(|t| t.elapsed() < Duration::from_secs(3600)).count())).collect::<HashMap<_, _>>(),
        "talismans": { "dropped": st.tal_dropped, "picked": st.tal_picked, "banked": st.tal_banked, "lost": st.tal_lost },
        "desk": hide_owner(s), "hide_desk": crate::desk::status(s, &HIDE_DESK), "shifts": shifts_json(s) })
}

/// A throttled (5 min per fighter) FARM GATE line: why the fight tick did not run or handed back
pub fn gate_note(name: &str, w: &World, why: &str) {
    static NOTE: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
    let mut t = NOTE.lock();
    if t.get(name).is_none_or(|i| i.elapsed() > Duration::from_secs(300)) {
        t.insert(name.to_string(), Instant::now());
        eprintln!("[rcarmy] {name}: FARM GATE at {:?}: {why}", w.pos());
    }
}

/// the least time between two Slayer-pen hand-backs for 'no target' (each lifts the unreachable bars)
const HAND_BACK_GAP: Duration = Duration::from_secs(300);
/// per fighter: when the tick last handed a Slayer pen back for 'no target far from the camp'. fighter_plan walks to the camp only
/// for that (until 2026-12-11 it did so whenever the fighter stood 5+ tiles from the camp, so the planner pulled Ada/Bo Steel back
/// from every ice warrior they chased north of the camp, ~500 four-second trips in 3 h, BACKLOG 34)
static HANDED_BACK: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// fighter -> the refused npc's tile it Travels to (a shut door between them) and when the tick handed back for it
static DOOR_TRIP: LazyLock<Mutex<HashMap<String, ((i32, i32), Instant)>>> = LazyLock::new(Default::default);
const DOOR_TRIP_GAP: Duration = Duration::from_secs(20);
/// the door trip the tick just handed back for (within 5 s), if any
fn door_trip(name: &str) -> Option<Vec<Action>> {
    let (to, at) = *DOOR_TRIP.lock().get(name)?;
    (at.elapsed() < Duration::from_secs(5)).then(|| vec![Action::Travel(crate::webwalk::render::Goal::near(0, to.0, to.1, 0))])
}

/// One think for a fighter in farm mode. Returns false when not in its pen (the planner walks it there).
/// can the bot walk to this tile within a few steps more than the straight line, doors shut (no map data: yes)?
fn walk_near(w: &World, to: (i32, i32)) -> bool {
    let Some(p) = w.pos() else { return true };
    let r = (w.dist(to.0, to.1) + 4).min(24);
    crate::webwalk::render::Goal::near(p.2, to.0, to.1, r).reached_pos((p.2, p.0, p.1))
}
pub fn tick(name: &str, w: &World, out: &mut Out, c: &mut DuelCtl, hp_now: u8, hp_max: u8) -> bool {
    let Some(pen) = pen_for(name, w) else { return false };
    let throttle = |t: &Option<Instant>, ms: u128| t.is_none_or(|t| t.elapsed().as_millis() >= ms);
    if w.main_if.is_some() { if throttle(&c.g_close, 1200) { out.close_modal(); c.g_close = Some(Instant::now()); } return true; }
    // (a fighter with loot due at the bank hands back to the planner: loot_bank_plan walks it there and back)
    note_talismans(name, w);
    // (and one handing its loot to the pen's runner: loot_due; fighter_plan walks it to the meet, loot_giver_tick trades)
    if !pen.here(w) || retreat(pen, w) || !bankable_loot(name, w, pen).is_empty() || loot_due(name, w).is_some() {
        if pen.here(w) { gate_note(name, w, &format!("tick hands back: retreat {} bankable {:?} loot_due {} (pen {})", retreat(pen, w), bankable_loot(name, w, pen), loot_due(name, w).is_some(), pen.name)); }
        release(name); return false;
    }

    // bones we owe a bury: what the held count rose by just after our own bone pickup (never a quest's bones)
    let held_bones = w.inv.count(pen.bones);
    if held_bones > c.g_bones_held && c.g_bone_take.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) { c.g_bones_owed += held_bones - c.g_bones_held; }
    else if held_bones < c.g_bones_held { c.g_bones_owed = c.g_bones_owed.saturating_sub(c.g_bones_held - held_bones); }
    c.g_bones_owed = c.g_bones_owed.min(held_bones);
    c.g_bones_held = held_bones;
    c.g_kills.retain(|(_, t)| t.elapsed() < BONES_FOR);

    if hp_now * if pen.food > 0 { 3 } else { 2 } < hp_max * if pen.food > 0 { 2 } else { 1 } {
        // (every food the supply round can hand over: a shift's bank/pantry food is lobster and the like, which the farm FOOD list lacked: Cy Smith held 2 and died uneaten, 2026-11-26)
        let foods: Vec<u16> = crate::quest::survive::FOOD.iter().map(|(o, _)| *o).collect();
        if let Some((o, slot)) = foods.iter().find_map(|o| w.inv.first_slot(*o).map(|s| (*o, s))) {
            // (p_delay: the server drops prayer buttons read in the next tick, so only on a frame the flick can skip;
            // below a third of hp, at once)
            if throttle(&c.g_eat, 1800) && (c.flick.may_delay(w.frames, crate::duel::prayer_mask(w)) || hp_now * 3 < hp_max) {
                out.op_held1(o, slot); c.g_eat = Some(Instant::now()); c.g_busy_frame = Some(w.frames); return true;
            }
        }
    }

    // refusals since our last op: "Someone else is fighting that." (single-way combat) or "I can't reach that!" (behind
    // a fence: the east field has inner fences; ~1,000 refusals in 10 min with a 10 s bar, 2026-11-17)
    let busy = c.last_op.is_some() && w.msg_since(c.g_op_seq, "Someone else is fighting that");
    let unreachable = w.msg_since(c.g_op_seq, "I can't reach that");
    let loot_unreachable = unreachable && c.g_loot_tile.is_some();
    let npc_unreachable = unreachable && c.g_loot_tile.is_none() && c.last_op.is_some();
    if loot_unreachable { if let Some(t) = c.g_loot_tile.take() { c.g_bad_tiles.push((t, Instant::now())); } c.g_op_seq = w.msg_seq; }
    // bad loot tiles for 2 min; npcs barred: (-1, nid) someone else's fight, 10 s; (-2, nid) unreachable, 10 min
    c.g_bad_tiles.retain(|(b, t)| t.elapsed() < Duration::from_secs(bar_secs(b.0)));

    // "I'm already under attack!" (single-way Wilderness pen): our target isn't the npc hitting us, and every re-attack (the flick's
    // OPNPC2 too) on it is refused: retarget to the attacker (Gus, Ada, Fen Steel stood 6 min at the hobgoblins, 2026-11-26)
    if c.last_op.is_some() && w.msg_since(c.g_op_seq, "already under attack") {
        let me = w.pos().map(|p| (p.0, p.1)).unwrap_or_default();
        let att = crate::exec::attacker_of(&w.npcs.list, me, w.pid).filter(|n| pen.npcs.contains(&n.ntype)).map(|n| n.nid);
        c.g_op_seq = w.msg_seq;
        if let Some(nid) = att.filter(|n| Some(*n) != c.g_target) {
            let mut claims = CLAIMS.lock();
            if let Some(t) = c.g_target { claims.remove(&t); }
            claims.insert(nid, (name.to_string(), Instant::now()));
            eprintln!("[rcarmy] {name}: FIGHT retarget {:?} -> attacker #{nid} (already under attack)", c.g_target);
            c.g_target = Some(nid); c.g_target_at = None; c.last_op = None;
        }
    }
    // our current target first (before looting: a cow's hide pickup outlasted the kill check, so no cow kill was counted)
    let visible = |nid: u16| w.npcs.list.iter().any(|n| n.nid == nid && pen.npcs.contains(&n.ntype));
    {
        let mut claims = CLAIMS.lock();
        claims.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(5));
        if let Some(t) = c.g_target {
            let gone = !visible(t);
            if (busy || npc_unreachable) && !gone {
                if npc_unreachable {
                    // BACKLOG 36 diagnostic: one line per refusal, at most one per fighter per 30 s (warriors pen: half the targets end here)
                    static RF: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
                    let mut rf = RF.lock();
                    if rf.get(name).is_none_or(|i| i.elapsed() > Duration::from_secs(30)) {
                        rf.insert(name.to_string(), Instant::now());
                        let me = w.pos().map(|p| (p.0, p.1, p.2));
                        let now_at = w.npcs.list.iter().find(|n| n.nid == t).map(|n| (n.x, n.z));
                        let prior = c.g_bad_tiles.iter().filter(|(b, _)| b.0 == -2 && b.1 == t as i32).count();
                        let bars = c.g_bad_tiles.iter().filter(|(b, _)| b.0 == -2).count();
                        eprintln!("[rcarmy] {name}: FARM refused \"I can't reach that\" in {}: npc #{t} at {now_at:?} (picked at {:?}), me {me:?}, dist {:?}, last_op {:?} s ago, still {:?} s, bar stage: #{t} barred {prior}x, {bars} unreachable bars held",
                            pen.name, c.g_target_at, now_at.map(|(x, z)| w.dist(x, z)), c.last_op.map(|o| o.elapsed().as_secs()), c.g_still.map(|(_, s)| s.elapsed().as_secs()));
                    }
                }
                // a refused npc a few tiles off stands behind a shut door (the Al Kharid palace's inner room: 1-3 tiles away through door
                // 1506/1508, BACKLOG 36): hand back once per DOOR_TRIP_GAP, the plan Travels to its tile (webwalk opens the door, it stays
                // open 500 ticks for everyone) and the unreachable bars are lifted. A second refusal inside the gap bars it as before.
                let door_to = w.npcs.list.iter().find(|n| n.nid == t).map(|n| (n.x, n.z))
                    .filter(|&(x, z)| npc_unreachable && pen.contains(x, z) && w.dist(x, z) <= 8 && w.pos().is_some_and(|p| p.2 == 0));
                // (slayer pens too since 2026-12-12: Bo Steel stood 1 tile from a dark warrior behind a Dark Warriors' Fortress door for 60 min, camp on his side
                // so no hand-back. A longer gap there: the ice warriors loop of BACKLOG 34 must not return as a trip every 20 s)
                let gap = if pen.name.starts_with("slayer") { DOOR_TRIP_GAP * 3 } else { DOOR_TRIP_GAP };
                if let Some(to) = door_to.filter(|_| DOOR_TRIP.lock().get(name).is_none_or(|(_, i)| i.elapsed() > gap)) {
                    DOOR_TRIP.lock().insert(name.to_string(), (to, Instant::now()));
                    eprintln!("[rcarmy] {name}: FARM door trip in {}: npc #{t} at {to:?} refused, me {:?}; Travel to it", pen.name, w.pos());
                    c.g_bad_tiles.retain(|(b, _)| b.0 != -2); c.g_walk = None; c.g_op_seq = w.msg_seq;
                    claims.remove(&t); c.g_target = None; c.g_target_at = None;
                    return false;
                }
                c.g_bad_tiles.push(((if busy { -1 } else { -2 }, t as i32), Instant::now()));
                c.g_op_seq = w.msg_seq;
                claims.remove(&t); c.g_target = None; c.g_target_at = None;
            } else if gone {
                if c.last_op.is_some_and(|o| o.elapsed() < Duration::from_secs(30)) && c.xp_seen.1.is_some_and(|x| x.elapsed() < Duration::from_secs(8)) {
                    let mut st = STATS.lock(); *st.kills.entry(pen.name).or_default() += 1; st.kill_times.push((Instant::now(), pen.name)); c.g_kill_n += 1;
                    st.by_fighter.entry(name.to_string()).or_default().push(Instant::now());
                    if pen.name == DARK_WIZARDS.name { eprintln!("[rcarmy] {name}: WIZARD kill {} (npc {}, at {:?}; pen kills so far {})", c.g_kill_n, TARGET_TYPE.lock().get(name).copied().unwrap_or(0), c.g_target_at, st.kills.get(pen.name).copied().unwrap_or(0)); }
                    if let Some(at) = c.g_target_at { c.g_kills.push((at, Instant::now())); note_kill(name, at); } // its bones land here
                    eprintln!("[rcarmy] {name}: FARM kill in {} (#{})", pen.name, c.g_kill_n); // one line per kill: pen-hour kills from the log
                }
                claims.remove(&t); c.g_target = None; c.g_target_at = None;
            } else {
                claims.insert(t, (name.to_string(), Instant::now()));
                c.g_target_at = w.npcs.list.iter().find(|n| n.nid == t).map(|n| (n.x, n.z));
                // a target we keep attacking while standing on one tile, 3+ tiles from it, unhurt and with no xp for 15 s, is behind
                // a door or fence the server did not refuse with a message (Ada Steel stood 110 min at the Rogues' Castle door,
                // 2026-12-09): bar it 10 min like "I can't reach that"
                let me = w.pos().map(|p| (p.0, p.1)).unwrap_or_default();
                { static TN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
                  let mut t = TN.lock();
                  if t.get(name).is_none_or(|i| i.elapsed() > Duration::from_secs(60)) {
                    t.insert(name.to_string(), Instant::now());
                    eprintln!("[rcarmy] {name}: FARM target #{t0} in {} at {:?}, me {me:?}, last_op {:?} s ago, xp_seen {:?} s ago, hurt {:?} s ago, still {:?} s, msgs {:?}", pen.name, c.g_target_at,
                        c.last_op.map(|o| o.elapsed().as_secs()), c.xp_seen.1.map(|o| o.elapsed().as_secs()), w.hurt_at.map(|o| o.elapsed().as_secs()), c.g_still.map(|(_, s)| s.elapsed().as_secs()),
                        w.recent.iter().rev().take(2).map(|(_, m)| m.as_str()).collect::<Vec<_>>(), t0 = c.g_target.unwrap_or(0));
                  } }
                let far = c.g_target_at.is_some_and(|(x, z)| w.dist(x, z) >= 3);
                let fighting = c.xp_seen.1.is_some_and(|x| x.elapsed().as_secs() < 15) || w.hurt_at.is_some_and(|t| t.elapsed().as_secs() < 15);
                match c.g_still { Some((at, _)) if at == me && far && !fighting => {}, _ => c.g_still = Some((me, Instant::now())) }
                if c.g_still.is_some_and(|(_, since)| since.elapsed().as_secs() >= 15) && c.last_op.is_some() {
                    eprintln!("[rcarmy] {name}: FARM target #{t} unreachable (no progress 15 s at {me:?}, npc at {:?}, pen {}): barred 10 min", c.g_target_at, pen.name);
                    c.g_bad_tiles.push(((-2, t as i32), Instant::now()));
                    claims.remove(&t); c.g_target = None; c.g_target_at = None; c.g_still = None;
                }
            }
        }
    }

    // loot: what is_loot names (hides capped so a load always fits a runner; stackables need no free slot once held)
    // (a combat-shift fighter takes no loot: it banks nothing a gatherer needs, and the hide desk serves the Steels only)
    let shift = on_shift(name);
    let room = |o: u16| !shift && if o == COW_HIDE { w.inv.count(COW_HIDE) < HIDE_CAP && w.free_slots() > 0 } else { w.free_slots() > 0 || (stacks(o) && w.has(o)) };
    // talismans: any pen, with a free slot (they don't stack); the drop is logged once (TALISMAN line)
    if !shift && w.free_slots() > 0 { talisman_seen(name, w, pen); }
    // bones: below PROTECT_PRAYER we take them only to bury them (bone_step's own-kill rule), so not here
    let bury = buries(w);
    if !shift && c.g_target.is_none() {
        let bad = c.g_bad_tiles.clone();
        let want = |o: u16| is_loot(o, pen) && !(is_bones(o) && buries_obj(w, o)) && room(o);
        let loot = w.objs.iter().filter(|((x, z), _)| w.dist(*x, *z) <= 8 && pen.contains(*x, *z) && !bad.iter().any(|(b, _)| *b == (*x, *z)))
            .filter_map(|(t, v)| v.iter().find(|(o, _)| want(*o)).map(|(o, _)| (*t, *o))).min_by_key(|((x, z), o)| (talisman(*o).is_none(), w.dist(*x, *z)));
        if let Some(((x, z), obj)) = loot {
            if stale_pile(name, obj, (x, z), w.inv.count(obj)) { c.g_bad_tiles.push(((x, z), Instant::now())); return true; }
            if throttle(&c.g_loot, 1200) { out.take_obj_walk(x, z, obj, true); c.g_loot = Some(Instant::now()); c.g_loot_tile = Some((x, z)); c.g_op_seq = w.msg_seq; }
            return true;
        }
    }
    // Prayer below PROTECT_PRAYER (user, 2026-11-25: "they should bury their bones"): every bone held is buried at once, and
    // our own kills' bones are taken before the next target (bone_step: the kill tile, the stale-pile skip). Never a quest's.
    if bury && c.g_target.is_none() {
        let qk = crate::quest::role::keeps(name);
        if let Some((o, slot)) = [BONES, BIG_BONES].iter().filter(|o| !qk.contains(o) && buries_obj(w, **o)).find_map(|o| w.inv.first_slot(*o).map(|s| (*o, s))) {
            if throttle(&c.g_bury, 1200) && c.flick.may_delay(w.frames, crate::duel::prayer_mask(w)) { out.op_held1(o, slot); c.g_bury = Some(Instant::now()); c.g_busy_frame = Some(w.frames); }
            return true;
        }
        if let Some(BoneStep::Take(x, z)) = bone_step(w, pen, c, true).filter(|_| buries_obj(w, pen.bones)) {
            if stale_pile(name, pen.bones, (x, z), held_bones) { c.g_bad_tiles.push(((x, z), Instant::now())); return true; }
            if throttle(&c.g_loot, 1200) {
                out.take_obj_walk(x, z, pen.bones, true); c.g_loot = Some(Instant::now()); c.g_bone_take = c.g_loot; c.g_loot_tile = Some((x, z)); c.g_op_seq = w.msg_seq;
            }
            return true;
        }
    }

    let mut claims = CLAIMS.lock();
    if c.g_target.is_none() {
        let barred = |nid: u16| c.g_bad_tiles.iter().any(|(b, _)| b.0 < 0 && b.1 == nid as i32);
        let pick = w.npcs.list.iter().filter(|n| pen.npcs.contains(&n.ntype) && pen.contains(n.x, n.z) && !barred(n.nid)
                && claims.get(&n.nid).is_none_or(|(who, _)| who == name))
            // one it can walk to first (doors shut: the map's walls), then the nearest: a warrior 1 tile away behind a
            // palace wall answers "I can't reach that!" and takes a 10 min bar (BACKLOG 36, 2026-12-12)
            .min_by_key(|n| (!walk_near(w, (n.x, n.z)), w.dist(n.x, n.z))).map(|n| (n.nid, (n.x, n.z), n.ntype))
            // a cross-pod hand-over waits for us (handover.rs starts between fights): no new fight, so there is a gap to start in
            .filter(|_| !crate::handover::pending(name));
        match pick {
            Some((nid, at, ntype)) => {
                // instrument (BACKLOG 36): a pick it cannot walk to means every walkable one was barred, claimed or dead
                if !walk_near(w, at) {
                    static WN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
                    let mut t = WN.lock();
                    if t.get(name).is_none_or(|i| i.elapsed() > Duration::from_secs(30)) {
                        t.insert(name.to_string(), Instant::now());
                        let zone: Vec<_> = w.npcs.list.iter().filter(|n| pen.npcs.contains(&n.ntype) && pen.contains(n.x, n.z)).collect();
                        let walk = zone.iter().filter(|n| walk_near(w, (n.x, n.z))).count();
                        let walk_free = zone.iter().filter(|n| walk_near(w, (n.x, n.z)) && !barred(n.nid) && claims.get(&n.nid).is_none_or(|(who, _)| who == name)).count();
                        let walk_barred = zone.iter().filter(|n| walk_near(w, (n.x, n.z)) && barred(n.nid)).count();
                        eprintln!("[rcarmy] {name}: FARM pick beyond a wall #{nid} at {at:?} in {} (me {:?}; in zone {}, walkable {walk}: free {walk_free}, barred {walk_barred})", pen.name, w.pos(), zone.len());
                    }
                }
                { static PN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
                  let mut t = PN.lock();
                  if t.get(name).is_none_or(|i| i.elapsed() > Duration::from_secs(120)) {
                    t.insert(name.to_string(), Instant::now());
                    let seen = w.npcs.list.iter().filter(|n| pen.npcs.contains(&n.ntype)).count();
                    let barred_n = c.g_bad_tiles.iter().filter(|(b, _)| b.0 < 0).count();
                    eprintln!("[rcarmy] {name}: FARM pick #{nid} at {at:?} in {} (seen {seen}, barred {barred_n}, me {:?})", pen.name, w.pos());
                  } }
                TARGET_TYPE.lock().insert(name.to_string(), ntype); idle_note(name, pen, w.base_level(0).max(w.base_level(2)), false); claims.insert(nid, (name.to_string(), Instant::now())); drop(claims); c.g_target = Some(nid); c.g_target_at = Some(at); c.last_op = None; }
            None => {
                idle_note(name, pen, w.base_level(0).max(w.base_level(2)), true);
                // instrument (Ora/Tam Steel stood in the chicken pen 30+ min, 2026-11-23): why no target, once per 2 min
                { static NOTE: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
                  let mut t = NOTE.lock();
                  if t.get(name).is_none_or(|i| i.elapsed() > Duration::from_secs(120)) {
                    t.insert(name.to_string(), Instant::now());
                    let seen = w.npcs.list.iter().filter(|n| pen.npcs.contains(&n.ntype)).count();
                    let inpen = w.npcs.list.iter().filter(|n| pen.npcs.contains(&n.ntype) && pen.contains(n.x, n.z)).count();
                    let barred = c.g_bad_tiles.iter().filter(|(b, _)| b.0 < 0).count();
                    eprintln!("[rcarmy] {name}: FARM no target in {} (npcs of type seen {seen}, in zone {inpen}, claimed {}, barred {barred}, at {:?}, hp {hp_now}/{hp_max}, last_op {})",
                        pen.name, claims.len(), w.pos(), c.last_op.is_some());
                  } }
                drop(claims);
                // a Slayer pen's camp can lie behind a door (Rogues' Castle, Ada Steel stood at the door 3289,3930 with all ten rogues barred as
                // "can't reach", 2026-12-09): hand back, fighter_plan Travels (webwalk opens doors) and the bars are lifted for the new spot
                // (once per HAND_BACK_GAP per fighter: the lifted bars made Ada/Bo Steel re-pick the same unreachable ice warriors north of the
                // camp, "I can't reach that" barred them, no target 5 tiles from the camp, hand back, bars lifted, Travel, again: ~500 four-second
                // trips in 3 h, BACKLOG 34. Inside the gap the plain walk below returns it and the bars stay)
                let hand_back_due = { static HB: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
                    let mut t = HB.lock();
                    let due = t.get(name).is_none_or(|i| i.elapsed() > HAND_BACK_GAP);
                    if due { t.insert(name.to_string(), Instant::now()); HANDED_BACK.lock().insert(name.to_string(), Instant::now()); }
                    due };
                if pen.name.starts_with("slayer") && w.dist(pen.camp.0, pen.camp.1) > 4 && hand_back_due {
                    c.g_bad_tiles.retain(|(b, _)| b.0 >= 0); c.g_walk = None;
                    gate_note(name, w, &format!("no target in {}: Travel to camp {:?}", pen.name, pen.camp));
                    return false;
                }
                if w.dist(pen.camp.0, pen.camp.1) > 4 && throttle(&c.g_walk, 3000) { out.move_click(pen.camp.0, pen.camp.1, true); c.g_walk = Some(Instant::now()); }
                return true;
            }
        }
    } else { drop(claims); }
    let Some(nid) = c.g_target else { return true };
    // first op at once; re-attack only when nothing has happened for a while
    let quiet = c.xp_seen.1.is_none_or(|t| t.elapsed().as_millis() > 3600) && w.hurt_at.is_none_or(|t| t.elapsed().as_millis() > 3600);
    if c.last_op.is_none() || (quiet && throttle(&c.last_op, 2400)) {
        if c.last_op.is_none() { crate::duel::prayers_before_attack(w, out, c, nid); }
        out.op_npc(2, nid); c.last_op = Some(Instant::now()); c.g_op_seq = w.msg_seq; c.g_loot_tile = None;
    }
    true
}

/// fighter → the npc type it is fighting (for the TALISMAN line), and its recent kills: (tile, npc type, when)
static TARGET_TYPE: LazyLock<Mutex<HashMap<String, u16>>> = LazyLock::new(Default::default);
static KILLED: LazyLock<Mutex<HashMap<String, Vec<((i32, i32), u16, Instant)>>>> = LazyLock::new(Default::default);
/// talisman piles already logged: (x, z, obj) → first seen (a drop lasts 200 ticks)
static TAL_LOGGED: LazyLock<Mutex<HashMap<(i32, i32, u16), Instant>>> = LazyLock::new(Default::default);
fn note_kill(name: &str, at: (i32, i32)) {
    let ntype = TARGET_TYPE.lock().get(name).copied().unwrap_or(0);
    let mut k = KILLED.lock();
    let v = k.entry(name.to_string()).or_default();
    v.retain(|(_, _, t)| t.elapsed() < BONES_FOR);
    v.push((at, ntype, Instant::now()));
}
/// A talisman on (or a tile from) one of our own recent kill tiles: log it once, count it dropped.
fn talisman_seen(name: &str, w: &World, pen: &Pen) {
    let kills = KILLED.lock().get(name).cloned().unwrap_or_default();
    if kills.is_empty() { return; }
    let mut logged = TAL_LOGGED.lock();
    logged.retain(|_, t| t.elapsed() < Duration::from_secs(300));
    for ((x, z), v) in w.objs.iter() {
        for (o, _) in v {
            let Some(kind) = talisman(*o) else { continue };
            let Some((_, ntype, _)) = kills.iter().find(|(k, _, t)| t.elapsed() < BONES_FOR && (k.0 - x).abs().max((k.1 - z).abs()) <= 1) else { continue };
            if logged.contains_key(&(*x, *z, *o)) { continue; }
            logged.insert((*x, *z, *o), Instant::now());
            let mut st = STATS.lock();
            *st.tal_dropped.entry(kind).or_default() += 1;
            eprintln!("[rcarmy] {name}: TALISMAN {kind} dropped by npc {ntype} at {x},{z} ({} pen; dropped so far {:?})", pen.name, st.tal_dropped);
        }
    }
}
/// each fighter's held talismans on its last look: a rise is a pickup, a fall at a bank is a deposit, a fall elsewhere a loss
static TAL_HELD: LazyLock<Mutex<HashMap<String, Vec<(u16, u32)>>>> = LazyLock::new(Default::default);
fn note_talismans(name: &str, w: &World) {
    let now: Vec<(u16, u32)> = TALISMANS.iter().map(|(t, _)| (*t, w.inv.count(*t))).collect();
    let prev = TAL_HELD.lock().insert(name.to_string(), now.clone());
    let Some(prev) = prev else { return };
    let at_bank = crate::fleet::BANKS.iter().any(|b| w.dist(b.1, b.2) <= 8);
    for ((o, n), (_, p)) in now.iter().zip(prev.iter()) {
        if n == p { continue; }
        let kind = talisman(*o).unwrap_or("?");
        let mut st = STATS.lock();
        let (what, m) = if n > p { ("picked up", &mut st.tal_picked) } else if at_bank { ("banked", &mut st.tal_banked) } else { ("lost", &mut st.tal_lost) };
        *m.entry(kind).or_default() += n.abs_diff(*p) as u64;
        eprintln!("[rcarmy] {name}: TALISMAN {what} {} {kind} at {:?} (picked {:?}, banked {:?}, lost {:?})", n.abs_diff(*p), w.pos(), st.tal_picked, st.tal_banked, st.tal_lost);
    }
}
/// free this fighter's claims (left the pen, died, mode switched)
pub fn release(name: &str) { CLAIMS.lock().retain(|_, (who, _)| who != name); }

/// A cow fighter hands its hides to the runner: enough to be worth a trade, or a trade already under way.
/// (`s` is the caller's Shared guard: nothing here locks it again)
pub fn giving(name: &str, w: &World, s: &Shared) -> bool {
    if !pen_of(name).is_some_and(|p| p.name == COWS.name) || !COWS.here(w) { return false; }
    let Some(owner) = hide_owner(s) else { return false };
    if !can_hold(s, &owner, false) { return false; }
    // (not merely queued: a fighter that queued with 2 hides stood at the desk instead of fighting, 2026-11-17. The
    // current partner gives with or without hides in view: offered hides leave the inventory, and a fight op in the
    // gap between the two trade screens closes the trade)
    let current = s.desks.get(HIDE_DESK.name).is_some_and(|d| d.current.as_deref() == Some(name));
    in_trade(w) || current || w.inv.count(COW_HIDE) >= GIVE_AT || (w.has(COW_HIDE) && w.free_slots() == 0)
}

/// per-session control for the hide desk: the engine's DeskCtl (runner or fighter) and the fighter's walk to the line
#[derive(Default)]
pub struct HideCtl { pub desk: DeskCtl, walked: Option<Instant> }

/// a hide runner that can hold the desk: online, standing at it, and (`room`) space for a full load
fn can_hold(s: &Shared, n: &str, room: bool) -> bool {
    s.roster.iter().any(|m| m.name == n && m.job == Job::HideRunner && !m.retired)
        && s.live.get(n).is_some_and(|l| l.online && l.pos.is_some_and(|(x, z, lv)| lv == 0 && (x - DESK.0).abs().max((z - DESK.1).abs()) <= 3)
            && (!room || 28u32.saturating_sub(l.inv.len() as u32) >= HIDE_CAP))
}
/// the hide runner holding the desk (kept in Shared.desks, not a module static: a hot reload re-resolves it)
pub fn hide_owner(s: &Shared) -> Option<String> { s.desks.get(HIDE_DESK.name).and_then(|d| d.owner.clone()) }
/// A runner's think: the holder keeps the desk while it can hold it; mid-turn it keeps it even without room (the load
/// it is taking fills it, and handing the turn to the other runner would judge that trade by the wrong inventory).
/// Otherwise the first runner in roster order that can hold it takes it.
fn resolve_owner(s: &mut Shared) -> Option<String> {
    let busy = s.desks.get(HIDE_DESK.name).is_some_and(|d| d.current.is_some());
    let prev = hide_owner(s);
    let keep = prev.clone().filter(|o| can_hold(s, o, !busy));
    let owner = keep.or_else(|| s.roster.iter().filter(|m| m.job == Job::HideRunner && !m.retired).map(|m| m.name.clone()).find(|n| can_hold(s, n, true)));
    let d = s.desks.entry(HIDE_DESK.name).or_default();
    // the holder left mid-turn (a random event's "danger", offline): the turn goes back to the front of the line, so the
    // next holder picks it afresh with its own counts (the old turn's counts and message seq are the old holder's)
    if prev.is_some() && owner != prev { if let Some(c) = d.current.take() { d.queue.push_front(c); } }
    d.owner = owner.clone();
    owner
}
/// what a fighter's turn moves: every hide it holds (none left: skip it)
fn hide_load(s: &Shared, _: &DeskSpec, partner: &str) -> Option<Load> {
    s.live.get(partner).is_some_and(|l| l.inv.iter().any(|(o, _)| *o == COW_HIDE)).then(|| vec![(COW_HIDE, 0)])
}

/// Fighter side of the hide desk (rcarmy, a cow fighter's think): while `giving`, wait in line next to the desk, and on
/// its turn desk::partner_tick walks to the runner, asks once, offers every hide and accepts both screens. Not giving:
/// out of the line.
pub fn giver_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, hc: &mut HideCtl, giving: bool) {
    if !giving {
        if !in_trade(w) && crate::desk::in_line(sh, &HIDE_DESK, name) { crate::desk::leave(sh, &HIDE_DESK, name); }
        return;
    }
    // (bind first: partner_tick locks Shared)
    let owner = hide_owner(&sh.lock());
    let Some(owner) = owner else { return };
    crate::desk::partner_tick(name, &owner, &HIDE_DESK, &vec![(COW_HIDE, 0)], w, out, sh, &mut hc.desk);
    // in line: stand at the desk, so the turn starts next to the runner (a fighter at the far end of the field walks
    // ~20 tiles, more than the 12 s turn when out of run energy)
    let current = crate::desk::current(sh, &HIDE_DESK).as_deref() == Some(name);
    let gap = hc.desk.seen().is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
    if !current && !in_trade(w) && !gap && w.dist(DESK.0, DESK.1) > 3 && hc.walked.is_none_or(|t| t.elapsed() > Duration::from_millis(1800)) {
        out.move_click(DESK.0, DESK.1, true); hc.walked = Some(Instant::now());
    }
}

/// Saradomin altars on the ground floor (content maps: loc 409 `altar`, op1 Pray-at, `skill_prayer/scripts/altar.rs2` refills
/// prayer to the base level): Lumbridge church (m50_50 43,5) and Varrock church (m50_54 53,30). Banks restore nothing
pub const ALTARS: [(i32, i32); 2] = [(3243, 3205), (3253, 3486)];
pub const ALTAR_LOC: u16 = 409;
/// Prayer below half (docs/PRAYER.md: the combat prayers need 1+ point, and only an altar or a potion refills): the nearest
/// altar, from anywhere on the surface or in the Edgeville dungeon, the pen itself included. (Until 2026-11-26 a food pen's
/// fighter went only on its food trip and a dungeon fighter never: flicking, they eat ~0 food, so Kit Steel sat at the
/// giants on 1/37 points.) At most one try per 10 min per fighter, so a blocked altar can't loop.
fn altar_plan(name: &str, w: &World, pen: &Pen) -> Option<Vec<Action>> {
    let (pts, base) = (w.stats.get(&crate::duel::PRAYER).map(|s| s.1)?, w.base_level(crate::duel::PRAYER));
    if base < 4 || pts as u32 * 2 >= base as u32 || !(w.region() == Region::Surface || in_dungeon(w)) { return None; }
    static TRIED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
    let &(x, z) = ALTARS.iter().min_by_key(|a| w.dist(a.0, a.1))?;
    let mut t = TRIED.lock();
    if w.dist(x, z) > 3 {
        if t.get(name).is_some_and(|i| i.elapsed() < Duration::from_secs(600)) { return None; }
        return Some(vec![Action::Travel(crate::webwalk::render::Goal::near(0, x, z, 2))]);
    }
    t.insert(name.to_string(), Instant::now());
    eprintln!("[rcarmy] {name}: ALTAR praying at {x},{z} (prayer {pts}/{base})");
    Some(vec![Action::OpLocOnce { op: 1, id: ALTAR_LOC, x, z, timeout: 8 }])
}

/// Fighter planner in farm mode (army::plan, Job::Duelist). Before leaving the guard camp the fighter banks its guard
/// loot at the Falador west bank (iron daggers, bones: up to 23 slots, 2026-11-17); after that, only its pen's item is
/// ever picked up.
pub fn fighter_plan(name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    // Slayer: a gem, a task, the gem's Check (slayer.rs); then the fight below, in the task's pen
    if let Some(v) = crate::slayer::plan(name, w) { return v; }
    let Some(pen) = pen_for(name, w) else { return vec![] };
    note_talismans(name, w);
    let (fbank, fbooth) = food_bank(pen);
    if retreat(pen, w) { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, fbank.0, fbank.1, 2))]; }
    // a courier waiting at the meet with our ware: walk there (supply::courier_waiting)
    if let Some(spot) = crate::supply::courier_waiting(name, w) { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, spot.0, spot.1, 2))]; }
    // a load for the pen's loot runner: to its meet spot (loot_giver_tick asks and trades there), then back to the camp
    if let Some(spot) = loot_due(name, w).and(crate::courier::loot::spot_of(pen.runner)) {
        if w.dist(spot.0, spot.1) > 3 || w.pos().is_some_and(|p| p.2 != 0) { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, spot.0, spot.1, 2))]; }
        return vec![];
    }
    // (loot banking from the dungeon too: a giants Steel with a full pack and no runner stood in the pen with the planner
    // returning nothing, the bank trip being surface-only)
    if w.region() == Region::Surface || in_dungeon(w) {
        if let Some(bank) = loot_bank_plan(name, w, pen, rt) { return bank; }
    }
    // its own buys at the Champions' Guild (supply.rs): before the region checks (the shops are upstairs; the giants are underground)
    if let Some(v) = crate::supply::guild_plan(name, w, rt) { return v; }
    if w.region() == Region::Surface && !in_dungeon(w) {
        if let Some(bank) = gear_fetch_plan(name, w, rt) { return bank; }
    }
    if let Some(v) = altar_plan(name, w, pen) { return v; }
    if pen.here(w) { if let Some(v) = door_trip(name) { return v; } }
    // (a Slayer pen's camp behind a door: the tick handed back with no target, see tick; Travel opens the door)
    if pen.here(w) && pen.name.starts_with("slayer") && w.dist(pen.camp.0, pen.camp.1) > 4 && w.pos().is_some_and(|p| p.2 == 0)
        && HANDED_BACK.lock().get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
        return vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 2))];
    }
    if pen.here(w) || (w.region() != Region::Surface && !in_dungeon(w)) { return vec![]; }
    // short of food for a hard pen: the food desks first (courier.rs food: the pantry's fish by trade, best heal first; user,
    // 2026-11-26), the own bank only once that falls back (no desk known for a minute, nothing served in 10 min)
    // (called with 0 too: a want ends with its need, or a goblins detour would keep a stale meet want)
    {
        let short = if food_need(pen, w) > 0 && !in_dungeon(w) && food_held(w) < pen.food { (pen.food + 2).saturating_sub(food_held(w)).min(w.free_slots() as u32) } else { 0 };
        let mut lines = vec![];
        let t = crate::questsupply::trip(name, "farm", &[(crate::questsupply::FOOD, short)], w, &mut lines);
        for l in lines { eprintln!("[rcarmy] {l}"); }
        if let Some(crate::questsupply::Trip::Go(v)) = t { return v; }
    }
    if food_need(pen, w) > 0 && food_held(w) < pen.food && !in_dungeon(w) && can_fetch(name, w) {
        // the fallback: its food bank (Draynor: the way to Edgeville passes it; Edgeville for the Wilderness pen)
        if w.dist(fbank.0, fbank.1) > 6 { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, fbank.0, fbank.1, 2))]; }
        let best = crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.bank.count(*o) > 0).unwrap_or(crate::quest::survive::STAPLE);
        note_fetch(name, food_held(w));
        let n = w.inv.count(best) + (pen.food + 2).saturating_sub(food_held(w));
        crate::questsupply::log_bank_food(name, "FARM", false, best, n, &mut |l| eprintln!("[rcarmy] {l}"));
        return vec![Action::WalkNear(fbank.0, fbank.1, 1),
            Action::BankOps { booth: fbooth, ops: vec![BankOp::WithdrawN { obj: best, n }], timeout: 45 }];
    }
    // no bank food either: the cooks' food desk (cook_tick runs the trade once we stand there)
    if cook_hungry(pen, w) && !can_fetch(name, w) && cooks_ok(name) {
        if crate::courier::by_cooks(w, 10) { return vec![]; }
        if let Some(v) = crate::courier::to_cook_food(name, w, rt) { return v; }
    }
    if pen.from_spawn.is_empty() {
        // inside the Travel radius of the camp but outside the zone (Zed Steel stood at 3246,3243, 1 tile west of the goblin zone,
        // 17 min: the trip counts as arrived, tick says not here, 2026-11-23): step onto the camp itself
        if pen.near(w, 4) {
            static NOTE: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
            let mut t = NOTE.lock();
            if t.get(name).is_none_or(|i| i.elapsed() > Duration::from_secs(120)) { t.insert(name.to_string(), Instant::now()); eprintln!("[rcarmy] {name}: FARM at {:?} is outside {} zone: walking to camp {:?}", w.pos(), pen.name, pen.camp); }
            // (a Slayer pen's camp can lie behind a door, the Rogues' Castle: webwalk opens it, a plain walk never does)
            if pen.name.starts_with("slayer") { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 2))]; }
            return vec![Action::WalkNear(pen.camp.0, pen.camp.1, 2)]; // (radius 2: goblins crowd the camp tile, a walk to radius 1 timed out 3 tiles short, Ula/Sol/Wyn 2026-11-26; 3249-2 stays in the zone)
        }
        // an overflow site: one webwalk trip from anywhere on the surface (danger caps apply)
        return vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 3))];
    }
    let keep = |o: u16| FOOD.contains(&o) || o == crate::ids::COINS || o == crate::slayer::GEM || o == COW_HIDE || o == FEATHER || o == crate::duel::WOODEN_SHIELD;
    let near_fal = w.dist(crate::ids::FAL_WEST_BANK.0, crate::ids::FAL_WEST_BANK.1) <= 25;
    if near_fal {
        let mut junk: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keep(*o)).collect();
        junk.sort(); junk.dedup();
        if !junk.is_empty() {
            return vec![Action::WalkNear(crate::ids::FAL_WEST_BANK.0, crate::ids::FAL_WEST_BANK.1, 1),
                Action::BankOps { booth: crate::ids::FAL_WEST_BOOTH, ops: junk.into_iter().map(BankOp::DepositAll).collect(), timeout: 45 }];
        }
        // the named fal_west_bank_to_* routes stalled at the chicken pen's closed gate (3230,3302, 2026-11-24): webwalk opens doors
        return vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 3))];
    }
    // banked loot at a non-Falador bank: back to the pen in one trip (the routes start at Falador or the tower)
    if w.region() == Region::Surface && crate::fleet::BANKS.iter().any(|b| w.dist(b.1, b.2) <= 6) {
        return vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 3))];
    }
    // (spawn_* only from the spawn itself: inside Lumbridge castle its first leg is behind walls; to_tower handles the castle)
    if w.dist(crate::army::SPAWN.0, crate::army::SPAWN.1) <= 12 && on_route(rt, pen.from_spawn, w, 25) { return vec![Action::Route(pen.from_spawn.into())]; }
    if on_route(rt, pen.from_fal, w, 25) { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 3))]; }
    if on_route(rt, pen.from_tower, w, 25) { return vec![Action::Route(pen.from_tower.into())]; }
    let mut v = crate::army::to_tower(w, rt);
    v.push(Action::Route(pen.from_tower.into()));
    v
}
/// What a farm fighter keeps when its pack fills: food, coins, its gear, the hides (only in the cows pen: the hide desk takes
/// them there; 15 of 20 Steels carried 13 hides each into the giants and the Wilderness, 2026-11-25), and the wooden shield.
/// Bones are kept only by a Steel that buries them (below PROTECT_PRAYER: buried at once); at PROTECT_PRAYER and above they
/// are loot. Gear is kept except the leather armour pieces cows drop (chaps and the like: loot, not what the supply desk equips).
fn keeps_loot(o: u16, pen: &Pen, w: &World) -> bool {
    FOOD.contains(&o) || crate::quest::survive::FOOD.iter().any(|(f, _)| *f == o) || o == crate::ids::COINS || (o == COW_HIDE && pen.name == COWS.name)
        || o == crate::duel::WOODEN_SHIELD || (is_bones(o) && buries_obj(w, o)) || keeps_gear(o, w)
}

// ---------------------------------------------------------------- loot and Prayer (user, 2026-11-25)
// "ivo steel isn't picking up bones or other loot. We should have some runners to bank the loot and I think they should bury
// their bones." / "ivo has 43 prayer, it should also loot the bones for banking."
/// Protect from Melee: a Steel below this Prayer buries every bone at the pen as it drops; at it and above, bones are loot
/// for the runner (the bank keeps them for later)
pub const PROTECT_PRAYER: u8 = 43;
pub fn buries(w: &World) -> bool { w.base_level(crate::duel::PRAYER) < PROTECT_PRAYER }
/// This bone is buried (`buries`), unless it is big bones while the house reserves them for the Architect (the Iron Oath's toll,
/// toll.rs `reserve`, audit F4): then every Steel banks them through its pen's loot runner, whatever its Prayer.
pub fn buries_obj(w: &World, o: u16) -> bool { buries_with(buries(w), o, crate::toll::reserve(BIG_BONES)) }
pub fn buries_with(prayer_buries: bool, o: u16, big_bones_reserved: u32) -> bool { prayer_buries && !crate::hunts::keystone_drop(o) && !(o == BIG_BONES && big_bones_reserved > 0) }
pub fn is_bones(o: u16) -> bool { o == BONES || o == BIG_BONES }
/// unidentified herbs (content obj.pack: randomherb's table and the rest)
const HERBS: [u16; 14] = [199, 201, 203, 205, 207, 209, 211, 213, 215, 217, 219, 2485, 3049, 3051];
/// uncut sapphire, emerald, ruby, diamond, dragonstone (randomjewel)
const GEMS: [u16; 5] = [1623, 1621, 1619, 1617, 1631];
const LIMPWURT: u16 = 225;
/// the key halves (randomjewel), rune javelins (randomjewel)
const KEYS: [u16; 2] = [985, 987];
const RUNE_JAVELIN: u16 = 830;
fn rune(o: u16) -> bool { (554..=566).contains(&o) }
fn arrow(o: u16) -> bool { matches!(o, 884 | 886 | 888 | 890 | 892) }
/// one slot however many: coins, runes, arrows, javelins
pub fn stacks(o: u16) -> bool { o == crate::ids::COINS || rune(o) || arrow(o) || o == RUNE_JAVELIN || o == FEATHER }
/// adamant and rune drops (gear.json keys): worth a slot
fn high_gear(o: u16) -> bool { crate::gear::get(o).is_some_and(|g| g.key.starts_with("adamant") || g.key.starts_with("rune")) }
/// What a farm fighter picks up from its kills, in any pen (the hill giants' pen had `loot: 0`, so its Steels took only
/// talismans: coins, runes, herbs, gems, limpwurt roots and big bones stayed on the floor, Ivo Steel 2026-11-25). The junk
/// (iron and steel weapons and armour, beer, goblin mail) stays there. Bones: always (buried, or loot at PROTECT_PRAYER).
pub fn is_loot(o: u16, pen: &Pen) -> bool {
    (pen.loot != 0 && o == pen.loot) || talisman(o).is_some() || is_bones(o) || o == crate::ids::COINS || rune(o) || arrow(o) || o == RUNE_JAVELIN
        || HERBS.contains(&o) || GEMS.contains(&o) || KEYS.contains(&o) || o == LIMPWURT || high_gear(o) || o == crate::slayer::LARRANS_KEY || crate::hunts::hunt_loot(o) || crate::hunts::keystone_drop(o)
}
/// What a Steel hands its pen's loot runner (courier.rs loot): every kind in the pack it doesn't keep (keeps_loot; a quest's
/// own items stay). Coins stay with the Steel: one slot, and they fund its own rune gear (supply.rs guild_plan: Ada Steel
/// held 64,100 for a platelegs buy when her first load was due, 2026-11-25). A law or nature talisman goes with a load that is due anyway; alone it
/// sends the Steel to the bank at once (bankable_loot). Count 0 = all of that kind (desk.rs Load). Empty: nothing to give.
pub fn runner_load(name: &str, w: &World, pen: &Pen) -> Vec<(u16, u32)> {
    let keep = crate::quest::role::keeps(name);
    let mut kinds: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o)
        .filter(|o| *o != crate::ids::COINS && !keep.contains(o) && !keeps_loot(*o, pen, w) && tradeable(*o, pen)).collect();
    kinds.sort(); kinds.dedup();
    kinds.into_iter().map(|o| (o, 0)).collect()
}
/// What can go in a trade: the loot kinds, hides, feathers and gear a Smith makes or a shop sells. A quest leftover can't
/// (Mae Steel's witches' diary and door key are `tradeable=no`: her load never completed, 2026-11-25); the bank rule takes those.
fn tradeable(o: u16, pen: &Pen) -> bool {
    is_loot(o, pen) || o == COW_HIDE || o == FEATHER || crate::gear::get(o).is_some_and(|g| g.smith.is_some() || !g.shops.is_empty())
}
/// the pack slots a load fills (what `wts loot <n>` says; the runner needs that much room)
pub fn load_slots(w: &World, load: &[(u16, u32)]) -> u32 {
    load.iter().map(|(o, _)| if stacks(*o) { 1 } else { w.inv.slots.iter().flatten().filter(|(x, _)| x == o).count() as u32 }).sum()
}
/// a Steel asks its runner once its pack has this few free slots (and the load is worth a trip: LOAD_MIN slots)
pub const WTS_AT: usize = 6;
pub const LOAD_MIN: u32 = 4;
/// the pens with a loot runner, and where it meets their Steels (courier.rs loot): both near Edgeville, the nearest bank
pub fn has_runner(pen: &Pen) -> bool { !pen.runner.is_empty() }
/// a Steel's give: since, its load and slots at the ask, the last think a trade window was up
struct Giving { since: Instant, load: Vec<(u16, u32)>, slots: u32, window: Option<Instant>, runner: String }
static GIVING: LazyLock<Mutex<HashMap<String, Giving>>> = LazyLock::new(Default::default);
/// Steel → no runner until (its give ran out: the bank rule meanwhile)
static GIVE_OFF: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// a Steel's whole try to hand a load over (walk there, ask, trade); then GIVE_OFF_FOR on the bank rule
const GIVE_WAIT: Duration = Duration::from_secs(300);
const GIVE_OFF_FOR: Duration = Duration::from_secs(600);
/// The give decision, pure: due when the runner is open, the Steel is in its pen, its pack has WTS_AT free slots or fewer,
/// and the load fills LOAD_MIN slots or more.
pub fn wants_runner(runner_open: bool, in_pen: bool, free: usize, load_slots: u32) -> bool { runner_open && in_pen && free <= WTS_AT && load_slots >= LOAD_MIN }
/// diagnostic (2026-12-11): a Steel whose give is open and whose window is up, but whose side the caller skipped (rcarmy.rs): why
pub fn give_skipped_note(name: &str, w: &World, why: &str) {
    if !crate::army::in_trade(w) || !GIVING.lock().contains_key(name) { return; }
    static LAST: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
    let mut l = LAST.lock();
    if l.get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(10)) { return; }
    l.insert(name.to_string(), Instant::now());
    eprintln!("[rcarmy] {name}: LOOT give window up but loot_giver_tick skipped: {why}; on_shift {} quest_current {:?} partner {:?}", on_shift(name), crate::quest::role::current(name), crate::desk::window_partner(w));
}
/// A Steel with a load for its pen's loot runner (sticky from the first due look until the load is gone or GIVE_WAIT runs
/// out): the load. None: fight on (or bank it the old way while the runner is closed).
pub fn loot_due(name: &str, w: &World) -> Option<Vec<(u16, u32)>> {
    let pen = pen_for(name, w)?;
    // a give with its window up owns it: a shift or quest step starting mid-window dropped the Steel's side (no partner_tick,
    // so the confirm screen sat 20 s: Kit Steel/Cy Wright at loot_giants, 2026-12-11)
    if crate::army::in_trade(w) && GIVING.lock().contains_key(name) {
        let mut g = GIVING.lock(); let cur = g.get_mut(name).unwrap(); cur.window = Some(Instant::now()); return Some(cur.load.clone());
    }
    if !has_runner(pen) || on_shift(name) || crate::quest::role::current(name).is_some() { return None; }
    let load = runner_load(name, w, pen);
    let mut g = GIVING.lock();
    if let Some(cur) = g.get_mut(name) {
        if crate::army::in_trade(w) { cur.window = Some(Instant::now()); return Some(cur.load.clone()); }
        // (the frame between the trade screens, and the inventory update after the confirm: still giving)
        if cur.window.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) { return Some(cur.load.clone()); }
        if load.is_empty() {
            let cur = g.remove(name).unwrap();
            drop(g);
            crate::chatmarket::clear(name); crate::courier::loot::forget(name);
            eprintln!("[rcarmy] {name}: LOOT gave {} {} slots ({} kinds) in {} s; back to the {} camp", cur.runner, cur.slots, cur.load.len(), cur.since.elapsed().as_secs(), pen.name);
            return None;
        }
        if cur.since.elapsed() > GIVE_WAIT {
            let cur = g.remove(name).unwrap();
            drop(g);
            crate::chatmarket::clear(name); crate::courier::loot::forget(name);
            GIVE_OFF.lock().insert(name.to_string(), Instant::now() + GIVE_OFF_FOR);
            eprintln!("[rcarmy] {name}: LOOT no trade with {} in {} s: the bank rule for {} min", cur.runner, GIVE_WAIT.as_secs(), GIVE_OFF_FOR.as_secs() / 60);
            return None;
        }
        cur.load = load.clone();
        return Some(load);
    }
    drop(g);
    if GIVE_OFF.lock().get(name).is_some_and(|t| Instant::now() < *t) || load.is_empty() { return None; }
    let slots = load_slots(w, &load);
    let open = crate::courier::loot::open_to(name, pen.runner);
    // (a full keystone in the pack goes at once: a Wilderness death would drop it, hunts.rs)
    if !wants_runner(open, pen.here(w), w.free_slots(), slots) && !(open && pen.here(w) && crate::hunts::keystone_due(&load, &|o| w.inv.count(o))) { return None; }
    let runner = crate::courier::loot::runner_of(pen.runner).unwrap_or_default();
    eprintln!("[rcarmy] {name}: LOOT due: {slots} slots of loot ({} free) for {runner} at {:?}: {:?}", w.free_slots(), crate::courier::loot::spot_of(pen.runner), load);
    GIVING.lock().insert(name.to_string(), Giving { since: Instant::now(), load: load.clone(), slots, window: None, runner });
    Some(load)
}
/// The Steel's side of the loot desk (rcarmy, a Duelist's think): at the meet spot, `wts loot <slots>` to the runner, and on
/// its answer (or chat's fallback to the queue) desk::partner_tick offers the load. true = giving (no fight this think).
pub fn loot_giver_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, exec_busy: bool) -> bool {
    let Some(load) = loot_due(name, w) else { return false };
    let Some(pen) = pen_for(name, w) else { return true };
    let (Some(runner), Some(spec)) = (crate::courier::loot::runner_of(pen.runner), crate::courier::loot::desk(pen.runner)) else { return true };
    let trading = in_trade(w);
    if !trading && (w.pos().is_some_and(|p| p.2 != 0) || w.dist(spec.at.0, spec.at.1) > crate::chatmarket::EARSHOT) { return true; }
    crate::courier::loot::offer(name, &load);
    let n = load_slots(w, &load);
    if trading || !exec_busy {
        let go = trading || crate::chatmarket::asker_tick(name, &runner, spec.name, spec.at, false, crate::chatmarket::LOOT, n.max(1), crate::chatmarket::OnNo::Wait(Duration::from_secs(60)), w, out, sh);
        if go && !trading && crate::desk::is_benched(sh, spec.name, name) { return true; } // benched by the runner: no window until it expires
        if go { crate::desk::partner_tick(name, &runner, &spec, &load, w, out, sh, ctl); }
    }
    true
}
/// A gear item is kept only if it is a tool or beats what the fighter wears in its combat slot (and it can wear it): 18 of 20
/// Steels carried 1-7 unworn iron/steel/mithril pieces and priest gowns while wearing mithril (2026-11-25). The rest is banked.
fn keeps_gear(o: u16, w: &World) -> bool {
    let Some(g) = crate::gear::get(o) else { return false };
    if crate::hunts::keystone_drop(o) { return false; } // a keystone (the rune scimitar) goes to the runner, never on the Steel
    if crate::quest::train::PRODUCTS.contains(&o) { return false; }
    if g.tool.is_some() || !crate::gear::COMBAT_SLOTS.contains(&g.slot.as_str()) { return true; }
    let worn = crate::gear::worn_index(&g.slot).and_then(|i| w.worn.slots.get(i).copied().flatten()).and_then(|(x, _)| crate::gear::get(x))
        .filter(|x| x.slot == g.slot).map(crate::gear::score).unwrap_or(0);
    crate::gear::score(g) > worn && crate::supply::stats_of(w).can_wear(g)
}

/// feathers stack in one slot, so a Steel carried 20-89k of them (lost on death, 2026-11-25): bank them from this many
const FEATHER_BANK_AT: u32 = 500;
/// When the pack's junk (loot nobody here wants, which the bank keeps for Demon Slayer's bones, the Oath's big bones and the
/// quests' items) is worth a bank trip: a truly full pack, or 2 or fewer free slots with the pen's food low (the same visit
/// then restocks it: the food trip needs the room). Measured 2026-12-12: the 20 Steels spent ~28% of their time on 3.65
/// bank trips per hour, from the hobgoblins at 2 free slots with food in hand, 26 of 28 slots used.
pub fn loot_trip_due(free: usize, food_low: bool) -> bool { free == 0 || (free <= 2 && food_low) }
/// The loot kinds a fighter banks: none until `loot_trip_due`, except a big stack of feathers.
/// A law or nature talisman is banked at once (rare: ~1 per 3 bot-hours, and lost on a Wilderness death).
/// A pen whose loot runner is open to this Steel hands it the load instead (loot_due): only the law and nature talismans.
fn bankable_loot(name: &str, w: &World, pen: &Pen) -> Vec<u16> {
    let runner = has_runner(pen) && crate::courier::loot::open_to(name, pen.runner);
    let food_low = food_need(pen, w) > 0 && food_held(w) < pen.food;
    let mut junk: Vec<u16> = if !loot_trip_due(w.free_slots(), food_low) || runner { if w.inv.count(FEATHER) >= FEATHER_BANK_AT { vec![FEATHER] } else { vec![] } }
        else { w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keeps_loot(*o, pen, w)).collect() };
    // (and Larran's keys: always lost on death [LK], so banked at once like the rare talismans; slayer.rs)
    junk.extend([LAW_TALISMAN, NATURE_TALISMAN, crate::slayer::LARRANS_KEY].into_iter().filter(|t| w.has(*t)));
    junk.sort(); junk.dedup();
    junk
}

/// A fighter with <= 2 free slots banks its loot (the user's rule: bank what the task doesn't need, never drop it; a full
/// pack kept every courier's ware out of reach, 2026-11-24). At a bank it deposits; elsewhere it travels to the nearest one.
fn loot_bank_plan(name: &str, w: &World, pen: &Pen, rt: &Routes) -> Option<Vec<Action>> {
    let junk = bankable_loot(name, w, pen);
    if junk.is_empty() { return None; }
    match crate::fleet::nearest_bank(rt, w)? {
        Ok(b) => Some(vec![Action::BankOps { booth: b, ops: junk.into_iter().map(BankOp::DepositAll).collect(), timeout: 45 }]),
        Err(trip) => Some(trip),
    }
}

/// A banked piece that beats what the fighter wears (supply::bank_fetch): to the nearest bank, withdraw one; the supply think
/// wears it from the pack. Not for a Steel on a quest (it wields its own), and once per piece per 10 min (a bank that doesn't
/// give it is not retried in a loop).
fn gear_fetch_plan(name: &str, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    if crate::quest::role::active(name) || crate::quest::role::current(name).is_some() { return None; }
    let obj = crate::supply::bank_fetch(w)?;
    static LAST: LazyLock<Mutex<HashMap<(String, u16), Instant>>> = LazyLock::new(Default::default);
    let held_at_bank = matches!(crate::fleet::nearest_bank(rt, w)?, Ok(_));
    {
        let mut t = LAST.lock();
        let key = (name.to_string(), obj);
        // the trip's own re-plans (walking there) keep the first stamp; only a finished visit (at the bank) arms the wait
        if t.get(&key).is_some_and(|i| i.elapsed() < Duration::from_secs(600)) { return None; }
        if held_at_bank { t.insert(key, Instant::now()); }
    }
    match crate::fleet::nearest_bank(rt, w)? {
        Ok(b) => Some(vec![Action::BankOps { booth: b, ops: vec![BankOp::WithdrawOne(obj)], timeout: 45 }]),
        Err(trip) => Some(trip),
    }
}

fn on_route(rt: &Routes, name: &str, w: &World, d: i32) -> bool {
    use crate::routes::Step;
    rt.get(name).is_some_and(|r| w.dist(r.from.0, r.from.1) <= d || r.steps.iter().any(|s| matches!(s, Step::Walk(x, z) if w.dist(*x, *z) <= d)))
}

/// Hide runner planner: in the cow field with room → stand at the desk (hide_runner_tick trades); short of room → bank
/// everything but the pickaxe at Draynor; anywhere else → walk to the cow field.
pub fn runner_plan(w: &World, rt: &Routes) -> Vec<Action> {
    // recruited miners can be in the essence mine (Aubury's teleport): portal out first (2026-11-17: both were)
    if let Some(v) = crate::army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let keep = |o: u16| o == crate::ids::BRONZE_PICKAXE;
    let mut dep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keep(*o)).collect();
    dep.sort(); dep.dedup();
    let full = (w.free_slots() as u32) < HIDE_CAP && !dep.is_empty();
    if w.dist(DRAYNOR_BANK.0, DRAYNOR_BANK.1) <= 6 {
        if !dep.is_empty() {
            return vec![Action::WalkNear(DRAYNOR_BANK.0, DRAYNOR_BANK.1, 1), Action::BankOps { booth: DRAYNOR_BOOTH, ops: dep.into_iter().map(BankOp::DepositAll).collect(), timeout: 45 }];
        }
        return vec![Action::Route("draynor_bank_to_cows".into())];
    }
    if COWS.here(w) {
        if full { return vec![Action::Route("cows_to_draynor_bank".into()), Action::WalkNear(DRAYNOR_BANK.0, DRAYNOR_BANK.1, 1)]; }
        if w.dist(DESK.0, DESK.1) > 2 { return vec![Action::WalkNear(DESK.0, DESK.1, 1)]; }
        return vec![];
    }
    if full && on_route(rt, "cows_to_draynor_bank", w, 25) { return vec![Action::Route("cows_to_draynor_bank".into())]; }
    for r in ["draynor_bank_to_cows", "varrock_bank_to_cows", "spawn_to_cows", "tower_to_cows"] {
        if on_route(rt, r, w, 25) { return vec![Action::Route(r.into())]; }
    }
    let mut v = crate::army::to_tower(w, rt);
    v.push(Action::Route("tower_to_cows".into()));
    v
}

/// Hide runner role loop: the runner holding the desk (resolve_owner) runs its owner side, desk::owner_tick.
pub fn runner_tick(name: &str, w: &World, out: &mut Out, exec: &Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    // banked: the hides we carried vanished at the Draynor bank
    {
        let hides = w.inv.count(COW_HIDE);
        let mut seen = HIDES_SEEN.lock();
        let prev = seen.insert(name.to_string(), hides).unwrap_or(hides);
        drop(seen); // lock order: never Shared with a module static held (bots/tools/lock-order.py)
        if hides == 0 && prev > 0 && w.dist(DRAYNOR_BANK.0, DRAYNOR_BANK.1) <= 6 {
            { let mut st = STATS.lock(); st.hides_banked += prev as u64; st.trips += 1; }
            sh.lock().event(format!("{name}: FARM banked {prev} cow hides at Draynor")); // in the log: survives reloads
        }
    }
    // (bind first: owner_tick locks Shared)
    let owner = resolve_owner(&mut sh.lock());
    if owner.as_deref() == Some(name) && !exec.busy() { crate::desk::owner_tick(name, &[&HIDE_DESK], w, out, sh, ctl, &hide_load); }
}

// ---------------------------------------------------------------- combat shifts
// docs/toolkit/11-fleet-progression.md slice 3 (user, 2026-11-25): a gatherer with surplus output (the pilot: Fishers) takes
// one SHIFT_SECS combat block a day at the recruit pens above (cows, chickens; the Steels left them at Attack 20), then goes
// back to work. It keeps its job (Job::Fisher): fleet::think calls `shift_note` / `shift_tick`, fleet::plan `shift_plan`.
// The schedule is stateless (epoch arithmetic, survives reloads): pilot i of n starts at i x DAY/n into each UTC day, so
// SHIFT_SECS / (DAY/n) are on shift at once (40 pilots: 3-4). Food: anchovies (then shrimps) from the bot's own bank (last
// shift's leftovers) or the cooks' food desk; eat below half hp (farm::tick). Kit (user, 2026-11-28: "they should kit with combat
// gear"): the house stock's best piece per combat slot for its Attack and Defence (steel at 5, mithril at 20, adamant at 30), on the
// Steels' book (supply.rs `Orderer::Pilot`, `kit_tick` below): at most supply::KIT_ORDERERS pilots order at once, the soonest windows
// first; a Smith hands it on from its bank (or smiths it, never past the toll reserve), the armour courier carries it to the pilot's
// pen during its shift, and the pilot wears it there. After the shift the kit is banked with the rest (gatherers work without armour,
// decision 2026-11-25), and the next shift's bank visit takes it out again with the food (supply::bank_kit, one bank visit). A
// higher tier is a new order; the piece it replaces is banked after that shift.

/// the jobs that take combat shifts (the pilot: Fishers; then the Diggers, backlog item 2, 2026-11-26). The RC group's jobs
/// (Miner, BankFerry, Crafter...) are never here: Runelord is supply-bound on its ferries
pub const SHIFT_JOBS: [Job; 2] = [Job::Fisher, Job::Digger];
pub fn shift_job(job: Job) -> bool { SHIFT_JOBS.contains(&job) }
/// the pilots per job: the first N of that job by sorted name (control `"combat_shifts": {"Fisher": N, "Digger": M}`; a plain
/// number is the Fishers'; 0 / absent = off). Each job has its own schedule: N pilots of a job put N x SHIFT_SECS / DAY of
/// them on shift at once, which is the job's cap (87 Diggers: 7.25 at once)
pub static SHIFT_PILOTS: Mutex<Vec<(Job, usize)>> = Mutex::new(Vec::new());
/// The control value, pure: `40` → Fishers 40; `{"Fisher": 40, "Digger": 87}` → both (unknown keys ignored)
pub fn parse_shifts(v: &serde_json::Value) -> Vec<(Job, usize)> {
    if let Some(n) = v.as_u64() { return vec![(Job::Fisher, n as usize)]; }
    SHIFT_JOBS.iter().filter_map(|j| v.get(format!("{j:?}")).and_then(|n| n.as_u64()).map(|n| (*j, n as usize))).filter(|(_, n)| *n > 0).collect()
}
pub const SHIFT_SECS: u64 = 7200;
pub const DAY: u64 = 86_400;
/// a window with less than this left is skipped (the trip there and back is ~5 min of it)
pub const SHIFT_MIN_LEFT: u64 = 1200;
/// food a shift fighter carries in (cooked anchovies first, then shrimps: 3 hp each)
pub const SHIFT_FOOD: u32 = 5;
/// below this many it fetches more before setting out (and when out of food and hurt mid-shift)
const SHIFT_FOOD_MIN: u32 = 3;
pub const ANCHOVIES: u16 = 319;
const RAW_SHRIMPS: u16 = 317;
const RAW_ANCHOVIES: u16 = 321;
/// how long a bot waits at the cooks' food desk before it goes on without (the desk's own FOOD_WAIT is 150 s)
/// bot -> (bank looked stocked, desk timer set, a pantry) when its walk to the pen was refused for no food (the postponed line says it)
static POSTPONE_WHY: LazyLock<Mutex<HashMap<String, (bool, bool, bool)>>> = LazyLock::new(Default::default);
const DESK_TRY: Duration = Duration::from_secs(200);

/// per job, its pilots in window order
static PILOTS: LazyLock<Mutex<Vec<(Job, Vec<String>)>>> = LazyLock::new(Default::default);
/// (`food`: the food held at the last think, for the DIED line: a death on shift with food 0 is a bug)
/// (`kit`: pieces withdrawn at the shift's bank; `guardian`: a skill guardian came for it this shift, logged once; `retaliated`: it hit
/// the guardian, auto-retaliate, logged once)
struct OnShift { start: u64, xp0: u64, lv0: [u8; 4], since: Instant, desk_at: Option<Instant>, banked: bool, kit: u32, refill_at: Option<Instant>, deaths: u32, food: u32, unnoted: bool, guardian: bool, retaliated: bool, worn: u32 }
/// this many deaths in one shift end it, and the bot goes back to fishing (user, 2026-11-25: covers no food in the bank or at the
/// desk); the window it was ended in is not restarted
pub const SHIFT_DEATHS: u32 = 2;
/// name → the window (start, epoch s) a shift was ended in by its deaths
static QUIT: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Default::default);
/// name → when a shift may start again: a shift with no food to be had (bank and cooks' desk empty) is postponed, not fought unfed
static POSTPONED: LazyLock<Mutex<HashMap<String, (Instant, bool)>>> = LazyLock::new(Default::default);
const POSTPONE: Duration = Duration::from_secs(300);
/// bots whose shift just ended or was postponed: fleet::think drops their running action (a Travel to the pen outlives the shift)
static ENDED: LazyLock<Mutex<std::collections::HashSet<String>>> = LazyLock::new(Default::default);
pub fn take_ended(name: &str) -> bool { ENDED.lock().remove(name) }
static ON: LazyLock<Mutex<HashMap<String, OnShift>>> = LazyLock::new(Default::default);
/// the fighting state of each shift fighter (the fleet Sess has none: duel::tick's timers live here)
static CTL: LazyLock<Mutex<HashMap<String, DuelCtl>>> = LazyLock::new(Default::default);
/// return trips to the bank: name -> (tries, first) (at most 3 an hour: a deposit that never lands is not retried in a loop)
static RETURNS: LazyLock<Mutex<HashMap<String, (u32, Instant)>>> = LazyLock::new(Default::default);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shift { Off, Fight, Return }

/// A pilot's window offset into the UTC day: a stable hash of its name (FNV-1a), never its place in a list. The slot was the
/// pilot's index among its job's sorted names, so every job change (fleet reassignments move Fishers and Diggers every few
/// minutes) moved half the windows: 2026-11-26, Rex Potter and Gus Carter ended and restarted shifts within minutes (+0 xp)
pub fn offset_of(name: &str) -> u64 {
    let h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    h % DAY
}
/// The start (epoch s) of the window at day offset `off` that contains `now`, if any
pub fn window_at(off: u64, now: u64) -> Option<u64> {
    let into = (now % DAY + DAY - off) % DAY;
    (into < SHIFT_SECS).then(|| now - into)
}
/// the pilots whose windows are open at `now` (status)
pub fn windows_open(names: &[String], now: u64) -> usize { names.iter().filter(|n| window_at(offset_of(n), now).is_some()).count() }
/// at most this many of a job's `n` pilots fight at once (hashed windows bunch up: the mean is n x SHIFT_SECS / DAY; the cap
/// holds the gatherers' output, e.g. the Diggers' coal; a pilot over it waits inside its window)
pub fn shift_cap(n: usize) -> usize { (n as u64 * SHIFT_SECS).div_ceil(DAY) as usize + 1 }
/// Pick the pilots: the first `n` Fishers (online or not) by sorted name, so a hot reload keeps everyone's slot
pub fn pilots_of(fishers: &[&str], n: usize) -> Vec<String> { let mut v: Vec<&str> = fishers.to_vec(); v.sort(); v.into_iter().take(n).map(String::from).collect() }
/// (control poll, every 2 s) the pilot list from the roster
/// (every Digger is listed, the Ardougne hub's too, so a hub Digger dealt east keeps everyone's slot: shift_note skips a hub
/// site's Digger instead, the recruit pens are two boats away)
pub fn shift_refresh(s: &Shared) {
    let want = SHIFT_PILOTS.lock().clone();
    let lists: Vec<(Job, Vec<String>)> = want.iter().map(|(job, n)| {
        let of: Vec<&str> = s.roster.iter().filter(|m| m.job == *job && !m.retired).map(|m| m.name.as_str()).collect();
        (*job, pilots_of(&of, *n))
    }).collect();
    *PILOTS.lock() = lists;
}
fn pilot_window(name: &str, now: u64) -> Option<u64> {
    is_pilot(name).then(|| window_at(offset_of(name), now)).flatten()
}
/// the job's pilots and its cap, for the bot `name`
fn pilot_job(name: &str) -> Option<(Job, Vec<String>)> { PILOTS.lock().iter().find(|(_, l)| l.iter().any(|x| x == name)).cloned() }
pub fn is_pilot(name: &str) -> bool { PILOTS.lock().iter().any(|(_, l)| l.iter().any(|x| x == name)) }
/// on a combat shift right now (fighting, or on the way to it)
pub fn on_shift(name: &str) -> bool { ON.lock().contains_key(name) }
/// A death on shift lost the food and kit: the next think redoes the supply round (bank, else the cooks' desk) before the pen,
/// instead of walking back in unfed (Hugo Fletch died 3 times in 17 min that way, 2026-11-25)
/// (the SHIFT_DEATHS-th ends the shift: shift_note, on the next think)
/// Returns the food it held at its last think when it was on shift (the DIED line's "shift food N")
pub fn shift_died(name: &str) -> Option<u32> {
    let mut on = ON.lock();
    let o = on.get_mut(name)?;
    o.banked = false; o.unnoted = false; o.desk_at = None; o.kit = 0; o.deaths += 1;
    Some(o.food)
}

/// What shift_note does with a pilot this think, pure: `win` = the pilot's window now, `cur` = the shift it is on (its window),
/// `deaths` on it, `quit` = the window a shift was last ended in by deaths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decide { /** on shift, carry on */ Keep, /** SHIFT_DEATHS deaths: end it, and not again in this window */ Quit, /** in a window: a shift may start */ MayStart, /** no shift (ends one that's running) */ Off }
pub fn shift_decide(win: Option<u64>, cur: Option<u64>, deaths: u32, quit: Option<u64>) -> Decide {
    if cur.is_some() && deaths >= SHIFT_DEATHS { return Decide::Quit; }
    if cur.is_some() && win == cur { return Decide::Keep; }
    if win.is_some() && win != quit { return Decide::MayStart; }
    Decide::Off
}
/// on shift and at a pen: no fleeing from the npc we attack
pub fn shift_fighting(name: &str, w: &World) -> bool { on_shift(name) && in_pen(w) }

fn combat_levels(w: &World) -> [u8; 4] { [w.base_level(0), w.base_level(2), w.base_level(1), w.base_level(3)] }
fn combat_xp_of(w: &World) -> u64 { [0u8, 1, 2, 3].iter().map(|s| w.xp(*s) as u64).sum() }
/// every raw fish a Fisher catches: the small net's, and the Fishing Guild's lobster, tuna and swordfish (a guild pilot starts its
/// shift only after the pantry took its catch, and never banks the catch itself)
const RAW_ALL: [u16; 5] = [RAW_SHRIMPS, RAW_ANCHOVIES, 377, 359, 371];
fn raw_held(w: &World) -> u32 { RAW_ALL.iter().map(|o| w.inv.count(*o)).sum() }
/// a gatherer's catch in the pack: raw fish (Fishers), or ore and ore notes (Diggers: the Quartermaster's trades). A shift starts
/// only with none, right after a hand-in, so no load is banked away from its desk or carried into a pen
fn catch_held(w: &World) -> u32 {
    raw_held(w) + crate::fleet::sites().trades.iter().map(|t| w.inv.count(t.ore) + w.inv.count(t.cert)).sum::<u32>()
}
/// a combat piece (weapon, helm, body, legs, shield), not a tool
fn is_kit(o: u16) -> bool { crate::gear::get(o).is_some_and(|g| g.tool.is_none() && crate::gear::COMBAT_SLOTS.contains(&g.slot.as_str())) }
fn worn_kit(w: &World) -> Vec<u16> { w.worn.slots.iter().flatten().map(|(o, _)| *o).filter(|o| is_kit(*o)).collect() }
/// what a shift fighter keeps through its bank visits: its tools (a Fisher's net, pot, harpoon; a Digger's pickaxes: 67 Diggers
/// carry a rune pickaxe they can't wield yet), coins, the poison cure, a Fisher's catch
fn shift_keeps(o: u16) -> bool {
    [crate::fleet::NET, crate::fleet::LOBSTER_POT, crate::fleet::HARPOON, crate::ids::COINS, crate::events::OBJ_TRIFFID_FRUIT].contains(&o)
        || RAW_ALL.contains(&o) || crate::fleet::PICKAXES.contains(&o)
}
/// after a shift: kit worn or carried, or more food than a gatherer keeps (crate::fleet::GATHER_FOOD), or loot
pub fn shift_leftovers(w: &World) -> bool {
    !worn_kit(w).is_empty() || food_held(w) > crate::fleet::GATHER_FOOD
        || w.inv.slots.iter().flatten().any(|(o, _)| is_kit(*o) || *o == FEATHER || *o == COW_HIDE || *o == BONES)
}

/// Where a fresh shift may start: on the surface holding no catch (right after a hand-in), or at work in the Mining Guild (a guild
/// Digger surfaced only after its load, late in the window; its coal is banked at the bank the trip ends at, 2026-11-26)
pub fn start_place(w: &World) -> bool {
    (catch_held(w) == 0 && w.region() == Region::Surface) || crate::fleet::at_underground_site(w)
}

/// Food for a shift, pure: the pack holds enough, the own bank holds some (None: bank not looked at yet, which counts as maybe),
/// or a source answers (the guild pantry's cooked stock, the cooks' desk owner's shrimps)
pub fn food_ok(held: u32, bank: Option<bool>, source: u32) -> bool {
    held >= SHIFT_FOOD_MIN || bank != Some(false) || source > 0
}
/// Cooked food in the own bank, noted or not: the pantry's lobster notes may sit banked as notes (Eli Chandl postponed its shift
/// with hundreds banked, 2026-11-26), and asking the pantry again for what the bank holds only cycles the stock
pub fn bank_has_food(w: &World) -> bool {
    w.bank_seen && crate::quest::survive::FOOD.iter().any(|(o, _)| w.bank.count(*o) > 0 || w.bank.count(*o + 1) > 0)
}
fn food_source(w: &World, name: &str, sh: &Arc<Mutex<Shared>>) -> bool {
    let bank = w.bank_seen.then(|| bank_has_food(w));
    if food_held(w) >= SHIFT_FOOD_MIN || bank != Some(false) { return true; }
    let s = sh.lock();
    let source = match crate::fleet::desk_site_of(&s, name).filter(|d| crate::pantry::is_pantry(d)) {
        Some(d) => crate::pantry::cooked_stock(d).get(&crate::pantry::SHIFT_ASK_OBJ).copied().unwrap_or(0).saturating_sub(crate::pantry::SHIFT_LOBSTERS - 1),
        None => crate::fleet::cook_food_stock_pub(&s) + if crate::questsupply::food_desk_ok(name) && crate::courier::food::stocked() { 1 } else { 0 },
    };
    food_ok(food_held(w), bank, source)
}
/// A guild Fisher on a shift with no food in the pack or its bank asks the pantry for lobster (fleet::think's pantry role)
pub fn wants_pantry_food(name: &str, w: &World) -> bool {
    let notes = crate::quest::survive::FOOD.iter().any(|(o, _)| w.inv.count(*o + 1) > 0);
    let bank_food = bank_has_food(w);
    ON.lock().get(name).is_some_and(|o| o.desk_at.is_some_and(|t| t.elapsed() < DESK_TRY)) && food_held(w) < SHIFT_FOOD_MIN && !notes && !bank_food
}

/// Once per think (fleet::think, the SHIFT_JOBS): start or end this bot's shift and say so. A shift starts inside the pilot's window
/// with at least SHIFT_MIN_LEFT to go, on the surface, holding no raw fish (right after a fish-desk delivery, so no catch is
/// lost). Returns (the phase, true when it started this think: the caller drops the running gather action).
pub fn shift_note(name: &str, w: &World, sh: &Arc<Mutex<Shared>>) -> (Shift, bool) {
    let now = crate::army::epoch();
    let win = pilot_window(name, now);
    let (cur, deaths) = ON.lock().get(name).map_or((None, 0), |o| (Some(o.start), o.deaths));
    let quit = QUIT.lock().get(name).copied();
    let decide = shift_decide(win, cur, deaths, quit);
    if decide == Decide::Keep {
        if let Some(o) = ON.lock().get_mut(name) { o.food = food_held(w); o.worn = worn_kit(w).len() as u32; }
        return (Shift::Fight, false);
    }
    if decide == Decide::Quit { if let Some(c) = cur { QUIT.lock().insert(name.to_string(), c); } }
    let stats_in = w.stats.get(&3).is_some_and(|x| x.0 > 0);
    let (postponed, say) = {
        let mut p = POSTPONED.lock();
        match p.get_mut(name) {
            Some((t, said)) if t.elapsed() < POSTPONE => { let first = !*said; *said = true; (true, first) }
            _ => (false, false),
        }
    };
    if say {
        let why = POSTPONE_WHY.lock().remove(name).map(|(b, d, p)| format!(" [bank food {b}, desk tried {d}, pantry {p}]")).unwrap_or_default();
        sh.lock().event(format!("{name}: SHIFT postponed: no food (bank and cooks' desk empty){why}, again in {} min", POSTPONE.as_secs() / 60));
    }
    if let (Some(st), Decide::MayStart, false) = (win, decide, postponed) {
        // (a shift already under way, its record lost to a hot reload: in a pen, or carrying the kit or the shift's food, resumes
        // to the window's end; only a fresh start needs SHIFT_MIN_LEFT. Gus Fisher left his pen 18 min early after a reload)
        let resuming = in_pen(w) || shift_leftovers(w);
        // (no food in the pack or the own bank and no source answering: no shift, keep fishing. Bram Turner walked out, found
        // nothing at the cooks and died at the cow pen, 2026-11-25)
        let fed = resuming || food_source(w, name, sh);
        // (a Digger at the Ardougne hub: the recruit pens are two boats away; its window passes unused)
        let hub = { let s = sh.lock(); s.roster.iter().find(|m| m.name == name).and_then(|m| m.site.as_deref()).and_then(|n| crate::fleet::sites().site(n)).is_some_and(|x| x.hub.is_some()) };
        // (the job's cap: its pilots already on shift; a reload's resume counts too, so a full pen of them never doubles)
        let full = !resuming && pilot_job(name).is_some_and(|(_, l)| { let on = ON.lock(); l.iter().filter(|n| on.contains_key(n.as_str())).count() >= shift_cap(l.len()) });
        if (resuming || now - st + SHIFT_MIN_LEFT <= SHIFT_SECS) && fed && !hub && !full && stats_in && start_place(w) && !crate::army::in_trade(w) {
            let lv = combat_levels(w);
            ON.lock().insert(name.to_string(), OnShift { start: st, xp0: combat_xp_of(w), lv0: lv, since: Instant::now(), desk_at: None, banked: in_pen(w), kit: 0, refill_at: None, deaths: 0, food: food_held(w), unnoted: false, guardian: false, retaliated: false, worn: worn_kit(w).len() as u32 });
            CTL.lock().insert(name.to_string(), DuelCtl::default());
            sh.lock().event(format!("{name}: SHIFT start ({} min left; att/str/def/hp {}/{}/{}/{}, food {}, at {:?})",
                (st + SHIFT_SECS - now) / 60, lv[0], lv[1], lv[2], lv[3], food_held(w), w.pos()));
            return (Shift::Fight, true);
        }
    }
    let ended = ON.lock().remove(name);
    if let Some(o) = ended {
        ENDED.lock().insert(name.to_string());
        CTL.lock().remove(name);
        release(name);
        let lv = combat_levels(w);
        let gained = combat_xp_of(w).saturating_sub(o.xp0);
        let mins = o.since.elapsed().as_secs().max(60) / 60;
        let why = if decide == Decide::Quit { format!(" ({} deaths: back to work for the rest of the window)", o.deaths) } else { String::new() };
        sh.lock().event(format!("{name}: SHIFT end{why}: +{gained} combat xp in {mins} min ({}/h); att {}->{} str {}->{} def {}->{} hp {}->{}",
            gained * 60 / mins, o.lv0[0], lv[0], o.lv0[1], lv[1], o.lv0[2], lv[2], o.lv0[3], lv[3]));
    }
    (if is_pilot(name) && shift_leftovers(w) { Shift::Return } else { Shift::Off }, false)
}

/// fleet::plan for a Fisher or Digger: Some(plan) while its shift owns it (an empty plan in its pen: shift_tick fights), None otherwise
/// (`pantry`: the Fishing Guild's pantry when the Fisher works the guild: its food source)
pub fn shift_plan(name: &str, w: &World, rt: &Routes, pantry: Option<&'static crate::fleet::Site>) -> Option<Vec<Action>> {
    if on_shift(name) { return Some(fight_plan(name, w, rt, pantry)); }
    if is_pilot(name) && shift_leftovers(w) { return return_plan(name, w, rt); }
    None
}

/// The way into a shift: food (own bank, else the cooks' desk), the kit from its own bank, then the pen.
fn fight_plan(name: &str, w: &World, rt: &Routes, pantry: Option<&'static crate::fleet::Site>) -> Vec<Action> {
    let Some(pen) = pen_for(name, w) else { return vec![] }; // dealt on the next control poll (2 s)
    let food = food_held(w);
    let hurt = (w.level(3) as u32) * 2 < w.base_level(3) as u32;
    // out of food and hurt in the pen: the whole supply round again (deaths are fine, but the fight goes on longer fed)
    if pen.here(w) && food == 0 && hurt {
        // (once per 20 min: a bank and desk with no food send it straight back, and the round is not repeated in a loop)
        if let Some(o) = ON.lock().get_mut(name) {
            if o.banked && o.refill_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1200)) { o.banked = false; o.desk_at = None; o.refill_at = Some(Instant::now()); }
        }
    }
    let (banked, desk_at, unnoted) = { let on = ON.lock(); on.get(name).map(|o| (o.banked, o.desk_at, o.unnoted)).unwrap_or((true, None, true)) };
    // cooked notes in the pack (the pantry's trade) after the bank visit already happened (it found no food): one more visit
    // unnotes them (`banked` was true, so the bank step was skipped and the Fisher walked to the pen with notes, never food)
    let banked = banked && (unnoted || !crate::quest::survive::FOOD.iter().any(|(o, _)| w.inv.count(*o + 1) > 0));
    // the supply round is done (own bank, then the cooks' desk tried) and no food: no fight, keep fishing, try again in 20 min
    let bank_any = bank_has_food(w);
    let postpone = || {
        POSTPONED.lock().insert(name.to_string(), (Instant::now(), false));
        ON.lock().remove(name);
        CTL.lock().remove(name);
        ENDED.lock().insert(name.to_string());
        release(name);
    };
    // (waiting on a food desk's courier is not a dry desk: questsupply::trip falls back after its own wait)
    let desk_wait = pantry.is_none() && crate::questsupply::asking(name).is_some_and(|(o, _)| o == crate::questsupply::FOOD);
    if food == 0 && banked && !bank_any && !desk_wait && desk_at.is_some_and(|t| t.elapsed() >= DESK_TRY) { postpone(); return vec![]; }
    // the kit in the pack (withdrawn at the bank, or just delivered in the pen by the armour courier): all of it on before anything else
    let wear = crate::supply::equip_all(w);
    if !wear.is_empty() { return wear.into_iter().map(|obj| Action::Wield { obj, until: crate::exec::Cond::Worn(obj), timeout: 10 }).collect(); }
    if pen.here(w) && (banked || food > 0 || !hurt) { return vec![]; }
    if raw_held(w) > 0 {
        let keep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !RAW_ALL.contains(o)).collect();
        return vec![Action::Drop { keep }];
    }
    let bank_food = bank_has_food(w);
    // the cooks' desk when the bank has none (or we never looked): to_cook_food walks there, fleet::think's food desk trades
    // (a guild Fisher: the pantry's owner at the booth, `wtb lobster 5`, paid out as notes that the bank visit unnotes)
    let notes = crate::quest::survive::FOOD.iter().any(|(o, _)| w.inv.count(*o + 1) > 0);
    // the food desks first (courier::food: Edgeville and Falador west, the pantry's lobster, tuna, swordfish; no pantry here: a
    // Digger or a net Fisher), the cooks' desk below only once questsupply::trip fell back
    if pantry.is_none() && food < SHIFT_FOOD_MIN && !bank_food && !notes {
        let short = SHIFT_FOOD.saturating_sub(food).min(w.free_slots() as u32);
        let mut lines = vec![];
        let t = crate::questsupply::trip(name, "shift", &[(crate::questsupply::FOOD, short)], w, &mut lines);
        for l in lines { eprintln!("[rcarmy] {l}"); }
        if let Some(crate::questsupply::Trip::Go(v)) = t {
            if let Some(o) = ON.lock().get_mut(name) { o.desk_at.get_or_insert_with(Instant::now); }
            return v;
        }
    }
    if food < SHIFT_FOOD_MIN && !bank_food && !notes && desk_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1800)) {
        if let Some(o) = ON.lock().get_mut(name) { o.desk_at = Some(Instant::now()); }
        if let Some(p) = pantry {
            let st = crate::pantry::stand(p);
            if let Some(v) = crate::fleet::go(rt, w, st, &[], 3) { if !v.is_empty() { return v; } }
            return vec![];
        }
        if let Some(v) = crate::courier::to_cook_food(name, w, rt) { if !v.is_empty() { return v; } }
        return vec![];
    }
    // at the food desk: wait for the trade (fleet::think holds us there while the desk serves), then go on without
    if food < SHIFT_FOOD_MIN && !bank_food && !notes && desk_at.is_some_and(|t| t.elapsed() < DESK_TRY) {
        match pantry {
            Some(p) => { let st = crate::pantry::stand(p); if w.dist(st.0, st.1) <= 12 { return vec![]; } if let Some(v) = crate::fleet::go(rt, w, st, &[], 3) { return v; } }
            None => if crate::courier::by_cooks(w, 12) { return vec![]; },
        }
    }
    if !banked {
        match crate::fleet::nearest_bank(rt, w) {
            Some(Ok(b)) => {
                // (the kit comes out in the same visit: supply::bank_kit, the best banked piece of each slot)
                let kit = crate::supply::bank_kit(w);
                if let Some(o) = ON.lock().get_mut(name) { o.banked = true; o.kit += kit.len() as u32; }
                let mut ops = supply_ops(w, food);
                ops.extend(kit.into_iter().map(BankOp::WithdrawOne));
                let unn: u32 = crate::quest::survive::FOOD.iter().map(|(f, _)| w.inv.count(*f + 1)).sum();
                if unn > 0 {
                    if let Some(o) = ON.lock().get_mut(name) { o.unnoted = true; }
                    eprintln!("[rcarmy] {name}: SHIFT food: unnoted {unn} {}", crate::quest::survive::FOOD.iter().filter(|(f, _)| w.inv.count(*f + 1) > 0).map(|(f, _)| f.to_string()).collect::<Vec<_>>().join("+"));
                }
                return vec![Action::BankOps { booth: b, ops, timeout: 60 }];
            }
            Some(Err(trip)) => return trip,
            None => { if let Some(o) = ON.lock().get_mut(name) { o.banked = true; } }
        }
    }
    // (never walk to the pen unfed: the supply round found nothing, whatever the desk timer says. A Travel set earlier is dropped by
    // fleet::think through take_ended)
    // (also with a bank that looks stocked: a withdrawal that brought nothing sent Edda Miller, a guild Fisher, to the cow pen with no
    // food, 2026-11-26. Food or notes in the pack, or no walk)
    if food == 0 && !notes && !pen.here(w) { POSTPONE_WHY.lock().insert(name.to_string(), (bank_any, desk_at.is_some(), pantry.is_some())); postpone(); return vec![]; }
    if pen.here(w) {
        if let Some(v) = door_trip(name) { return v; }
        // (the tick handed back: no target and the camp out of sight behind a door, tick's slayer note)
        if pen.name.starts_with("slayer") && w.dist(pen.camp.0, pen.camp.1) > 4 && HANDED_BACK.lock().get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(5)) { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 2))]; }
        return vec![];
    }
    if pen.near(w, 4) {
        if pen.name.starts_with("slayer") { return vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 2))]; } // (through doors)
        return vec![Action::WalkNear(pen.camp.0, pen.camp.1, 2)]; // (radius 2, see tick)
    }
    vec![Action::Travel(crate::webwalk::render::Goal::near(0, pen.camp.0, pen.camp.1, 3))]
}

/// The shift supply bank visit: junk (cooked notes included) in, the pantry's notes out again unnoted (a deposit unnotes), else
/// the best food the bank holds up to SHIFT_FOOD (a banked note stack, legacy: withdrawn, deposited, withdrawn as the food)
fn supply_ops(w: &World, food: u32) -> Vec<BankOp> {
    let mut junk: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o)
        .filter(|o| !shift_keeps(*o) && !crate::quest::survive::FOOD.iter().any(|(f, _)| f == o) && !is_kit(*o)).collect();
    junk.sort(); junk.dedup();
    let mut ops: Vec<BankOp> = junk.into_iter().map(BankOp::DepositAll).collect();
    let short = SHIFT_FOOD.saturating_sub(food);
    let notes = crate::quest::survive::FOOD.iter().any(|(o, _)| w.inv.count(*o + 1) > 0);
    for (f, _) in crate::quest::survive::FOOD.iter() {
        let held = w.inv.count(*f + 1);
        if held > 0 { ops.push(BankOp::WithdrawN { obj: *f, n: w.inv.count(*f) + held }); }
    }
    if short > 0 && !notes {
        ops.push(BankOp::WithdrawN { obj: ANCHOVIES, n: w.inv.count(ANCHOVIES) + short });
        ops.push(BankOp::WithdrawN { obj: crate::courier::SHRIMPS, n: w.inv.count(crate::courier::SHRIMPS) + short.min(3) });
        // a guild Fisher's own cooked fish (lobster, swordfish...): the best the bank holds
        if let Some((f, _)) = crate::quest::survive::FOOD.iter().filter(|(f, _)| *f != ANCHOVIES && *f != crate::courier::SHRIMPS && w.bank.count(*f) > 0).max_by_key(|(_, h)| *h) {
            ops.push(BankOp::WithdrawN { obj: *f, n: w.inv.count(*f) + short });
        } else if let Some((f, _)) = crate::quest::survive::FOOD.iter().filter(|(f, _)| w.bank.count(*f) == 0 && w.bank.count(*f + 1) > 0).max_by_key(|(_, h)| *h) {
            // only notes banked: one note out, back in (uncerted), then the food
            ops.push(BankOp::WithdrawN { obj: *f + 1, n: w.inv.count(*f + 1) + 1 });
            ops.push(BankOp::DepositAll(*f + 1));
            ops.push(BankOp::WithdrawN { obj: *f, n: w.inv.count(*f) + short });
        }
    }
    ops
}

/// After a shift: take the kit off and bank it with the leftover food and any loot at the nearest bank, then fish again
fn return_plan(name: &str, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    {
        let mut r = RETURNS.lock();
        let e = r.entry(name.to_string()).or_insert((0, Instant::now()));
        if e.1.elapsed() > Duration::from_secs(3600) { *e = (0, Instant::now()); }
        if e.0 >= 3 { return None; }
    }
    let worn = worn_kit(w);
    if !worn.is_empty() && w.free_slots() >= worn.len() {
        return Some(worn.into_iter().map(|obj| Action::Unwield { obj, until: crate::exec::Cond::Has(obj), timeout: 10 }).collect());
    }
    match crate::fleet::nearest_bank(rt, w)? {
        Ok(b) => {
            RETURNS.lock().entry(name.to_string()).or_insert((0, Instant::now())).0 += 1;
            let mut dep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !shift_keeps(*o)).collect();
            dep.sort(); dep.dedup();
            Some(vec![Action::BankOps { booth: b, ops: dep.into_iter().map(BankOp::DepositAll).collect(), timeout: 60 }])
        }
        Err(trip) => Some(trip),
    }
}

/// fleet::think, a shift fighter with nothing else to do: fight in its pen (duel::tick: levels, weapon, style, farm::tick)
pub fn shift_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>) {
    if !on_shift(name) || !pen_for(name, w).is_some_and(|p| p.here(w)) { return; }
    // (a courier handing over its kit: stand for the trade; a skill guardian on us: the events walk us off, no cow first)
    if crate::supply::picking(name) || guardian_on_me(w).is_some() { return; }
    // (the ctl out of its map while duel::tick runs: it locks Shared, never with a module static held)
    let mut c = CTL.lock().remove(name).unwrap_or_default();
    crate::duel::tick(name, w, out, sh, &mut c);
    CTL.lock().insert(name.to_string(), c);
}

/// rcarmy's frame branch, a shift fighter: its combat prayers at zero drain (duel::flick_frame on the fight's own DuelCtl, which
/// holds the target and last op). farm::tick turned them on with each attack and nothing turned them off, so a shift drained
/// its prayer points. At Prayer 1 that is Thick Skin (+5% Defence), more as Prayer rises. True when it queued packets
pub fn shift_flick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>) -> bool {
    if !on_shift(name) || crate::supply::picking(name) { return false; }
    // (out of its map while flick_frame runs: it locks Shared, never with a module static held)
    let Some(mut c) = CTL.lock().remove(name) else { return false };
    // a skill guardian on us (the prayer zombie, 419-424, scaled to our combat): the events walk us off. Drop the cow, or the flick's
    // OPNPC2 re-attack on it cancels the walk every frame and holds us in the guardian's reach
    if guardian_on_me(w).is_some() && c.g_target.is_some() { release(name); c.g_target = None; c.g_target_at = None; c.last_op = None; }
    let sent = crate::duel::flick_frame(name, w, out, sh, &mut c);
    CTL.lock().insert(name.to_string(), c);
    sent
}

/// The start (epoch s) of the window at day offset `off` that is open at `now`, else of the next one (the kit queue's rank)
pub fn next_window(off: u64, now: u64) -> u64 {
    window_at(off, now).unwrap_or_else(|| now + (off + DAY - now % DAY) % DAY)
}
/// a window with less than this left is no time to deliver a kit in: the pilot ranks by its next one
pub const KIT_LEAD: u64 = 1800;
/// A pilot's place in the kit queue (lower first; supply::KIT_TIER per tier): on shift, most time left first; then inside its window,
/// not on shift yet (waiting for food or the cap), the same; then by its next window's start. A window with under KIT_LEAD left
/// counts as tomorrow's.
pub fn kit_rank(off: u64, now: u64, on_shift: bool) -> u64 {
    let t = crate::supply::KIT_TIER;
    match window_at(off, now) {
        Some(st) if now - st + KIT_LEAD <= SHIFT_SECS => (if on_shift { 0 } else { t }) + (now - st),
        Some(st) => 2 * t + (st + DAY - now),
        None => 2 * t + (next_window(off, now) - now),
    }
}
/// A skill guardian (events::is_guardian: the prayer zombie 419-424, shade, watchman...) within 8 tiles that faces us: (type, nid)
pub fn guardian_on_me(w: &World) -> Option<(u16, u16)> {
    let mine = w.pid.map(|p| p.wrapping_add(32768))?; // (face-entity of a player: slot + 32768)
    w.npcs.list.iter().find(|n| crate::events::is_guardian(n.ntype) && n.face == mine && w.dist(n.x, n.z) <= 8).map(|n| (n.ntype, n.nid))
}
const KIT_EVERY: Duration = Duration::from_secs(5);
/// fleet::think, every pilot (on shift or not): its kit orders on the book (supply.rs `Orderer::Pilot`), and on its shift in its pen
/// the courier's delivery. A hub Digger (never on shift) orders nothing.
pub fn kit_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    if !is_pilot(name) { return; }
    let hub = { let s = sh.lock(); s.roster.iter().find(|m| m.name == name).and_then(|m| m.site.as_deref()).and_then(|n| crate::fleet::sites().site(n)).is_some_and(|x| x.hub.is_some()) };
    if hub { return; }
    let rank = kit_rank(offset_of(name), crate::army::epoch(), on_shift(name));
    let receive = on_shift(name) && pen_for(name, w).is_some_and(|p| p.here(w)) && guardian_on_me(w).is_none();
    // (127 pilots: away from a delivery, the orders every KIT_EVERY are enough; the book recomputes them every 4 s anyway)
    {
        static LAST: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
        let mut l = LAST.lock();
        if !receive && !in_trade(w) && l.get(name).is_some_and(|t| t.elapsed() < KIT_EVERY) { return; }
        l.insert(name.to_string(), Instant::now());
    }
    crate::supply::fighter_tick(name, w, out, exec, sh, ctl, crate::supply::Orderer::Pilot { rank, receive });
}
/// fleet::think, a pilot on shift: a skill guardian that came for it is left to the events' walk-off (no fight: shift_tick and
/// shift_flick drop the cow). Said once a shift; and once more if the fighter hit it anyway (the server's auto-retaliate swings back
/// whenever it stands still between flee steps: fine, but worth knowing)
pub fn shift_guardian(name: &str, w: &World, sh: &Arc<Mutex<Shared>>) {
    let Some((t, nid)) = guardian_on_me(w) else { return };
    let hit = w.npcs.hits.iter().any(|(n, _)| *n == nid);
    let (first, retal) = {
        let mut on = ON.lock();
        let Some(o) = on.get_mut(name) else { return };
        let first = !o.guardian; o.guardian = true;
        let retal = hit && !o.retaliated; if retal { o.retaliated = true; }
        (first, retal)
    };
    let kit = worn_kit(w).len();
    if first { sh.lock().event(format!("{name}: SHIFT guardian npc {t} #{nid} on us at {:?} (hp {}/{}, kit {kit} worn): walking off, no fight", w.pos(), w.level(3), w.base_level(3))); }
    if retal { sh.lock().event(format!("{name}: SHIFT guardian npc {t} #{nid} hit by us (auto-retaliate while leaving; hp {}/{}, kit {kit} worn)", w.level(3), w.base_level(3))); }
}

/// The style a shift fighter trains (decision 2026-11-25): Attack to 5, then Defence to 5 (steel kit), then the lowest of the
/// three (Strength first on a tie: max hit speeds kills, then Attack)
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Train { Attack, Strength, Defence }
pub fn shift_train(att: u8, str_: u8, def: u8) -> Train {
    if att < 5 { return Train::Attack; }
    if def < 5 { return Train::Defence; }
    if str_ <= att && str_ <= def { Train::Strength } else if att <= def { Train::Attack } else { Train::Defence }
}

/// status: the pilots, who is on shift and what they gained
pub fn shifts_json(s: &Shared) -> serde_json::Value {
    let now = crate::army::epoch();
    // (per job: its pilots and how many of their windows are open now)
    let jobs: Vec<(Job, Vec<String>)> = PILOTS.lock().clone();
    let pilots: usize = jobs.iter().map(|(_, l)| l.len()).sum();
    let open: usize = jobs.iter().map(|(_, l)| windows_open(l, now)).sum();
    let by_job: serde_json::Map<String, serde_json::Value> = jobs.iter().map(|(j, l)| (format!("{j:?}"), serde_json::json!({ "pilots": l.len(), "windows_open": windows_open(l, now), "cap": shift_cap(l.len()) }))).collect();
    // (copied out first: pen_of locks MOVED and ASSIGN, never under ON)
    let rows: Vec<(String, u64, u64, u64, [u8; 4], u32, bool, u32)> = ON.lock().iter().map(|(n, o)| (n.clone(), o.since.elapsed().as_secs(), o.start, o.xp0, o.lv0, o.kit, o.banked, o.worn)).collect();
    let worn_total: u32 = rows.iter().map(|r| r.7).sum();
    let kitted = rows.iter().filter(|r| r.7 >= 4).count();
    let on: Vec<serde_json::Value> = rows.iter().map(|(n, secs, start, xp0, lv0, kit, banked, worn)| {
        let st = s.duel.stats.get(n);
        serde_json::json!({ "name": n, "job": s.roster.iter().find(|m| &m.name == n).map(|m| format!("{:?}", m.job)), "mins": secs / 60, "left_min": (start + SHIFT_SECS).saturating_sub(now) / 60,
            "gained": st.map(|v| v.4.saturating_sub(*xp0)).unwrap_or(0), "lv0": lv0, "lv": st.map(|v| [v.0, v.1, v.2, v.3]),
            "hp_now": s.duel.hp_now.get(n), "pen": pen_of(n).map(|p| p.name), "kit": kit, "worn": worn, "banked": banked })
    }).collect();
    // (uptake, backlog 8: the open windows of pilots that are not at the hub, and why each one that is not fighting isn't)
    let on_names: std::collections::HashSet<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    let mut idle = vec![];
    let (mut open_nh, mut fighting) = (0usize, 0usize);
    for (_, l) in &jobs { for n in l.iter().filter(|n| window_at(offset_of(n), now).is_some()) {
        let m = s.roster.iter().find(|m| &m.name == n);
        let hub = m.and_then(|m| m.site.as_deref()).and_then(|x| crate::fleet::sites().site(x)).is_some_and(|x| x.hub.is_some());
        if hub { continue; }
        open_nh += 1;
        if on_names.contains(n.as_str()) { fighting += 1; continue; }
        let post = POSTPONED.lock().get(n.as_str()).is_some_and(|(t, _)| t.elapsed() < POSTPONE);
        let quit = QUIT.lock().get(n.as_str()).is_some();
        let why = if !s.live.get(n.as_str()).is_some_and(|l| l.online) { "offline" } else if post { "postponed (no food)" } else if quit { "ended by deaths" } else { "waiting: not on the surface / holding ore / cap" };
        idle.push(serde_json::json!({ "name": n, "why": why }));
    } }
    serde_json::json!({ "pilots": pilots, "windows_open": open, "worn_pieces": worn_total, "kitted_on_shift": kitted, "open_non_hub": open_nh, "fighting_non_hub": fighting, "idle": idle, "jobs": by_job, "on": on })
}

/// (tests) put a bot on shift without the clock
#[cfg(test)]
pub(crate) fn test_on_shift(name: &str, on: bool) {
    if on { ON.lock().insert(name.to_string(), OnShift { start: 0, xp0: 0, lv0: [1, 1, 1, 10], since: Instant::now(), desk_at: None, banked: false, kit: 0, refill_at: None, deaths: 0, food: 0, unnoted: false, guardian: false, retaliated: false, worn: 0 }); }
    else { ON.lock().remove(name); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn low_prayer_takes_the_nearest_altar() {
        let mut w = World::default();
        w.me.pos = Some((3250, 3243, 0)); // the goblins pen (no food): from the pen itself
        w.stats.insert(crate::duel::PRAYER, (13363, 0)); // base 30, 0 points
        let v = altar_plan("T1", &w, &GOBLINS).expect("an altar trip");
        assert!(matches!(&v[0], Action::Travel(_)) && format!("{v:?}").contains("3243") && format!("{v:?}").contains("3205"), "Lumbridge church: {v:?}");
        w.me.pos = Some((3244, 3206, 0));
        assert!(matches!(altar_plan("T1", &w, &GOBLINS).as_deref(), Some([Action::OpLocOnce { op: 1, id: ALTAR_LOC, .. }])));
        assert!(altar_plan("T1", &w, &GOBLINS).is_some(), "at the altar: pray again until refilled");
        w.me.pos = Some((3250, 3243, 0));
        assert!(altar_plan("T1", &w, &GOBLINS).is_none(), "one try per 10 min: no loop");
        w.stats.insert(crate::duel::PRAYER, (13363, 15));
        assert!(altar_plan("T2", &w, &GOBLINS).is_none(), "half or more: keep fighting");
        w.stats.insert(crate::duel::PRAYER, (13363, 3));
        w.me.pos = Some((3112, 3760, 0)); // inside the hobgoblin pen (a food pen): flicking, it never takes a food trip
        assert!(matches!(altar_plan("T3", &w, &HOBGOBLINS).as_deref(), Some([Action::Travel(_)])), "a food pen's fighter leaves from the pen");
        // Kit Steel, 2026-11-26: Prayer 37 on 1 point at the hill giants (Edgeville dungeon, a food pen)
        w.stats.insert(crate::duel::PRAYER, (crate::world::xp_for_level(37), 1));
        w.me.pos = Some((3120, 9847, 0));
        let v = altar_plan("Kit", &w, &GIANTS).expect("from the dungeon pen");
        assert!(matches!(&v[..], [Action::Travel(_)]) && format!("{v:?}").contains("3486"), "Varrock church, the nearer: {v:?}");
        w.stats.insert(crate::duel::PRAYER, (crate::world::xp_for_level(37), 19));
        assert!(altar_plan("Kit2", &w, &GIANTS).is_none(), "19/37 is half: keep fighting");
        w.me.pos = Some((3200, 9900, 0)); // some other cellar: not ours to walk out of
        w.stats.insert(crate::duel::PRAYER, (crate::world::xp_for_level(37), 1));
        assert!(altar_plan("Kit3", &w, &GIANTS).is_none());
    }

    /// Steels on a Slayer task hold no pen slot in the deal: with Ada and Bo (alphabetically first, old giants holders) out, the giants'
    /// 8 are the next eight Steels instead of six plus two empty slots on paper
    #[test]
    fn slayer_steels_hold_no_giants_slot() {
        let all: Vec<String> = ["Ada", "Bo", "Cy", "Eli", "Fen", "Gus", "Ivo", "Kit", "Lux", "Mae", "Ned", "Ora", "Pip", "Rex", "Sol", "Tam", "Ula", "Vic", "Wyn", "Zed"].iter().map(|n| format!("{n} Steel")).collect();
        let names: Vec<&str> = all.iter().map(|s| s.as_str()).collect();
        let tasked = |n: &str| n == "Ada Steel" || n == "Bo Steel";
        let (dealt, out) = split_tasked(names.clone(), &tasked);
        assert_eq!((dealt.len(), out), (18, vec!["Ada Steel", "Bo Steel"]));
        let ok = |_: &str, p: &Pen| p.min_hp == 0 || p.name == GIANTS.name;
        let pens: [&'static Pen; 3] = [&GIANTS, &GOBLINS, &WARRIORS];
        let giants = |m: &HashMap<String, &'static Pen>| m.values().filter(|p| p.name == GIANTS.name).count();
        let with = assign_sticky(&names, &pens, &ok, &|_| 2, &|p| p.cap, &|_| None);
        let without = assign_sticky(&dealt, &pens, &ok, &|_| 2, &|p| p.cap, &|_| None);
        assert!(with.get("Ada Steel").is_some_and(|p| p.name == GIANTS.name), "dealt, the tasked Steel takes a slot");
        assert_eq!((giants(&with), giants(&without)), (8, 8));
        assert!(!without.contains_key("Ada Steel") && !without.contains_key("Bo Steel"));
        assert!(with.get("Ivo Steel").is_some_and(|p| p.name == GIANTS.name) && with.get("Lux Steel").is_some_and(|p| p.name == GOBLINS.name || p.name == WARRIORS.name), "paper deal: Lux is out");
        assert!(without.get("Lux Steel").is_some_and(|p| p.name == GIANTS.name) && without.get("Mae Steel").is_some_and(|p| p.name == GIANTS.name), "without them, Lux and Mae take the freed slots");
        assert_eq!(split_tasked(names, &|_| false).1.len(), 0);
    }
    use super::*;
    use crate::army::{Live, Member};
    /// the loot runner book (courier::loot::BOOK), ASSIGN, STATS, the kill books: process-wide state that the pen tests read
    /// and write; a test that touches any of it holds this (a parallel test_open("hobgoblins", true) flipped bankable_loot)
    static SERIAL: Mutex<()> = Mutex::new(());
    fn member(name: &str, job: Job) -> Member { Member { name: name.into(), job, stage: 0, retired: false, site: None, anvil: None } }
    fn live(pos: (i32, i32), pid: u16, inv: Vec<(u16, u32)>) -> Live { Live { online: true, pos: Some((pos.0, pos.1, 0)), pid: Some(pid), inv, ..Default::default() } }
    fn out() -> Out { Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])) }
    fn hides(n: u32) -> Vec<(u16, u32)> { vec![(COW_HIDE, 1); n as usize] }
    /// a fighter's World: at `pos` holding `n` hides
    fn fighter_world(pos: (i32, i32), n: u32) -> World { let mut w = World::default(); w.me.pos = Some((pos.0, pos.1, 0)); w.inv.slots = hides(n).into_iter().map(Some).collect(); w }
    /// the field's south end: 20 tiles from the desk, outside the server's 15-tile player view
    const SOUTH: (i32, i32) = (3259, 3260);

    /// The root cause (2026-11-17): a fighter at the south end of the field asked the runner from where it stood, the
    /// server dropped the op (the runner isn't in its 15-tile view) and the desk timed out on it forever. Now the desk
    /// still picks it (the radius covers the field), and its turn starts with a walk to the runner, never a request.
    #[test]
    fn shift_food_gate_and_pantry_ask() {
        assert!(food_ok(3, Some(false), 0), "food in the pack");
        assert!(food_ok(0, Some(true), 0), "food in the own bank");
        assert!(food_ok(0, None, 0), "bank not looked at: it may hold some");
        assert!(food_ok(0, Some(false), 5), "a source answers");
        assert!(!food_ok(0, Some(false), 0), "no food anywhere: no shift (Bram Turner)");
        // the ask: only on a shift, after the walk to the pantry set the desk timer
        let w = World::default();
        test_on_shift("Pantry Asker", true);
        assert!(!wants_pantry_food("Pantry Asker", &w), "no desk timer yet");
        ON.lock().get_mut("Pantry Asker").unwrap().desk_at = Some(Instant::now());
        assert!(wants_pantry_food("Pantry Asker", &w));
        assert!(!wants_pantry_food("Someone Else", &w), "not on a shift");
        // (c) cooked fish banked, noted or not, is food: no ask
        for obj in [379u16, 380] {
            let mut wb = World::default();
            wb.bank_seen = true;
            wb.bank.slots = vec![Some((obj, 920))];
            assert!(bank_has_food(&wb), "bank holds {obj}");
            assert!(!wants_pantry_food("Pantry Asker", &wb), "no repeat ask with {obj} banked");
            assert_eq!(food_source(&wb, "Pantry Asker", &Arc::new(Mutex::new(Shared::default()))), true);
        }
        let mut wn = World::default();
        wn.inv.slots = vec![Some((380, 5))];
        assert!(!wants_pantry_food("Pantry Asker", &wn), "(a) notes held: no repeat ask");
        test_on_shift("Pantry Asker", false);
    }

    #[test]
    fn far_fighter_walks_to_the_runner_before_asking() {
        let mut s = Shared::default();
        s.roster = vec![member("R", Job::HideRunner), member("F", Job::Duelist)];
        s.live.insert("R".into(), live(DESK, 5, vec![(crate::ids::BRONZE_PICKAXE, 1)]));
        s.live.insert("F".into(), live(SOUTH, 7, hides(11)));
        let sh = Arc::new(Mutex::new(s));
        let wf = fighter_world(SOUTH, 11);
        let mut hc = HideCtl::default();

        // the runner holds the desk
        assert_eq!(resolve_owner(&mut sh.lock()).as_deref(), Some("R"));
        // the fighter joins the line and walks to the desk while it waits
        let mut o = out();
        giver_tick("F", &wf, &mut o, &sh, &mut hc, true);
        assert!(crate::desk::in_line(&sh, &HIDE_DESK, "F"));
        let mut walk = out(); walk.move_click(DESK.0, DESK.1, true);
        assert_eq!(o.buf, walk.buf, "a queued fighter walks to the desk");

        // the runner picks it from 20 tiles away (the old desk did too, and then waited on a request that never came)
        let mut wr = World::default(); wr.me.pos = Some((DESK.0, DESK.1, 0)); wr.inv.slots = vec![Some((crate::ids::BRONZE_PICKAXE, 1))];
        let mut rc = DeskCtl::default();
        assert!(crate::desk::owner_tick("R", &[&HIDE_DESK], &wr, &mut out(), &sh, &mut rc, &hide_load));
        assert_eq!(crate::desk::current(&sh, &HIDE_DESK).as_deref(), Some("F"));

        // its turn: the first packet is a walk to the runner, not OPPLAYER4
        let mut o = out();
        giver_tick("F", &wf, &mut o, &sh, &mut hc, true);
        let mut ask = out(); ask.op_player_trade(5);
        assert_eq!(o.buf, walk.buf, "a far fighter walks to the runner first");
        assert_ne!(o.buf, ask.buf);
        // next to the runner it asks
        let mut o = out();
        giver_tick("F", &fighter_world((DESK.0, DESK.1 - 1), 11), &mut o, &sh, &mut hc, true);
        assert_eq!(o.buf, ask.buf, "next to the runner the fighter asks once");
    }

    /// a fighter that stops giving (its turn ended, it left the pen) leaves the line
    #[test]
    fn not_giving_leaves_the_line() {
        let sh = Arc::new(Mutex::new(Shared::default()));
        sh.lock().desks.entry(HIDE_DESK.name).or_default().queue.push_back("F".into());
        giver_tick("F", &fighter_world(SOUTH, 3), &mut out(), &sh, &mut HideCtl::default(), false);
        assert!(!crate::desk::in_line(&sh, &HIDE_DESK, "F"));
    }

    /// the desk holder: the first runner in roster order at the desk with room; kept mid-turn even once full (the
    /// turn's counts are its own), and handed over only after the turn
    #[test]
    fn owner_is_sticky_mid_turn() {
        let mut s = Shared::default();
        s.roster = vec![member("A", Job::HideRunner), member("B", Job::HideRunner)];
        s.live.insert("A".into(), live((3100, 3240), 4, vec![]));   // at the bank
        s.live.insert("B".into(), live(DESK, 5, hides(10)));         // at the desk, 18 free slots
        assert_eq!(resolve_owner(&mut s).as_deref(), Some("B"));
        // A comes back while B is mid-turn and B's inventory fills: B keeps the desk
        s.desks.get_mut(HIDE_DESK.name).unwrap().current = Some("F".into());
        s.live.insert("A".into(), live(DESK, 4, vec![]));
        s.live.insert("B".into(), live(DESK, 5, hides(20)));
        assert_eq!(resolve_owner(&mut s).as_deref(), Some("B"));
        // the turn ends: B (8 free slots) can't take another load, A takes the desk
        s.desks.get_mut(HIDE_DESK.name).unwrap().current = None;
        assert_eq!(resolve_owner(&mut s).as_deref(), Some("A"));
        // the holder walks off mid-turn: B takes the desk, and the turn goes back to the front of the line for B to
        // pick with its own counts
        s.desks.get_mut(HIDE_DESK.name).unwrap().current = Some("F".into());
        s.live.insert("B".into(), live(DESK, 5, vec![]));
        s.live.insert("A".into(), live((3100, 3240), 4, vec![]));
        assert_eq!(resolve_owner(&mut s).as_deref(), Some("B"));
        let d = &s.desks[HIDE_DESK.name];
        assert!(d.current.is_none()); assert_eq!(d.queue.front().map(|n| n.as_str()), Some("F"));
        // nobody at the desk: nobody holds it
        s.live.insert("B".into(), live((3100, 3240), 5, vec![]));
        assert_eq!(resolve_owner(&mut s), None);
    }

    // ---- Prayer: bones from our own kills, in the respawn gap ----
    /// a chicken fighter at `pos` with `inv` (sword, food), bone piles at `piles`
    fn pen_world(pos: (i32, i32), inv: Vec<(u16, u32)>, piles: &[(i32, i32)]) -> World {
        let mut w = World::default(); w.me.pos = Some((pos.0, pos.1, 0));
        w.inv.slots = inv.into_iter().map(Some).collect();
        for t in piles { w.objs.insert(*t, vec![(BONES, 1), (FEATHER, 5)]); }
        w
    }
    fn npc(nid: u16, ntype: u16, x: i32, z: i32) -> rs_proto::npc::Npc { rs_proto::npc::Npc { nid, ntype, x, z, anim: 0, anim_n: 0, face: 0xffff } }
    const KILL: (i32, i32) = (3229, 3299);
    fn ctl_killed(at: (i32, i32), ago: u64) -> DuelCtl { let mut c = DuelCtl::default(); c.g_kills.push((at, Instant::now() - Duration::from_secs(ago))); c }

    /// bones on our own recent kill tile (or the tile next to it: a cow is 2x2) are taken; anyone else's are not
    #[test]
    fn takes_only_its_own_kills_bones() {
        let w = pen_world((3230, 3298), vec![(crate::duel::BRONZE_SWORD, 1)], &[(KILL.0 + 1, KILL.1), (3224, 3295)]);
        assert_eq!(bone_step(&w, &CHICKENS, &ctl_killed(KILL, 3), false), Some(BoneStep::Take(KILL.0 + 1, KILL.1)));
        // nobody's kill of ours: leave every pile (after 100 ticks other fighters' bones are visible to us too)
        assert_eq!(bone_step(&w, &CHICKENS, &DuelCtl::default(), false), None);
        // our kill, but older than the private window
        assert_eq!(bone_step(&w, &CHICKENS, &ctl_killed(KILL, 60), false), None);
        // outside the pen
        let w2 = pen_world((3230, 3298), vec![], &[(3221, 3299)]);
        assert_eq!(bone_step(&w2, &CHICKENS, &ctl_killed((3221, 3299), 1), false), None);
    }

    /// the loot rules: a barred tile (the 10 s stale-pile skip, "I can't reach that") is skipped, and no free slot, no take
    #[test]
    fn bones_follow_the_loot_rules() {
        let w = pen_world((3230, 3298), vec![], &[KILL]);
        let mut c = ctl_killed(KILL, 2);
        c.g_bad_tiles.push((KILL, Instant::now()));
        assert_eq!(bone_step(&w, &CHICKENS, &c, false), None);
        let full = pen_world((3230, 3298), vec![(crate::duel::BRONZE_SWORD, 1); 28], &[KILL]);
        assert_eq!(bone_step(&full, &CHICKENS, &ctl_killed(KILL, 2), false), None);
        // the stale-pile skip: the same tile with nothing landing for 10 s gives up (per item: a hide try doesn't reset it)
        assert!(!stale_pile("stale-test", BONES, KILL, 0));
        assert!(!stale_pile("stale-test", COW_HIDE, (1, 1), 0));
        LOOT_TRY.lock().get_mut(&("stale-test".to_string(), BONES)).unwrap().1 = Instant::now() - Duration::from_secs(11);
        assert!(stale_pile("stale-test", BONES, KILL, 0));
        assert!(!stale_pile("stale-test", BONES, KILL, 0), "a fresh try after the skip");
    }

    /// a held bone the farm picked up is buried before the next pickup; quest bones (never picked up by the farm, or a
    /// quest that keeps them) never are; and a live target means no Prayer at all (the kill loop comes first)
    #[test]
    fn big_bones_reserved_are_banked_not_buried() {
        assert!(buries_with(true, BIG_BONES, 0));
        assert!(!buries_with(true, BIG_BONES, 22_400), "the Oath's toll: banked");
        assert!(buries_with(true, BONES, 22_400), "plain bones still buried");
        assert!(!buries_with(false, BONES, 0), "Prayer 43+: bones are loot");
    }

    #[test]
    fn buries_only_the_farms_bones() {
        let w = pen_world((3230, 3298), vec![(crate::duel::BRONZE_SWORD, 1), (BONES, 1)], &[KILL]);
        let mut c = ctl_killed(KILL, 2);
        c.g_bones_owed = 1;
        assert_eq!(bone_step(&w, &CHICKENS, &c, false), Some(BoneStep::Bury(1)));
        assert_eq!(bone_step(&w, &CHICKENS, &c, true), Some(BoneStep::Take(KILL.0, KILL.1)), "a quest keeps bones: take, never bury");
        c.g_bones_owed = 0;
        assert_eq!(bone_step(&w, &CHICKENS, &c, false), Some(BoneStep::Take(KILL.0, KILL.1)), "Demon Slayer's bones stay");
        c.g_bones_owed = 1; c.g_target = Some(7);
        assert_eq!(bone_step(&w, &CHICKENS, &c, false), None);
    }

    /// the whole think: with a chicken free to fight, the fighter attacks it even with bones waiting; with every chicken
    /// claimed (the respawn gap), it takes the bones, counts the one that lands as owed, and buries it
    #[test]
    fn full_pack_fighter_banks_its_loot_keeping_food_and_gear() {
        let _t = SERIAL.lock();
        let rt = Routes::default();
        let mut w = pen_world((3253, 3280), vec![(COW_HIDE, 1), (526, 1)], &[]);
        let mut slots: Vec<Option<(u16, u32)>> = vec![Some((crate::ids::COINS, 50)), Some((FOOD[0], 2)), Some((crate::duel::WOODEN_SHIELD, 1)), Some((COW_HIDE, 3))];
        slots.extend((0..24).map(|i| Some(([1095u16, 1741, 317, 321][i % 4], 1))));
        w.inv.slots = slots;
        assert_eq!(bankable_loot("T", &w, &COWS), vec![317, 321, 1095, 1741], "loot only: food, coins, shield, hides stay");
        // gear: a piece that does not beat the worn one is banked
        let (iron, mith) = (crate::duel::WEAPONS[0], *crate::duel::WEAPONS.last().unwrap());
        let mut gw = pen_world((3253, 3280), vec![], &[]);
        gw.worn.slots = vec![None; 14]; gw.worn.slots[3] = Some((mith, 1));
        assert!(!keeps_gear(iron, &gw), "worse gear is banked");
        gw.worn.slots[3] = Some((iron, 1));
        assert!(!keeps_gear(iron, &gw), "equal gear is banked");
        let mut fw = pen_world((3253, 3280), vec![(FEATHER, 499)], &[]);
        assert!(bankable_loot("T", &fw, &COWS).is_empty(), "a small feather stack stays");
        fw.inv.slots[0] = Some((FEATHER, 600));
        assert_eq!(bankable_loot("T", &fw, &COWS), vec![FEATHER], "a big stack goes to the bank");
        let b = crate::fleet::BANKS[0];
        w.me.pos = Some((b.1, b.2, 0));
        let Some(Ok(_)) = crate::fleet::nearest_bank(&rt, &w) else { panic!("at a bank") };
        let Some(p) = loot_bank_plan("T", &w, &COWS, &rt) else { panic!("deposit plan") };
        let [Action::BankOps { ops, .. }] = p.as_slice() else { panic!("{p:?}") };
        for o in [crate::ids::COINS, FOOD[0], crate::duel::WOODEN_SHIELD, COW_HIDE] { assert!(!ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if *x == o)), "kept {o}"); }
        assert!(ops.iter().any(|op| matches!(op, BankOp::DepositAll(1095))));
        w.inv.slots.truncate(10);
        assert!(loot_bank_plan("T", &w, &COWS, &rt).is_none(), "room: no trip");
    }
    fn stats_ok(hp: u8, att: u8) -> impl Fn(&str, &Pen) -> bool { move |_, p| hp >= p.min_hp && att >= p.min_att }
    /// giants first and only for fighters who can take them (hp 40+, attack/strength 25+); the rest deal over the open pens
    #[test]
    fn giants_take_only_strong_fighters_and_fill_first() {
        let _t = SERIAL.lock();
        let names: Vec<String> = (0..14).map(|i| format!("S{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let strong = assign_by(&refs, &PENS, &stats_ok(55, 40));
        assert_eq!(strong.values().filter(|p| p.name == GIANTS.name).count(), GIANTS.cap);
        assert_eq!(strong["S00"].name, "hobgoblins", "the first names take the talisman pen");
        assert_eq!(strong["S06"].name, "giants", "the next ones the giants");
        let weak = assign_by(&refs, &PENS, &stats_ok(35, 40));
        assert!(weak.values().all(|p| p.name != GIANTS.name), "under 40 hp stays out");
        assert_eq!(weak.len(), 14);
        assert!(assign_by(&refs, &PENS, &stats_ok(55, 20)).values().all(|p| p.name != GIANTS.name));
    }
    /// the wizards pen (fire/water talismans, altar.rs) fills after the hobgoblins and the giants: live there are ~20 Steels
    /// over its gate (2026-11-29), so Steels 15 and 16 take it; fewer than 15 strong fighters leave it empty
    #[test]
    fn wizards_pen_fills_after_hobgoblins_and_giants() {
        let _t = SERIAL.lock();
        let names: Vec<String> = (0..30).map(|i| format!("W{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let a = assign_by(&refs, &PENS, &stats_ok(60, 60));
        assert_eq!(a.values().filter(|p| p.name == DARK_WIZARDS.name).count(), DARK_WIZARDS.cap);
        let before: usize = PENS.iter().take_while(|p| p.name != DARK_WIZARDS.name).map(|p| p.cap).sum();
        assert_eq!(a[&format!("W{before:02}")].name, DARK_WIZARDS.name, "the wizards take the fighters after every gated pen before them");
        assert!(DARK_WIZARDS.loot == 0 && DARK_WIZARDS.food == 0);
        let few = &refs[..HOBGOBLINS.cap + GIANTS.cap];
        let few = &few[..few.len().min(before)];
        assert!(assign_by(few, &PENS, &stats_ok(60, 60)).values().all(|p| p.name != DARK_WIZARDS.name));
        assert!(assign_by(&refs, &PENS, &stats_ok(30, 60)).values().all(|p| p.name != DARK_WIZARDS.name), "under 40 hp stays out");
    }
    /// the wizards' holders keep the pen against the name-order deal and a Prayer-43 rank; the idle re-deal waits out the respawn
    #[test]
    fn wizard_holders_stay_and_wait_out_the_respawn() {
        let _t = SERIAL.lock();
        let names: Vec<String> = (0..30).map(|i| format!("W{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let ok = stats_ok(60, 60);
        let base = assign_by(&refs, &PENS, &ok);
        let hold: Vec<&str> = refs.iter().copied().filter(|n| base[*n].name != DARK_WIZARDS.name).take(2).collect();
        let keep = |n: &str| hold.contains(&n).then_some(DARK_WIZARDS.name);
        let a = assign_sticky(&refs, &PENS, &ok, &|n| if hold.contains(&n) { 0 } else { 2 }, &|p| p.cap, &keep);
        for n in &hold { assert_eq!(a[*n].name, DARK_WIZARDS.name, "{n} keeps the wizards"); }
        assert_eq!(a.values().filter(|p| p.name == DARK_WIZARDS.name).count(), DARK_WIZARDS.cap, "still at the cap");
        assert!(idle_redeal(&DARK_WIZARDS) > Duration::from_secs(60) && idle_redeal(&GOBLINS) == IDLE_REDEAL);
        assert_eq!(wizard_cap_with(true, None), 2);
        assert_eq!(wizard_cap_with(false, Some(Duration::from_secs(60))), 2, "dwell after the need");
        assert_eq!(wizard_cap_with(false, None), 1);
    }
    /// Steels (Attack/Strength above the recruit ceiling) never deal into the cows or chickens, even when the better pens
    /// are full: they overflow onto goblins and warriors; recruits still take the low pens
    #[test]
    fn strong_fighters_leave_the_low_pens_to_recruits() {
        let _t = SERIAL.lock();
        let names: Vec<String> = (0..20).map(|i| format!("S{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let lvl = |l: u8| move |_: &str, p: &Pen| l >= p.min_att && recruit_ok(p, l);
        let a = assign_by(&refs, &PENS, &|n, p| 55 >= p.min_hp && lvl(48)(n, p));
        assert!(a.values().all(|p| p.name != "cows" && p.name != "chickens"), "{:?}", a.values().map(|p| p.name).collect::<Vec<_>>());
        assert_eq!(a.len(), 20);
        assert_eq!(a.values().filter(|p| p.name == "giants").count(), GIANTS.cap);
        // recruits (level 10) deal over cows, chickens, goblins and warriors as before
        let r = assign_by(&refs, &PENS, &|n, p| 15 >= p.min_hp && lvl(10)(n, p));
        assert!(r.values().any(|p| p.name == "cows") && r.values().any(|p| p.name == "chickens"));
        // idle redeal: a level-48 fighter never lands on a recruit pen, a level-10 one may
        assert_eq!(redeal_pick(&GOBLINS, 10, &|p: &Pen| if p.name == "chickens" { 0 } else { p.cap }).unwrap().name, "chickens");
        assert!(redeal_pick(&GOBLINS, 48, &|p: &Pen| if p.name == "chickens" { 0 } else { p.cap }).is_none());
    }
    /// the talisman pen: up to its cap (6) of fighters with hp 40+ and attack/strength 25+, before the giants; nobody weaker
    #[test]
    fn talisman_pen_deals_to_its_cap_and_level_gate() {
        let _t = SERIAL.lock();
        let names: Vec<String> = (0..20).map(|i| format!("T{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let a = assign_by(&refs, &PENS, &stats_ok(45, 50));
        assert_eq!(a.values().filter(|p| p.name == HOBGOBLINS.name).count(), HOBGOBLINS.cap);
        assert_eq!(a.values().filter(|p| p.name == GIANTS.name).count(), GIANTS.cap, "the giants keep their fighters");
        assert!((4..=6).contains(&HOBGOBLINS.cap));
        assert!(assign_by(&refs, &PENS, &stats_ok(39, 50)).values().all(|p| p.name != HOBGOBLINS.name), "under 40 hp stays out");
        assert!(assign_by(&refs, &PENS, &stats_ok(45, 24)).values().all(|p| p.name != HOBGOBLINS.name), "attack/strength under 25 stays out");
        // three eligible: all three take the talisman pen, none the giants
        let few = assign_by(&refs, &PENS, &|n, p| { let hp = if n < "T03" { 45 } else { 30 }; hp >= p.min_hp && 50 >= p.min_att });
        assert_eq!(few.values().filter(|p| p.name == HOBGOBLINS.name).count(), 3);
        assert_eq!(few.values().filter(|p| p.name == GIANTS.name).count(), 0);
        // the Wilderness pen is fed and retreats at Edgeville (the RC site bank), the giants still at Draynor
        assert_eq!(food_bank(&HOBGOBLINS).0, crate::site::BODY.bank);
        assert_eq!(food_bank(&GIANTS).0, DRAYNOR_BANK);
        let mut w = pen_world(HOBGOBLINS.camp, vec![], &[]);
        assert!(HOBGOBLINS.here(&w) && retreat(&HOBGOBLINS, &w), "no food in the pen: out");
        w.inv.slots = vec![Some((379, 1)); 6];
        assert!(!retreat(&HOBGOBLINS, &w));
        assert!(HOBGOBLINS.zone.1 >= 3520 && HOBGOBLINS.loot == NATURE_TALISMAN && in_pen(&w));
    }
    /// a cow-pen fighter hurt below half eats what the supply round gave it, lobster included (Cy Smith held 2 lobsters and
    /// died twice at the cows without eating: the pen's own food list was shrimp, anchovies, bread, 2026-11-26)
    #[test]
    fn hurt_cow_fighter_eats_lobster() {
        let _t = SERIAL.lock();
        let w = pen_world(COWS.camp, vec![(379, 2)], &[]);
        ASSIGN.lock().insert("Eat Test".into(), &COWS);
        let mut o = out();
        assert!(tick("Eat Test", &w, &mut o, &mut DuelCtl::default(), 3, 10));
        let mut want = out(); want.op_held1(379, 0);
        assert_eq!(o.buf, want.buf, "eats the lobster at 3/10");
    }
    /// talismans: picked up off our own kill tile in any pen (the drop logged and counted), never kept in the pack: law
    /// and nature go to the bank at once, the others with the next loot trip
    #[test]
    fn talismans_are_taken_and_banked() {
        let _t = SERIAL.lock();
        let (cx, cz) = HOBGOBLINS.camp;
        let mut w = pen_world((cx, cz), vec![(379, 1); 6], &[]);
        w.stats.insert(3, (15000, 45));
        w.objs.insert((cx + 1, cz), vec![(BONES, 1), (NATURE_TALISMAN, 1)]);
        ASSIGN.lock().insert("Tal Test".into(), &HOBGOBLINS);
        KILLED.lock().insert("Tal Test".into(), vec![((cx + 1, cz), 122, Instant::now())]);
        let mut c = DuelCtl::default();
        let mut o = out();
        assert!(tick("Tal Test", &w, &mut o, &mut c, 45, 45));
        let mut want = out(); want.take_obj_walk(cx + 1, cz, NATURE_TALISMAN, true);
        assert_eq!(o.buf, want.buf, "the talisman is picked up");
        assert!(STATS.lock().tal_dropped.get("nature").is_some_and(|n| *n >= 1), "the drop is counted");
        // the giants (loot 0) take a body talisman too
        let (gx, gz) = GIANTS.camp;
        let mut g = pen_world((gx, gz), vec![(379, 1); 6], &[]);
        g.objs.insert((gx, gz + 1), vec![(1446, 1)]);
        ASSIGN.lock().insert("Tal Gi".into(), &GIANTS);
        let mut o = out();
        assert!(tick("Tal Gi", &g, &mut o, &mut DuelCtl::default(), 45, 45));
        let mut want = out(); want.take_obj_walk(gx, gz + 1, 1446, true);
        assert_eq!(o.buf, want.buf);
        // held: a nature talisman is bankable at once (plenty of room); a body talisman only with a full pack, never kept
        let mut h = pen_world((cx, cz), vec![(379, 1), (NATURE_TALISMAN, 1), (1446, 1)], &[]);
        assert_eq!(bankable_loot("T", &h, &HOBGOBLINS), vec![NATURE_TALISMAN]);
        assert!(!tick("Tal Test", &h, &mut out(), &mut DuelCtl::default(), 45, 45), "back to the planner: the bank");
        for t in [LAW_TALISMAN, NATURE_TALISMAN, 1446] { assert!(!keeps_loot(t, &HOBGOBLINS, &h), "{t} is not kept in the pack"); }
        h.inv.slots.resize(26, Some((1095, 1)));
        assert_eq!(bankable_loot("T", &h, &HOBGOBLINS), vec![1095, 1446, NATURE_TALISMAN]);
        let rt = Routes::default();
        let b = crate::fleet::BANKS[3];
        let mut at = pen_world((b.1, b.2), vec![(379, 1), (LAW_TALISMAN, 1)], &[]);
        let Some(p) = loot_bank_plan("T", &at, &HOBGOBLINS, &rt) else { panic!("deposit plan") };
        let [Action::BankOps { ops, .. }] = p.as_slice() else { panic!("{p:?}") };
        assert!(matches!(ops.as_slice(), [BankOp::DepositAll(LAW_TALISMAN)]), "{ops:?}");
        // the counts: held at the bank, then gone there = banked; gone away from a bank = lost
        TAL_HELD.lock().remove("Tal Count");
        note_talismans("Tal Count", &at);
        at.inv.slots[1] = None;
        let before = STATS.lock().tal_banked.get("law").copied().unwrap_or(0);
        note_talismans("Tal Count", &at);
        assert_eq!(STATS.lock().tal_banked.get("law").copied().unwrap_or(0), before + 1);
    }
    #[test]
    fn a_banked_better_weapon_sends_the_fighter_to_a_bank() {
        let _t = SERIAL.lock();
        let rt = Routes::default();
        let mut w = pen_world((crate::fleet::BANKS[0].1, crate::fleet::BANKS[0].2), vec![], &[]);
        w.worn.slots = vec![None; 14]; w.inv.slots = vec![None; 28]; w.bank_seen = true;
        w.stats.insert(3, (1154, 40)); w.stats.insert(0, (273742, 50)); w.stats.insert(2, (273742, 50));
        w.bank.slots = vec![Some((1329, 1))];
        ASSIGN.lock().insert("Fetch Test".into(), &GOBLINS);
        let p = gear_fetch_plan("Fetch Test", &w, &rt).expect("a withdraw plan");
        assert!(matches!(p.as_slice(), [Action::BankOps { ops, .. }] if matches!(ops.as_slice(), [BankOp::WithdrawOne(1329)])), "{p:?}");
        assert!(gear_fetch_plan("Fetch Test", &w, &rt).is_none(), "once per piece per 10 min");
    }

    fn giant_fighter(name: &str, pos: (i32, i32), inv: Vec<(u16, u32)>, hp: (u8, u32)) -> World {
        ASSIGN.lock().insert(name.to_string(), &GIANTS);
        let mut w = pen_world(pos, inv, &[]);
        w.stats.insert(3, (hp.1, hp.0)); // (xp, current)
        w
    }
    /// the way to the giants: food first (Draynor bank), then one webwalk trip; in the dungeon nothing is "lost"
    #[test]
    fn giant_fighter_fetches_food_then_travels_down() {
        let _t = SERIAL.lock();
        let rt = Routes::default();
        let w = giant_fighter("Gi Plan", (3230, 3297), vec![(crate::duel::BRONZE_SWORD, 1)], (55, 15000));
        // no food: the food desks first (none known yet: it waits for a courier's first think), the bank once that falls back
        if !crate::courier::food::known() {
            assert!(fighter_plan("Gi Plan", &w, &rt).is_empty(), "waiting for the food desks");
            assert_eq!(crate::questsupply::asking("Gi Plan"), Some((crate::questsupply::FOOD, 8)));
        }
        crate::questsupply::test_fell("Gi Plan");
        assert!(matches!(fighter_plan("Gi Plan", &w, &rt).as_slice(), [Action::Travel(_)]), "fallen back: to the Draynor bank");
        let w = giant_fighter("Gi Plan", (DRAYNOR_BANK.0, DRAYNOR_BANK.1), vec![], (55, 15000));
        assert!(matches!(fighter_plan("Gi Plan", &w, &rt).as_slice(), [Action::WalkNear(..), Action::BankOps { .. }]));
        let w = giant_fighter("Gi Plan", (3230, 3297), vec![(379, 1); 6], (55, 15000));
        let v = fighter_plan("Gi Plan", &w, &rt);
        assert!(matches!(v.as_slice(), [Action::Travel(_)]), "{v:?}");
        // in a dungeon corridor (not yet in the pen): plan on to the camp; in the pen: nothing to plan
        let w = giant_fighter("Gi Plan", (3103, 9909), vec![(379, 6)], (55, 15000));
        assert!(in_dungeon(&w) && matches!(fighter_plan("Gi Plan", &w, &rt).as_slice(), [Action::Travel(_)]));
        assert!(!crate::recovery::lost(Job::Duelist, &w) && crate::recovery::lost(Job::Miner, &w));
        let w = giant_fighter("Gi Plan", (3112, 9835), vec![(379, 6)], (55, 15000));
        assert!(GIANTS.here(&w) && fighter_plan("Gi Plan", &w, &rt).is_empty());
    }
    /// the bank looked at and holding no food (or a trip that brought none): the fighter works the goblins, not a livelock
    #[test]
    fn prayer_43_steels_take_the_giants_first_and_lower_holders_do_not_swap() {
        let _t = SERIAL.lock();
        let ok = |_: &str, p: &Pen| p.min_prayer == 0; // (the Prayer-gated hunts are hunts.rs' test)
        let holders = |m: &HashMap<String, &'static Pen>| { let mut v: Vec<String> = m.iter().filter(|(_, p)| p.name == GIANTS.name).map(|(n, _)| n.clone()).collect(); v.sort(); v };
        // 16 Steels: the hobgoblins fill first, the rest (the last names) hold the giants
        let names: Vec<String> = (0..24).map(|i| format!("S{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let base = assign_ranked(&refs, &PENS, &ok, &|_| 2);
        let low = holders(&base);
        assert!(!low.is_empty());
        // S00 and S01 reach 43: they take giants slots from the lower holders, who go on to the next pen
        let hi = |n: &str| n == "S00" || n == "S01";
        let rank = |n: &str, old: &HashMap<String, &'static Pen>| if hi(n) { 0 } else if old.get(n).is_some_and(|o| o.name == GIANTS.name) { 1 } else { 2 };
        let a = assign_ranked(&refs, &PENS, &ok, &|n| rank(n, &base));
        let h = holders(&a);
        assert_eq!(h.len(), GIANTS.cap);
        assert!(h.contains(&"S00".to_string()) && h.contains(&"S01".to_string()));
        assert_eq!(h.iter().filter(|n| low.contains(n)).count(), GIANTS.cap - 2, "two lower holders gave way, the other holders stayed");
        // hysteresis: dealing again with the new holders changes nothing, and a lower Steel never swaps with another
        let b = assign_ranked(&refs, &PENS, &ok, &|n| rank(n, &a));
        assert_eq!(holders(&b), h);
        // a 43+ Steel at the giants needs no food there, a lower one does
        let (gx, gz) = GIANTS.camp;
        let mut w = giant_fighter("Gi P43", (gx, gz), vec![], (55, 15000));
        assert!(food_need(&GIANTS, &w) > 0);
        w.stats.insert(crate::duel::PRAYER, (400_000, 43));
        assert_eq!(food_need(&GIANTS, &w), 0);
        assert!(!cook_hungry(&GIANTS, &w) && !retreat(&GIANTS, &w));
    }
    #[test]
    fn fetch_replans_keep_the_first_stamp_and_unreachable_bars_last() {
        note_fetch("Nf Test", 0);
        std::thread::sleep(Duration::from_millis(5));
        note_fetch("Nf Test", 0);
        { let m = FETCHED.lock(); assert!(m["Nf Test"].0.elapsed() >= Duration::from_millis(5)); }
        FETCHED.lock().insert("Nf Test".into(), (Instant::now() - Duration::from_secs(30), 0));
        note_fetch("Nf Test", 3);
        assert_eq!(FETCHED.lock()["Nf Test"].1, 3, "an old stamp is replaced by the next trip");
        assert_eq!(bar_secs(-2), 600);
        assert_eq!(bar_secs(-1), 10);
    }

    #[test]
    fn slayer_pen_camp_behind_a_door_is_a_travel_not_a_walk() {
        let _t = SERIAL.lock();
        ASSIGN.lock().insert("Rogue Edge".into(), &crate::slayer::K_ROGUES);
        let w = pen_world((3296, 3931), vec![(crate::quest::survive::FOOD[0].0, 8)], &[]); // just east of the Rogues' Castle zone
        let v = fighter_plan("Rogue Edge", &w, &Routes::default());
        ASSIGN.lock().remove("Rogue Edge");
        assert!(matches!(v.as_slice(), [Action::Travel(_)]), "{v:?}");
    }

    #[test]
    fn slayer_fighter_with_no_target_far_from_camp_hands_back_and_travels() {
        let _t = SERIAL.lock();
        ASSIGN.lock().insert("Rogue Door".into(), &crate::slayer::K_ROGUES);
        let w = pen_world((3290, 3930), vec![(crate::quest::survive::FOOD[0].0, 8)], &[]);
        let (mut o, mut c) = (out(), DuelCtl::default());
        c.g_bad_tiles.push(((-2, 5), Instant::now()));
        assert!(!tick("Rogue Door", &w, &mut o, &mut c, 70, 70), "no target 6 tiles from the camp: back to the planner");
        assert!(c.g_bad_tiles.is_empty(), "the unreachable bars are lifted");
        let v = fighter_plan("Rogue Door", &w, &Routes::default());
        ASSIGN.lock().remove("Rogue Door");
        assert!(matches!(v.as_slice(), [Action::Travel(_)]), "{v:?}");
    }

    #[test]
    fn slayer_fighter_chasing_a_target_far_from_camp_is_not_pulled_back() {
        let _t = SERIAL.lock();
        ASSIGN.lock().insert("Ice Chase".into(), &crate::slayer::K_ROGUES);
        let w = pen_world((3290, 3930), vec![(crate::quest::survive::FOOD[0].0, 8)], &[]);
        let v = fighter_plan("Ice Chase", &w, &Routes::default());
        ASSIGN.lock().remove("Ice Chase");
        assert!(v.is_empty(), "the tick did not hand back: the planner leaves the fight alone, {v:?}");
    }

    #[test]
    fn slayer_no_target_hand_back_is_not_repeated_within_the_gap() {
        let _t = SERIAL.lock();
        ASSIGN.lock().insert("Rogue Loop".into(), &crate::slayer::K_ROGUES);
        let w = pen_world((3290, 3930), vec![(crate::quest::survive::FOOD[0].0, 8)], &[]);
        let (mut o, mut c) = (out(), DuelCtl::default());
        c.g_bad_tiles.push(((-2, 5), Instant::now()));
        assert!(!tick("Rogue Loop", &w, &mut o, &mut c, 70, 70), "the first time: hand back, bars lifted");
        c.g_bad_tiles.push(((-2, 5), Instant::now()));
        assert!(tick("Rogue Loop", &w, &mut o, &mut c, 70, 70), "the second time inside the gap: stays, walks to the camp itself");
        assert_eq!(c.g_bad_tiles.len(), 1, "the unreachable bar stays");
        ASSIGN.lock().remove("Rogue Loop");
    }

    #[test]
    fn fighter_just_west_of_the_goblin_zone_walks_onto_the_camp() {
        let mut w = World::default(); w.me.pos = Some((3246, 3243, 0));
        ASSIGN.lock().insert("Edge Test".into(), &GOBLINS);
        let v = fighter_plan("Edge Test", &w, &Routes::default());
        ASSIGN.lock().remove("Edge Test");
        assert!(matches!(v.as_slice(), [Action::WalkNear(3249, 3243, 2)]), "{v:?}");
    }

    #[test]
    fn fence_edge_of_the_goblin_pen_is_not_stranded() {
        let _t = SERIAL.lock();
        let mut w = World::default(); w.me.pos = Some((3243, 3243, 0));
        assert!(!GOBLINS.here(&w) && in_pen(&w), "3243,3243 (west of the zone) counts as pen work");
        w.me.pos = Some((3230, 3243, 0));
        assert!(!in_pen(&w));
    }

    #[test]
    fn giant_fighter_without_bankable_food_works_the_goblins() {
        let _t = SERIAL.lock();
        let mut w = giant_fighter("Gi Dry", (3230, 3297), vec![], (55, 15000));
        assert!(pen_for("Gi Dry", &w).unwrap().name == GIANTS.name, "bank not looked at yet: go fetch");
        w.bank_seen = true;
        assert!(pen_for("Gi Dry", &w).unwrap().name == GIANTS.name, "no bank food: the cooks' desk");
        COOK_OFF.lock().insert("Gi Dry".into(), Instant::now() + Duration::from_secs(60));
        assert!(pen_for("Gi Dry", &w).unwrap().name == GOBLINS.name, "the cooks gave nothing: goblins");
        COOK_OFF.lock().remove("Gi Dry");
        w.bank.slots.push(Some((379, 9)));
        assert!(pen_for("Gi Dry", &w).unwrap().name == GIANTS.name, "the bank has lobsters");
        FETCHED.lock().insert("Gi Dry".into(), (Instant::now() - Duration::from_secs(60), 0));
        assert!(pen_for("Gi Dry", &w).unwrap().name == GIANTS.name, "a bank trip that brought nothing: the cooks");
        COOK_OFF.lock().insert("Gi Dry".into(), Instant::now() + Duration::from_secs(60));
        assert!(pen_for("Gi Dry", &w).unwrap().name == GOBLINS.name, "a trip that brought nothing");
        COOK_OFF.lock().remove("Gi Dry");
    }
    /// hungry for the giants with an empty bank: to the cooks' desk, and wait there (cook_tick trades)
    #[test]
    fn giant_fighter_goes_to_the_cooks_for_shrimps() {
        let _t = SERIAL.lock();
        crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        let rt = Routes::default();
        let (cx, cz) = crate::fleet::cook_food_desk().at;
        let mut w = giant_fighter("Gi Cook", (3230, 3297), vec![], (55, 15000));
        w.bank_seen = true;
        assert!(cook_hungry(&GIANTS, &w) && !can_fetch("Gi Cook", &w));
        COOK_OFF.lock().insert("Gi Cook".into(), Instant::now() + Duration::from_secs(60));
        assert!(!cooks_ok("Gi Cook"));
        COOK_OFF.lock().remove("Gi Cook");
        let at = giant_fighter("Gi Cook", (cx, cz), vec![], (55, 15000));
        let mut at = at; at.bank_seen = true;
        assert!(crate::courier::by_cooks(&at, 10), "the desk is by the cooks' wait tile");
        assert!(fighter_plan("Gi Cook", &at, &rt).is_empty(), "at the desk: stand, cook_tick trades");
        // 18 shrimps (54 hp) or 6 lobsters (72 hp): fed; 6 shrimps (18 hp) is hungry
        assert!(!cook_hungry(&GIANTS, &giant_fighter("Gi Cook", (cx, cz), vec![(315, 18)], (55, 15000))));
        assert!(!cook_hungry(&GIANTS, &giant_fighter("Gi Cook", (cx, cz), vec![(379, 6)], (55, 15000))));
        assert!(cook_hungry(&GIANTS, &giant_fighter("Gi Cook", (cx, cz), vec![(315, 6)], (55, 15000))));
        assert!(GIANTS.cap == 8 && GIANT_FOOD * 3 == GIANT_HEAL);
    }
    /// out of food and hurt in the pen: tick hands the bot back to the planner, which walks it to the bank
    #[test]
    fn giant_fighter_retreats_without_food_and_buries_big_bones() {
        let _t = SERIAL.lock();
        let rt = Routes::default();
        let mut w = giant_fighter("Gi Out", (3112, 9835), vec![], (20, 15000));
        w.stats.insert(3, (15000, 20));
        assert!(retreat(&GIANTS, &w));
        assert!(matches!(fighter_plan("Gi Out", &w, &rt).as_slice(), [Action::Travel(_)]));
        let mut o = out(); let mut c = DuelCtl::default();
        assert!(!tick("Gi Out", &w, &mut o, &mut c, 20, 55), "retreat gives the bot back to the planner");
        // with food it fights on, and eats lobster below two thirds hp
        let mut w = giant_fighter("Gi Out", (3112, 9835), vec![(379, 3)], (30, 15000));
        w.npcs.list.push(npc(7, 117, 3114, 9836));
        let mut o = out(); let mut c = DuelCtl::default();
        assert!(tick("Gi Out", &w, &mut o, &mut c, 30, 55));
        let mut eat = out(); eat.op_held1(379, 0);
        assert_eq!(o.buf, eat.buf, "eats a lobster at 30/55");
        // big bones: the pen's bones are what it takes and buries
        let w = pen_world((3112, 9835), vec![(crate::duel::BRONZE_SWORD, 1)], &[]);
        let mut w = w; w.objs.insert((3113, 9836), vec![(BIG_BONES, 1)]);
        assert_eq!(bone_step(&w, &GIANTS, &ctl_killed((3113, 9836), 3), false), Some(BoneStep::Take(3113, 9836)));
        w.objs.clear(); w.inv.slots.push(Some((BIG_BONES, 1)));
        let mut c = ctl_killed((3113, 9836), 3); c.g_bones_owed = 1;
        assert_eq!(bone_step(&w, &GIANTS, &c, false), Some(BoneStep::Bury(1)));
    }

    // ---- loot, Prayer 43, the loot runners (user, 2026-11-25) ----
    /// prayer xp for a level (Ivo Steel had 54,844: level 43)
    fn with_prayer(mut w: World, xp: u32) -> World { w.stats.insert(crate::duel::PRAYER, (xp, 1)); w }
    /// Ivo Steel's root cause: the giants' pen had `loot: 0`, and the pickup wanted only the pen's loot and talismans, so a
    /// giants Steel left coins, runes, herbs and big bones on the floor. Now it takes them (and leaves the junk).
    #[test]
    fn ivo_root_cause_giants_steel_picks_up_loot() {
        let _t = SERIAL.lock();
        assert_eq!(GIANTS.loot, 0, "the giants have no pen item: the pickup must not depend on it");
        for o in [crate::ids::COINS, 561, 563, 207, 1623, 225, 985, 1446, 532, 526, 1161 /* adamant full helm */] { assert!(is_loot(o, &GIANTS), "{o} is loot"); }
        for o in [1203 /* iron dagger */, 1153 /* iron full helm */, 1917 /* beer */, 1191 /* iron kiteshield */] { assert!(!is_loot(o, &GIANTS), "{o} is junk"); }
        let (gx, gz) = GIANTS.camp;
        for (pile, want) in [(crate::ids::COINS, crate::ids::COINS), (207, 207), (561, 561)] {
            let mut g = with_prayer(giant_fighter("Ivo Test", (gx, gz), vec![(379, 4)], (52, 50000)), 54_844);
            g.objs.insert((gx + 1, gz), vec![(1917, 1), (pile, 38)]);
            let mut o = out();
            assert!(tick("Ivo Test", &g, &mut o, &mut DuelCtl::default(), 45, 52));
            let mut take = out(); take.take_obj_walk(gx + 1, gz, want, true);
            assert_eq!(o.buf, take.buf, "takes {want}, not the beer");
        }
        // at Prayer 43 big bones are loot (any pile); below it they are the bury rule's, not the loot pickup's
        let mut g = with_prayer(giant_fighter("Ivo Test", (gx, gz), vec![(379, 4)], (52, 50000)), 54_844);
        assert_eq!(g.base_level(crate::duel::PRAYER), PROTECT_PRAYER);
        assert!(!buries(&g));
        g.objs.insert((gx + 1, gz), vec![(BIG_BONES, 1)]);
        let mut o = out();
        assert!(tick("Ivo Test", &g, &mut o, &mut DuelCtl::default(), 45, 52));
        let mut take = out(); take.take_obj_walk(gx + 1, gz, BIG_BONES, true);
        assert_eq!(o.buf, take.buf, "Prayer 43: big bones are picked up as loot");
        let g = with_prayer(g, 13_000);
        assert!(buries(&g));
        let mut o = out();
        assert!(tick("Ivo Test", &g, &mut o, &mut DuelCtl::default(), 45, 52));
        assert!(o.buf.is_empty(), "below 43: not someone else's bones (only our own kills', to bury)");
    }

    /// below Prayer 43 every bone held is buried at once (not in the respawn gap: a live giant waits), never kept or banked;
    /// at 43 the bones are loot and go with the runner's load
    #[test]
    fn bones_are_buried_below_43_and_loot_at_43() {
        let _t = SERIAL.lock();
        let (gx, gz) = GIANTS.camp;
        let mut w = with_prayer(giant_fighter("Bury Test", (gx, gz), vec![(379, 4), (BIG_BONES, 1)], (52, 50000)), 13_000);
        w.npcs.list.push(npc(9, 117, gx + 2, gz));
        let mut o = out();
        assert!(tick("Bury Test", &w, &mut o, &mut DuelCtl::default(), 45, 52));
        let mut bury = out(); bury.op_held1(BIG_BONES, 1);
        assert_eq!(o.buf, bury.buf, "buried before the next fight");
        assert!(keeps_loot(BIG_BONES, &GIANTS, &w), "held only to be buried: never a load, never banked");
        assert!(runner_load("Bury Test", &w, &GIANTS).is_empty());
        let w = with_prayer(w, 54_844);
        assert!(!keeps_loot(BIG_BONES, &GIANTS, &w));
        assert_eq!(runner_load("Bury Test", &w, &GIANTS), vec![(BIG_BONES, 0)], "Prayer 43: the bones go to the runner");
        // the old rule (79d7796: bones above 5 banked) is gone: a burying Steel's bones are never bankable
        let mut full = with_prayer(giant_fighter("Bury Test", (gx, gz), vec![(379, 4)], (52, 50000)), 13_000);
        full.inv.slots.extend((0..24).map(|_| Some((BIG_BONES, 1))));
        assert!(!bankable_loot("Bury Test", &full, &GIANTS).contains(&BIG_BONES));
    }

    /// The Steel's `wts loot` trigger: the load is everything not kept (hides outside the cows pen, junk gear, gems, herbs,
    /// coins over the float), never the law/nature talismans (banked at once) or the food; due only with the runner open, in
    /// the pen, at WTS_AT free slots and a LOAD_MIN-slot load.
    #[test]
    fn steel_wts_loot_trigger() {
        let _t = SERIAL.lock();
        let (cx, cz) = HOBGOBLINS.camp;
        let mut w = with_prayer(pen_world((cx, cz), vec![(379, 4), (crate::ids::COINS, 3200), (NATURE_TALISMAN, 1), (225, 1), (225, 1), (1623, 1), (561, 12)], &[]), 13_000);
        w.inv.slots.extend((0..13).map(|_| Some((COW_HIDE, 1))));
        let load = runner_load("Wts Test", &w, &HOBGOBLINS);
        assert_eq!(load, vec![(225, 0), (561, 0), (NATURE_TALISMAN, 0), (1623, 0), (COW_HIDE, 0)], "{load:?}: coins stay (rune gear)");
        assert_eq!(load_slots(&w, &load), 2 + 1 + 1 + 1 + 13, "herbs and hides a slot each; runes stack");
        assert!(keeps_loot(COW_HIDE, &COWS, &w), "the cows pen keeps its hides for the hide desk");
        assert!(!tradeable(2408, &HOBGOBLINS) && !tradeable(2409, &HOBGOBLINS), "the witches' diary and door key can't be traded");
        assert!(tradeable(1153, &HOBGOBLINS), "an iron full helm (shop and smith gear) can");
        assert!(wants_runner(true, true, WTS_AT, LOAD_MIN));
        assert!(!wants_runner(false, true, 2, 20), "runner closed: the bank rule");
        assert!(!wants_runner(true, false, 2, 20), "only from the pen");
        assert!(!wants_runner(true, true, WTS_AT + 1, 20), "room left: fight on");
        assert!(!wants_runner(true, true, 0, LOAD_MIN - 1), "a pack of food and gear: nothing worth the trip");
        // the runner open: a full pack hands back to the planner (loot_due), which walks to the meet spot; banking waits
        w.inv.slots.extend((0..4).map(|_| Some((1163, 1)))); // rune full helms: 27 used, 1 free
        ASSIGN.lock().insert("Wts Test".into(), &HOBGOBLINS);
        crate::courier::loot::test_open("hobgoblins", true);
        assert_eq!(bankable_loot("Wts Test", &w, &HOBGOBLINS), vec![NATURE_TALISMAN], "only the nature talisman would go to the bank itself");
        let due = loot_due("Wts Test", &w).expect("due");
        assert!(due.contains(&(1163, 0)) && due.contains(&(NATURE_TALISMAN, 0)), "a due load takes the talisman along");
        let rt = Routes::default();
        let p = fighter_plan("Wts Test", &w, &rt);
        assert!(matches!(p.as_slice(), [Action::Travel(_)]), "to the meet: {p:?}");
        assert!(!tick("Wts Test", &w, &mut out(), &mut DuelCtl::default(), 45, 45), "no fight while giving");
        // the load gone (traded): due ends, the Steel fights on
        w.inv.slots.retain(|x| x.is_some_and(|(o, _)| o == 379));
        w.inv.slots.push(Some((crate::ids::COINS, 3200)));
        assert!(loot_due("Wts Test", &w).is_none());
        assert!(!GIVING.lock().contains_key("Wts Test"), "the give is over");
        // a full pack with the runner closed: not due (the bank rule)
        w.inv.slots.extend((0..24).map(|_| Some((1163, 1))));
        crate::courier::loot::test_open("hobgoblins", false);
        assert!(loot_due("Wts Test", &w).is_none(), "runner closed: not due");
    }

    /// a giants Steel with a full pack and no runner banks from inside the dungeon (it stood in the pen before: the bank
    /// trip was surface-only)
    /// 2026-12-12: 26 of 28 slots (12 lobsters, bones, climbing boots, coins) sent a Steel 140 s to the bank with food in hand
    #[test]
    fn two_free_slots_with_food_in_hand_do_not_bank() {
        let _t = SERIAL.lock();
        assert!(!loot_trip_due(1, false) && !loot_trip_due(2, false), "food in hand: wait for a full pack");
        assert!(loot_trip_due(0, false), "a full pack goes");
        assert!(loot_trip_due(2, true) && loot_trip_due(1, true), "food low: the same visit restocks it");
        assert!(!loot_trip_due(3, true), "room for the food: no trip");
        ASSIGN.lock().insert("Slack Test".into(), &HOBGOBLINS);
        crate::courier::loot::test_open("hobgoblins", false);
        let (cx, cz) = HOBGOBLINS.camp;
        let mut w = pen_world((cx, cz), vec![(379, 12), (crate::ids::COINS, 5)], &[]);
        w.inv.slots = vec![Some((crate::ids::COINS, 5))];
        w.inv.slots.extend((0..12).map(|_| Some((379, 1))));
        w.inv.slots.extend((0..11).map(|_| Some((BONES, 1))));
        w.inv.slots.extend([Some((3105, 1)), Some((3105, 1))]);
        assert_eq!(w.free_slots(), 2);
        assert!(bankable_loot("Slack Test", &w, &HOBGOBLINS).is_empty(), "12 food held: no bank trip at 2 free");
        w.inv.slots.resize(28, Some((1095, 1)));
        assert_eq!(w.free_slots(), 0);
        assert!(bankable_loot("Slack Test", &w, &HOBGOBLINS).contains(&1095), "full: the junk goes");
    }

    #[test]
    fn full_pack_in_the_dungeon_banks_without_a_runner() {
        let _t = SERIAL.lock();
        let (gx, gz) = GIANTS.camp;
        let mut w = with_prayer(giant_fighter("Dung Test", (gx, gz), vec![(379, 4)], (52, 50000)), 13_000);
        w.inv.slots.extend((0..26).map(|_| Some((207, 1))));
        crate::courier::loot::test_open("giants", false);
        assert_eq!(bankable_loot("Dung Test", &w, &GIANTS), vec![207]);
        assert!(!tick("Dung Test", &w, &mut out(), &mut DuelCtl::default(), 45, 52), "to the planner");
        let rt = Routes::default();
        if crate::fleet::nearest_bank(&rt, &w).is_some() {
            assert!(!fighter_plan("Dung Test", &w, &rt).is_empty(), "the planner walks it to a bank from the dungeon");
        }
    }

    /// after a reload the deal waits for every online Steel's levels (a partial deal sent the stat-less ones on long trips
    /// to the open pens and shifted the gated pens' name order)
    #[test]
    fn reload_deal_waits_for_every_online_steels_levels() {
        let mut s = Shared::default();
        s.live.insert("Aa Steel".into(), Live { online: true, ..Default::default() });
        s.live.insert("Ab Steel".into(), Live { online: true, ..Default::default() });
        s.live.insert("Zz Steel".into(), Live { online: false, ..Default::default() });
        let names = ["Aa Steel", "Ab Steel", "Zz Steel"];
        s.duel.stats.insert("Ab Steel".into(), (60, 60, 40, 50, 0));
        assert!(deal_waits(&s, &names, false), "Aa Steel is online without levels");
        assert!(!deal_waits(&s, &names, true), "mid-run: deal (a stat-less Steel keeps its old pen)");
        s.duel.stats.insert("Aa Steel".into(), (60, 60, 40, 50, 0));
        assert!(!deal_waits(&s, &names, false), "an offline Steel doesn't hold the deal");
    }

    /// a camp trip for a pen the fighter is no longer dealt is dropped; its own pen's trip and other trips are kept
    #[test]
    fn stale_camp_trip_is_dropped() {
        let _t = SERIAL.lock();
        ASSIGN.lock().insert("Stale Test".into(), &HOBGOBLINS);
        let w = with_prayer(pen_world((3200, 3400), vec![(379, 6)], &[]), 13_000);
        assert_eq!(stale_trip("Stale Test", &w, "travel to 0,3249,3243~3"), Some(GOBLINS.name));
        assert_eq!(stale_trip("Stale Test", &w, "travel to 0,3088,3758~3"), None, "its own pen");
        assert_eq!(stale_trip("Stale Test", &w, "travel to 0,3088,3722~2"), None, "the loot meet");
        assert_eq!(stale_trip("Stale Test", &w, "walk near 3249,3243 (≤1)"), None);
    }

    #[test]
    fn idle_fighter_is_redealt_to_another_pen_with_room() {
        let load = |p: &Pen| if p.name == "cows" { COWS.cap } else if p.name == "chickens" { 1 } else { 2 };
        assert_eq!(redeal_pick(&GOBLINS, 1, &load).unwrap().name, "chickens");
        assert!(redeal_pick(&GOBLINS, 1, &|p: &Pen| p.cap).is_none());
        IDLE.lock().insert("Idler Test".into(), Instant::now() - IDLE_REDEAL - Duration::from_secs(1));
        ASSIGN.lock().insert("Idler Test".into(), &GOBLINS);
        idle_note("Idler Test", &GOBLINS, 1, true);
        assert_ne!(pen_of("Idler Test").unwrap().name, "goblins");
        ASSIGN.lock().remove("Idler Test"); MOVED.lock().remove("Idler Test");
    }

    #[test]
    fn twelve_fighters_over_small_pens_never_exceed_the_caps() {
        let names: Vec<String> = (0..12).map(|i| format!("S{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        // (over the open pens: the gated talisman pen and giants, 6 + 8, would absorb all 12)
        let open: Vec<&'static Pen> = PENS.iter().copied().filter(|p| p.min_hp == 0).collect();
        let a = assign(&refs, &open);
        assert_eq!(a.len(), 12);
        for p in PENS { let n = a.values().filter(|q| q.name == p.name).count(); assert!(n <= p.cap, "{} has {n}", p.name); }
        assert!(open.iter().skip(2).all(|p| a.values().any(|q| q.name == p.name)), "overflow reaches the new sites");
        let all = assign(&refs, &PENS);
        for p in PENS { let n = all.values().filter(|q| q.name == p.name).count(); assert!(n <= p.cap, "{} has {n}", p.name); }
        // 20 fighters over the two small pens and goblins: the pens stop at their caps, goblins takes the rest
        let many: Vec<String> = (0..16).map(|i| format!("T{i:02}")).collect();
        let refs: Vec<&str> = many.iter().map(|s| s.as_str()).collect();
        let three = assign(&refs, &[&COWS, &CHICKENS, &GOBLINS]);
        assert_eq!(three.values().filter(|q| q.name == COWS.name).count(), COWS.cap);
        assert_eq!(three.values().filter(|q| q.name == CHICKENS.name).count(), CHICKENS.cap);
        assert_eq!(three.values().filter(|q| q.name == GOBLINS.name).count(), GOBLINS.cap);
    }

    /// below Prayer 43 our kill's bones come before the next fight (user, 2026-11-25: buried at once, not in the respawn gap)
    #[test]
    fn prayer_bones_before_the_next_fight() {
        let me = "Prayer Gap Test";
        ASSIGN.lock().insert(me.into(), &CHICKENS);
        let mut w = pen_world((3230, 3298), vec![(crate::duel::BRONZE_SWORD, 1)], &[KILL]);
        w.objs.insert(KILL, vec![(BONES, 1)]); // (feathers would come first: the pen's loot, before any target)
        w.npcs.list.push(npc(4001, 41, 3233, 3299));
        let mut c = ctl_killed(KILL, 2);
        let mut o = out();
        assert!(tick(me, &w, &mut o, &mut c, 10, 10));
        let mut take = out(); take.take_obj_walk(KILL.0, KILL.1, BONES, true);
        assert_eq!(o.buf, take.buf, "our kill's bones before the free chicken");
        assert_eq!(c.g_target, None);
        // the chicken is someone else's too: the same
        release(me); c = ctl_killed(KILL, 2);
        CLAIMS.lock().insert(4001, ("someone else".into(), Instant::now()));
        let mut o = out();
        assert!(tick(me, &w, &mut o, &mut c, 10, 10));
        let mut take = out(); take.take_obj_walk(KILL.0, KILL.1, BONES, true);
        assert_eq!(o.buf, take.buf);
        // the bone lands: owed, and buried next think
        w.objs.clear(); w.inv.slots.push(Some((BONES, 1)));
        let mut o = out();
        assert!(tick(me, &w, &mut o, &mut c, 10, 10));
        assert_eq!(c.g_bones_owed, 1);
        let mut bury = out(); bury.op_held1(BONES, 1);
        assert_eq!(o.buf, bury.buf);
        // buried: nothing owed
        w.inv.slots.pop();
        assert!(tick(me, &w, &mut out(), &mut c, 10, 10));
        assert_eq!(c.g_bones_owed, 0);
        CLAIMS.lock().remove(&4001);
    }

    /// the runner only takes a fighter that still holds hides
    #[test]
    fn load_is_every_hide_or_none() {
        let mut s = Shared::default();
        s.live.insert("F".into(), live(SOUTH, 7, hides(10)));
        s.live.insert("E".into(), live(SOUTH, 8, vec![]));
        assert_eq!(hide_load(&s, &HIDE_DESK, "F"), Some(vec![(COW_HIDE, 0)]));
        assert_eq!(hide_load(&s, &HIDE_DESK, "E"), None);
    }
    // ---- combat shifts
    /// 40 pilots, 2 h a day each: 3-4 on shift at every minute of the day, each pilot exactly one 2 h window
    #[test]
    fn shift_windows_are_stable_and_capped() {
        let day0 = 1_795_564_800u64; // a UTC midnight
        // each pilot has exactly one 2 h window a day, the same start on every think inside it
        let off = offset_of("Rex Potter");
        assert_eq!(off, offset_of("Rex Potter"), "stable");
        let on = (0..DAY).step_by(60).filter(|t| window_at(off, day0 + t).is_some()).count() as u64;
        assert_eq!(on * 60, SHIFT_SECS);
        let st = window_at(off, day0 + off + 100).unwrap();
        assert_eq!(window_at(off, day0 + off + SHIFT_SECS - 1), Some(st));
        assert_eq!(window_at(off, day0 + off + SHIFT_SECS), None);
        assert_eq!(window_at(DAY - 600, day0 + DAY + 600), Some(day0 + DAY - 600), "a window wraps past midnight");
        // the window is the name's, not its list place: a roster change (another bot joining the job) moves nobody
        assert_ne!(offset_of("Ada Fisher"), offset_of("Bo Fisher"));
        // 87 Diggers: about 7 open on average, the cap 9
        let names: Vec<String> = (0..87).map(|i| format!("Dig {i}")).collect();
        let mean = (0..DAY / 600).map(|m| windows_open(&names, day0 + m * 600)).sum::<usize>() as f64 / (DAY / 600) as f64;
        assert!((6.0..8.5).contains(&mean), "mean {mean}");
        assert_eq!((shift_cap(87), shift_cap(40), shift_cap(0)), (9, 5, 1));
        assert_eq!(pilots_of(&["Zed Fisher", "Ada Fisher", "Bo Fisher"], 2), vec!["Ada Fisher".to_string(), "Bo Fisher".to_string()]);
    }

    /// Attack 5, then Defence 5 (steel kit), then the lowest of the three, Strength first on a tie
    #[test]
    fn shift_trains_attack_then_defence_then_the_lowest() {
        assert_eq!(shift_train(1, 1, 1), Train::Attack);
        assert_eq!(shift_train(4, 9, 1), Train::Attack);
        assert_eq!(shift_train(5, 1, 1), Train::Defence);
        assert_eq!(shift_train(5, 1, 5), Train::Strength);
        assert_eq!(shift_train(5, 5, 5), Train::Strength);
        assert_eq!(shift_train(6, 6, 5), Train::Defence);
        assert_eq!(shift_train(6, 7, 7), Train::Attack);
    }

    /// shift fighters fill the recruit pens (cows, chickens) by load, never move a Steel, keep their pen, and spill to the
    /// goblins only once both recruit pens are full
    #[test]
    fn shift_fighters_take_the_recruit_pens() {
        let mut base: HashMap<String, &'static Pen> = HashMap::new();
        for n in ["S1", "S2", "S3"] { base.insert(n.into(), &GOBLINS); }
        base.insert("S4".into(), &COWS);
        let none = |_: &str| None;
        let low = |_: &str| 1u8;
        let d = assign_shift(&["A", "B", "C"], &PENS, &base, &none, &low);
        let pen = |n: &str| d.iter().find(|(x, _)| x == n).map(|(_, p)| p.name).unwrap();
        // cows 1/5 = 20% vs chickens 0/4: A to chickens, then B cows (1/5 < 1/4), then C chickens (2/5 = 40%, 1/4 = 25% -> chickens)
        assert_eq!((pen("A"), pen("B"), pen("C")), ("chickens", "cows", "chickens"));
        // a fighter keeps its last pen while it has room
        let prev = |n: &str| (n == "A").then_some("cows");
        let d = assign_shift(&["A"], &PENS, &base, &prev, &low);
        assert_eq!(d[0].1.name, "cows");
        // 9 recruit slots: the 9th shift fighter (plus the Steel S4 in cows) overflows to an open non-recruit pen
        let names: Vec<String> = (0..9).map(|i| format!("F{i}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let d = assign_shift(&refs, &PENS, &base, &none, &low);
        let count = |p: &str| d.iter().filter(|(_, x)| x.name == p).count();
        assert_eq!((count("cows"), count("chickens")), (4, 4), "cows 4 + the Steel = 5, chickens 4");
        assert_eq!(count("goblins") + count("warriors"), 1, "the 9th spills over");
        // a fighter past the recruit ceiling takes the goblins or warriors
        let strong = |_: &str| 25u8;
        let d = assign_shift(&["A"], &PENS, &base, &none, &strong);
        assert!(["goblins", "warriors"].contains(&d[0].1.name));
    }

    /// backlog 31: strong shift fighters deal by fighters per spawn (goblins 11 spawns, warriors 9), not per cap: the measured 9 on 11 vs 3 on 9
    #[test]
    fn shift_fighters_spread_by_spawns() {
        let mut base: HashMap<String, &'static Pen> = HashMap::new();
        for n in ["S1", "S2", "S3"] { base.insert(n.into(), &GOBLINS); }
        base.insert("S4".into(), &WARRIORS);
        let names: Vec<String> = (0..5).map(|i| format!("F{i}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let strong = |_: &str| 25u8;
        let d = assign_shift(&refs, &PENS, &base, &|_| None, &strong);
        let count = |p: &str| d.iter().filter(|(_, x)| x.name == p).count();
        assert_eq!((count("goblins") + 3, count("warriors") + 1), (5, 4), "9 fighters: 5 on 11 goblin spawns, 4 on 9 warriors (cap-percent dealing gave 6 and 3)");
    }

    /// backlog 8: a guild Digger starts its shift at work underground (coal in the pack); on the surface only with no catch
    #[test]
    fn digger_shift_starts_at_the_guild_or_on_the_surface_empty() {
        let _ = crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json"));
        let coal = crate::fleet::sites().sites.iter().find(|x| x.center[1] >= 6400 && x.ore.is_some()).expect("the guild coal site");
        let mut w = shift_world((coal.locs[0][1], coal.locs[0][2]));
        w.inv.slots.push(Some((coal.ore.unwrap(), 1)));
        assert!(start_place(&w), "underground at the guild, load in the pack");
        let mut w = shift_world((3012, 3355));
        assert!(start_place(&w), "surface, empty");
        w.inv.slots.push(Some((crate::fleet::sites().trades[0].ore, 1)));
        assert!(!start_place(&w), "surface with ore: hand it in first");
    }

    fn shift_world(pos: (i32, i32)) -> World {
        let mut w = World::default();
        w.me.pos = Some((pos.0, pos.1, 0));
        for s in [0u8, 1, 2] { w.stats.insert(s, (0, 1)); }
        w.stats.insert(3, (1154, 10));
        w
    }

    /// on shift: fed in its pen it holds (shift_tick fights); with raw fish it drops them first; after the shift the worn
    /// kit comes off before the bank
    /// Edda Miller (2026-11-26): a guild Fisher that banked and still held no food walked to the cow pen and died; no pen Travel without food
    #[test]
    fn guild_fisher_without_food_never_travels_to_the_pen() {
        let me = "Edda Fisher-test";
        crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        let rt = Routes::default();
        let pantry = crate::fleet::sites().site("fish_guild");
        assert!(pantry.is_some_and(|p| crate::pantry::is_pantry(p)));
        test_on_shift(me, true);
        ASSIGN.lock().insert(me.into(), &COWS);
        let mut w = shift_world((2586, 3419));
        w.bank_seen = true;
        w.bank.slots = vec![Some((379, 12))]; // the bank looks stocked, the withdrawal brought nothing
        w.inv.slots = vec![Some((crate::fleet::NET, 1))];
        {
            let mut on = ON.lock(); let o = on.get_mut(me).unwrap();
            o.banked = true; o.desk_at = Some(Instant::now() - DESK_TRY - Duration::from_secs(1));
        }
        let plan = fight_plan(me, &w, &rt, pantry);
        assert!(!plan.iter().any(|a| matches!(a, Action::Travel(_) | Action::WalkNear(..))), "no walk to the pen unfed: {plan:?}");
        assert!(!on_shift(me), "postponed");
        test_on_shift(me, false);
    }

    #[test]
    fn shift_supply_unnotes_cooked_notes() {
        let mut w = shift_world(CHICKENS.camp);
        w.inv.slots = vec![Some((crate::fleet::NET, 1)), Some((380, 5))];
        let ops = supply_ops(&w, 0);
        assert!(ops.iter().any(|o| matches!(o, BankOp::DepositAll(380))), "{ops:?}");
        assert!(ops.iter().any(|o| matches!(o, BankOp::WithdrawN { obj: 379, n: 5 })), "{ops:?}");
        // a Digger shift (nothing noted, nothing banked): no food ops beyond the usual two
        w.inv.slots = vec![Some((crate::fleet::NET, 1))];
        assert!(!supply_ops(&w, 0).iter().any(|o| matches!(o, BankOp::DepositAll(_))));
        // fight_plan: banked already, notes in the pack: back to the bank, not the pen
        let me = "Pilot Fisher-notes";
        crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        test_on_shift(me, true);
        ASSIGN.lock().insert(me.into(), &CHICKENS);
        ON.lock().get_mut(me).unwrap().banked = true;
        w.inv.slots = vec![Some((crate::fleet::NET, 1)), Some((380, 5))];
        let _ = fight_plan(me, &w, &Routes::default(), None);
    }

    /// shift kits (2026-11-28): the queue's rank is the open-or-next window start; the kit comes out with the food in one bank visit,
    /// a delivered piece is worn in the pen, and a guardian on us is never fought
    #[test]
    fn shift_kit_windows_bank_visit_pen_and_guardian() {
        let day0 = 1_795_564_800u64;
        assert_eq!(next_window(3600, day0 + 3600 + 50), day0 + 3600, "open: its own start (in the past)");
        assert_eq!(next_window(3600, day0 + 600), day0 + 3600, "later today");
        assert_eq!(next_window(3600, day0 + 3600 + SHIFT_SECS), day0 + DAY + 3600, "just closed: tomorrow's");
        assert_eq!(next_window(DAY - 600, day0 + 100), day0 - 600, "a window that wrapped past midnight is open");
        // the kit queue's rank: on shift (most time left first), then in a window not on shift yet, then the soonest next window;
        // under KIT_LEAD left counts as tomorrow's window
        let t = crate::supply::KIT_TIER;
        let (a, b) = (3600u64, 7200u64);
        let now = day0 + 9000; // a: 90 min into its window (30 left), b: 30 min in (90 left)
        assert!(kit_rank(b, now, true) < kit_rank(a + 1, now, true), "on shift: the one with more time left first");
        assert!(kit_rank(a + 1, now, true) < kit_rank(b, now, false), "on shift before in-window-not-on-shift");
        assert_eq!(kit_rank(a - 100, now, true) / t, 2, "28 min left is under KIT_LEAD: tomorrow's window");
        assert!(kit_rank(b, now, false) < kit_rank(10_000, now, false), "an open window before one an hour off");
        assert_eq!(kit_rank(10_000, now, false), 2 * t + 1000);
        let mut q: Vec<(String, u64)> = [("Late", a - 100), ("Fresh", b), ("Soon", 10_000), ("Waiting", b + 60)].iter().map(|(n, o)| (n.to_string(), kit_rank(*o, now, *n != "Waiting"))).collect();
        q.push(("Tomorrow".into(), kit_rank(60, now, false)));
        assert_eq!(crate::supply::kit_admit(&q, 3), vec!["Fresh", "Waiting", "Soon"]);
        let me = "Kit Fisher-test";
        crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        let rt = Routes::default();
        test_on_shift(me, true);
        ASSIGN.lock().insert(me.into(), &CHICKENS);
        // at the shift's bank (Draynor), food and the banked kit in the one visit
        let mut w = shift_world((3092, 3245));
        for s in [0u8, 1, 2] { w.stats.insert(s, (crate::world::xp_for_level(16), 16)); }
        w.inv.slots = vec![Some((crate::fleet::NET, 1))];
        w.worn.slots = vec![None; 14];
        w.bank_seen = true;
        w.bank.slots = vec![Some((ANCHOVIES, 20)), Some((1119, 1)), Some((1069, 1)), Some((1325, 1))];
        let plan = fight_plan(me, &w, &rt, None);
        match plan.as_slice() {
            [Action::BankOps { ops, .. }] => {
                assert!(ops.iter().any(|o| matches!(o, BankOp::WithdrawN { obj: ANCHOVIES, .. })), "{ops:?}");
                for k in [1119u16, 1069, 1325] { assert!(ops.iter().any(|o| matches!(o, BankOp::WithdrawOne(x) if *x == k)), "kit {k}: {ops:?}"); }
            }
            other => panic!("expected one bank visit, got {other:?}"),
        }
        assert_eq!(ON.lock().get(me).map(|o| (o.banked, o.kit)), Some((true, 3)));
        // in the pen with a delivered kit and food: everything worn first, then the fight tick owns it
        let mut w = shift_world(CHICKENS.camp);
        for s in [0u8, 1, 2] { w.stats.insert(s, (crate::world::xp_for_level(16), 16)); }
        w.worn.slots = vec![None; 14];
        w.inv.slots = vec![Some((crate::fleet::NET, 1)), Some((ANCHOVIES, 3)), Some((1119, 1)), Some((1325, 1))];
        let plan = fight_plan(me, &w, &rt, None);
        assert!(plan.len() == 2 && plan.iter().all(|a| matches!(a, Action::Wield { .. })), "{plan:?}");
        w.inv.slots = vec![Some((crate::fleet::NET, 1)), Some((ANCHOVIES, 3))];
        w.worn.slots[4] = Some((1119, 1)); w.worn.slots[3] = Some((1325, 1));
        assert!(fight_plan(me, &w, &rt, None).is_empty());
        // a guardian (the prayer zombie, 419) facing us: no fight, logged once
        w.pid = Some(7);
        assert!(guardian_on_me(&w).is_none());
        w.npcs.list = vec![rs_proto::npc::Npc { nid: 40, ntype: 419, x: CHICKENS.camp.0 + 1, z: CHICKENS.camp.1, anim: 0, anim_n: 0, face: 7 + 32768 }];
        assert_eq!(guardian_on_me(&w), Some((419, 40)));
        let sh = Arc::new(Mutex::new(Shared::default()));
        shift_guardian(me, &w, &sh);
        w.npcs.hits = vec![(40, 2)];
        shift_guardian(me, &w, &sh);
        shift_guardian(me, &w, &sh);
        let ev: Vec<String> = sh.lock().events.iter().filter(|e| e.contains("SHIFT guardian")).cloned().collect();
        assert_eq!(ev.len(), 2, "once on sight, once for the auto-retaliate hit: {ev:?}");
        // a cow facing us is no guardian
        w.npcs.list[0].ntype = 81;
        assert!(guardian_on_me(&w).is_none());
        test_on_shift(me, false);
        ASSIGN.lock().remove(me);
    }

    #[test]
    fn shift_plan_steps() {
        let me = "Pilot Fisher-test";
        crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        test_on_shift(me, true);
        ASSIGN.lock().insert(me.into(), &CHICKENS);
        let rt = Routes::default();
        let mut w = shift_world(CHICKENS.camp);
        w.inv.slots = vec![Some((crate::fleet::NET, 1)), Some((ANCHOVIES, 1)), Some((ANCHOVIES, 1))];
        assert!(fight_plan(me, &w, &rt, None).is_empty(), "in the pen with food: the fight tick owns it");
        // hurt with no food: the supply round (bank, desk) starts again
        w.inv.slots = vec![Some((crate::fleet::NET, 1))];
        w.stats.insert(3, (1154, 4));
        ON.lock().get_mut(me).unwrap().banked = true;
        let _ = fight_plan(me, &w, &rt, None);
        assert!(!ON.lock().get(me).unwrap().banked, "out of food and hurt: the supply round starts again");
        // once per 20 min: a second empty-handed return doesn't start another round
        ON.lock().get_mut(me).unwrap().banked = true;
        assert!(fight_plan(me, &w, &rt, None).is_empty() && ON.lock().get(me).unwrap().banked, "no refill loop");
        // raw fish in the pack (a reload mid-shift away from the pen): dropped, everything else kept
        let mut w = shift_world((2991, 3168));
        w.inv.slots = vec![Some((crate::fleet::NET, 1)), Some((RAW_SHRIMPS, 1)), Some((ANCHOVIES, 1))];
        match fight_plan(me, &w, &rt, None).first() {
            Some(Action::Drop { keep }) => { assert!(keep.contains(&crate::fleet::NET) && keep.contains(&ANCHOVIES) && !keep.contains(&RAW_SHRIMPS)); }
            other => panic!("expected a drop, got {other:?}"),
        }
        test_on_shift(me, false);
        ASSIGN.lock().remove(me);
        // after the shift (a pilot, kit worn): unwield it, then the bank
        PILOTS.lock().push((Job::Fisher, vec![me.into()]));
        let mut w = shift_world((3200, 3250));
        let sword = crate::duel::BRONZE_SWORD;
        w.worn.slots = vec![None; 14]; w.worn.slots[3] = Some((sword, 1));
        w.inv.slots = vec![Some((crate::fleet::NET, 1))];
        assert!(shift_leftovers(&w));
        assert!(matches!(shift_plan(me, &w, &rt, None).as_deref(), Some([Action::Unwield { obj, .. }]) if *obj == sword));
        // nothing left over: back to fishing (no shift plan)
        w.worn.slots[3] = None;
        w.inv.slots = vec![Some((crate::fleet::NET, 1)), Some((crate::courier::SHRIMPS, 1)), Some((crate::courier::SHRIMPS, 1))];
        assert!(!shift_leftovers(&w));
        assert!(shift_plan(me, &w, &rt, None).is_none());
        PILOTS.lock().retain(|(_, l)| !l.iter().any(|n| n == me));
    }

    /// the control: a number is the Fishers' count, an object names each job; a Digger pilot list has its own schedule
    /// (87 Diggers: 7-8 on shift at once, each one 2 h window a day), and a name finds its window in its own job's list
    #[test]
    fn digger_pilots_have_their_own_schedule() {
        let j = |s: &str| parse_shifts(&serde_json::from_str(s).unwrap());
        assert_eq!(j("40"), vec![(Job::Fisher, 40)]);
        assert_eq!(j(r#"{"Fisher": 40, "Digger": 87, "Thief": 3}"#), vec![(Job::Fisher, 40), (Job::Digger, 87)], "the RC group and other jobs: never");
        assert_eq!(j(r#"{"Digger": 0}"#), vec![]);
        assert_eq!(j("null"), vec![]);
        assert!(shift_job(Job::Digger) && shift_job(Job::Fisher) && !shift_job(Job::Miner) && !shift_job(Job::BankFerry) && !shift_job(Job::Crafter));
        let day0 = 1_795_564_800u64;
        PILOTS.lock().extend([(Job::Fisher, vec!["F0-t".into()]), (Job::Digger, vec!["D0-t".into(), "D1-t".into()])]);
        let off = offset_of("D1-t");
        assert_eq!(pilot_window("D1-t", day0 + off + 60), Some(day0 + off));
        assert_eq!(pilot_window("Nobody", day0 + off + 60), None, "not a pilot: no window");
        assert_eq!(pilot_job("D1-t").map(|(j, l)| (j, l.len())), Some((Job::Digger, 2)));
        assert!(is_pilot("D0-t") && !is_pilot("Nobody"));
        PILOTS.lock().retain(|(_, l)| !l.iter().any(|n| n.ends_with("-t")));
    }

    /// a Digger's shift: it starts only with no ore and no ore notes in the pack (right after a hand-in); its bank visits keep
    /// its pickaxes (the rune pickaxe it carries and can't wield yet) and bank the rest; after the shift it keeps them too
    #[test]
    fn digger_shift_keeps_its_pickaxes() {
        let _g = SERIAL.lock();
        let me = "Dig Pilot-test";
        crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        let rt = Routes::default();
        let rune = 1275u16;
        let mut w = shift_world((3011, 3356)); // Falador east bank
        w.inv.slots = vec![Some((rune, 1)), Some((crate::fleet::COAL, 1))];
        assert_eq!(catch_held(&w), 1, "a coal in the pack: no start");
        w.inv.slots = vec![Some((rune, 1)), Some((crate::fleet::CERT_COAL, 40))];
        assert_eq!(catch_held(&w), 40, "coal notes on the way to the Quartermaster: no start");
        w.inv.slots = vec![Some((rune, 1)), Some((crate::ids::COINS, 30))];
        assert_eq!(catch_held(&w), 0);
        // on shift at the bank, not banked yet: the junk goes in, the pickaxe and coins stay, the shift's food comes out
        test_on_shift(me, true);
        ASSIGN.lock().insert(me.into(), &CHICKENS);
        w.inv.slots = vec![Some((rune, 1)), Some((crate::ids::COINS, 30)), Some((1625, 1))]; // an uncut gem: junk
        w.bank_seen = true;
        w.bank.slots = vec![Some((ANCHOVIES, 20))];
        match fight_plan(me, &w, &rt, None).first() {
            Some(Action::BankOps { ops, .. }) => {
                assert!(ops.iter().any(|o| matches!(o, BankOp::DepositAll(1625))), "{ops:?}");
                assert!(!ops.iter().any(|o| matches!(o, BankOp::DepositAll(x) if *x == rune || *x == crate::ids::COINS)), "{ops:?}");
                assert!(ops.iter().any(|o| matches!(o, BankOp::WithdrawN { obj: ANCHOVIES, .. })), "{ops:?}");
            }
            other => panic!("expected the bank visit, got {other:?}"),
        }
        test_on_shift(me, false);
        ASSIGN.lock().remove(me);
        // after the shift, with leftover food: banked, the pickaxe kept
        PILOTS.lock().push((Job::Digger, vec![me.into()]));
        RETURNS.lock().remove(me);
        w.inv.slots = vec![Some((rune, 1)), Some((ANCHOVIES, 1)), Some((ANCHOVIES, 1)), Some((ANCHOVIES, 1))];
        assert!(shift_leftovers(&w));
        match shift_plan(me, &w, &rt, None).as_deref() {
            Some([Action::BankOps { ops, .. }]) => {
                assert!(ops.iter().any(|o| matches!(o, BankOp::DepositAll(ANCHOVIES))));
                assert!(!ops.iter().any(|o| matches!(o, BankOp::DepositAll(x) if *x == rune)), "{ops:?}");
            }
            other => panic!("expected the return bank visit, got {other:?}"),
        }
        PILOTS.lock().retain(|(_, l)| !l.iter().any(|n| n == me));
        RETURNS.lock().remove(me);
    }

    /// a shift fighter takes no loot (no hides for the Steels' hide desk, no feathers to bank)
    #[test]
    fn shift_fighter_takes_no_loot() {
        let me = "Loot Fisher-test";
        test_on_shift(me, true);
        ASSIGN.lock().insert(me.into(), &COWS);
        let mut w = shift_world(COWS.camp);
        w.objs.insert((COWS.camp.0 + 1, COWS.camp.1), vec![(COW_HIDE, 1)]);
        let mut c = DuelCtl::default();
        let mut o = out();
        assert!(tick(me, &w, &mut o, &mut c, 10, 10));
        assert!(c.g_loot_tile.is_none(), "no hide pickup");
        test_on_shift(me, false);
        ASSIGN.lock().remove(me);
    }

    /// two deaths in one shift end it, and the same window doesn't start it again; the next window does
    #[test]
    fn two_deaths_end_the_shift_for_the_window() {
        let me = "Zed Deathtest";
        test_on_shift(me, true);
        shift_died(me);
        assert_eq!(ON.lock()[me].deaths, 1);
        assert_eq!(shift_decide(Some(0), Some(0), 1, None), Decide::Keep, "one death: the supply round again, the shift goes on");
        shift_died(me);
        let d = ON.lock()[me].deaths;
        assert_eq!(d, SHIFT_DEATHS);
        assert_eq!(shift_decide(Some(0), Some(0), d, None), Decide::Quit);
        // ended in window 0: not restarted inside it (the bot fishes), but the next day's window starts fresh
        assert_eq!(shift_decide(Some(0), None, 0, Some(0)), Decide::Off);
        assert_eq!(shift_decide(Some(DAY), None, 0, Some(0)), Decide::MayStart);
        assert_eq!(shift_decide(None, Some(0), 0, None), Decide::Off, "the window closed: the shift ends");
        test_on_shift(me, false);
        shift_died(me); // off shift: nothing to count
        assert!(!on_shift(me));
    }

    /// a guild pilot holding lobsters doesn't start a shift, and its pot, harpoon and catch are never banked as junk
    #[test]
    fn guild_catch_and_tools_are_kept_through_a_shift() {
        let mut w = World::default();
        w.inv.slots = vec![Some((377, 1)), Some((crate::fleet::LOBSTER_POT, 1))];
        assert_eq!(raw_held(&w), 1);
        for o in [377, 359, 371, crate::fleet::LOBSTER_POT, crate::fleet::HARPOON, crate::fleet::NET] { assert!(shift_keeps(o), "{o}"); }
        assert!(!shift_keeps(COW_HIDE));
    }
}


/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, STATS);
    crate::held!(v, ASSIGN);
    crate::held!(v, CLAIMS);
    crate::held!(v, ON);
    crate::held!(v, CTL);
    crate::held!(v, PILOTS);
    crate::held!(v, QUIT);
}
