//! The RC army: one Crafter (stands in the Air Altar, crafts every load it is traded) and N Runners (do Rune
//! Mysteries once, then loop: Sedridor teleport → mine essence → walk to the ruins → enter → trade the Crafter →
//! portal out → walk back). No cheats. Roles plan from the bot's *current* region + inventory, so a bot that dies,
//! gets kicked or restarts just re-derives what to do next.
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use parking_lot::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::exec::{Action, BankOp, Cond, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::routes::{Route, Step};
use crate::site::{self, site};
use crate::world::{Region, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job { Crafter, /** a new RC account: does Rune Mysteries, then rcarmy makes it a Miner or BankFerry */ Runner,
    /** bank pipeline: mines via Aubury, banks at Varrock east; carries notes to the bank desk at Falador east */ Miner,
    /** bank pipeline: talisman holder looping Falador east bank ↔ ruins; takes miners' notes when its bank is empty */ BankFerry,
    /** bank pipeline: note courier. Collects miners' notes at Varrock east, carries them to Falador east when the
     *  Falador courier runs low; the Falador courier hands them to BankFerries in chunks */ Courier,
    /** combat family ("<Given> Steel", docs/COMBAT.md): melee training by dueling each other in the Duel Arena */ Duelist,
    // ---- the curriculum fleet (docs/CURRICULUM.md, swarm::fleet): "<Given> <Trade>" accounts, planned by fleet.rs
    /** stands at the Falador west bank holding clay/copper/iron notes; hands out Doric's Quest kits */ Quartermaster,
    /** interim jobs over many small sites (bots/data/fleet-sites.json); Digger = drop-mining, never the RC Miner */
    Woodcutter, Digger, Fisher,
    /** pickpockets men/women next to the Lumbridge respawn; a death is the heal (fleet.rs, user 2026-11-17) */ Thief,
    /** the fish desk at a range: takes fishers' raw fish by trade, cooks, drops (fleet.rs, user 2026-11-17) */ Cook,
    /** bronze smithing to 15: picks up the Diggers' dropped copper/tin, smelts at Lumbridge, smiths at Varrock west (fleet.rs) */ Smith,
    /** the treasury at the Lumbridge thieving spot: thieves hand in coins, workers collect what a purchase needs (fleet.rs, swarm::desk) */ Treasurer,
    /** farm mode (farm.rs): holds the hide desk in the Lumbridge cow field, walks full loads to the Draynor bank */ HideRunner,
    /** one account (mule.rs, user 2026-11-17): stands at the BankFerries' bank and takes their runes and coins */ Mule,
    /** the generic courier (courier.rs, docs/COURIER.md): farms law runes by default, delivers items in bulk */ Carrier,
    /** supplies (supply.rs, docs/COMBAT.md): buys what the demand book wants at shops and hands it out at its desk */ Buyer,
    /** the knife collector (fleet.rs, user 2026-11-20): stands on the Varrock knife spawn, takes each knife, hands them to woodcutters at its desk */ Cutler,
    /** the second runecrafter (crafter2.rs, user 2026-11-26): crafts what its own ferry line (Feeder) trades it */ Crafter2,
    /** crafter 2's ferry (crafter2.rs): a new account's air talisman, its own bank → the crafter-2 desk in the altar; never Runelord's */ Feeder,
    /** the Architect's delivery desk (architect.rs, Season 1): stands at the Edgeville bank, takes any trade, banks it, tallies it; belongs to no faction */ Architect,
    /** an altar crafter (altar.rs, the N-altar rune line): crafts its control "altars" site solo from its own bank */ Altar }

impl Job {
    /// planned by swarm::fleet instead of the RC planner and role loops
    /// leaves any npc that attacks it (events::EventCtl::flee_attackers): the gather and non-combat jobs. Not the
    /// fighters (Duelist, Buyer), the Crafter (its altar exit is its own), a new Runner, or the desks
    pub fn flees_attackers(self) -> bool {
        matches!(self, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Smith | Job::Cook | Job::Thief | Job::Miner | Job::BankFerry
            | Job::Courier | Job::Carrier | Job::Mule | Job::HideRunner | Job::Cutler | Job::Crafter2 | Job::Feeder
            | Job::Runner | Job::Altar)
    }
    pub fn is_fleet(self) -> bool { matches!(self, Job::Quartermaster | Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief | Job::Cook | Job::Smith | Job::Treasurer | Job::Carrier | Job::Cutler) }
}

// ---- bank pipeline (docs/DECISIONS.md): miners never walk to the ruins, ferries never mine
pub const VAR_BANK: (i32, i32) = (3253, 3420);
pub const VAR_BOOTH: (u16, i32, i32) = (LOC_BANK_BOOTH, 3253, 3419);
pub const FAL_BANK: (i32, i32) = (3013, 3356);
const AUBURY_AREA: (i32, i32) = (3253, 3405);
/// a miner carries its stock to Falador once its bank holds this much: 10 crafts' worth normally, 3 while a ferry
/// is starving (holding the desk with an empty bank). Set by the crafter's session each think.
pub const MINER_DELIVER: u32 = 270;
pub const MINER_DELIVER_STARVING: u32 = 81;
/// note couriers (Varrock east → Falador east): how many; the Falador courier's stock at which the Varrock one sets off
/// (≈ the walk, ~3 min, at the crafter's ~220/min, plus margin); the least worth a trip; the chunk dealt to each BankFerry
pub const COURIERS: usize = 2;
pub const COURIER_LOW: u32 = 1500; // ~4.5 min at 337/min: covers the ~3 min walk
pub const COURIER_MIN_LOAD: u32 = 270;
pub const COURIER_CHUNK: u32 = 270;
/// for the miners' planner: 0 = no couriers (carry notes to Falador), 1 = couriers but none collecting (just bank),
/// 2 = a courier collects at Varrock east (hand it the notes there)
pub static COURIER_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// courier goals for the planner: 0 = collect at Varrock, 1 = carry to Falador, 2 = Falador courier
/// courier_tick: roles not settled yet; courier_plan stands still
const UNDECIDED: u8 = 255;
pub static COURIER_GOAL: std::sync::LazyLock<Mutex<HashMap<String, u8>>> = std::sync::LazyLock::new(Default::default);
pub static DELIVER_MIN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(MINER_DELIVER_STARVING);
/// the crafter's desk serves ~650 trades/h; a ferry does ~45 trips/h
pub const MAX_BANK_FERRIES: usize = 50; // 8-tick crafter cycle takes ~337 ess/min; one ferry round trip ≈ 2.2 min → ~27 ferries (2026-11-15)
/// the only load anyone hands the crafter: a full inventory (28 minus the talisman)
pub const FULL_LOAD: u32 = 27;
/// ms after the crafter's xp frame (craft tick C) from which an op reaches it un-delayed (frame C+4 → read at C+5)
pub const DELAY_OVER_MS: u64 = 2100;
/// seq human_runecraft (runecraft.rs2 plays it in the craft's tick, with the xp)
pub const ANIM_RUNECRAFT: u16 = 791;
/// A giver at the crafter's desk: may its trade request go out on this frame? The craft's p_delay(3) frees him in the
/// player loop of tick C+4 (C = the craft) and ops read while he is delayed are dropped, so send on frame C+4 (read at
/// C+5). C comes from his bind anim in our own frame stream. The wall-clock rule (2.1 s after his think saw the xp) inherited
/// his think's jitter: an xp think 300-650 ms late sent g.req a tick late (open 6t, 2026-11-25). It stays the fallback
/// when we didn't see the anim (out of view, a desynced player list). `true` = sent on the anim clock.
pub fn giver_delay_over(w: &World, crafter_pid: u16, last_craft: Option<Instant>) -> (bool, bool) {
    match w.player_anim.get(&crafter_pid).filter(|(a, f)| *a == ANIM_RUNECRAFT && w.frames >= *f && w.frames - *f <= 8) {
        Some((_, f)) => (w.frames >= f + 4, true),
        None => (last_craft.is_none_or(|t| t.elapsed() >= Duration::from_millis(DELAY_OVER_MS)), false),
    }
}
/// everything in a trade offer, as one number that changes with any change to it
fn offer_sig(inv: &rs_proto::inv::Inv) -> u64 { inv.slots.iter().flatten().map(|(o, n)| *o as u64 * 1_000_003 + *n as u64).sum() }
/// a full load: 27 essence, or every slot taken (a spare talisman leaves room for 26)
pub fn full_load(w: &World) -> bool { let e = w.inv.count(ESSENCE); e >= FULL_LOAD || (e > 0 && w.free_slots() == 0) }
/// mule: once the crafter holds this many runes, its next bank-ferry trade hands the whole stack over (the ferry banks
/// it at Falador east). The crafter itself only leaves to bank in an emergency (poisoned / attacked with runes).
pub const MULE_AT: u32 = 100_000;


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Desk { Crafter, /** Falador east bank: a BankFerry with an empty bank takes miners' notes */ Bank,
    /** outside the ruins: the crafter, thrown out without its talisman, takes one from a ferry */ Rescue,
    /** outside the ruins: the rescue donor gets its talisman back from a ferry the crafter passed it to */ Return,
    /** Varrock east bank: the collecting courier takes miners' notes */ Varrock,
    /** Falador east bank: the arriving courier hands its notes to the Falador courier */ Courier,
    /** the mule (mule.rs): BankFerries at the site bank hand it their runes and coins */ Mule }

/// what a desk's partners hand over
pub fn desk_item(d: Desk) -> u16 { match d { Desk::Bank | Desk::Varrock | Desk::Courier => ESSENCE_NOTE, Desk::Rescue | Desk::Return => site().talisman, Desk::Mule => site().rune, _ => ESSENCE } }

/// Rune Mysteries progress (the varp isn't transmitted to clients, so we persist it in the roster).
pub mod stage {
    pub const TUTORIAL: u8 = 0;
    pub const DUKE: u8 = 1;      // talk to the Duke → air talisman
    pub const SEDRIDOR1: u8 = 2; // give talisman → research package
    pub const AUBURY: u8 = 3;    // package → research notes
    pub const SEDRIDOR2: u8 = 4; // notes → talisman back, quest complete
    pub const DONE: u8 = 5;
    pub fn name(s: u8) -> &'static str {
        ["tutorial", "duke", "sedridor", "aubury", "sedridor-2", "quest done"].get(s as usize).copied().unwrap_or("?")
    }
}

/// Parse a saved roster one entry at a time. A whole-file parse used to fall back to an empty roster on any bad entry,
/// so deleting a `Job` variant (dead-code kills, 2026-11-21) would have wiped the army on its next start. An entry whose
/// job no longer exists is re-mapped (fleet jobs → Woodcutter, which the fleet re-sites; RC jobs → Runner) and named in
/// the returned notes; anything else unparseable is skipped and named.
pub fn parse_roster(text: &str) -> (Vec<Member>, Vec<String>) {
    let Ok(rows) = serde_json::from_str::<Vec<serde_json::Value>>(text) else { return (vec![], vec!["roster: not a JSON list".into()]) };
    let (mut out, mut notes) = (vec![], vec![]);
    for mut r in rows {
        // crafter 2's Feeders are written as Miners at site "feeder" (save_roster): back to Feeder before any session plans
        if let Ok(mut m) = serde_json::from_value::<Member>(r.clone()) { if m.job == Job::Miner && m.site.as_deref() == Some(crate::crafter2::FEEDER_SITE) { m.job = Job::Feeder; } out.push(m); continue; }
        let name = r["name"].as_str().unwrap_or("?").to_string();
        let job = r["job"].as_str().unwrap_or("").to_string();
        let to = match job.as_str() { "Quester" | "Gatherer" | "Hauler" => Some("Woodcutter"), "Ferry" => Some("Runner"), _ => None };
        if let Some(to) = to {
            r["job"] = serde_json::Value::String(to.into());
            if to == "Woodcutter" { r["site"] = serde_json::Value::Null; }
            if let Ok(m) = serde_json::from_value::<Member>(r) { notes.push(format!("roster: {name}: job {job} no longer exists → {to}")); out.push(m); continue; }
        }
        notes.push(format!("roster: {name}: unreadable entry skipped (job {job:?})"));
    }
    (out, notes)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member { pub name: String, pub job: Job, pub stage: u8,
    /// recycled (stranded / broke): logged out for good, replaced by a fresh account
    #[serde(default)] pub retired: bool,
    /// fleet: interim work site (fleet-sites.json)
    #[serde(default)] pub site: Option<String>,
    /// a Smith's fixed role at Smithing 15+ (user 2026-11-22: "a smith should either be a furnace or anvil variant, never both"):
    /// Some(true) the Varrock west anvils, Some(false) the Falador furnace. Assigned once (fleet.rs `assign_smith_roles`).
    #[serde(default)] pub anvil: Option<bool> }

#[derive(Debug, Clone, Default, Serialize)]
pub struct Live {
    /// toll items held, bank + pack, as of the last open bank (toll::bank_view); Bot status `bank`. Not in the status JSON
    #[serde(skip)]
    pub bank: Option<std::collections::BTreeMap<String, u32>>,
    pub online: bool,
    pub state: String,
    pub region: String,
    pub pos: Option<(i32, i32, u8)>,
    pub pid: Option<u16>,
    pub trips: u64,
    pub ess_delivered: u64,
    pub fails: u64,
    pub last_error: String,
    pub mining_lvl: u8,
    pub run_energy: u8,
    pub ess_held: u32,
    pub inv: Vec<(u16, u32)>,
    /// equipment (weapon, shield, …)
    pub worn: Vec<(u16, u32)>,
    /// the quest list (quest::status), filled for drafted Steels only
    pub quests: Vec<(&'static str, String)>,
    // ---- the unified status record (the `roster` list in rcarmy.json; triage, watchdog and spectate read it)
    /// epoch s when `state` last changed: how long the bot has been on its current step
    pub since: u64,
    /// what the job is about right now beyond the exec step: the quest being done, else empty (the site is on Member)
    pub task: String,
    /// hitpoints (current, base)
    pub hp: (u8, u8),
    /// poison damage still due (World::poison_left; 0 = not poisoned): in the metrics snap rows beside hp
    pub poison: u32,
    pub main_if: Option<u16>,
    /// the last few game messages (newest last)
    pub last_msgs: Vec<String>,
    /// epoch s of the last progress: any xp gained or any inventory change (a bot that keeps busy but gets nowhere,
    /// walking in circles or re-planning one step, never logs a FAIL: this is how triage sees it)
    pub progress: u64,
    pub xp_sum: u64,
    /// all-skill and combat-skill xp (World::xp_total / xp_combat): the snap rows' `xp_total`, `xp_combat`
    pub xp_total: u64,
    pub xp_combat: u64,
    pub inv_sig: u64,
}

#[derive(Default, Serialize)]
pub struct MainStats {
    pub name: String,
    pub xp: u32,
    pub level: u8,
    pub runes: u32,
    pub crafts: u64,
    pub ess_crafted: u64,
    pub start_xp: Option<u32>,
    pub start_epoch: Option<u64>,
    /// runes handed to mules (banked by ferries at Falador east), persisted in .tui/rcarmy-muled.txt
    pub muled: u64,
    #[serde(skip)]
    pub held_prev: u32,
    #[serde(skip)]
    pub last_craft: Option<Instant>,
    /// when the last load landed in the crafter's inventory (craft latency = this → the craft's xp)
    #[serde(skip)]
    pub ess_landed: Option<Instant>,
    #[serde(skip)]
    pub craft_lat_ms: VecDeque<u32>,
    #[serde(skip)]
    pub samples: VecDeque<(u64, u32)>, // (epoch s, xp) every ~5 s
    /// crafter's own tick clock (World.frames) at: the last load landing, its craft's xp, the next window opening
    #[serde(skip)]
    pub f_land: Option<u64>,
    #[serde(skip)]
    pub f_xp: Option<u64>,
    #[serde(skip)]
    pub f_open: Option<u64>,
    /// blind craft in flight (desk_tick): (frame we sent confirm + altar click on, the partner, our xp then). The frame
    /// loop (rcarmy.rs) lands the trade on the next frame's xp: the essence never shows, it is crafted in the tick it lands
    #[serde(skip)]
    pub blind: Option<(u64, String, u32)>,
    /// blind crafts that landed and crafted in one tick / that did not (the trade died or the click was dropped)
    pub blind_ok: u64,
    pub blind_fail: u64,
    /// after a failed blind craft: the safe 8-tick path for this many more cycles (blind_skip_cycles); the streak counts failures
    /// within BLIND_STREAK_WINDOW of the previous one
    #[serde(skip)]
    pub blind_skip: u32,
    #[serde(skip)]
    pub blind_streak: u32,
    #[serde(skip)]
    pub blind_fail_at: Option<Instant>,
    #[serde(skip)]
    pub blind_dbg: Option<Instant>,
    /// frame of the crafter's last strange-plant pick (his op closes an open trade window), and blind crafts it killed
    #[serde(skip)]
    pub plant_pick_f: Option<u64>,
    /// frame of the last random-event action (strange box open/answer, event plan, loot) and whether an event is pending (a box held, a call unanswered)
    pub event_op_f: Option<u64>,
    pub event_pending: bool,
    pub blind_event: u64,
    pub blind_plant: u64,
    /// per-trade ratings, newest last: (partner, essence, craft ticks, ticks to open, ticks to close, cycle ticks)
    #[serde(skip)]
    pub rates: VecDeque<(String, u32, u32, u32, u32, u32)>,
    /// tick-perfect streak (user 2026-11-18: "the longest tick perfect streak, keep that as a metric"): consecutive
    /// trades at exactly IDEAL_CYCLE; any slower or unmeasured cycle ends it. The best is persisted in
    /// .tui/rcarmy-best-streak.json (survives reloads and restarts).
    pub streak: u32,
    pub best_streak: u32,
    /// when the best streak ended (epoch s; 0 = still running or never)
    pub best_at: u64,
}

/// (the 8-tick ideal's best, 955, is in .tui/rcarmy-best-streak.json; streaks against the 7-tick ideal start over here)
const STREAK_FILE: &str = ".tui/rcarmy-best-streak7.json";

/// ideal ticks per crafter cycle: land + craft in one tick (the blind altar click rides the crafter's confirm, desk_tick),
/// craft → window open 5 (p_delay(3) + ops read the tick after), open → land 2. With the crafter read before his giver
/// (a relog flipped the login order) the blind click can't be sent and the cycle is 8 (land → craft 1).
pub const IDEAL_CYCLE: u32 = 7;
/// Backoff after a failed blind craft. The safe path costs ~1 tick a cycle; a dead trade ~10 ticks, and a probe fails ~1-2 in 700
/// (~0.2%, an expected 0.02 tick per probe), so a long ban is far dearer than the failure (10 min = ~85 cycles = ~85 ticks).
/// Take the 8-tick path for BLIND_SKIP_BASE cycles, doubling for every further failure within BLIND_STREAK_WINDOW of the last
/// (3, 6, 12, 24, 48, then BLIND_SKIP_MAX = the old 10 min at 7 ticks). A failure after a quiet window starts over at 3.
const BLIND_SKIP_BASE: u32 = 3;
const BLIND_SKIP_MAX: u32 = 85;
const BLIND_STREAK_WINDOW: Duration = Duration::from_secs(600);
/// cycles to skip for the `streak`th failure in a row (1 = first)
pub fn blind_skip_cycles(streak: u32) -> u32 { BLIND_SKIP_BASE.saturating_mul(1u32 << streak.saturating_sub(1).min(8)).min(BLIND_SKIP_MAX) }

impl MainStats {
    /// a load landed (crafter's frame `f`): rate the trade that brought it against the previous landing
    pub fn rate_landing(&mut self, partner: &str, ess: u32, f: u64) -> Option<String> {
        if self.best_streak == 0 {
            if let Some(v) = std::fs::read_to_string(STREAK_FILE).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
                self.best_streak = v["best"].as_u64().unwrap_or(0) as u32;
                self.best_at = v["at"].as_u64().unwrap_or(0);
            }
        }
        let line = match (self.f_land, self.f_xp, self.f_open) {
            (Some(l), Some(x), Some(o)) if l <= x && x < o && o < f => {
                let (craft, open, close, cycle) = ((x - l) as u32, (o - x) as u32, (f - o) as u32, (f - l) as u32);
                self.rates.push_back((partner.to_string(), ess, craft, open, close, cycle));
                if self.rates.len() > 200 { self.rates.pop_front(); }
                self.tally(cycle == IDEAL_CYCLE);
                Some(format!("RATE {partner}: {ess} ess · craft {craft}t · open {open}t · close {close}t · cycle {cycle}t ({}%) · streak {} (best {})",
                    IDEAL_CYCLE * 100 / cycle.max(1), self.streak, self.best_streak))
            }
            _ => { self.tally(false); None }
        };
        self.f_land = Some(f); self.f_xp = None; self.f_open = None;
        line
    }

    /// one rated cycle: extend the streak on a tick-perfect one, else end it (a new best is written to disk)
    fn tally(&mut self, perfect: bool) {
        if perfect {
            self.streak += 1;
            if self.streak > self.best_streak {
                self.best_streak = self.streak;
                self.best_at = 0;
                let _ = std::fs::write(STREAK_FILE, serde_json::json!({ "best": self.best_streak, "at": 0 }).to_string());
            }
        } else {
            if self.streak > 0 && self.streak == self.best_streak && self.best_at == 0 {
                self.best_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let _ = std::fs::write(STREAK_FILE, serde_json::json!({ "best": self.best_streak, "at": self.best_at }).to_string());
            }
            self.streak = 0;
        }
    }
}

#[cfg(test)]
mod streak_tests {
    use super::*;
    #[test]
    fn longest_tick_perfect_streak() {
        let mut m = MainStats::default();
        let cycles = [7, 7, 7, 9, 7, 7, 7, 7, 7, 10, 7];
        for c in cycles { m.tally(c == IDEAL_CYCLE); }
        assert_eq!(m.best_streak, 5);
        assert_eq!(m.streak, 1);
    }
}

#[derive(Default)]
pub struct TradeQ { pub queue: VecDeque<String>, pub current: Option<String>, pub since: Option<Instant>, pub picked: Option<Instant>,
    /// phase timing of the current trade (s after pick): desk's first request / window open
    pub t_req: Option<f32>, pub t_open: Option<f32>,
    /// failed trades (window closed without the load) in a row: desk-wide, and per partner; benched partners
    pub fails_row: u32, pub partner_fails: HashMap<String, u32>, pub benched: HashMap<String, Instant>,
    /// a window with the current partner was open on the last think
    pub was_open: bool,
    /// latest "<name>:tradereq:" the crafter saw: (name, when)
    pub req: Option<(String, Instant)> }

#[derive(Default)]
pub struct Shared {
    /// the Bot CRDs of this process's groups (kube_bots.rs, `--kube`): None without kube or before the first list
    pub kube: Option<crate::kube_bots::KubeView>,
    /// the curriculum fleet's desk and counters (swarm::fleet)
    pub fleet: crate::fleet::FleetState,
    /// every desk on the shared trade engine (swarm::desk), by desk name
    pub desks: HashMap<&'static str, crate::desk::DeskState>,
    pub roster: Vec<Member>,
    pub live: HashMap<String, Live>,
    pub main: MainStats,
    pub trade: TradeQ,
    pub bank_q: TradeQ,
    pub rescue_q: TradeQ,
    pub return_q: TradeQ,
    /// the ferry that lent the crafter its talisman, waiting outside the ruins to get it back (and since when)
    pub talisman_debt: Option<(String, Instant)>,
    /// the ferry chosen to hand the crafter its talisman
    pub rescuer: Option<String>,
    /// when the rescuer was picked, and rescuers that didn't deliver in time (not picked again while the crafter waits)
    pub rescuer_since: Option<Instant>,
    pub rescuer_benched: Vec<String>,
    /// Runelord has gained no xp for 60 s: he "calls for help" (alert, and any talisman holder anywhere may rescue)
    pub help_since: Option<Instant>,
    /// last supply-watchdog reset (crafter idle 3+ min in the altar)
    pub supply_reset_at: Option<Instant>,
    /// last time the crafter gained xp (or, before the first craft, when we started watching)
    pub last_xp_at: Option<Instant>,
    /// fresh members waiting for main() to start their session
    pub spawn_q: Vec<String>,
    /// essence flow per minute: (epoch minute, mined by everyone, crafted by the crafter); finished minutes are
    /// appended to .tui/rcarmy-ess.log so the graph survives reloads
    pub ess_flow: VecDeque<(u64, u32, u32)>,
    pub ess_mined_total: u64,
    /// mining xp per account (incl. retired ones), persisted in .tui/rcarmy-mining.json
    pub mine_xp: HashMap<String, u32>,
    /// mining xp gained by the army (sum of per-bot increases; a bot's first report only sets its baseline)
    pub mine_gained: u64,
    /// (epoch s, mine_gained) every ~5 s, appended to .tui/rcarmy-mining-gain.log
    pub mine_samples: VecDeque<(u64, u64)>,
    /// runners told "<crafter> is busy": if many pile up while the crafter thinks it's idle, its client and the server disagree
    pub crafter_busy_hits: VecDeque<Instant>,
    /// hot reload requested (control "reload": true): sessions hand their sockets over instead of logging out
    pub reload: bool,
    /// sessions currently connected (main waits for these to snapshot)
    pub in_session: std::collections::HashSet<String>,
    /// per-session snapshots for the re-exec'd process
    pub snaps: Vec<serde_json::Value>,
    /// the BankFerry currently holding the Falador bank desk
    pub bank_owner: Option<String>,
    /// couriers: the one collecting at Varrock east, the one distributing at Falador east, the one on its way there
    pub var_owner: Option<String>,
    pub fal_courier: Option<String>,
    pub courier_transit: Option<String>,
    pub var_q: TradeQ,
    /// tick trace of the current crafter cycle: (event, when), first occurrence only; t0 = the previous load landing
    pub tt: Vec<(&'static str, Instant)>,
    pub tt_t0: Option<Instant>,
    pub courier_q: TradeQ,
    /// body talismans (body.rs): fighters → collector at Falador west; collector → BankFerries at Falador east
    /// BankFerries → the mule (mule.rs)
    pub mule_q: TradeQ,
    /// account renames still to do (old → new) and the one in progress (logging out since)
    pub rename_q: VecDeque<(String, String)>,
    /// fleet-wide random events: event npc nid (server-global) → who it belongs to (events_observe)
    pub rand_events: HashMap<u16, RandEvent>,
    pub renaming: Option<(String, String, Instant)>,
    /// the combat family's Duel Arena pairing + stats (duel.rs)
    pub duel: crate::duel::DuelBoard,
    pub events: VecDeque<String>,
    pub roster_path: String,
    /// crafter xp samples, appended every 5 s and reloaded at start: xp/h survives army restarts
    pub samples_path: String,
    pub paused: std::collections::HashSet<String>,
    /// stuck for good this run (broke: no pickaxe/coins/sellables/bank): logged out, not polled from the control file
    pub parked: std::collections::HashSet<String>,
    /// livelock relogs per bot (exec::Exec::livelock): a second one within an hour alerts instead of relogging again
    pub livelock_relogs: HashMap<String, Instant>,
    pub started: u64,
    /// graceful stop requested (SIGTERM / control file): every bot logs out, then the process exits
    pub shutdown: bool,
    /// control key `chat_test: "<bot name>"`: the last value seen, and the bot told to say hello once (toolkit 09 phase 1)
    pub chat_test_seen: Option<String>,
    pub coin_test_seen: Option<String>,
    pub chat_test: Option<String>,
}

pub fn epoch() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() }

impl Shared {
    pub fn event(&mut self, s: String) {
        eprintln!("[rcarmy] {s}");
        crate::metrics::event(epoch(), &s);
        self.events.push_back(format!("{} {s}", chrono_hms()));
        if self.events.len() > 60 { self.events.pop_front(); }
    }
    pub fn save_roster(&self) {
        // (no roster file: a test's Shared::default; writing ".tmp" here left a junk file in the crate)
        if self.roster_path.is_empty() { return; }
        // Job::Buyer (and Job::Crafter2: control "crafter2") is written as "Miner": a binary from before it (a peer's older branch) would fail to parse the whole
        // roster and start over with an empty one. The control file's "buyer" re-applies it within a poll (supply.rs).
        // Job::Cutler likewise, as a Woodcutter at site "cutler" (no such site): fleet.rs think turns it back into the Cutler.
        let disk: Vec<Member> = self.roster.iter().cloned().map(|mut m| { if m.job == Job::Buyer || m.job == Job::Crafter2 || m.job == Job::Altar { m.job = Job::Miner; } if m.job == Job::Feeder { m.job = Job::Miner; m.site = Some(crate::crafter2::FEEDER_SITE.into()); } if m.job == Job::Cutler { m.job = Job::Woodcutter; m.site = Some("cutler".into()); } m }).collect();
        if let Ok(j) = serde_json::to_string_pretty(&disk) {
            let tmp = format!("{}.tmp", self.roster_path);
            if std::fs::write(&tmp, j).is_ok() { let _ = std::fs::rename(&tmp, &self.roster_path); }
        }
    }
    pub fn set_stage(&mut self, name: &str, st: u8) {
        if let Some(m) = self.roster.iter_mut().find(|m| m.name == name) {
            if m.stage != st { m.stage = st; self.save_roster(); }
        }
        self.event(format!("{name}: quest stage → {}", stage::name(st)));
    }
    pub fn set_job(&mut self, name: &str, job: Job) {
        // a fleet account never takes an RC job (fleet::job_ok: its session and password are the fleet's)
        if self.roster.iter().find(|m| m.name == name).is_some_and(|m| !crate::fleet::job_ok(&m.name, m.job, job)) {
            self.event(format!("{name}: fleet account: RC job {job:?} refused"));
            return;
        }
        if let Some(m) = self.roster.iter_mut().find(|m| m.name == name) { if m.job != job { m.job = job; if job != Job::Feeder && m.site.as_deref() == Some(crate::crafter2::FEEDER_SITE) { m.site = None; } self.save_roster(); } }
        self.event(format!("{name}: job → {job:?}"));
    }
    pub fn crafter(&self) -> Option<&Member> { self.roster.iter().find(|m| m.job == Job::Crafter) }
    pub fn desk(&mut self, d: Desk) -> &mut TradeQ { match d { Desk::Crafter => &mut self.trade, Desk::Bank => &mut self.bank_q, Desk::Rescue => &mut self.rescue_q, Desk::Return => &mut self.return_q, Desk::Varrock => &mut self.var_q, Desk::Courier => &mut self.courier_q, Desk::Mule => &mut self.mule_q } }
    pub fn desk_owner(&self, d: Desk) -> Option<String> {
        match d { Desk::Crafter => self.crafter().map(|m| m.name.clone()), Desk::Bank => self.bank_owner.clone(), Desk::Rescue => self.crafter().map(|m| m.name.clone()), Desk::Return => self.talisman_debt.as_ref().map(|d| d.0.clone()), Desk::Varrock => self.var_owner.clone(), Desk::Courier => self.fal_courier.clone(), Desk::Mule => self.roster.iter().find(|m| m.job == Job::Mule && !m.retired).map(|m| m.name.clone()) }
    }
    pub fn job_count(&self, j: Job) -> usize { self.roster.iter().filter(|m| m.job == j && !m.retired).count() }
    /// Add a fresh runner (next unused name) and queue its session. It starts at the tutorial.
    pub fn enlist(&mut self) -> String {
        let fresh = names().into_iter().find(|n| !self.roster.iter().any(|m| &m.name == n)).unwrap_or_else(|| format!("Geode{}", self.roster.len()));
        self.roster.push(Member { name: fresh.clone(), job: Job::Runner, stage: stage::TUTORIAL, retired: false, site: None, anvil: None });
        self.spawn_q.push(fresh.clone());
        self.save_roster();
        fresh
    }
    /// Add the next unused combat-family account (docs/COMBAT.md); None when all are enlisted.
    pub fn enlist_duelist(&mut self) -> Option<String> {
        let fresh = crate::duel::names().into_iter().find(|n| !self.roster.iter().any(|m| &m.name == n))?;
        self.roster.push(Member { name: fresh.clone(), job: Job::Duelist, stage: stage::TUTORIAL, retired: false, site: None, anvil: None });
        self.spawn_q.push(fresh.clone());
        self.save_roster();
        Some(fresh)
    }
    /// Ferries wanted: one per 3 miners who have finished the quest (miners are the supply; idle ferries only queue)
    pub fn ferry_target(&self) -> usize {
        let miners = self.roster.iter().filter(|m| m.job == Job::Miner && m.stage == stage::DONE && !m.retired).count();
        // body: the Edgeville ↔ body ruins leg is 117 tiles each way (air: 82), so ~45% more ferries feed the same cycle
        if std::ptr::eq(site(), &site::BODY) { body_ferry_target(miners) } else { miners.div_ceil(3).clamp(3, 30) }
    }
    pub fn is_retired(&self, name: &str) -> bool { self.roster.iter().any(|m| m.name == name && m.retired) }
    /// Recycle a member that can't work any more: retire it and enlist a fresh account (tutorial → quest → job).
    pub fn retire(&mut self, name: &str, why: &str) {
        let Some(m) = self.roster.iter_mut().find(|m| m.name == name && !m.retired) else { return };
        // the crafter is never recycled; nor is the fixed combat family (a stuck duelist is a bug to fix, not to replace)
        if m.job == Job::Duelist { let n = m.name.clone(); self.event(format!("{n}: would retire ({why}); duelists are kept")); return; }
        if m.job == Job::Crafter { return; }
        m.retired = true;
        let fresh = self.enlist();
        if self.bank_owner.as_deref() == Some(name) { self.bank_owner = None; }
        for r in [&mut self.var_owner, &mut self.fal_courier, &mut self.courier_transit] { if r.as_deref() == Some(name) { *r = None; } }
        self.parked.remove(name);
        self.save_roster();
        self.event(format!("{name}: recycled ({why}); enlisting {fresh}"));
    }

    /// Count essence into the current minute's bucket (mined: true = mined, false = crafted).
    pub fn ess_flow_add(&mut self, mined: bool, n: u32) {
        let m = epoch() / 60;
        if self.ess_flow.back().is_none_or(|b| b.0 != m) {
            if let Some(&(t, a, b)) = self.ess_flow.back() {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(".tui/rcarmy-ess.log") { let _ = writeln!(f, "{t} {a} {b}"); }
            }
            self.ess_flow.push_back((m, 0, 0));
            while self.ess_flow.len() > 180 { self.ess_flow.pop_front(); }
        }
        let b = self.ess_flow.back_mut().unwrap();
        if mined { b.1 += n; self.ess_mined_total += n as u64; } else { b.2 += n; }
    }
    pub fn load_ess_flow(&mut self) {
        let Ok(t) = std::fs::read_to_string(".tui/rcarmy-ess.log") else { return };
        let now = epoch() / 60;
        self.ess_flow = t.lines().filter_map(|l| { let v: Vec<u64> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect(); (v.len() == 3).then(|| (v[0], v[1] as u32, v[2] as u32)) })
            .filter(|(m, _, _)| now.saturating_sub(*m) <= 180).collect();
    }

    /// Record a bot's mining xp; samples the army total every 5 s and persists it every 30 s.
    pub fn mine_xp_set(&mut self, name: &str, xp: u32) {
        if xp == 0 { return; }
        match self.mine_xp.insert(name.into(), xp) {
            Some(prev) if prev == xp => return,
            Some(prev) if xp > prev => self.mine_gained += (xp - prev) as u64,
            _ => {}
        }
        let now = epoch();
        if self.mine_samples.back().is_some_and(|b| now < b.0 + 5) { return; }
        let persist = self.mine_samples.back().is_none_or(|b| now / 30 != b.0 / 30);
        self.mine_samples.push_back((now, self.mine_gained));
        while self.mine_samples.len() > 2200 { self.mine_samples.pop_front(); }
        if persist {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(".tui/rcarmy-mining-gain.log") { let _ = writeln!(f, "{now} {}", self.mine_gained); }
            let j = serde_json::json!({ "xp": self.mine_xp, "gained": self.mine_gained });
            let _ = std::fs::write(".tui/rcarmy-mining.json.tmp", j.to_string()).and_then(|_| std::fs::rename(".tui/rcarmy-mining.json.tmp", ".tui/rcarmy-mining.json"));
        }
    }
    pub fn load_mining(&mut self) {
        if let Some(v) = std::fs::read_to_string(".tui/rcarmy-mining.json").ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
            if let Some(m) = v.get("xp").and_then(|m| serde_json::from_value(m.clone()).ok()) { self.mine_xp = m; }
            self.mine_gained = v["gained"].as_u64().unwrap_or(0);
        }
        let Ok(txt) = std::fs::read_to_string(".tui/rcarmy-mining-gain.log") else { return };
        let now = epoch();
        self.mine_samples = txt.lines().filter_map(|l| { let mut it = l.split_whitespace(); Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?)) })
            .filter(|(t, _)| now.saturating_sub(*t) <= 3 * 3600).collect();
    }
    fn mine_rate(&self, secs: u64) -> f64 {
        let s = &self.mine_samples;
        let Some(&(t1, x1)) = s.back() else { return 0.0 };
        let Some(&(t0, x0)) = s.iter().find(|(t, _)| t1 - *t <= secs) else { return 0.0 };
        if t1 <= t0 { return 0.0; }
        x1.saturating_sub(x0) as f64 * 3600.0 / (t1 - t0) as f64
    }

    /// Reload the last 3 h of crafter xp samples (written by previous runs).
    pub fn load_samples(&mut self) {
        let Ok(txt) = std::fs::read_to_string(&self.samples_path) else { return };
        let now = epoch();
        let v: Vec<(u64, u32)> = txt.lines().filter_map(|l| { let mut it = l.split_whitespace(); Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?)) })
            .filter(|(t, _)| now.saturating_sub(*t) <= 3 * 3600).collect();
        let skip = v.len().saturating_sub(2000);
        self.main.samples = v.into_iter().skip(skip).collect();
        // keep the file small: rewrite it with what we kept
        let body: String = self.main.samples.iter().map(|(t, x)| format!("{t} {x}\n")).collect();
        let _ = std::fs::write(&self.samples_path, body);
    }

    /// xp/h over the last `secs` seconds (from 5 s samples).
    pub fn xp_rate(&self, secs: u64) -> f64 {
        let s = &self.main.samples;
        let Some(&(t1, x1)) = s.back() else { return 0.0 };
        let Some(&(t0, x0)) = s.iter().find(|(t, _)| t1 - *t <= secs) else { return 0.0 };
        if t1 <= t0 { return 0.0; }
        (x1 - x0) as f64 * 3600.0 / (t1 - t0) as f64
    }

    pub fn status_json(&self) -> serde_json::Value {
        let now = epoch();
        let total_h = self.main.start_epoch.map(|t| (now.saturating_sub(t)) as f64 / 3600.0).unwrap_or(0.0);
        let gained = self.main.start_xp.map(|x| self.main.xp.saturating_sub(x)).unwrap_or(0);
        let spark: Vec<f64> = {
            // xp gained per minute over the last 30 min
            let s = &self.main.samples;
            (0..30).rev().map(|m| {
                let hi = now.saturating_sub(m * 60); let lo = hi.saturating_sub(60);
                let at = |t: u64| s.iter().rev().find(|(ts, _)| *ts <= t).map(|(_, x)| *x);
                match (at(hi), at(lo)) { (Some(a), Some(b)) => (a.saturating_sub(b)) as f64, _ => 0.0 }
            }).collect()
        };
        let craft_lat = { let mut v: Vec<u32> = self.main.craft_lat_ms.iter().copied().collect(); v.sort(); v.get(v.len() / 2).copied() };
        // the fleet (hundreds of bots) has its own section below, not rows in the RC army table
        let bots: Vec<serde_json::Value> = self.roster.iter().filter(|m| !m.retired && !m.job.is_fleet()).map(|m| {
            let l = self.live.get(&m.name).cloned().unwrap_or_default();
            serde_json::json!({ "name": m.name, "job": format!("{:?}", m.job), "stage": stage::name(m.stage), "online": l.online,
                "state": l.state, "region": l.region, "pos": l.pos, "trips": l.trips, "ess_delivered": l.ess_delivered,
                "fails": l.fails, "last_error": l.last_error, "mining": l.mining_lvl, "energy": l.run_energy, "ess_held": l.ess_held, "inv": l.inv, "worn": l.worn, "pid": l.pid, "hp": [l.hp.0, l.hp.1], "poisoned": l.poison > 0, "poison_due": l.poison, "quests": l.quests.iter().cloned().collect::<std::collections::BTreeMap<_, _>>(),
                "paused": self.paused.contains(&m.name), "xp_total": l.xp_total, "xp_combat": l.xp_combat })
        }).collect();
        // one record per bot, every job, one schema (debuggability: triage, the watchdog and spectate read this)
        let epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let roster: Vec<serde_json::Value> = self.roster.iter().filter(|m| !m.retired).map(|m| {
            let l = self.live.get(&m.name).cloned().unwrap_or_default();
            serde_json::json!({ "name": m.name, "job": format!("{:?}", m.job), "site": m.site, "task": l.task,
                "state": l.state, "for_s": if l.since > 0 { epoch.saturating_sub(l.since) } else { 0 }, "online": l.online,
                "paused": self.paused.contains(&m.name), "region": l.region, "pos": l.pos, "hp": [l.hp.0, l.hp.1],
                "main_if": l.main_if, "fails": l.fails, "last_error": l.last_error, "last_msgs": l.last_msgs,
                "idle_s": if l.progress > 0 { epoch.saturating_sub(l.progress) } else { 0 } })
        }).collect();
        let mine_lvls: Vec<u8> = { let mut v: Vec<u8> = self.roster.iter().filter(|m| !m.retired).filter_map(|m| self.live.get(&m.name)).map(|l| l.mining_lvl).filter(|&x| x > 0).collect(); v.sort(); v };
        let rand_json: Vec<serde_json::Value> = self.rand_events.iter().map(|(nid, e)| serde_json::json!({
            "nid": nid, "type": e.ntype, "owner": e.owner, "how": e.how, "pos": [e.pos.0, e.pos.1], "trying": e.trying.as_ref().map(|t| t.0.clone()), "not_owners": e.not_owners.len(), "age_s": e.first.elapsed().as_secs() })).collect();
        let trades_json = {
            let r = &self.main.rates;
            let v: Vec<&(String, u32, u32, u32, u32, u32)> = r.iter().rev().take(50).collect();
            let n = v.len().max(1) as f32;
            let avg = |f: fn(&(String, u32, u32, u32, u32, u32)) -> u32| v.iter().map(|x| f(x) as f32).sum::<f32>() / n;
            serde_json::json!({
                "ideal_cycle": IDEAL_CYCLE, "blind_ok": self.main.blind_ok, "blind_fail": self.main.blind_fail,
                "streak": self.main.streak, "best_streak": self.main.best_streak, "best_streak_at": self.main.best_at,
                "last": r.iter().rev().take(20).map(|x| serde_json::json!({"from": x.0, "ess": x.1, "craft": x.2, "open": x.3, "close": x.4, "cycle": x.5})).collect::<Vec<_>>(),
                "avg50": {"n": v.len(), "ess": avg(|x| x.1), "craft": avg(|x| x.2), "open": avg(|x| x.3), "close": avg(|x| x.4), "cycle": avg(|x| x.5)},
            })
        };
        serde_json::json!({
            // the bank pipeline's roles and queues (Wren Chert held 117k notes at Varrock for an hour while no ferry
            // held the bank desk, 2026-11-20: these were invisible)
            "pipeline": {
                "bank_owner": self.bank_owner, "fal_courier": self.fal_courier, "var_owner": self.var_owner, "courier_transit": self.courier_transit,
                "bank_q": {"current": self.bank_q.current, "queue": self.bank_q.queue},
                "courier_q": {"current": self.courier_q.current, "queue": self.courier_q.queue},
                "var_q": {"current": self.var_q.current, "queue": self.var_q.queue.len()},
            },
            "updated": now, "started": self.started, "rand_events": rand_json, "duel": self.duel.json(), "farm": crate::farm::json(self), "fleet": crate::fleet::status(self), "supply": crate::supply::status(self), "toll": crate::toll::status(),
            "main": { "name": self.main.name, "xp": self.main.xp, "level": self.main.level.max(1), "runes": self.main.runes,
                      "crafts": self.main.crafts, "ess_crafted": self.main.ess_crafted, "xp_gained": gained,
                      "xph_5m": self.xp_rate(300).round(), "xph_10m": self.xp_rate(600).round(), "xph_60m": self.xp_rate(3600).round(),
                      "xph_total": if total_h > 0.0 { (gained as f64 / total_h).round() } else { 0.0 },
                      "xp_per_min_30": spark,
                      "craft_latency_ms": craft_lat,
                      "trades": trades_json },
            "split": crate::crafter2::split_json(self),
            "altars": crate::altar::status(),
            "potters": crate::potter::status(),
            "mages": crate::mage::status(),
            "rangers": crate::ranger::status(),
            "ess_flow": {
                // last 30 minutes, oldest first (a minute with no activity is 0)
                "mined": (0..30).rev().map(|k| { let m = now / 60 - k; self.ess_flow.iter().find(|b| b.0 == m).map(|b| b.1).unwrap_or(0) }).collect::<Vec<_>>(),
                "used": (0..30).rev().map(|k| { let m = now / 60 - k; self.ess_flow.iter().find(|b| b.0 == m).map(|b| b.2).unwrap_or(0) }).collect::<Vec<_>>(),
                "mined_total": self.ess_mined_total, "used_total": self.main.ess_crafted,
            },
            "mining": {
                "total_xp": self.mine_xp.values().map(|&x| x as u64).sum::<u64>(), "accounts": self.mine_xp.len(), "gained": self.mine_gained,
                "xph_10m": self.mine_rate(600).round(), "xph_60m": self.mine_rate(3600).round(),
                "levels": mine_lvls,
                // mining xp gained per minute over the last 30 min
                "xp_per_min_30": (0..30).rev().map(|m| {
                    let hi = now.saturating_sub(m * 60); let lo = hi.saturating_sub(60);
                    let at = |t: u64| self.mine_samples.iter().rev().find(|(ts, _)| *ts <= t).map(|(_, x)| *x);
                    match (at(hi), at(lo)) { (Some(a), Some(b)) => a.saturating_sub(b) as f64, _ => 0.0 }
                }).collect::<Vec<_>>(),
            },
            "trade": { "current": self.trade.current, "queue": self.trade.queue },
            "bots": bots,
            "roster": roster,
            "events": self.events,
        })
    }
}

