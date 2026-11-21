//! The curriculum fleet (docs/CURRICULUM.md): bots levelling across the board, spread wide over many small work sites.
//! Runs inside rcarmy (one process, roster, control/status file and hot reload): the jobs Quartermaster, Gatherer,
//! Quester, Woodcutter, Digger and Fisher (`Job::is_fleet`) are planned here instead of by the RC planner.
//!
//! Doric's Quest is the first quest. It needs 6 clay, 4 copper ore and 2 iron ore (Mining 15), so a **Quartermaster**
//! stands at the Falador west bank holding bank notes of all three, fed by **Gatherers** who mine at Rimmington, note
//! their ore at that bank and trade it over. Each **Quester** takes a kit (notes), un-notes it at the bank, and talks to
//! Doric twice (start, then hand-over). Every other fleet bot works a woodcut/mine/fish site (least loaded first), and is
//! drafted for Doric while quester slots are free and kits are in stock.
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::army::{Job, Member, Shared};
use crate::events::EventCtl;
use crate::webwalk::render::Goal;
use crate::webwalk::service::Lookup;
use crate::exec::{Action, BankOp, Cond, Exec, Status};
use crate::ids::*;
use crate::net::Out;
use crate::routes::{Route, Step};
use crate::world::{Region, World};

pub const PASS: &str = "rsarmy-fleet";
// objs (content pack/obj.pack)
pub const CLAY: u16 = 434;
pub const CERT_CLAY: u16 = 435;
pub const COPPER: u16 = 436;
pub const CERT_COPPER: u16 = 437;
pub const TIN: u16 = 438;
pub const IRON: u16 = 440;
pub const CERT_IRON: u16 = 441;
pub const NET: u16 = 303;
pub const AXE: u16 = 1351;
/// Gerrant's Fishing Supplies, Port Sarim (3013,3225): stock slot 0 = net (5 gp)
pub const NPC_GERRANT: u16 = 558;
pub const TINDERBOX: u16 = 590;
pub const NPC_DORIC: u16 = 284;
/// trademain:otherplayer ("Trading With: <name>", interface.pack 3417): who the open trade window is really with
const COM_TRADE_OTHERPLAYER: u16 = 3417;
pub const STAT_WOODCUTTING: u8 = 8;
pub const STAT_FISHING: u8 = 10;
pub const STAT_COOKING: u8 = 7;
/// raw shrimps, raw anchovies (small net)
pub const RAW_FISH: [u16; 2] = [317, 321];
/// shrimps, anchovies, burnt fish: a cook drops each one alongside its next cook click (same tick, free)
pub const COOKED_FISH: [u16; 3] = [315, 319, 323];
/// a fisher joins the line only if it's shorter than this many per cook at the desk; otherwise it drops the catch and
/// keeps fishing (fishing xp never waits on the cooks)
const COOK_LINE: usize = 2;
/// a fisher that stood at the desk this long without its trade drops the catch
const COOK_WAIT: Duration = Duration::from_secs(120);
pub const STAT_THIEVING: u8 = 17;
pub const STAT_SMITHING: u8 = 13;
pub const STAT_FLETCHING: u8 = 9;
// ---- fletching (user, 2026-11-20): woodcutters fletch their logs. Only normal logs make arrow shafts (cut_logs.dbrow:
// 15 a log, Fletching 1); oak and willow logs make bows only (oak shortbow 20 / longbow 25, willow 35 / 40)
pub const KNIFE: u16 = 946;
pub const ARROW_SHAFT: u16 = 52;
pub const LOGS: u16 = 1511;
pub const OAK_LOGS: u16 = 1521;
pub const WILLOW_LOGS: u16 = 1519;
/// the make-menus (chat.rs2 skill_multi3 for normal logs: shafts / shortbow / longbow; skill_multi2 for oak and willow:
/// shortbow / longbow) and their Make X buttons (pack/interface.pack)
const IF_MULTI3: u16 = 8880;
const MULTI3_MAKEX_SHAFTS: u16 = 8886;
const IF_MULTI2: u16 = 8866;
const MULTI2_MAKEX_SHORT: u16 = 8871;
const MULTI2_MAKEX_LONG: u16 = 8875;
/// the only knife spawn near the woodcutting sites: upstairs in a Varrock house (m50_53 OBJ, 1 18 26; respawn 100 ticks
/// scaled by the player count, ~50 s at 500 players). The Cutler stands on it and hands the knives out there.
pub const KNIFE_SPOT: (u8, i32, i32) = (1, 3218, 3418);
/// shafts a woodcutter carries before it banks them (they stack in one slot; a death drops them)
const SHAFT_BANK: u32 = 3000;
/// the knives the Cutler keeps in stock (one slot each)
const KNIFE_STOCK: u32 = 24;
pub const HAMMER: u16 = 2347;
pub const BRONZE_BAR: u16 = 2349;
/// the furnace's bar menu (smelting.if, a chat interface) and its "Smelt 10" bronze button (smelting:com_13)
const IF_SMELTING: u16 = 2400;
const COM_SMELT_BRONZE_10: u16 = 2807;
/// the anvil menu (smithing.if, main) and its item columns (smithing:column1..5; inv_button3 = Make 10)
const IF_SMITHING: u16 = 994;
const COM_SMITH_COL1: u16 = 1119;
const COM_SMITH_COL2: u16 = 1120;
const COM_SMITH_COL3: u16 = 1121;
pub const IRON_BAR: u16 = 2351;
/// Falador's furnace (26 tiles from the west bank, where the Quartermaster holds the iron notes)
const FAL_FURNACE: [i32; 3] = [2781, 2975, 3368];
/// Varrock west bank booth and its anvils' bank side
const VAR_W_BOOTH: (u16, i32, i32) = (2213, 3186, 3436);
/// iron bars banked before a smelter takes them to the anvils
const SMITH_AT: u32 = 100;
/// Doric wants 6 clay, 4 copper ore, 2 iron ore: the kit, as (note, ore, count)
pub const KIT: [(u16, u16, u32); 3] = [(CERT_CLAY, CLAY, 6), (CERT_COPPER, COPPER, 4), (CERT_IRON, IRON, 2)];
/// never dropped or banked by the jobs
/// every pickaxe tier (iron 1267 … rune 1275): a better one rides in the inventory (bots can't wield steel+ at Attack 1;
/// mining.rs2's pickaxe_checker takes the best held or worn), so it must never be dropped or banked as junk
pub const PICKAXES: [u16; 6] = [BRONZE_PICKAXE, 1267, 1269, 1273, 1271, 1275];
/// what the Quartermaster trades: the three note stacks (kits out, gatherers' and Diggers' notes in, iron to the smelters)
const QM_TRADES: [u16; 3] = [CERT_CLAY, CERT_COPPER, CERT_IRON];
pub const KEEP: [u16; 12] = [AXE, NET, BRONZE_PICKAXE, TINDERBOX, COINS, 1267, 1269, 1273, 1271, 1275, KNIFE, ARROW_SHAFT];

// ---------------------------------------------------------------- sites
#[derive(Deserialize, Clone, Debug)]
pub struct Site { pub name: String, pub kind: String, pub center: [i32; 2], #[serde(default)] pub locs: Vec<[i32; 3]>,
    #[serde(default)] pub npc: Option<u16>, #[serde(default)] pub cap: usize,
    /// the skill the site trains ("wc" | "fish" | "mine") and the level it needs (oaks 15, willows 30, iron 15)
    #[serde(default)] pub skill: String, #[serde(default)] pub min: u8,
    /// a tier of trees anywhere (gen-fleet-sites.py tree_tier, user 2026-11-20): no centre to walk to; each bot claims the
    /// nearest free tree from where it stands and web-walks to it (gather_op)
    #[serde(default)] pub spread: bool,
    /// a tool shop next to the site [npc, shop slot, x, z] and a bank booth [loc, x, z]: retool there (fleet.rs retool)
    #[serde(default)] pub shop: Option<[i32; 4]>, #[serde(default)] pub bank: Option<[i32; 3]>,
    /// npc types worked at the site (thieving: men and women)
    #[serde(default)] pub npcs: Vec<u16>,
    /// fishing: ranges/fires [loc, x, z] to cook the catch on (fleet.rs Fisher; gen-fleet-sites.py)
    #[serde(default)] pub cook: Vec<[i32; 3]>,
    /// the fish desk's room [x0, z0, x1, z1] and the tile to wait on inside it (cooks idle there; the line stands there)
    #[serde(default)] pub cook_room: Option<[i32; 4]>, #[serde(default)] pub cook_wait: Option<[i32; 2]>,
    /// where idle cooks stand (the range's approach tile); the fishers' line (swarm::line, named after the site) starts beside it
    #[serde(default)] pub cook_idle: Option<[i32; 2]>,
    /// iron: the bank booth [loc, x, z] the site's Hauler notes the ore at (gen-fleet-sites.py iron_sites)
    #[serde(default)] pub haul_bank: Option<[i32; 3]>,
    /// a regional hub ("ardougne"): the iron stays in the haul bank for local smelters, never walked to Falador
    #[serde(default)] pub hub: Option<String> }

#[derive(Deserialize, Clone, Debug)]
pub struct Smithy { pub mine: String, pub furnace: [i32; 3], pub anvils: Vec<[i32; 3]>, pub store: [i32; 2] }

#[derive(Deserialize, Clone, Debug)]
pub struct Sites { #[serde(default)] pub smithy: Option<Smithy>, pub dbank: [i32; 2], pub gerrant: [i32; 2], pub bob: [i32; 2], pub spawn: [i32; 2], pub qm_spot: [i32; 2], pub fal_w_booth: [i32; 3], pub doric: [i32; 2], pub gather: Site, pub sites: Vec<Site> }

impl Sites {
    pub fn site(&self, name: &str) -> Option<&Site> { self.sites.iter().find(|s| s.name == name) }
    pub fn qm(&self) -> (i32, i32) { (self.qm_spot[0], self.qm_spot[1]) }
    pub fn booth(&self) -> (u16, i32, i32) { (self.fal_w_booth[0] as u16, self.fal_w_booth[1], self.fal_w_booth[2]) }
}

static SITES: OnceLock<Sites> = OnceLock::new();
/// bots/data/fleet-sites.json (from bots/tools/gen-fleet-sites.py); loaded once at startup
pub fn load_sites(path: &str) -> anyhow::Result<()> {
    let s: Sites = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let _ = SITES.set(s);
    Ok(())
}
pub fn sites() -> &'static Sites { SITES.get().expect("fleet sites not loaded") }

// ---------------------------------------------------------------- shared state (army::Shared::fleet)
/// The Quartermaster's trade desk: one partner at a time, picked from the queue of bots standing at the desk.
#[derive(Default)]
pub struct Desk { pub queue: VecDeque<String>, pub current: Option<String>, pub picked: Option<Instant>, pub req: Option<(String, Instant)>,
    pub stock_before: [u32; 3],
    /// "Accepted trade." seen: book it once the inventory update lands (it can trail the message)
    pub done_at: Option<Instant> }

/// Which fleet work this process runs (control "fleet.mode"; user 2026-11-20: the woodcutters in their own pod).
/// `Wood`: woodcutters and the Cutler only (wc sites, no desks, no drafting into other jobs). `NoWood`: everything but
/// (never deals a wc site). `All`: one process runs the whole fleet.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum FleetMode { #[default] All, Wood, NoWood }
impl FleetMode {
    pub fn parse(s: &str) -> Self { match s { "wood" => FleetMode::Wood, "nowood" => FleetMode::NoWood, _ => FleetMode::All } }
    /// may this process deal a site of this kind?
    pub fn deals(self, kind: &str) -> bool { match self { FleetMode::All => true, FleetMode::Wood => kind == "wc", FleetMode::NoWood => kind != "wc" } }
}

#[derive(Default)]
pub struct FleetState {
    pub mode: FleetMode,
    pub desk: Desk,
    /// notes the Quartermaster holds: clay, copper, iron
    pub stock: [u32; 3],
    pub kits_given: u64,
    pub ore_in: [u64; 3],
    pub doric_done: u64,
    /// the fish desk: target number of cooks (control "fleet.cooks"), one trade desk per cook, raw fish taken in
    pub cooks: usize, pub cook_desks: HashMap<String, Desk>, pub fish_in: u64, pub fish_dropped: u64,
    /// cooks scale with demand between `cooks` (control, the floor) and `cooks_max`: cook_target is today's number
    pub cooks_max: usize, pub cook_target: usize, pub loads_turned_away: u64,
    /// bronze smiths to keep (control "fleet.smiths")
    pub smiths: usize,
    /// Haulers per iron site (control "fleet.haulers")
    pub haulers: usize,
    /// generic couriers to keep (control "fleet.carriers", courier.rs), drafted from the best Thieves
    pub carriers: usize,
    /// coins a worker is collecting at the treasury (a pickaxe purchase): name → the total it must hold. The desk gives
    /// the shortfall at the pick, and the worker is out of line once it holds the total (never paid twice)
    pub coin_need: HashMap<String, u32>,
    /// iron bars a questing Steel is collecting at the bar desk (The Knight's Sword: quest::role bar_ask): name → bars it
    /// must hold. Re-registered every think by the Steel at the desk (a hot reload rebuilds Shared)
    pub bar_need: HashMap<String, u32>,
    /// the bar keeper picked (sticky: the Steels' partner block stores bar_keeper()'s answer), and smiths found with no
    /// bars held or banked → when (skipped as keeper for BAR_DRY)
    pub bar_keeper: Option<String>,
    pub bar_dry: HashMap<String, Instant>,
    cook_check: Option<(Instant, u64, u32)>,
    /// the fishers' one line for all cooks (user, 2026-11-17): the next idle cook takes the head
    pub fish_line: VecDeque<String>,
    /// per bot: (woodcutting, fishing, mining, cooking, thieving, smithing) levels and xp
    pub stats: HashMap<String, ([u8; 6], [u32; 6])>,
    /// control file "fleet": {size, gatherers, questers}
    pub size: usize, pub gatherers: usize, pub questers: usize,
    /// "I can't reach that!" on resource locs: loc → (bot, when). A loc is skipped fleet-wide only on evidence from
    /// UNREACH_BOTS bots within UNREACH_FOR (unreachable()): one transient reply (a click mid-walk, the far side of a
    /// fence) marked all 9 willow_rimmington willows for good after the cutover restart (2026-11-17)
    pub unreachable: HashMap<(u16, i32, i32), Vec<(String, Instant)>>,
    /// deaths since start, keyed "<site or job> / <nearest npc type or ?>"
    pub deaths: HashMap<String, u64>,
    /// per bot: Fletching level (stat 9), once the server has sent it
    pub fletch: HashMap<String, u8>,
    /// knife collectors to keep (control "fleet.cutlers", default 1)
    pub cutlers: usize,
    /// woodcutters on their way to the knife desk → when they set out: at most the Cutler's stock go at once
    pub knife_claims: HashMap<String, Instant>,
    /// which bot works which tree/rock (swarm::claims): gather_op skips a full one
    pub claims: crate::claims::Claims,
}
const UNREACH_BOTS: usize = 2;
const UNREACH_FOR: Duration = Duration::from_secs(1200);
impl FleetState {
    /// record a "can't reach" from `who`; true when this makes the loc unreachable fleet-wide
    pub fn mark_unreachable(&mut self, loc: (u16, i32, i32), who: &str) -> bool {
        let was = self.is_unreachable(loc);
        let v = self.unreachable.entry(loc).or_default();
        v.retain(|(n, t)| n != who && t.elapsed() < UNREACH_FOR);
        v.push((who.to_string(), Instant::now()));
        !was && self.is_unreachable(loc)
    }
    fn is_unreachable(&self, loc: (u16, i32, i32)) -> bool {
        self.unreachable.get(&loc).is_some_and(|v| v.iter().filter(|(_, t)| t.elapsed() < UNREACH_FOR).count() >= UNREACH_BOTS)
    }
    /// the locs skipped fleet-wide now
    pub fn unreachable(&self) -> std::collections::HashSet<(u16, i32, i32)> {
        self.unreachable.keys().copied().filter(|l| self.is_unreachable(*l)).collect()
    }
}

/// Names: "<Given> <Trade>" (≤ 12 chars), a separate family from the RC army's mineral founders.
const TRADES: [&str; 24] = ["Smith", "Cooper", "Miller", "Baker", "Mason", "Carter", "Fisher", "Turner", "Tanner", "Potter", "Weaver",
    "Thatch", "Fletch", "Wright", "Sawyer", "Dyer", "Glazer", "Brewer", "Chandl", "Slater", "Forger", "Reeve", "Hewer", "Delver"];
pub fn names() -> Vec<String> {
    let mut v = vec![];
    for round in 0..crate::army::GIVEN.len() {
        for (ti, t) in TRADES.iter().enumerate() {
            let g = crate::army::GIVEN[(round + ti * 11) % crate::army::GIVEN.len()];
            let n = format!("{g} {t}");
            if n.len() <= 12 && !v.contains(&n) { v.push(n); }
        }
    }
    v
}

fn count(s: &Shared, j: Job) -> usize { s.roster.iter().filter(|m| m.job == j && !m.retired).count() }
fn fleet_size(s: &Shared) -> usize { s.roster.iter().filter(|m| m.job.is_fleet() && !m.retired).count() }
fn member_mut<'a>(s: &'a mut Shared, name: &str) -> Option<&'a mut Member> { s.roster.iter_mut().find(|m| m.name == name) }

/// Deal a woodcut/mine/fish site: least loaded relative to its cap (over cap when every site is full).
fn skill_level(s: &Shared, name: &str, skill: &str) -> u8 {
    let l = s.fleet.stats.get(name).map(|x| x.0).unwrap_or([1; 6]);
    match skill { "wc" => l[0], "fish" => l[1], "mine" => l[2], "cook" => l[3], "thieve" => l[4], "smith" => l[5], _ => 1 }
}
/// workers at a site, not counting `except` (the bot being placed)
fn site_load(s: &Shared, site: &str, except: &str) -> usize {
    s.roster.iter().filter(|m| m.site.as_deref() == Some(site) && !m.retired && m.name != except && matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief)).count()
}
/// The site a bot should work: one with room first, then the highest level band it qualifies for (oaks over normal
/// trees), then the emptiest. Caps are what the resource can feed (gen-fleet-sites.py), so a full fleet overflows
/// evenly instead of 35 bots queueing on 8 trees (2026-11-17 audit).
fn best_site(s: &Shared, name: &str) -> Option<Site> {
    // (a hub site west of White Wolf Mountain takes two boat fares: a bot without them earns them first, earn_fare)
    sites().sites.iter().filter(|x| s.fleet.mode.deals(&x.kind) && skill_level(s, name, &x.skill) >= x.min && !site_unreachable(&x.name))
        .min_by_key(|x| { let l = site_load(s, &x.name, name); (l >= x.cap, std::cmp::Reverse(x.min), l * 1000 / x.cap.max(1), x.name.clone()) })
        .cloned()
}

/// Sites a worker found no safe way to (nav: every road over MAX_RISK, e.g. the Ardougne/Yanille iron behind White
/// Wolf Mountain): skipped by best_site for an hour, and the worker is dealt another site at once instead of holding
static UNREACHABLE: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
fn site_unreachable(name: &str) -> bool { UNREACHABLE.lock().unwrap().iter().any(|(n, t)| n == name && t.elapsed() < Duration::from_secs(3600)) }

pub fn assign_job(s: &mut Shared, name: &str) {
    let Some(site) = best_site(s, name) else { return };
    let job = match site.kind.as_str() { "wc" => Job::Woodcutter, "mine" => Job::Digger, "thieve" => Job::Thief, _ => Job::Fisher };
    let done = s.roster.iter().any(|m| m.name == name && m.doric);
    if let Some(m) = member_mut(s, name) { m.job = job; m.site = Some(site.name.clone()); }
    s.event(format!("{name}: {} → {job:?} at {}", if done { "Doric's Quest done" } else { "fleet job" }, site.name));
    s.save_roster();
}

/// Grow the fleet by one toward `size` (one per control poll, like the RC army: first-login bcrypt is slow).
/// The first member is the Quartermaster, then `gatherers`, then `questers`; the rest go straight to a site.
pub fn enlist(s: &mut Shared) -> Option<String> {
    if fleet_size(s) >= s.fleet.size { return None; }
    let name = names().into_iter().find(|n| !s.roster.iter().any(|m| &m.name == n))?;
    let job = if s.fleet.mode == FleetMode::Wood { Job::Woodcutter } else if count(s, Job::Quartermaster) == 0 { Job::Quartermaster } else if count(s, Job::Gatherer) < s.fleet.gatherers { Job::Gatherer }
        else if count(s, Job::Quester) < s.fleet.questers { Job::Quester } else { Job::Woodcutter };
    s.roster.push(Member { name: name.clone(), job, stage: crate::army::stage::TUTORIAL, retired: false, site: None, doric: false });
    if job == Job::Woodcutter { assign_job(s, &name); }
    let j = s.roster.iter().find(|m| m.name == name).map(|m| m.job);
    s.event(format!("fleet: enlisting {name} as {j:?}"));
    s.save_roster();
    s.spawn_q.push(name.clone());
    Some(name)
}

/// Keep `questers` bots on Doric's Quest while kits are in stock: draft site workers that haven't done it.
pub fn draft(s: &mut Shared) {
    rebalance(s);
    if s.fleet.mode == FleetMode::Wood || count(s, Job::Quester) >= s.fleet.questers { return; }
    if !KIT.iter().enumerate().all(|(i, (_, _, n))| s.fleet.stock[i] >= *n) { return; }
    if let Some(m) = s.roster.iter_mut().find(|m| !m.doric && !m.retired && matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher)) {
        let n = m.name.clone(); m.job = Job::Quester; m.site = None;
        s.event(format!("{n}: drafted for Doric's Quest")); s.save_roster();
    }
}

/// Every 10 s, up to 4 moves: workers off over-cap sites onto sites with room, workers who levelled into a better band
/// (oaks, willows, iron), and gatherers over the control target (Doric's Quest is done: their ore isn't needed).
fn rebalance(s: &mut Shared) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    { let mut l = LAST.lock().unwrap(); if l.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) { return; } *l = Some(Instant::now()); }
    let mut moves = 0;
    let mode = s.fleet.mode;
    // the woodcutters' part (fletching): the knife collector and the tier swaps
    if mode != FleetMode::NoWood {
        // the knife collector (fletching): the online Woodcutter holding the most knives (the roster saves a Cutler as a
        // Woodcutter, so a restart drafts the same one back with its stock), else one off the oaks/willows with the least Fletching
        while count(s, Job::Cutler) < s.fleet.cutlers && moves < 4 {
            let crew = |m: &Member| m.site.as_deref().and_then(|n| sites().site(n)).is_none_or(|x| wc_tier(&x) == 0);
            let pick = s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online))
                .min_by_key(|m| (std::cmp::Reverse(knives_of(s, &m.name).min(2)), crew(m), s.fleet.fletch.get(&m.name).copied().unwrap_or(1), m.name.clone())).map(|m| m.name.clone());
            let Some(n) = pick else { break };
            if let Some(mm) = member_mut(s, &n) { mm.job = Job::Cutler; mm.site = None; }
            s.event(format!("{n}: woodcutter → Cutler (the knife desk at the Varrock spawn)")); s.save_roster(); moves += 1;
        }
        while count(s, Job::Cutler) > s.fleet.cutlers && moves < 4 {
            let Some(n) = s.roster.iter().filter(|m| m.job == Job::Cutler && !m.retired).map(|m| m.name.clone()).max() else { break };
            s.event(format!("{n}: cutler over target ({}) → site work", s.fleet.cutlers)); assign_job(s, &n); moves += 1;
        }
        fletch_swaps(s, &mut moves);
    }
    // everything else: gatherers, haulers, carriers, smiths, cooks (never in the wood process: its roster file
    // still lists the other groups' accounts)
    if mode != FleetMode::Wood {
        while count(s, Job::Gatherer) > s.fleet.gatherers && moves < 4 {
            let Some(n) = s.roster.iter().find(|m| m.job == Job::Gatherer && !m.retired).map(|m| m.name.clone()) else { break };
            s.event(format!("{n}: gatherer over target ({}) → site work", s.fleet.gatherers));
            assign_job(s, &n); moves += 1;
        }
        // a Hauler per iron site that has Diggers (user, 2026-11-17: "make sure they are staffed, with a courier"), drafted
        // from online Woodcutters (the most crowded job)
        // over the target (0 by default now: the iron Diggers bank their own ore): back to site work
        while s.roster.iter().filter(|m| m.job == Job::Hauler && !m.retired).count() > s.fleet.haulers * sites().sites.iter().filter(|x| x.haul_bank.is_some()).count() && moves < 4 {
            let Some(n) = s.roster.iter().filter(|m| m.job == Job::Hauler && !m.retired).map(|m| m.name.clone()).min() else { break };
            s.event(format!("{n}: hauler over target → site work")); assign_job(s, &n); moves += 1;
        }
        let haul_sites: Vec<String> = sites().sites.iter().filter(|x| x.haul_bank.is_some()).map(|x| x.name.clone()).collect();
        for hs in haul_sites {
            if moves >= 4 { break; }
            let have = s.roster.iter().filter(|m| m.job == Job::Hauler && !m.retired && m.site.as_deref() == Some(hs.as_str())).count();
            if have >= s.fleet.haulers || site_load(s, &hs, "") == 0 || site_unreachable(&hs) { continue; }
            let Some(n) = s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online)).map(|m| m.name.clone()).min() else { break };
            if let Some(mm) = member_mut(s, &n) { mm.job = Job::Hauler; mm.site = Some(hs.clone()); }
            s.event(format!("{n}: woodcutter → Hauler at {hs}")); s.save_roster(); moves += 1;
        }
        // the treasury: one Treasurer, drafted from the thief holding the most coins
        if count(s, Job::Treasurer) == 0 && moves < 4 {
            let best = s.roster.iter().filter(|m| m.job == Job::Thief && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online))
                .max_by_key(|m| (s.live.get(&m.name).map(|l| l.inv.iter().filter(|(o, _)| *o == COINS).map(|(_, n)| *n).sum::<u32>()).unwrap_or(0), m.name.clone())).map(|m| m.name.clone());
            if let Some(n) = best { if let Some(mm) = member_mut(s, &n) { mm.job = Job::Treasurer; } s.event(format!("{n}: thief → Treasurer (the coin desks at the thieving spot)")); s.save_roster(); moves += 1; }
        }
        // bronze smiths (user, 2026-11-17): online Diggers with coins (a hammer costs a few) and the best smithing
        if let Some(sm) = sites().smithy.as_ref() {
            while count(s, Job::Smith) < s.fleet.smiths && moves < 4 {
                // never a hub Digger: their banks hold the hub's iron, which the couriers ship (user, 2026-11-20)
                let best = s.roster.iter().filter(|m| m.job == Job::Digger && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online && l.inv.iter().any(|(o, n)| *o == COINS && *n >= 5)))
                    .filter(|m| m.site.as_deref().and_then(|n| sites().site(n)).is_none_or(|x| x.hub.is_none()))
                    .max_by_key(|m| (s.fleet.stats.get(&m.name).map(|x| x.1[5]).unwrap_or(0), m.name.clone())).map(|m| m.name.clone());
                let Some(n) = best else { break };
                if let Some(mm) = member_mut(s, &n) { mm.job = Job::Smith; mm.site = Some(sm.mine.clone()); }
                s.event(format!("{n}: digger → Smith (bronze: {} ore, Lumbridge furnace, Varrock west anvils)", sm.mine)); s.save_roster(); moves += 1;
            }
            while count(s, Job::Smith) > s.fleet.smiths && moves < 4 {
                let Some(n) = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired).map(|m| m.name.clone()).min() else { break };
                s.event(format!("{n}: smith over target ({}) → site work", s.fleet.smiths)); assign_job(s, &n); moves += 1;
            }
        }
        // the generic couriers (courier.rs, user 2026-11-18: "3ish", a thief): the online Thieves with the best thieving,
        // at least 46 (the Ardougne chaos-druid tower's lock, the couriers' law farm)
        while count(s, Job::Carrier) < s.fleet.carriers && moves < 4 {
            let best = s.roster.iter().filter(|m| m.job == Job::Thief && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online) && skill_level(s, &m.name, "thieve") >= 46)
                .max_by_key(|m| (skill_level(s, &m.name, "thieve"), m.name.clone())).map(|m| m.name.clone());
            let Some(n) = best else { break };
            if let Some(mm) = member_mut(s, &n) { mm.job = Job::Carrier; mm.site = None; }
            s.event(format!("{n}: thief → Carrier (generic courier: Magic {} first, docs/COURIER.md)", crate::courier::MAGIC_GOAL)); s.save_roster(); moves += 1;
        }
        while count(s, Job::Carrier) > s.fleet.carriers && moves < 4 {
            let Some(n) = s.roster.iter().filter(|m| m.job == Job::Carrier && !m.retired).map(|m| m.name.clone()).min() else { break };
            s.event(format!("{n}: carrier over target ({}) → site work", s.fleet.carriers)); assign_job(s, &n); moves += 1;
        }
        // the fish desk: the online fishers with the best cooking become cooks, up to the target (user, 2026-11-17)
        if let Some(site) = cook_site() {
            scale_cooks(s);
            while count(s, Job::Cook) < s.fleet.cook_target && moves < 4 {
                let best = s.roster.iter().filter(|m| m.job == Job::Fisher && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online))
                    .max_by_key(|m| (s.fleet.stats.get(&m.name).map(|x| x.1[3]).unwrap_or(0), m.name.clone())).map(|m| m.name.clone());
                let Some(n) = best else { break };
                let lvl = s.fleet.stats.get(&n).map(|x| x.0[3]).unwrap_or(1);
                if let Some(mm) = member_mut(s, &n) { mm.job = Job::Cook; mm.site = Some(site.name.clone()); }
                s.event(format!("{n}: fisher → Cook (cooking {lvl}) at the {} fish desk", site.name)); s.save_roster(); moves += 1;
            }
            while count(s, Job::Cook) > s.fleet.cook_target && moves < 4 {
                // the lowest cooking level goes back to fishing; never one mid-trade
                let Some(n) = s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && s.fleet.cook_desks.get(&m.name).is_none_or(|d| d.current.is_none()))
                    .min_by_key(|m| s.fleet.stats.get(&m.name).map(|x| x.1[3]).unwrap_or(0)).map(|m| m.name.clone()) else { break };
                s.fleet.cook_desks.remove(&n);
                s.event(format!("{n}: cook over target ({}) → site work", s.fleet.cook_target)); assign_job(s, &n); moves += 1;
            }
        }
    }
    let workers: Vec<(String, String)> = s.roster.iter().filter(|m| !m.retired && matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief))
        .filter(|m| s.live.get(&m.name).is_some_and(|l| l.online)).filter_map(|m| Some((m.name.clone(), m.site.clone()?))).collect();
    for (name, cur) in workers {
        if moves >= 4 { break; }
        let Some(c) = sites().site(&cur) else { continue };
        let Some(b) = best_site(s, &name) else { continue };
        if b.name == cur || site_load(s, &b.name, &name) >= b.cap { continue; }
        let over = site_load(s, &cur, "") > c.cap;
        // (woodcutters move up a band by Fletching instead: fletch_swaps)
        let promoted = b.min > c.min && b.skill == c.skill && c.skill != "wc";
        if !(over || promoted) { continue; }
        // the bronze smiths live on this mine's dropped copper/tin: keep 10 Diggers here until every smith has 15
        let smithy_mine = sites().smithy.as_ref().is_some_and(|sm| sm.mine == cur);
        let smiths_learning = s.roster.iter().any(|m| m.job == Job::Smith && !m.retired && s.fleet.stats.get(&m.name).is_none_or(|x| x.0[5] < 15));
        if promoted && smithy_mine && smiths_learning && site_load(s, &cur, "") <= 10 { continue; }
        s.event(format!("{name}: rebalance {cur} ({}/{}) → {} ({}/{}){}", site_load(s, &cur, ""), c.cap, b.name, site_load(s, &b.name, ""), b.cap, if promoted { " (level band)" } else { "" }));
        assign_job(s, &name); moves += 1;
    }
}

/// Once a minute: a full line or loads turned away/dropped since the last check → 2 more cooks (up to cooks_max);
/// 3 calm minutes in a row (empty line, nothing turned away or dropped) → 1 fewer (down to `cooks`). User,
/// 2026-11-17: "make sure we have enough cooks, a line out the door seems to indicate we don't".
fn scale_cooks(s: &mut Shared) {
    // after a hot reload the target is gone (in memory): start from the cooks we have, not the floor (each reload
    // demoted the extra cooks and drafted them back a minute later)
    let have = count(s, Job::Cook);
    let f = &mut s.fleet;
    if f.cook_check.is_none() { f.cook_target = f.cook_target.max(have); }
    f.cook_target = f.cook_target.clamp(f.cooks, f.cooks_max.max(f.cooks));
    let lost = f.loads_turned_away + f.fish_dropped;
    let Some((t, last_lost, calm)) = f.cook_check else { f.cook_check = Some((Instant::now(), lost, 0)); return };
    if t.elapsed() < Duration::from_secs(60) { return; }
    let ready = ready_cooks(s).len();
    let f = &mut s.fleet;
    let full = ready > 0 && f.fish_line.len() >= ready * COOK_LINE;
    let (old, why) = (f.cook_target, if full { "line full" } else { "loads lost" });
    if (full || lost > last_lost) && f.cook_target < f.cooks_max {
        f.cook_target = (f.cook_target + 2).min(f.cooks_max);
        f.cook_check = Some((Instant::now(), lost, 0));
    } else if f.fish_line.is_empty() && lost == last_lost {
        let calm = calm + 1;
        if calm >= 3 && f.cook_target > f.cooks { f.cook_target -= 1; f.cook_check = Some((Instant::now(), lost, 0)); } else { f.cook_check = Some((Instant::now(), lost, calm)); }
    } else { f.cook_check = Some((Instant::now(), lost, 0)); }
    let new = s.fleet.cook_target;
    if new != old { s.event(format!("fish desk: cooks {old} → {new} ({})", if new > old { why } else { "calm 3 min" })); }
}

/// One-time import of the standalone `fleet` binary's roster (2026-11-16): same accounts, jobs, sites, Doric flags.
/// Returns the imported names (the caller spawns their bots).
pub fn import_legacy(s: &mut Shared, path: &str) -> Vec<String> {
    let Ok(t) = std::fs::read_to_string(path) else { return vec![] };
    let Ok(v) = serde_json::from_str::<Vec<serde_json::Value>>(&t) else { return vec![] };
    let mut out = vec![];
    for m in v {
        let Some(name) = m["name"].as_str() else { continue };
        if s.roster.iter().any(|x| x.name == name) { continue; }
        let job = match m["job"].as_str() { Some("Quartermaster") => Job::Quartermaster, Some("Gatherer") => Job::Gatherer, Some("Quester") => Job::Quester,
            Some("Woodcutter") => Job::Woodcutter, Some("Miner") => Job::Digger, Some("Fisher") => Job::Fisher, _ => continue };
        s.roster.push(Member { name: name.into(), job, stage: crate::army::stage::DONE, retired: false,
            site: m["site"].as_str().map(String::from), doric: m["doric"].as_bool().unwrap_or(false) });
        out.push(name.to_string());
    }
    s.save_roster();
    let _ = std::fs::rename(path, format!("{path}.imported"));
    s.event(format!("fleet: imported {} members from the standalone fleet roster", out.len()));
    out
}

pub fn status(s: &Shared) -> serde_json::Value {
    let f = &s.fleet;
    let mut jobs: HashMap<String, usize> = HashMap::new();
    let mut by_site: HashMap<String, usize> = HashMap::new();
    let members: Vec<&Member> = s.roster.iter().filter(|m| m.job.is_fleet() && !m.retired).collect();
    for m in &members { *jobs.entry(format!("{:?}", m.job)).or_default() += 1; if let Some(x) = &m.site { *by_site.entry(x.clone()).or_default() += 1; } }
    let online = members.iter().filter(|m| s.live.get(&m.name).is_some_and(|l| l.online)).count();
    let xp: u64 = members.iter().filter_map(|m| f.stats.get(&m.name)).map(|(_, x)| x.iter().map(|v| *v as u64).sum::<u64>()).sum();
    let bots: Vec<serde_json::Value> = members.iter().map(|m| {
        let l = s.live.get(&m.name);
        let (lv, x) = f.stats.get(&m.name).copied().unwrap_or_default();
        serde_json::json!({ "name": m.name, "job": format!("{:?}", m.job), "site": m.site, "doric": m.doric, "online": l.is_some_and(|l| l.online),
            "state": l.map(|l| l.state.clone()).unwrap_or_default(), "pos": l.and_then(|l| l.pos), "levels": lv, "xp": x,
            "inv": l.map(|l| l.inv.clone()).unwrap_or_default(), "worn": l.map(|l| l.worn.clone()).unwrap_or_default(), "fails": l.map(|l| l.fails).unwrap_or(0), "last_error": l.map(|l| l.last_error.clone()).unwrap_or_default() })
    }).collect();
    let carriers: HashMap<String, crate::courier::Row> = { let r = crate::courier::rows(); members.iter().filter(|m| m.job == Job::Carrier).map(|m| (m.name.clone(), r.get(&m.name).cloned().unwrap_or_default())).collect() };
    serde_json::json!({ "members": members.len(), "online": online, "jobs": jobs, "sites": by_site, "doric_done": f.doric_done,
        "target": { "size": f.size, "gatherers": f.gatherers, "questers": f.questers },
        "qm": { "stock": { "clay": f.stock[0], "copper": f.stock[1], "iron": f.stock[2] }, "kits_given": f.kits_given,
                "ore_in": { "clay": f.ore_in[0], "copper": f.ore_in[1], "iron": f.ore_in[2] }, "queue": f.desk.queue, "current": f.desk.current },
        "gather_xp_total": xp, "deaths": f.deaths, "bots": bots,
        "desks": { "qm_iron": crate::desk::status(s, &qm_iron_desk()), "coin_in": crate::desk::status(s, &coin_in_desk()), "coin_out": crate::desk::status(s, &coin_out_desk()), "bar_out": crate::desk::status(s, &bar_out_desk()) },
        "carriers": carriers,
        "fletching": fletch_status(s),
        "carriers_target": f.carriers,
        "treasury": treasurer(s).map(|t| coins_of(s, &t)), "coin_need": f.coin_need.clone(), "bar_need": f.bar_need.clone(), "bar_keeper": bar_keeper(s), "bar_dry": f.bar_dry.keys().collect::<Vec<_>>(),
        "fish_desk": { "cooks": f.cook_target, "cooks_min": f.cooks, "cooks_max": f.cooks_max, "fish_in": f.fish_in, "fish_dropped": f.fish_dropped, "loads_turned_away": f.loads_turned_away,
            "line": f.fish_line.len(), "serving": f.cook_desks.iter().filter_map(|(k, d)| Some((k.clone(), d.current.clone()?))).collect::<HashMap<_, _>>() } })
}

// ---------------------------------------------------------------- planning
type Routes = HashMap<String, Route>;

/// distance to a route: its waypoints and its start tile (the first waypoint can be a whole 40-tile leg away)
fn near_route(rt: &Routes, name: &str, w: &World) -> Option<i32> {
    let r = rt.get(name)?;
    r.steps.iter().filter_map(|s| if let Step::Walk(x, z) = s { Some(w.dist(*x, *z)) } else { None }).chain(std::iter::once(w.dist(r.from.0, r.from.1))).min()
}

/// A web-walk lookup for this bot (webwalk::service: cached, or rendering in the background). None: no map data.
pub(crate) fn ww(w: &World, goal: &Goal) -> Option<Lookup> {
    let svc = crate::webwalk::service::Service::get()?;
    let p = w.pos()?;
    Some(svc.lookup((p.2, p.0, p.1), goal, &crate::webwalk::graph::Caps::of(w), &crate::travel::avoid()))
}

/// Is `dest` reachable for this bot (a cached render, or one still rendering: assume yes)?
fn reachable(w: &World, dest: (i32, i32), arrive: i32) -> bool {
    !matches!(ww(w, &Goal::near(0, dest.0, dest.1, arrive)), Some(Lookup::Failed(_)))
}

/// within `arrive` WALKING steps of `dest` on the surface (Goal::near's meaning: a tile 3 away behind a shut door is not
/// there; the quester stood outside Juliet's door, 2026-11-17). Without map data: Chebyshev distance.
fn at(w: &World, dest: (i32, i32), arrive: i32) -> bool {
    let Some(p) = w.pos() else { return false };
    if p.2 != 0 || p.1 >= 6400 || w.dist(dest.0, dest.1) > arrive { return false; }
    match crate::webwalk::service::Service::get() {
        Some(svc) => Goal::near(0, dest.0, dest.1, arrive).reached_pos((0, p.0, p.1)) || svc.graph().map.packed(p.0, p.1, 0) == crate::webwalk::map::UNALLOCATED,
        None => true,
    }
}

/// Go to `dest` (arrived within `arrive`): one Action::Travel for the whole trip (web walking: doors, stairs, boats,
/// teleports; user 2026-11-17: the whole fleet at once, trial and error at scale). None = no safe way (the render
/// failed: no path under MAX_RISK, or fares it can't pay): the caller holds and calls for help.
pub(crate) fn go(rt: &Routes, w: &World, dest: (i32, i32), cands: &[String], arrive: i32) -> Option<Vec<Action>> {
    if at(w, dest, arrive) { return Some(vec![]); }
    let goal = Goal::near(0, dest.0, dest.1, arrive);
    match ww(w, &goal) {
        Some(Lookup::Failed(_)) => return None,
        // a dangerous trip with something to lose: bank it first (a death keeps only the 3 most valuable items; the
        // tools are ≤3 and stay with us)
        Some(Lookup::Ready(r)) => {
            if r.risk >= RISKY_TRIP && has_bankables(w) { if let Some(b) = bank_first(rt, w) { return Some(b); } }
            return Some(vec![Action::Travel(goal)]);
        }
        Some(Lookup::Pending) => return Some(vec![Action::Travel(goal)]),
        None => {}
    }
    // no webwalk data (scripts/gen-webwalk.sh not run): the old named-route graph
    // the route graph first (any chain of known routes, blocked ones left out); the hub candidates as the fallback
    if let Some(t) = crate::nav::plan_trip(rt, w, dest, arrive) {
        // a dangerous trip with something to lose: bank it first (a death keeps only the 3 most valuable items; the
        // tools are ≤3 and stay with us)
        if t.risk >= RISKY_TRIP && has_bankables(w) {
            if let Some(b) = bank_first(rt, w) { return Some(b); }
        }
        return Some(t.actions);
    }
    let best = cands.iter().filter(|c| crate::nav::route_safe(rt, c)).filter_map(|c| near_route(rt, c, w).map(|d| (d, c))).filter(|(d, _)| *d <= 25).min_by_key(|(d, _)| *d);
    match best {
        Some((_, c)) => Some(vec![Action::Route(c.clone()), Action::WalkNear(dest.0, dest.1, arrive.min(2))]),
        None if w.dist(dest.0, dest.1) <= 40 => Some(vec![Action::WalkNear(dest.0, dest.1, arrive.min(2))]),
        // nothing within reach: the caller holds position and calls for help (it used to walk to the Wizards' Tower:
        // Nils Tanner, a full fisher at Rimmington, set off for it when a death block closed the cook routes, 2026-11-17)
        None => None,
    }
}

/// ground coin stacks a thief failed to take: (x, z, when)
static BAD_TAKES: Mutex<Vec<(i32, i32, Instant)>> = Mutex::new(Vec::new());
/// npcs a thief timed out on (walked into a building with a shut door, out of reach): every thief skips them for
/// BAD_NPC_FOR, then tries again (they wander back out)
static BAD_NPCS: Mutex<Vec<(u16, Instant)>> = Mutex::new(Vec::new());
const BAD_NPC_FOR: Duration = Duration::from_secs(90);

/// Danger exposure (nav.rs risk: tiles in reach × hostile spawns) above which a bot banks what it carries first.
/// Median route 74; Lumbridge → Draynor bank 300.
const RISKY_TRIP: i32 = 120;
/// F2P-side banks the fleet can reach (booths from the maps; Al Kharid is behind the toll gate)
const BANKS: [(u16, i32, i32); 6] = [(2213, 2947, 3367), (2213, 3011, 3354), (2213, 3091, 3243), (2213, 3095, 3489), (2213, 3186, 3436), (2213, 3252, 3419)];

fn has_bankables(w: &World) -> bool { w.inv.slots.iter().flatten().any(|(o, _)| !KEEP.contains(o) || *o == COINS) }

/// The cheapest bank to reach (by nav cost), then deposit everything but the tools (coins too: they'd drop on a death
/// next to valuable tools)
fn bank_first(rt: &Routes, w: &World) -> Option<Vec<Action>> {
    let b = match nearest_bank(rt, w)? { Ok(b) => b, Err(trip) => return Some(trip) };
    let mut ops = deposit_junk(w);
    if w.inv.count(COINS) > 0 { ops.push(BankOp::DepositAll(COINS)); }
    Some(vec![Action::BankOps { booth: b, ops, timeout: 60 }])
}

/// Ok(booth): standing at a bank. Err(trip): the way to the nearest bank by path (one Travel to any of them). None: no
/// bank is reachable.
pub(crate) fn nearest_bank(rt: &Routes, w: &World) -> Option<Result<(u16, i32, i32), Vec<Action>>> {
    if let Some(b) = BANKS.iter().find(|b| at(w, (b.1, b.2), 3)) { return Some(Ok(*b)); }
    let goal = Goal::Any(BANKS.iter().map(|b| Goal::near(0, b.1, b.2, 3)).collect());
    match ww(w, &goal) {
        Some(Lookup::Failed(_)) => None,
        Some(_) => Some(Err(vec![Action::Travel(goal)])),
        None => {
            let (b, t) = BANKS.iter().filter_map(|b| crate::nav::plan_trip(rt, w, (b.1, b.2), 3).map(|t| (*b, t))).min_by_key(|(_, t)| t.cost)?;
            Some(if t.actions.is_empty() { Ok(b) } else { Err(t.actions) })
        }
    }
}

fn cands(to: &str, from: &[&str]) -> Vec<String> { from.iter().map(|f| format!("f_{f}_to_{to}")).collect() }

fn to_qm(rt: &Routes, w: &World) -> Option<Vec<Action>> { go(rt, w, sites().qm(), &cands("qm", &["spawn", "doric", "rim", "tower"]), 3) }

/// deposit everything but the tools/coins, one op per item kind
fn deposit_junk(w: &World) -> Vec<BankOp> {
    let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !KEEP.contains(o)).collect();
    v.sort(); v.dedup();
    v.into_iter().map(BankOp::DepositAll).collect()
}

fn has_kit_ores(w: &World) -> bool { KIT.iter().all(|(_, o, n)| w.inv.count(*o) >= *n) }
fn has_notes(w: &World) -> bool { KIT.iter().any(|(c, _, _)| w.has(*c)) }

/// Per-session planner state (rock/tree rotation).
#[derive(Default)]
pub struct Rot { pub i: usize, pub fails: u32, pub seed: usize,
    /// a Digger's home rock while it works it (home_rank), its timeouts in a row, and the home rock given up on and when
    /// (plan works other rocks for HOME_SKIP; ranks shift as Diggers come and go, so the mark names its rock)
    pub home: Option<(u16, i32, i32)>, pub home_fails: u32, pub home_dead: Option<((u16, i32, i32), Instant)> }
/// A home rock (iron is back in ~12 s; the action resends every 3 s) that times out this many times in a row (30 s each)
/// is unusable for now: gone, contested, or refused without a word
const HOME_FAILS: u32 = 3;
const HOME_SKIP: Duration = Duration::from_secs(600);