fn chrono_hms() -> String { let s = epoch() % 86400; format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) }

// ---------------------------------------------------------------------------------------------------------------

fn nearest(points: &[(i32, i32)], w: &World) -> (i32, i32) { *points.iter().min_by_key(|(x, z)| w.dist(*x, *z)).unwrap() }

pub const TOWER_OUT: (i32, i32) = (3105, 3162); // ladder-room tile: basement ladder arrival + laddertop approach
pub const SPAWN: (i32, i32) = (3222, 3222);
const RUINS_OUTSIDE: (i32, i32) = (2983, 3288);
pub const CRAFTER_SPOT: (i32, i32) = (2842, 4833); // engine-verified approach tile of the air altar

pub fn nearest_portal(w: &World) -> (u16, i32, i32) { let p = nearest(&MINE_PORTALS, w); (LOC_MINE_PORTAL, p.0, p.1) }

fn op_loc(op: u8, l: (u16, i32, i32), until: Cond, timeout: u64) -> Action { Action::OpLoc { op, id: l.0, x: l.1, z: l.2, until, timeout, resend: 6 } }

pub type Routes = HashMap<String, Route>;
/// gear withdrawals at the guard bank (worn tracking verified 2026-11-16: all 20 fighters wear sword + shield)

/// Does `name` pass within `d` tiles of us (so Exec can resume it)?
fn on_route(rt: &Routes, name: &str, w: &World, d: i32) -> bool {
    rt.get(name).is_some_and(|r| w.dist(r.from.0, r.from.1) <= d || r.steps.iter().any(|s| matches!(s, Step::Walk(x, z) if w.dist(*x, *z) <= d)))
}

/// Lost (off every route): walk ≤ 50 tiles toward the nearest waypoint of any surface route, then re-plan.
/// Context of the plan being built (set by the session loop around `plan`, same thread, no await in between):
/// whether the bot is in teleport recovery, and why the planner decided to hold position (if it did).
pub struct PlanCtx { pub recovering: bool, pub hold: Option<String> }
thread_local! { pub static PLANNING: std::cell::RefCell<Option<PlanCtx>> = const { std::cell::RefCell::new(None) }; }
fn recovering() -> bool { PLANNING.with(|p| p.borrow().as_ref().is_some_and(|c| c.recovering)) }
/// Hold position and call for help (user, 2026-11-17: a stuck bot never runs back to the tower). The whole plan is
/// dropped by the caller (callers append more legs after `to_tower`), so the bot stands still and re-plans each think.
fn hold(why: &str) -> Vec<Action> {
    PLANNING.with(|p| if let Some(c) = p.borrow_mut().as_mut() { if c.hold.is_none() { c.hold = Some(why.to_string()); } });
    vec![]
}

/// Web walking for the army (user 2026-11-17: minimum travel): Some([]) when there, Some([Travel]) when a way exists
/// or is being rendered, Some(hold) when there is none (hold and call for help, never a blind walk). None: no map
/// data (the named routes below).
pub(crate) fn travel_to(w: &World, rt: &Routes, dest: (i32, i32), r: i32, what: &str) -> Option<Vec<Action>> {
    let p = w.pos()?;
    let goal = crate::webwalk::render::Goal::near(0, dest.0, dest.1, r);
    // THE gate for every army trip (Pyrite, a fragile Miner at Catherby with 0 coins, relogged forever, 2026-11-24): the army's
    // `fast` render ignores the risk cap, so webwalk planned the walk over the mountain and the click guard refused it
    if mountain_fragile(w) && crate::fleet::mountain_blocked(w, &goal) { return Some(fare_gate(w, rt)); }
    crate::webwalk::service::Service::get()?;
    if goal.reached_pos((p.2, p.0, p.1)) { return Some(vec![]); }
    match crate::travel::ask(w, &goal)? {
        crate::webwalk::service::Lookup::Failed(e) => Some(hold(&format!("no way to {what}: {e}"))),
        _ => Some(vec![Action::Travel(goal)]),
    }
}

/// On the Kandarin side of White Wolf Mountain with a risk budget under the crossing's 332 (no sturdy fighter): the ground
/// routes home (rec_*) walk through its wolves and ice warriors. West side also means x up to the box's east edge (2870): Wyn Steel at
/// 2855,3439 (south of the box) read as not fragile, cleared the gate each think and re-asked the refused Travel 8x in 16 s, 2026-11-26.
pub fn mountain_fragile(w: &World) -> bool {
    w.pos().is_some_and(|p| p.1 < 6400 && (crate::fleet::west_side(p.0) || p.0 <= crate::routes::MOUNTAIN.0.1)) && matches!(w.region(), Region::Surface | Region::Elsewhere)
        && !crate::quest::role::on_karamja(w) && crate::webwalk::graph::Caps::of(w).risk_budget() < 340
}

/// Bots whose walk the mountain guard refused (name -> when): until `GATE_FOR` passes, or they are no longer west-side and fragile or
/// have the fares, their next think is the shared fare_gate instead of the job planner (Pyrite, Tourmaline, Kai Glazer, Ivo Dolomite:
/// four different planners emitted the same walk, 2026-11-24).
static MOUNTAIN_GATED: parking_lot::Mutex<Vec<(String, Instant)>> = parking_lot::Mutex::new(Vec::new());
const GATE_FOR: Duration = Duration::from_secs(300);
/// The guard refused `label`'s walk for `name`: gate it. Returns the log line (the planner/exec label that tried).
pub fn mountain_refused(name: &str, label: &str) -> String {
    let mut g = MOUNTAIN_GATED.lock();
    g.retain(|e| e.0 != name);
    g.push((name.to_string(), Instant::now()));
    format!("mountain guard refused '{label}'; gated to the fare gate for {} min", GATE_FOR.as_secs() / 60)
}
/// The fare gate's plan while `name` is mountain-gated (and clears the gate once it no longer applies), else None.
pub fn mountain_gated(name: &str, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let mut g = MOUNTAIN_GATED.lock();
    let i = g.iter().position(|e| e.0 == name)?;
    if g[i].1.elapsed() > GATE_FOR || !mountain_fragile(w) || w.inv.count(crate::ids::COINS) >= 2 * crate::fleet::BOAT_FARE + 10 { g.remove(i); return None; }
    drop(g);
    Some(fare_gate(w, rt))
}

/// A fragile bot west of the mountain without both boat fares: earn them first (the fleet's earn_fare), else hold and call for help.
pub(crate) fn fare_gate(w: &World, rt: &Routes) -> Vec<Action> {
    // a full pack takes no coins: a pickpocket's purse is lost, so the bot picked at Yanille for ever (Wyn Shale: 27 loose essence + a
    // talisman, no coins, 11 "stuck 10 min" an hour from 2026-12-10). Drop the loose load first (it is worth nothing out here).
    if w.free_slots() == 0 && w.inv.count(crate::ids::COINS) == 0 {
        let mut keep = vec![BRONZE_PICKAXE, CERT_BODY_TALISMAN];
        keep.extend(site::TALISMANS);
        if w.inv.slots.iter().flatten().any(|(o, _)| !keep.contains(o)) { return vec![Action::Drop { keep }]; }
    }
    crate::fleet::try_sites().and_then(|_| crate::fleet::earn_fare(w, rt)).unwrap_or_else(|| hold("west of White Wolf Mountain without the boat fares"))
}

/// From a surface position anywhere, how to get to the tower ladder room.
pub fn to_tower(w: &World, rt: &Routes) -> Vec<Action> {
    if w.dist(TOWER_OUT.0, TOWER_OUT.1) <= 2 { return vec![]; }
    // a fragile bot west of White Wolf Mountain (a Genie's teleport to Ardougne put Tigereye there, 10 hp, no food: it
    // walked rec_35 over the mountain and died to wolves and ice warriors, 2026-11-23): no ground walk. Without both boat fares
    // it earns them first (the fleet's earn_fare); with them webwalk's Travel goes by boat or refuses (hold).
    if mountain_fragile(w) && w.inv.count(crate::ids::COINS) < 2 * crate::fleet::BOAT_FARE + 10 { return fare_gate(w, rt); }
    if let Some(v) = travel_to(w, rt, TOWER_OUT, 1, "the Wizards' Tower") { return v; }
    for r in ["castle_to_tower_ladder", "air_exit_to_tower_ladder", "body_exit_to_tower_ladder", "aubury_to_tower_ladder", "bob_to_tower_ladder"] {
        if on_route(rt, r, w, 25) && !(r == "castle_to_tower_ladder" && w.dist(SPAWN.0, SPAWN.1) <= 12) { return vec![Action::Route(r.into())]; }
    }
    if w.dist(RUINS_OUTSIDE.0, RUINS_OUTSIDE.1) <= 25 { vec![Action::Route("air_exit_to_tower_ladder".into())] }
    else if w.dist(site::BODY.outside.0, site::BODY.outside.1) <= 25 { vec![Action::Route(site::BODY.exit_to_tower.into())] }
    else if w.dist(3253, 3400) <= 30 { vec![Action::Route("aubury_to_tower_ladder".into())] }
    // far from every work route after a random-event teleport: the recovery route passing closest, it ends at the
    // tower. Only in recovery (or standing on a teleport spot): a bot that merely wandered off holds and calls for help.
    else if let Some(r) = ((recovering() || crate::recovery::at_spot(w))).then(|| crate::recovery::ground_routes().filter(|r| on_route(rt, r, w, 25) && crate::recovery::safe_route(w, rt, r))
        .min_by_key(|r| rt.get(*r).map(|r| r.steps.iter().filter_map(|s| if let Step::Walk(x, z) = s { Some(w.dist(*x, *z)) } else { None }).min().unwrap_or(9999)).unwrap_or(9999))).flatten() {
        vec![Action::Route(r.into())]
    }
    else if w.dist(SPAWN.0, SPAWN.1) <= 30 || w.dist(3205, 3209) <= 10 {
        let mut v = vec![];
        if w.dist(3205, 3209) > 3 { v.push(Action::Route("spawn_to_castle_stairs".into())); }
        v.push(Action::Route("castle_to_tower_ladder".into()));
        v
    } else { hold("off every known route") }
}

fn down_ladder() -> Action { op_loc(1, LOC_TOWER_LADDERTOP, Cond::Region(Region::Basement), 40) }
fn up_ladder() -> Vec<Action> {
    vec![Action::Route("sedridor_to_basement_ladder".into()), op_loc(1, LOC_BASEMENT_LADDER, Cond::NotRegion(Region::Basement), 40)]
}

/// Quest + work planning for any member. Returns an empty plan when the role's own loop (trade/craft) should run.
pub fn plan(m: &Member, w: &World, rt: &Routes) -> Vec<Action> {
    let region = w.region();
    if let Some(v) = mountain_gated(&m.name, w, rt) { return v; }
    if m.stage == stage::TUTORIAL || region == Region::TutorialIsland {
        return vec![Action::AcceptDesign, Action::OpNpc { op: 1, ntype: NPC_GUIDE, until: Cond::NotRegion(Region::TutorialIsland), timeout: 30 }];
    }
    // a Steel drafted for quests (quest/role.rs, control "steel_quests"): its talismans go to the collector first (the quest
    // planner banks everything a quest doesn't need), then the quest. Ahead of recovery: quests go upstairs and into cellars.
    // Draynor Manor's closed pockets (closet, hidden room, oil room): out first, questing or not. Recovery has no way
    // out of them, and a Steel released from questing there stood idle (Eli Steel, 2026-11-18)
    if m.job == Job::Duelist && !crate::quest::role::on_ernest(&m.name) {
        if let Some(v) = crate::quest::haunted::escape_actions(&m.name, w) { return v; }
    }
    // the Buyer is here delivering our order: stand for the trade, questing or not (supply::hold_for_pickup)
    if m.job == Job::Duelist && crate::supply::hold_for_pickup(&m.name, w) { return vec![]; }
    if m.job == Job::Duelist && crate::quest::role::active(&m.name) {
        if let Some(v) = crate::quest::role::plan(&m.name, w, rt) { return v; }
    }
    // teleported somewhere (a failed random event, docs/RECOVERY.md): get down and back to the mainland first
    match crate::recovery::plan(m, w, rt) {
        Some(Ok(v)) => return v,
        Some(Err(_)) => return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }], // the session logs RECOVER HELP
        None => {}
    }
    if let Some(r) = crate::recovery::exit_route(&m.name, w, rt) { return vec![Action::Route(r.into())]; }
    if m.job == Job::Mule { return crate::mule::plan(w, rt); }
    // the Architect walks to its stand and banks inside architect::tick
    if m.job == Job::Architect { return vec![]; }
    // ahead of the wrong-altar exit: crafter 2 crafts air while the army's site is body
    if m.job == Job::Crafter2 { return crate::crafter2::plan(w, rt); }
    // the altar crafters (altar.rs) work any site: ahead of the wrong-altar exit too
    if m.job == Job::Altar { return if crate::mage::is(&m.name) { crate::mage::plan(&m.name, w, rt) } else if crate::potter::is(&m.name) { crate::potter::plan(&m.name, w, rt) } else { crate::altar::plan(&m.name, w, rt) }; }
    if m.job == Job::Feeder { return crate::crafter2::feeder_plan(&m.name, w, rt); }
    let duke = |from_upstairs: bool| {
        let mut v = vec![];
        if !from_upstairs {
            if w.dist(3205, 3209) > 3 {
                if w.dist(SPAWN.0, SPAWN.1) <= 30 { v.push(Action::Route("spawn_to_castle_stairs".into())); }
                else { if !on_route(rt, "tower_to_castle_stairs", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_castle_stairs".into())); }
            }
            v.push(op_loc(1, LOC_CASTLE_STAIRS, Cond::Level(1), 30));
        }
        v.extend([
            Action::Route("castle_l1_to_duke".into()),
            Action::OpNpc { op: 1, ntype: NPC_DUKE, until: Cond::ChatOpen, timeout: 30 },
            Action::Dialog { choices: vec!["any quests", "Sure, no problem"], until: Cond::Has(AIR_TALISMAN), timeout: 120 },
            Action::Route("duke_to_castle_l1_stairs".into()),
            op_loc(3, LOC_CASTLE_STAIRS_MID, Cond::Level(0), 30),
        ]);
        v
    };
    // farm mode (farm.rs): fighters walk to their pen (banking the guard loot on the way out); hide runners loop desk ↔ Draynor
    if m.job == Job::HideRunner { return crate::farm::runner_plan(w, rt); }
    // the Buyer (supply.rs) plans in its role tick (it needs the treasury: Shared)
    if m.job == Job::Buyer { return vec![]; }
    // the combat family farms (farm.rs) between quests
    if m.job == Job::Duelist { return crate::farm::fighter_plan(&m.name, w, rt); }
    if region == Region::CastleUpstairs {
        // only ever up here for the Duke; leave via the stairs once we hold a talisman
        return if w.has(AIR_TALISMAN) { vec![Action::Route("duke_to_castle_l1_stairs".into()), op_loc(3, LOC_CASTLE_STAIRS_MID, Cond::Level(0), 30)] } else { duke(true) };
    }
    // no talisman before Sedridor has it (fresh, or lost on death): the Duke hands out another while the quest runs
    if m.job == Job::Crafter && !w.has(site().talisman) && region == Region::Surface {
        // the crafter never fetches a talisman himself (user rule): wait just outside the ruins; a ferry hands over its
        // talisman (Desk::Rescue), and after 60 s without xp his help call widens that to any talisman holder.
        let mut v = vec![];
        let o = site().outside;
        if w.dist(o.0, o.1) > 25 { v.extend(to_site_ruins(w, rt)); }
        if w.dist(o.0, o.1) > 1 { v.push(Action::WalkNear(o.0, o.1, 1)); }
        return v;
    }
    // (never the crafter: Runelord is still at stage 2 of Rune Mysteries; once the crafter branch above keyed on the
    // site's talisman, a body talisman in hand sent him to the Duke for an air one, 2026-11-16)
    if m.job != Job::Crafter && (m.stage == stage::DUKE || m.stage == stage::SEDRIDOR1) && !w.has(AIR_TALISMAN) && region == Region::Surface { return duke(false); }
    if m.job != Job::Crafter && (m.stage == stage::DUKE || m.stage == stage::SEDRIDOR1) && !w.has(AIR_TALISMAN) && region == Region::Basement { return up_ladder(); }

    if site::wrong_altar(w) && !in_trade(w) && !(m.job == Job::Crafter && w.inv.count(ESSENCE) > 0) { return vec![site::exit_altar(w)]; }
    match m.job {
        Job::Crafter => match region {
            r if r == site().region => {
                // keep only runes + essence: the ferry brings 27 (a talisman slot would leave 26). The talisman isn't
                // needed in here; if we're ever thrown out, the quest is mid-way and the Duke hands out another.
                // keep only runes + essence (27 per trade). Thrown out without a talisman, a ferry hands us one (Desk::Rescue).
                let owe = TALISMAN_DEBT.load(std::sync::atomic::Ordering::Relaxed);
                let tal = site().talisman;
                let junk = w.inv.slots.iter().flatten().any(|(o, _)| !site::RUNES.contains(o) && *o != ESSENCE && !(owe && *o == tal));
                // a death drops everything: bank the runes every CRAFTER_BANK_AT, and right away when poisoned/low
                if w.in_danger() && runes_held(w) >= 1000 && !in_trade(w) && w.inv.count(ESSENCE) == 0 {
                    vec![site::exit_altar(w)]
                }
                else if junk && !in_trade(w) { vec![Action::Drop { keep: if owe { vec![AIR_RUNE, BODY_RUNE, ESSENCE, tal] } else { vec![AIR_RUNE, BODY_RUNE, ESSENCE] } }] }
                // stand on the altar's approach tile: crafting needs no walk, and runners (who arrive on the entry tile
                // 2841,4830) never share our tile, which breaks player-to-player ops
                else if w.dist(site().crafter_spot.0, site().crafter_spot.1) > 0 && w.main_if.is_none() { vec![Action::WalkTo(site().crafter_spot.0, site().crafter_spot.1)] }
                else { vec![] }
            }
            Region::Surface if runes_held(w) >= 1000 && w.in_danger() => {
                let b = site().bank;
                let mut v = to_site_bank(w, rt);
                if fare_gated_far(w, b) { return v; }
                v.push(Action::WalkNear(b.0, b.1, 1));
                v.push(Action::BankOps { booth: site().booth, ops: vec![BankOp::DepositAll(AIR_RUNE), BankOp::DepositAll(BODY_RUNE)], timeout: 30 });
                v
            }
            Region::Surface => {
                let mut v = to_site_ruins(w, rt);
                v.push(site::enter_ruins());
                v
            }
            Region::Basement => up_ladder(),
            Region::Mine => vec![{ let p = nearest(&MINE_PORTALS, w); op_loc(1, (LOC_MINE_PORTAL, p.0, p.1), Cond::Region(Region::Basement), 40) }],
            _ => vec![],
        },
        Job::Miner if m.stage == stage::DONE && w.has_pickaxe() => miner_plan(w, rt),
        // any talisman: a ferry holding the other site's (after a switch) swaps it at the bank (bank_ferry_plan)
        Job::BankFerry if m.stage == stage::DONE && (site::TALISMANS.iter().any(|t| w.has(*t)) || w.has(CERT_BODY_TALISMAN)
            || (w.bank_seen && w.bank.count(site().talisman) > 0)) => bank_ferry_plan(&m.name, w, rt),
        Job::Courier if m.stage == stage::DONE => courier_plan(&m.name, w, rt),
        Job::Duelist | Job::HideRunner | Job::Mule | Job::Buyer | Job::Crafter2 | Job::Feeder | Job::Architect | Job::Altar => vec![], // planned above (duel::tick drives it in the arena)
        // the curriculum fleet never reaches this planner (rcarmy hands it to swarm::fleet::think)
        Job::Quartermaster | Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief | Job::Cook | Job::Smith | Job::Treasurer | Job::Carrier | Job::Cutler => vec![],
        Job::Runner | Job::Miner | Job::BankFerry | Job::Courier => {
            let sed1 = || sedridor_talk(vec!["looking for the head wizard", "Ok, here you are", "Yes, certainly"], Cond::Has(RESEARCH_PACKAGE));
            let sed_pkg_again = || sedridor_talk(vec![], Cond::Has(RESEARCH_PACKAGE)); // "I lost the package" is automatic
            let sed2 = || sedridor_talk(vec![], Cond::All(vec![Cond::Lacks(RESEARCH_NOTES), Cond::Has(AIR_TALISMAN)]));
            let to_basement = |w: &World| { let mut v = to_tower(w, rt); v.push(down_ladder()); v };
            let aubury = |w: &World, until: Cond| {
                let mut v = vec![];
                // NPCs are only visible within ~15 tiles: get close before trying to talk
                if w.dist(3253, 3400) > 30 { if !on_route(rt, "tower_to_aubury", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_aubury".into())); }
                else if w.dist(3253, 3400) > 6 { v.push(Action::WalkNear(3253, 3400, 3)); }
                v.push(Action::OpNpc { op: 1, ntype: NPC_AUBURY, until: Cond::ChatOpen, timeout: 40 });
                v.push(Action::Dialog { choices: vec!["sent here with a package"], until, timeout: 120 });
                v
            };
            // quest stages: the stage names the NPC to visit next; lost items (deaths) send us back a step
            let quest: Option<Vec<Action>> = match (m.stage, region) {
                (stage::SEDRIDOR1, Region::Basement) => Some(sed1()),
                (stage::SEDRIDOR1, Region::Surface) => Some({ let mut v = to_basement(w); v.extend(sed1()); v }),
                (stage::AUBURY, Region::Basement) if w.has(RESEARCH_PACKAGE) => Some(up_ladder()),
                (stage::AUBURY, Region::Surface) if w.has(RESEARCH_PACKAGE) => Some(aubury(w, Cond::Has(RESEARCH_NOTES))),
                (stage::AUBURY, Region::Basement) => Some(sed_pkg_again()),
                (stage::AUBURY, Region::Surface) => Some({ let mut v = to_basement(w); v.extend(sed_pkg_again()); v }),
                (stage::SEDRIDOR2, Region::Basement) if w.has(RESEARCH_NOTES) => Some(sed2()),
                (stage::SEDRIDOR2, Region::Surface) if w.has(RESEARCH_NOTES) => Some({ let mut v = to_basement(w); v.extend(sed2()); v }),
                (stage::SEDRIDOR2, Region::Basement) => Some(up_ladder()),
                (stage::SEDRIDOR2, Region::Surface) => Some(aubury(w, Cond::Has(RESEARCH_NOTES))), // "I lost them" is automatic
                _ => None,
            };
            if let Some(q) = quest { return q; }
            // lost the pickaxe (death keeps only 3 items): sell starter gear at the general store, buy one from Bob
            if m.stage == stage::DONE && !w.has_pickaxe() {
                return match region {
                    Region::Mine => { let p = nearest(&MINE_PORTALS, w); vec![op_loc(1, (LOC_MINE_PORTAL, p.0, p.1), Cond::Region(Region::Basement), 40)] }
                    Region::Basement => up_ladder(),
                    Region::AirAltar if w.inv.count(ESSENCE) == 0 && !in_trade(w) => vec![op_loc(1, LOC_AIR_EXIT_PORTAL, Cond::NotRegion(Region::AirAltar), 30)],
                    // coins: the tutorial leaves 25 in every bank (selling gear fails once the general store is
                    // flooded with the same starter items: its price drops to 0)
                    // coins, first choice: sell what we carry (essence kept on death sells for ~1 gp; a pickaxe is 1 gp)
                    Region::Surface if w.inv.count(COINS) == 0 && w.inv.slots.iter().flatten().any(|(o, _)| ![AIR_TALISMAN, COINS].contains(o)) => {
                        let mut v = vec![];
                        if w.dist(3210, 3246) > 10 {
                            if let Some(t) = travel_to(w, rt, (3210, 3246), 3, "the general store") { return t; }
                            if w.dist(SPAWN.0, SPAWN.1) <= 30 { v.push(Action::Route("spawn_to_general_store".into())); }
                            else { if !on_route(rt, "tower_to_general_store", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_general_store".into())); }
                        }
                        let sell: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| ![AIR_TALISMAN, COINS].contains(o)).collect();
                        v.push(Action::Shop { npc: NPC_GENERAL_STORE, sell, buy: None, until: Cond::Has(COINS), timeout: 60 });
                        v
                    }
                    // the bank was opened and holds no coins (the withdraw ended FailKind::BankLacks): pickpocket the pickaxe money
                    Region::Surface if w.inv.count(COINS) == 0 && w.bank_lacks(COINS) => {
                        crate::fleet::earn_fare(w, rt).unwrap_or_default()
                    }
                    Region::Surface if w.inv.count(COINS) == 0 => {
                        let mut v = vec![];
                        if w.dist(3092, 3243) > 6 {
                            if let Some(t) = travel_to(w, rt, (3093, 3243), 2, "Draynor bank") { return t; }
                            if w.dist(SPAWN.0, SPAWN.1) <= 30 { v.push(Action::Route("spawn_to_draynor_bank".into())); }
                            else { if !on_route(rt, "tower_to_draynor_bank", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_draynor_bank".into())); }
                        }
                        v.push(Action::Bank { booth: LOC_BANK_BOOTH_DRAYNOR, obj: COINS, until: Cond::Has(COINS), timeout: 60 });
                        v
                    }
                    Region::Surface => {
                        let mut v = vec![];
                        if w.dist(3231, 3204) > 10 {
                            // webwalk first: its danger layer knows the Draynor jail guard (npc 917, aggressive, level 26).
                            // The fixed routes (draynor_bank_to_bob passes 3127,3251, spawn_to_draynor_bank 3134,3254)
                            // cut through his wander box: Fen Beryl and Nia Fluorite (10 hp) died there 15 min apart,
                            // 2026-11-22. The routes stay as the fallback while the service is unreachable.
                            if let Some(t) = travel_to(w, rt, (3231, 3204), 2, "Bob's Axes") { return t; }
                            if on_route(rt, "draynor_bank_to_bob", w, 25) { v.push(Action::Route("draynor_bank_to_bob".into())); }
                            else if w.dist(3210, 3246) <= 25 { v.push(Action::Route("general_store_to_bob".into())); }
                            // anywhere else (e.g. Varrock, ~200 tiles: past the server's 104-tile pathfinding): tower → store → Bob
                            else {
                                if !on_route(rt, "tower_to_general_store", w, 25) { v.extend(to_tower(w, rt)); }
                                v.push(Action::Route("tower_to_general_store".into()));
                                v.push(Action::Route("general_store_to_bob".into()));
                            }
                        }
                        v.push(Action::Shop { npc: NPC_BOB, sell: vec![], buy: Some((BRONZE_PICKAXE, 0)), until: Cond::Has(BRONZE_PICKAXE), timeout: 60 });
                        v
                    }
                    _ => vec![],
                };
            }
            // quest done: rcarmy makes a Runner a Miner or BankFerry once it holds no essence (the old deliver-to-the-
            // crafter loop, haulers and the ferry were deleted 2026-11-21: the bank pipeline replaced them)
            if m.stage == stage::DONE && w.inv.count(ESSENCE) > 0 && !in_trade(w) {
                return vec![Action::Drop { keep: vec![BRONZE_PICKAXE, site().talisman, COINS] }];
            }
            vec![]
        }
    }
}

fn mine_plan(w: &World, keep: usize, portal_until: Cond) -> Vec<Action> {
    let junk = w.inv.slots.iter().flatten().any(|(o, _)| ![BRONZE_PICKAXE, AIR_TALISMAN, ESSENCE, AIR_RUNE, COINS].contains(o));
    // a spare pickaxe in the pack next to the wielded one: Ula Marble and Bauxite (the only two with both, of 164 accounts)
    // swung at the essence rock for hours with no yield while 60 miners beside them filled up (2026-11-21)
    let spare_pick = w.worn.count(BRONZE_PICKAXE) > 0 && w.inv.count(BRONZE_PICKAXE) > 0;
    if spare_pick { vec![Action::Drop { keep: vec![AIR_TALISMAN, ESSENCE, AIR_RUNE, COINS] }] }
    else if junk { vec![Action::Drop { keep: vec![BRONZE_PICKAXE, AIR_TALISMAN, ESSENCE, AIR_RUNE, COINS] }] }
    else if w.free_slots() > keep {
        let r = nearest(&ESSENCE_ROCKS, w);
        vec![Action::OpLoc { op: 1, id: LOC_ESSENCE_ROCK, x: r.0, z: r.1, until: Cond::Any(vec![Cond::FreeAtMost(keep), Cond::Msg("too full")]), timeout: 300, resend: 30 }]
    } else { let p = nearest(&MINE_PORTALS, w); vec![op_loc(1, (LOC_MINE_PORTAL, p.0, p.1), portal_until, 40)] }
}

fn to_varrock_bank(w: &World, rt: &Routes) -> Vec<Action> {
    if w.dist(VAR_BANK.0, VAR_BANK.1) <= 3 { return vec![]; }
    if let Some(v) = travel_to(w, rt, VAR_BANK, 1, "the Varrock east bank") { return v; }
    if w.dist(AUBURY_AREA.0, AUBURY_AREA.1) <= 25 { return vec![Action::Route("aubury_to_varrock_bank".into())]; }
    let s = site();
    if w.dist(s.bank.0, s.bank.1) <= 30 || on_route(rt, s.bank_to_varrock, w, 25) { return vec![Action::Route(s.bank_to_varrock.into())]; }
    if w.dist(FAL_BANK.0, FAL_BANK.1) <= 30 || on_route(rt, "falador_bank_to_varrock_bank", w, 25) { return vec![Action::Route("falador_bank_to_varrock_bank".into())]; }
    let mut v = vec![];
    if !on_route(rt, "tower_to_varrock_bank", w, 25) { v.extend(to_tower(w, rt)); }
    v.push(Action::Route("tower_to_varrock_bank".into()));
    v
}

/// to the current site's ferry bank (Falador east for air, Edgeville for body)
/// A fragile bot far west of the mountain: `to_site_bank`/`to_varrock_bank` return the fare gate's plan (earn a fare, or an empty hold),
/// never a way to `dest`; a `WalkNear(dest)` appended to it is a plain walk across the map that times out for ever (Wyn Shale, Lux Dolomite,
/// Beryl at Yanille, "walk near 3094,3491 timed out", 2026-12-11). The caller returns the plan as it is.
fn fare_gated_far(w: &World, dest: (i32, i32)) -> bool { mountain_fragile(w) && w.dist(dest.0, dest.1) > 100 }

fn to_site_bank(w: &World, rt: &Routes) -> Vec<Action> {
    let s = site();
    if w.dist(s.bank.0, s.bank.1) <= 3 { return vec![]; }
    if let Some(v) = travel_to(w, rt, s.bank, 1, "the ferry bank") { return v; }
    if w.dist(VAR_BANK.0, VAR_BANK.1) <= 30 || on_route(rt, s.varrock_to_bank, w, 25) { return vec![Action::Route(s.varrock_to_bank.into())]; }
    if w.dist(s.outside.0, s.outside.1) <= 25 || on_route(rt, s.exit_to_bank, w, 25) { return vec![Action::Route(s.exit_to_bank.into())]; }
    if std::ptr::eq(s, &site::BODY) {
        // the switch: ferries and couriers at Falador east (or the air ruins) walk over
        let mut v = vec![];
        if w.dist(site::AIR.outside.0, site::AIR.outside.1) <= 25 && !on_route(rt, "falador_bank_to_edgeville_bank", w, 25) { v.push(Action::Route("air_exit_to_falador_bank".into())); }
        else if !(w.dist(FAL_BANK.0, FAL_BANK.1) <= 30 || on_route(rt, "falador_bank_to_edgeville_bank", w, 25)) {
            if !on_route(rt, s.tower_to_bank, w, 25) { v.extend(to_tower(w, rt)); if mountain_fragile(w) { return v; } }
            v.push(Action::Route(s.tower_to_bank.into()));
            return v;
        }
        v.push(Action::Route("falador_bank_to_edgeville_bank".into()));
        return v;
    }
    let mut v = vec![];
    if !on_route(rt, "tower_to_air_ruins", w, 25) { v.extend(to_tower(w, rt)); if mountain_fragile(w) { return v; } }
    v.push(Action::Route("tower_to_air_ruins".into()));
    v.push(Action::Route("air_exit_to_falador_bank".into()));
    v
}

/// to the current site's ruins (ends at the exit-portal landing, `site().outside`); empty when already within 25 tiles
fn to_site_ruins(w: &World, rt: &Routes) -> Vec<Action> {
    let s = site();
    if w.dist(s.ruins.1, s.ruins.2) <= 25 { return vec![]; }
    if let Some(v) = travel_to(w, rt, s.outside, 2, "the ruins") { return v; }
    if w.dist(s.bank.0, s.bank.1) <= 30 || on_route(rt, s.bank_to_ruins, w, 25) { return vec![Action::Route(s.bank_to_ruins.into())]; }
    // the switch: the crafter walks from the air ruins straight to the body ruins
    if std::ptr::eq(s, &site::BODY) && (w.dist(site::AIR.outside.0, site::AIR.outside.1) <= 25 || on_route(rt, "air_exit_to_body_ruins", w, 25)) {
        return vec![Action::Route("air_exit_to_body_ruins".into())];
    }
    let mut v = vec![];
    if !on_route(rt, s.tower_to_ruins, w, 25) { v.extend(to_tower(w, rt)); }
    v.push(Action::Route(s.tower_to_ruins.into()));
    v
}


/// runes of every kind the crafter holds (the old site's stack rides along until it is muled)
pub fn runes_held(w: &World) -> u32 { site::RUNES.iter().map(|r| w.inv.count(*r)).sum() }

/// Miner: mine via Aubury → deposit at Varrock east → at MINER_DELIVER, carry the stack as notes to the Falador desk.
/// Off the surface where a non-RC job can end up (a miner recruited mid-teleport into the essence mine, the tower
/// basement, an altar): the way out. None = on the surface (or somewhere else entirely).
pub fn leave_underground(w: &World) -> Option<Vec<Action>> {
    match w.region() {
        Region::Mine => Some(mine_plan(w, 28, Cond::NotRegion(Region::Mine))), // 28: portal out now, mine nothing
        Region::Basement => Some(up_ladder()),
        r if site::of_region(r).is_some() => Some(vec![site::exit_altar(w)]),
        _ => None,
    }
}

fn miner_plan(w: &World, rt: &Routes) -> Vec<Action> {
    match w.region() {
        Region::Mine => mine_plan(w, 0, Cond::NotRegion(Region::Mine)),
        Region::Basement => up_ladder(), // left via Sedridor once: walk over to Varrock
        r if site::of_region(r).is_some() => vec![site::exit_altar(w)],
        Region::Surface if in_trade(w) => vec![],
        Region::Surface => {
            let courier = COURIER_MODE.load(std::sync::atomic::Ordering::Relaxed);
            if w.has(ESSENCE_NOTE) {
                // couriers on duty: miners never walk to Falador (one already close finishes its delivery there)
                let b = site().bank;
                if courier == 0 || w.dist(b.0, b.1) <= 30 {
                    if w.dist(b.0, b.1) <= 3 { return vec![]; } // the session's trade hook hands them over
                    let mut v = to_site_bank(w, rt);
                    if !fare_gated_far(w, b) { v.push(Action::WalkNear(b.0, b.1, 1)); }
                    return v;
                }
                if w.dist(VAR_BANK.0, VAR_BANK.1) > 3 { let mut v = to_varrock_bank(w, rt); if !fare_gated_far(w, VAR_BANK) { v.push(Action::WalkNear(VAR_BANK.0, VAR_BANK.1, 1)); } return v; }
                if courier == 2 { return vec![]; } // the session's trade hook hands them to the Varrock courier
                return vec![Action::BankOps { booth: VAR_BOOTH, ops: vec![BankOp::DepositAll(ESSENCE_NOTE)], timeout: 30 }]; // courier away: bank them
            }
            if w.has(ESSENCE) {
                let mut v = to_varrock_bank(w, rt);
                // everything but the pickaxe goes in: coins, the air talisman (a ferry withdraws its site's talisman
                // when it needs one) and random-event junk each took an essence slot (2026-11-17: 34 of 80 miners
                // carried coins + talisman, 26 essence a trip instead of 28)
                let mut ops: Vec<BankOp> = vec![];
                for (o, _) in w.inv.slots.iter().flatten() {
                    if *o != BRONZE_PICKAXE && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
                }
                if courier != 1 { ops.push(BankOp::Withdraw { obj: ESSENCE, got: ESSENCE_NOTE, noted: true, min: DELIVER_MIN.load(std::sync::atomic::Ordering::Relaxed) }); }
                v.push(Action::BankOps { booth: VAR_BOOTH, ops, timeout: 45 });
                return v;
            }
            if crate::webwalk::service::Service::get().is_some() && w.dist(3253, 3401) > 5 {
                return travel_to(w, rt, (3253, 3401), 2, "Aubury").unwrap_or_default();
            }
            if w.dist(AUBURY_AREA.0, AUBURY_AREA.1) <= 25 {
                let mut v = vec![];
                if w.dist(3253, 3401) > 5 { v.push(Action::Route("varrock_bank_to_aubury".into())); }
                v.push(Action::OpNpc { op: 4, ntype: NPC_AUBURY, until: Cond::Region(Region::Mine), timeout: 40 });
                v
            } else { to_varrock_bank(w, rt) }
        }
        _ => vec![],
    }
}

/// BankFerry: Falador east bank → 27 essence → ruins → crafter → back. An empty bank: wait as the miners' desk.
fn bank_ferry_plan(name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    let ess = w.inv.count(ESSENCE);
    let s = site();
    let (bank, booth) = (s.bank, s.booth);
    let to_bank = || { let mut v = to_site_bank(w, rt); if !fare_gated_far(w, bank) { v.push(Action::WalkNear(bank.0, bank.1, 1)); } v };
    match w.region() {
        r if r == s.region => { crate::dispatch::arrived(name); if full_load(w) || in_trade(w) { vec![] } else { vec![site::exit_altar(w)] } }
        r if site::of_region(r).is_some() => if in_trade(w) { vec![] } else { vec![site::exit_altar(w)] },
        Region::Mine => { let p = nearest(&MINE_PORTALS, w); vec![op_loc(1, (LOC_MINE_PORTAL, p.0, p.1), Cond::NotRegion(Region::Mine), 40)] }
        Region::Basement => up_ladder(),
        Region::Surface if in_trade(w) => vec![],
        Region::Surface => {
            let near_bank = w.dist(bank.0, bank.1) <= 3;
            let stock = if w.bank_seen { Some(w.bank.count(ESSENCE)) } else { None };
            let keep = vec![AIR_TALISMAN, BODY_TALISMAN, ESSENCE, ESSENCE_NOTE, AIR_RUNE, BODY_RUNE, COINS, CERT_BODY_TALISMAN];
            if w.inv.slots.iter().flatten().any(|(o, _)| !keep.contains(o)) { return vec![Action::Drop { keep }]; }
            // a staged body talisman (docs/BODY.md) goes straight into the bank: it waits there for the switch.
            // (banks are per account, not per booth: what was staged at Falador east is there at Edgeville too)
            let other_tal: Vec<u16> = site::TALISMANS.into_iter().filter(|t| *t != s.talisman).collect();
            if (w.has(CERT_BODY_TALISMAN) || other_tal.iter().any(|t| w.has(*t))) && w.has(s.talisman) && !in_trade(w) {
                if !near_bank { return to_bank(); }
                let mut ops = vec![BankOp::DepositAll(CERT_BODY_TALISMAN)];
                ops.extend(other_tal.iter().map(|t| BankOp::DepositAll(*t)));
                return vec![Action::BankOps { booth, ops, timeout: 30 }];
            }
            // the switch: no talisman for this site yet → bank the other one, take the staged one (the demotion check
            // in rcarmy.rs turns us into a miner if the bank has none)
            if !w.has(s.talisman) && !in_trade(w) {
                if !near_bank { return to_bank(); }
                // a ferry with nothing to swap and an empty bank: nothing to do here (rcarmy makes it a Miner)
                if w.bank_seen && w.bank.count(s.talisman) == 0 && !w.has(CERT_BODY_TALISMAN) && !other_tal.iter().any(|t| w.has(*t)) { return vec![]; }
                let mut ops = vec![BankOp::DepositAll(CERT_BODY_TALISMAN)];
                ops.extend(other_tal.iter().map(|t| BankOp::DepositAll(*t)));
                ops.extend(site::RUNES.iter().map(|r| BankOp::DepositAll(*r)));
                ops.push(BankOp::WithdrawOne(s.talisman));
                return vec![Action::BankOps { booth, ops, timeout: 45 }];
            }
            // the mule is at the bank (mule.rs): hand it what we carry instead of banking it, and empty our bank's stock once
            if ess == 0 && !in_trade(w) && crate::mule::here() && near_bank {
                if crate::mule::offered(&w.inv) > 0 { return vec![]; } // bank_ferry_tick trades it to the mule
                if w.bank_seen && crate::mule::offered(&w.bank) >= crate::mule::MIN_LOAD as u64 {
                    let ops = crate::mule::ITEMS.iter().map(|o| BankOp::Withdraw { obj: *o, got: *o, noted: false, min: 1 }).collect();
                    return vec![Action::BankOps { booth, ops, timeout: 45 }];
                }
            }
            if site::RUNES.iter().any(|r| w.has(*r)) && ess == 0 {
                if !near_bank { return to_bank(); }
                return vec![Action::BankOps { booth, ops: site::RUNES.iter().map(|r| BankOp::DepositAll(*r)).collect(), timeout: 30 }];
            }
            if ess == 0 && near_bank { crate::dispatch::cancel(name); }
            // the chosen spare giver (talisman_return_tick) takes a second talisman out of its bank; it hands it on at the ruins
            if ess == 0 && near_bank && is_spare_giver(name) && w.inv.count(s.talisman) == 1 && w.bank_seen && w.bank.count(s.talisman) > 0 {
                return vec![Action::BankOps { booth, ops: vec![BankOp::WithdrawN { obj: s.talisman, n: 2 }], timeout: 30 }];
            }
            if w.has(ESSENCE_NOTE) {
                if !near_bank { return to_bank(); }
                let mut ops = vec![BankOp::DepositAll(ESSENCE_NOTE)];
                if w.has(COINS) { ops.push(BankOp::DepositAll(COINS)); }
                ops.push(BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 });
                return vec![Action::BankOps { booth, ops, timeout: 45 }];
            }
            // (a full inventory is a full load: a spare talisman, e.g. one passed back after a rescue, leaves room for 26)
            if full_load(w) {
                // just-in-time (swarm::dispatch, user 2026-11-17): a loaded ferry at the bank leaves only when the
                // crafter will need its load; away from the bank it is already on its way
                if near_bank && !crate::dispatch::may_go(name) { return vec![]; }
                // (the loaded walk is ~113 tiles; a ferry far off it, e.g. stranded by a random event, is no committed load)
                if !near_bank && w.dist(bank.0, bank.1) <= 150 { crate::dispatch::on_the_way(name); }
                // the whole loaded trip on one timeline, the talisman on the ruins included (webwalk ruins transports):
                // the op goes out on the frame the walk ends, no stillness wait (user 2026-11-18)
                if let Some(v) = travel_to(w, rt, s.crafter_spot, 10, "the altar") { return v; }
                let mut v = to_site_ruins(w, rt);
                v.push(site::enter_ruins());
                return v;
            }
            if near_bank {
                // (a coin stack would take the 28th slot: 26-essence partials, which never leave)
                if w.has(COINS) { vec![Action::BankOps { booth, ops: vec![BankOp::DepositAll(COINS)], timeout: 30 }] }
                else if stock != Some(0) { vec![Action::BankOps { booth, ops: vec![BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 }], timeout: 45 }] }
                else { vec![] } // bank_ferry_tick: hold the miners' desk until notes arrive
            } else { to_bank() }
        }
        _ => vec![],
    }
}

/// BankFerry role loop: trade the crafter inside; hold the Falador desk while our bank is empty.
/// a ferry keeps taking deliveries while miners wait, until its bank holds this much essence (then another takes over)
const BANK_DESK_MAX: u32 = 2000;

pub fn bank_ferry_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, tr: &mut TradeCtl) {
    // (ess: see full_load)
    // waiting for notes: bank empty and less than a full load (a partial load waits here to be topped up)
    // ...or miners are waiting with notes and this ferry's bank isn't full yet. (Only "bank empty" stalled the
    // pipeline: ferries with stock never took deliveries, and 84 miners stood at the desk holding ~23k essence.)
    // a desk needs a free slot for the notes (Geode029 held it with 28 slots used: every delivery bounced)
    let bank = site().bank;
    // the mule's partner: carrying runes/coins (or mid-trade with it) at the bank, never while holding the miners' desk
    let to_mule = w.region() == Region::Surface && w.dist(bank.0, bank.1) <= 4 && w.inv.count(ESSENCE) == 0 && {
        let s = sh.lock();
        s.bank_owner.as_deref() != Some(name) && ((crate::mule::here() && crate::mule::offered(&w.inv) > 0) || ((in_trade(w) || tc.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3))) && s.mule_q.current.as_deref() == Some(name)))
    };
    let at_bank = !to_mule && w.region() == Region::Surface && w.dist(bank.0, bank.1) <= 4 && w.has(site().talisman) && !w.has(ESSENCE_NOTE) && !full_load(w) && w.bank_seen && w.free_slots() >= 1;
    let miners_waiting = at_bank && {
        let s = sh.lock();
        s.roster.iter().filter(|m| m.job == Job::Miner && !m.retired).filter_map(|m| s.live.get(&m.name))
            .any(|l| l.online && l.region == "Surface" && l.inv.iter().any(|(o, _)| *o == ESSENCE_NOTE)
                && l.pos.is_some_and(|(x, z, _)| (x - bank.0).abs().max((z - bank.1).abs()) <= 4))
    };
    // the Falador courier, holding notes, deals them out a chunk at a time: only to ferries short of a chunk
    let courier_waiting = at_bank && { let s = sh.lock(); s.fal_courier.as_ref().and_then(|c| s.live.get(c)).is_some_and(|l| l.online
        && l.inv.iter().any(|(o, n)| *o == ESSENCE_NOTE && *n > 0) && l.pos.is_some_and(|(x, z, _)| (x - bank.0).abs().max((z - bank.1).abs()) <= 4)) };
    let idle_at_bank = at_bank && (w.bank.count(ESSENCE) == 0 || (miners_waiting && w.bank.count(ESSENCE) < BANK_DESK_MAX)
        || (courier_waiting && w.bank.count(ESSENCE) < COURIER_CHUNK));
    {
        let mut s = sh.lock();
        if s.bank_owner.as_deref() == Some(name) && s.bank_q.current.is_none() && !in_trade(w) && (exec.busy() || !idle_at_bank) { s.bank_owner = None; }
        // the owner never plans (rcarmy.rs `rescuing`), so an owner pulled off the bank (a random event) stood there for
        // good while its partner stayed current: no ferry took notes, the Edgeville courier kept its 2.6k, and the
        // Varrock courier never set off (it held 117k notes, Runelord at 5k xp/h for an hour, 2026-11-20). Off the bank
        // and out of a trade: give the desk up, partner and all
        // holding notes between trades (a courier's 270-note chunk just landed and the courier was re-picked at once, so
        // `current` was never none): the owner never plans, so it never banked them, `at_bank` stayed false and no
        // desk tick answered the partner's requests; 8-10 ferries stood idle for 8+ min (2026-11-25). Give the desk up.
        if s.bank_owner.as_deref() == Some(name) && w.has(ESSENCE_NOTE) && !in_trade(w) && !tc.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            let partner = s.bank_q.current.take();
            s.bank_owner = None;
            s.event(format!("{name}: holding {} notes with the miners' desk (partner {partner:?}); releasing it to bank them", w.inv.count(ESSENCE_NOTE)));
        }
        // the owner pinned to a partner with no desk_tick running: `desk_tick` is reached only while `idle_at_bank` (at_bank needs
        // dist <= 4), and the release below only at dist > 6. An owner pushed to 5-6 tiles (Azurite at 3089,3490, 2026-12-10) kept
        // `current` = the Falador courier (3.98M notes) for 60 min: no trade, no timeout, Runelord starved until the 180 s watchdog.
        // A live desk re-stamps `since` every think of a trade and times out at 12 s, so a pick older than 20 s outside a trade is dead.
        if s.bank_owner.as_deref() == Some(name) && s.bank_q.current.is_some() && !in_trade(w) && !tc.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3))
            && s.bank_q.since.is_some_and(|t| t.elapsed() > Duration::from_secs(20)) {
            let partner = s.bank_q.current.take();
            s.bank_owner = None;
            s.event(format!("{name}: bank desk pinned to {partner:?} for 20 s with no trade (at {:?}, idle_at_bank {idle_at_bank}, at_bank {at_bank}); releasing it", w.pos()));
        }
        let off_bank = w.region() != Region::Surface || w.dist(bank.0, bank.1) > 6;
        if s.bank_owner.as_deref() == Some(name) && off_bank && !in_trade(w) && !tc.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            let partner = s.bank_q.current.take();
            s.bank_owner = None;
            s.event(format!("{name}: off the bank at {:?} holding the miners' desk (partner {partner:?}); releasing it", w.pos()));
        }
    }
    if exec.busy() {
        // a plan took us over inside the altar (a random event's flee or maze walk, a plant pick): our queue spot is
        // dead, and the crafter would wait 12 s on us (6 desk timeouts in 6 h, ~108 ticks, 2026-12-12)
        if w.region() == site().region && !in_trade(w) && !tr.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) { release_crafter_spot(&mut sh.lock(), name); }
        return;
    }
    if to_mule { runner_trade(name, w, out, sh, tc, Desk::Mule); return; }
    match w.region() {
        r if r == site().region => {
            if full_load(w) || in_trade(w) || tr.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) { runner_trade(name, w, out, sh, tr, Desk::Crafter); }
        }
        Region::Surface if idle_at_bank || (in_trade(w) && sh.lock().bank_owner.as_deref() == Some(name)) => {
            let mine = {
                let mut s = sh.lock();
                if s.bank_owner.is_none() { s.bank_owner = Some(name.into()); let why = if w.bank.count(ESSENCE) == 0 { "bank empty" } else { "miners waiting" }; s.event(format!("{name}: {why}; holding the miners' desk")); }
                s.bank_owner.as_deref() == Some(name)
            };
            if mine { desk_tick(w, out, sh, tc, Desk::Bank); }
        }
        _ => {}
    }
}