pub fn plan(m: &Member, w: &World, rt: &Routes, rot: &mut Rot, sh: &Arc<Mutex<Shared>>) -> Vec<Action> {
    if rot.seed == 0 { rot.seed = m.name.bytes().fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize)) | 1; }
    // under the Dwarven Mine trapdoor (a pickaxe trip): buy, then up the ladder. Before recovery, which would take the
    // mine for a teleport
    if in_dwarf_mine(w) { return dwarf_plan(w); }
    let s = sites();
    let region = w.region();
    if region == Region::TutorialIsland {
        return vec![Action::AcceptDesign, Action::OpNpc { op: 1, ntype: NPC_GUIDE, until: Cond::NotRegion(Region::TutorialIsland), timeout: 30 }];
    }
    // teleported (a failed random event, docs/RECOVERY.md): upstairs, a cellar, Karamja. Web walking plans from
    // anywhere (stairs, ladders, boats), so the job's own trip brings it back; only the random-event stages (maze,
    // mime) are left to events.rs. Without webwalk data: the old recovery hops.
    if crate::webwalk::service::Service::get().is_none() {
        match crate::recovery::plan(&m.name, m.job, w, rt) {
            Some(Ok(v)) => return v,
            Some(Err(_)) => return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }],
            None => {}
        }
        if let Some(r) = crate::recovery::exit_route(&m.name, w, rt) { return vec![Action::Route(r.into())]; }
        if region != Region::Surface { return vec![]; }
    } else if matches!(region, Region::Maze | Region::MimeStage | Region::Unknown) { return vec![]; }
    // no way on: hold here and call for help (never off to the tower; user 2026-11-17). The plan is empty, so the next
    // think tries again: a blocked route that clears, or someone fixing it, gets the bot moving
    let lost = |what: &str| {
        let mut s = sh.lock().unwrap();
        // our own work site out of reach: mark it and take another site rather than hold
        let hauler = m.job == Job::Hauler && what == "its iron site";
        // unreachable for everyone only if even Lumbridge (with the boat fares) has no safe chain there; otherwise it's
        // where this bot stands (it holds and calls for help). 2026-11-17: one stray bot per site marked fishing,
        // the copper mine and every oak/willow site unreachable and the fleet reassigned itself away from them.
        let from_spawn = || {
            let Some(st) = m.site.as_deref().and_then(|n| sites().site(n)) else { return true };
            let mut probe = World::default(); probe.me.pos = Some((sites().spawn[0], sites().spawn[1], 0)); probe.inv.slots = vec![Some((COINS, 1000))];
            match ww(&probe, &Goal::near(0, st.center[0], st.center[1], 10)) {
                Some(l) => !matches!(l, Lookup::Failed(_)),
                None => crate::nav::plan_trip(rt, &probe, (st.center[0], st.center[1]), 10).is_some(),
            }
        };
        let worker = hauler || (matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief) && m.site.as_deref() == Some(what));
        if worker && !from_spawn() {
            let what = m.site.as_deref().unwrap_or(what);
            let first = !site_unreachable(what);
            { let mut u = UNREACHABLE.lock().unwrap(); u.retain(|(_, t)| t.elapsed() < Duration::from_secs(3600)); if first { u.push((what.to_string(), Instant::now())); } }
            if first { s.event(format!("fleet: site {what} has no safe road from here; skipped for an hour")); }
            assign_job(&mut s, &m.name);
            return vec![];
        }
        s.live.entry(m.name.clone()).or_default().state = format!("HELP: no route toward {what}");
        if let Some(e) = crate::nav::help(&m.name, w.pos(), &format!("no route toward {what}")) { s.event(e); }
        vec![]
    };
    match m.job {
        Job::Quartermaster => {
            let Some(v) = to_qm(rt, w) else { return lost("the desk") };
            if !v.is_empty() { return v; }
            // bank everything that isn't one of its trades (user, 2026-11-20): its pack sat full, 28/28, of random-event
            // gifts, runes, fish and tools next to the three note stacks it trades. Only between partners: never with a
            // window open or a partner picked (the desks run in think)
            // (two locks of Shared in one expression deadlock: one at a time)
            let legacy_free = sh.lock().unwrap().fleet.desk.current.is_none();
            let idle = legacy_free && crate::desk::current(sh, &qm_iron_desk()).is_none() && !in_trade(w);
            if idle && w.inv.slots.iter().flatten().any(|(o, _)| !QM_TRADES.contains(o)) {
                let mut junk: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !QM_TRADES.contains(o)).collect();
                junk.sort(); junk.dedup();
                return vec![Action::BankOps { booth: sites().booth(), ops: junk.into_iter().map(BankOp::DepositAll).collect(), timeout: 60 }];
            }
            vec![]
        }
        Job::Quester => {
            let doric = (s.doric[0], s.doric[1]);
            if has_kit_ores(w) {
                // inside his house: 3 tiles can still be outside its wall
                let Some(mut v) = go(rt, w, doric, &cands("doric", &["qm", "tower"]), 1) else { return lost("Doric") };
                if !v.is_empty() { return v; }
                // talk 1 starts the quest (or, if it's already started, takes the ores); talk 2 hands them over
                v.extend([
                    Action::OpNpc { op: 1, ntype: NPC_DORIC, until: Cond::ChatOpen, timeout: 30 },
                    Action::Dialog { choices: vec!["I wanted to use your anvils", "Yes, I will get you materials"], until: Cond::Lacks(u16::MAX), timeout: 60 },
                    Action::OpNpc { op: 1, ntype: NPC_DORIC, until: Cond::Any(vec![Cond::ChatOpen, Cond::Lacks(CLAY)]), timeout: 30 },
                    Action::Dialog { choices: vec!["I wanted to use your anvils", "Yes, I will get you materials"], until: Cond::Lacks(CLAY), timeout: 60 },
                ]);
                return v;
            }
            let Some(v) = to_qm(rt, w) else { return lost("the Quartermaster") };
            if !v.is_empty() { return v; }
            if has_notes(w) {
                // un-note at the bank: deposit the notes (a deposit un-notes) and the junk, then withdraw the ores
                let mut ops = deposit_junk(w);
                for (_, ore, _) in KIT { ops.push(BankOp::Withdraw { obj: ore, got: ore, noted: false, min: 1 }); }
                return vec![Action::BankOps { booth: s.booth(), ops, timeout: 60 }];
            }
            // the kit is 3 note stacks: a drafted site worker arrives full of logs/fish ("not enough inventory space")
            if w.free_slots() < KIT.len() { return vec![Action::BankOps { booth: s.booth(), ops: deposit_junk(w), timeout: 60 }]; }
            vec![] // at the desk: partner_tick asks for a kit
        }
        Job::Gatherer => {
            let rim = (s.gather.center[0], s.gather.center[1]);
            if has_notes(w) { return to_qm(rt, w).unwrap_or_else(|| lost("the Quartermaster")); } // then partner_tick trades
            let (first, stock) = { let g = sh.lock().unwrap(); (g.roster.iter().find(|x| x.job == Job::Gatherer && !x.retired).is_some_and(|x| x.name == m.name), g.fleet.stock) };
            // iron bootstrap: while the desk has copper to spare, the first gatherer power-mines copper to Mining 15
            if first && w.level(STAT_MINING) < 15 && stock[1] >= 20 && w.free_slots() == 0 && w.dist(rim.0, rim.1) <= 15 {
                return vec![Action::Drop { keep: KEEP.to_vec() }];
            }
            let held: u32 = [CLAY, COPPER, IRON, TIN].iter().map(|o| w.inv.count(*o)).sum();
            if w.free_slots() == 0 || (held > 0 && w.dist(s.qm_spot[0], s.qm_spot[1]) <= 6) {
                let Some(v) = to_qm(rt, w) else { return lost("the bank") };
                if !v.is_empty() { return v; }
                let mut ops = deposit_junk(w);
                for (c, o, _) in KIT { if w.has(o) { ops.push(BankOp::Withdraw { obj: o, got: c, noted: true, min: 1 }); } }
                return vec![Action::BankOps { booth: s.booth(), ops, timeout: 60 }];
            }
            let Some(v) = go(rt, w, rim, &cands("rim", &["spawn", "qm", "tower"]), 3) else { return lost("Rimmington mine") };
            if !v.is_empty() { return v; }
            // mine what the desk is shortest of, per kit share (iron needs Mining 15)
            let mut want: Vec<(u32, u16)> = KIT.iter().enumerate()
                .filter(|(_, (_, o, _))| *o != IRON || w.level(STAT_MINING) >= 15)
                .map(|(i, (_, o, n))| ((stock[i] + w.inv.count(*o)) * 100 / n, *o)).collect();
            want.sort();
            if first && w.level(STAT_MINING) < 15 { want = vec![(0, COPPER)]; } // 17.5 xp vs clay's 5
            let rock_of = |o: u16| -> &'static [u16] { match o { CLAY => &[2108, 2109], COPPER => &[2090, 2091], IRON => &[2092, 2093], _ => &[2094, 2095] } };
            // the neediest ore's rocks; after repeated misses (depleted or contested), any rock we can mine
            let pick: Vec<[i32; 3]> = if rot.fails < 4 { s.gather.locs.iter().filter(|l| rock_of(want[0].1).contains(&(l[0] as u16))).cloned().collect() }
                else { s.gather.locs.iter().filter(|l| want.iter().any(|(_, o)| rock_of(*o).contains(&(l[0] as u16)))).cloned().collect() };
            gather_op(w, &pick, rot, Some((&m.name, sh, 1)))
        }
        Job::Thief => {
            // Pickpocket men/women by the Lumbridge respawn: 8 xp + 3 coins at ~70% at level 1. A failure costs 1 HP
            // and an 8-tick stun; at 10 HP a thief dies about once a minute, and the respawn next door is the heal
            // (user's choice, 2026-11-17). A death keeps 1 coin (death.rs2 keeps 1 unit of the 3 priciest items), the
            // rest drops where we fell: pick our coins back up first.
            let Some(site) = m.site.as_deref().and_then(|n| s.site(n)) else { return vec![] };
            let c = (site.center[0], site.center[1]);
            // a stack we failed to take (behind a wall, someone else's) is skipped for 10 minutes
            let skip = |x: i32, z: i32| BAD_TAKES.lock().unwrap().iter().any(|(bx, bz, t)| *bx == x && *bz == z && t.elapsed() < Duration::from_secs(600));
            if let Some((x, z, o, _)) = w.objs.iter().flat_map(|((x, z), v)| v.iter().filter(|(o, _)| *o == COINS).map(move |(o, n)| (*x, *z, *o, *n)))
                .filter(|(x, z, _, _)| w.dist(*x, *z) <= 30 && !skip(*x, *z)).min_by_key(|(x, z, _, _)| w.dist(*x, *z)) {
                return vec![Action::TakeObj { x, z, obj: o, timeout: 20 }];
            }
            // nothing but coins on a thief (user, 2026-11-17): bank everything else first. Tools stay in the bank for a
            // later job instead of dropping on the next death-heal.
            let other: Vec<u16> = { let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != COINS).collect(); v.sort(); v.dedup(); v };
            if !other.is_empty() {
                let b = match nearest_bank(rt, w) { Some(Ok(b)) => b, Some(Err(trip)) => return trip, None => return lost("a bank") };
                return vec![Action::BankOps { booth: b, ops: other.into_iter().map(BankOp::DepositAll).collect(), timeout: 60 }];
            }
            let Some(v) = go(rt, w, c, &cands(&site.name, &["spawn", "tower"]), 3) else { return lost(&site.name) };
            if !v.is_empty() && w.dist(c.0, c.1) > 25 { return v; }
            // one mark for the whole crew (user, 2026-11-17: preferred): the person nearest the site center, minus any
            // that walked out of reach (indoors behind a shut door: BAD_NPCS)
            let bad: Vec<u16> = { let b = BAD_NPCS.lock().unwrap(); b.iter().filter(|(_, t)| t.elapsed() < BAD_NPC_FOR).map(|(n, _)| *n).collect() };
            let mark = w.npcs.list.iter().filter(|n| site.npcs.contains(&n.ntype) && w.dist(n.x, n.z) <= 25 && !bad.contains(&n.nid))
                .min_by_key(|n| ((n.x - c.0).abs().max((n.z - c.1).abs()), n.nid));
            // Done only on a pick (or a dead mark). A fail stuns for 8 ticks, during which the server drops op3
            // without a word (pickpocket.rs2: `%stunned > map_clock` → return); the action re-clicks every 3 s and
            // gets through once the stun is over. 2026-11-17: ending on "You fail" made the next click land in the
            // stun and time out (~190 timeouts/min over 60 thieves).
            match mark {
                Some(n) => vec![Action::OpNpcId { op: 3, nid: n.nid, timeout: 30,
                    until: Cond::Any(vec![Cond::Msg("You pick"), Cond::Msg("they're dead")]) }],
                None => vec![Action::WalkNear(c.0, c.1, 3)],
            }
        }
        Job::Smith => smith_plan(m, w, rt, rot, sh).unwrap_or_else(|| lost("the smithy")),
        Job::Hauler => hauler_plan(m, w, rt).unwrap_or_else(|| lost("its iron site")),
        Job::Cutler => cutler_plan(w),
        Job::Carrier => crate::courier::plan(m, w, rt, sh).unwrap_or_else(|| lost("its courier trip")),
        Job::Treasurer => {
            let Some(c) = treasury_spot() else { return vec![] };
            // our own coins on the floor (a death drops the stack where we fell): back in the purse first
            if let Some((x, z)) = w.objs.iter().filter(|(_, v)| v.iter().any(|(o, _)| *o == COINS)).map(|(p, _)| *p).filter(|(x, z)| w.dist(*x, *z) <= 15).min_by_key(|(x, z)| w.dist(*x, *z)) {
                return vec![Action::TakeObj { x, z, obj: COINS, timeout: 20 }];
            }
            go(rt, w, c, &cands("thieve_lumbridge", &["spawn", "tower"]), 2).unwrap_or_else(|| lost("the treasury"))
        }
        Job::Cook => {
            // stand at our range/fire; cook what we were traded (one fish per use), drop the food, back to the desk
            let Some(st) = cook_station(&sh.lock().unwrap(), &m.name) else { return vec![] };
            let [id, x, z] = st;
            if let Some(raw) = RAW_FISH.into_iter().find(|o| w.has(*o)) {
                let Some(v) = go(rt, w, (x, z), &[], 3) else { return lost("a range") };
                if !v.is_empty() { return v; }
                return vec![Action::UseOnLoc { id: id as u16, x, z, obj: raw, until: Cond::CountBelow(raw, w.inv.count(raw)), timeout: 20 }];
            }
            // a cook carries nothing but what it's cooking: the food goes on the floor as it cooks (think), anything
            // else is dropped here (a net and coins kept made 27-fish loads not fit: 540 fish dropped in 13 min)
            if w.inv.slots.iter().flatten().any(|(o, _)| !COOKED_FISH.contains(o)) { return vec![Action::Drop { keep: COOKED_FISH.to_vec() }]; }
            // idle: on the range's approach tile (the line starts beside it)
            let idle = cook_site().and_then(|st| st.cook_idle).map(|t| (t[0], t[1])).unwrap_or((x, z));
            if in_room(w.pos()) { return if w.dist(idle.0, idle.1) > 0 { vec![Action::WalkTo(idle.0, idle.1)] } else { vec![] }; }
            let Some(v) = go(rt, w, wait_tile().unwrap_or(idle), &[], 1) else { return lost("the fish desk") };
            // at the door (cook_wait is the fishers' arrival tile, outside the room): in to the idle tile. The server paths
            // the click through the north door and down the x 2968 corridor. An empty plan here left 3 cooks "thinking"
            // at 2968,3218 for 30+ min, never in the room and so never at the desk (2026-11-17)
            if v.is_empty() { return vec![Action::WalkTo(idle.0, idle.1)]; }
            v
        }
        Job::Woodcutter | Job::Digger | Job::Fisher => {
            let Some(site) = m.site.as_deref().and_then(|n| s.site(n)) else { return vec![] };
            let c = (site.center[0], site.center[1]);
            if under_level(m, w, site, sh) { return vec![]; }
            // the great migration (user, 2026-11-17): a western (hub) site is two boats away; short of the fares on
            // the mainland, earn them first by pickpocketing at Lumbridge (~25 picks)
            if site.hub.is_some() && w.pos().is_some_and(|p| p.0 >= 2970) && w.inv.count(COINS) < 2 * BOAT_FARE + 10 {
                if let Some(v) = earn_fare(w, rt) { sh.lock().unwrap().live.entry(m.name.clone()).or_default().state = "earning the boat fare".into(); return v; }
            }
            // and back: a western bot dealt an eastern site (a level reassignment) without the fares can't cross White
            // Wolf Mountain safely, so web walking refuses the trip; earn them at Yanille first. (Not gated on reachable():
            // once the failed lookup's cache expires it reads Pending, i.e. reachable, and the doomed trip ran again.)
            // (not a tree tier: its "centre" is only the spawn, and its trees are all reachable on foot)
            if !site.spread && site.hub.is_none() && c.0 >= 2970 && w.pos().is_some_and(|p| p.0 < 2850 && p.1 < 6400) && w.inv.count(COINS) < 2 * BOAT_FARE + 10 {
                if let Some(v) = earn_fare(w, rt) { sh.lock().unwrap().live.entry(m.name.clone()).or_default().state = "earning the boat fare".into(); return v; }
            }
            if let Some(v) = retool(m, rt, w, sh, &site) { return v; }
            if m.job == Job::Woodcutter {
                if let Some(v) = knife_trip(m, w, &site, sh) { return v; }
                // shafts stack, but a death drops them: bank them now and then
                if w.inv.count(ARROW_SHAFT) >= SHAFT_BANK {
                    match nearest_bank(rt, w) { Some(Ok(b)) => return vec![Action::BankOps { booth: b, ops: vec![BankOp::DepositAll(ARROW_SHAFT)], timeout: 60 }], Some(Err(trip)) => return trip, None => {} }
                }
            }
            // a better pickaxe (user, 2026-11-17): mainland Diggers whose level allows one buy it from Nurmof
            if m.job == Job::Digger && w.pos().is_some_and(|p| p.0 >= 2970) {
                if let Some(v) = pickaxe_trip(m, w, rt, rot, sh) { return v; }
            }
            // the Ardougne hub: report our banked iron; while a courier collects at our haul bank, hand it all over as notes
            // (courier.rs shipments, user 2026-11-20)
            if m.job == Job::Digger && site.hub.is_some() && site.haul_bank.is_some_and(|b| (b[0] as u16, b[1], b[2]) == crate::courier::PICKUP_BOOTH) {
                if w.bank_seen { crate::courier::report_hub_iron(&m.name, w.bank.count(IRON) + w.inv.count(CERT_IRON)); }
                let courier = { let s = sh.lock().unwrap(); crate::courier::collecting(&s) };
                if courier.is_some() && (w.has(CERT_IRON) || (w.bank_seen && w.bank.count(IRON) > 0)) {
                    let (px, pz) = crate::courier::PICKUP;
                    if w.has(CERT_IRON) {
                        let Some(v) = go(rt, w, (px, pz), &[], 3) else { return lost("the iron pickup") };
                        return v; // at the pickup: think hands the notes over (at_desk)
                    }
                    let b = crate::courier::PICKUP_BOOTH;
                    let Some(v) = go(rt, w, (b.1, b.2 + 1), &[], 3) else { return lost("the iron pickup") };
                    if !v.is_empty() { return v; }
                    let mut kinds: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !PICKAXES.contains(o) && *o != CERT_IRON).collect();
                    kinds.sort(); kinds.dedup();
                    let mut ops: Vec<BankOp> = kinds.into_iter().map(BankOp::DepositAll).collect();
                    ops.push(BankOp::Withdraw { obj: IRON, got: CERT_IRON, noted: true, min: 1 });
                    return vec![Action::BankOps { booth: b, ops, timeout: 60 }];
                }
            }
            // an iron Digger banks its own ore (cheaper than a Hauler picking dropped ore up one by one; user 2026-11-17)
            if m.job == Job::Digger && site.haul_bank.is_some() {
                if let Some(v) = iron_bank_trip(&site, w, rt) { return v; }
            }
            // a full fisher takes its raw catch to the fish desk (a cook with a short line), else drops it
            if m.job == Job::Fisher && w.free_slots() == 0 && RAW_FISH.iter().any(|o| w.has(*o)) {
                let to = { let s = sh.lock().unwrap(); if s.fleet.fish_line.iter().any(|n| n == &m.name) || serving(&s, &m.name).is_some() { wait_tile() } else { cook_for(&s) } };
                if to.is_none() && cook_site().is_some() { sh.lock().unwrap().fleet.loads_turned_away += 1; } // line full: dropped below
                if let Some((x, z)) = to {
                    let Some(v) = go(rt, w, (x, z), &[], 3) else { return lost("the fish desk") };
                    if !v.is_empty() { return v; }
                }
            }
            // cooked fish handed back by a cook are dropped while walking (think: drop_food); not a stop here
            if w.free_slots() == 0 {
                // a woodcutter fletches the load first (shafts stack; bows are dropped on the next full pack)
                if m.job == Job::Woodcutter { if let Some(a) = fletch_action(w) { return vec![a]; } }
                return vec![Action::Drop { keep: KEEP.to_vec() }];
            }
            // fishers arrive within 10 (the spots are in the water: "walk near center" timed out a few tiles short)
            let arrive = if m.job == Job::Fisher { 10 } else { 3 };
            if !site.spread {
                let Some(v) = go(rt, w, c, &cands(&site.name, &["doric", "spawn", "tower", "gerrant"]), arrive) else { return lost(&site.name) };
                if !v.is_empty() && w.dist(c.0, c.1) > 12 { return v; }
            }
            match m.job {
                // one catch per action (fishing keeps going on its own; a level-up box between catches gets dismissed)
                // one action per inventory: a new action re-clicks, and a re-click ends the server's fishing loop (exec.rs OpNpc)
                Job::Fisher => vec![Action::OpNpc { op: 1, ntype: site.npc.unwrap_or(0), until: Cond::FreeAtMost(0), timeout: 600 }],
                _ => {
                    let per = site.cap.div_ceil(site.locs.len().max(1)).max(1);
                    let (bad, home) = { let s = sh.lock().unwrap(); (s.fleet.unreachable(), if m.job == Job::Digger { home_rank(&s, &site.name, &m.name) } else { None }) };
                    let mut locs: Vec<[i32; 3]> = site.locs.iter().filter(|l| !bad.contains(&(l[0] as u16, l[1], l[2]))).cloned().collect();
                    // every loc marked: try them all rather than plan nothing (~20 willow_rimmington workers stood
                    // "thinking" on an empty list after false marks, 2026-11-17)
                    if locs.is_empty() { locs = site.locs.clone(); }
                    // one Digger per rock (user, 2026-11-17: "one bot per ore, that will save a ton of running around"):
                    // the n-th Digger of the site (by name) works the n-th rock of the site's list (not of the reachable
                    // ones: one mark would shift every Digger's rock) and waits beside it for the respawn (the resend
                    // clicks it again the moment it's back) instead of walking the site. A home rock out of reach, or
                    // one that timed out HOME_FAILS times in a row (think), is skipped for HOME_SKIP: the Digger works
                    // the rocks no Digger owns meanwhile, else rotates over the others (2026-11-17: Diggers clicked a
                    // home rock they couldn't mine for 30+ minutes)
                    let dead = rot.home_dead.filter(|(_, t)| t.elapsed() < HOME_SKIP).map(|(r, _)| r);
                    let home = home.map(|(i, n)| (site.locs[i % site.locs.len()], n));
                    rot.home = home.map(|(r, _)| (r[0] as u16, r[1], r[2])).filter(|r| dead != Some(*r) && locs.contains(&[r.0 as i32, r.1, r.2]));
                    match (rot.home, home) {
                        (Some((id, x, z)), _) => { let free = w.free_slots();
                            vec![Action::OpLoc { op: 1, id, x, z, until: Cond::FreeAtMost(free.saturating_sub(1)), timeout: 30, resend: 3 }] }
                        (None, Some((r, n))) => {
                            let others: Vec<[i32; 3]> = locs.iter().filter(|l| **l != r).cloned().collect();
                            let spare: Vec<[i32; 3]> = others.iter().filter(|l| site.locs.iter().position(|x| x == *l).is_some_and(|j| j >= n)).cloned().collect();
                            gather_op(w, if !spare.is_empty() { &spare } else if !others.is_empty() { &others } else { &locs }, rot, Some((&m.name, sh, per)))
                        }
                        _ => gather_op(w, &locs, rot, Some((&m.name, sh, per))),
                    }
                }
            }
        }
        _ => vec![],
    }
}