/// any bank ferry online (set by the sessions each think): a talisman rescue for the crafter is possible
pub static FERRIES_ONLINE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// the crafter holds a borrowed talisman to pass back (set by the crafter's session each think)
pub static TALISMAN_DEBT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The crafter outside without a talisman: receive one (desk) at the ruins.
pub fn crafter_rescue_tick(w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) {
    let o = site().outside;
    if w.region() == Region::Surface && !w.has(site().talisman) && w.dist(o.0, o.1) <= 3 { desk_tick(w, out, sh, tc, Desk::Rescue); }
}

/// Walk to the ruins' outside tile: web walking (a raw WalkNear timed out 6x standing still at 3075,3513 north of
/// Edgeville, 2026-11-23), the plain walk only without map data.
fn walk_outside() -> Action {
    let (x, z) = site().outside;
    if crate::webwalk::service::Service::get().is_some() { Action::Travel(crate::webwalk::render::Goal::near(0, x, z, 1)) } else { Action::WalkNear(x, z, 1) }
}

/// True while the exec's current step is already the walk to the ruins. (A bare `traveling()` was true for the ferry loop's own
/// trip to the Edgeville bank, so the rescuer kept walking away from the ruins: 89 + 83 ticks, 2026-11-24.)
fn heading_outside(exec: &Exec) -> bool { exec.label() == walk_outside().label() }

/// A BankFerry picked as rescuer: walk to the ruins and hand over the talisman. Returns true while rescuing.
pub fn rescuer_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) -> bool {
    let crafter_waiting = {
        let s = sh.lock();
        let c = s.crafter().map(|m| m.name.clone()).unwrap_or_default();
        s.live.get(&c).is_some_and(|l| l.online && l.region == "Surface" && !l.inv.iter().any(|(o, _)| *o == site().talisman))
    };
    let mut s = sh.lock();
    if !crafter_waiting { if s.rescuer.as_deref() == Some(name) { s.rescuer = None; } s.rescuer_benched.clear(); return false; }
    // a rescuer that hasn't delivered in 2 min is stuck (Beryl at the wilderness ditch held the pick for 10+ min on the
    // body switch, 2026-11-16, while 22 ferries waited one portal away): drop it, pick another
    if s.rescuer.as_deref() == Some(name) && s.rescuer_since.is_some_and(|t| t.elapsed() > Duration::from_secs(120)) {
        s.event(format!("{name}: talisman rescue not delivered in 2 min; letting another ferry do it"));
        s.rescuer = None; s.rescuer_benched.push(name.into());
    }
    // pick: the first ferry on the surface near the ruins holding a talisman
    // pick: a ferry on the surface near the ruins; once he has called for help, anyone with a talisman, anywhere
    // (ferries queued inside the altar step out through the portal first)
    // (the altar and the ruins' surroundings first; after another minute, anyone on the surface)
    let help = s.help_since.is_some();
    let help_long = s.help_since.is_some_and(|t| t.elapsed() >= Duration::from_secs(60));
    let eligible = w.has(site().talisman) && !in_trade(w) && match w.region() {
        // (help_long: anywhere a short walk away; WalkNear has no route, so not across the map)
        Region::Surface => w.dist(site().outside.0, site().outside.1) <= if help_long { 80 } else { 40 },
        r if r == site().region => help,
        _ => false,
    };
    if s.rescuer.is_none() && eligible && !s.rescuer_benched.iter().any(|b| b == name) {
        s.rescuer = Some(name.into()); s.rescuer_since = Some(Instant::now()); s.event(format!("{name}: crafter needs a talisman; bringing mine{}", if help { " (help call)" } else { "" }));
    }
    if s.rescuer.as_deref() != Some(name) { return false; }
    drop(s);
    if w.region() == site().region {
        if !in_trade(w) && !exec.label().starts_with(&format!("op1 loc {}", site().portal.0)) { exec.set(vec![site::exit_altar(w)]); }
        return true;
    }
    if w.region() != Region::Surface { return false; }
    if w.dist(site().outside.0, site().outside.1) > 2 && !in_trade(w) {
        if !heading_outside(exec) { exec.set(vec![walk_outside()]); } // drop the ferry loop
        return true;
    }
    // at the ruins: drop whatever the ferry loop had queued (a trip to the bank) so the talisman trade starts now
    if !in_trade(w) && exec.busy() { exec.set(vec![]); }
    if !exec.busy() { runner_trade(name, w, out, sh, tc, Desk::Rescue); }
    true
}

/// Talisman return. The donor (debt holder) waits at the ruins as a desk; a ferry holding two talismans hands one back.
/// Returns true when this bot is busy with it (the caller skips its own planning and loop).
pub fn talisman_return_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) -> bool {
    // Spare talismans arm talisman-less miners as ferries, one at a time, through the return desk (the taker is the "donor").
    // Each rescue whose donor went mining left a spare (Jasper and Juno Peridot held 2 each for hours), and the ferries'
    // banks held 48 more, while ferries were 22 of a 40 target: Runelord 140k → 107k xp/h (2026-11-24).
    if w.region() == Region::Surface && !in_trade(w) {
        let tal = site().talisman;
        let mut s = sh.lock();
        let short = s.talisman_debt.is_none() && s.job_count(Job::BankFerry) < s.ferry_target().min(SPARE_FERRY_CAP);
        let mut g = SPARE_GIVER.lock();
        if g.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(SPARE_GIVER_SECS)) { *g = None; }
        if short && w.inv.count(tal) >= 2 {
            if let Some(m) = spare_talisman_taker(&s) {
                s.event(format!("{name}: spare talisman; {m} takes it at the ruins and ferries"));
                s.talisman_debt = Some((m, Instant::now()));
                if g.as_ref().is_some_and(|(n, _)| n == name) { *g = None; }
            }
        // (picked on the way back, empty-handed: at the bank the plan already runs the notes → essence swap before this tick)
        } else if short && g.is_none() && w.inv.count(tal) == 1 && w.bank_seen && w.bank.count(tal) > 0 && w.inv.count(ESSENCE) == 0
            && spare_talisman_taker(&s).is_some() {
            *g = Some((name.into(), Instant::now()));
            let (n, cap) = (s.job_count(Job::BankFerry), s.ferry_target().min(SPARE_FERRY_CAP));
            s.event(format!("{name}: ferries short ({n} of {cap}); taking a spare talisman out of the bank ({} there)", w.bank.count(tal)));
        }
    }
    let debt = sh.lock().talisman_debt.clone();
    let Some((donor, since)) = debt else { return false };
    if since.elapsed() > Duration::from_secs(300) {
        let mut s = sh.lock();
        if s.talisman_debt.as_ref().is_some_and(|d| d.0 == donor) { s.talisman_debt = None; s.event(format!("{donor}: talisman not returned in 5 min; going mining")); }
        return false;
    }
    // a taker picked on its way into the essence mine lands there (Marble via Aubury: "no path" from 2909,4836, and the
    // talisman-less ferry plan is empty there): step out first
    if donor == name && !w.has(site().talisman) && matches!(w.region(), Region::Mine | Region::Basement) {
        if !exec.busy() { exec.set(if w.region() == Region::Mine { vec![op_loc(1, nearest_portal(w), Cond::NotRegion(Region::Mine), 40)] } else { up_ladder() }); }
        return true;
    }
    if w.region() != Region::Surface { return false; }
    let at_ruins = w.dist(site().outside.0, site().outside.1) <= 2;
    if donor == name {
        if w.has(site().talisman) { return false; }
        if !at_ruins { if !heading_outside(exec) { exec.set(vec![walk_outside()]); } return true; }
        if !exec.busy() { desk_tick(w, out, sh, tc, Desk::Return); }
        return true;
    }
    // (the offer moves the talisman out of the pack: 2 in hand drops to 1 mid-window, and the ferry walked off to the bank)
    if w.inv.count(site().talisman) + w.trade_mine.count(site().talisman) >= 2 {
        // a taker still far off (a miner ~200 tiles away walks ~2 min): keep ferrying until it is close (Juno Peridot and Ren
        // Onyx stood at the ruins with 2 each while Cuprite walked from Varrock, 2026-11-24)
        if !in_trade(w) && !donor_near(&sh.lock()) { return false; }
        if !at_ruins && !in_trade(w) { if !heading_outside(exec) { exec.set(vec![walk_outside()]); } return true; }
        if !exec.busy() { runner_trade(name, w, out, sh, tc, Desk::Return); }
        return true;
    }
    false
}

/// Body ferries for this many done miners: 2 per 3, up to SPARE_FERRY_CAP. One per 2 held the army at 32 ferries (63 miners)
/// below the cap of 35 while the miners mined ~2x what the crafter used (ess_flow 2026-11-25: ~730 vs ~350 a minute), and
/// the crafter's queue ran dry for ~1.7% of ticks. The miners hold their talismans (banked), so the target alone gates it.
pub fn body_ferry_target(miners: usize) -> usize { (miners * 2).div_ceil(3).clamp(3, SPARE_FERRY_CAP) }

/// Spare talismans arm new ferries up to this many: the 8-tick cycle takes ~20k essence/h, ~31 ferries at ~640/h each
/// (30 ferries made 140k xp/h with a trade queue of ~1.5, 2026-11-23). 32 left ~5% idle ticks between 8-tick trades
/// (single 1-tick slips and a few 10-30 tick gaps, 2026-11-25): 35 gave the headroom (35 x 640 = 22.4k vs 20.2k ess/h needed).
/// The 7-tick cycle (blind craft, 2026-12-01) takes 23.1k/h, and at 8 ticks the dispatch already had only ~2 loaded ferries
/// left at the bank with 5 of 35 stranded west of the mountain: 45 (28.8k/h, ~25k with five stranded). At 45, 92% of 7-tick
/// cycles were exact and the rest waited 3-27 ticks for a partner with ~2 loaded ferries at the bank (xph10 160.8k): 50.
pub const SPARE_FERRY_CAP: usize = 50;
/// the ferry fetching a spare talisman out of its bank (one at a time; dropped after SPARE_GIVER_SECS)
pub static SPARE_GIVER: Mutex<Option<(String, Instant)>> = Mutex::new(None);
const SPARE_GIVER_SECS: u64 = 180;
fn is_spare_giver(name: &str) -> bool { SPARE_GIVER.lock().as_ref().is_some_and(|(n, _)| n == name) }

/// The debt holder (talisman donor or spare taker) is on the surface within DONOR_NEAR tiles of the ruins: givers go there now.
pub fn donor_near(s: &Shared) -> bool {
    let (ox, oz) = site().outside;
    s.talisman_debt.as_ref().and_then(|(d, _)| s.live.get(d)).is_some_and(|l| l.region == "Surface" && l.pos.is_some_and(|(x, z, _)| (x - ox).abs().max((z - oz).abs()) <= DONOR_NEAR))
}
const DONOR_NEAR: i32 = 40;

/// Who takes a spare talisman: an online, empty-handed, talisman-less Miner (quest done) on the surface, nearest the ruins.
pub fn spare_talisman_taker(s: &Shared) -> Option<String> {
    let (ox, oz) = site().outside;
    s.roster.iter().filter(|m| m.job == Job::Miner && m.stage == stage::DONE && !m.retired)
        .filter_map(|m| s.live.get(&m.name).map(|l| (m, l)))
        .filter(|(_, l)| l.online && l.region == "Surface" && !l.inv.iter().any(|(o, _)| *o == site().talisman || *o == ESSENCE))
        .filter_map(|(m, l)| l.pos.map(|(x, z, _)| ((x - ox).abs().max((z - oz).abs()), m.name.clone())))
        .min().map(|(_, n)| n)
}

/// set once at startup from routes.json "_altar_queue"
pub static ALTAR_QUEUE: std::sync::OnceLock<Vec<(i32, i32)>> = std::sync::OnceLock::new();
/// routes.json "_altar_queue_body": the same spiral around the Body Altar (docs/BODY.md)
pub static ALTAR_QUEUE_BODY: std::sync::OnceLock<Vec<(i32, i32)>> = std::sync::OnceLock::new();
fn altar_queue() -> Option<&'static Vec<(i32, i32)>> { if std::ptr::eq(site(), &site::BODY) { ALTAR_QUEUE_BODY.get() } else { ALTAR_QUEUE.get() } }



pub fn in_trade(w: &World) -> bool { matches!(w.main_if, Some(IF_TRADEMAIN) | Some(IF_TRADECONFIRM)) }

fn sedridor_talk(choices: Vec<&'static str>, until: Cond) -> Vec<Action> {
    vec![
        Action::Route("basement_to_sedridor".into()),
        Action::OpNpc { op: 1, ntype: NPC_SEDRIDOR, until: Cond::ChatOpen, timeout: 30 },
        Action::Dialog { choices, until, timeout: 240 },
    ]
}

/// some interface text the server set (mesbox, chatnpc, options) contains `needle`
fn text_has(w: &World, needle: &str) -> bool { w.text_has(needle) }

/// Advance the persisted quest stage from what the bot now holds/where it is.
pub fn update_stage(m: &Member, w: &World) -> Option<u8> {
    let s = m.stage;
    if m.job == Job::Duelist {
        return (s == stage::TUTORIAL && w.region() != Region::TutorialIsland && w.region() != Region::Unknown).then_some(stage::DONE);
    }
    // the server says the quest isn't done (varp lost or never set: Ivo Azurite looped 3000x on Aubury's op4, 2026-12-09):
    // learn it from the chat line, not the varp, and do the quest again from the Duke
    if s == stage::DONE {
        let last = |pat: &str| w.recent.iter().rposition(|(_, m)| m.contains(pat));
        if let Some(i) = last("You need to have completed the Rune Mysteries Quest") {
            if last("Quest complete").map_or(true, |j| j < i) { return Some(stage::DUKE); }
        }
    }
    let next = match s {
        stage::TUTORIAL if w.region() != Region::TutorialIsland && w.region() != Region::Unknown => stage::DUKE,
        stage::DUKE if w.has(AIR_TALISMAN) => stage::SEDRIDOR1,
        stage::SEDRIDOR1 if w.has(RESEARCH_PACKAGE) => stage::AUBURY,
        // the server's varp is already 5 (Aubury gave the notes; the final hand-in was lost with a stale save, Ivo Azurite
        // 2026-12-09): Sedridor opens head_wizard_notes ("May I have his notes then?") instead of the package talk, so the
        // package choices never match. Go on as a bot holding the notes: Aubury re-gives them, then Sedridor completes.
        stage::SEDRIDOR1 | stage::AUBURY if !w.has(RESEARCH_PACKAGE) && text_has(w, "May I have his notes then?") => stage::SEDRIDOR2,
        stage::AUBURY if w.has(RESEARCH_NOTES) => stage::SEDRIDOR2,
        // Aubury takes the package in one conversation and hands over the notes on the *next* one. Advance on his own
        // mesbox (aubury.rs2 @aubury_package, varp 3 → 4), never on position: a bot that lost the package and walked to
        // Aubury was promoted, then looped on his rune shop (Shale, 2026-11-17). The varp itself isn't transmitted.
        stage::AUBURY if !w.has(RESEARCH_PACKAGE) && w.chat.is_some() && w.dist(3253, 3402) <= 12 && text_has(w, "You hand Aubury the research package") => stage::SEDRIDOR2,
        // done on Sedridor's mesbox (sedridor.rs2 @head_wizard_notes), not on "holds an air talisman": a rescue desk's
        // talisman marked Edda Opalis done at varp 4
        stage::SEDRIDOR2 if !w.has(RESEARCH_NOTES) && text_has(w, "You hand the head wizard the research notes") => stage::DONE,
        // self-heal: at SEDRIDOR2 without notes, Aubury only opens his rune shop at varp 3 (package lost, never given):
        // back a step, and sedridor.rs2 re-gives the package
        stage::SEDRIDOR2 if !w.has(RESEARCH_NOTES) && w.main_if == Some(IF_SHOP) && w.dist(3253, 3402) <= 12 => stage::AUBURY,
        _ => s,
    };
    (next != s).then_some(next)
}

// ---------------------------------------------------------------------------------------------------------------
// Trade loop (both sides). The worker requests first; the crafter answers with its own OPPLAYER4, which opens the
// trade (trade.rs2 [opplayer4,_]). Worker offers all essence (INV_BUTTON4), both accept twice.

/// One per trading role (a ferry has two: its desk at the ruins, and its turn at the crafter's desk).
#[derive(Default)]
pub struct TradeCtl { last: Option<Instant>, accepted_main: bool, accepted_confirm: bool, ess_before: u32, answered: Option<Instant>, req_seq: u64,
    /// it's our turn at the desk (reset when the turn starts: the first request goes out immediately)
    turn: bool, offered: Option<Instant>, moved: Option<Instant>,
    /// giver at the crafter desk: when we sent our request
    requested: Option<Instant>,
    /// offer-X pressed: the count-dialog seq at that moment (answer the next dialog)
    x_seq: Option<u64>,
    /// ...and the count it answers (the courier's chunk: COURIER_CHUNK for a ferry, crafter2::CHUNK for crafter 2)
    x_n: u32,
    /// desk: accepted with the partner's offer visible (vs a blind accept at window open)
    offer_acc: bool,
    /// mule desk: the partner's offer (stack total) we last accepted
    other_sig: u64,
    /// last time a trade window was open: a runner whose essence sits in the offer must not plan an exit
    pub seen: Option<Instant>,
    /// giver at the crafter desk: our frame when we accepted the main screen, and whether the blind confirm went out
    f_accept: Option<u64>, blind_conf: bool,
    /// crafter desk: our frame when we sent the blind accept at window open (the blind craft's proof of read order)
    blind_at: Option<u64> }

impl TradeCtl {
    fn due(&self, ms: u64) -> bool { self.last.map(|t| t.elapsed() >= Duration::from_millis(ms)).unwrap_or(true) }
}

/// Give up `name`'s place at the crafter desk (queued or current) with no window open: its bot is busy elsewhere.
pub fn release_crafter_spot(s: &mut Shared, name: &str) -> bool {
    let q = s.desk(Desk::Crafter);
    let was_cur = q.current.as_deref() == Some(name);
    let was_q = q.queue.iter().any(|n| n == name);
    if was_cur { q.current = None; }
    q.queue.retain(|n| n != name);
    if was_cur || was_q { s.event(format!("Crafter desk: {name} is busy in an event; dropping its spot{}", if was_cur { " (was current)" } else { "" })); }
    was_cur || was_q
}

pub fn runner_trade(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, desk: Desk) {
    let mut s = sh.lock();
    let q = s.desk(desk);
    // only queue with something to hand over (right after our trade the role loop still calls us for a few seconds:
    // re-queueing empty-handed would make the desk wait 12 s on a partner who never asks)
    // the crafter only ever gets full loads (one trade = one craft = 27 essence)
    let holding = if desk == Desk::Crafter { full_load(w) } else if desk == Desk::Mule { crate::mule::offered(&w.inv) > 0 } else { w.inv.count(desk_item(desk)) >= 1 };
    if holding && !q.queue.contains(&name.to_string()) && q.current.as_deref() != Some(name) { q.queue.push_back(name.into()); }
    if q.current.as_deref() != Some(name) {
        tc.turn = false;
        // wait in line around the altar: queue position k stands on tile k+1 (tile 0, next to the crafter, is the
        // current partner's), so the next in line is always the closest
        if desk == Desk::Crafter && holding && !in_trade(w) {
            if let (Some(k), Some(tiles)) = (q.queue.iter().position(|n| n == name), altar_queue()) {
                if let Some(&(x, z)) = tiles.get((k + 1).min(tiles.len().saturating_sub(1))) {
                    if w.dist(x, z) > 0 && tc.moved.is_none_or(|t| t.elapsed() > Duration::from_millis(1200)) { out.move_click(x, z, false); tc.moved = Some(Instant::now()); }
                }
            }
        }
        return;
    }
    if !tc.turn { *tc = TradeCtl { turn: true, seen: tc.seen, req_seq: w.msg_seq.saturating_sub(3), ..Default::default() }; } // our turn: request right away
    let owner = s.desk_owner(desk).unwrap_or_default();
    let Some(main_pid) = s.live.get(&owner).and_then(|l| l.pid) else { return };
    // the crafter's free slots: 28 minus its talisman and rune stack (offer-all, then take back the surplus in the same tick)
    let chunk = desk == Desk::Bank && s.roster.iter().any(|m| m.name == name && m.job == Job::Courier);
    let chunk_n = if s.roster.iter().any(|m| m.name == owner && matches!(m.job, Job::Crafter2 | Job::Feeder | Job::Altar)) { crate::altar::CHUNK } else { COURIER_CHUNK };
    let fits = if desk == Desk::Crafter { s.live.get(&owner).map(|l| 28u32.saturating_sub(l.inv.len() as u32)).unwrap_or(27) } else { u32::MAX };
    drop(s);
    let dbg = |s: &str| sh.lock().event(format!("{name}: {s} (main_if {:?} side {:?} chat {:?} mine_ess {} other_ess {})", w.main_if, w.side_if, w.chat, w.trade_mine.count(ESSENCE), w.trade_other.count(ESSENCE)));
    match w.main_if {
        // react on the first think after the window changes (offer, accept and confirm can each land on the next tick)
        Some(IF_TRADEMAIN) => {
            tc.seen = Some(Instant::now());
            if desk == Desk::Crafter { tt(sh, "g.open"); }
            let item = desk_item(desk);
            // the mule: every stack we hold (runes, coins) in one batch, then accept once all of them show in our offer
            let pending: Vec<u16> = if desk == Desk::Mule { crate::mule::ITEMS.iter().copied().filter(|o| w.inv.count(*o) > 0).collect() } else { vec![] };
            if desk == Desk::Mule {
                if !pending.is_empty() {
                    if tc.offered.is_none_or(|t| t.elapsed() > Duration::from_millis(1800)) {
                        for o in &pending { if let Some(slot) = w.inv.first_slot(*o) { out.trade_offer_all(*o, slot); } }
                        tc.offered = Some(Instant::now()); tc.last = tc.offered; dbg(&format!("offer-all {pending:?}"));
                    }
                } else if !tc.accepted_main || tc.due(3000) { out.if_button(COM_TRADEMAIN_ACCEPT); tc.accepted_main = true; tc.last = Some(Instant::now()); dbg("accept"); }
            }
            else if w.trade_mine.count(item) == 0 {
                if tc.offered.is_none_or(|t| t.elapsed() > Duration::from_millis(1800)) { if let Some(slot) = w.inv.first_slot(item) {
                    if desk == Desk::Return { out.inv_button(1, item, slot, COM_TRADESIDE_INV); } // one each
                    else if chunk && w.inv.count(item) > chunk_n { out.inv_button(5, item, slot, COM_TRADESIDE_INV); tc.x_seq = Some(w.count_dialog_seq); tc.x_n = chunk_n; } // offer-X: answered below
                    else { out.trade_offer_all(item, slot); if desk == Desk::Crafter { tt(sh, "g.offer"); } }
                    // trademain:inv inv_button1 = remove 1 (trade.rs2 @removefromtrade); same tick as the offer
                    for k in 0..w.inv.count(item).saturating_sub(fits).min(27) { out.inv_button(1, item, k as usize, COM_TRADEMAIN_INV); } /* essence does not stack: one per trade slot */ tc.offered = Some(Instant::now()); tc.last = tc.offered; dbg(&format!("offer-all slot {slot}"));
                    // crafter desk: accept in the same packet batch (read after the offer in the same tick): with the crafter's
                    // accept-at-open, the confirm screen can open the very tick after the window did
                    if desk == Desk::Crafter && tc.x_seq.is_none() { out.if_button(COM_TRADEMAIN_ACCEPT); tc.accepted_main = true; tc.f_accept = Some(w.frames); tc.other_sig = offer_sig(&w.trade_other); tt(sh, "g.accept"); }
                } }
            }
            // the crafter changed his offer (a rune stack or a talisman for us): that reset our accept, so accept again at once
            // (the 3 s re-accept cost every mule hand-over 5 ticks)
            else if desk == Desk::Crafter && tc.accepted_main && offer_sig(&w.trade_other) != tc.other_sig {
                out.if_button(COM_TRADEMAIN_ACCEPT); tc.other_sig = offer_sig(&w.trade_other); tc.f_accept = Some(w.frames); tc.blind_conf = false; tc.last = Some(Instant::now()); dbg("accept (crafter's offer changed)"); tt(sh, "g.reaccept");
            }
            else if !tc.accepted_main || tc.due(3000) { out.if_button(COM_TRADEMAIN_ACCEPT); tc.accepted_main = true; tc.last = Some(Instant::now()); if desk == Desk::Crafter { tc.f_accept = Some(w.frames); tc.other_sig = offer_sig(&w.trade_other); } dbg("accept"); if desk == Desk::Crafter { tt(sh, "g.accept"); } }
            // Still on the main screen the frame after our accept: the crafter's packets were read before ours (login order),
            // our offer reset his blind accept, and he accepts again plus a blind confirm in one batch on this frame. Send our
            // confirm now: read after his accept in the same tick, the confirm screen is already open and the trade completes
            // (close 2t instead of 3t). Read before it (other order) the server drops a button on a screen that isn't
            // open (IfButtonHandler: not visible), and the confirm screen path below confirms as usual. One packet, once.
            else if desk == Desk::Crafter && !tc.blind_conf && tc.f_accept.is_some_and(|f| w.frames > f) {
                out.if_button(COM_TRADECONFIRM_ACCEPT); tc.blind_conf = true; tt(sh, "g.blindconf");
            }
            // offer-X: the server asked "Enter amount" (P_COUNTDIALOG) since we pressed it
            if let Some(seq) = tc.x_seq { if w.count_dialog_seq > seq { out.resume_count(tc.x_n as i32); tc.x_seq = None; dbg(&format!("offer-X {}", tc.x_n)); } }
        }
        Some(IF_TRADECONFIRM) => { tc.seen = Some(Instant::now()); if !tc.accepted_confirm || tc.due(3000) { out.if_button(COM_TRADECONFIRM_ACCEPT); tc.accepted_confirm = true; tc.last = Some(Instant::now()); dbg("confirm"); if desk == Desk::Crafter { tt(sh, "g.confirm"); } } }
        other => {
            if other.is_some() && tc.due(3000) { dbg("unexpected interface open"); }
            tc.accepted_main = false; tc.accepted_confirm = false; tc.offered = None; tc.f_accept = None; tc.blind_conf = false;
            // Strict handshake: exactly one op per side. We request once and wait; the desk answers once (we're adjacent
            // by then, so its op fires instantly). A second pending op on either side makes that player walk to the
            // other *after* the window opened, which closes it ("Other player declined trade").
            if desk == Desk::Crafter {
                // The giver asks; the crafter answers once without moving. So: stand on queue tile 0 (next to the
                // crafter) first, ask only once the crafter's craft delay is over (p_delay(3): a delayed player can't
                // accept), and re-ask only without the server's "Sending trade offer..." receipt (a second op in flight
                // kills the trade at the confirm screen).
                if let Some(&(x, z)) = altar_queue().and_then(|t| t.first()) {
                    if w.dist(x, z) > 0 {
                        if tc.moved.is_none_or(|t| t.elapsed() > Duration::from_millis(1200)) { out.move_click(x, z, false); tc.moved = Some(Instant::now()); }
                        return;
                    }
                }
                // craft seen in frame C; p_delay(3) frees the crafter during tick C+4's player loop, and ops sent while it is
                // delayed are dropped: send on frame C+4 (≥ 2.1 s after the xp frame) so it is read at C+5
                let last_craft = sh.lock().main.last_craft;
                let (delay_over, on_anim) = giver_delay_over(w, main_pid, last_craft);
                let receipt = w.msg_since(tc.req_seq, "Sending trade offer");
                let bounced = w.msg_since(tc.req_seq, "is busy at the moment");
                let retry = match tc.requested { None => true, Some(t) => if bounced { t.elapsed() > Duration::from_millis(300) } else if receipt { t.elapsed() > Duration::from_secs(8) } else { t.elapsed() > Duration::from_millis(1800) } };
                if bounced { tt(sh, "g.busy"); }
                if delay_over && retry && w.chat.is_none() { out.op_player_trade(main_pid); tc.requested = Some(Instant::now()); tc.req_seq = w.msg_seq; tc.last = tc.requested; tt(sh, if tc.req_seq > 0 && bounced { "g.req2" } else { "g.req" }); if !on_anim { tt(sh, "g.wallclock"); } }
                return;
            }
            if desk == Desk::Mule {
                // answer the mule's "<mule>:tradereq:" once (it asks: an idle mule's open bank bounces our requests as "busy")
                if w.msg_since(tc.req_seq, &format!("{owner}:tradereq:")) && w.chat.is_none() { out.op_player_trade(main_pid); tc.last = Some(Instant::now()); tc.req_seq = w.msg_seq; }
                return;
            }
            let busy = w.msg_since(tc.req_seq, "is busy at the moment"); // desk was mid-craft: retry soon
            if busy && desk == Desk::Crafter && tc.due(1200) { let mut s = sh.lock(); s.crafter_busy_hits.push_back(Instant::now()); if s.crafter_busy_hits.len() > 50 { s.crafter_busy_hits.pop_front(); } }
            // first request the moment our turn starts; re-request only if nothing opened within 4 s (the desk answers
            // within one think, and we're adjacent by then), or soon after "busy" (the crafter was mid-craft)
            if (tc.due(4000) || (busy && tc.due(1200))) && w.chat.is_none() { out.op_player_trade(main_pid); tc.last = Some(Instant::now()); tc.req_seq = w.msg_seq; }
        }
    }
}

pub fn crafter_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) {
    {
        let mut s = sh.lock();
        // stats for the dashboard
        let xp = w.xp(STAT_RUNECRAFT);
        if xp > 0 {
            if s.main.start_xp.is_none() { s.main.start_xp = Some(xp); s.main.start_epoch = Some(epoch()); }
            if xp > s.main.xp && s.main.xp > 0 {
                if let Some(t) = s.main.ess_landed.take() { let ms = t.elapsed().as_millis() as u32; s.main.craft_lat_ms.push_back(ms); if s.main.craft_lat_ms.len() > 50 { s.main.craft_lat_ms.pop_front(); } }
                s.last_xp_at = Some(Instant::now());
                if let Some(t) = s.help_since.take() { let m = format!("{name}: crafting again after {} s; help call over", t.elapsed().as_secs() + 60); s.event(m.clone()); }
                if s.tt_t0.is_some() && s.tt.iter().all(|(w, _)| *w != "c.xp") { s.tt.push(("c.xp", Instant::now())); }
                if s.main.f_xp.is_none() { s.main.f_xp = Some(w.frames); }
                s.main.last_craft = Some(Instant::now()); s.main.crafts += 1; let d = xp - s.main.xp; let n = site().ess_for_xp(d); /* the site's xp per essence (site.rs xp10) */ s.main.ess_crafted += n as u64; s.ess_flow_add(false, n); }
            s.main.xp = xp;
            s.main.level = w.level(STAT_RUNECRAFT);
            let quiet = s.last_xp_at.get_or_insert_with(Instant::now).elapsed();
            if quiet >= Duration::from_secs(60) && s.help_since.is_none() {
                s.help_since = Some(Instant::now());
                let need = if matches!(w.region(), Region::Maze | Region::MimeStage) { "in a random event" } else if w.region() != site().region && !w.has(site().talisman) { "needs a talisman at the ruins" } else if w.region() == site().region { "no essence arriving" } else { "stuck" };
                let m = format!("{name}: HELP: no xp for 60 s ({need}; {:?} at {:?}, queue {}, exec {})", w.region(), w.pos(), s.trade.queue.len(), exec.describe());
                s.event(m.clone());
                // a stalled desk (current partner gone or wedged) is the commonest in-altar cause: reset it
                if w.region() == site().region { s.trade.current = None; }
            }
            // supply watchdog: 3+ min in the altar with nothing arriving. The Falador hand-off (bank desk, courier
            // roles) wedged for ~20 min on 2026-11-15 and only a hot reload (which rebuilds those in-memory roles)
            // freed it. Log the state for the root cause, then do the same reset: couriers and ferries re-claim.
            if quiet >= Duration::from_secs(180) && w.region() == site().region && s.supply_reset_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(180)) {
                s.supply_reset_at = Some(Instant::now());
                let m = format!("{name}: supply watchdog: no xp for {} s (exec {}); resetting desks (bank_owner {:?}, bank_q cur {:?} q {}, courier_q cur {:?} q {}, fal_courier {:?}, var_owner {:?}, transit {:?})",
                    quiet.as_secs(), exec.describe(), s.bank_owner, s.bank_q.current, s.bank_q.queue.len(), s.courier_q.current, s.courier_q.queue.len(), s.fal_courier, s.var_owner, s.courier_transit);
                s.event(m.clone());
                s.bank_owner = None; s.fal_courier = None; s.var_owner = None; s.courier_transit = None;
                for d in [Desk::Bank, Desk::Courier, Desk::Varrock] { let q = s.desk(d); q.current = None; q.queue.clear(); q.benched.clear(); q.fails_row = 0; }
            }
            let now = epoch();
            if s.main.samples.back().map(|(t, _)| now >= t + 5).unwrap_or(true) {
                s.main.samples.push_back((now, xp)); if s.main.samples.len() > 2000 { s.main.samples.pop_front(); }
                if !s.samples_path.is_empty() {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&s.samples_path) { let _ = writeln!(f, "{now} {xp}"); }
                }
            }
        }
        let held = runes_held(w) + site::RUNES.iter().map(|r| w.trade_mine.count(*r)).sum::<u32>();
        // judge only with no trade window up: during a trade the offered stack can blink out of both inventories for a
        // frame, which counted aborted mules as banked (~2M phantom runes, 2026-11-15)
        if in_trade(w) { s.main.held_prev = s.main.held_prev.max(held); }
        else if held + 1000 < s.main.held_prev && s.main.held_prev > 0 && site::in_altar(w) && !w.in_danger() {
            // the stack left in a trade (mule): count it as banked
            let gone = s.main.held_prev - held;
            s.main.muled += gone as u64;
            let _ = std::fs::write(".tui/rcarmy-muled.txt", s.main.muled.to_string());
            let total = s.main.muled; s.event(format!("{name}: muled {gone} runes (total banked {total})"));
        }
        if !in_trade(w) { s.main.held_prev = held; }
        s.main.runes = held + s.main.muled as u32 + if w.bank_seen { site::RUNES.iter().map(|r| w.bank.count(*r)).sum() } else { 0 };
        s.main.name = name.into();
    }
    let Some(here) = site::of_region(w.region()) else { return };
    if exec.busy() { return; }
    // watchdog 3: runners keep hearing "busy" but we see nothing open: the server has a modal we don't know about
    {
        let mut s = sh.lock();
        while s.crafter_busy_hits.front().is_some_and(|t| t.elapsed() > Duration::from_secs(20)) { s.crafter_busy_hits.pop_front(); }
        if s.crafter_busy_hits.len() >= 6 && s.main.last_craft.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) {
            s.crafter_busy_hits.clear();
            s.event(format!("{name}: watchdog: runners keep hearing 'busy' (main {:?} chat {:?}); closing whatever is open", w.main_if, w.chat));
            drop(s);
            out.resume(); out.close_modal();
            return;
        }
    }
    // craft whatever we hold as soon as no trade window is open
    if !in_trade(w) && w.inv.count(ESSENCE) > 0 {
        exec.set(vec![Action::OpLoc { op: 1, id: here.altar.0, x: here.altar.1, z: here.altar.2, until: Cond::Lacks(ESSENCE), timeout: 20, resend: 3 }]);
        return;
    }
    if !std::ptr::eq(here, site()) { return; } // the old site: plan() walks us out
    // our strange plant, ripe: picked in the tick the next trade request would go out (delay over, no window, not in the
    // window gap); the request follows on the next frame
    let delay_over = sh.lock().main.f_xp.is_none_or(|f| w.frames < f || w.frames >= f + 4);
    let free = delay_over && w.inv.count(ESSENCE) == 0 && w.chat.is_none() && tc.seen.is_none_or(|t| t.elapsed() > Duration::from_millis(1500));
    {
        if let Some(nid) = crafter_plant_due(w, sh, name, free) { out.op_npc(1, nid); { let mut s = sh.lock(); s.main.plant_pick_f = Some(w.frames); s.event(format!("{name}: triffid event: picking strange plant #{nid} in a request tick")); } return; }
    }
    desk_tick(w, out, sh, tc, Desk::Crafter);
}