/// go() without its bank stop, for a trip that carries money to spend at the end. go() banks what we hold before a
/// risky road, coins included (has_bankables): a fisher paid at Lumbridge for a net banked the 5 coins on its way to
/// Port Sarim, past Draynor, and was short again (2026-11-17).
fn go_spend(rt: &Routes, w: &World, dest: (i32, i32), cands: &[String], arrive: i32) -> Option<Vec<Action>> {
    if at(w, dest, arrive) { return Some(vec![]); }
    let goal = Goal::near(0, dest.0, dest.1, arrive);
    match ww(w, &goal) {
        Some(Lookup::Failed(_)) => None,
        Some(_) => Some(vec![Action::Travel(goal)]),
        // no webwalk data: the old route graph, still without the bank stop
        None => crate::nav::plan_trip(rt, w, dest, arrive).map(|t| t.actions).or_else(|| go(rt, w, dest, cands, arrive)),
    }
}

/// Lost the job's tool (a death keeps only the 3 most valuable items; the lost-axe random event leaves a handle): the
/// price from the treasury (want_coins), then a net at Gerrant's or an axe/pickaxe at Bob's. 2026-11-16: 13 of 41 fishers
/// had no net and clicked the spot all day for nothing. None = the tool is there, or no way to it now (work on; the next
/// think asks again).
fn retool(m: &Member, rt: &Routes, w: &World, sh: &Arc<Mutex<Shared>>, here: &Site) -> Option<Vec<Action>> {
    let s = sites();
    let site = here.name.as_str();
    // price = the most the shop asks: the price rises as its stock falls (shop.rs2). Bob's axe is 16 at full stock and 18
    // for his last one (shop_delta 20); a net is 5 and a bronze pickaxe 1 at any stock
    let (tool, npc, slot, price, at, place) = match m.job {
        Job::Fisher => (NET, NPC_GERRANT, 0, 5, s.gerrant, "gerrant"),
        Job::Woodcutter => (AXE, crate::ids::NPC_BOB, 1, 18, s.bob, "bob"),
        _ => (BRONZE_PICKAXE, crate::ids::NPC_BOB, 0, 1, s.bob, "bob"),
    };
    if w.inv.count(tool) > 0 || w.worn.count(tool) > 0 { return None; }
    if tool == BRONZE_PICKAXE && PICKAXES.iter().any(|p| w.inv.count(*p) > 0 || w.worn.count(*p) > 0) { return None; } // any tier will do
    // inventories arrive in the login burst with the stats: no stats yet = can't judge the tool yet
    if w.region() != Region::Surface || !w.stats.contains_key(&STAT_FISHING) { return None; }
    // a full pack takes neither coins (a trade or withdrawal into a full inventory that holds none fails) nor the tool
    // (Bob: "You don't have enough inventory space."). 2026-11-17: Eli Potter, a fisher made a Digger, timed out at Bob's
    // counter for an hour holding 421 coins and 25 raw fish. Bank the junk first, never drop it; tools and coins stay
    let junk = deposit_junk(w);
    if w.free_slots() == 0 && !junk.is_empty() {
        return match nearest_bank(rt, w)? { Ok(booth) => Some(vec![Action::BankOps { booth, ops: junk, timeout: 60 }]), Err(trip) => Some(trip) };
    }
    if w.inv.count(COINS) < price {
        // known (one bank per account, any booth): it can't make up the price
        let bank_short = w.bank_seen && w.inv.count(COINS) + w.bank.count(COINS) < price;
        // all the bank's coins. (Action::Bank's `until: Has(COINS)` held with the coin or two we carried: it ended on its
        // first tick without opening the bank, and the sale at the general store the same way. 2026-11-17: 14
        // woodcutters and fishers stood "thinking" at the Draynor booth for 30+ min, 2 at the store.)
        let withdraw = |booth: (u16, i32, i32)| Some(vec![Action::BankOps { booth, ops: vec![BankOp::Withdraw { obj: COINS, got: COINS, noted: false, min: 1 }], timeout: 60 }]);
        // the site's own bank (the western hub: the treasury is two boats away)
        if let (false, Some([id, bx, bz])) = (bank_short, here.bank) {
            let v = go(rt, w, (bx, bz - 2), &[], 2)?;
            return if v.is_empty() { withdraw((id as u16, bx, bz)) } else { Some(v) };
        }
        // the treasury (user, 2026-11-17): register the price; the Treasurer at the Lumbridge thieving spot tops us up
        if let Some(v) = want_coins(m, w, rt, sh, price) { return Some(v); }
        // it can't pay now: our bank, at Draynor (the tutorial leaves 25 there; go() banks coins before risky roads)
        if !bank_short {
            let v = go(rt, w, (s.dbank[0], s.dbank[1]), &cands("dbank", &["spawn", "tower", site]), 3)?;
            return if v.is_empty() { withdraw(crate::ids::LOC_BANK_BOOTH_DRAYNOR) } else { Some(v) };
        }
        // nothing there either: pickpocket it at Lumbridge (3 coins a pick). None = work on; the treasury is asked again
        return earn_fare(w, rt);
    }
    // the price in hand (paid, withdrawn or picked): off the treasury's book
    sh.lock().unwrap().fleet.coin_need.remove(&m.name);
    // the site's own shop, else Gerrant's or Bob's
    let (npc, slot, (x, z), c) = match here.shop {
        Some([n, sl, x, z]) => (n as u16, sl as usize, (x, z), vec![]),
        None => (npc, slot, (at[0], at[1]), cands(place, &["spawn", "tower", "dbank", site])),
    };
    // sold out a moment ago (think, TOOL_OUT): pickpocket at Lumbridge meanwhile instead of waiting at the counter
    if tool_out(npc, tool) { if let Some(v) = earn_fare(w, rt) { return Some(v); } }
    // straight there with the money (go_spend: no bank stop on the way)
    let v = go_spend(rt, w, (x, z), &c, 3)?;
    if !v.is_empty() { return Some(v); }
    Some(vec![Action::Shop { npc, sell: vec![], buy: Some((tool, slot)), until: Cond::Has(tool), timeout: 60 }])
}

/// A Digger's place among its site's Diggers (by name), and how many there are: its rock is the site's rock at that
/// index, and rocks from the count on belong to nobody
fn home_rank(s: &Shared, site: &str, name: &str) -> Option<(usize, usize)> {
    let mut v: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Digger && !m.retired && m.site.as_deref() == Some(site)).map(|m| m.name.as_str()).collect();
    v.sort();
    v.iter().position(|n| *n == name).map(|i| (i, v.len()))
}

/// A site worker under its site's level gets every click refused ("You need a Woodcutting level of 30 to chop down
/// this tree.", or the mining mesbox "You need a Mining level of 15…"), and rebalance only ever promotes. 2026-11-17:
/// the world restart at 18:23 rolled ~290 bots' xp back (Mining 16 → 14 on the iron rocks, Woodcutting 31 → 29 on the
/// willows) and they clicked for 30+ minutes. Deal a site it can work; true = reassigned (the next think plans it).
fn under_level(m: &Member, w: &World, site: &Site, sh: &Arc<Mutex<Shared>>) -> bool {
    let (stat, k) = match site.skill.as_str() { "wc" => (STAT_WOODCUTTING, 0), "fish" => (STAT_FISHING, 1), "mine" => (STAT_MINING, 2), _ => return false };
    // (no stats yet right after login: can't judge)
    if !w.stats.contains_key(&stat) || w.level(stat) >= site.min { return false; }
    let mut s = sh.lock().unwrap();
    // best_site reads the fleet's stats, written at the end of think: today's level first, or it may deal this site again
    if let Some(e) = s.fleet.stats.get_mut(&m.name) { e.0[k] = w.level(stat); }
    assign_job(&mut s, &m.name);
    let moved = s.roster.iter().any(|x| x.name == m.name && x.site.as_deref() != Some(site.name.as_str()));
    if moved { s.event(format!("{}: {} level {} is under {}'s {}; reassigned", m.name, site.skill, w.level(stat), site.name, site.min)); }
    moved
}

/// The loc of a failed OpLoc ("op1 loc 2092 at 2634,3136: timed out at …")
fn failed_loc(why: &str) -> Option<(u16, i32, i32)> {
    let (_, r) = why.strip_prefix("op")?.split_once(" loc ")?;
    let (id, r) = r.split_once(" at ")?;
    let (x, z) = r.split_once(':')?.0.split_once(',')?;
    Some((id.parse().ok()?, x.trim().parse().ok()?, z.trim().parse().ok()?))
}

/// A tree or rock of a work site (or of the Quartermaster's ore site)
fn resource_loc(id: u16, x: i32, z: i32) -> bool {
    let l = [id as i32, x, z];
    sites().sites.iter().any(|s| s.locs.contains(&l)) || sites().gather.locs.contains(&l)
}

/// One op on the next resource loc in rotation (trees fall and rocks deplete after a yield, so every success moves on)
/// The next tree/rock: claimed through swarm::claims when `claim` names the bot, the site's Shared and how many bots a
/// resource feeds; else (or when every one is full) one of the 3 nearest standing ones.
fn gather_op(w: &World, locs: &[[i32; 3]], rot: &mut Rot, claim: Option<(&str, &Arc<Mutex<Shared>>, usize)>) -> Vec<Action> {
    if locs.is_empty() { return vec![]; }
    // a felled tree or an empty rock is a different loc id (World::loc_changed). Walking the site's list in order
    // (2026-11-17, against "the 8 nearest" crowding) sent every normal-tree cutter across Draynor Manor's 30 trees after
    // each log, onto stumps and trees others were chopping: 500-1,400 xp/h, half at 0, "wander aimlessly" (2026-11-20)
    let standing = |l: &[i32; 3]| w.loc_changed(l[1], l[2]).is_none_or(|id| id == l[0] as u16);
    let picked = claim.and_then(|(who, sh, per)| {
        // (a tier catalog holds thousands: the nearest 200 are plenty)
        let mut cands: Vec<crate::claims::Cand> = locs.iter().map(|l| crate::claims::Cand { key: (l[0] as u16, l[1], l[2]), dist: w.dist(l[1], l[2]), up: standing(l) }).collect();
        if cands.len() > 200 { cands.select_nth_unstable_by_key(200, |c| c.dist); cands.truncate(200); }
        sh.lock().unwrap().fleet.claims.pick(who, &cands, per)
    });
    let p: [i32; 3] = match picked {
        Some(k) => [k.0 as i32, k.1, k.2],
        None => {
            let mut up: Vec<&[i32; 3]> = locs.iter().filter(|l| standing(l)).collect();
            if up.is_empty() { *locs.iter().min_by_key(|l| w.dist(l[1], l[2])).unwrap() }
            else { up.sort_by_key(|l| w.dist(l[1], l[2])); *up[(rot.seed + rot.i) % up.len().min(3)] }
        }
    };
    rot.i += 1;
    // a claimed tree out of sight (a tier catalog spans the map): web-walk next to it first; the click there finishes it
    if w.dist(p[1], p[2]) > 14 { return vec![Action::Travel(Goal::near(0, p[1], p[2], 1))]; }
    let free = w.free_slots();
    vec![Action::OpLoc { op: 1, id: p[0] as u16, x: p[1], z: p[2], until: Cond::FreeAtMost(free.saturating_sub(1)), timeout: 15, resend: 5 }]
}

// ---------------------------------------------------------------- the Quartermaster's desk
#[derive(Default)]
pub struct FTrade { requested: Option<Instant>, last: Option<Instant>, acc_main: bool, acc_conf: bool, answered: Option<Instant>,
    /// last think a trade window was up: between the trade and confirm screens main_if is None for a frame, and a
    /// request/answer sent in that gap closes the trade (seen live: kits never completed, 2026-11-16)
    seen: Option<Instant>,
    /// last move click toward our place in a line (swarm::line)
    moved: Option<Instant> }
impl FTrade { fn due(&self, ms: u64) -> bool { self.last.is_none_or(|t| t.elapsed() >= Duration::from_millis(ms)) } }

fn in_trade(w: &World) -> bool { crate::army::in_trade(w) }

/// A gatherer (giving notes) or quester (receiving a kit) at the desk.
fn partner_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ft: &mut FTrade, give: bool) {
    let qm_pid = {
        let mut s = sh.lock().unwrap();
        let qm = s.roster.iter().find(|m| m.job == Job::Quartermaster && !m.retired).map(|m| m.name.clone());
        let q = &mut s.fleet.desk;
        let business = if give { has_notes(w) } else { !has_notes(w) && !has_kit_ores(w) && w.free_slots() >= KIT.len() };
        if business && !in_trade(w) && q.current.as_deref() != Some(name) && !q.queue.iter().any(|n| n == name) { q.queue.push_back(name.into()); }
        if q.current.as_deref() != Some(name) { return; }
        qm.and_then(|qm| s.live.get(&qm).and_then(|l| l.pid))
    };
    let Some(qm_pid) = qm_pid else { return };
    if in_trade(w) { ft.seen = Some(Instant::now()); }
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            if give {
                let mut all_in = true;
                for (c, _, _) in KIT {
                    if w.inv.count(c) > 0 { all_in = false; if ft.due(900) { if let Some(slot) = w.inv.first_slot(c) { out.trade_offer_all(c, slot); ft.last = Some(Instant::now()); } } }
                }
                if all_in && w.trade_mine.used() > 0 && (!ft.acc_main || ft.due(3000)) { out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now()); }
            } else if KIT.iter().all(|(c, _, n)| w.trade_other.count(*c) >= *n) && (!ft.acc_main || ft.due(3000)) {
                out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now());
            }
        }
        Some(IF_TRADECONFIRM) => { if !ft.acc_conf || ft.due(3000) { out.if_button(COM_TRADECONFIRM_ACCEPT); ft.acc_conf = true; ft.last = Some(Instant::now()); } }
        _ => {
            ft.acc_main = false; ft.acc_conf = false;
            // exactly one pending request: re-ask only after 5 s with nothing open (a second op in flight closes the window),
            // and never in the gap between the two trade screens
            let gap = ft.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
            if w.chat.is_none() && !gap && ft.requested.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) { out.op_player_trade(qm_pid); ft.requested = Some(Instant::now()); }
        }
    }
}

/// The Quartermaster: pick the next partner standing at the desk, answer its request once, hand out a kit or take notes.
fn qm_tick(w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ft: &mut FTrade) {
    let qm_spot = sites().qm();
    let mut s = sh.lock().unwrap();
    if !in_trade(w) && s.fleet.desk.done_at.is_none() { s.fleet.stock = [w.inv.count(CERT_CLAY), w.inv.count(CERT_COPPER), w.inv.count(CERT_IRON)]; }
    let near = |l: &crate::army::Live| l.online && l.pos.is_some_and(|(x, z, _)| (x - qm_spot.0).abs().max((z - qm_spot.1).abs()) <= 6);
    if s.fleet.desk.current.is_none() {
        let can_kit = KIT.iter().enumerate().all(|(i, (_, _, n))| s.fleet.stock[i] >= *n);
        for _ in 0..s.fleet.desk.queue.len() {
            let Some(c) = s.fleet.desk.queue.pop_front() else { break };
            let Some(job) = s.roster.iter().find(|m| m.name == c).map(|m| m.job) else { continue };
            if !s.live.get(&c).is_some_and(near) { continue; } // walked off: it re-queues when it's back
            if job == Job::Quester && !can_kit { s.fleet.desk.queue.push_back(c); continue; }
            // read the stock from our own inventory (after a reload s.fleet.stock is still 0: booked a whole stock as a delivery)
            let stock = [w.inv.count(CERT_CLAY), w.inv.count(CERT_COPPER), w.inv.count(CERT_IRON)];
            let d = &mut s.fleet.desk;
            d.current = Some(c); d.picked = Some(Instant::now()); d.stock_before = stock; d.done_at = None;
            *ft = FTrade::default();
            break;
        }
    }
    // the window says who we're trading with. After a hot reload (desk state is in memory) the desk had picked a gatherer
    // while the window was a quester's: it never offered/accepted right and kits stopped (2026-11-16). Believe the window.
    if in_trade(w) && s.fleet.desk.done_at.is_none() {
        let who = w.texts.get(&COM_TRADE_OTHERPLAYER).and_then(|t| t.split_once(": ").map(|(_, n)| n.trim().to_string()));
        if let Some(n) = who.and_then(|who| s.roster.iter().find(|m| m.name.eq_ignore_ascii_case(&who)).map(|m| m.name.clone())) {
            if s.fleet.desk.current.as_deref() != Some(n.as_str()) {
                let before: [u32; 3] = [CERT_CLAY, CERT_COPPER, CERT_IRON].map(|c| w.inv.count(c) + w.trade_mine.count(c));
                let was = s.fleet.desk.current.clone();
                s.event(format!("desk: the open window is with {n}, not {was:?}; following the window"));
                let d = &mut s.fleet.desk;
                if let Some(old) = d.current.replace(n.clone()) { d.queue.push_front(old); }
                d.queue.retain(|x| x != &n); d.picked = Some(Instant::now()); d.stock_before = before;
            }
        }
    }
    let Some(partner) = s.fleet.desk.current.clone() else { return };
    // a completed trade: book it when the stock moved (or after 2 s)
    if let Some(t) = s.fleet.desk.done_at {
        let now = [w.inv.count(CERT_CLAY), w.inv.count(CERT_COPPER), w.inv.count(CERT_IRON)];
        if !in_trade(w) && (now != s.fleet.desk.stock_before || t.elapsed() > Duration::from_secs(2)) { book_trade(&mut s, now); }
        return;
    }
    if !in_trade(w) && !s.live.get(&partner).is_some_and(near) { s.event(format!("desk: {partner} left; next")); s.fleet.desk.current = None; return; }
    let quester = s.roster.iter().any(|m| m.name == partner && m.job == Job::Quester);
    if in_trade(w) { s.fleet.desk.picked = Some(Instant::now()); }
    if s.fleet.desk.picked.is_some_and(|t| t.elapsed() > Duration::from_secs(15)) {
        s.event(format!("desk: {partner} never traded (15 s); back of the queue"));
        s.fleet.desk.current = None; s.fleet.desk.queue.push_back(partner);
        drop(s); if in_trade(w) { out.close_modal(); } return;
    }
    let pid = s.live.get(&partner).and_then(|l| l.pid);
    let req = s.fleet.desk.req.clone();
    drop(s);
    if in_trade(w) { ft.seen = Some(Instant::now()); }
    if in_trade(w) && ft.due(2500) {
        sh.lock().unwrap().event(format!("desk: in {} with {partner} (quester {quester}): offered {:?}, they offer {} items, inv notes {:?}, accepted {}/{}",
            if w.main_if == Some(IF_TRADEMAIN) { "trade" } else { "confirm" }, KIT.map(|(c, _, _)| w.trade_mine.count(c)), w.trade_other.used(),
            KIT.map(|(c, _, _)| w.inv.count(c)), ft.acc_main, ft.acc_conf));
    }
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            if quester {
                // offer exactly the kit: offer-5 / offer-1, one op per think, then accept once it's exact
                let mut exact = true;
                for (c, _, n) in KIT {
                    let have = w.trade_mine.count(c);
                    if have < n {
                        exact = false;
                        if ft.due(700) { if let Some(slot) = w.inv.first_slot(c) { out.inv_button(if n - have >= 5 { 2 } else { 1 }, c, slot, COM_TRADESIDE_INV); ft.last = Some(Instant::now()); } }
                        break;
                    } else if have > n {
                        exact = false;
                        if ft.due(700) { if let Some(slot) = w.trade_mine.first_slot(c) { out.inv_button(1, c, slot, COM_TRADEMAIN_INV); ft.last = Some(Instant::now()); } }
                        break;
                    }
                }
                if exact && (!ft.acc_main || ft.due(3000)) { out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now()); }
            } else if w.trade_other.used() > 0 && (!ft.acc_main || ft.due(3000)) {
                out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now());
            }
        }
        Some(IF_TRADECONFIRM) => { if !ft.acc_conf || ft.due(3000) { out.if_button(COM_TRADECONFIRM_ACCEPT); ft.acc_conf = true; ft.last = Some(Instant::now()); } }
        _ => {
            ft.acc_main = false; ft.acc_conf = false;
            let gap = ft.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
            if let (Some((who, at)), Some(pid)) = (req, pid) {
                if who == partner && at.elapsed() < Duration::from_secs(4) && ft.answered != Some(at) && w.chat.is_none() && !gap {
                    out.op_player_trade(pid); ft.answered = Some(at); ft.last = Some(Instant::now());
                    sh.lock().unwrap().event(format!("desk: answering {partner}'s trade request"));
                } else if who != partner && at.elapsed() < Duration::from_millis(400) {
                    sh.lock().unwrap().event(format!("desk: request from {who} ignored (current partner {partner})"));
                }
            }
            // idle: back to the spot (answering a request walks us next to the partner)
            if ft.answered.is_none_or(|t| t.elapsed() > Duration::from_secs(6)) && w.dist(qm_spot.0, qm_spot.1) > 2 && ft.due(2000) { out.move_click(qm_spot.0, qm_spot.1, false); ft.last = Some(Instant::now()); }
        }
    }
}

fn book_trade(s: &mut Shared, now: [u32; 3]) {
    s.fleet.desk.done_at = None;
    let Some(p) = s.fleet.desk.current.take() else { return };
    let before = s.fleet.desk.stock_before;
    s.fleet.stock = now;
    if now.iter().zip(before.iter()).all(|(a, b)| a <= b) && now != before {
        s.fleet.kits_given += 1;
        s.event(format!("desk: kit → {p} (stock clay {} copper {} iron {})", now[0], now[1], now[2]));
    } else {
        let got: Vec<u32> = now.iter().zip(before.iter()).map(|(a, b)| a.saturating_sub(*b)).collect();
        for i in 0..3 { s.fleet.ore_in[i] += got[i] as u64; }
        s.event(format!("desk: {p} → {} clay, {} copper, {} iron (stock {} / {} / {})", got[0], got[1], got[2], now[0], now[1], now[2]));
    }
}

/// standing at the desk with something to trade
fn wants_desk(m: &Member, w: &World) -> bool {
    let s = sites();
    if w.dist(s.qm_spot[0], s.qm_spot[1]) > 6 || w.region() != Region::Surface { return false; }
    match m.job {
        Job::Gatherer | Job::Hauler | Job::Digger | Job::Carrier => has_notes(w) || in_trade(w),
        Job::Quester => !m.doric && ((!has_notes(w) && !has_kit_ores(w) && w.free_slots() >= KIT.len()) || in_trade(w)),
        _ => false,
    }
}

// ---------------------------------------------------------------- iron banking (Diggers and Haulers)
/// both boat fares (nav.rs FARE)
const BOAT_FARE: u32 = 30;