/// Receiving side of a trade (crafter in the altar, ferry at the ruins): pick the next queued partner who is here,
/// answer their request once, accept both screens.
pub fn desk_tick_pub(w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, desk: Desk) { desk_tick(w, out, sh, tc, desk) }
/// a trade window was up in the last 1.5 s (the frame between two screens shows none)
fn window_gap_now(tc: &TradeCtl) -> bool { tc.seen.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) }
fn desk_tick(w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, desk: Desk) {
    let mut s = sh.lock();
    let here = |l: &Live| match desk {
        Desk::Crafter => l.region == format!("{:?}", site().region),
        Desk::Bank => l.region == "Surface" && l.pos.is_some_and(|(x, z, _)| (x - site().bank.0).abs().max((z - site().bank.1).abs()) <= 4),
        Desk::Rescue | Desk::Return => l.region == "Surface" && l.pos.is_some_and(|(x, z, _)| (x - site().outside.0).abs().max((z - site().outside.1).abs()) <= 4),
        Desk::Varrock => l.region == "Surface" && l.pos.is_some_and(|(x, z, _)| (x - VAR_BANK.0).abs().max((z - VAR_BANK.1).abs()) <= 4),
        Desk::Courier => l.region == "Surface" && l.pos.is_some_and(|(x, z, _)| (x - site().bank.0).abs().max((z - site().bank.1).abs()) <= 4),
        Desk::Mule => l.region == "Surface" && l.pos.is_some_and(|(x, z, _)| (x - site().bank.0).abs().max((z - site().bank.1).abs()) <= 4),
    };
    if s.desk(desk).current.is_none() {
        while let Some(n) = s.desk(desk).queue.pop_front() {
            if s.desk(desk).benched.get(&n).is_some_and(|t| t.elapsed() < Duration::from_secs(60)) { continue; }
            if s.live.get(&n).is_some_and(|l| l.online && here(l)) { let q = s.desk(desk); q.current = Some(n); q.since = Some(Instant::now()); q.picked = q.since; tc.ess_before = w.inv.count(ESSENCE); tc.requested = None; break; }
        }
    }
    let Some(partner) = s.desk(desk).current.clone() else { return };
    // a window with this partner closed without the load arriving: a failed trade. Panic on repeats.
    {
        let open = in_trade(w);
        let q = s.desk(desk);
        if q.was_open && !open && q.current.as_deref() == Some(partner.as_str()) {
            q.fails_row += 1;
            let pf = { let e = q.partner_fails.entry(partner.clone()).or_insert(0); *e += 1; *e };
            let (desk_fails, bench) = (q.fails_row, pf >= 3);
            q.was_open = false;
            if bench {
                q.partner_fails.remove(&partner); q.benched.insert(partner.clone(), Instant::now()); q.current = None; q.queue.retain(|n| n != &partner);
                s.event(format!("PANIC: {desk:?} desk: trade with {partner} failed 3x in a row; benching it 60 s"));
            }
            if desk_fails >= 5 {
                let q = s.desk(desk); q.fails_row = 0; q.current = None; q.queue.clear();
                s.event(format!("PANIC: {desk:?} desk: 5 failed trades in a row; resetting the desk"));
                drop(s); out.close_modal(); *tc = TradeCtl::default(); return;
            }
            if bench { drop(s); out.close_modal(); return; }
        }
        s.desk(desk).was_open = open;
    }
    if in_trade(w) { s.desk(desk).since = Some(Instant::now()); tc.seen = s.desk(desk).since; let q = s.desk(desk); if q.t_open.is_none() { q.t_open = q.picked.map(|t| t.elapsed().as_secs_f32()); } } // progress: the timeout only covers "partner never showed"
    // the partner left (maze, logout, out of the altar) with no window open: waiting out the 12 s only idles the crafter
    if desk == Desk::Crafter && !in_trade(w) && s.live.get(&partner).is_none_or(|l| !l.online || !here(l)) && s.desk(desk).since.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
        s.event(format!("{desk:?} desk: {partner} left the altar before the trade; next in line"));
        s.desk(desk).current = None;
        return;
    }
    if s.desk(desk).since.is_some_and(|t| t.elapsed() > Duration::from_secs(12)) {
        s.event(format!("{desk:?} desk: trade with {partner} timed out; requeueing (main_if {:?} chat {:?} mine {:?} other {:?})", w.main_if, w.chat,
            w.trade_mine.slots.iter().flatten().collect::<Vec<_>>(), w.trade_other.slots.iter().flatten().collect::<Vec<_>>()));
        let still = match desk {
            Desk::Mule => s.live.get(&partner).is_some_and(|l| l.inv.iter().any(|(o, _)| crate::mule::ITEMS.contains(o))),
            _ => true };
        let q = s.desk(desk); q.current = None; if still { q.queue.push_back(partner); }
        drop(s);
        out.close_modal();
        return;
    }
    let Some(pid) = s.live.get(&partner).and_then(|l| l.pid) else { return };
    // (an op on a non-adjacent player would walk the crafter off its spot)
    let partner_adjacent = s.live.get(&partner).and_then(|l| l.pos).zip(w.pos()).is_some_and(|((x, z, _), (mx, mz, _))| (x - mx).abs() + (z - mz).abs() == 1);
    let req = s.desk(desk).req.clone();
    let partner_ferry = s.roster.iter().any(|m| m.name == partner && m.job == Job::BankFerry);
    // (counts every rune kind: after a switch the old site's stack rides out with the first mule)
    let mule = desk == Desk::Crafter && site::RUNES.iter().map(|r| w.inv.count(*r) + w.trade_mine.count(*r)).sum::<u32>() >= MULE_AT && partner_ferry;
    let tal = site().talisman;
    // the old site's runes go out on the very next ferry, whatever the amount: a second rune stack takes the slot the
    // 27th essence needs (after the body switch Runelord held 37k air runes + body runes → every load bounced)
    let old_rune = desk == Desk::Crafter && partner_ferry && site::RUNES.iter().any(|r| *r != site().rune && w.inv.count(*r) + w.trade_mine.count(*r) > 0);
    // a borrowed talisman rides back out with the next ferry, which returns it to the donor at the ruins
    let pass_tal = desk == Desk::Crafter && s.talisman_debt.is_some() && partner_ferry && w.inv.count(tal) + w.trade_mine.count(tal) > 0;
    drop(s);
    let give: Vec<u16> = site::RUNES.iter().map(|r| ((mule || (old_rune && *r != site().rune)) && w.has(*r), *r)).chain([(pass_tal, tal)])
        .collect::<Vec<_>>().iter().filter(|(on, o)| *on && w.trade_mine.count(*o) == 0).map(|(_, o)| *o).collect();
    match w.main_if {
        Some(IF_TRADEMAIN) if !give.is_empty() => {
            // hand over first; accept once it shows in our offer (an offer change resets both accepts)
            if tc.offered.is_none_or(|t| t.elapsed() > Duration::from_millis(1800)) {
                for o in &give { if let Some(slot) = w.inv.first_slot(*o) { out.trade_offer_all(*o, slot); } }
                tc.offered = Some(Instant::now());
            }
        }
        Some(IF_TRADEMAIN) => {
            if desk == Desk::Crafter { tt(sh, "c.open"); if w.trade_other.count(desk_item(desk)) > 0 { tt(sh, "c.offerseen"); } let mut s = sh.lock(); if s.main.f_open.is_none() && s.main.f_xp.is_some() { s.main.f_open = Some(w.frames); } }
            // crafter: accept the moment the window opens. The giver's offer + accept arrive in the same tick; if its packets are
            // read before ours (login order) the confirm screen opens a tick sooner. If ours went first, the offer reset it:
            // accept again on the first frame that shows the offer.
            if desk == Desk::Crafter && !tc.accepted_main && w.trade_other.count(desk_item(desk)) == 0 { out.if_button(COM_TRADEMAIN_ACCEPT); tc.accepted_main = true; tc.blind_at = Some(w.frames); tc.last = Some(Instant::now()); tt(sh, "c.blind"); }
            // the mule takes several stacks: accept again whenever the partner's offer changes (each change resets both accepts)
            else if desk == Desk::Mule && crate::mule::offered(&w.trade_other) > 0 && crate::mule::offered(&w.trade_other) != tc.other_sig {
                out.if_button(COM_TRADEMAIN_ACCEPT); tc.accepted_main = true; tc.offer_acc = true; tc.other_sig = crate::mule::offered(&w.trade_other); tc.last = Some(Instant::now()); }
            else if w.trade_other.count(desk_item(desk)) > 0 && (!tc.offer_acc || tc.due(4000)) {
                out.if_button(COM_TRADEMAIN_ACCEPT);
                // the giver's offer reset our blind accept (we were read first): accept and confirm in one batch. The accept
                // opens the confirm screen at once (trade.rs2), our confirm is read right after it, and the giver's blind
                // confirm (it sends one the frame after its accept) completes the trade in this same tick
                if desk == Desk::Crafter && !tc.offer_acc { out.if_button(COM_TRADECONFIRM_ACCEPT); tt(sh, "c.blindconf"); }
                tc.accepted_main = true; tc.offer_acc = true; tc.last = Some(Instant::now()); if desk == Desk::Crafter { tt(sh, "c.accept"); } }
            // (the trade script resets both accepts whenever an offer changes, so re-accepting every 4 s is harmless)
        }
        Some(IF_TRADECONFIRM) => { if !tc.accepted_confirm || tc.due(4000) {
            let first = !tc.accepted_confirm;
            out.if_button(COM_TRADECONFIRM_ACCEPT); tc.accepted_confirm = true; tc.last = Some(Instant::now());
            if desk == Desk::Crafter {
                tt(sh, "c.confirm");
                // blind craft: the altar click in the confirm's batch. Read after the confirm that completes the trade, it
                // sets the interaction and the craft runs in that tick's player loop: land and craft in one tick (cycle 7).
                // Only when the giver is read before us: our blind accept from window open survived its offer (else the
                // offer had reset it and we'd have re-accepted, offer_acc), so its confirm, sent on this same frame, is read
                // ahead of ours. The click's closeModal would decline a trade not yet complete (trade.rs2 if_close).
                // (the giver's offer is not in trade_other here: it lands with the main screen's stop-transmit, unseen; the
                // giver only comes with a full load, and the landing's xp says how much it was)
                let mut s = sh.lock();
                // the proof: the confirm screen on the very frame after our blind accept (the offer + accept were read ahead of
                // it in that tick; a re-accept needs a main-screen frame in between). (accepted_main can't say it: a think
                // between the main screen's close and the confirm's open resets it, live 2026-12-01)
                if first && tc.blind_at.is_some_and(|f| w.frames == f + 1) && !tc.offer_acc && give.is_empty() && !mule && w.trade_mine.slots.iter().flatten().next().is_none()
                    && w.inv.count(ESSENCE) == 0 && w.free_slots() >= 26 && s.main.blind.is_none()
                    && !s.main.event_pending && w.chat.is_none() && s.main.blind_skip > 0 {
                    // every proven-safe cycle taken on the 8-tick path after a failure counts down the backoff
                    s.main.blind_skip -= 1;
                    if s.main.blind_dbg.is_none_or(|t| t.elapsed() > Duration::from_secs(120)) {
                        s.main.blind_dbg = Some(Instant::now());
                        let m = format!("BLIND off (off after a failed blind craft): {} more 8-tick cycles (streak {}), accepted_main {} offer_acc {}", s.main.blind_skip, s.main.blind_streak, tc.accepted_main, tc.offer_acc);
                        s.event(m);
                    }
                } else if first && tc.blind_at.is_some_and(|f| w.frames == f + 1) && !tc.offer_acc && give.is_empty() && !mule && w.trade_mine.slots.iter().flatten().next().is_none()
                    && w.inv.count(ESSENCE) == 0 && w.free_slots() >= 26 && s.main.blind.is_none()
                    && !s.main.event_pending && w.chat.is_none() {
                    let a = site().altar;
                    out.op_loc_here(1, a.0, a.1, a.2);
                    s.main.blind = Some((w.frames, partner.clone(), w.xp(STAT_RUNECRAFT)));
                    drop(s); tt(sh, "c.blindcraft");
                } else if first && s.main.blind_dbg.is_none_or(|t| t.elapsed() > Duration::from_secs(120)) {
                    s.main.blind_dbg = Some(Instant::now());
                    let why = if s.main.event_pending || w.chat.is_some() { "random event pending: safe 8-tick path this cycle" } else if tc.blind_at.is_none_or(|f| w.frames != f + 1) { "ORDER: giver read after the crafter (no confirm on the frame after our accept)" } else { "gate" };
                    let m = format!("BLIND off ({why}): blind_at {:?} frame {} accepted_main {} offer_acc {} give {give:?} mule {mule} mine {:?} ess {} free {} pending {} skip {}", tc.blind_at, w.frames, tc.accepted_main, tc.offer_acc,
                        w.trade_mine.slots.iter().flatten().collect::<Vec<_>>(), w.inv.count(ESSENCE), w.free_slots(), s.main.blind.is_some(), s.main.blind_skip);
                    s.event(m);
                }
            }
        } }
        _ => {
            tc.accepted_main = false; tc.accepted_confirm = false; tc.offered = None; tc.offer_acc = false; tc.other_sig = 0;
            if !window_gap_now(tc) { tc.blind_at = None; }
            // answer the partner's own request exactly once: a second op landing after the window opened would restart
            // the interaction and close the trade ("Other player declined trade")
            // (the crafter's answer is an op too: inside its craft's p_delay(3) the server would drop it)
            // craft in tick C (xp in frame C): p_delay(3) ends in C+4's player loop and the server drops ops sent while
            // delayed, so send on frame C+4 (read at C+5). Counted in our own frames: wall time jitters by a tick.
            // (frames restart at 0 with every session: an f_xp from before a relog is stale, never wait on it. After a world
            // restart on 2026-11-16 it held Runelord's frame count from the old session and he ignored every trade for 6+ min)
            let delay_over = desk != Desk::Crafter || sh.lock().main.f_xp.is_none_or(|f| w.frames < f || w.frames >= f + 4);
            // never between the two trade screens (main_if is None for a frame): a mule trade (runes offered, accepts
            // reset) outlasts the 4 s re-request, and that second op closed it ("Other player declined trade"), 2026-11-15
            let window_gap = tc.seen.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
            if desk == Desk::Crafter && delay_over && w.inv.count(ESSENCE) == 0 && w.chat.is_none() && partner_adjacent && !window_gap
                && tc.requested.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
                // the fruit goes in the request's batch, ahead of the op (a drop runs clearPendingAction: after it, it would
                // cancel the request); it took the 27th essence's slot
                if let Some(slot) = w.inv.first_slot(crate::events::OBJ_TRIFFID_FRUIT) { out.drop_slot(crate::events::OBJ_TRIFFID_FRUIT, slot); }
                out.op_player_trade(pid); tc.requested = Some(Instant::now()); tc.last = tc.requested; tt(sh, "c.req");
                return;
            }
            if desk == Desk::Crafter && tc.requested.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) { return; } // our op opens it: never a second
            // the mule asks: it idles with the bank open, which makes it "busy" to every request (Player.busy: a modal).
            // Its own op closes the bank, walks it next to the partner (≤ 4 tiles) and lands the request; the partner
            // answers once. One op per side, re-asked only after 6 s without a window.
            if desk == Desk::Mule {
                if !window_gap && w.chat.is_none() && tc.requested.is_none_or(|t| t.elapsed() > Duration::from_secs(6)) {
                    out.op_player_trade(pid); tc.requested = Some(Instant::now()); tc.last = tc.requested;
                }
                return;
            }
            if let Some((who, at)) = req {
                // never in the one frame between the two trade screens: a mule hand-over outlasts the crafter's own 4 s request
                // guard, the giver's request was < 4 s old, and this answer closed the trade at its confirm screen ("Other player
                // declined trade"): 4-5 failed trades and a desk reset at every mule, every ~2 h (2026-11-24/25)
                if who == partner && at.elapsed() < Duration::from_secs(4) && tc.answered != Some(at) && delay_over && !window_gap {
                    out.op_player_trade(pid); tc.answered = Some(at); tc.last = Some(Instant::now()); if desk == Desk::Crafter { tt(sh, "c.answer"); }
                }
            }
        }
    }
}


/// a strange plant on a tile next to ours (not diagonal): an op on it runs without a step, so the crafter keeps his tile
/// Diagonal counts: Runelord's plant #9743 stood at (-1,-1), was left to the generic event plan (an early pick, "isn't ready", and no
/// retry while he trades) and turned hostile; he died of its poison, 2026-12-01.
pub fn plant_beside(w: &World, x: i32, z: i32) -> bool { w.pos().is_some_and(|(px, pz, _)| { let d = (px - x).abs().max((pz - z).abs()); d == 1 }) }
/// the crafter's strange plant (macro_event_triffid.rs2, npc timer=45): (nid, frame first seen, frame of our last pick, msg_seq then)
static CRAFTER_PLANT: Mutex<Option<(u16, u64, Option<u64>, u64)>> = Mutex::new(None);
/// ticks from the plant's spawn to ripe fruit (its ai_timer, 45; +1 margin). It turns hostile at 90, so there are 6 cycles to slot it.
const PLANT_RIPE: u64 = 46;
/// From this age on the pick goes out whatever the trade cycle is doing (a free tick is worth less than a death): 24 ticks
/// before it turns hostile, still 3+ retries.
const PLANT_URGENT: u64 = 66;
/// Whether to pick now: ripe, and either a free request tick or urgent; nothing while a pick is in flight (3 frames).
pub fn plant_pick_now(age: u64, tried_ago: Option<u64>, free: bool) -> bool {
    age >= PLANT_RIPE && (free || age >= PLANT_URGENT) && tried_ago.is_none_or(|t| t >= 3)
}
/// The crafter's free tick for his strange plant. Its op would cost a trade a tick at most: sent on the frame his trade request
/// would go out (the delay is over, no window), the pick runs that tick and the request goes out on the next frame (the giver's
/// own request, read the same tick, still lands). Picked once ripe (a pick before ripening only says "isn't ready"); "not here
/// for you" (someone else's plant) ends it. Returns the plant to pick on this frame.
pub fn crafter_plant_due(w: &World, sh: &Arc<Mutex<Shared>>, name: &str, free: bool) -> Option<u16> {
    let plant = w.npcs.list.iter().find(|n| n.ntype == crate::events::NPC_PLANT && plant_beside(w, n.x, n.z)).map(|n| n.nid);
    let Some(nid) = plant else { *CRAFTER_PLANT.lock() = None; return None };
    // (Shared before the static: never one under the other)
    let others = { let s = sh.lock(); s.rand_events.get(&nid).is_some_and(|e| e.owner.as_deref().is_some_and(|o| o != name) || e.not_owners.iter().any(|n| n == name)) };
    let mut g = CRAFTER_PLANT.lock();
    if g.as_ref().is_none_or(|p| p.0 != nid) { *g = Some((nid, w.frames, None, w.msg_seq)); }
    let (_, seen, tried, seq) = g.unwrap();
    if tried.is_some() && (w.msg_since(seq, "not here for you") || w.msg_since(seq, "You pick the fruit")) { return None; }
    if others || !plant_pick_now(w.frames.saturating_sub(seen), tried.map(|f| w.frames.saturating_sub(f)), free) { return None; }
    *g = Some((nid, seen, Some(w.frames), w.msg_seq));
    Some(nid)
}

/// Crafter's frame loop, before the essence-landing check's effects matter: settle a blind craft (desk_tick) on the first
/// frame after it went out. xp without essence = the load landed and was crafted in one tick: land it (TT, RATE, the desk).
/// Essence instead = the trade completed but the click was dropped: the instant craft takes it (an 8-tick cycle). Neither =
/// the click closed a trade that wasn't complete (the giver's confirm came late): turn blind crafts off for BLIND_OFF.
/// Returns the essence landed by a blind craft.
pub fn blind_craft_frame(w: &World, ess: u32, ess_prev: u32, sh: &Arc<Mutex<Shared>>) -> Option<u32> {
    let (f0, partner, xp0) = sh.lock().main.blind.clone()?;
    if w.frames <= f0 { return None; }
    let xp = w.xp(STAT_RUNECRAFT);
    if xp > xp0 && ess == 0 {
        let n = site().ess_for_xp(xp - xp0);
        tt_land(sh, &partner);
        { let mut s = sh.lock(); s.main.blind = None; s.main.blind_ok += 1; if let Some(line) = s.main.rate_landing(&partner, n, w.frames) { s.event(line); } }
        desk_trade_done(sh, n, Desk::Crafter);
        return Some(n);
    }
    // (that tick's PLAYER_INFO can be read before its stat and inventory updates: judge a miss only a frame later, live
    // 2026-12-01: a blind craft that had landed was called a miss, and the desk waited 12 s on the partner)
    if w.frames <= f0 + 1 && ess <= ess_prev { return None; }
    let mut s = sh.lock();
    s.main.blind = None;
    if ess <= ess_prev && plant_killed(s.main.plant_pick_f, f0) {
        // our own strange-plant pick (an op closes the open window) killed this trade: not the blind craft's fault, keep it armed
        // (live 2026-12-01: two such picks in an hour left the army on 8 ticks for 10 min each, xph10 173k -> 162k)
        s.main.blind_plant += 1;
        let (n, pf) = (s.main.blind_plant, s.main.plant_pick_f);
        s.event(format!("BLIND craft with {partner} lost to a strange-plant pick (pick frame {pf:?}, blind frame {f0}); blind stays on (plant losses {n})"));
    } else if ess <= ess_prev && event_killed(s.main.event_op_f, f0, w.main_if, w.chat.is_some()) {
        // a random event (strange box open/answer, event npc dialog, loot) went out or was open in the window: it closed the trade, not the click
        s.main.blind_event += 1;
        let (n, ef) = (s.main.blind_event, s.main.event_op_f);
        s.event(format!("BLIND craft with {partner} lost to a random event (main_if {:?}, chat {}, event frame {ef:?}, blind frame {f0}); blind stays on (event losses {n})", w.main_if, w.chat.is_some()));
    } else if ess <= ess_prev {
        s.main.blind_fail += 1;
        s.main.blind_streak = if s.main.blind_fail_at.is_some_and(|t| t.elapsed() <= BLIND_STREAK_WINDOW) { s.main.blind_streak + 1 } else { 1 };
        s.main.blind_fail_at = Some(Instant::now());
        let skip = blind_skip_cycles(s.main.blind_streak); s.main.blind_skip = skip;
        let (ok, fail, streak) = (s.main.blind_ok, s.main.blind_fail, s.main.blind_streak);
        s.event(format!("BLIND craft with {partner} did not land (main_if {:?}, xp {xp0} → {xp}); the 8-tick path for {skip} cycles (streak {streak}; ok {ok}, failed {fail})", w.main_if));
    }
    None
}

/// A missed blind craft explained by a random event: a non-trade interface (the strange box, 6554) or a dialog is open, or an
/// event action went out within PLANT_BLIND_GAP frames before the click.
pub fn event_killed(op: Option<u64>, blind_frame: u64, main_if: Option<u16>, chat: bool) -> bool {
    chat || main_if.is_some_and(|i| i != IF_TRADEMAIN && i != IF_TRADECONFIRM) || plant_killed(op, blind_frame)
}

/// A blind craft that died within PLANT_BLIND_GAP frames after our own plant pick was killed by the pick, not by the click.
const PLANT_BLIND_GAP: u64 = 12;
pub fn plant_killed(pick: Option<u64>, blind_frame: u64) -> bool { pick.is_some_and(|p| p <= blind_frame && blind_frame - p <= PLANT_BLIND_GAP) }

/// Called by a desk owner's session when its essence count rises (trade completed): closes the trade slot.
pub fn desk_trade_done(sh: &Arc<Mutex<Shared>>, got: u32, desk: Desk) {
    let mut s = sh.lock();
    if let Some(p) = s.desk(desk).current.clone() {
        if desk == Desk::Rescue { s.talisman_debt = Some((p.clone(), Instant::now())); s.rescuer = None; }
        if desk == Desk::Return { s.talisman_debt = None; }
    }
    { let q = s.desk(desk); q.fails_row = 0; q.was_open = false; if let Some(p) = q.current.clone() { q.partner_fails.remove(&p); } }
    if let Some(p) = s.desk(desk).current.take() {
        if desk == Desk::Crafter { crate::dispatch::traded(&p); }
        if let Some(l) = s.live.get_mut(&p) { l.trips += 1; l.ess_delivered += got as u64; }
        let secs = s.desk(desk).picked.take().map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
        let (tq, to) = { let q = s.desk(desk); (q.t_req.take(), q.t_open.take()) };
        let phases = format!("req {} open {}", tq.map(|t| format!("{t:.1}")).unwrap_or("-".into()), to.map(|t| format!("{t:.1}")).unwrap_or("-".into()));
        s.event(format!("{p} → {}: {got} {} ({secs:.1} s from pick; {phases})", match desk { Desk::Crafter => "crafter", Desk::Bank => "bank desk", Desk::Rescue => "crafter (talisman)", Desk::Return => "donor (talisman back)", Desk::Varrock => "Varrock courier", Desk::Courier => "Falador courier", Desk::Mule => "mule" }, match desk { Desk::Bank | Desk::Varrock | Desk::Courier => "notes", Desk::Rescue | Desk::Return => "talisman", Desk::Mule => "runes/coins", _ => "essence" }));
    }
}