/// Pickpocket men/women at the Lumbridge thieving site until we can pay the boats (thief plan's mark, one pick per action)
/// men and women west of White Wolf Mountain (map spawns of npc types 1-4): Yanille's east and west streets
const WEST_MARKS: [(i32, i32); 2] = [(2596, 3105), (2567, 3083)];
fn earn_fare(w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let site = sites().sites.iter().find(|x| x.kind == "thieve")?;
    // Lumbridge when we can get there; past White Wolf Mountain without the two boat fares we can't (the mountain's
    // exposure is over MAX_RISK), so the nearest reachable men and women west of it (Yanille). Rhea Hewer, 14 coins at
    // Yanille, retried the Lumbridge trip once a minute and relogged on the failures (2026-11-17).
    let c = std::iter::once((site.center[0], site.center[1])).chain(WEST_MARKS.iter().copied())
        .filter(|c| w.dist(c.0, c.1) <= 25 || reachable(w, *c, 3)).min_by_key(|c| w.dist(c.0, c.1))?;
    let v = go(rt, w, c, &cands(&site.name, &["spawn", "tower"]), 3)?;
    if !v.is_empty() && w.dist(c.0, c.1) > 25 { return Some(v); }
    let bad: Vec<u16> = { let b = BAD_NPCS.lock().unwrap(); b.iter().filter(|(_, t)| t.elapsed() < BAD_NPC_FOR).map(|(n, _)| *n).collect() };
    let mark = w.npcs.list.iter().filter(|n| site.npcs.contains(&n.ntype) && w.dist(n.x, n.z) <= 25 && !bad.contains(&n.nid))
        .min_by_key(|n| ((n.x - c.0).abs().max((n.z - c.1).abs()), n.nid));
    // no mark in sight: wait here for one (the rest of the plan would walk us off to where we can't pay or work)
    let Some(mark) = mark else { return Some(vec![Action::WalkNear(c.0, c.1, 3)]) };
    Some(vec![Action::OpNpcId { op: 3, nid: mark.nid, timeout: 30, until: Cond::Any(vec![Cond::Msg("You pick"), Cond::Msg("they're dead")]) }])
}

/// An iron site's banking: a full load (or ore left over by the bank) → note it at the site's bank; a 150-note batch
/// (or every load, at the Quartermaster's own bank) → the Quartermaster, when there's a safe road and the site isn't a
/// regional hub (its iron stays banked for local smelters). None = nothing to bank yet.
fn iron_bank_trip(site: &Site, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let [bid, bx, bz] = site.haul_bank?;
    let qm = sites().qm();
    let qm_bank = (bx - qm.0).abs().max((bz - qm.1).abs()) <= 10;
    let (notes, ore) = (w.inv.count(CERT_IRON), w.inv.count(IRON));
    if notes > 0 && (notes >= HAUL_BATCH || qm_bank) && ore == 0 && site.hub.is_none() {
        if let Some(v) = go(rt, w, qm, &[], 3) { return Some(v); } // at the desk: partner_tick
    }
    if w.free_slots() == 0 || (ore > 0 && w.dist(bx, bz) <= 6) {
        let v = go(rt, w, (bx, bz + 1), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let road = site.hub.is_none() && reachable(w, qm, 3);
        // everything but our pickaxes: ore, gems, notes (un-noted on deposit), coins (a miner needs none at the rocks;
        // boat fares and pickaxe money come from the treasury or a pickpocketed fare), other jobs' tools (a net or axe
        // from an old job took an ore slot every trip: user, 2026-11-17), then the iron back as notes to deliver
        let mut kinds: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !PICKAXES.contains(o)).collect();
        kinds.sort(); kinds.dedup();
        let mut ops: Vec<BankOp> = kinds.into_iter().map(BankOp::DepositAll).collect();
        if road { ops.push(BankOp::Withdraw { obj: IRON, got: CERT_IRON, noted: true, min: 1 }); }
        return Some(vec![Action::BankOps { booth: (bid as u16, bx, bz), ops, timeout: 60 }]);
    }
    None
}

// ---------------------------------------------------------------- iron haulers (Job::Hauler)
/// notes a Hauler carries before it walks them to the Quartermaster (when its bank isn't the Quartermaster's)
const HAUL_BATCH: u32 = 150;

/// An iron site's courier: pick up the ore its Diggers drop (TakeObj), note it at the site's bank, and bring the notes
/// to the Quartermaster at Falador west (the existing gatherer handover: wants_desk → partner_tick). A site with no
/// safe road to Falador (nav finds none under MAX_RISK) keeps its iron in that bank for a regional smelter.
fn hauler_plan(m: &Member, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let site = sites().site(m.site.as_deref()?)?;
    let [bid, bx, bz] = site.haul_bank?;
    let booth = (bid as u16, bx, bz);
    let qm = sites().qm();
    let qm_bank = (bx - qm.0).abs().max((bz - qm.1).abs()) <= 10;
    let notes = w.inv.count(CERT_IRON);
    let ore = w.inv.count(IRON);
    // deliver: a batch (or every load, when this is the Quartermaster's own bank); a hub's iron stays in its bank
    if notes > 0 && (notes >= HAUL_BATCH || qm_bank) && ore == 0 && site.hub.is_none() {
        if let Some(v) = go(rt, w, qm, &[], 3) { return Some(v); } // empty at the desk: partner_tick trades
    }
    let mut keep = KEEP.to_vec(); keep.extend([IRON, CERT_IRON]);
    if w.inv.slots.iter().flatten().any(|(o, _)| !keep.contains(o)) { return Some(vec![Action::Drop { keep }]); }
    if w.free_slots() == 0 || (ore > 0 && w.dist(bx, bz) <= 6) {
        let v = go(rt, w, (bx, bz + 1), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        // notes are un-noted on deposit; withdraw them all back as notes when we can deliver, else leave them banked
        let road = site.hub.is_none() && reachable(w, qm, 3);
        let mut ops = vec![BankOp::DepositAll(IRON), BankOp::DepositAll(CERT_IRON)];
        if road { ops.push(BankOp::Withdraw { obj: IRON, got: CERT_IRON, noted: true, min: 1 }); }
        return Some(vec![Action::BankOps { booth, ops, timeout: 60 }]);
    }
    let c = (site.center[0], site.center[1]);
    let v = go(rt, w, c, &cands(&site.name, &["spawn", "tower", "doric", "qm"]), 10)?;
    if !v.is_empty() && w.dist(c.0, c.1) > 12 { return Some(v); }
    let skip = |x: i32, z: i32| BAD_TAKES.lock().unwrap().iter().any(|(bx, bz, t)| *bx == x && *bz == z && t.elapsed() < Duration::from_secs(600));
    if let Some((x, z)) = w.objs.iter().filter(|(_, v)| v.iter().any(|(o, _)| *o == IRON)).map(|(p, _)| *p)
        .filter(|(x, z)| w.dist(*x, *z) <= 15 && !skip(*x, *z)).min_by_key(|(x, z)| w.dist(*x, *z)) {
        return Some(vec![Action::TakeObj { x, z, obj: IRON, timeout: 20 }]);
    }
    // nothing on the ground yet: stay by the rocks (the Diggers drop a load every few minutes). A Wait that times out
    // would count as a failure every 3 s (12 in a row relog); WalkNear is done at once when we're there.
    Some(vec![Action::WalkNear(c.0, c.1, 6)])
}

// ---------------------------------------------------------------- bronze smithing (Job::Smith)
/// What to make at the anvil for the most xp per click: xp is per bar, time per item (5 ticks), so the most bars per
/// item the level allows. (obj, menu column, slot in it, bars) from smithing.inv: dagger 1 bar (lvl 1), scimitar 2 (5),
/// warhammer 3 (9).
fn smith_product(lvl: u8) -> (u16, u16, usize, u32) {
    if lvl >= 9 { (1337, COM_SMITH_COL2, 2, 3) } else if lvl >= 5 { (1321, COM_SMITH_COL1, 2, 2) } else { (1205, COM_SMITH_COL1, 0, 1) }
}
/// The same for iron (smithing.inv smithing_iron1-4): dagger 1 bar (15), scimitar 2 (20), warhammer 3 (24), platebody 5 (33)
fn iron_product(lvl: u8) -> (u16, u16, usize, u32) {
    if lvl >= 33 { (1115, COM_SMITH_COL3, 3, 5) } else if lvl >= 24 { (1335, COM_SMITH_COL2, 2, 3) } else if lvl >= 20 { (1323, COM_SMITH_COL1, 2, 2) } else { (1203, COM_SMITH_COL1, 0, 1) }
}
/// a smith's anvil: smiths in name order, dealt round the Varrock west anvils
fn smith_anvil(s: &Shared, sm: &Smithy, name: &str) -> [i32; 3] {
    let mut v: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired).map(|m| m.name.as_str()).collect();
    v.sort();
    sm.anvils[v.iter().position(|n| *n == name).unwrap_or(0) % sm.anvils.len().max(1)]
}

/// Bronze to Smithing 15 (user, 2026-11-17: the accounts the iron pipeline needs). Collect 13 copper + 13 tin (the
/// Diggers' dropped ore first, else mine it), smelt at the Lumbridge furnace (one use per bar), smith
/// the most-bars item at a Varrock west anvil ("Make 10", 5 ticks an item), drop the products. The menu clicks are in
/// think (smith_ui). A level-up box stops a loop (authentic); the Wait ends on it and the next use carries on.
fn smith_plan(m: &Member, w: &World, rt: &Routes, rot: &mut Rot, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    if w.level(STAT_SMITHING) >= 15 {
        if let Some(v) = keeper_plan(m, w, rt, sh) { return Some(v); }
        return iron_plan(m, w, rt, sh);
    }
    let sm = sites().smithy.as_ref()?;
    let mine = sites().site(&sm.mine)?;
    let (_, _, _, per) = smith_product(w.level(STAT_SMITHING));
    const SMITH_KEEP: [u16; 11] = [HAMMER, COINS, BRONZE_PICKAXE, COPPER, TIN, BRONZE_BAR, 1267, 1269, 1273, 1271, 1275];
    if w.inv.slots.iter().flatten().any(|(o, _)| !SMITH_KEEP.contains(o)) { return Some(vec![Action::Drop { keep: SMITH_KEEP.to_vec() }]); }
    let (cu, tin, bars) = (w.inv.count(COPPER), w.inv.count(TIN), w.inv.count(BRONZE_BAR));
    let pairs = cu.min(tin);
    let [fid, fx, fz] = sm.furnace;
    // smelt: a full load, or carrying on at the furnace
    if pairs > 0 && ((cu >= 13 && tin >= 13) || w.free_slots() == 0 || w.dist(fx, fz) <= 6) {
        let v = go(rt, w, (fx, fz), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        // ore used on the furnace smelts one bar at once (smelt_ore_single; the menu is only on the furnace's own op):
        // one use per bar, like cooking. 2026-11-17: a "wait for 10" after it made 1 bar per 45 s timeout.
        return Some(vec![Action::UseOnLoc { id: fid as u16, x: fx, z: fz, obj: COPPER, until: Cond::CountBelow(COPPER, cu), timeout: 20 }]);
    }
    // smith: no ore left to smelt, enough bars for the item
    if pairs == 0 && bars >= per {
        if !w.has(HAMMER) {
            // broke (a death drops the coins): the treasury first (a 0-coin buy failed silently forever, 2026-11-17)
            if let Some(v) = want_coins(m, w, rt, sh, 30) { return Some(v); }
            // Lumbridge general store, stock slot 7 (index 6): hammer
            let v = go(rt, w, (sm.store[0], sm.store[1]), &["spawn_to_general_store".to_string(), "tower_to_general_store".to_string()], 3)?;
            if !v.is_empty() { return Some(v); }
            return Some(vec![Action::Shop { npc: crate::ids::NPC_GENERAL_STORE, sell: vec![], buy: Some((HAMMER, 6)), until: Cond::Has(HAMMER), timeout: 60 }]);
        }
        let [aid, ax, az] = smith_anvil(&sh.lock().unwrap(), sm, &m.name);
        let v = go(rt, w, (ax, az), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let left = (bars as i64 - (per * 10) as i64 + 1).max(1) as u32;
        return Some(vec![
            Action::UseOnLoc { id: aid as u16, x: ax, z: az, obj: BRONZE_BAR, until: Cond::CountBelow(BRONZE_BAR, bars), timeout: 20 },
            Action::Wait { until: Cond::Any(vec![Cond::CountBelow(BRONZE_BAR, left), Cond::CountBelow(BRONZE_BAR, per), Cond::Msg("Congratulations")]), timeout: 60 },
        ]);
    }
    // collect: the scarcer of copper/tin, up to 13 each
    let c = (mine.center[0], mine.center[1]);
    let v = go(rt, w, c, &cands(&mine.name, &["spawn", "tower"]), 10)?;
    if !v.is_empty() && w.dist(c.0, c.1) > 12 { return Some(v); }
    let want: Vec<u16> = { let mut v = vec![]; if cu < 13 { v.push(COPPER); } if tin < 13 { v.push(TIN); } v.sort_by_key(|o| w.inv.count(*o)); v };
    if want.is_empty() || w.free_slots() == 0 { return Some(vec![Action::Drop { keep: vec![HAMMER, COINS, BRONZE_PICKAXE, BRONZE_BAR] }]); } // unbalanced, no room: start over
    // the Diggers' dropped ore first (working together: no rock taken from them)
    let skip = |x: i32, z: i32| BAD_TAKES.lock().unwrap().iter().any(|(bx, bz, t)| *bx == x && *bz == z && t.elapsed() < Duration::from_secs(600));
    for o in &want {
        if let Some((x, z)) = w.objs.iter().filter(|(_, v)| v.iter().any(|(oo, _)| oo == o)).map(|(p, _)| *p)
            .filter(|(x, z)| w.dist(*x, *z) <= 15 && !skip(*x, *z)).min_by_key(|(x, z)| w.dist(*x, *z)) {
            return Some(vec![Action::TakeObj { x, z, obj: *o, timeout: 20 }]);
        }
    }
    // none on the ground: mine it (we keep the Digger's pickaxe)
    let rocks: &[u16] = if want[0] == COPPER { &[2090, 2091] } else { &[2094, 2095] };
    let bad = sh.lock().unwrap().fleet.unreachable();
    let locs: Vec<[i32; 3]> = mine.locs.iter().filter(|l| rocks.contains(&(l[0] as u16)) && !bad.contains(&(l[0] as u16, l[1], l[2]))).cloned().collect();
    if locs.is_empty() { return Some(vec![Action::WalkNear(c.0, c.1, 3)]); }
    Some(gather_op(w, &locs, rot, Some((&m.name, sh, 1))))
}

/// The anvil menu ("Make 10" of our best item) and, if it ever opens, the furnace's ("Smelt 10" bronze); once per 1.2 s
fn smith_ui(w: &World, out: &mut Out, last: &mut Option<Instant>) {
    if last.is_some_and(|t| t.elapsed() < Duration::from_millis(1200)) { return; }
    if w.chat == Some(IF_SMELTING) { out.if_button(COM_SMELT_BRONZE_10); *last = Some(Instant::now()); }
    else if w.main_if == Some(IF_SMITHING) {
        let (o, col, slot, _) = if w.has(IRON_BAR) { iron_product(w.level(STAT_SMITHING)) } else { smith_product(w.level(STAT_SMITHING)) };
        out.inv_button(3, o, slot, col); *last = Some(Instant::now());
    }
}

// ---------------------------------------------------------------- fletching (user, 2026-11-20)
// Woodcutters fletch a full load before they'd drop it: normal logs into arrow shafts, oak and willow logs into the best
// bow their level allows (the bows are then dropped; the shafts stack and are kept). The normal-tree sites are the shaft
// crew: a crew member moves up to the oaks only when an oak cutter with less Fletching takes its place (fletch_swaps), so
// the crew levels in turn and the normal trees always make shafts. Knives come from the Cutler's desk on the Varrock spawn.

/// a woodcut site's tree tier by its Woodcutting gate: 0 normal trees, 1 oaks, 2 willows
pub fn wc_tier(site: &Site) -> usize { match site.min { 0..=14 => 0, 15..=29 => 1, _ => 2 } }
/// Fletching each tier's logs need (shafts from 1; an oak shortbow at 20, a willow shortbow at 35) and the Woodcutting
/// each tier's trees need
pub const FLETCH_AT: [u8; 3] = [1, 20, 35];
pub const WC_AT: [u8; 3] = [1, 15, 30];
/// what to make of `log` at Fletching `lvl`: (make-menu, its Make X button). None: nothing yet (the logs are dropped)
pub fn fletch_pick(log: u16, lvl: u8) -> Option<(u16, u16)> {
    match log {
        LOGS => Some((IF_MULTI3, MULTI3_MAKEX_SHAFTS)),
        OAK_LOGS if lvl >= 25 => Some((IF_MULTI2, MULTI2_MAKEX_LONG)),
        OAK_LOGS if lvl >= 20 => Some((IF_MULTI2, MULTI2_MAKEX_SHORT)),
        WILLOW_LOGS if lvl >= 40 => Some((IF_MULTI2, MULTI2_MAKEX_LONG)),
        WILLOW_LOGS if lvl >= 35 => Some((IF_MULTI2, MULTI2_MAKEX_SHORT)),
        _ => None,
    }
}
/// the fletch step for a full load, if we hold a knife and logs our level can use
fn fletch_action(w: &World) -> Option<Action> {
    if !w.has(KNIFE) || !w.stats.contains_key(&STAT_FLETCHING) { return None; }
    let lvl = w.level(STAT_FLETCHING);
    [LOGS, OAK_LOGS, WILLOW_LOGS].into_iter().filter(|l| w.has(*l))
        .find_map(|l| fletch_pick(l, lvl).map(|(menu, button)| Action::Fletch { knife: KNIFE, log: l, menu, button, timeout: 150 }))
}
pub fn knife_desk() -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: KNIFE_SPOT.0, name: "knife_out", flow: crate::desk::Flow::ToPartner, at: (KNIFE_SPOT.1, KNIFE_SPOT.2), radius: 4, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::Always }
}
pub fn cutler(s: &Shared) -> Option<String> { s.roster.iter().find(|m| m.job == Job::Cutler && !m.retired).map(|m| m.name.clone()) }
fn knives_of(s: &Shared, name: &str) -> u32 { s.live.get(name).map(|l| l.inv.iter().filter(|(o, _)| *o == KNIFE).map(|(_, n)| *n).sum()).unwrap_or(0) }
fn at_knife_spot(w: &World) -> bool { w.pos().is_some_and(|p| p.2 == KNIFE_SPOT.0) && w.dist(KNIFE_SPOT.1, KNIFE_SPOT.2) <= 3 }
/// one knife to a woodcutter holding none, while the Cutler holds one
fn knife_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    (knives_of(s, partner) == 0 && knives_of(s, &cutler(s)?) > 0).then(|| vec![(KNIFE, 1)])
}
/// a woodcutter at a site whose logs its Fletching can use, without a knife (a death keeps only 3 items)
fn wants_knife(m: &Member, w: &World, site: &Site) -> bool {
    m.job == Job::Woodcutter && !w.has(KNIFE) && w.stats.contains_key(&STAT_FLETCHING) && w.level(STAT_FLETCHING) >= FLETCH_AT[wc_tier(site)]
}
/// claims last this long (a trip from Rimmington and the wait in line)
const KNIFE_CLAIM: Duration = Duration::from_secs(20 * 60);
/// The way to the knife desk for a woodcutter that wants one, while the Cutler has stock for it: at most the Cutler's
/// stock set out at once (the rest keep cutting and dropping, and ask again next think). Empty: at the desk (think runs it).
fn knife_trip(m: &Member, w: &World, site: &Site, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let mut s = sh.lock().unwrap();
    s.fleet.knife_claims.retain(|_, t| t.elapsed() < KNIFE_CLAIM);
    if !wants_knife(m, w, site) { s.fleet.knife_claims.remove(&m.name); return None; }
    let c = cutler(&s)?;
    if !s.fleet.knife_claims.contains_key(&m.name) {
        if s.fleet.knife_claims.len() as u32 >= knives_of(&s, &c) { return None; }
        s.fleet.knife_claims.insert(m.name.clone(), Instant::now());
        let k = knives_of(&s, &c); s.event(format!("{}: fetching a knife from {c} ({k} in stock)", m.name));
    }
    drop(s);
    sh.lock().unwrap().live.entry(m.name.clone()).or_default().state = "fetching a knife".into();
    if at_knife_spot(w) { return Some(vec![]); }
    Some(vec![Action::Travel(Goal::near(KNIFE_SPOT.0, KNIFE_SPOT.1, KNIFE_SPOT.2, 2))])
}
/// The Cutler: anything but knives and coins out, then stand on the spawn and take each knife as it appears (up to
/// KNIFE_STOCK). Between knives it stands (empty plan); think runs its desk when someone is in line.
fn cutler_plan(w: &World) -> Vec<Action> {
    if w.inv.slots.iter().flatten().any(|(o, _)| !matches!(*o, KNIFE | COINS | AXE)) { return vec![Action::Drop { keep: vec![KNIFE, COINS, AXE] }]; }
    if !(w.pos().is_some_and(|p| p.2 == KNIFE_SPOT.0) && w.dist(KNIFE_SPOT.1, KNIFE_SPOT.2) <= 1) {
        return vec![Action::Travel(Goal::near(KNIFE_SPOT.0, KNIFE_SPOT.1, KNIFE_SPOT.2, 0))];
    }
    let (x, z) = (KNIFE_SPOT.1, KNIFE_SPOT.2);
    if w.inv.count(KNIFE) < KNIFE_STOCK && w.free_slots() > 0 && w.objs.get(&(x, z)).is_some_and(|v| v.iter().any(|(o, _)| *o == KNIFE)) {
        return vec![Action::TakeObj { x, z, obj: KNIFE, timeout: 10 }];
    }
    vec![]
}
/// The fletching tiers' cutover (user, 2026-11-20: "44 bots at first making shafts until they can do oaks, then as those
/// level up we bring one of the other woodcutters over"): a bot one tier down with the Fletching (and Woodcutting) for the
/// next tier trades sites with the bot up there with the least Fletching below that tier's need. Loads stay put, the lower
/// tier stays staffed (once everyone has the level nobody swaps, and the normal trees keep making shafts). One swap per
/// tier boundary per rebalance.
fn fletch_swaps(s: &mut Shared, moves: &mut usize) {
    let online = |s: &Shared, n: &str| s.live.get(n).is_some_and(|l| l.online);
    for lo in 0..2usize {
        if *moves + 2 > 4 { return; }
        let need = FLETCH_AT[lo + 1];
        let tier_of = |m: &Member| m.site.as_deref().and_then(|n| sites().site(n)).filter(|x| x.kind == "wc").map(|x| wc_tier(&x));
        let woodcutters: Vec<(String, String, usize, Option<u8>, u8)> = s.roster.iter()
            .filter(|m| m.job == Job::Woodcutter && !m.retired && online(s, &m.name))
            .filter_map(|m| Some((m.name.clone(), m.site.clone()?, tier_of(m)?, s.fleet.fletch.get(&m.name).copied(), skill_level(s, &m.name, "wc"))))
            .collect();
        let up = woodcutters.iter().filter(|(_, _, t, f, wc)| *t == lo && f.is_some_and(|f| f >= need) && *wc >= WC_AT[lo + 1])
            .max_by_key(|(n, _, _, f, _)| (*f, std::cmp::Reverse(n.clone())));
        let down = woodcutters.iter().filter(|(_, _, t, f, _)| *t == lo + 1 && f.unwrap_or(1) < need)
            .min_by_key(|(n, _, _, f, _)| (f.unwrap_or(1), n.clone()));
        let (Some(u), Some(d)) = (up.cloned(), down.cloned()) else { continue };
        if let Some(mm) = member_mut(s, &u.0) { mm.site = Some(d.1.clone()); }
        if let Some(mm) = member_mut(s, &d.0) { mm.site = Some(u.1.clone()); }
        s.event(format!("fletching: {} (Fletching {}) {} → {}; {} (Fletching {}) {} → {}", u.0, u.3.unwrap_or(0), u.1, d.1, d.0, d.3.unwrap_or(1), d.1, u.1));
        s.save_roster(); *moves += 2;
    }
}

/// status JSON: woodcutters per tier, how many hold a knife and fletch, Fletching levels, shafts held, the Cutler's stock
fn fletch_status(s: &Shared) -> serde_json::Value {
    let mut tiers = [[0u32; 3]; 3]; // per tier: woodcutters, with a knife, able to fletch there
    let mut levels = std::collections::BTreeMap::<u8, u32>::new();
    let mut shafts = 0u32;
    for m in s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired) {
        let Some(t) = m.site.as_deref().and_then(|n| sites().site(n)).filter(|x| x.kind == "wc").map(|x| wc_tier(&x)) else { continue };
        let f = s.fleet.fletch.get(&m.name).copied().unwrap_or(1);
        tiers[t][0] += 1;
        if knives_of(s, &m.name) > 0 { tiers[t][1] += 1; if f >= FLETCH_AT[t] { tiers[t][2] += 1; } }
        *levels.entry(f / 5 * 5).or_default() += 1;
        shafts += s.live.get(&m.name).map(|l| l.inv.iter().filter(|(o, _)| *o == ARROW_SHAFT).map(|(_, n)| *n).sum::<u32>()).unwrap_or(0);
    }
    let c = cutler(s);
    let tiers: Vec<serde_json::Value> = ["normal", "oak", "willow"].iter().zip(tiers).map(|(n, t)| serde_json::json!({"tier": n, "woodcutters": t[0], "knives": t[1], "fletching": t[2]})).collect();
    serde_json::json!({
        "tiers": tiers,
        "levels_by_5": levels, "shafts_held": shafts,
        "cutler": c, "knives_in_stock": c.as_deref().map(|c| knives_of(s, c)).unwrap_or(0), "claims": s.fleet.knife_claims.len(),
        "desk": crate::desk::status(s, &knife_desk()),
    })
}

#[doc(hidden)]
pub fn fletch_swaps_for_test(s: &mut Shared, moves: &mut usize) { fletch_swaps(s, moves) }

// ---------------------------------------------------------------- the treasury (Job::Treasurer, swarm::desk)
/// a thief hands in its coins once it holds this many (deaths drop the stack where it fell: don't carry a fortune)
const THEFT_BATCH: u32 = 2000;
/// the treasury stands at the thieving spot (thieves never walk to it)
pub fn treasury_spot() -> Option<(i32, i32)> { sites().sites.iter().find(|x| x.kind == "thieve").map(|x| (x.center[0], x.center[1])) }
pub fn coin_in_desk() -> crate::desk::DeskSpec {
    // radius 25: thieves pickpocket marks up to 25 tiles from the spot (at 10, a thief at its mark fell out of its own
    // trade and the owner ended the turn mid-trade: 28 confirm screens left to the 20 s watchdog, 2026-11-17)
    crate::desk::DeskSpec { level: 0, name: "coin_in", flow: crate::desk::Flow::ToOwner, at: treasury_spot().unwrap_or((3222, 3222)), radius: 25, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::IfHolding }
}
pub fn coin_out_desk() -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: 0, name: "coin_out", flow: crate::desk::Flow::ToPartner, at: treasury_spot().unwrap_or((3222, 3222)), radius: 25, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::Always }
}
pub fn treasurer(s: &Shared) -> Option<String> { s.roster.iter().find(|m| m.job == Job::Treasurer && !m.retired).map(|m| m.name.clone()) }
fn coins_of(s: &Shared, name: &str) -> u32 { s.live.get(name).map(|l| l.inv.iter().filter(|(o, _)| *o == COINS).map(|(_, n)| *n).sum()).unwrap_or(0) }
/// coins in from a thief (all of them); coins out to a worker (what it registered), when the treasury has them
fn coin_load(s: &Shared, spec: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    match spec.name {
        "coin_in" => s.roster.iter().any(|m| m.name == partner && m.job == Job::Thief).then(|| vec![(COINS, 0)]),
        _ => {
            let need = s.fleet.coin_need.get(partner)?.saturating_sub(coins_of(s, partner));
            (need > 0 && coins_of(s, &treasurer(s)?) >= need).then(|| vec![(COINS, need)])
        }
    }
}

// ---------------------------------------------------------------- iron bars for questing Steels (the bar desk)
/// The Knight's Sword needs 2 iron bars, and Smithing 15 is 2,411 xp of bronze per Steel: the fleet's iron smiths
/// (Smithing 52, 2026-11-18) bank bars at the Falador west bank anyway. One of them, the keeper, takes bars out of its
/// bank while a Steel needs some and hands them over at this spot (beside the Quartermaster's), like the treasury's
/// coin_out desk.
pub const BAR_SPOT: (i32, i32) = (2945, 3372);
pub fn bar_out_desk() -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: 0, name: "bar_out", flow: crate::desk::Flow::ToPartner, at: BAR_SPOT, radius: 20, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::Always }
}
/// a smith with no bars (held or banked) isn't picked again for this long
const BAR_DRY: Duration = Duration::from_secs(10 * 60);
/// The iron smith that keeps bars for the Steels. The pick sticks while that smith qualifies and isn't dry; otherwise
/// the iron smith holding the most bars (ties: first by name). The first-by-name rule picked Nia Fisher, who held none
/// and smelted on, while Una Wright carried 15 and Zed Sawyer 10; no Steel was ever paid (2026-11-18).
pub fn bar_keeper(s: &Shared) -> Option<String> {
    let smith = |n: &str| s.roster.iter().any(|m| m.name == n && m.job == Job::Smith && !m.retired) && s.fleet.stats.get(n).is_some_and(|x| x.0[5] >= 15);
    let dry = |n: &str| bars_of(s, n) == 0 && s.fleet.bar_dry.get(n).is_some_and(|t| t.elapsed() < BAR_DRY);
    if let Some(k) = &s.fleet.bar_keeper { if smith(k) && !dry(k) { return Some(k.clone()); } }
    s.roster.iter().filter(|m| smith(&m.name) && !dry(&m.name))
        .max_by(|a, b| bars_of(s, &a.name).cmp(&bars_of(s, &b.name)).then_with(|| b.name.cmp(&a.name)))
        .map(|m| m.name.clone())
}
/// The bar desk's step log: one army event per change of a bot's state (registered, keeper picked, fetching, on the
/// way, at the desk, dry, paid), so a desk that never pays shows where it stops
static BAR_STATE: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
pub fn bar_event(s: &mut Shared, who: &str, state: String) {
    let mut m = BAR_STATE.lock().unwrap();
    if m.get(who) != Some(&state) { s.event(format!("bar desk: {who}: {state}")); m.insert(who.to_string(), state); }
}
fn bars_of(s: &Shared, name: &str) -> u32 { s.live.get(name).map(|l| l.inv.iter().filter(|(o, _)| *o == IRON_BAR).map(|(_, n)| *n).sum()).unwrap_or(0) }
/// bars still owed to the Steels in line (what they registered, less what they hold)
fn bar_demand(s: &Shared) -> u32 { s.fleet.bar_need.iter().map(|(n, t)| t.saturating_sub(bars_of(s, n))).sum() }
/// a Steel's shortfall, when the keeper holds it
fn bar_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    let need = s.fleet.bar_need.get(partner)?.saturating_sub(bars_of(s, partner));
    (need > 0 && bars_of(s, &bar_keeper(s)?) >= need).then(|| vec![(IRON_BAR, need)])
}
/// The keeper's plan while Steels are owed bars: bars out of the bank (unnoted: Thurgo takes real ones), then stand at
/// the spot (the desk runs in think). None: nobody is owed bars, or the bank has none (the iron plan smelts more).
fn keeper_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let (keeper, demand) = { let s = sh.lock().unwrap(); (bar_keeper(&s), bar_demand(&s)) };
    if keeper.as_deref() != Some(m.name.as_str()) || demand == 0 { return None; }
    let held = w.inv.count(IRON_BAR);
    let banked = if w.bank_seen { w.bank.count(IRON_BAR) } else { 1 };
    if held >= demand.min(2) || (held > 0 && banked == 0) {
        // empty: at the spot, the desk takes over (think: keeping → at_desk)
        let v = go(rt, w, BAR_SPOT, &[], 2);
        let st = if v.as_ref().is_some_and(|v| v.is_empty()) { "keeper at the desk" } else { "keeper on the way to the desk" };
        bar_event(&mut sh.lock().unwrap(), &m.name, format!("{st} (holding {held}, owed {demand})"));
        return v;
    }
    if banked == 0 {
        // nothing to give: the next keeper is someone with bars (bar_keeper), not us smelting on
        let mut s = sh.lock().unwrap();
        s.fleet.bar_dry.insert(m.name.clone(), Instant::now());
        bar_event(&mut s, &m.name, format!("dry (holding {held}, none banked): another keeper"));
        return None;
    }
    bar_event(&mut sh.lock().unwrap(), &m.name, format!("keeper fetching bars from the bank (holding {held}, owed {demand})"));
    let v = to_qm(rt, w)?;
    if !v.is_empty() { return Some(v); }
    // (the ore a smelter carries in first: a pack full of it has no room for bars)
    Some(vec![Action::BankOps { booth: sites().booth(), ops: vec![BankOp::DepositAll(IRON), BankOp::DepositAll(CERT_IRON), BankOp::Withdraw { obj: IRON_BAR, got: IRON_BAR, noted: false, min: 1 }], timeout: 60 }])
}

// ---------------------------------------------------------------- better pickaxes (Nurmof, the Dwarven Mine)
/// Nurmof's pickaxeshop (dwarven_mine.inv): (obj, stock index, coins to carry: the price at full stock + ~15%,
/// Mining level). Rune (32,000) is left out while the treasury is young.
const PICK_TIERS: [(u16, usize, u32, u8); 3] = [(1269, 2, 600, 6), (1273, 3, 1500, 21), (1271, 4, 3700, 31)];
const NURMOF: (u16, i32, i32) = (594, 2998, 9844);
const TRAPDOOR: (i32, i32) = (3019, 3450);
const DWARF_LADDER: (u16, i32, i32) = (1755, 3019, 9850);
/// tiers Nurmof was out of (a buy timed out): skipped for 15 minutes
static NURMOF_OUT: Mutex<Vec<(u16, Instant)>> = Mutex::new(Vec::new());
fn pick_rank(o: u16) -> usize { PICKAXES.iter().position(|p| *p == o).map(|i| [0, 1, 2, 4, 3, 5][i]).unwrap_or(0) }
fn best_pick(w: &World) -> usize { PICKAXES.iter().filter(|p| w.inv.count(**p) > 0 || w.worn.count(**p) > 0).map(|p| pick_rank(*p)).max().unwrap_or(0) }
/// the best tier our level allows, better than what we hold, and in stock as far as we know
fn want_pickaxe(w: &World) -> Option<(u16, usize, u32)> {
    let lvl = w.level(STAT_MINING);
    let out = NURMOF_OUT.lock().unwrap();
    PICK_TIERS.iter().rev().filter(|(o, _, _, l)| lvl >= *l && !out.iter().any(|(x, t)| x == o && t.elapsed() < Duration::from_secs(900)))
        .find(|(o, _, _, _)| pick_rank(*o) > best_pick(w)).map(|(o, s, p, _)| (*o, *s, *p))
}
fn in_dwarf_mine(w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| l == 0 && (2960..=3080).contains(&x) && (9780..=9900).contains(&z)) }

/// Why the treasury can't top a worker up to `target` coins now (None = it can): no Treasurer online, too few coins, or
/// no slot for them. A trade can't put coins in a full inventory that holds none: Juno Baker (28 iron ore, 0 coins)
/// failed 60 coin_out trades in a row and never left the desk (2026-11-17).
pub fn coins_unpayable(s: &Shared, w: &World, target: u32) -> Option<String> {
    let have = w.inv.count(COINS);
    if have == 0 && w.free_slots() == 0 { return Some("no free slot for coins".into()); }
    let Some(t) = treasurer(s) else { return Some("no Treasurer".into()) };
    if !s.live.get(&t).is_some_and(|l| l.online) { return Some(format!("{t} is offline")); }
    let c = coins_of(s, &t);
    (c < target.saturating_sub(have)).then(|| format!("{t} holds {c}"))
}

/// Workers unpaid at the treasury although it could pay them (a desk that stopped serving: the Treasurer lost or
/// wedged): (name, waiting since, gave up at). Past COIN_WAIT_MAX the wait ends, and want_coins skips the worker for
/// COIN_RETRY, so it gets its coins some other way (retool: the bank, pickpocketing) instead of standing there for good.
static COIN_WAITS: Mutex<Vec<(String, Option<Instant>, Option<Instant>)>> = Mutex::new(Vec::new());
const COIN_WAIT_MAX: Duration = Duration::from_secs(600);
const COIN_RETRY: Duration = Duration::from_secs(600);
/// one more think unpaid at the treasury: true when the wait is over (the worker gives up now)
fn coin_wait_over(name: &str) -> bool {
    let mut v = COIN_WAITS.lock().unwrap();
    let i = match v.iter().position(|e| e.0 == name) { Some(i) => i, None => { v.push((name.to_string(), None, None)); v.len() - 1 } };
    let since = *v[i].1.get_or_insert_with(Instant::now);
    if since.elapsed() < COIN_WAIT_MAX { return false; }
    v[i] = (name.to_string(), None, Some(Instant::now()));
    true
}
/// not waiting unpaid this think (paid, walked off, no need): the clock stops
fn coin_wait_end(name: &str) {
    let mut v = COIN_WAITS.lock().unwrap();
    let Some(e) = v.iter_mut().find(|e| e.0 == name) else { return };
    e.1 = None;
    v.retain(|e| e.1.is_some() || e.2.is_some_and(|t| t.elapsed() < COIN_RETRY));
}
fn coin_refused(name: &str) -> bool { COIN_WAITS.lock().unwrap().iter().any(|e| e.0 == name && e.2.is_some_and(|t| t.elapsed() < COIN_RETRY)) }

/// (shop npc, tool) a retool buy found sold out ("The shop has run out of stock."): Bob stocks 10 bronze axes and gets
/// one back a minute (stockrate 100). Meanwhile retool pickpockets at Lumbridge instead of waiting at the counter.
static TOOL_OUT: Mutex<Vec<(u16, u16, Instant)>> = Mutex::new(Vec::new());
const TOOL_OUT_FOR: Duration = Duration::from_secs(300);
fn tool_out(npc: u16, tool: u16) -> bool { TOOL_OUT.lock().unwrap().iter().any(|(n, t, at)| *n == npc && *t == tool && at.elapsed() < TOOL_OUT_FOR) }
/// true when it wasn't marked yet (log it once)
fn mark_tool_out(npc: u16, tool: u16) -> bool {
    let mut v = TOOL_OUT.lock().unwrap();
    v.retain(|e| e.2.elapsed() < TOOL_OUT_FOR);
    let new = !v.iter().any(|e| e.0 == npc && e.1 == tool);
    if new { v.push((npc, tool, Instant::now())); }
    new
}

/// Short of `target` coins: register it with the treasury and go there (think's coin desk tops us up to `target`).
/// None = we have enough (the need is cleared), or the treasury can't pay it now (coins_unpayable), or we gave up
/// waiting there lately (COIN_RETRY).
pub(crate) fn want_coins(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>, target: u32) -> Option<Vec<Action>> {
    let have = w.inv.count(COINS);
    let mut s = sh.lock().unwrap();
    if have >= target { s.fleet.coin_need.remove(&m.name); return None; }
    if coins_unpayable(&s, w, target).is_some() || coin_refused(&m.name) { s.fleet.coin_need.remove(&m.name); return None; }
    s.fleet.coin_need.insert(m.name.clone(), target);
    drop(s);
    let c = treasury_spot()?;
    go(rt, w, c, &cands("thieve_lumbridge", &["spawn", "tower"]), 3) // at the spot: empty plan, the coin desk runs
}

/// A Digger's pickaxe upgrade: coins from the treasury when short, then down the Dwarven Mine trapdoor (dwarf_plan
/// buys). None = no upgrade now (nothing better for our level, or the treasury can't fund it yet).
fn pickaxe_trip(m: &Member, w: &World, rt: &Routes, rot: &Rot, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let (_, _, price) = want_pickaxe(w)?;
    if w.inv.count(COINS) < price { return want_coins(m, w, rt, sh, price); } // None: the treasury can't fund it yet
    sh.lock().unwrap().fleet.coin_need.remove(&m.name);
    let v = go(rt, w, (TRAPDOOR.0, TRAPDOOR.1 + 1), &cands("trapdoor", &["qm", "spawn"]), 2)?;
    if !v.is_empty() { return Some(v); }
    // World doesn't track loc changes: try "climb down" and "open, climb down" by turns (the open of a trapdoor that's
    // already open is ignored and times out; the next plan only climbs)
    let climb = Action::OpLoc { op: 1, id: 1570, x: TRAPDOOR.0, z: TRAPDOOR.1, until: Cond::LeftFloor(0, false), timeout: 15, resend: 6 };
    if rot.fails % 2 == 0 {
        Some(vec![Action::OpLoc { op: 1, id: 1568, x: TRAPDOOR.0, z: TRAPDOOR.1, until: Cond::Any(vec![Cond::Msg("trapdoor opens"), Cond::LeftFloor(0, false)]), timeout: 5, resend: 6 }, climb])
    } else { Some(vec![climb]) }
}

/// Under the trapdoor: buy the pickaxe from Nurmof when we carry its price, then back up the ladder
fn dwarf_plan(w: &World) -> Vec<Action> {
    if let Some((obj, slot, price)) = want_pickaxe(w) {
        if w.inv.count(COINS) >= price * 85 / 100 {
            if w.dist(NURMOF.1, NURMOF.2) > 3 { return vec![Action::WalkNear(NURMOF.1 + 1, NURMOF.2, 2)]; }
            return vec![Action::Shop { npc: NURMOF.0, sell: vec![], buy: Some((obj, slot)), until: Cond::Has(obj), timeout: 40 }];
        }
    }
    if w.dist(DWARF_LADDER.1, DWARF_LADDER.2) > 2 { return vec![Action::WalkNear(DWARF_LADDER.1, DWARF_LADDER.2 + 1, 1)]; }
    vec![Action::OpLoc { op: 1, id: DWARF_LADDER.0, x: DWARF_LADDER.1, z: DWARF_LADDER.2, until: Cond::LeftFloor(0, true), timeout: 20, resend: 6 }]
}

// ---------------------------------------------------------------- iron smelting and smithing (Job::Smith at 15+)
/// The Quartermaster's iron-ore desk (swarm::desk): hands a smelter iron-ore notes from its stock
pub fn qm_iron_desk() -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: 0, name: "qm_iron", flow: crate::desk::Flow::ToPartner, at: sites().qm(), radius: 6, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::Always }
}
/// what the Quartermaster gives a smelter: up to 300 of its iron-ore notes (none under a load's worth)
fn qm_iron_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    if !s.roster.iter().any(|m| m.name == partner && m.job == Job::Smith) { return None; }
    let qm = s.roster.iter().find(|m| m.job == Job::Quartermaster && !m.retired)?;
    let notes: u32 = s.live.get(&qm.name)?.inv.iter().filter(|(o, _)| *o == CERT_IRON).map(|(_, n)| *n).sum();
    (notes >= 28).then(|| vec![(CERT_IRON, notes.min(300))])
}
/// a smelter at the Quartermaster with nothing to smelt: no ore or notes on us, none in the bank, not off to smith
fn smelter_needs_ore(w: &World) -> bool {
    w.level(STAT_SMITHING) >= 15 && w.inv.count(IRON) == 0 && w.inv.count(CERT_IRON) == 0 && w.inv.count(IRON_BAR) == 0
        && w.bank_seen && w.bank.count(IRON) == 0 && w.bank.count(IRON_BAR) < SMITH_AT
}

/// Iron (user, 2026-11-17: "iron will be the bulk of our training"). At Falador: un-note the Quartermaster's iron-ore
/// notes at the west bank, smelt them at the furnace one use per ore (50% become bars: no ring of forging), bank the
/// bars. With SMITH_AT bars banked (or nothing left to smelt), smith them at the Varrock west anvils: "Make 10" of
/// the most-bars iron item the level allows (25 xp a bar, 5 ticks an item), products banked.
fn iron_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let (ore, bars, notes) = (w.inv.count(IRON), w.inv.count(IRON_BAR), w.inv.count(CERT_IRON));
    let (_, _, _, per) = iron_product(w.level(STAT_SMITHING));
    let bank_bars = if w.bank_seen { w.bank.count(IRON_BAR) } else { 0 };
    let bank_ore = if w.bank_seen { w.bank.count(IRON) } else { 1 };
    let qm_notes = sh.lock().unwrap().fleet.stock[2];
    // Packs carry only the work (user, 2026-11-20: "smith inventories only filled with ore"): a smelter carries iron
    // ore and nothing else (the furnace needs no hammer: smelting.rs2 never checks for one; a hammer, coins and up to
    // three spare pickaxes left Vera Hewer 15 ore a trip), a smith at the anvils its hammer and bars. Everything else
    // (products, coins, pickaxes, gems, event junk) goes in the bank, and the hammer comes back out at Varrock.
    let junk_ops = |keep: &[u16]| -> Vec<BankOp> {
        let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keep.contains(o)).collect();
        v.sort(); v.dedup(); v.into_iter().map(BankOp::DepositAll).collect()
    };
    // smith only once everything is smelted (2026-11-17: at 15-19 a dagger takes 1 bar, so "bars >= per" sent a
    // smelter to Varrock after its first bar with 20+ ore unsmelted), with SMITH_AT bars in all (or nothing left to
    // smelt); at Varrock keep at it until the bars run out
    let at_var = w.dist(VAR_W_BOOTH.1, VAR_W_BOOTH.2) <= 30;
    let all_bars = bank_bars + bars;
    let smithing = ore == 0 && notes == 0 && ((at_var && (bars >= per || bank_bars >= per)) || all_bars >= SMITH_AT
        || (bank_ore == 0 && qm_notes < 28 && all_bars >= per));
    if smithing {
        // a hammer only when none is held or banked (it waits in the bank while we smelt)
        if !w.has(HAMMER) && w.bank_seen && w.bank.count(HAMMER) == 0 {
            if let Some(v) = want_coins(m, w, rt, sh, 30) { return Some(v); }
            let v = go(rt, w, (3210, 3246), &["spawn_to_general_store".to_string(), "tower_to_general_store".to_string()], 3)?;
            if !v.is_empty() { return Some(v); }
            return Some(vec![Action::Shop { npc: crate::ids::NPC_GENERAL_STORE, sell: vec![], buy: Some((HAMMER, 6)), until: Cond::Has(HAMMER), timeout: 60 }]);
        }
        if bars >= per && w.has(HAMMER) {
            let sm = sites().smithy.as_ref()?;
            let [aid, ax, az] = smith_anvil(&sh.lock().unwrap(), sm, &m.name);
            let v = go(rt, w, (ax, az), &[], 3)?;
            if !v.is_empty() { return Some(v); }
            let left = (bars as i64 - (per * 10) as i64 + 1).max(1) as u32;
            return Some(vec![
                Action::UseOnLoc { id: aid as u16, x: ax, z: az, obj: IRON_BAR, until: Cond::CountBelow(IRON_BAR, bars), timeout: 20 },
                Action::Wait { until: Cond::Any(vec![Cond::CountBelow(IRON_BAR, left), Cond::CountBelow(IRON_BAR, per), Cond::Msg("Congratulations")]), timeout: 60 },
            ]);
        }
        // bank the products, take out bars (all of them that fit, or the rest)
        let (bid, bx, bz) = VAR_W_BOOTH;
        // the booths (a column at x 3186) are served from the west: (bx, bz + 1) is counter, which web walking can't
        // reach ("no path … to 0,3186,3437~3", Una Wright 2026-11-17)
        let v = go(rt, w, (bx - 1, bz), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let mut ops = junk_ops(&[HAMMER, IRON_BAR]);
        ops.push(BankOp::WithdrawOne(HAMMER));
        ops.push(BankOp::Withdraw { obj: IRON_BAR, got: IRON_BAR, noted: false, min: per });
        return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }]);
    }
    // smelt: ore in hand → the furnace, one use per ore (the ore goes either way; half become bars)
    let [fid, fx, fz] = FAL_FURNACE;
    if ore > 0 {
        let v = go(rt, w, (fx, fz), &cands("furnace", &["falbank"]), 3)?;
        if !v.is_empty() { return Some(v); }
        return Some(vec![Action::UseOnLoc { id: fid as u16, x: fx, z: fz, obj: IRON, until: Cond::CountBelow(IRON, ore), timeout: 20 }]);
    }
    // bank: everything but ore in (bars, notes, which un-note on deposit, the hammer, coins, pickaxes), ore out
    if bars > 0 || notes > 0 || !w.bank_seen || bank_ore > 0 || w.inv.slots.iter().flatten().any(|(o, _)| *o != IRON) {
        let v = to_qm(rt, w)?;
        if !v.is_empty() { return Some(v); }
        let mut ops = junk_ops(&[IRON]);
        ops.push(BankOp::Withdraw { obj: IRON, got: IRON, noted: false, min: 1 });
        return Some(vec![Action::BankOps { booth: sites().booth(), ops, timeout: 60 }]);
    }
    // nothing anywhere: the Quartermaster's iron desk (think: smelter_needs_ore → desk::partner_tick)
    to_qm(rt, w)
}