/// Account names in order: the mineral list, then Geode001… for replacements.
#[derive(Clone, Debug)]
pub struct RandEvent { pub ntype: u16, pub owner: Option<String>, pub how: &'static str, pub pos: (i32, i32), pub first: Instant, pub seen: Instant,
    /// strange plants (no face, no name): the bot taking its turn to try, and the bots the plant already turned down
    pub trying: Option<(String, Instant)>, pub not_owners: Vec<String> }

/// Every bot, every think: report the random-event npcs it sees to the fleet, and pin each to its owner as soon as anyone
/// can tell: the npc faces a player's slot (all of them target one player), it calls a bot's name, or the owner claims
/// it (talked to it / picked the fruit). Returns the fleet's view nid → owner, so no bot acts on another's event.
/// After this long every bot that hasn't been told "not here for you" may try a strange plant, whatever the rotation says.
pub const PLANT_ANYONE_SECS: u64 = 6;

pub fn events_observe(name: &str, w: &World, sh: &Arc<Mutex<Shared>>, ev: &mut crate::events::EventCtl) -> (HashMap<u16, String>, Vec<u16>) {
    let claims = std::mem::take(&mut ev.claims);
    let mut s = sh.lock();
    let now = Instant::now();
    let mut found: Vec<String> = vec![];
    for n in w.npcs.list.iter().filter(|n| crate::events::is_event_npc(n.ntype)) {
        let pos = (n.x, n.z);
        let face_owner = if n.face != 0xffff && n.face >= 32768 {
            let pid = n.face - 32768;
            s.live.iter().find(|(_, l)| l.online && l.pid == Some(pid)).map(|(k, _)| k.clone()).or_else(|| Some(format!("player#{pid}")))
        } else { None };
        let (opos, odist): (Option<(i32, i32)>, Option<i32>) = face_owner.as_ref().and_then(|o| s.live.get(o)).and_then(|l| l.pos).map(|(x, z, _)| ((x, z), (x - pos.0).abs().max((z - pos.1).abs()))).unzip();
        let online = s.live.values().filter(|l| l.online).count();
        let e = s.rand_events.entry(n.nid).or_insert(RandEvent { ntype: n.ntype, owner: None, how: "", pos, first: now, seen: now, trying: None, not_owners: vec![] });
        e.pos = pos; e.seen = now;
        if e.ntype == crate::events::NPC_PLANT && n.ntype != crate::events::NPC_PLANT {
            // a plant nobody picked in time: who was the owner, how far, did it ever get its turn (instrumentation, 2026-11-19)
            found.push(format!("triffid #{} turned hostile {} s after first seen; owner {:?} at {:?} (dist {:?}), not_owners {}, last trier {:?}, online bots {online}",
                n.nid, e.first.elapsed().as_secs(), face_owner, opos, odist, e.not_owners.len(), e.trying.as_ref().map(|t| t.0.clone())));
            e.ntype = n.ntype;
        }
        if e.owner.is_none() { if let Some(o) = face_owner { e.owner = Some(o); e.how = "faces them"; found.push(format!("#{} ({}) at {},{}: {} ({}; seen by {name})", n.nid, n.ntype, pos.0, pos.1, e.owner.clone().unwrap(), e.how)); } }
    }
    // an event npc calling a bot by name
    let bots: Vec<String> = s.live.keys().cloned().collect();
    for (nid, ntype, text) in &w.npc_said {
        if !crate::events::is_event_npc(*ntype) { continue; }
        let t = text.to_lowercase();
        if let Some(b) = bots.iter().filter(|b| t.contains(&b.to_lowercase())).max_by_key(|b| b.len()) { // longest: "Ora Jet" also contains "Jet"
            if let Some(e) = s.rand_events.get_mut(nid) { if e.owner.as_deref() != Some(b) { e.owner = Some(b.clone()); e.how = "calls their name"; found.push(format!("#{nid} ({ntype}): {b} (calls their name; heard by {name})")); } }
        }
    }
    for (nid, how) in claims {
        if let Some(e) = s.rand_events.get_mut(&nid) { if e.owner.as_deref() != Some(name) { e.owner = Some(name.into()); e.how = how; found.push(format!("#{nid} ({}): {name} ({how}; own report)", e.ntype)); } }
    }
    for nid in std::mem::take(&mut ev.not_mine) {
        if let Some(e) = s.rand_events.get_mut(&nid) { if !e.not_owners.iter().any(|n| n == name) { e.not_owners.push(name.into()); } if e.trying.as_ref().is_some_and(|t| t.0 == name) { e.trying = None; } }
    }
    for nid in std::mem::take(&mut ev.trying) {
        if let Some(e) = s.rand_events.get_mut(&nid) { if e.trying.as_ref().is_none_or(|t| t.0 == name) { e.trying = Some((name.into(), now)); } }
    }
    // a plant's turn: nobody else trying (or their try went stale), and it hasn't turned us down
    // (the plant springs up next to its owner: closest bots go first, the crafter last since a wasted try costs it trade ticks)
    let crafter = s.crafter().map(|m| m.name.clone());
    let rank = |s: &Shared, n: &str, (px, pz): (i32, i32)| s.live.get(n).filter(|l| l.online).and_then(|l| l.pos)
        .map(|(x, z, _)| (x - px).abs().max((z - pz).abs()) + if crafter.as_deref() == Some(n) { 100 } else { 0 });
    let plant_turn: Vec<u16> = s.rand_events.iter().filter(|(_, e)| e.ntype == crate::events::NPC_PLANT && e.owner.as_deref().is_none_or(|o| o == name)
        && !e.not_owners.iter().any(|n| n == name) && (e.first.elapsed() > Duration::from_secs(PLANT_ANYONE_SECS) || e.trying.as_ref().is_none_or(|t| t.0 == name || t.1.elapsed() > Duration::from_secs(3)))
        // (closest first; after PLANT_ANYONE_SECS anyone may go: a try is answered within a second, and the plant turns hostile ~56 s after it springs)
        && (e.first.elapsed() > Duration::from_secs(PLANT_ANYONE_SECS) || rank(&s, name, e.pos).is_some_and(|me| !s.live.keys().any(|o| o != name && !e.not_owners.iter().any(|n| n == o)
            && rank(&s, o, e.pos).is_some_and(|r| r < me || (r == me && o.as_str() < name))))))
        .map(|(k, _)| *k).collect();
    s.rand_events.retain(|_, e| e.seen.elapsed() < Duration::from_secs(60));
    for f in found { s.event(format!("event owner: {f}")); }
    (s.rand_events.iter().filter_map(|(k, e)| e.owner.clone().map(|o| (*k, o))).collect(), plant_turn)
}

/// Queue a rename for every GeodeNNN account: each becomes the next free founder's-child name.
pub fn plan_renames(s: &mut Shared) {
    let taken: std::collections::HashSet<String> = s.roster.iter().map(|m| m.name.clone()).collect();
    let mut fresh = family_names().into_iter().filter(|n| !taken.contains(n));
    let mut olds: Vec<String> = s.roster.iter().map(|m| m.name.clone()).filter(|n| n.starts_with("Geode") && n[5..].chars().all(|c| c.is_ascii_digit())).collect();
    olds.sort();
    for o in olds { if let Some(n) = fresh.next() { s.rename_q.push_back((o, n)); } }
    if !s.rename_q.is_empty() { let n = s.rename_q.len(); s.event(format!("rename: {n} Geode accounts queued for family names")); }
}

/// One step of the rename queue (call every couple of seconds): park the next bot, wait for its logout, rename the
/// account + save file (scripts/rcarmy-rename.sh), then relog it under the new name. One bot at a time.
pub async fn rename_step(sh: &Arc<Mutex<Shared>>) {
    let ready = {
        let mut s = sh.lock();
        match s.renaming.clone() {
            None => {
                let busy = |s: &Shared, n: &str| [&s.trade, &s.bank_q, &s.rescue_q, &s.return_q, &s.var_q, &s.courier_q].iter().any(|q| q.current.as_deref() == Some(n));
                let pick = s.rename_q.iter().position(|(o, _)| s.live.get(o).is_some_and(|l| l.online) && !busy(&s, o)
                    && s.roster.iter().any(|m| &m.name == o && m.job != Job::Crafter));
                if let Some(i) = pick {
                    let (o, n) = s.rename_q.remove(i).unwrap();
                    s.parked.insert(o.clone());
                    s.event(format!("rename: {o} → {n}: logging out"));
                    s.renaming = Some((o, n, Instant::now()));
                }
                None
            }
            Some((o, n, t)) => {
                if !s.in_session.contains(&o) && t.elapsed() > Duration::from_secs(4) { Some((o, n)) }
                else if t.elapsed() > Duration::from_secs(90) { s.parked.remove(&o); s.renaming = None; s.event(format!("rename: {o} never logged out; skipped")); None }
                else { None }
            }
        }
    };
    let Some((o, n)) = ready else { return };
    let (oa, na) = (o.clone(), n.clone());
    let out = tokio::task::spawn_blocking(move || std::process::Command::new("scripts/rcarmy-rename.sh").arg(&oa).arg(&na).output()).await
        .unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())));
    let mut s = sh.lock();
    s.renaming = None;
    s.parked.remove(&o);
    match out {
        Ok(r) if r.status.success() => {
            if let Some(m) = s.roster.iter_mut().find(|m| m.name == o) { m.name = n.clone(); }
            if let Some(l) = s.live.remove(&o) { s.live.insert(n.clone(), l); }
            if let Some(x) = s.mine_xp.remove(&o) { s.mine_xp.insert(n.clone(), x); }
            s.save_roster();
            s.spawn_q.push(n.clone());
            let left = s.rename_q.len();
            s.event(format!("rename: {o} is now {n} (child of {}; {left} to go)", founder_of(&n).unwrap_or("?")));
        }
        Ok(r) => { let e = String::from_utf8_lossy(&r.stderr).trim().to_string(); s.event(format!("rename: {o} → {n} FAILED ({e}); {o} logs back in")); }
        Err(e) => s.event(format!("rename: {o} → {n} FAILED to run the script ({e}); {o} logs back in")),
    }
}

pub fn names() -> Vec<String> {
    let mut v: Vec<String> = BASE_NAMES.iter().map(|s| s.to_string()).collect();
    v.extend(family_names());
    v
}

/// Given names for the founders' children (short: "<Given> <Founder>" must fit RS2's 12-character names)
pub const GIVEN: [&str; 50] = ["Ada", "Bo", "Cy", "Eli", "Ivo", "Lux", "Mae", "Ned", "Ora", "Pip", "Rex", "Sol", "Tam", "Ula", "Vic",
    "Wyn", "Zed", "Kit", "Fen", "Gus", "Hal", "Ike", "Jo", "Lia", "Max", "Nia", "Oli", "Ren", "Sam", "Tia", "Bram", "Cora", "Edda",
    "Finn", "Gwen", "Hugo", "Iris", "Juno", "Kai", "Lena", "Mira", "Nils", "Otto", "Pia", "Rhea", "Siv", "Tove", "Una", "Vera", "Wren"];

/// Pseudo family tree: every bot after the founders (the mineral names) is a founder's child, "<Given> <Founder>".
/// Children are dealt round-robin across founders (one child each, then a second, ...), each family with distinct given names.
pub fn family_names() -> Vec<String> {
    let founders: Vec<&str> = BASE_NAMES[1..].iter().copied().filter(|f| f.len() <= 9).collect();
    let mut v = vec![];
    for round in 0..GIVEN.len() {
        for (fi, f) in founders.iter().enumerate() {
            let g = GIVEN[(round + fi * 7) % GIVEN.len()];
            if g.len() + 1 + f.len() <= 12 { v.push(format!("{g} {f}")); }
        }
    }
    v
}

/// a child's founder (its surname), if it has one
pub fn founder_of(name: &str) -> Option<&str> { name.split_once(' ').map(|(_, f)| f) }
const BASE_NAMES: [&str; 60] = ["Runelord", "Pebble", "Flint", "Shale", "Cobble", "Quartz", "Basalt", "Gneiss", "Slate", "Grit", "Marble", "Jasper",
         "Onyx", "Garnet", "Agate", "Chert", "Mica", "Pumice", "Gabbro", "Talc", "Scoria", "Obsidia", "Feldspar", "Dolomite", "Tuff",
         "Beryl", "Topaz", "Opalis", "Zircon", "Galena", "Pyrite", "Hematite", "Calcite", "Fluorite", "Bauxite", "Cinnabar",
         "Malachite", "Azurite", "Rhodonite", "Sodalite", "Olivine", "Spinel", "Tourmaline", "Peridot", "Coral", "Amber", "Jet",
         "Lapis", "Turquois", "Iolite", "Kyanite", "Larimar", "Prehnite", "Sunstone", "Moonstone", "Bloodstn", "Tigereye",
         "Cuprite", "Barite", "Gypsum"];

// ---- note couriers: miners hand notes over at Varrock east; the courier carries them to Falador east -----------------

fn courier_plan(name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    // no goal yet (courier_tick hasn't run since a hot reload): stay put. Defaulting to Varrock sent the Falador
    // courier on a ~200-tile round trip after every reload, starving the Falador ferries (2026-11-15).
    let Some(goal) = COURIER_GOAL.lock().get(name).copied() else { return vec![] };
    match w.region() {
        Region::Mine => { let p = nearest(&MINE_PORTALS, w); vec![op_loc(1, (LOC_MINE_PORTAL, p.0, p.1), Cond::NotRegion(Region::Mine), 40)] }
        Region::Basement => up_ladder(),
        r if site::of_region(r).is_some() => vec![site::exit_altar(w)],
        Region::Surface if in_trade(w) => vec![],
        Region::Surface => {
            let keep = vec![ESSENCE_NOTE, BRONZE_PICKAXE, COINS, AIR_RUNE, BODY_RUNE];
            if w.inv.slots.iter().flatten().any(|(o, _)| !keep.contains(o)) { return vec![Action::Drop { keep }]; }
            let (x, z) = if goal == 0 { VAR_BANK } else { site().bank };
            if w.dist(x, z) <= 2 { return vec![]; } // courier_tick works the desks
            let mut v = if goal == 0 { to_varrock_bank(w, rt) } else { to_site_bank(w, rt) };
            if !fare_gated_far(w, (x, z)) { v.push(Action::WalkNear(x, z, 1)); }
            v
        }
        _ => vec![],
    }
}

/// crafter-cycle trace point (first occurrence per cycle)
pub fn tt(sh: &Arc<Mutex<Shared>>, what: &'static str) { let mut s = sh.lock(); if s.tt_t0.is_some() && s.tt.iter().all(|(w, _)| *w != what) { s.tt.push((what, Instant::now())); } }
/// the load landed in the crafter's inventory: log the cycle's timeline (ms and ~ticks after the previous landing), start the next
pub fn tt_land(sh: &Arc<Mutex<Shared>>, from: &str) {
    let mut s = sh.lock();
    if let Some(t0) = s.tt_t0 {
        let total = t0.elapsed().as_millis();
        let parts: Vec<String> = s.tt.iter().map(|(w, t)| format!("{w} {}", t.duration_since(t0).as_millis())).collect();
        let m = format!("TT {from}: cycle {total} ms (~{:.1} ticks): {}", total as f32 / 600.0, parts.join(" · "));
        s.event(m);
    }
    s.tt.clear(); s.tt_t0 = Some(Instant::now());
}

fn live_notes(l: &Live) -> u32 { l.inv.iter().filter(|(o, _)| *o == ESSENCE_NOTE).map(|(_, n)| *n).sum() }

/// Courier role loop. Roles sort themselves out: a courier at Varrock east collects (Desk::Varrock) and sets off once
/// the Falador courier holds less than COURIER_LOW; arriving at Falador it hands everything to the Falador courier
/// (Desk::Courier), or becomes the Falador courier if there is none. The Falador courier deals COURIER_CHUNK notes to
/// each BankFerry holding the bank desk.
pub fn courier_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, tr: &mut TradeCtl) {
    let notes = w.inv.count(ESSENCE_NOTE);
    let surface = w.region() == Region::Surface;
    let at_var = surface && w.dist(VAR_BANK.0, VAR_BANK.1) <= 4;
    let at_fal = surface && w.dist(site().bank.0, site().bank.1) <= 4; // the ferry bank (Falador east for air, Edgeville for body)
    let recent = in_trade(w) || [&*tc, &*tr].iter().any(|c| c.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3)));
    let goal = {
        let mut s = sh.lock();
        let me = Some(name.to_string());
        let gone = |s: &Shared, r: &Option<String>| r.as_ref().is_some_and(|n| s.live.get(n).is_some_and(|l| !l.online)); // (no entry yet = just reloaded, not gone)
        if gone(&s, &s.var_owner.clone()) { s.var_owner = None; }
        if gone(&s, &s.fal_courier.clone()) { s.fal_courier = None; }
        if gone(&s, &s.courier_transit.clone()) { s.courier_transit = None; }
        // roles live in memory only: after a hot reload, a courier standing at Falador takes that role back at once,
        // and nobody sets off before the others have re-claimed theirs
        if at_fal && s.fal_courier.is_none() && s.courier_transit.is_none() && !recent {
            s.fal_courier = me.clone(); s.event(format!("{name}: courier: Falador courier ({notes} notes)"));
        }
        let settled = epoch().saturating_sub(s.started) > 20;
        let fal_stock = s.fal_courier.as_ref().filter(|c| Some(*c) != me.as_ref()).and_then(|c| s.live.get(c)).map(live_notes).unwrap_or(0);
        if s.fal_courier == me { 2 }
        else if s.courier_transit == me {
            if at_fal && s.fal_courier.is_none() {
                s.fal_courier = me.clone(); s.courier_transit = None;
                s.event(format!("{name}: courier: now the Falador courier ({notes} notes)")); 2
            } else if at_fal && notes == 0 && !recent {
                s.courier_transit = None; s.event(format!("{name}: courier: delivered; back to Varrock")); 0
            } else { 1 }
        } else {
            if at_var && s.var_owner.is_none() && !recent { s.var_owner = me.clone(); s.event(format!("{name}: courier: collecting at Varrock east")); }
            // a steady stream of miners keeps `var_q.current` set and a trade window within 3 s for good, so the Falador
            // courier ran dry and Runelord starved for 25 min while this one held 4.1M notes (2026-12-10): once the
            // Falador side can't even deal a chunk, go between two trades (not mid-trade) whatever the queue
            let starved = fal_stock < COURIER_CHUNK && !in_trade(w);
            if s.var_owner == me && (starved || (s.var_q.current.is_none() && !recent)) && s.courier_transit.is_none()
                && notes >= COURIER_MIN_LOAD && fal_stock < COURIER_LOW && settled {
                s.var_owner = None; s.courier_transit = me.clone(); s.var_q.current = None;
                let m = format!("{name}: courier: leaving Varrock with {notes} notes (Falador courier holds {fal_stock})");
                s.event(m.clone()); 1
            } else if notes > 0 && s.var_owner != me && !at_var && s.courier_transit.is_none() && fal_stock < COURIER_LOW && settled {
                s.courier_transit = me.clone(); 1 // notes in hand, away from Varrock (e.g. after a reload): deliver them
            } else if notes > 0 && !at_var && !settled { UNDECIDED } // roles still being re-claimed after a reload
            else { 0 }
        }
    };
    // a changed goal cancels the walk in progress (a route runs to its end otherwise: the Falador courier ran
    // ~200 tiles to Varrock and back after each hot reload, 2026-11-15); undecided = stand still (courier_plan)
    {
        let mut g = COURIER_GOAL.lock();
        let prev = if goal == UNDECIDED { g.remove(name) } else { g.insert(name.to_string(), goal) };
        if prev != Some(goal) && exec.busy() && !in_trade(w) && exec.label().starts_with("walk") { exec.set(vec![]); }
    }
    if exec.busy() { return; }
    match goal {
        0 if at_var && sh.lock().var_owner.as_deref() == Some(name) => desk_tick(w, out, sh, tc, Desk::Varrock),
        1 if at_fal && (notes > 0 || in_trade(w)) && sh.lock().fal_courier.is_some() => runner_trade(name, w, out, sh, tr, Desk::Courier),
        2 if at_fal => {
            let receiving = { let s = sh.lock(); s.courier_q.current.is_some() || (!s.courier_q.queue.is_empty() && s.bank_q.current.as_deref() != Some(name)) };
            if receiving { desk_tick(w, out, sh, tc, Desk::Courier); }
            else if (notes > 0 || in_trade(w)) && sh.lock().bank_owner.is_some() { runner_trade(name, w, out, sh, tr, Desk::Bank); }
        }
        _ => {}
    }
}

#[cfg(test)]
mod stage_tests {
    use super::*;
    /// back-to-back 8-tick trades need 750 x 27 essence/h; the ferry cap must cover that with >= 10% headroom at ~640/h each
    #[test]
    fn ferry_cap_covers_the_trade_ceiling() {
        let need = 6000.0 / IDEAL_CYCLE as f64 * 27.0;
        assert!(SPARE_FERRY_CAP as f64 * 640.0 >= need * 1.1, "cap {SPARE_FERRY_CAP}");
        assert!(SPARE_FERRY_CAP <= MAX_BANK_FERRIES);
    }
    /// 63 done miners fill the cap of 35 body ferries (1 per 2 stopped at 32); with 3 promoted (60 left) it holds, so no
    /// ferry is demoted back (rcarmy: demote above the target); a small roster keeps 2 miners per 3 ferries
    #[test]
    fn body_ferries_reach_the_cap() {
        assert_eq!(body_ferry_target(80), SPARE_FERRY_CAP);
        assert_eq!(body_ferry_target(75), SPARE_FERRY_CAP);
        assert_eq!(body_ferry_target(30), 20);
        assert_eq!(body_ferry_target(0), 3);
    }
    /// a saved roster naming a deleted job loads (re-mapped), never as an empty roster
    #[test]
    fn feeders_load_back_as_feeders() {
        let mut s = Shared::default();
        s.roster = vec![Member { name: "Fee".into(), job: Job::Feeder, stage: stage::DONE, retired: false, site: None, anvil: None }];
        let disk: Vec<Member> = s.roster.iter().cloned().map(|mut m| { if m.job == Job::Feeder { m.job = Job::Miner; m.site = Some(crate::crafter2::FEEDER_SITE.into()); } m }).collect();
        let (r, _) = parse_roster(&serde_json::to_string(&disk).unwrap());
        assert_eq!(r[0].job, Job::Feeder);
    }
    #[test]
    fn roster_with_a_deleted_job_still_loads() {
        let t = r#"[{"name":"Ada","job":"Crafter","stage":9},{"name":"Bo","job":"Quester","stage":0,"site":"x"},{"name":"Cy","job":"Ferry","stage":9},{"name":"Di","job":"Nonsense"}]"#;
        let (r, notes) = parse_roster(t);
        assert_eq!(r.iter().map(|m| (m.name.as_str(), m.job)).collect::<Vec<_>>(), vec![("Ada", Job::Crafter), ("Bo", Job::Woodcutter), ("Cy", Job::Runner)]);
        assert!(r[1].site.is_none(), "a re-mapped fleet bot gets a fresh site");
        assert_eq!(notes.len(), 3, "{notes:?}");
    }
    /// the live rosters (ROSTERS=dir with roster-*.json copied from the pods) parse without losing anyone
    #[test]
    #[ignore]
    fn live_rosters_parse() {
        let dir = std::env::var("ROSTERS").unwrap();
        for e in std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("roster-")) {
            let t = std::fs::read_to_string(e.path()).unwrap();
            let n = serde_json::from_str::<Vec<serde_json::Value>>(&t).unwrap().len();
            let (r, notes) = parse_roster(&t);
            println!("{:?}: {n} entries → {} members; {notes:?}", e.file_name(), r.len());
            assert_eq!(r.len(), n);
        }
    }
    fn runner(stage: u8) -> Member { Member { name: "R".into(), job: Job::Runner, stage, retired: false, site: None, anvil: None } }
    fn at_aubury(inv: Vec<(u16, u32)>) -> World {
        let mut w = World::default(); w.me.pos = Some((3253, 3401, 0)); w.inv.slots = inv.into_iter().map(Some).collect(); w
    }

    /// Shale: no package, standing at Aubury, talking (his rune-shop chat): not promoted
    #[test]
    fn aubury_not_promoted_on_position() {
        let mut w = at_aubury(vec![]); w.chat = Some(1);
        w.texts.insert(1, "Do you want to buy some runes?".into());
        assert_eq!(update_stage(&runner(stage::AUBURY), &w), None);
    }

    /// promoted on Aubury's own mesbox
    #[test]
    fn aubury_promoted_on_mesbox() {
        let mut w = at_aubury(vec![]); w.chat = Some(1);
        w.texts.insert(2, "You hand Aubury the research package.".into());
        assert_eq!(update_stage(&runner(stage::AUBURY), &w), Some(stage::SEDRIDOR2));
    }

    /// the server refuses Aubury's teleport (quest varp lost): back to the Duke
    #[test]
    fn rune_mysteries_refusal_redoes_the_quest() {
        let mut w = at_aubury(vec![]);
        w.recent.push_back((1, "You need to have completed the Rune Mysteries Quest to use this feature.".into()));
        assert_eq!(update_stage(&runner(stage::DONE), &w), Some(stage::DUKE));
        w.recent.push_back((2, "Congratulations! Quest complete!".into()));
        assert_eq!(update_stage(&runner(stage::DONE), &w), None);
    }

    /// varp 5 on the server (notes given, completion lost): Sedridor asks for the notes; go fetch them again
    #[test]
    fn sedridor_asking_for_notes_means_varp5() {
        let mut w = World::default(); w.chat = Some(1);
        w.texts.insert(1, "May I have his notes then?".into());
        assert_eq!(update_stage(&runner(stage::SEDRIDOR1), &w), Some(stage::SEDRIDOR2));
        assert_eq!(update_stage(&runner(stage::AUBURY), &w), Some(stage::SEDRIDOR2));
    }

    /// Edda: an air talisman from a desk, no notes ever handed in: not done
    #[test]
    fn talisman_alone_is_not_done() {
        let w = at_aubury(vec![(AIR_TALISMAN, 1)]);
        assert_eq!(update_stage(&runner(stage::SEDRIDOR2), &w), None);
        let mut w = w; w.texts.insert(3, "You hand the head wizard the research notes.|He hands you back the Air Talisman.".into());
        assert_eq!(update_stage(&runner(stage::SEDRIDOR2), &w), Some(stage::DONE));
    }

    /// at SEDRIDOR2 with no notes, Aubury's rune shop means varp 3 (package lost): back a step
    #[test]
    fn rune_shop_at_sedridor2_heals_to_aubury() {
        let mut w = at_aubury(vec![]); w.main_if = Some(IF_SHOP);
        assert_eq!(update_stage(&runner(stage::SEDRIDOR2), &w), Some(stage::AUBURY));
    }
}