// ---------------------------------------------------------------- the fish desk (cooks at the Rimmington range/fire)
/// the site whose cooking locs the cooks use: the first fishing site that has any
fn cook_site() -> Option<&'static Site> { sites().sites.iter().find(|x| x.kind == "fish" && !x.cook.is_empty()) }
/// a cook's range/fire: cooks in name order, dealt round the site's cooking locs
fn cook_station(s: &Shared, name: &str) -> Option<[i32; 3]> {
    let site = cook_site()?;
    let mut cooks: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired).map(|m| m.name.as_str()).collect();
    cooks.sort();
    let i = cooks.iter().position(|n| *n == name)?;
    Some(site.cook[i % site.cook.len()])
}
/// inside the fish desk's room (the cook site's cook_room; without one, within 6 of the range)
fn in_room(p: Option<(i32, i32, u8)>) -> bool {
    let Some(site) = cook_site() else { return false };
    p.is_some_and(|(x, z, l)| l == 0 && match site.cook_room {
        Some([x0, z0, x1, z1]) => x >= x0 && x <= x1 && z >= z0 && z <= z1,
        None => site.cook.iter().any(|c| (x - c[1]).abs().max((z - c[2]).abs()) <= 6),
    })
}
/// where the line waits and idle cooks stand
fn wait_tile() -> Option<(i32, i32)> { let site = cook_site()?; site.cook_wait.map(|w| (w[0], w[1])).or_else(|| site.cook.first().map(|c| (c[1], c[2]))) }
/// cooks online and in the room
fn ready_cooks(s: &Shared) -> Vec<(String, u16)> {
    s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired)
        .filter_map(|m| { let l = s.live.get(&m.name)?; if l.online && in_room(l.pos) { Some((m.name.clone(), l.pid?)) } else { None } }).collect()
}
/// the line has room: shorter than COOK_LINE per cook at the desk
fn line_open(s: &Shared) -> bool { let n = ready_cooks(s).len(); n > 0 && s.fleet.fish_line.len() < n * COOK_LINE }
/// where a full fisher should take its catch: the room's waiting tile, if the line has room
fn cook_for(s: &Shared) -> Option<(i32, i32)> { if line_open(s) { wait_tile() } else { None } }
/// the cook serving this fisher right now
fn serving(s: &Shared, name: &str) -> Option<String> { s.fleet.cook_desks.iter().find(|(_, d)| d.current.as_deref() == Some(name)).map(|(c, _)| c.clone()) }
fn raw_count(inv: &[(u16, u32)]) -> u32 { inv.iter().filter(|(o, _)| RAW_FISH.contains(o)).map(|(_, n)| *n).sum() }

/// A fisher at the desk: join the one line, wait for a cook to call it, then give all raw fish.
fn fish_give_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ft: &mut FTrade) {
    let cook_pid = {
        let mut s = sh.lock().unwrap();
        match serving(&s, name) {
            Some(c) => s.live.get(&c).and_then(|l| l.pid),
            None => {
                if in_trade(w) { return; }
                if !s.fleet.fish_line.iter().any(|n| n == name) { s.fleet.fish_line.push_back(name.into()); }
                // wait in line like the RC runners: k-th in line on tile k of the room's line
                let k = s.fleet.fish_line.iter().position(|n| n == name).unwrap_or(0);
                drop(s);
                if let Some(site) = cook_site() { crate::line::stand(&site.name, k, w, out, &mut ft.moved); }
                return;
            }
        }
    };
    let Some(pid) = cook_pid else { return };
    if in_trade(w) { ft.seen = Some(Instant::now()); }
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            let mut all_in = true;
            for o in RAW_FISH {
                if w.inv.count(o) > 0 { all_in = false; if ft.due(900) { if let Some(slot) = w.inv.first_slot(o) { out.trade_offer_all(o, slot); ft.last = Some(Instant::now()); } } }
            }
            if all_in && w.trade_mine.used() > 0 && (!ft.acc_main || ft.due(3000)) { out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now()); }
        }
        Some(IF_TRADECONFIRM) => { if !ft.acc_conf || ft.due(3000) { out.if_button(COM_TRADECONFIRM_ACCEPT); ft.acc_conf = true; ft.last = Some(Instant::now()); } }
        _ => {
            ft.acc_main = false; ft.acc_conf = false;
            let gap = ft.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
            if w.chat.is_none() && !gap && ft.requested.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) { out.op_player_trade(pid); ft.requested = Some(Instant::now()); }
        }
    }
}

/// A cook's finished trade: book the raw fish that arrived (called every think, at the desk or not)
fn cook_book(name: &str, w: &World, sh: &Arc<Mutex<Shared>>) {
    let mut s = sh.lock().unwrap();
    let Some(t) = s.fleet.cook_desks.get(name).and_then(|d| d.done_at) else { return };
    let got = raw_count(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>());
    if in_trade(w) || (got == 0 && t.elapsed() < Duration::from_secs(2)) { return; }
    let d = s.fleet.cook_desks.entry(name.into()).or_default();
    d.done_at = None; let p = d.current.take().unwrap_or_default();
    s.fleet.fish_in += got as u64;
    s.event(format!("fish desk: {name} ← {got} raw fish from {p}"));
}

/// A cook at its station with nothing to cook: take the next fisher in its line, answer its request, accept the fish.
fn cook_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ft: &mut FTrade) {
    let mut s = sh.lock().unwrap();
    // room for a load (a cooked fish or two still on its way to the floor: the next fisher that fits, or the next think)
    let free = |_: &[(u16, u32)]| w.free_slots() as u32;
    // a finished trade is booked by cook_book (every think: the cook leaves the desk to cook as soon as the fish land)
    if s.fleet.cook_desks.get(name).is_some_and(|d| d.done_at.is_some()) { return; }
    if s.fleet.cook_desks.get(name).is_none_or(|d| d.current.is_none()) {
        // the head of the one line that fits (in the room, holding raw fish, a load we have room for)
        let line: Vec<String> = s.fleet.fish_line.iter().cloned().collect();
        let mut next = None; let mut keep = VecDeque::new();
        for c in line {
            let Some(l) = s.live.get(&c) else { continue };
            if !l.online { continue; }
            let n = raw_count(&l.inv);
            if n == 0 { continue; } // dropped its catch
            if next.is_none() && n <= free(&l.inv) { next = Some(c); } else { keep.push_back(c); }
        }
        s.fleet.fish_line = keep;
        let d = s.fleet.cook_desks.entry(name.into()).or_default();
        if let Some(c) = next { d.current = Some(c); d.picked = Some(Instant::now()); *ft = FTrade::default(); }
    }
    let Some(partner) = s.fleet.cook_desks.get(name).and_then(|d| d.current.clone()) else { return };
    let d = s.fleet.cook_desks.entry(name.into()).or_default();
    if in_trade(w) { d.picked = Some(Instant::now()); }
    if d.picked.is_some_and(|t| t.elapsed() > Duration::from_secs(15)) {
        d.current = None;
        s.event(format!("fish desk: {partner} never traded with {name} (15 s); out of the line"));
        drop(s); if in_trade(w) { out.close_modal(); } return;
    }
    let req = d.req.clone();
    let pid = s.live.get(&partner).and_then(|l| l.pid);
    drop(s);
    if in_trade(w) { ft.seen = Some(Instant::now()); }
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            // we take, we don't give: the food went on the floor as we cooked (user, 2026-11-17)
            let all_in = w.trade_mine.used() == 0;
            if all_in && RAW_FISH.iter().any(|o| w.trade_other.count(*o) > 0) && (!ft.acc_main || ft.due(3000)) {
                out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now());
            }
        }
        Some(IF_TRADECONFIRM) => { if !ft.acc_conf || ft.due(3000) { out.if_button(COM_TRADECONFIRM_ACCEPT); ft.acc_conf = true; ft.last = Some(Instant::now()); } }
        _ => {
            ft.acc_main = false; ft.acc_conf = false;
            let gap = ft.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
            if let (Some((who, at)), Some(pid)) = (req, pid) {
                if who.eq_ignore_ascii_case(&partner) && at.elapsed() < Duration::from_secs(4) && ft.answered != Some(at) && w.chat.is_none() && !gap {
                    out.op_player_trade(pid); ft.answered = Some(at); ft.last = Some(Instant::now());
                }
            }
        }
    }
}

// ---------------------------------------------------------------- one think of a fleet bot's session (called by rcarmy)
pub struct Sess { ft: FTrade, rot: Rot, fails_row: u32, backoff: Instant, trade_since: Option<Instant>, trade_seen: Option<Instant>,
    ui_seen: (Option<u16>, Option<u16>, Instant), last_dismiss: Instant, last_wield: Instant,
    /// a fisher at the fish desk since (COOK_WAIT)
    desk_since: Option<Instant>,
    /// food drops sent while walking: (slot, when), so a slot isn't sent again before the inventory update lands
    food_drops: Vec<(usize, Instant)>,
    /// last furnace/anvil menu click (smith_ui)
    smith_click: Option<Instant>,
    /// the shared trade engine's per-session control (swarm::desk)
    dctl: crate::desk::DeskCtl }
impl Default for Sess {
    fn default() -> Self { let n = Instant::now(); Sess { ft: FTrade::default(), rot: Rot::default(), fails_row: 0, backoff: n, trade_since: None, trade_seen: None,
        ui_seen: (None, None, n), last_dismiss: n, last_wield: n, desk_since: None, food_drops: vec![], smith_click: None, dctl: Default::default() } }
}

/// Everything a fleet bot does in one think. rcarmy's session has already handled hot reload, pause and shutdown.
/// Some(reason) ends the session (it relogs).
pub fn think(name: &str, w: &mut World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ss: &mut Sess, ev: &mut EventCtl) -> Option<String> {
    let m = sh.lock().unwrap().roster.iter().find(|m| m.name == name).cloned()?;
    let msgs: Vec<String> = w.messages.drain(..).collect();
    for msg in &msgs {
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Treasurer { crate::desk::heard_request(sh, &[&coin_in_desk(), &coin_out_desk()], who, w.frames); } }
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Smith { crate::desk::heard_request(sh, &[&bar_out_desk()], who, w.frames); } }
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Cutler { crate::desk::heard_request(sh, &[&knife_desk()], who, w.frames); } }
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Carrier { crate::courier::heard_request(sh, w, who); } }
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Quartermaster {
            sh.lock().unwrap().fleet.desk.req = Some((who.to_string(), Instant::now()));
            crate::desk::heard_request(sh, &[&qm_iron_desk()], who, w.frames);
        } }
        if m.job == Job::Cook {
            if let Some(who) = msg.strip_suffix(":tradereq:") { sh.lock().unwrap().fleet.cook_desks.entry(name.into()).or_default().req = Some((who.to_string(), Instant::now())); }
            if msg.contains("Accepted trade") { let mut s = sh.lock().unwrap(); let d = s.fleet.cook_desks.entry(name.into()).or_default(); if d.current.is_some() { d.done_at = Some(Instant::now()); } }
        }
        if m.job == Job::Quartermaster && msg.contains("Accepted trade") { let mut s = sh.lock().unwrap(); if s.fleet.desk.current.is_some() { s.fleet.desk.done_at = Some(Instant::now()); } }
        if matches!(m.job, Job::Quester | Job::Gatherer) && w.dist(sites().qm_spot[0], sites().qm_spot[1]) <= 6 && (msg.contains("busy") || msg.contains("declin") || msg.contains("trade") || msg.contains("reach")) {
            sh.lock().unwrap().event(format!("{name} (at the desk): \"{msg}\" (main {:?} chat {:?} pos {:?})", w.main_if, w.chat, w.pos()));
        }
        // the server says "Oh dear you are dead!" (no comma)
        if msg.contains("you are dead") {
            let killer = w.npcs.list.iter().filter(|n| w.dist(n.x, n.z) <= 3).min_by_key(|n| (!crate::events::is_event_npc(n.ntype), w.dist(n.x, n.z))).map(|n| n.ntype);
            let key = format!("{} / {}", m.site.clone().unwrap_or_else(|| format!("{:?}", m.job)), killer.map(|k| k.to_string()).unwrap_or_else(|| "?".into()));
            let mut s = sh.lock().unwrap();
            // a thief's death is its heal (Job::Thief): counted apart, no event, never route danger
            if m.job == Job::Thief { *s.fleet.deaths.entry("thieving (death-heal)".into()).or_default() += 1; continue; }
            *s.fleet.deaths.entry(key).or_default() += 1;
            // deaths at our own work site are random events (sites are kept clear of hostile spawns): they say nothing
            // about the roads, and blocking routes out of the site stranded its workers (2026-11-17)
            let at_work = m.site.as_deref().and_then(|n| sites().site(n)).is_some_and(|st| w.dist(st.center[0], st.center[1]) <= 15);
            // only deaths on the road block roads: walking a route ("walk <route>"), not working, fleeing a random event
            // ("walk near") or anything else. 2026-11-17: random-event deaths around the Rimmington fishing spot (outside
            // the 15-tile work radius) blocked every route out of it, and the fishers couldn't reach the fish desk.
            let travelling = { let l = exec.label(); l.starts_with("walk ") && !l.starts_with("walk near") };
            if let (Some(p), false, true) = (w.pos(), at_work, travelling) { crate::nav::death_at(p.0, p.1); }
            s.event(format!("{name}: DIED near {:?} ({:?} at {:?}; nearest npc {killer:?})", w.pos(), m.job, m.site));
        }
        if msg.contains("can't reach") {
            // a resource behind a fence: skip it fleet-wide (rocks/trees of the work sites only)
            if let Some(Action::OpLoc { id, x, z, .. }) = exec.current.clone() {
                { let mut s = sh.lock().unwrap(); s.fleet.claims.refuse(name, (id, x, z)); if s.fleet.mark_unreachable((id, x, z), name) { s.event(format!("{name}: loc {id} at {x},{z} unreachable for {UNREACH_BOTS} bots; skipped fleet-wide for {} min", UNREACH_FOR.as_secs() / 60)); } }
                // and drop the click now (the server ended the interaction): the next plan takes another loc instead
                // of resending this one until the timeout. Our own home rock: given up on now, for this bot
                if resource_loc(id, x, z) { exec.set(vec![]); }
                if ss.rot.home == Some((id, x, z)) { ss.rot.home_dead = Some(((id, x, z), Instant::now())); ss.rot.home_fails = 0; }
            }
        } else if msg.contains("You need") { sh.lock().unwrap().event(format!("{name}: \"{msg}\"")); }
        // a retool buy at a sold-out shop (shop.rs2): stop asking now, not at the 60 s timeout; retool pickpockets
        // meanwhile (TOOL_OUT). Nurmof's pickaxe tiers have their own skip (NURMOF_OUT).
        if msg.contains("run out of stock") && matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher) {
            if let Some(Action::Shop { npc, buy: Some((tool, _)), .. }) = exec.current.clone() {
                if npc != NURMOF.0 {
                    if mark_tool_out(npc, tool) { sh.lock().unwrap().event(format!("{name}: shop npc {npc} is out of {tool}; retool pickpockets for {} min, then tries again", TOOL_OUT_FOR.as_secs() / 60)); }
                    out.close_modal(); w.main_if = None; exec.set(vec![]);
                }
            }
        }
    }
    // Doric done, by the server's word: its reward is exactly 1,300 Mining xp, and questers mine nothing else
    if m.job == Job::Quester && w.stats.contains_key(&STAT_MINING) && w.xp(STAT_MINING) >= 1300 {
        let mut s = sh.lock().unwrap();
        if !m.doric { if let Some(mm) = member_mut(&mut s, name) { mm.doric = true; } s.fleet.doric_done += 1; }
        assign_job(&mut s, name);
        exec.set(vec![]);
    }
    // a site worker whose site is gone (fleet-sites.json regenerated, e.g. a site moved away from aggressive monsters): deal a new one
    if matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief) && m.site.as_deref().and_then(|n| sites().site(n)).is_none() {
        let mut s = sh.lock().unwrap();
        // the Cutler is saved as a siteless Woodcutter (army.rs save_roster): back to Cutler with its knives, not off to a
        // site (a reload sent Cy Smith fishing with 7 knives and drafted a new Cutler from nothing, 2026-11-20)
        if m.job == Job::Woodcutter && (m.site.as_deref() == Some("cutler") || (m.site.is_none() && w.inv.count(KNIFE) >= 2)) && s.fleet.mode != FleetMode::NoWood
            && cutler(&s).is_none() && s.fleet.cutlers > 0 {
            if let Some(mm) = member_mut(&mut s, name) { mm.job = Job::Cutler; mm.site = None; }
            s.event(format!("{name}: back to Cutler ({} knives)", w.inv.count(KNIFE))); s.save_roster();
            drop(s); exec.set(vec![]); return None;
        }
        // the tree sites became tree tiers (gen-fleet-sites.py tree_tier, 2026-11-20): keep each woodcutter's tier, so the
        // shaft crew stays the shaft crew
        let tier = m.site.as_deref().and_then(|o| if o.starts_with("wc_") { Some("trees_normal") } else if o.starts_with("oak_") { Some("trees_oak") } else if o.starts_with("willow_") { Some("trees_willow") } else { None });
        if let Some(t) = tier.filter(|t| m.job == Job::Woodcutter && sites().site(t).is_some()) {
            if let Some(mm) = member_mut(&mut s, name) { mm.site = Some(t.to_string()); }
            s.event(format!("{name}: site {:?} → {t}", m.site)); s.save_roster();
            drop(s); exec.set(vec![]); return None;
        }
        s.event(format!("{name}: site {:?} no longer exists; reassigning", m.site));
        if let Some(mm) = member_mut(&mut s, name) { mm.site = None; }
        assign_job(&mut s, name);
        exec.set(vec![]);
    }
    let m = sh.lock().unwrap().roster.iter().find(|m| m.name == name).cloned()?;
    // a courier eats every frame and escapes when it can't (courier.rs: the user's food/escape rules)
    // (questing as a guest, the quest role's survival tick eats instead: rcarmy runs it for every active quester)
    if m.job == Job::Carrier && !crate::quest::role::active(name) { crate::courier::tick(name, w, out, exec, sh); }
    // watchdogs: a trade window open 20 s is dead; any other interface stuck 30 s is closed
    if in_trade(w) { ss.trade_seen = Some(Instant::now()); let t = *ss.trade_since.get_or_insert_with(Instant::now);
      // a fish-desk window nobody owns (a hot reload reset the desk's partner mid-trade, 2026-11-19: 10 bots sat 20 s): close it at 5 s
      let orphan = match m.job {
        Job::Fisher => { let s = sh.lock().unwrap(); serving(&s, name).is_none() }
        Job::Cook => { let s = sh.lock().unwrap(); s.fleet.cook_desks.get(name).is_none_or(|d| d.current.is_none()) }
        _ => false };
      let lim = if orphan { 5 } else { 20 };
      if t.elapsed() > Duration::from_secs(lim) {
        sh.lock().unwrap().event(format!("{name}: watchdog: trade window open {lim} s; closing")); out.close_modal(); w.main_if = None; ss.trade_since = None;
    } } else { ss.trade_since = None; }
    if (w.main_if, w.chat) != (ss.ui_seen.0, ss.ui_seen.1) { ss.ui_seen = (w.main_if, w.chat, Instant::now()); }
    else if (w.main_if.is_some() || w.chat.is_some()) && !in_trade(w) && !exec.in_dialog() && !exec.label().starts_with("bank") && !exec.label().starts_with("fletch") && ss.ui_seen.2.elapsed() > Duration::from_secs(30) {
        sh.lock().unwrap().event(format!("{name}: watchdog: interface {:?}/{:?} stuck 30 s; closing", w.main_if, w.chat));
        out.resume(); out.close_modal(); w.main_if = None; w.chat = None; ss.ui_seen = (None, None, Instant::now());
    }
    if in_trade(w) && exec.busy() { exec.set(vec![]); }
    // wield the tool (frees a slot; woodcutting/mining work with it worn)
    if !in_trade(w) && w.chat.is_none() && ss.last_wield.elapsed() > Duration::from_secs(3) && w.region() == Region::Surface {
        let tool = match m.job { Job::Gatherer | Job::Digger | Job::Smith => Some(BRONZE_PICKAXE), Job::Woodcutter => Some(AXE), _ => None };
        if let Some(t) = tool { if let Some(slot) = w.inv.first_slot(t) { out.wield_slot(t, slot); ss.last_wield = Instant::now(); } }
    }
    // random events pre-empt the plan; ownership comes from the army's fleet-wide registry
    let on_stage = ev.mime_tick(w, out) || (!in_trade(w) && ev.cube_tick(w, out));
    // mime stage: EventCtl drives it; drop the stale "talk to the Old Man" op (it tripped the exec wedge watchdog)
    if w.region() == Region::MimeStage && exec.busy() { exec.set(vec![]); }
    if !on_stage {
        let trading = in_trade(w);
        let (owners, plant_turn) = crate::army::events_observe(name, w, sh, ev);
        if let Some(p) = ev.interrupt(name, w, trading, exec.busy(), &owners, &plant_turn) { if trading { out.close_modal(); w.main_if = None; } exec.set(p); }
        else if !exec.in_dialog() && ev.housekeeping(w, out, false, trading, &[]) == 2 && !exec.label().starts_with("wait") {
            exec.set(vec![Action::Wait { until: Cond::All(vec![Cond::Lacks(crate::events::OBJ_GENIE_LAMP), Cond::Lacks(crate::events::OBJ_PICKAXE_HANDLE)]), timeout: 6 }]);
        }
    }
    for l in ev.log.drain(..) { sh.lock().unwrap().event(format!("{name}: {l}")); }
    if m.job == Job::Cook { cook_book(name, w, sh); }
    let mut at_desk = wants_desk(&m, w);
    // the fish desk: a cook idle at its station; a full fisher standing at a station with a cook there
    let fish_desk = match m.job {
        Job::Cook => w.inv.slots.iter().flatten().all(|(o, _)| COOKED_FISH.contains(o)) && in_room(w.pos()),
        // already in a line, or a cook here with a short one (else plan() drops the catch: no line of 8, 2026-11-17)
        Job::Fisher => in_trade(w) || (w.free_slots() == 0 && RAW_FISH.iter().any(|o| w.has(*o)) && {
            let s = sh.lock().unwrap();
            s.fleet.fish_line.iter().any(|n| n == name) || serving(&s, name).is_some()
                || ((in_room(w.pos()) || wait_tile().is_some_and(|(x, z)| w.dist(x, z) <= 4)) && line_open(&s)) }),
        _ => false,
    };
    if m.job == Job::Fisher {
        if fish_desk && !in_trade(w) {
            if ss.desk_since.get_or_insert_with(Instant::now).elapsed() > COOK_WAIT {
                // waited too long: out of every line, drop the catch, back to fishing
                let mut s = sh.lock().unwrap();
                s.fleet.fish_line.retain(|n| n != name);
                for d in s.fleet.cook_desks.values_mut() { if d.current.as_deref() == Some(name) { d.current = None; } }
                s.fleet.fish_dropped += raw_count(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>()) as u64;
                s.event(format!("{name}: fish desk wait over {} s; dropping the catch", COOK_WAIT.as_secs()));
                drop(s); exec.set(vec![Action::Drop { keep: KEEP.to_vec() }]); ss.desk_since = None;
            }
        } else if !fish_desk { ss.desk_since = None; }
    }
    at_desk |= fish_desk && !exec.busy();
    // the coin desks (swarm::desk): the Treasurer at its spot; a thief with a batch; a worker collecting what it registered
    let (cin, cout) = (coin_in_desk(), coin_out_desk());
    let at_treasury = w.dist(cin.at.0, cin.at.1) <= cin.radius && w.region() == Region::Surface;
    // a fleet worker questing as a guest (a courier's Plague City) out of coins (quest::role::coin_ask): put its need on
    // the Treasurer's book, and the coin_out desk below pays it like any worker. The Steels' version of this lives in
    // rcarmy's session loop, which fleet bots never reach: Tia Turner and Mira Tanner stood at the treasury with 0
    // coins and no entry on the book for hours (2026-11-20)
    if crate::quest::role::active(name) {
        if let Some(target) = crate::quest::role::coin_ask(name) {
            let have = w.inv.count(COINS);
            let mut s = sh.lock().unwrap();
            if in_trade(w) { /* the trade decides */ }
            else if have >= target {
                crate::quest::role::coins_done(name);
                s.fleet.coin_need.remove(name);
                s.event(format!("{name}: QUEST coins from the treasury: holding {have}"));
            } else if let Some(why) = coins_unpayable(&s, w, target) {
                crate::quest::role::coins_refused(name, &why);
                s.fleet.coin_need.remove(name);
                s.event(format!("{name}: QUEST no coins from the treasury ({why})"));
            } else { s.fleet.coin_need.insert(name.to_string(), target); }
        }
    }
    // (locks taken before the match: none may be held while a desk function locks again)
    let thief_in_line = crate::desk::in_line(sh, &cin, name);
    let coin_target = sh.lock().unwrap().fleet.coin_need.get(name).copied();
    let buyer_in_line = crate::desk::in_line(sh, &cout, name);
    // a trade window now or within 2.5 s: between the trade and confirm screens main_if is None for a frame, and a
    // giver's offered coins are out of its inventory then. Without this a thief read "0 coins, no window", left the
    // line mid-trade, and the confirm screen sat unowned until a watchdog closed it (every coin_in trade, 2026-11-17)
    let window_recent = in_trade(w) || ss.trade_seen.is_some_and(|t| t.elapsed() < Duration::from_millis(2500));
    // unpaid at the treasury, plan() never runs (at_desk), so nothing else re-checks the need: drop one the treasury
    // can't pay now (want_coins registers it again once it can), or after COIN_WAIT_MAX unpaid (then want_coins skips us
    // for COIN_RETRY). Either way plan() runs again, and retool gets the coins elsewhere (the bank, pickpocketing).
    let coin_target = match coin_target {
        Some(t) if at_treasury && m.job != Job::Treasurer && w.inv.count(COINS) < t => {
            if window_recent { Some(t) } else {
                let mut s = sh.lock().unwrap();
                let why = coins_unpayable(&s, w, t).or_else(|| coin_wait_over(name).then(|| format!("unpaid for {} min", COIN_WAIT_MAX.as_secs() / 60)));
                match why {
                    None => Some(t),
                    Some(why) => { s.fleet.coin_need.remove(name); s.event(format!("{name}: no coins from the treasury ({why}); its need of {t} is dropped, retool gets them another way")); None }
                }
            }
        }
        _ => { coin_wait_end(name); coin_target }
    };
    let coin_role: Option<(&crate::desk::DeskSpec, crate::desk::Load)> = match m.job {
        // (in a trade with the Treasurer we see it through, wherever we stand)
        Job::Thief if (at_treasury && w.inv.count(COINS) >= THEFT_BATCH) || (window_recent && thief_in_line) => Some((&cin, vec![(COINS, 0)])),
        _ if m.job != Job::Treasurer && window_recent && buyer_in_line => Some((&cout, vec![(COINS, 0)])),
        // (the load as the partner sees it: any coins from the Treasurer; the Treasurer sizes it from our shortfall)
        _ if at_treasury && m.job != Job::Treasurer && (in_trade(w) || coin_target.is_some_and(|t| w.inv.count(COINS) < t)) => Some((&cout, vec![(COINS, 0)])),
        _ => None,
    };
    if m.job == Job::Treasurer && at_treasury && !exec.busy() { at_desk = true; }
    else if coin_role.is_some() && !exec.busy() { at_desk = true; }
    else if !window_recent { for d in [&cin, &cout] { if crate::desk::in_line(sh, d, name) {
        crate::desk::leave(sh, d, name);
    } } }
    // a smelter with nothing to smelt, at the Quartermaster while it has notes to give: the iron desk (swarm::desk)
    if m.job == Job::Smith {
        let spec = qm_iron_desk();
        let wants = smelter_needs_ore(w) && w.dist(spec.at.0, spec.at.1) <= spec.radius && (in_trade(w) || sh.lock().unwrap().fleet.stock[2] >= 28);
        if wants && !exec.busy() { at_desk = true; }
        else if !wants && !in_trade(w) && crate::desk::in_line(sh, &spec, name) { crate::desk::leave(sh, &spec, name); }
    }
    // the bar keeper at its spot with bars while Steels are owed some (or mid-trade): the bar desk, not the plan
    let keeping = m.job == Job::Smith && {
        let s = sh.lock().unwrap();
        bar_keeper(&s).as_deref() == Some(name) && (in_trade(w) || (bar_demand(&s) > 0 && w.inv.count(IRON_BAR) > 0))
    } && w.dist(BAR_SPOT.0, BAR_SPOT.1) <= 3 && w.region() == Region::Surface;
    if keeping && !exec.busy() { at_desk = true; }
    // the knife desk (fletching): the Cutler on the spawn while someone is in line; a woodcutter that came for a knife
    let kdesk = knife_desk();
    let cutling = m.job == Job::Cutler && at_knife_spot(w) && (window_recent || crate::desk::has_work(sh, &kdesk));
    if cutling && !exec.busy() { at_desk = true; }
    let knife_partner = m.job == Job::Woodcutter && at_knife_spot(w) && (window_recent || (!w.has(KNIFE) && sh.lock().unwrap().fleet.knife_claims.contains_key(name)));
    if knife_partner && !exec.busy() { at_desk = true; }
    else if !window_recent && m.job == Job::Woodcutter && crate::desk::in_line(sh, &kdesk, name) { crate::desk::leave(sh, &kdesk, name); }
    // couriers (courier.rs shipments): the iron pickup at the Ardougne south bank, or the law desk beside a Steel
    let courier_desk = if m.job == Job::Carrier { crate::courier::desk_now(name, w, sh, window_recent) } else { None };
    if courier_desk.is_some() && !exec.busy() { at_desk = true; }
    // a hub Digger holding its noted iron at the pickup while a courier collects there
    let pickup = crate::courier::pickup_desk();
    let collector = if m.job == Job::Digger && (w.has(CERT_IRON) || window_recent) && w.region() == Region::Surface && w.dist(pickup.at.0, pickup.at.1) <= 4 {
        let s = sh.lock().unwrap(); crate::courier::collecting(&s)
    } else { None };
    if collector.is_some() && !exec.busy() { at_desk = true; }
    else if !window_recent && m.job == Job::Digger && crate::desk::in_line(sh, &pickup, name) { crate::desk::leave(sh, &pickup, name); }
    let trade_recent = ss.trade_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    if !on_stage && !exec.busy() && Instant::now() >= ss.backoff && !trade_recent && !at_desk {
        let routes = exec.routes.clone();
        let p = plan(&m, w, &routes, &mut ss.rot, sh);
        if !p.is_empty() { exec.set(p); }
    }
    if m.job == Job::Smith && !on_stage && !in_trade(w) { smith_ui(w, out, &mut ss.smith_click); }
    match if on_stage { Status::Running } else { exec.tick(w, out) } {
        Status::Failed(why) => {
            ss.rot.fails += 1;
            if let Some(r) = crate::nav::failed_route(&why) { crate::nav::route_failed(r); }
            // "take 995 at x,z: timed out" (exec clears the action before reporting)
            if let Some((x, z)) = why.strip_prefix("take ").and_then(|r| r.split_once(" at ")).and_then(|(_, r)| r.split_once(':')).and_then(|(xy, _)| xy.split_once(','))
                .and_then(|(x, z)| Some((x.trim().parse::<i32>().ok()?, z.trim().parse::<i32>().ok()?))) {
                let mut b = BAD_TAKES.lock().unwrap(); b.retain(|e| e.2.elapsed() < Duration::from_secs(600)); b.push((x, z, Instant::now()));
            }
            // "op3 npc #N: gone or timed out": a thief's mark out of reach (indoors behind a door)
            if m.job == Job::Thief {
                if let Some(nid) = why.strip_prefix("op3 npc #").and_then(|r| r.split_once(':')).and_then(|(n, _)| n.parse::<u16>().ok()) {
                    let mut b = BAD_NPCS.lock().unwrap(); b.retain(|e| e.1.elapsed() < BAD_NPC_FOR); b.push((nid, Instant::now()));
                }
            }
            if why.contains(&format!("shop at npc {}", NURMOF.0)) {
                if let Some((o, _, _)) = want_pickaxe(w) { NURMOF_OUT.lock().unwrap().push((o, Instant::now())); sh.lock().unwrap().event(format!("{name}: Nurmof has no {o} in stock; trying a lower tier for 15 min")); }
            }
            // a Digger's home rock timing out again and again is unusable for now: plan works other rocks for HOME_SKIP
            if let Some(h) = ss.rot.home.filter(|h| failed_loc(&why) == Some(*h)) {
                ss.rot.home_fails += 1;
                if ss.rot.home_fails >= HOME_FAILS {
                    ss.rot.home_fails = 0; ss.rot.home_dead = Some((h, Instant::now()));
                    sh.lock().unwrap().event(format!("{name}: home rock {h:?} timed out {HOME_FAILS}× in a row; working other rocks for {} min", HOME_SKIP.as_secs() / 60));
                }
            }
            ss.backoff = Instant::now() + Duration::from_secs(1);
            let quiet = why.contains("loc") && why.contains("timed out"); // depleted rock / felled tree: expected
            // a crowded site times out on felled trees all the time; relogging fixes nothing (6,452 relogs by
            // 2026-11-16, each a login-server bcrypt). Those count 1 in 5 toward the relog (≈15 min of nothing).
            if !quiet || ss.rot.fails % 5 == 0 { ss.fails_row += 1; }
            { let mut s = sh.lock().unwrap(); let l = s.live.entry(name.into()).or_default(); l.fails += 1; l.last_error = why.clone(); if !quiet { s.event(format!("{name}: FAIL {why}")); } }
            if ss.fails_row >= 12 { out.logout(); return Some(format!("too many failures (last: {why}); relogging")); }
        }
        Status::Done => { ss.fails_row = 0; ss.rot.fails = 0; ss.rot.home_fails = 0; }
        _ => {}
    }
    // a cook drops its food as it cooks (user, 2026-11-17): one drop per think, in the same flush as exec's next use
    // click. The engine runs a drop as it reads the packet (OpHeldHandler) and the cook later in the tick (player
    // processing), so both land on one tick for free; mid-cook the server ignores both (player.delayed) and the drop
    // is resent after 1.2 s. Cheaper than handing the food back in the trade (offer clicks, room checks) or a Drop step.
    if m.job == Job::Cook && !in_trade(w) {
        ss.food_drops.retain(|(_, t)| t.elapsed() < Duration::from_millis(1200));
        let slot = w.inv.slots.iter().enumerate().find_map(|(i, x)| match x { Some((o, _)) if COOKED_FISH.contains(o) && !ss.food_drops.iter().any(|(j, _)| *j == i) => Some((i, *o)), _ => None });
        if let Some((i, o)) = slot { out.drop_slot(o, i); ss.food_drops.push((i, Instant::now())); }
    }
    // stray chat boxes (level-ups) make us "busy" to other players
    if w.chat.is_some() && !on_stage && !exec.busy() && !in_trade(w) && ss.last_dismiss.elapsed() >= Duration::from_millis(1200) {
        out.resume(); out.close_modal(); w.chat = None; ss.last_dismiss = Instant::now();
    }
    if m.job == Job::Quartermaster && !exec.busy() && w.dist(sites().qm_spot[0], sites().qm_spot[1]) <= 8 {
        // one partner at a time across both desks: the engine's iron desk (smelters) when it has someone and the legacy
        // desk (gatherers, Diggers' notes, quest kits) isn't mid-trade, else the legacy desk
        let spec = qm_iron_desk();
        if !in_trade(w) { sh.lock().unwrap().fleet.stock = [w.inv.count(CERT_CLAY), w.inv.count(CERT_COPPER), w.inv.count(CERT_IRON)]; }
        let engine = crate::desk::current(sh, &spec).is_some() || (sh.lock().unwrap().fleet.desk.current.is_none() && crate::desk::has_work(sh, &spec));
        // a window neither desk owns (a reload mid-trade drops the engine's state): close it after a 3 s grace
        let orphan = in_trade(w) && crate::desk::current(sh, &spec).is_none() && sh.lock().unwrap().fleet.desk.current.is_none()
            && ss.trade_since.is_some_and(|t| t.elapsed() > Duration::from_secs(3));
        if orphan { out.close_modal(); }
        if engine { crate::desk::owner_tick(name, &[&spec], w, out, sh, &mut ss.dctl, &qm_iron_load); } else { qm_tick(w, out, sh, &mut ss.ft); }
    }
    else if m.job == Job::Treasurer && at_desk { crate::desk::owner_tick(name, &[&cout, &cin], w, out, sh, &mut ss.dctl, &coin_load); }
    else if keeping && at_desk { crate::desk::owner_tick(name, &[&bar_out_desk()], w, out, sh, &mut ss.dctl, &bar_load); }
    else if cutling && at_desk { crate::desk::owner_tick(name, &[&kdesk], w, out, sh, &mut ss.dctl, &knife_load); }
    else if let (Some(spec), true) = (&courier_desk, at_desk) {
        if spec.name == "iron_pickup" { crate::desk::owner_tick(name, &[spec], w, out, sh, &mut ss.dctl, &crate::courier::pickup_load); }
        else { crate::desk::owner_tick(name, &[spec], w, out, sh, &mut ss.dctl, &crate::courier::law_load); }
    }
    else if let (Some(c), true) = (&collector, at_desk) { crate::desk::partner_tick(name, c, &pickup, &vec![(CERT_IRON, 0)], w, out, sh, &mut ss.dctl); }
    else if knife_partner && at_desk {
        let c = cutler(&sh.lock().unwrap());
        if let Some(c) = c { crate::desk::partner_tick(name, &c, &kdesk, &vec![(KNIFE, 0)], w, out, sh, &mut ss.dctl); }
    }
    else if let (Some((spec, load)), true) = (&coin_role, at_desk) {
        // (bind first: an `if let` keeps the guard alive through its block, and partner_tick locks Shared → deadlock, 2026-11-17)
        let t = treasurer(&sh.lock().unwrap());
        if let Some(t) = t { crate::desk::partner_tick(name, &t, spec, load, w, out, sh, &mut ss.dctl); }
    }
    else if m.job == Job::Smith && at_desk {
        let qm = sh.lock().unwrap().roster.iter().find(|x| x.job == Job::Quartermaster && !x.retired).map(|x| x.name.clone());
        if let Some(qm) = qm { crate::desk::partner_tick(name, &qm, &qm_iron_desk(), &vec![(CERT_IRON, 0)], w, out, sh, &mut ss.dctl); }
    }
    else if m.job == Job::Cook && at_desk { cook_tick(name, w, out, sh, &mut ss.ft); }
    else if m.job == Job::Fisher && at_desk { fish_give_tick(name, w, out, sh, &mut ss.ft); }
    else if at_desk && !exec.busy() { partner_tick(name, w, out, sh, &mut ss.ft, matches!(m.job, Job::Gatherer | Job::Hauler | Job::Digger | Job::Carrier)); }
    {
        let mut s = sh.lock().unwrap();
        let l = s.live.entry(name.into()).or_default();
        l.online = true; l.pos = w.pos(); l.pid = w.pid; l.region = format!("{:?}", w.region()); l.run_energy = w.run_energy;
        l.state = if exec.busy() { exec.label() } else if at_desk { "at the desk".into() } else if l.state.starts_with("lost") { l.state.clone() } else { "thinking".into() };
        l.inv = w.inv.slots.iter().flatten().copied().collect();
        l.worn = w.worn.slots.iter().flatten().copied().collect();
        let lv = [w.level(STAT_WOODCUTTING), w.level(STAT_FISHING), w.level(STAT_MINING), w.level(STAT_COOKING), w.level(STAT_THIEVING), w.level(STAT_SMITHING)];
        let xp = [w.xp(STAT_WOODCUTTING), w.xp(STAT_FISHING), w.xp(STAT_MINING), w.xp(STAT_COOKING), w.xp(STAT_THIEVING), w.xp(STAT_SMITHING)];
        s.fleet.stats.insert(name.to_string(), (lv, xp));
        if w.stats.contains_key(&STAT_FLETCHING) { s.fleet.fletch.insert(name.to_string(), w.level(STAT_FLETCHING)); }
    }
    None
}

#[cfg(test)]
mod bar_desk_tests {
    use super::*;
    use crate::army::Live;

    /// the keeper is the first iron smith by name; a Steel's load is its shortfall, only when the keeper holds it
    #[test]
    fn keeper_and_load() {
        let mut s = Shared::default();
        for (n, smith) in [("Zed Cooper", 52u8), ("Una Wright", 52), ("Ada Bronze", 5)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, doric: false });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, smith], [0; 6]));
        }
        assert_eq!(bar_keeper(&s).as_deref(), Some("Una Wright"), "Ada is bronze-level, Una sorts before Zed");
        let spec = bar_out_desk();
        s.fleet.bar_need.insert("Ada Steel".into(), 2);
        s.live.insert("Ada Steel".into(), Live { inv: vec![(IRON_BAR, 1)], ..Default::default() });
        assert_eq!(bar_load(&s, &spec, "Ada Steel"), None, "the keeper holds no bars");
        assert_eq!(bar_demand(&s), 1);
        s.live.insert("Una Wright".into(), Live { inv: vec![(IRON_BAR, 1); 5], ..Default::default() });
        assert_eq!(bar_load(&s, &spec, "Ada Steel"), Some(vec![(IRON_BAR, 1)]), "the shortfall, not the target");
        s.live.get_mut("Ada Steel").unwrap().inv.push((IRON_BAR, 1));
        assert_eq!(bar_load(&s, &spec, "Ada Steel"), None, "paid: nothing more");
        assert_eq!(bar_demand(&s), 0);
    }

    /// the keeper is the iron smith holding the most bars, the pick sticks, and a dry smith (none held or banked) is
    /// passed over (live: Nia Fisher was picked with none while Una Wright held 15, 2026-11-18)
    #[test]
    fn keeper_has_the_bars() {
        let mut s = Shared::default();
        for n in ["Nia Fisher", "Una Wright", "Zed Sawyer"] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, doric: false });
            s.fleet.stats.insert(n.into(), ([1, 1, 43, 1, 1, 53], [0; 6]));
        }
        s.live.insert("Una Wright".into(), Live { inv: vec![(IRON_BAR, 1); 15], ..Default::default() });
        s.live.insert("Zed Sawyer".into(), Live { inv: vec![(IRON_BAR, 1); 10], ..Default::default() });
        assert_eq!(bar_keeper(&s).as_deref(), Some("Una Wright"), "most bars held");
        // sticky: Una hands bars out and drops below Zed, still the keeper
        s.fleet.bar_keeper = Some("Una Wright".into());
        s.live.get_mut("Una Wright").unwrap().inv.truncate(4);
        assert_eq!(bar_keeper(&s).as_deref(), Some("Una Wright"));
        // out of bars, nothing banked: dry, Zed next
        s.live.get_mut("Una Wright").unwrap().inv.clear();
        s.fleet.bar_dry.insert("Una Wright".into(), Instant::now());
        assert_eq!(bar_keeper(&s).as_deref(), Some("Zed Sawyer"));
        // a stale pick of a dry smith (Nia) isn't kept
        s.fleet.bar_keeper = Some("Nia Fisher".into());
        s.fleet.bar_dry.insert("Nia Fisher".into(), Instant::now());
        assert_eq!(bar_keeper(&s).as_deref(), Some("Zed Sawyer"));
    }
}

#[cfg(test)]
mod dead_node_tests {
    use super::*;

    /// think counts a Digger's home-rock timeouts by reading exec's own failure text: a change there must break this
    #[test]
    fn failed_loc_reads_exec_timeouts() {
        let mut e = Exec::new(Arc::new(Default::default()), Arc::new(Default::default()));
        let mut o = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        let mut w = World::default();
        w.me.pos = Some((2634, 3137, 0));
        w.inv.slots = vec![None; 28];
        e.set(vec![Action::OpLoc { op: 1, id: 2092, x: 2634, z: 3136, until: Cond::FreeAtMost(0), timeout: 0, resend: 3 }]);
        let why = (0..1000).find_map(|_| { std::thread::sleep(Duration::from_millis(1)); match e.tick(&w, &mut o) { Status::Failed(why) => Some(why), _ => None } }).expect("timed out");
        assert_eq!(failed_loc(&why), Some((2092, 2634, 3136)), "{why}");
        assert_eq!(failed_loc("walk to 3200,3200 timed out at None"), None);
        assert_eq!(failed_loc("wedged: 'op1 loc 2092' still current after 40 s (deadline 35 s)"), None);
    }
}


/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, COIN_WAITS);
    crate::held!(v, TOOL_OUT);
    crate::held!(v, BAR_STATE);
}

#[cfg(test)]
mod fletch_tests {
    use super::*;
    use crate::army::Live;

    /// normal logs always make shafts; oak and willow make the best bow the level allows, or nothing yet
    #[test]
    fn products_by_level() {
        assert_eq!(fletch_pick(LOGS, 1), Some((IF_MULTI3, MULTI3_MAKEX_SHAFTS)));
        assert_eq!(fletch_pick(LOGS, 60), Some((IF_MULTI3, MULTI3_MAKEX_SHAFTS)), "the shaft crew stays on shafts");
        assert_eq!(fletch_pick(OAK_LOGS, 19), None);
        assert_eq!(fletch_pick(OAK_LOGS, 20), Some((IF_MULTI2, MULTI2_MAKEX_SHORT)));
        assert_eq!(fletch_pick(OAK_LOGS, 25), Some((IF_MULTI2, MULTI2_MAKEX_LONG)));
        assert_eq!(fletch_pick(WILLOW_LOGS, 34), None);
        assert_eq!(fletch_pick(WILLOW_LOGS, 35), Some((IF_MULTI2, MULTI2_MAKEX_SHORT)));
        assert_eq!(fletch_pick(WILLOW_LOGS, 40), Some((IF_MULTI2, MULTI2_MAKEX_LONG)));
        assert!(KEEP.contains(&KNIFE) && KEEP.contains(&ARROW_SHAFT), "never dropped or banked as junk");
    }

    /// the wood pod deals only woodcutting sites, the fleet pod everything else, one process all of them
    #[test]
    fn fleet_mode_deals() {
        assert!(FleetMode::Wood.deals("wc") && !FleetMode::Wood.deals("mine") && !FleetMode::Wood.deals("fish"));
        assert!(!FleetMode::NoWood.deals("wc") && FleetMode::NoWood.deals("mine") && FleetMode::NoWood.deals("thieve"));
        assert!(FleetMode::All.deals("wc") && FleetMode::All.deals("mine"));
        assert_eq!(FleetMode::parse("wood"), FleetMode::Wood);
        assert_eq!(FleetMode::parse("nowood"), FleetMode::NoWood);
        assert_eq!(FleetMode::parse("anything"), FleetMode::All);
    }

    /// one knife, only to a woodcutter holding none, only while the Cutler holds one
    #[test]
    fn knife_load_one_each() {
        let mut s = Shared::default();
        s.roster.push(Member { name: "Ada Cutler".into(), job: Job::Cutler, stage: 0, retired: false, site: None, doric: false });
        let spec = knife_desk();
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), None, "the Cutler holds none");
        s.live.insert("Ada Cutler".into(), Live { inv: vec![(KNIFE, 1); 3], ..Default::default() });
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), Some(vec![(KNIFE, 1)]));
        s.live.insert("Bo Hewer".into(), Live { inv: vec![(KNIFE, 1)], ..Default::default() });
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), None, "already has one");
    }
}