#[cfg(test)]
mod plant_turn_tests {
    use super::*;
    fn world_at(x: i32) -> World {
        let mut w = World::default();
        w.me.pos = Some((x, 3200, 0));
        w.npcs.list = vec![rs_proto::npc::Npc { nid: 7, ntype: crate::events::NPC_PLANT, x: 3200, z: 3200, anim: 0, anim_n: 0, face: 0xffff }];
        w
    }
    fn shared() -> Arc<Mutex<Shared>> {
        let mut s = Shared::default();
        for (n, x) in [("Near", 3201), ("Owner", 3198)] {
            let mut l = Live::default(); l.online = true; l.pos = Some((x, 3200, 0)); s.live.insert(n.into(), l);
        }
        Arc::new(Mutex::new(s))
    }
    /// A plant's rotation must not starve its owner (Wyn Weaver died beside #10324, 2026-11-22): the closest bot goes first,
    /// its "not here for you" takes it out of the rotation at once, and the next bot has the turn. After
    /// PLANT_ANYONE_SECS anyone that wasn't turned down may go whatever the rotation says.
    #[test]
    fn rotation_reaches_the_owner() {
        let sh = shared();
        let (mut ea, mut eb) = (crate::events::EventCtl::default(), crate::events::EventCtl::default());
        let (wa, wb) = (world_at(3201), world_at(3198));
        assert!(events_observe("Near", &wa, &sh, &mut ea).1.contains(&7), "closest first");
        assert!(!events_observe("Owner", &wb, &sh, &mut eb).1.contains(&7), "farther bot waits");
        ea.trying.push(7);
        events_observe("Near", &wa, &sh, &mut ea);
        assert!(!events_observe("Owner", &wb, &sh, &mut eb).1.contains(&7), "a try in flight holds the turn");
        ea.not_mine.push(7); // "It's not here for you."
        events_observe("Near", &wa, &sh, &mut ea);
        assert!(events_observe("Owner", &wb, &sh, &mut eb).1.contains(&7), "turned down: the owner's turn");
        // a closest bot that never answers (stuck): after PLANT_ANYONE_SECS the farther one goes anyway
        let sh = shared();
        let mut ea = crate::events::EventCtl::default();
        events_observe("Near", &wa, &sh, &mut ea);
        ea.trying.push(7);
        events_observe("Near", &wa, &sh, &mut ea);
        sh.lock().rand_events.get_mut(&7).unwrap().first -= Duration::from_secs(PLANT_ANYONE_SECS + 1);
        assert!(events_observe("Owner", &wb, &sh, &mut eb).1.contains(&7), "after the grace anyone may try");
    }

    /// Pyrite (Miner, Catherby 2813,3434, 0 coins, 27 essence) and a Kandarin landing: every army trip east is a fare gate, never a Travel or rec_ Route
    #[test]
    fn fragile_west_bot_trips_east_are_gated() {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for s in [0u8, 1, 2, 3] { w.stats.insert(s, (1154, 10)); }
        let rt: Routes = HashMap::new();
        for pos in [(2813, 3434, 0), (2516, 3423, 0)] {
            w.me.pos = Some(pos);
            let v = travel_to(&w, &rt, VAR_BANK, 1, "the Varrock east bank");
            assert!(matches!(&v, Some(v) if !v.iter().any(|a| matches!(a, Action::Travel(_) | Action::Route(_)))), "{pos:?}: {v:?}");
            let v = to_tower(&w, &rt);
            assert!(!v.iter().any(|a| matches!(a, Action::Travel(_) | Action::Route(_))), "{pos:?}: {v:?}");
        }
        w.me.pos = Some((3000, 3200, 0));
        assert!(!mountain_fragile(&w));
    }

    /// the guard's refusal is no failure (FailKind::Mountain, no relog count) and the next plan is the fare gate, whatever the job planner wanted
    #[test]
    fn mountain_refusal_gates_the_next_plan() {
        let f = crate::exec::Fail::new("walk to 2846,3453 crosses White Wolf Mountain and the bot is fragile at Some((2813, 3434, 0)); refused".into(), None);
        assert_eq!(f.kind, crate::exec::FailKind::Mountain);
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for s in [0u8, 1, 2, 3] { w.stats.insert(s, (1154, 10)); }
        w.me.pos = Some((2813, 3434, 0));
        let rt: Routes = HashMap::new();
        assert!(mountain_gated("Ivo Test", &w, &rt).is_none());
        let l = mountain_refused("Ivo Test", "walk");
        assert!(l.contains("walk"));
        let v = mountain_gated("Ivo Test", &w, &rt).expect("gated");
        assert!(!v.iter().any(|a| matches!(a, Action::Travel(_) | Action::Route(_))), "{v:?}");
        w.inv.slots[0] = Some((COINS, 500));
        assert!(mountain_gated("Ivo Test", &w, &rt).is_none(), "fares in hand clear the gate");
        assert!(mountain_gated("Ivo Test", &w, &rt).is_none());
    }

    #[test]
    fn fragile_kandarin_landings_get_no_mountain_rec_route() {
        let mk = |pts: &[(i32, i32)]| crate::routes::Route { level: 0, steps: pts.iter().map(|p| crate::routes::Step::Walk(p.0, p.1)).collect(), target: *pts.last().unwrap(), from: pts[0], exact: false };
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for s in [0u8, 1, 2, 3] { w.stats.insert(s, (1154, 10)); }
        let mut rt: Routes = HashMap::new();
        rt.insert("rec_29".into(), mk(&[(2622, 3293), (2800, 3450), (2900, 3500)]));
        rt.insert("rec_24".into(), mk(&[(2516, 3423), (2800, 3450), (2900, 3500)]));
        rt.insert("rec_1".into(), mk(&[(3200, 3200), (3250, 3250)]));
        for pos in [(2622, 3293, 0), (2516, 3423, 0)] {
            w.me.pos = Some(pos);
            assert!(!crate::recovery::safe_route(&w, &rt, "rec_29") && !crate::recovery::safe_route(&w, &rt, "rec_24"));
            assert!(crate::recovery::safe_route(&w, &rt, "rec_1"));
            let v = to_tower(&w, &rt);
            assert!(!v.iter().any(|a| matches!(a, Action::Route(r) if r.starts_with("rec_"))), "{pos:?}: {v:?}");
        }
    }

    #[test]
    fn kandarin_landing_never_walks_the_mountain_recovery_route() {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((2615, 3207, 0)); // Ardougne, after a Genie's teleport
        for s in [0u8, 1, 2, 3] { w.stats.insert(s, (1154, 10)); }
        assert!(mountain_fragile(&w));
        let rt: Routes = HashMap::new();
        let v = to_tower(&w, &rt);
        assert!(!v.iter().any(|a| matches!(a, Action::Route(r) if r.starts_with("rec_"))), "{v:?}");
        // upstairs on a teleport spot (Ren Onyx, Thormac's tower level 2, 2026-11-23): the plan picked rec_25 there, and the
        // route carried him down and over the mountain to his death
        w.me.pos = Some((2700, 3403, 2));
        assert!(mountain_fragile(&w));
        w.me.pos = Some((2615, 3207, 0));
        // a sturdy fighter and a bot east of the mountain are not held back
        for s in [0u8, 1, 2, 3] { w.stats.insert(s, (273_742, 60)); }
        for i in 0..20 { w.inv.slots[i] = Some((379, 1)); } // lobsters: the food counts as hitpoints to spend
        assert!(!mountain_fragile(&w), "a sturdy bot with food may cross");
        w.inv.slots = vec![None; 28];
        for s in [0u8, 1, 2, 3] { w.stats.insert(s, (1154, 10)); }
        w.me.pos = Some((3000, 3200, 0));
        assert!(!mountain_fragile(&w));
    }
}

#[cfg(test)]
mod spare_talisman_tests {
    use super::*;
    fn member(name: &str, job: Job) -> Member { Member { name: name.into(), job, stage: stage::DONE, retired: false, site: None, anvil: None } }
    fn live(region: &str, pos: (i32, i32), inv: Vec<(u16, u32)>) -> Live {
        let mut l = Live::default(); l.online = true; l.region = region.into(); l.pos = Some((pos.0, pos.1, 0)); l.inv = inv; l
    }
    /// A spare talisman goes to the nearest empty-handed, talisman-less miner on the surface; never to a ferry, a miner in the
    /// mine, one carrying essence, or one that already holds a talisman.
    #[test]
    fn spare_goes_to_nearest_empty_surface_miner() {
        let (ox, oz) = site().outside;
        let mut s = Shared::default();
        for (n, j, l) in [
            ("Ferry", Job::BankFerry, live("Surface", (ox + 1, oz), vec![])),
            ("InMine", Job::Miner, live("Mine", (ox + 2, oz), vec![])),
            ("Laden", Job::Miner, live("Surface", (ox + 3, oz), vec![(ESSENCE, 27)])),
            ("Armed", Job::Miner, live("Surface", (ox + 4, oz), vec![(site().talisman, 1)])),
            ("Far", Job::Miner, live("Surface", (ox + 90, oz), vec![(1265, 1)])),
            ("Near", Job::Miner, live("Surface", (ox + 20, oz - 5), vec![])),
        ] { s.roster.push(member(n, j)); s.live.insert(n.into(), l); }
        assert_eq!(spare_talisman_taker(&s).as_deref(), Some("Near"));
        s.live.get_mut("Near").unwrap().online = false;
        assert_eq!(spare_talisman_taker(&s).as_deref(), Some("Far"));
        s.roster.retain(|m| m.name != "Far");
        assert_eq!(spare_talisman_taker(&s), None);
        // givers wait for the taker only once it is near the ruins
        s.talisman_debt = Some(("Far".into(), Instant::now()));
        s.live.get_mut("Far").unwrap().pos = Some((ox + 90, oz, 0));
        assert!(!donor_near(&s));
        s.live.get_mut("Far").unwrap().pos = Some((ox + 30, oz, 0));
        assert!(donor_near(&s));
    }
}

#[cfg(test)]
mod trade_tick_tests {
    use super::*;
    fn out() -> Out { Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0])) }
    /// the same packets sent by hand (Out encrypts each opcode: compare whole buffers from the same seed)
    fn buttons(coms: &[u16]) -> Vec<u8> { let mut o = out(); for c in coms { o.if_button(*c); } o.buf }
    fn member(name: &str, job: Job) -> Member { Member { name: name.into(), job, stage: stage::DONE, retired: false, site: None, anvil: None } }
    fn shared() -> Arc<Mutex<Shared>> {
        let mut s = Shared::default();
        s.roster = vec![member("Lord", Job::Crafter), member("Gia", Job::BankFerry)];
        for (n, pid) in [("Lord", 9), ("Gia", 4)] { let mut l = Live::default(); l.online = true; l.pid = Some(pid); l.region = format!("{:?}", site().region); s.live.insert(n.into(), l); }
        s.trade.current = Some("Gia".into());
        Arc::new(Mutex::new(s))
    }
    fn ess(n: usize) -> rs_proto::inv::Inv { rs_proto::inv::Inv { slots: (0..n).map(|_| Some((ESSENCE, 1))).collect() } }

    /// the giver's request rides the crafter's bind anim in its own frames: frame C+4, whatever the wall clock says
    #[test]
    fn giver_request_on_the_anim_frame() {
        let mut w = World::default();
        w.player_anim.insert(9, (ANIM_RUNECRAFT, 100));
        let fresh = Some(Instant::now()); // a wall-clock rule would say "not yet" for 2.1 s
        w.frames = 103; assert_eq!(giver_delay_over(&w, 9, fresh), (false, true));
        w.frames = 104; assert_eq!(giver_delay_over(&w, 9, fresh), (true, true));
        // another anim, someone else's, or one long ago: the wall clock decides
        w.frames = 120; assert_eq!(giver_delay_over(&w, 9, fresh), (false, false));
        assert_eq!(giver_delay_over(&w, 9, None), (true, false));
        w.frames = 104; w.player_anim.insert(9, (866, 100)); assert_eq!(giver_delay_over(&w, 9, fresh), (false, false));
    }

    /// wrong login order (crafter read first): the giver is still on the main screen the frame after its accept, so it
    /// sends one blind confirm; a later change to the crafter's offer (a rune stack) is accepted at once
    #[test]
    fn giver_blind_confirm_and_reaccept() {
        let sh = shared();
        let mut tc = TradeCtl::default();
        let mut w = World::default();
        w.main_if = Some(IF_TRADEMAIN); w.trade_mine = ess(27); w.frames = 50;
        let mut o = out(); runner_trade("Gia", &w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert_eq!(o.buf, buttons(&[COM_TRADEMAIN_ACCEPT]), "accept");
        let mut o = out(); runner_trade("Gia", &w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert!(o.buf.is_empty(), "same frame: nothing more");
        w.frames = 51;
        let mut o = out(); runner_trade("Gia", &w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert_eq!(o.buf, buttons(&[COM_TRADECONFIRM_ACCEPT]), "blind confirm the frame after");
        w.frames = 52;
        let mut o = out(); runner_trade("Gia", &w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert!(o.buf.is_empty(), "only once");
        w.trade_other = rs_proto::inv::Inv { slots: vec![Some((BODY_RUNE, 100_000))] };
        let mut o = out(); runner_trade("Gia", &w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert_eq!(o.buf, buttons(&[COM_TRADEMAIN_ACCEPT]), "the crafter's runes reset our accept: accept again now");
    }

    #[test]
    fn busy_giver_gives_up_its_spot() {
        let sh = shared();
        let mut s = sh.lock();
        let q = s.desk(Desk::Crafter);
        q.current = Some("Gia".into());
        q.queue.push_back("Gia".into()); q.queue.push_back("Bo".into());
        assert!(release_crafter_spot(&mut s, "Gia"));
        let q = s.desk(Desk::Crafter);
        assert!(q.current.is_none());
        assert_eq!(q.queue.iter().collect::<Vec<_>>(), vec!["Bo"]);
        assert!(!release_crafter_spot(&mut s, "Gia"), "nothing left to release");
        assert_eq!(s.desk(Desk::Crafter).queue.len(), 1, "others keep their place");
    }

    #[test]
    fn random_events_are_not_blind_failures() {
        assert!(event_killed(None, 100, Some(6554), false), "the strange box is open");
        assert!(event_killed(None, 100, None, true), "a dialog is open");
        assert!(event_killed(Some(95), 100, None, false), "an event op just went out");
        assert!(!event_killed(None, 100, None, false));
        assert!(!event_killed(Some(50), 100, Some(IF_TRADECONFIRM), false));
        let sh = shared();
        let mut w = World::default();
        w.frames = 14; w.main_if = Some(6554);
        { let mut s = sh.lock(); s.main.blind = Some((11, "Gia".into(), 1000)); }
        assert_eq!(blind_craft_frame(&w, 0, 0, &sh), None);
        let s = sh.lock(); assert_eq!(s.main.blind_event, 1); assert_eq!(s.main.blind_fail, 0); assert_eq!(s.main.blind_skip, 0);
    }

    #[test]
    fn plant_pick_kills_are_not_blind_failures() {
        assert!(plant_killed(Some(100), 105));
        assert!(plant_killed(Some(105), 105));
        assert!(!plant_killed(Some(100), 113));
        assert!(!plant_killed(Some(106), 105));
        assert!(!plant_killed(None, 105));
        let sh = shared();
        let mut w = World::default();
        w.frames = 14;
        { let mut s = sh.lock(); s.main.blind = Some((11, "Gia".into(), 1000)); s.main.plant_pick_f = Some(5); }
        assert_eq!(blind_craft_frame(&w, 0, 0, &sh), None);
        let s = sh.lock(); assert_eq!(s.main.blind_plant, 1); assert_eq!(s.main.blind_fail, 0); assert_eq!(s.main.blind_skip, 0);
    }

    /// the crafter seeing the offer after its blind accept (it was read first) accepts and confirms in one batch
    #[test]
    fn crafter_accepts_and_confirms_on_the_offer() {
        let sh = shared();
        let mut tc = TradeCtl::default();
        let mut w = World::default();
        w.main_if = Some(IF_TRADEMAIN);
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert_eq!(o.buf, buttons(&[COM_TRADEMAIN_ACCEPT]), "blind accept at open");
        w.trade_other = ess(27);
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert_eq!(o.buf, buttons(&[COM_TRADEMAIN_ACCEPT, COM_TRADECONFIRM_ACCEPT]), "accept + confirm");
    }

    /// giver read first (our blind accept survived): the confirm screen's first frame carries the confirm and the altar
    /// click in one batch; after a re-accept on the offer (order unknown) only the confirm
    #[test]
    fn crafter_blind_craft_only_in_the_known_order() {
        let sh = shared();
        let mut tc = TradeCtl::default();
        let mut w = World::default();
        w.main_if = Some(IF_TRADEMAIN); w.frames = 10;
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert_eq!(o.buf, buttons(&[COM_TRADEMAIN_ACCEPT]), "blind accept at open");
        w.main_if = Some(IF_TRADECONFIRM); w.frames = 11; // (live: the offer never shows in trade_other on this path)
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        let a = site().altar;
        let mut want = out(); want.if_button(COM_TRADECONFIRM_ACCEPT); want.op_loc_here(1, a.0, a.1, a.2);
        assert_eq!(o.buf, want.buf, "confirm + altar click");
        assert_eq!(sh.lock().main.blind.as_ref().map(|b| b.0), Some(11));
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert!(o.buf.is_empty(), "once");
        // a think between the two screens (no window) doesn't lose the proof
        let mut tc2 = TradeCtl::default();
        w.main_if = Some(IF_TRADEMAIN); w.trade_other = ess(0); w.frames = 30; sh.lock().main.blind = None;
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc2, Desk::Crafter);
        tc2.seen = Some(Instant::now()); w.main_if = None;
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc2, Desk::Crafter);
        w.main_if = Some(IF_TRADECONFIRM); w.frames = 31;
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc2, Desk::Crafter);
        assert_eq!(o.buf, want.buf, "confirm + altar click after a gap think");
        w.frames = 11; sh.lock().main.blind = None;
        // order unknown: the offer reset our accept and we accepted again on it
        sh.lock().main.blind = None;
        let mut tc = TradeCtl::default();
        w.main_if = Some(IF_TRADEMAIN); w.trade_other = ess(0);
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        w.trade_other = ess(27);
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        w.main_if = Some(IF_TRADECONFIRM);
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert_eq!(o.buf, buttons(&[COM_TRADECONFIRM_ACCEPT]), "no click when the order is unknown");
        assert!(sh.lock().main.blind.is_none());
        // after a failed blind craft: off for a while
        sh.lock().main.blind_skip = 1;
        let mut tc = TradeCtl::default();
        w.main_if = Some(IF_TRADEMAIN); w.trade_other = ess(0); w.frames = 20;
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        w.main_if = Some(IF_TRADECONFIRM); w.frames = 21;
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert_eq!(o.buf, buttons(&[COM_TRADECONFIRM_ACCEPT]), "blind crafts off after a failure");
        assert_eq!(sh.lock().main.blind_skip, 0, "the skipped cycle counted down");
    }

    #[test]
    fn blind_backoff_doubles_to_the_old_ten_minutes() {
        let v: Vec<u32> = (1..=8).map(blind_skip_cycles).collect();
        assert_eq!(v, vec![3, 6, 12, 24, 48, 85, 85, 85]);
        assert_eq!(blind_skip_cycles(0), 3);
        assert_eq!(blind_skip_cycles(u32::MAX), 85);
    }

    #[test]
    fn blind_failures_in_a_window_double_and_a_quiet_one_resets() {
        let sh = shared();
        let mut w = World::default();
        let fail = |w: &mut World, f: u64| { sh.lock().main.blind = Some((f, "Gia".into(), 1000)); w.frames = f + 2; blind_craft_frame(w, 0, 0, &sh); };
        fail(&mut w, 10); assert_eq!(sh.lock().main.blind_skip, 3);
        fail(&mut w, 20); assert_eq!(sh.lock().main.blind_skip, 6);
        fail(&mut w, 30); assert_eq!(sh.lock().main.blind_skip, 12);
        sh.lock().main.blind_fail_at = Some(Instant::now() - BLIND_STREAK_WINDOW - Duration::from_secs(1));
        fail(&mut w, 40); assert_eq!(sh.lock().main.blind_skip, 3, "a failure after a quiet window starts over");
    }

    /// the frame after a blind craft: xp without essence lands the trade (rated with a 0-tick craft); nothing is a failure
    #[test]
    fn blind_craft_lands_on_the_xp() {
        let sh = shared();
        let mut w = World::default();
        w.frames = 12;
        sh.lock().main.blind = Some((11, "Gia".into(), 1000));
        { let mut s = sh.lock(); s.main.f_land = Some(4); s.main.f_xp = Some(4); s.main.f_open = Some(10); }
        let gain = 27 * site().xp10 / 10; w.stats.insert(STAT_RUNECRAFT, (1000 + gain, 99));
        assert_eq!(blind_craft_frame(&w, 0, 0, &sh), Some(27));
        { let s = sh.lock(); assert!(s.main.blind.is_none()); assert_eq!(s.main.blind_ok, 1); assert_eq!(s.trade.current, None); assert_eq!(s.main.rates.back().map(|r| (r.2, r.5)), Some((0, 8))); }
        sh.lock().trade.current = Some("Gia".into());
        sh.lock().main.blind = Some((12, "Gia".into(), 1000 + gain));
        w.frames = 13;
        assert_eq!(blind_craft_frame(&w, 0, 0, &sh), None);
        assert!(sh.lock().main.blind.is_some(), "the next frame's updates may still be on their way");
        w.frames = 14;
        assert_eq!(blind_craft_frame(&w, 0, 0, &sh), None);
        let s = sh.lock(); assert_eq!(s.main.blind_fail, 1); assert_eq!(s.main.blind_skip, 3); assert!(s.main.blind.is_none());
    }

    /// the crafter's own plant beside him: picked once ripe (46 frames after first seen), retried 3 frames after a pick, never
    /// once picked; a diagonal plant is left to the generic event plan
    #[test]
    fn crafter_plant_picked_once_ripe() {
        let sh = shared();
        let mut w = World::default();
        w.me.pos = Some((2523, 4833, 0));
        w.npcs.list.push(rs_proto::npc::Npc { nid: 77, ntype: crate::events::NPC_PLANT, x: 2523, z: 4834, anim: 0, anim_n: 0, face: 0xffff });
        w.frames = 100; assert_eq!(crafter_plant_due(&w, &sh, "Lord", true), None, "just sprung");
        w.frames = 145; assert_eq!(crafter_plant_due(&w, &sh, "Lord", true), None);
        w.frames = 146; assert_eq!(crafter_plant_due(&w, &sh, "Lord", true), Some(77), "ripe");
        w.frames = 147; assert_eq!(crafter_plant_due(&w, &sh, "Lord", true), None, "one pick in flight");
        w.frames = 149; assert_eq!(crafter_plant_due(&w, &sh, "Lord", true), Some(77), "not ready after all: again");
        w.msg_seq += 1; w.recent.push_back((w.msg_seq, "You pick the fruit from the plant.".into()));
        w.frames = 160; assert_eq!(crafter_plant_due(&w, &sh, "Lord", true), None, "picked");
        // a diagonal plant is ours to slot too (#9743 killed Runelord from there)
        w.npcs.list[0].x = 2524; w.npcs.list[0].nid = 78;
        w.frames = 300; assert_eq!(crafter_plant_due(&w, &sh, "Lord", true), None, "just sprung");
        w.frames = 346; assert_eq!(crafter_plant_due(&w, &sh, "Lord", true), Some(78), "diagonal, ripe");
        // not a free tick (trading all the time): held until urgent, then picked whatever he is doing
        w.npcs.list[0].x = 2522; w.npcs.list[0].nid = 79;
        w.frames = 400; let _ = crafter_plant_due(&w, &sh, "Lord", false);
        w.frames = 460; assert_eq!(crafter_plant_due(&w, &sh, "Lord", false), None, "ripe but no free tick yet");
        w.frames = 466; assert_eq!(crafter_plant_due(&w, &sh, "Lord", false), Some(79), "urgent: 24 ticks before it turns hostile");
    }

    #[test]
    fn plant_pick_decision() {
        assert!(!plant_pick_now(45, None, true), "not ripe");
        assert!(plant_pick_now(46, None, true));
        assert!(!plant_pick_now(50, None, false), "ripe, busy cycle: wait for a free tick");
        assert!(plant_pick_now(66, None, false), "urgent");
        assert!(!plant_pick_now(70, Some(2), false), "pick in flight");
        assert!(plant_pick_now(70, Some(3), false), "retry");
    }

    /// in the frame between the two trade screens the crafter never answers a request (it closed every mule hand-over)
    #[test]
    fn crafter_no_answer_in_the_window_gap() {
        let sh = shared();
        sh.lock().trade.req = Some(("Gia".into(), Instant::now()));
        let w = World::default();
        let mut tc = TradeCtl { seen: Some(Instant::now()), ..Default::default() };
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert!(o.buf.is_empty(), "answered in the window gap");
        tc.seen = None;
        let mut o = out(); desk_tick(&w, &mut o, &sh, &mut tc, Desk::Crafter);
        assert!(!o.buf.is_empty(), "a request with no window recently: answered");
    }
}
