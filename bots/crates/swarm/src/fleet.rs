//! The curriculum fleet (docs/CURRICULUM.md): bots levelling across the board, spread wide over many small work sites.
//! Runs inside rcarmy (one process, roster, control/status file and hot reload): the fleet jobs (`Job::is_fleet`) are
//! planned here instead of by the RC planner. The **Quartermaster** stands at the Falador west bank holding ore notes
//! (clay, copper, iron): couriers and Diggers hand theirs in, and she hands iron to the smelters. Every other fleet bot
//! works a woodcut/mine/fish site (least loaded first).
//!
//! Killed 2026-11-21 (user, dead code): the Doric's Quest pipeline (Gatherers mining kits at Rimmington, Questers taking
//! them). Doric's Quest is done by the generic quester (quest/doric.rs).
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, OnceLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::army::{Job, Member, Shared};
use crate::events::EventCtl;
use crate::webwalk::render::Goal;
use crate::webwalk::service::Lookup;
use crate::task::gather::{self, Full, Gather, Home, Source};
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
pub const MITHRIL_ORE: u16 = 447;
pub const CERT_MITHRIL: u16 = 448;
pub const ADAMANTITE_ORE: u16 = 449;
pub const CERT_ADAMANTITE: u16 = 450;
pub const COAL: u16 = 453;
pub const CERT_COAL: u16 = 454;
pub const NET: u16 = 303;
pub const LOBSTER_POT: u16 = 301;
pub const HARPOON: u16 = 311;
pub const AXE: u16 = 1351;
/// Gerrant's Fishing Supplies, Port Sarim (3013,3225): stock slot 0 = net (5 gp)
pub const NPC_GERRANT: u16 = 558;
/// Harry's Fishing Shop, Catherby (2834,3445): net 0, rod 1, harpoon 2, lobster pot 3
pub const NPC_HARRY: u16 = 576;
pub const TINDERBOX: u16 = 590;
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
/// a feather on a shaft (arrows.rs2 make_headless_arrows: 15 a use, 1 xp each, no delay)
pub const HEADLESS_ARROW: u16 = 53;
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
/// the knives the Cutler keeps in stock (one slot each; 24 left it 2 free slots, and the Woodcutters' mithril axes come through
/// its pack too: stock.rs axe_plan)
const KNIFE_STOCK: u32 = 12;
pub const HAMMER: u16 = 2347;
pub const BRONZE_BAR: u16 = 2349;
/// the furnace's bar menu (smelting.if, a chat interface) and its "Smelt 10" bronze button (smelting:com_13)
const IF_SMELTING: u16 = 2400;
const COM_SMELT_BRONZE_10: u16 = 2807;
/// the anvil menu (smithing.if, main; inv_button1 = Make 1, inv_button3 = Make 10)
const IF_SMITHING: u16 = 994;
/// every anvil menu column (smithing:column1..5, pack/interface.pack)
const COM_SMITH_COLS: [u16; 5] = [1119, 1120, 1121, 1122, 1123];
pub const IRON_BAR: u16 = 2351;
pub const STEEL_BAR: u16 = 2353;
pub const MITHRIL_BAR: u16 = 2359;
pub const ADAMANT_BAR: u16 = 2361;
/// Falador's furnace (26 tiles from the west bank, where the Quartermaster holds the iron notes)
const FAL_FURNACE: [i32; 3] = [2781, 2975, 3368];
/// Varrock west bank booth and its anvils' bank side
const VAR_W_BOOTH: (u16, i32, i32) = (2213, 3186, 3436);
/// never dropped or banked by the jobs
/// every pickaxe tier (iron 1267 … rune 1275): a better one rides in the inventory (bots can't wield steel+ at Attack 1;
/// mining.rs2's pickaxe_checker takes the best held or worn), so it must never be dropped or banked as junk
/// every axe tier (bronze 1351, iron 1349, steel 1353, mithril 1355, adamant 1357, rune 1359): the Woodcutter's tools, never junk
pub const AXES: [u16; 6] = [AXE, 1349, 1353, 1355, 1357, 1359];
pub const PICKAXES: [u16; 6] = [BRONZE_PICKAXE, 1267, 1269, 1273, 1271, 1275];
/// what the Quartermaster trades: every mined ore's note stack (Diggers' and couriers' notes in, iron, coal and mithril
/// to the smelters), read from content (gen-fleet-sites.py `trades`), never a hand list
fn qm_trades() -> Vec<u16> { sites().trades.iter().map(|t| t.cert).collect() }
/// (the strange fruit: a gatherer's only poison cure, never dropped or banked; housekeeping drops a second one. The
/// food, survive::FOOD: a gatherer's GATHER_FOOD pieces against poison, food_trip)
pub const KEEP: [u16; 36] = [crate::casket::BIG_NET, crate::casket::CASKET, crate::casket::COSMIC_TALISMAN, LOBSTER_POT, HARPOON, AXE, 1349, 1353, 1355, 1357, 1359, NET, BRONZE_PICKAXE, TINDERBOX, COINS, 1267, 1269, 1273, 1271, 1275, KNIFE, ARROW_SHAFT, crate::events::OBJ_TRIFFID_FRUIT,
    379, 373, 361, 329, 333, 1891, 2309, 2142, 2140, 315, crate::farm::ANCHOVIES, crate::farm::FEATHER, HEADLESS_ARROW];

/// Food a gatherer carries against poison (survive::poison_cure eats it; d89c4ee): a triffid's poison deals 15 over
/// 180 s and a 10-hp gatherer regenerates ~3 of it, so two shrimps (3 each) carry it through (world.rs
/// `ten_hp_gatherer_with_two_shrimps_survives_a_triffid_poison`). Two slots of 28.
pub const GATHER_FOOD: u32 = 2;
/// Gatherers no longer fetch food (user 2026-11-26: deaths are fine; the cooks' desk was empty and Woodcutters queued at it
/// 150 s each time). GATHER_FOOD stays the cap on what the desk gives and what a bot keeps; one that holds food still eats it.
const GATHER_FETCH: bool = false;
/// food trips at once, fleet-wide, per pod (24 had a quarter of the 104 woodcutters off their trees, normal-tree xp/h 3.9k vs
/// 7.0k, 2026-11-22; with the cooks' desk serving two shrimps a trip, 10)
const FOOD_TRIPS_MAX: usize = 10;
/// a trip not done by then is dropped, and that bot tries again this much later
const FOOD_TRIP_FOR: Duration = Duration::from_secs(600);
const FOOD_SKIP_FOR: Duration = Duration::from_secs(1800);
/// at the cooks' desk this long unserved (no cook, none cooked yet): back to work, and try again this much later
const FOOD_NONE_FOR: Duration = Duration::from_secs(1200);
const FOOD_WAIT: Duration = Duration::from_secs(150);
/// the cook that owns the food desk keeps this many cooked shrimps (its pack also takes the fishers' raw catch) and drops the rest
pub const COOK_FOOD_KEEP: u32 = 20;
/// of which at most this many are cooked anchovies, for the combat shifts (farm.rs: a shift fighter takes them first; the
/// others take shrimps first, then anchovies, so the giants' 18 still come out of the same 20)
pub const COOK_ANCHOVY_KEEP: u32 = 6;
/// bot → when its food trip started; bot → until when it doesn't try
static FOOD_TRIPS: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// bot → when it first stood at the cooks' food desk short of food
static FOOD_AT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
static FOOD_SKIP: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

fn is_food(o: u16) -> bool { crate::quest::survive::FOOD.iter().any(|(f, _)| *f == o) }
pub fn food_held(inv: &[(u16, u32)]) -> u32 { inv.iter().filter(|(o, _)| is_food(*o)).map(|(_, n)| *n).sum() }

/// Short of GATHER_FOOD pieces: walk to the cooks' food desk (cook_food_desk: the owner cook keeps cooked shrimps and
/// hands them out, `think` runs the trade once we stand there). It's free (the cooks cook ~18k fish an hour) and already
/// the couriers' food; the food shops don't stock enough (Wydin's: 3 bananas, no bread) and no gatherer banks food. A
/// mainland trip is 1-3 min each way (webwalk ETA, 2026-11-22: Varrock 99 s, Draynor 154 s, Rimmington's own fishers 0),
/// once per bot: the food is kept (KEEP) and only eaten on a poison. The western hub is two boats away: not from there.
/// At most FOOD_TRIPS_MAX at once; a bot already beside the cooks (the fish desk's fishers) goes without a slot.
fn food_trip(name: &str, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let held = food_held(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>());
    let mut done = None;
    {
        let mut trips = FOOD_TRIPS.lock();
        if held >= GATHER_FOOD { done = trips.remove(name); }
    }
    if let Some(t) = done { sh.lock().event(format!("{name}: food {held}/{GATHER_FOOD} held (a {} s trip to the Rimmington cooks)", t.elapsed().as_secs())); }
    if held >= GATHER_FOOD || w.free_slots() == 0 || !w.pos().is_some_and(|p| p.0 >= 2900 && p.2 == 0) { return None; }
    if FOOD_SKIP.lock().get(name).is_some_and(|t| Instant::now() < *t) { return None; }
    let near = crate::courier::by_cooks(w, 20);
    let gave_up = {
        let mut trips = FOOD_TRIPS.lock();
        match trips.get(name).map(|t| t.elapsed()) {
            Some(e) if e > FOOD_TRIP_FOR => { trips.remove(name); true }
            Some(_) => false,
            None => {
                if !near && trips.values().filter(|t| t.elapsed() < FOOD_TRIP_FOR).count() >= FOOD_TRIPS_MAX { return None; }
                trips.insert(name.to_string(), Instant::now());
                false
            }
        }
    };
    if gave_up {
        FOOD_SKIP.lock().insert(name.to_string(), Instant::now() + FOOD_SKIP_FOR);
        sh.lock().event(format!("{name}: food trip over {} s with {held}/{GATHER_FOOD}: back to work, again in {} min", FOOD_TRIP_FOR.as_secs(), FOOD_SKIP_FOR.as_secs() / 60));
        return None;
    }
    crate::courier::to_cook_food(name, w, rt)
}
/// the food a job carries: gatherers GATHER_FOOD against poison, couriers a quest's worth
/// (a Fisher or Digger on a combat shift: the shift's food, farm::SHIFT_FOOD)
fn food_want(job: Job, name: &str) -> u32 {
    if crate::farm::shift_job(job) && crate::farm::on_shift(name) { return crate::farm::SHIFT_FOOD; }
    match job { Job::Woodcutter | Job::Digger | Job::Fisher => if GATHER_FETCH { GATHER_FOOD } else { 0 }, Job::Carrier => crate::courier::QUEST_FOOD, Job::Duelist => crate::farm::GIANT_FOOD, _ => 0 }
}
/// a cook mid-trade with a fisher at the legacy fish desk (the food desk waits for it)
fn in_trade_legacy(sh: &Arc<Mutex<Shared>>, name: &str) -> bool { sh.lock().fleet.cook_desks.get(name).is_some_and(|d| d.current.is_some()) }
/// food trips under way (status)
fn food_trips() -> usize { FOOD_TRIPS.lock().values().filter(|t| t.elapsed() < FOOD_TRIP_FOR).count() }

// ---------------------------------------------------------------- sites
#[derive(Deserialize, Clone, Debug)]
pub struct Site { pub name: String, pub kind: String, pub center: [i32; 2], #[serde(default)] pub locs: Vec<[i32; 3]>,
    /// fishing: every tile the spot npc can teleport to (gen-fleet-sites.py, content fishing_movement enums)
    #[serde(default)] pub spots: Vec<[i32; 2]>,
    #[serde(default)] pub npc: Option<u16>, #[serde(default)] pub cap: usize,
    /// the skill the site trains ("wc" | "fish" | "mine") and the level it needs (oaks 15, willows 30, iron 15)
    #[serde(default)] pub skill: String, #[serde(default)] pub min: u8,
    /// a tier of trees anywhere (gen-fleet-sites.py tree_tier, user 2026-11-20): no centre to walk to; each bot claims the
    /// nearest free tree from where it stands and web-walks to it (task::gather)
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
    /// iron: the bank booth [loc, x, z] the site's Diggers bank their ore at (gen-fleet-sites.py iron_sites)
    #[serde(default)] pub haul_bank: Option<[i32; 3]>,
    /// an ore site: the ore obj its rocks give and the noted obj (mine.dbrow, the obj pack); None reads as iron
    #[serde(default)] pub ore: Option<u16>, #[serde(default)] pub cert: Option<u16>,
    /// the ore count a Digger banks at (before a full pack: slow ores) and the notes it carries to the Quartermaster in one go
    #[serde(default)] pub flush: Option<u32>, #[serde(default)] pub haul: Option<u32>,
    /// dealt only while an open order of the bot's house names the site (clay, iteration 12: no smelter wants it, so no ore share ever would)
    #[serde(default)] pub order_only: bool,
    /// a regional hub ("ardougne"): the iron stays in the haul bank for local smelters, never walked to Falador
    #[serde(default)] pub hub: Option<String>,
    /// a fishing tier (the Fishing Guild; fish_tiers 2026-11-25): the spot op (1 = op1; 0 reads as 1), the tool its Fishers hold
    /// (bought from Gerrant's at `tool_slot` for up to `tool_price`; best_site deals only a bot holding it)
    #[serde(default)] pub op: u8, #[serde(default)] pub tool: Option<u16>, #[serde(default)] pub tool_slot: usize, #[serde(default)] pub tool_price: u32,
    /// the fish the desk at this site takes in / hands out. Empty `raw` = the Rimmington desk's shrimps and anchovies
    /// (RAW_FISH / COOKED_FISH). `burnt` is dropped by the Cooks; `cooked` is kept (dropped for food at Rimmington, banked
    /// when the site has a `bank`)
    #[serde(default)] pub raw: Vec<u16>, #[serde(default)] pub cooked: Vec<u16>, #[serde(default)] pub burnt: Vec<u16>,
    /// a fishing site that hands its catch to another site's desk (the harpoon spots use the guild's Cooks)
    #[serde(default)] pub desk: Option<String>,
    /// a fixed number of Cooks for this site's desk (0 = the Rimmington desk's own scaling, scale_cooks)
    #[serde(default)] pub cooks: usize,
    /// a toll wood tier (gen-fleet-sites.py, wood.rs): the log its trees give, its default crew (crewed, never dealt by
    /// best_site; control fleet.crews overrides), whether a full load is banked (never dropped), and whether the crew fletches
    /// the logs first (the yews: unstrung longbows for the Fletching climb, banked)
    #[serde(default)] pub log: Option<u16>, #[serde(default)] pub crew: Option<usize>,
    #[serde(default)] pub bank_load: bool, #[serde(default)] pub fletch: bool,
    /// a Mining training site (minetrain.rs, gen-fleet-sites.py TRAIN): one Digger works every rock, the ore dropped, under Mining 85
    #[serde(default)] pub train: bool,
    /// a thieving crew assigned by `thieve_squad` (the highest Thieving first), never dealt by best_site nor rebalanced: its size
    /// (docs/BACKLOG.md 49). `pickers`: Thieves per shared mark (0 = one mark for the whole crew, Lumbridge's rule)
    #[serde(default)] pub squad: Option<usize>, #[serde(default)] pub pickers: usize }

impl Site {
    /// the site's crew is assigned, not dealt (wood/casket crews and the thieving squad)
    pub fn assigned(&self) -> bool { self.crew.is_some() || self.squad.is_some() }
    /// marks the site's Thieves share: one per `pickers` of the crew (a site without `pickers` has one for all)
    pub fn marks(&self) -> usize { if self.pickers == 0 { 1 } else { self.cap.div_ceil(self.pickers).max(1) } }
    /// raw fish the desk takes in
    pub fn raw_ids(&self) -> &[u16] { if self.raw.is_empty() { &RAW_FISH } else { &self.raw } }
    /// everything a Cook may hold besides raw fish: cooked and burnt
    pub fn held_ids(&self) -> Vec<u16> { if self.cooked.is_empty() { COOKED_FISH.to_vec() } else { self.cooked.iter().chain(&self.burnt).copied().collect() } }
    /// a Cook banks its cooked fish here (the guild); without a bank the food goes on the floor (Rimmington's food desk)
    pub fn banks_fish(&self) -> bool { self.bank.is_some() && !self.cooked.is_empty() }
    /// the ore this mining site's rocks give, and its note (plain iron for a site without one)
    pub fn ore_obj(&self) -> u16 { self.ore.unwrap_or(IRON) }
    pub fn cert_obj(&self) -> u16 { self.cert.unwrap_or(CERT_IRON) }
}

#[derive(Deserialize, Clone, Debug)]
pub struct Smithy { pub mine: String, pub furnace: [i32; 3], pub anvils: Vec<[i32; 3]>, pub store: [i32; 2] }

/// a furnace recipe (smelting.struct): `n` of `ore` plus `sec_n` of `sec` (coal) make one `bar` at Smithing `level`
#[derive(Deserialize, Clone, Debug)]
pub struct Recipe { pub name: String, pub bar: u16, pub level: u8, pub ore: u16, pub n: u32, #[serde(default)] pub sec: Option<u16>, #[serde(default)] pub sec_n: u32 }
impl Recipe {
    /// bars a full pack makes
    pub fn pack(&self) -> u32 { 28 / (self.n + self.sec_n).max(1) }
    /// the ore and the secondary a full pack carries
    pub fn loads(&self) -> (u32, u32) { (self.pack() * self.n, self.pack() * self.sec_n) }
}

/// a mined ore and its noted obj (mine.dbrow rock_output, the obj pack's `cert_<ore>`)
#[derive(Deserialize, Clone, Debug)]
pub struct Trade { pub name: String, pub ore: u16, pub cert: u16 }

#[derive(Deserialize, Clone, Debug)]
pub struct Sites { #[serde(default)] pub trades: Vec<Trade>, #[serde(default)] pub recipes: Vec<Recipe>, #[serde(default)] pub smithy: Option<Smithy>, pub dbank: [i32; 2], pub gerrant: [i32; 2], pub bob: [i32; 2], pub spawn: [i32; 2], pub qm_spot: [i32; 2], pub fal_w_booth: [i32; 3], pub doric: [i32; 2], pub gather: Site, pub sites: Vec<Site> }

impl FleetState {
    /// the notes of this noted obj the Quartermaster holds
    pub fn stock_of(&self, cert: u16) -> u32 { self.stock.get(&cert).copied().unwrap_or(0) }
}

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
/// the sites, if loaded (recovery's home for a fleet bot)
pub fn try_sites() -> Option<&'static Sites> { SITES.get() }

// ---------------------------------------------------------------- shared state (army::Shared::fleet)
/// A cook's fish desk (one per cook): one fisher at a time, picked from the fishers' line.
#[derive(Default)]
pub struct Desk { pub current: Option<String>, pub picked: Option<Instant>, pub req: Option<(String, Instant)>,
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
    /// notes the Quartermaster holds, by noted obj (qm_trades: clay, copper, iron, coal, mithril), and how many came in
    pub stock: HashMap<u16, u32>,
    pub ore_in: HashMap<u16, u64>,
    /// the fish desk: target number of cooks (control "fleet.cooks"), one trade desk per cook, raw fish taken in
    pub cooks: usize, pub cook_desks: HashMap<String, Desk>, pub fish_in: u64, pub fish_dropped: u64,
    /// cooks scale with demand between `cooks` (control, the floor) and `cooks_max`: cook_target is today's number
    pub cooks_max: usize, pub cook_target: usize, pub loads_turned_away: u64,
    /// bronze smiths to keep (control "fleet.smiths")
    pub smiths: usize,
    /// generic couriers to keep (control "fleet.carriers", courier.rs), drafted from the best Thieves
    pub carriers: usize,
    /// coins a worker is collecting at the treasury (a pickaxe purchase): name → the total it must hold. The desk gives
    /// the shortfall at the pick, and the worker is out of line once it holds the total (never paid twice)
    pub coin_need: HashMap<String, u32>,
    /// bars a Steel (The Knight's Sword: quest::role bar_ask) or a smith's book is collecting at the bar desk: name → (the bar
    /// obj, how many it must hold). Re-registered every think by the Steel at the desk (a hot reload rebuilds Shared)
    pub bar_need: HashMap<String, (u16, u32)>,
    /// Carriers on a bar run (courier.rs ware_plan): name → the bar type it fetches as notes at the bar_note desk
    pub bar_carry: HashMap<String, u16>,
    /// the bar keeper picked (sticky: the Steels' partner block stores bar_keeper()'s answer), and smiths found with no
    /// bars held or banked → when (skipped as keeper for BAR_DRY)
    pub bar_keeper: Option<String>,
    /// each smith's banked bars by type, as it last saw its bank (bar_counts)
    pub bar_bank: HashMap<String, HashMap<u16, u32>>,
    /// the stock pieces in each Smith's, courier's and the Quartermaster's bank as it last saw it (stock.rs `have`)
    pub stock_seen: HashMap<String, HashMap<u16, u32>>,
    pub bar_dry: HashMap<String, Instant>,
    cook_check: Option<(Instant, u64, u32)>,
    /// the fishers' one line for all cooks (user, 2026-11-17): the next idle cook takes the head
    pub fish_line: VecDeque<String>,
    /// per bot: (woodcutting, fishing, mining, cooking, thieving, smithing) levels and xp
    pub stats: HashMap<String, ([u8; 6], [u32; 6])>,
    /// control file "fleet": {size}
    pub size: usize,
    /// deaths since start, keyed "<site or job> / <nearest npc type or ?>"
    pub deaths: HashMap<String, u64>,
    /// per bot: Fletching level (stat 9), once the server has sent it
    pub fletch: HashMap<String, u8>,
    /// knife collectors to keep (control "fleet.cutlers", default 1)
    pub cutlers: usize,
    /// woodcutters on their way to the knife desk → when they set out: at most the Cutler's stock go at once
    pub knife_claims: HashMap<String, Instant>,
    /// which bot works which tree/rock (swarm::claims): task::gather skips a full one
    pub claims: crate::claims::Claims,
    /// the crewed wood tiers' targets by site name (control "fleet.crews"; a site's own `crew` when absent): wood.rs crews
    pub crews: HashMap<String, usize>,
    /// the strung bows the Bowyer keeps banked (control "fleet.bows", by item name; 1 each when absent): wood.rs bow_target
    pub bows: HashMap<String, u32>,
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

// (the lobster courier is a Carrier outside the carriers target: courier.rs lobster)
fn count(s: &Shared, j: Job) -> usize { s.roster.iter().filter(|m| m.job == j && !m.retired && !crate::courier::special(m)).count() }
fn fleet_size(s: &Shared) -> usize { s.roster.iter().filter(|m| m.job.is_fleet() && !m.retired).count() }
pub(crate) fn member_mut<'a>(s: &'a mut Shared, name: &str) -> Option<&'a mut Member> { s.roster.iter_mut().find(|m| m.name == name) }

/// Deal a woodcut/mine/fish site: least loaded relative to its cap (over cap when every site is full).
pub(crate) fn skill_level(s: &Shared, name: &str, skill: &str) -> u8 {
    let l = s.fleet.stats.get(name).map(|x| x.0).unwrap_or([1; 6]);
    match skill { "wc" => l[0], "fish" => l[1], "mine" => l[2], "cook" => l[3], "thieve" => l[4], "smith" => l[5], _ => 1 }
}
/// workers at a site, not counting `except` (the bot being placed)
/// (the Unbanked don't count: they are never dealt a site or rebalanced, and their crew doesn't push the fleet's off one)
fn site_load(s: &Shared, site: &str, except: &str) -> usize {
    s.roster.iter().filter(|m| m.site.as_deref() == Some(site) && !m.retired && m.name != except && matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief)
        && !crate::oath::member(s, &m.name)).count()
}
/// The site a bot should work: one with room first, then the highest level band it qualifies for (oaks over normal
/// trees), then the emptiest. Caps are what the resource can feed (gen-fleet-sites.py), so a full fleet overflows
/// evenly instead of 35 bots queueing on 8 trees (2026-11-17 audit).
/// White Wolf Mountain's x: sites west of it (the hub) take two boat fares to reach from the east, and back
const WOLF_X: i32 = 2970;
/// False when `site` is across White Wolf Mountain from the bot and it can't pay the boats (2*BOAT_FARE+10 coins): its walk
/// crosses the mountain, which a fragile bot has no safe path over (Wyn Carter, 2026-11-22: "exposed 333 > 330", dealt
/// the hub's sites over and over). The side comes from the site's centre; an offline bot (no position) is unconstrained.
pub(crate) fn can_cross_to(s: &Shared, name: &str, site: &Site) -> bool {
    let Some(l) = s.live.get(name) else { return true };
    let Some(p) = l.pos else { return true };
    if p.1 >= 6400 { return true }
    let coins: u32 = l.inv.iter().filter(|(o, _)| *o == COINS).map(|(_, n)| *n).sum();
    (p.0 >= WOLF_X) == (site.center[0] >= WOLF_X) || coins >= 2 * BOAT_FARE + 10
}
/// West of White Wolf Mountain holding under 2 boat fares + 10: the eastern sites are out of reach until it earns them.
fn west_without_fares(w: &World) -> bool {
    w.pos().is_some_and(|p| p.0 < WOLF_X && p.2 == 0 && p.1 < 6400) && w.inv.count(COINS) < 2 * BOAT_FARE + 10
}
/// Within 30 tiles of an underground site's centre (the Mining Guild, z >= 6400): a work place, not a cellar a random event
/// dropped us in (recovery::lost reads every z >= 6400 as Elsewhere)
pub fn at_underground_site(w: &World) -> bool {
    let Some((x, z, l)) = w.pos() else { return false };
    l == 0 && z >= 6400 && try_sites().is_some_and(|s| s.sites.iter().any(|st| st.center[1] >= 6400 && (st.center[0] - x).abs().max((st.center[1] - z).abs()) <= 30))
}
/// The hub (west of White Wolf Mountain, boats away): x < 2850. Falador (2945) and Rimmington (2969) are mainland.
pub fn west_side(x: i32) -> bool { x < 2850 }
/// An altar interior (z 48xx under Ardougne's x) is entered from the east ruins: its x is not the west side (Fen Beryl, 2026-11-26).
/// True when a Travel to `goal` crosses White Wolf Mountain and the bot can't pay the boats (2*BOAT_FARE+10 coins): the walk
/// has no safe path (exposed 332 > 330) and the trip would only fail, call for help and relog.
pub(crate) fn mountain_blocked(w: &World, goal: &Goal) -> bool {
    let Some(p) = w.pos() else { return false };
    let (lvl, gx, gz) = goal.center();
    if p.2 != 0 || p.1 >= 6400 || lvl != 0 || w.region() != Region::Surface { return false }
    // on Karamja the walk isn't over the mountain: a boat (30 coins, gate_mountain's chore earns it) or nothing
    !crate::quest::role::on_karamja(w) && west_side(p.0) != (west_side(gx) && gz < 4000) && w.inv.count(COINS) < 2 * BOAT_FARE + 10
}
/// THE choke point for the mountain (every fleet plan passes it): a plan that would Travel across White Wolf Mountain
/// without the boat fares is replaced by earn_fare on the bot's own side (or a wait), and is never a failure. The per-job
/// checks (site deal, thief, digger) stay as optimisations; any other planner (food trip, treasury, tool trip, bank) lands here.
fn gate_mountain(w: &World, rt: &Routes, p: Vec<Action>) -> Vec<Action> {
    // broke on Karamja (a random event put Mae Smith at Brimhaven, 2773,3228, 2026-11-23): webwalk plans no boat it can't pay and
    // "west of x 2850" is not Yanille's side; the island's own fare chore (Luthas's bananas) comes first, whatever the plan was
    if crate::quest::role::on_karamja(w) && w.inv.count(COINS) < BOAT_FARE {
        if let Some(v) = crate::quest::role::karamja_fare_actions(w, rt) { return v; }
    }
    if !p.iter().any(|a| matches!(a, Action::Travel(g) if mountain_blocked(w, g))) { return p }
    earn_fare(w, rt).unwrap_or_else(|| vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }])
}
/// a bot's last-known pack holds `obj` (offline: no)
fn holds(s: &Shared, name: &str, obj: u16) -> bool { s.live.get(name).is_some_and(|l| l.online && l.inv.iter().any(|(o, n)| *o == obj && *n > 0)) }
/// a site this bot may be dealt: level, reachable (and the fares), and the tier's tool in its pack
fn can_deal(s: &Shared, name: &str, x: &Site, freed: bool) -> bool {
    s.fleet.mode.deals(&x.kind) && !x.assigned() && skill_level(s, name, &x.skill) >= x.min && !site_unreachable(&x.name) && !bot_skips(name, &x.name) && (can_cross_to(s, name, x) || (freed && x.ore.is_some()))
        && x.tool.is_none_or(|t| holds(s, name, t)) && crate::minetrain::deal_ok(s, name, x)
}
fn best_site(s: &Shared, name: &str) -> Option<Site> { best_site_with(s, name, &orders()) }
fn best_site_with(s: &Shared, name: &str, orders: &[Order]) -> Option<Site> {
    // Diggers are dealt by ore demand: the ore the stock is shortest of first (ore_deficit)
    let digger = s.roster.iter().find(|m| m.name == name).is_none_or(|m| m.job == Job::Digger);
    let gap = if digger { ore_gaps(s, name) } else { HashMap::new() };
    // (a hub site west of White Wolf Mountain takes two boat fares: a bot without them earns them first, earn_fare)
    let freed = digger && hub_surplus(s, name, &gap);
    // the stewards' open orders for this bot's house come first (order_gaps): a site with an open gap beats any band
    let ordered = order_gaps_with(s, name, orders);
    let pin = pin_site_with(s, name, orders);
    sites().sites.iter().filter(|x| can_deal(s, name, x, freed) && (!x.order_only || ordered.get(&x.name).is_some_and(|g| *g > 0)))
        .min_by_key(|x| {
            let l = site_load(s, &x.name, name);
            let og = ordered.get(&x.name).is_some_and(|g| *g > 0) && (l < x.cap || pin.as_deref() == Some(x.name.as_str()));
            // (the ore sites share iron's band for a Digger: the stock decides among them, by how short each ore is)
            let ore = x.ore.filter(|_| digger);
            // (the runite rocks are no mix ore: dealt by their level, minetrain.rs)
            let band = if ore.is_some() && !crate::minetrain::keystone_site(x) { x.min.min(15) } else { x.min };
            let d = ore.and_then(|o| gap.get(&o)).copied().unwrap_or(0);
            (std::cmp::Reverse(og), l >= x.cap && !og, std::cmp::Reverse(band), std::cmp::Reverse(d), l * 1000 / x.cap.max(1), x.name.clone())
        })
        .cloned()
}

/// The thieving squads (docs/BACKLOG.md 49): each squad site is filled to its size with the Thieves of the highest Thieving (name
/// breaks ties: deterministic), one move per vacancy within the budget. A member is kept (no churn as levels move); over size, the
/// lowest Thieving goes back to site work. Never an Unbanked oath-sworn, nor a Thief under the site's level.
/// Thieves the squads leave at Lumbridge (user: keep at least 20; it has ~63)
const LUMBRIDGE_FLOOR: usize = 20;
fn thieve_squad(s: &mut Shared, moves: &mut usize) {
    let Some(all) = try_sites() else { return };
    for site in all.sites.iter().filter(|x| x.kind == "thieve" && x.squad.is_some()) {
      while *moves < 4 {
        let size = site.squad.unwrap_or(0);
        let on: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Thief && !m.retired && m.site.as_deref() == Some(site.name.as_str())).map(|m| m.name.clone()).collect();
        if on.len() > size {
            let Some(n) = on.iter().min_by_key(|n| (skill_level(s, n, "thieve"), std::cmp::Reverse((*n).clone()))).cloned() else { continue };
            s.event(format!("{n}: {} squad over size ({} of {size}) → site work", site.name, on.len()));
            assign_job(s, &n); *moves += 1;
            continue;
        }
        if on.len() == size { break; }
        let Some(n) = squad_pick(s, site) else { break };
        let (cur, lvl) = (s.roster.iter().find(|m| m.name == n).and_then(|m| m.site.clone()).unwrap_or_default(), skill_level(s, &n, "thieve"));
        // Lumbridge keeps its treasury crew (the coins the desk pays out): the squads never take it below the floor
        if cur == LUMBRIDGE_SITE && s.roster.iter().filter(|m| m.job == Job::Thief && !m.retired && m.site.as_deref() == Some(LUMBRIDGE_SITE)).count() <= LUMBRIDGE_FLOOR { break; }
        if let Some(m) = member_mut(s, &n) { m.site = Some(site.name.clone()); }
        s.event(format!("{n}: {cur} → {} squad ({} of {size}; Thieving {lvl})", site.name, on.len() + 1));
        s.save_roster(); *moves += 1;
      }
    }
}
/// the next Thief for a squad site: the highest Thieving (then the lowest name) of those in no squad (a squad member stays where it is)
fn squad_pick(s: &Shared, site: &Site) -> Option<String> {
    s.roster.iter().filter(|m| m.job == Job::Thief && !m.retired && m.site.as_deref().and_then(|n| sites().site(n)).is_none_or(|x| x.squad.is_none()) && !crate::oath::member(s, &m.name) && skill_level(s, &m.name, &site.skill) >= site.min)
        .max_by_key(|m| (skill_level(s, &m.name, &site.skill), std::cmp::Reverse(m.name.clone()))).map(|m| m.name.clone())
}

/// A hub Digger (west of White Wolf Mountain) whose ore the stock holds plenty of (gap <= 0: iron, 142k notes, 2026-11-25):
/// free to be dealt an eastern ore site, though it can't pay the boats yet. Its plan earns the fares at Yanille first
/// (plan: "a western bot dealt an eastern site ... earn them at Yanille"), then it crosses. Slice 2: coal is the gate.
fn hub_surplus(s: &Shared, name: &str, gap: &HashMap<u16, i64>) -> bool {
    s.roster.iter().find(|m| m.name == name).and_then(|m| m.site.as_deref()).and_then(|n| sites().site(n))
        .is_some_and(|x| x.hub.is_some() && x.ore.is_some_and(|o| gap.get(&o).is_some_and(|g| *g <= 0)))
}
/// What the Diggers' ores are worth: the ore of each mined stack the Quartermaster trades, by the bars the mix asks of
/// the furnace recipes (steel 4 : mithril 1; `BAR_MIX`): ore needed per bar of the mix, read from the recipes.
fn ore_need(rs: &[Recipe]) -> HashMap<u16, u32> {
    let mut v: HashMap<u16, u32> = HashMap::new();
    for r in rs.iter().filter(|r| mix_weight(r.bar) > 0) {
        *v.entry(r.ore).or_default() += mix_weight(r.bar) * r.n;
        if let Some(x) = r.sec { *v.entry(x).or_default() += mix_weight(r.bar) * r.sec_n; }
    }
    v
}
/// ore supply goal per unit of need (notes of stock): iron 4 per bundle x this = 4,000 notes, coal 12,000, mithril 1,000
const ORE_GOAL: u32 = 1000;
/// The Diggers' share of each ore (by ore obj, summing to 1): the need of the mix, scaled by how far the Quartermaster's
/// stock is under its goal (need x ORE_GOAL notes). An ore at its goal gets no Diggers; with every ore full, the need itself.
fn ore_shares(need: &HashMap<u16, u32>, stock_of_ore: &dyn Fn(u16) -> u32) -> HashMap<u16, f64> {
    let lack: HashMap<u16, f64> = need.iter().map(|(o, n)| (*o, *n as f64 * (1.0 - stock_of_ore(*o) as f64 / (*n * ORE_GOAL) as f64).max(0.0))).collect();
    let (sum, base): (f64, f64) = (lack.values().sum(), need.values().map(|n| *n as f64).sum());
    need.iter().map(|(o, n)| (*o, if sum > 0.0 { lack[o] / sum } else { *n as f64 / base })).collect()
}
/// An open job order of a house (steward.py `control_patches`, control key "orders"): `bots` of the house's `job` at one of
/// `sites` (the order's `site_key`), qualified at `level` of the site's skill.
#[derive(Clone, Debug, PartialEq)]
pub struct Order { pub house: String, pub job: String, pub sites: Vec<String>, pub bots: usize, pub level: u8, pub skill: String, pub train: bool,
    /// the steward says the order can be served now (an altar line: its talisman exists); absent = true
    pub ready: bool }
static ORDERS: Mutex<Vec<Order>> = Mutex::new(Vec::new());
/// Parse control "orders": `[{house, job, site_key: [site names], bots, level}]`; an entry without a house, a site or bots is dropped.
/// A training order (`"train": true`, `skill`, `level` = the target) needs no site: the dealer picks one (pin_site, wood::want).
pub fn parse_orders(v: &serde_json::Value) -> Vec<Order> {
    v.as_array().map(|a| a.iter().filter_map(|o| {
        let sites: Vec<String> = match &o["site_key"] { serde_json::Value::String(x) => vec![x.clone()], serde_json::Value::Array(l) => l.iter().filter_map(|x| x.as_str().map(String::from)).collect(), _ => vec![] };
        let (house, bots) = (o["house"].as_str()?.to_string(), o["bots"].as_u64()? as usize);
        let train = o["train"].as_bool().unwrap_or(false);
        ((train || !sites.is_empty()) && bots > 0).then(|| Order { house, job: o["job"].as_str().unwrap_or("").to_string(), sites, bots, level: o["level"].as_u64().unwrap_or(0).min(99) as u8,
            skill: o["skill"].as_str().unwrap_or("").to_string(), train, ready: o["ready"].as_bool().unwrap_or(true) })
    }).collect()).unwrap_or_default()
}
/// Apply control "orders" (a list replaces; `[]` releases). Returns the event line when it changed.
pub fn set_orders(v: &serde_json::Value) -> Option<String> {
    let o = parse_orders(v);
    (std::mem::replace(&mut *ORDERS.lock(), o.clone()) != o).then(|| format!("control: orders → {} ({})", o.len(), o.iter().map(|x| if x.train { format!("{} train {} to {}", x.house, x.skill, x.level) } else { format!("{} {} x{} {}", x.house, x.job, x.bots, x.sites.join("/")) }).collect::<Vec<_>>().join("; ")))
}
pub fn orders() -> Vec<Order> { ORDERS.lock().clone() }
/// the faction label of a bot (kube view); None without a view
pub fn house_of<'a>(s: &'a Shared, name: &str) -> Option<&'a str> { s.kube.as_ref().and_then(|k| k.faction.get(name)).map(|f| f.as_str()) }
/// The house's open order bots for a crewed wood tier (wood::want): the largest order naming it, if any
pub fn order_bots_for(house: &str, site: &str) -> Option<usize> { ORDERS.lock().iter().filter(|o| !o.train && o.house == house && o.sites.iter().any(|x| x == site)).map(|o| o.bots).max() }
/// `order_bots_for`, only the orders the steward marked ready (an altar line needs its talisman in stock: altar.rs `line_cap`)
pub fn order_bots_ready(house: &str, site: &str) -> Option<usize> { ORDERS.lock().iter().filter(|o| !o.train && o.ready && o.house == house && o.sites.iter().any(|x| x == site)).map(|o| o.bots).max() }
/// A training order of the house for Fletching or Crafting (the Bowyer's: wood.rs crews the yews with the best fletcher, who strings
/// bows from scratch, Crafting 1 -> 10): the yew crew keeps one bot for it. Orders are the control key's, `orders()` for a test.
/// The target level of the house's open training order for `skill` (the highest, if several), control "orders" `{train, skill, level}`.
/// The Crafting trainer (potter.rs) reads it; None: no such order open.
pub fn train_target(house: &str, skill: &str) -> Option<u8> { train_target_with(house, skill, &ORDERS.lock()) }
pub fn train_target_with(house: &str, skill: &str, orders: &[Order]) -> Option<u8> { orders.iter().filter(|o| o.train && o.house == house && o.skill == skill).map(|o| o.level).max() }
pub fn bowyer_trains(house: &str) -> bool { bowyer_trains_with(house, &ORDERS.lock()) }
pub fn bowyer_trains_with(house: &str, orders: &[Order]) -> bool { orders.iter().any(|o| o.train && o.house == house && matches!(o.skill.as_str(), "fletch" | "craft")) }

/// per site name: the bots the open orders of THIS bot's house still want there, less the house's bots of the order's job
/// already on its sites (not counting `except`, the bot being dealt). Positive = short. Only for a bot at the order's level
/// of the site's skill, and only on dealt sites (a crewed site is filled by wood.rs from the same orders). A bot with no house
/// in the kube view sees none.
fn order_gaps_with(s: &Shared, except: &str, orders: &[Order]) -> HashMap<String, i64> {
    let mut out: HashMap<String, i64> = HashMap::new();
    let Some(house) = house_of(s, except) else { return out };
    for o in orders.iter().filter(|o| o.house == house && !o.train) {
        let on = |m: &Member| !m.retired && m.name != except && m.site.as_deref().is_some_and(|n| o.sites.iter().any(|x| x == n))
            && house_of(s, &m.name) == Some(house) && (o.job.is_empty() || format!("{:?}", m.job) == o.job);
        let gap = o.bots as i64 - s.roster.iter().filter(|m| on(m)).count() as i64;
        for n in &o.sites {
            let Some(x) = sites().site(n) else { continue };
            if x.crew.is_some() || skill_level(s, except, &x.skill) < o.level { continue; }
            let e = out.entry(n.clone()).or_insert(i64::MIN);
            *e = (*e).max(gap);
        }
    }
    // a training order pins its bot to the site that trains it: one open slot there, for that bot alone
    if let Some(site) = pin_site_with(s, except, orders) { let e = out.entry(site).or_insert(i64::MIN); *e = (*e).max(1); }
    out
}

/// The bot a Mining training order pins: the house's best Digger-capable fleet bot below the order's level (highest current level,
/// ties by name): online, a fleet account that may take the Digger job, not the steward or an Oath member, and not on a crew (a
/// crewed tier's order needs it). None: no such bot, or the order isn't Mining (Fletching/Crafting go to the yew crew: wood.rs).
pub fn pin_bot_with(s: &Shared, house: &str, o: &Order) -> Option<String> {
    if !o.train || o.house != house || o.skill != "mine" { return None; }
    s.roster.iter().filter(|m| !m.retired && matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief) && house_of(s, &m.name) == Some(house)
        && s.live.get(&m.name).is_some_and(|l| l.online) && fleet_account(&m.name, m.job) && job_ok(&m.name, m.job, Job::Digger)
        && !m.site.as_deref().and_then(|n| sites().site(n)).is_some_and(|x| x.crew.is_some()) && !crate::oath::member(s, &m.name) && !crate::toll::is_steward(&m.name)
        && skill_level(s, &m.name, "mine") < o.level)
        .max_by_key(|m| (skill_level(s, &m.name, "mine"), std::cmp::Reverse(m.name.clone()))).map(|m| m.name.clone())
}
/// The site the pinned bot `name` trains Mining at: the highest ore band its level allows that it can be dealt (a free slot, or the one
/// it already holds); the same site until the order closes (ties by name, the band by level only). None: `name` is not pinned.
fn pin_site_with(s: &Shared, name: &str, orders: &[Order]) -> Option<String> {
    let house = house_of(s, name)?;
    orders.iter().find(|o| pin_bot_with(s, house, o).as_deref() == Some(name))?;
    // the highest band wins even when it is full (live 2026-12-01: adamantite 3/3, mithril 10/10 and coal 35/35 left the pin no free
    // slot, so nobody moved): the pin takes a place over the cap and rebalance moves another worker off it. Within a band: the site
    // it holds, then one with room, then by name.
    let cur = s.roster.iter().find(|m| m.name == name).and_then(|m| m.site.clone());
    sites().sites.iter().filter(|x| x.kind == "mine" && can_deal(s, name, x, false))
        .max_by_key(|x| (x.min, cur.as_deref() == Some(x.name.as_str()), site_load(s, &x.name, name) < x.cap, std::cmp::Reverse(x.name.clone()))).map(|x| x.name.clone())
}

/// a bot moved by an order stays this long before an order moves it again (no flip-flop)
const ORDER_DWELL: Duration = Duration::from_secs(1800);
static ORDER_MOVED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
fn order_dwelling(name: &str) -> bool { ORDER_MOVED.lock().iter().any(|(n, t)| n == name && t.elapsed() < ORDER_DWELL) }
fn order_moved(name: &str) { let mut m = ORDER_MOVED.lock(); m.retain(|e| e.1.elapsed() < ORDER_DWELL && e.0 != name); m.push((name.to_string(), Instant::now())); }
/// Whether the bot `name` on site `c` moves to `b` for an open order: b has an order gap and c has none (the bot is not needed
/// there: c is no ordered site, or its order is full without it), c is a dealt site (a crew stays), and the bot has not been
/// moved by an order within ORDER_DWELL. It spends rebalance's move budget like any other move.
fn order_move(s: &Shared, name: &str, c: &Site, b: &Site) -> Option<&'static str> { order_move_with(s, name, c, b, &orders()) }
fn order_move_with(s: &Shared, name: &str, c: &Site, b: &Site, orders: &[Order]) -> Option<&'static str> {
    if c.name == b.name || c.assigned() || order_dwelling(name) { return None; }
    let gap = order_gaps_with(s, name, orders);
    if !gap.get(&b.name).is_some_and(|g| *g > 0) { return None; }
    if gap.get(&c.name).is_some_and(|g| *g > 0) { return None; }
    Some(" (order)")
}

/// per ore obj: Diggers the stock wants there, less the Diggers there now (not counting `except`); positive = short.
/// Scaled x100 for an integer sort key. Only ores some site mines.
fn ore_gaps(s: &Shared, except: &str) -> HashMap<u16, i64> {
    // (ore the house owes the Architect is no stock to the smelters, and weighs more while owed: minetrain.rs toll_need)
    let need = crate::minetrain::toll_need(&ore_need(&sites().recipes), &crate::toll::reserve);
    let shares = ore_shares(&need, &|o| crate::toll::spendable(cert_of(o).map_or(0, |c| s.fleet.stock_of(c)), crate::toll::reserve(o)));
    let mut here: HashMap<u16, i64> = HashMap::new();
    let mut total = 0i64;
    for m in s.roster.iter().filter(|m| m.job == Job::Digger && !m.retired && m.name != except) {
        total += 1;
        if let Some(o) = m.site.as_deref().and_then(|n| sites().site(n)).and_then(|x| x.ore) { *here.entry(o).or_default() += 1; }
    }
    let (n, _) = (total + 1, ());
    shares.iter().map(|(o, sh)| (*o, (sh * n as f64 * 100.0) as i64 - here.get(o).copied().unwrap_or(0) * 100)).collect()
}

/// Sites a worker found no safe way to (nav: every road over MAX_RISK, e.g. the Ardougne/Yanille iron behind White
/// Wolf Mountain): skipped by best_site for an hour, and the worker is dealt another site at once instead of holding
static UNREACHABLE: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
fn site_unreachable(name: &str) -> bool { UNREACHABLE.lock().iter().any(|(n, t)| n == name && t.elapsed() < Duration::from_secs(3600)) }

/// (bot, site) pairs where THIS bot's own webwalk found no safe path ("exposed 332 > 330"): best_site skips them for
/// 15 min for that bot, so a Digger dealt a coal/iron site it can't safely reach is dealt another instead of looping
/// fail, relog, fail (2026-11-22, Edda Fletch, Jo Miller)
static BOT_SKIP: Mutex<Vec<(String, String, Instant)>> = Mutex::new(Vec::new());
const BOT_SKIP_FOR: Duration = Duration::from_secs(900);
/// How long a bot with no safe path to its site and no other site to deal waits before planning again
const NO_SAFE_HOLD: Duration = Duration::from_secs(120);
fn bot_skips(name: &str, site: &str) -> bool { BOT_SKIP.lock().iter().any(|(n, x, t)| n == name && x == site && t.elapsed() < BOT_SKIP_FOR) }
fn skip_site_for(name: &str, site: &str) {
    let mut b = BOT_SKIP.lock(); b.retain(|e| e.2.elapsed() < BOT_SKIP_FOR);
    if !b.iter().any(|(n, x, _)| n == name && x == site) { b.push((name.to_string(), site.to_string(), Instant::now())); }
}

pub fn assign_job(s: &mut Shared, name: &str) {
    let Some(site) = best_site(s, name) else { return };
    let job = match site.kind.as_str() { "wc" => Job::Woodcutter, "mine" => Job::Digger, "thieve" => Job::Thief, _ => Job::Fisher };
    if let Some(m) = member_mut(s, name) { m.job = job; m.site = Some(site.name.clone()); }
    s.event(format!("{name}: fleet job → {job:?} at {}", site.name));
    s.save_roster();
}

/// Whether an account was created by the fleet (its password is `PASS`), by its origin, not its current job: a fleet name
/// ("<Given> <Trade>", `names()`) is the fleet's, an RC army name (`army::names()`) is the army's, and only a name in neither
/// (the Unbanked thieves, the Steels) falls back to the job. The two name families never overlap (test). By job alone, a guild
/// Fisher made a Hide Runner and then a Miner logged in with the army's password, and an army Hide Runner drafted as a loot
/// Carrier with the fleet's: "invalid username or password" ×983 (2026-11-28).
pub fn fleet_account(name: &str, job: Job) -> bool {
    static FLEET: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    static ARMY: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    if FLEET.get_or_init(|| names().into_iter().collect()).contains(name) { return true; }
    if ARMY.get_or_init(|| crate::army::names().into_iter().collect()).contains(name) { return false; }
    job.is_fleet()
}
/// Whether a roster member is a fleet account (`fleet_account`).
pub fn is_fleet_account(s: &Shared, name: &str) -> bool { s.roster.iter().find(|m| m.name == name).is_some_and(|m| fleet_account(&m.name, m.job)) }
/// Whether `job` may be given to `name`: a fleet account only takes fleet jobs (its session runs fleet::think and it logs in with
/// the fleet's password). An army account may take any job (an Oath Hide Runner becomes a loot Carrier, courier.rs loot).
pub fn job_ok(name: &str, cur: Job, job: Job) -> bool { !fleet_account(name, cur) || job.is_fleet() }
/// Back to a fleet job: every fleet account holding an RC job (Miner, HideRunner, BankFerry, …). Its own pass, outside the
/// planner's 4-move budget. A bot with no site to deal (offline: no levels or pack seen) becomes a site-less Woodcutter, which
/// fleet::think deals on its first think. Returns how many were repaired.
pub fn repair_rc_jobs(s: &mut Shared) -> usize {
    // (another group's accounts are never logged in here, kube_bots foreign: not ours to re-job)
    let foreign = |n: &str| s.kube.as_ref().is_some_and(|k| k.foreign.contains(n));
    let bad: Vec<(String, Job)> = s.roster.iter().filter(|m| !m.retired && !m.job.is_fleet() && fleet_account(&m.name, m.job) && !foreign(&m.name))
        .map(|m| (m.name.clone(), m.job)).collect();
    for (n, j) in &bad {
        s.event(format!("{n}: fleet account in RC job {j:?} → fleet job (repair)"));
        assign_job(s, n);
        if let Some(m) = member_mut(s, n).filter(|m| !m.job.is_fleet()) { m.job = Job::Woodcutter; m.site = None; }
    }
    if !bad.is_empty() { s.save_roster(); }
    bad.len()
}

/// Grow the fleet by one toward `size` (one per control poll, like the RC army: first-login bcrypt is slow).
/// The first member is the Quartermaster; the rest go straight to a site.
pub fn enlist(s: &mut Shared) -> Option<String> {
    if fleet_size(s) >= s.fleet.size { return None; }
    let name = names().into_iter().find(|n| !s.roster.iter().any(|m| &m.name == n))?;
    let job = if s.fleet.mode != FleetMode::Wood && count(s, Job::Quartermaster) == 0 { Job::Quartermaster } else { Job::Woodcutter };
    s.roster.push(Member { name: name.clone(), job, stage: crate::army::stage::TUTORIAL, retired: false, site: None, anvil: None });
    if job == Job::Woodcutter { assign_job(s, &name); }
    let j = s.roster.iter().find(|m| m.name == name).map(|m| m.job);
    s.event(format!("fleet: enlisting {name} as {j:?}"));
    s.save_roster();
    s.spawn_q.push(name.clone());
    Some(name)
}

/// The Smiths' fixed roles at Smithing 15+ (user 2026-11-22: "a smith should either be a furnace or anvil variant. They should
/// never do both"): an anvil Smith lives at the Varrock west anvils (takes bars from a courier, smiths the book's wares, hands
/// them to a courier); a furnace Smith lives at the Falador furnace and bank (smelts, keeps the bars for the courier ferry and
/// the Steels). The anvils take the highest levels (a mithril body is 68). How many: the share of the bar demand the open
/// book orders put against the bars already made (so a book with nothing to fill gets one anvil, an order backlog up to half
/// the Smiths), set once per Smith and never flipped (a flip is a 240-tile walk).
fn assign_smith_roles(s: &mut Shared) {
    // not until the army has run a minute, every Smith's levels are in and the book has orders: the split is data, and right
    // after a (re)start there is none (an empty book would make every Smith a furnace)
    static T0: LazyLock<Instant> = LazyLock::new(Instant::now);
    if !cfg!(test) && (T0.elapsed() < Duration::from_secs(60) || crate::supply::bars_wanted() == 0) { return; }
    if s.roster.iter().any(|m| m.job == Job::Smith && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online) && !s.fleet.stats.contains_key(&m.name)) { return; }
    let lvl = |s: &Shared, n: &str| s.fleet.stats.get(n).map_or(1, |x| x.0[5]);
    let smiths: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && lvl(s, &m.name) >= 15).map(|m| m.name.clone()).collect();
    let mut open: Vec<String> = smiths.iter().filter(|n| s.roster.iter().any(|m| &m.name == *n && m.anvil.is_none())).cloned().collect();
    if open.is_empty() { return; }
    let stock: u32 = bar_counts(s).values().sum();
    let demand = if cfg!(test) { 0 } else { crate::supply::bars_wanted() };
    let share = demand as f64 / (demand + stock + 28) as f64;
    let target = ((smiths.len() as f64 * share).round() as usize).clamp(1, (smiths.len() / 2).max(1));
    let mut anvils = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && m.anvil == Some(true)).count();
    // (those already at Varrock first, so the first assignment sends the fewest across the map; then the highest levels)
    let at_var = |s: &Shared, n: &str| s.live.get(n).and_then(|l| l.pos).is_some_and(|p| p.0 >= 3100);
    open.sort_by(|a, b| at_var(s, b).cmp(&at_var(s, a)).then_with(|| lvl(s, b).cmp(&lvl(s, a))).then_with(|| a.cmp(b)));
    // an open "Smith to the furnace" order of the bot's house (steward GAPS runite_bar, site_key "furnace"): a Smith at its level takes the
    // furnace, whatever the anvil target. Only an unassigned Smith is chosen: a set role is never flipped (a flip is a 240-tile walk)
    let ords = orders();
    for n in open {
        let furnace_order = house_of(s, &n).is_some_and(|h| furnace_order_ok(&ords, h, lvl(s, &n)));
        let anvil = !furnace_order && anvils < target;
        if anvil { anvils += 1; }
        if let Some(m) = member_mut(s, &n) { m.anvil = Some(anvil); }
        s.event(format!("{n}: Smith role → {} (Smithing {}; {} of {} Smiths are anvils, book wants {demand} bars, {stock} made)", if anvil { "anvil (Varrock west)" } else { "furnace (Falador)" }, lvl(s, &n), anvils, smiths.len()));
    }
    s.save_roster();
}

/// How many Smiths at the stock's top level (88) work the Falador furnace (BACKLOG 55). They are anvil Smiths with nothing to gain at the anvil
/// (xp_lead skips them), 72-79% idle all day, while iron bars are the short thing: the iron plates (Hal, 32k xp/h) eat everything the furnace
/// Smiths smelt (about 1,280 bars/h), a bar costs 8 furnace ticks (4 a try, half fail) and the six furnace Smiths already smelt 42% of their time.
/// A top-level Smith smelting iron adds about 380 bars/h (12.5 xp at the furnace, 25 at an anvil that has the room): no coal.
/// (0 from 2026-12-17 01:31Z to the combined trial: the re-applied flip failed its guard alone, ADR "The idle 88s smelt again"; 3 together with `courier::BAR_RUNS` 2, ADR 2026-12-17 "Flip plus second run".)
pub const TOPS_TO_FURNACE: usize = 3;
/// A top-level Smith keeps the anvils: the bar runs ask the best anvil Smith's level (`anvil_short`) and the hand-backs need one
pub const TOPS_AT_ANVIL: usize = 1;
/// Turn idle top-level anvil Smiths into furnace Smiths (once each: the role is still never flipped back, and a flip is a 240-tile walk). Only in
/// an iron surplus (`iron_in_surplus`): that is the ore they smelt. Keeps `TOPS_AT_ANVIL` of them at the anvils, and only Smiths online with a
/// known level. There is no way back (the earlier `restore_flipped_tops` treated every furnace Smith at 88+ as flipped and undid it: removed; a furnace Smith
/// reaches 88 only by smelting, ~3k xp/h, never). Returns the names turned. "A Smith is a furnace or an anvil Smith, never both" (user, 2026-11-22) stays true: a Smith has one role at a time.
pub fn flip_idle_tops(s: &mut Shared, tops: usize) -> Vec<String> {
    if !iron_in_surplus(s.fleet.stock_of(CERT_IRON)) { return vec![]; }
    let top = crate::stock::top_level();
    let is_top = |s: &Shared, n: &str| smith_level(s, n).is_some_and(|l| l >= top);
    let smiths = |s: &Shared, anvil: bool| -> Vec<String> {
        let mut v: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && m.anvil == Some(anvil) && is_top(s, &m.name)).map(|m| m.name.clone()).collect();
        v.sort(); v
    };
    let (at_furnace, at_anvil) = (smiths(s, false).len(), smiths(s, true));
    let n = tops.saturating_sub(at_furnace).min(at_anvil.len().saturating_sub(TOPS_AT_ANVIL));
    let turn: Vec<String> = at_anvil.into_iter().filter(|x| s.live.get(x).is_some_and(|l| l.online)).take(n).collect();
    for x in &turn {
        if let Some(m) = member_mut(s, x) { m.anvil = Some(false); }
        s.event(format!("{x}: Smith role anvil -> furnace (Smithing {}: nothing more to gain at the anvil; iron bars are the short thing, backlog 55)", smith_level(s, x).unwrap_or(0)));
    }
    if !turn.is_empty() { s.save_roster(); }
    turn
}

/// The three 88s the flip turns (BACKLOG 55 retest, 2026-12-16): the way back is by NAME, not by level (the first revert, 976e2999, restored every furnace Smith at 88+).
/// Used only when `TOPS_TO_FURNACE` is 0: set it to 0 and redeploy to send them back to the anvils (every control poll, idempotent); the flip and the restore never both run.
pub const FLIPPED_88S: [&str; 3] = ["Cora Miller", "Nia Fisher", "Zed Cooper"];
pub fn restore_flipped_tops(s: &mut Shared) -> Vec<String> {
    let back: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && m.anvil == Some(false) && FLIPPED_88S.contains(&m.name.as_str())).map(|m| m.name.clone()).collect();
    for x in &back {
        if let Some(m) = member_mut(s, x) { m.anvil = Some(true); }
        s.event(format!("{x}: Smith role furnace -> anvil (the 88s' flip is off, TOPS_TO_FURNACE 0)"));
    }
    if !back.is_empty() { s.save_roster(); }
    back
}

/// a Smith of `level` in `house` meets an open furnace order (job Smith, site_key "furnace"): its skill level is at the order's
fn furnace_order_ok(orders: &[Order], house: &str, level: u8) -> bool {
    orders.iter().any(|o| !o.train && o.house == house && o.job == "Smith" && o.sites.iter().any(|x| x == "furnace") && level >= o.level)
}

/// Every control poll: rebalance the fleet's sites and drafts.
pub fn draft(s: &mut Shared) { rebalance(s); }

/// Every 10 s, up to 4 moves: workers off over-cap sites onto sites with room, workers who levelled into a better band
/// (oaks, willows, iron).
fn rebalance(s: &mut Shared) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    { let mut l = LAST.lock(); if l.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) { return; } *l = Some(Instant::now()); }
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
        // the toll wood tiers (maples, yews, magic trees): crewed to their targets, never dealt (wood.rs)
        crate::wood::crews(s, &mut moves);
    }
    if mode != FleetMode::Wood { thieve_squad(s, &mut moves); }
    assign_smith_roles(s);
    if mode != FleetMode::Wood { if TOPS_TO_FURNACE > 0 { flip_idle_tops(s, TOPS_TO_FURNACE); } else { restore_flipped_tops(s); } }
    // everything else: carriers, smiths, cooks (never in the wood process: its roster file
    // still lists the other groups' accounts)
    if mode != FleetMode::Wood {
        // the casket Fishers (Catherby's Big Net, the cosmic talisman: casket.rs). Not in the wood process: its roster file lists the
        // other groups' accounts, and the Charter's Fishers are the nowood process's
        crate::casket::crews(s, &mut moves);
        // the treasury: one Treasurer, drafted from the thief holding the most coins
        if count(s, Job::Treasurer) == 0 && moves < 4 {
            let best = s.roster.iter().filter(|m| m.job == Job::Thief && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online) && !crate::oath::member(s, &m.name))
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
            let best = s.roster.iter().filter(|m| m.job == Job::Thief && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online) && skill_level(s, &m.name, "thieve") >= 46
                && !crate::oath::member(s, &m.name))
                .max_by_key(|m| (skill_level(s, &m.name, "thieve"), m.name.clone())).map(|m| m.name.clone());
            let Some(n) = best else { break };
            if let Some(mm) = member_mut(s, &n) { mm.job = Job::Carrier; mm.site = None; }
            s.event(format!("{n}: thief → Carrier (generic courier: Magic {} first, docs/COURIER.md)", crate::courier::MAGIC_GOAL)); s.save_roster(); moves += 1;
        }
        while count(s, Job::Carrier) > s.fleet.carriers && moves < 4 {
            let Some(n) = s.roster.iter().filter(|m| m.job == Job::Carrier && !m.retired && !crate::courier::special(m)).map(|m| m.name.clone()).min() else { break };
            s.event(format!("{n}: carrier over target ({}) → site work", s.fleet.carriers)); assign_job(s, &n); moves += 1;
        }
        // the lobster courier: one guild Fisher carries the pantry's cooked lobsters to the Steels (courier.rs lobster)
        crate::courier::food::draft(s, &mut moves);
        // the loot runners: one guild Fisher per Edgeville-side pen banks the Steels' loot (courier.rs loot)
        crate::courier::loot::draft(s, &mut moves);
        // the quest-supply producers: a Rimmington Fisher and Cook make the Steels' quest trout (questsupply.rs)
        crate::questsupply::draft(s, &mut moves);
        // the fish desk: the online fishers with the best cooking become cooks, up to the target (user, 2026-11-17)
        if let Some(site) = cook_site() {
            scale_cooks(s, site);
            while cooks_at(s, &site.name) < s.fleet.cook_target && moves < 4 {
                let best = s.roster.iter().filter(|m| m.job == Job::Fisher && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online) && !cook_trainee(s, &m.name))
                    .max_by_key(|m| (s.fleet.stats.get(&m.name).map(|x| x.1[3]).unwrap_or(0), m.name.clone())).map(|m| m.name.clone());
                let Some(n) = best else { break };
                let lvl = s.fleet.stats.get(&n).map(|x| x.0[3]).unwrap_or(1);
                if let Some(mm) = member_mut(s, &n) { mm.job = Job::Cook; mm.site = Some(site.name.clone()); }
                s.event(format!("{n}: fisher → Cook (cooking {lvl}) at the {} fish desk", site.name)); s.save_roster(); moves += 1;
            }
            while cooks_at(s, &site.name) > s.fleet.cook_target && moves < 4 {
                // the lowest cooking level goes back to fishing; never one mid-trade
                let Some(n) = s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && m.site.as_deref() == Some(site.name.as_str()) && s.fleet.cook_desks.get(&m.name).is_none_or(|d| d.current.is_none()))
                    .min_by_key(|m| s.fleet.stats.get(&m.name).map(|x| x.1[3]).unwrap_or(0)).map(|m| m.name.clone()) else { break };
                s.fleet.cook_desks.remove(&n);
                s.event(format!("{n}: cook over target ({}) → site work", s.fleet.cook_target)); assign_job(s, &n); moves += 1;
            }
        }
        // the tiers' desks (the Fishing Guild): a fixed number of Cooks that can cook the catch
        tier_cooks(s, &mut moves);
    }
    let workers: Vec<(String, String)> = s.roster.iter().filter(|m| !m.retired && matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief))
        .filter(|m| s.live.get(&m.name).is_some_and(|l| l.online) && !crate::oath::member(s, &m.name)).filter_map(|m| Some((m.name.clone(), m.site.clone()?))).collect();
    for (name, cur) in workers {
        if moves >= 4 { break; }
        let Some(c) = sites().site(&cur) else { continue };
        // a crew stays (wood.rs, casket.rs fill and shed their own: the level band moved the first casket Fisher back to the guild in a minute)
        if c.assigned() { continue; }
        let Some(b) = best_site(s, &name) else { continue };
        if b.name == cur || (site_load(s, &b.name, &name) >= b.cap && pin_site_with(s, &name, &orders()).as_deref() != Some(b.name.as_str())) { continue; }
        let over = site_load(s, &cur, "") > c.cap;
        // (woodcutters move up a band by Fletching instead: fletch_swaps)
        let both_ore = c.ore.is_some() && b.ore.is_some() && !crate::minetrain::keystone_site(&b);
        let promoted = b.min > c.min && b.skill == c.skill && c.skill != "wc" && !both_ore;
        // a Digger over its ore's share moves to an ore the stock is short of (ore_gaps). Hub Diggers moved too once their ore is in
        // surplus (slice 2, 2026-11-25: the hub's 22 iron Diggers mined iron the Quartermaster held 52 h of while coal gated steel); the
        // trip east takes two boat fares they earn by pickpocketing at Yanille first (Sol Cooper at 8 hp, 2026-11-22)
        let ore_move = if both_ore { ore_move(s, &name, &c, &b) } else { None };
        let order_mv = if ore_move.is_none() { order_move(s, &name, &c, &b) } else { None };
        let shifted = ore_move.is_some() || order_mv.is_some();
        // a site it may no longer be dealt (trained to 85 on a training site; the runite rocks with the keystone ore on hand)
        // (an order-only site, clay, once no open order of its house needs this bot there)
        let stale = !crate::minetrain::deal_ok(s, &name, &c) || (c.order_only && !order_gaps_with(s, &name, &orders()).get(&c.name).is_some_and(|g| *g > 0));
        if !(over || promoted || shifted || stale) { continue; }
        // the bronze smiths live on this mine's dropped copper/tin: keep 10 Diggers here until every smith has 15
        let smithy_mine = sites().smithy.as_ref().is_some_and(|sm| sm.mine == cur);
        let smiths_learning = s.roster.iter().any(|m| m.job == Job::Smith && !m.retired && s.fleet.stats.get(&m.name).is_none_or(|x| x.0[5] < 15));
        if promoted && smithy_mine && smiths_learning && site_load(s, &cur, "") <= 10 { continue; }
        s.event(format!("{name}: rebalance {cur} ({}/{}) → {} ({}/{}){}", site_load(s, &cur, ""), c.cap, b.name, site_load(s, &b.name, ""), b.cap, if promoted { " (level band)" } else { ore_move.or(order_mv).unwrap_or("") }));
        assign_job(s, &name); moves += 1;
        if order_mv.is_some() { order_moved(&name); }
    }
}
/// Why a Digger moves from ore site `c` to ore site `b` (best_site's pick), if it does:
/// - " (ore demand)": its ore is over its share (ore_gaps) and b's is short;
/// - " (ore level)": b's ore is short and needs a level c's doesn't (adamantite: Mining 70). Only a Digger at that level can mine it,
///   so it climbs even off a short ore, and a lower Digger refills its rock by ore demand (slice 4: 29 of the 30 Diggers at 70+ sat on
///   coal, short itself, and the one iron Digger at 70 was the only one "ore demand" would ever send).
fn ore_move(s: &Shared, name: &str, c: &Site, b: &Site) -> Option<&'static str> {
    if c.ore == b.ore || b.hub.is_some() { return None; }
    let gap = ore_gaps(s, name);
    let short = gap.get(&b.ore.unwrap_or(0)).is_some_and(|g| *g >= 100);
    if !short { return None; }
    if gap.get(&c.ore.unwrap_or(0)).is_some_and(|g| *g <= 0) { return Some(" (ore demand)"); }
    (b.min > c.min).then_some(" (ore level)")
}

/// Cooking level to cook a tier's fish (lobster 40, swordfish 45, tuna 30)
const TIER_COOK_MIN: u8 = 45;
/// The tier desks' Cooks (`Site.cooks` each): a Cook under TIER_COOK_MIN goes back to site work; the vacancies are filled with
/// the highest-cooking Cooks of another desk (never one mid-trade) or online Fishers, at TIER_COOK_MIN or more. (Live 2026-11-25:
/// the first draft took the "best cooking" Fishers, all Cooking 1, and ten Cooks stood at the guild range unable to cook.)
/// A bot that can work this tier desk: Cooking for the fish, and the Fishing level the site's door asks (the guild's 68; a Cook that
/// can't enter has no path: live 2026-11-25, ten Cooks of Fishing 6-40 stood at the Lumbridge treasury)
fn can_cook_at(s: &Shared, name: &str, site: &Site) -> bool {
    s.fleet.stats.get(name).is_some_and(|x| x.0[3] >= TIER_COOK_MIN && x.0[1] >= site.min)
}
/// Most Cooks that go back to Fishing at once to train for a tier desk's door (the guild's 68)
const TRAINEES_MAX: usize = 3;
/// The tier desk that is short of qualified Cooks (the guild: Cooking 45 and Fishing 68 for the door)
fn short_tier(s: &Shared) -> Option<&'static Site> {
    sites().sites.iter().filter(|x| x.kind == "fish" && x.cooks > 0 && !x.cook.is_empty() && x.min > 1)
        .find(|x| cooks_at(s, &x.name) < x.cooks && !s.roster.iter().any(|m| m.job == Job::Fisher && !m.retired && can_cook_at(s, &m.name, x)))
}
/// A Fisher that cooks well enough but can't enter the short tier desk yet: it fishes on to the door's level (Rimmington's Cooks
/// are Cooking 90, Fishing 13-49). The Rimmington draft leaves it alone, or it would be drafted straight back.
fn cook_trainee(s: &Shared, name: &str) -> bool {
    short_tier(s).is_some_and(|x| s.fleet.stats.get(name).is_some_and(|v| v.0[3] >= TIER_COOK_MIN && v.0[1] < x.min))
}
/// Short of guild Cooks and with no qualified Fisher to draft: up to TRAINEES_MAX Rimmington Cooks (Cooking 45+, never mid-trade,
/// the best Fishing first) go back to Fishing (single station: a Fisher fishes). At the door's level `tier_cooks` drafts them.
fn train_cooks(s: &mut Shared, moves: &mut usize) {
    let Some(tier) = short_tier(s) else { return };
    let have = s.roster.iter().filter(|m| m.job == Job::Fisher && !m.retired && cook_trainee(s, &m.name)).count();
    let need = (tier.cooks - cooks_at(s, &tier.name)).min(TRAINEES_MAX);
    if have >= need || *moves >= 4 { return; }
    let Some(site) = cook_site() else { return };
    let Some(n) = s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && m.site.as_deref() == Some(site.name.as_str()) && s.live.get(&m.name).is_some_and(|l| l.online)
        && s.fleet.cook_desks.get(&m.name).is_none_or(|d| d.current.is_none()) && s.fleet.stats.get(&m.name).is_some_and(|v| v.0[3] >= TIER_COOK_MIN && v.0[1] < tier.min))
        .max_by_key(|m| (s.fleet.stats.get(&m.name).map_or(0, |v| v.0[1]), m.name.clone())).map(|m| m.name.clone()) else { return };
    s.fleet.cook_desks.remove(&n);
    s.event(format!("{n}: Cook → fish to Fishing {} for the {} desk ({have} of {need} training)", tier.min, tier.name));
    assign_job(s, &n); *moves += 1;
}
fn tier_cooks(s: &mut Shared, moves: &mut usize) {
    train_cooks(s, moves);
    let lvl = |s: &Shared, n: &str| s.fleet.stats.get(n).map_or(1, |x| x.0[3]);
    for site in sites().sites.iter().filter(|x| x.kind == "fish" && x.cooks > 0 && !x.cook.is_empty()) {
        // (never the pantry's owner: it doesn't cook, and its bank is the stock)
        let keeper = if crate::pantry::is_pantry(site) { crate::pantry::owner(s, site) } else { None };
        let weak: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && m.site.as_deref() == Some(site.name.as_str()) && !can_cook_at(s, &m.name, site) && keeper.as_deref() != Some(m.name.as_str())
            && s.live.get(&m.name).is_some_and(|l| l.online) && s.fleet.stats.contains_key(&m.name) && s.fleet.cook_desks.get(&m.name).is_none_or(|d| d.current.is_none())).map(|m| m.name.clone()).collect();
        for n in weak { if *moves >= 4 { return; } s.event(format!("{n}: Cooking {} is under the {} desk's {TIER_COOK_MIN}; → site work", lvl(s, &n), site.name)); assign_job(s, &n); *moves += 1; }
        while cooks_at(s, &site.name) < site.cooks && *moves < 4 {
            let Some(n) = s.roster.iter().filter(|m| !m.retired && s.live.get(&m.name).is_some_and(|l| l.online) && can_cook_at(s, &m.name, site) && can_cross_to(s, &m.name, site)
                && match m.job { Job::Cook => m.site.as_deref() != Some(site.name.as_str()) && s.fleet.cook_desks.get(&m.name).is_none_or(|d| d.current.is_none()), Job::Fisher => true, _ => false })
                .max_by_key(|m| (lvl(s, &m.name), m.name.clone())).map(|m| m.name.clone()) else { break };
            if let Some(mm) = member_mut(s, &n) { mm.job = Job::Cook; mm.site = Some(site.name.clone()); }
            s.event(format!("{n}: → Cook at the {} desk (Cooking {}; {} of {})", site.name, lvl(s, &n), cooks_at(s, &site.name), site.cooks)); s.save_roster(); *moves += 1;
        }
    }
}
/// Cooks assigned to a desk site
fn cooks_at(s: &Shared, site: &str) -> usize { s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && m.site.as_deref() == Some(site)).count() }
/// Once a minute: a full line or loads turned away/dropped since the last check → 2 more cooks (up to cooks_max);
/// 3 calm minutes in a row (empty line, nothing turned away or dropped) → 1 fewer (down to `cooks`). User,
/// 2026-11-17: "make sure we have enough cooks, a line out the door seems to indicate we don't".
fn scale_cooks(s: &mut Shared, site: &Site) {
    // after a hot reload the target is gone (in memory): start from the cooks we have, not the floor (each reload
    // demoted the extra cooks and drafted them back a minute later)
    let have = cooks_at(s, &site.name);
    let f = &mut s.fleet;
    if f.cook_check.is_none() { f.cook_target = f.cook_target.max(have); }
    f.cook_target = f.cook_target.clamp(f.cooks, f.cooks_max.max(f.cooks));
    let lost = f.loads_turned_away + f.fish_dropped;
    let Some((t, last_lost, calm)) = f.cook_check else { f.cook_check = Some((Instant::now(), lost, 0)); return };
    if t.elapsed() < Duration::from_secs(60) { return; }
    let (ready, queued) = (ready_cooks(s, site).len(), line_len(s, site));
    let f = &mut s.fleet;
    let full = ready > 0 && queued >= ready * COOK_LINE;
    let (old, why) = (f.cook_target, if full { "line full" } else { "loads lost" });
    if (full || lost > last_lost) && f.cook_target < f.cooks_max {
        f.cook_target = (f.cook_target + 2).min(f.cooks_max);
        f.cook_check = Some((Instant::now(), lost, 0));
    } else if queued == 0 && lost == last_lost {
        let calm = calm + 1;
        if calm >= 3 && f.cook_target > f.cooks { f.cook_target -= 1; f.cook_check = Some((Instant::now(), lost, 0)); } else { f.cook_check = Some((Instant::now(), lost, calm)); }
    } else { f.cook_check = Some((Instant::now(), lost, 0)); }
    let new = s.fleet.cook_target;
    if new != old { s.event(format!("fish desk: cooks {old} → {new} ({})", if new > old { why } else { "calm 3 min" })); }
}

pub fn status(s: &Shared) -> serde_json::Value {
    let f = &s.fleet;
    let mut jobs: HashMap<String, usize> = HashMap::new();
    let mut by_site: HashMap<String, usize> = HashMap::new();
    let members: Vec<&Member> = s.roster.iter().filter(|m| m.job.is_fleet() && !m.retired).collect();
    for m in &members { *jobs.entry(format!("{:?}", m.job)).or_default() += 1; if let Some(x) = &m.site { *by_site.entry(x.clone()).or_default() += 1; } }
    let online = members.iter().filter(|m| s.live.get(&m.name).is_some_and(|l| l.online)).count();
    let xp: u64 = members.iter().filter_map(|m| f.stats.get(&m.name)).map(|(_, x)| x.iter().map(|v| *v as u64).sum::<u64>()).sum();
    // the gatherers' poison food (food_trip): online Woodcutters/Diggers/Fishers, how many hold GATHER_FOOD
    let gatherers: Vec<_> = members.iter().filter(|m| matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher)).filter_map(|m| s.live.get(&m.name).filter(|l| l.online)).collect();
    let fed = gatherers.iter().filter(|l| food_held(&l.inv) >= GATHER_FOOD).count();
    let bots: Vec<serde_json::Value> = members.iter().map(|m| {
        let l = s.live.get(&m.name);
        let (lv, x) = f.stats.get(&m.name).copied().unwrap_or_default();
        serde_json::json!({ "name": m.name, "job": format!("{:?}", m.job), "site": m.site, "online": l.is_some_and(|l| l.online),
            "state": l.map(|l| l.state.clone()).unwrap_or_default(), "pos": l.and_then(|l| l.pos), "levels": lv, "xp": x, "anvil": m.anvil,
            "inv": l.map(|l| l.inv.clone()).unwrap_or_default(), "worn": l.map(|l| l.worn.clone()).unwrap_or_default(), "fails": l.map(|l| l.fails).unwrap_or(0), "last_error": l.map(|l| l.last_error.clone()).unwrap_or_default(),
            "hp": l.map(|l| [l.hp.0, l.hp.1]).unwrap_or_default(), "poisoned": l.is_some_and(|l| l.poison > 0), "poison_due": l.map(|l| l.poison).unwrap_or(0),
            "xp_total": l.map(|l| l.xp_total).unwrap_or(0), "xp_combat": l.map(|l| l.xp_combat).unwrap_or(0) })
    }).collect();
    let carriers: HashMap<String, crate::courier::Row> = { let r = crate::courier::rows(); members.iter().filter(|m| m.job == Job::Carrier).map(|m| (m.name.clone(), r.get(&m.name).cloned().unwrap_or_default())).collect() };
    crate::armour_flow::observe_all(s, furnace_bars(s));
    let armour_flow = crate::armour_flow::status();
    serde_json::json!({ "members": members.len(), "online": online, "jobs": jobs, "sites": by_site,
        "target": { "size": f.size },
        "qm": { "stock": sites().trades.iter().map(|t| (t.name.clone(), f.stock.get(&t.cert).copied().unwrap_or(0))).collect::<HashMap<_, _>>(),
                "ore_in": sites().trades.iter().map(|t| (t.name.clone(), f.ore_in.get(&t.cert).copied().unwrap_or(0))).collect::<HashMap<_, _>>(),
                "bars": bars_by_name(s) },
        "gather_xp_total": xp, "deaths": f.deaths, "bots": bots,
        "desks": { "qm_iron": crate::desk::status(s, &qm_iron_desk()), "qm_in": crate::desk::status(s, &qm_in_desk()), "coin_in": crate::desk::status(s, &coin_in_desk()), "coin_out": crate::desk::status(s, &coin_out_desk()), "bar_out": crate::desk::status(s, &bar_out_desk()), "bar_note": crate::desk::status(s, &bar_note_desk()), "bar_anvil": crate::desk::status(s, &crate::supply::anvil_bar_desk()), "cook_food": crate::desk::status(s, &cook_food_desk()) },
        "carriers": carriers,
        "armour_flow": armour_flow,
        "stock": crate::stock::status(s),
        "toll_pile": crate::tollpile::status(s),
        "fletching": fletch_status(s),
        "wood": crate::wood::status(s),
        "casket": crate::casket::status(s),
        "gather_food": { "fed": fed, "online": gatherers.len(), "trips": food_trips() },
        "carriers_target": f.carriers,
        "treasury": treasurer(s).map(|t| coins_of(s, &t)), "coin_need": f.coin_need.clone(), "bar_need": f.bar_need.clone(), "bar_carry": f.bar_carry.clone(), "bar_keeper": bar_keeper(s), "bar_dry": f.bar_dry.keys().collect::<Vec<_>>(),
        "pantry": sites().sites.iter().find(|x| crate::pantry::is_pantry(x)).map(|d| crate::pantry::status(s, d)),
        "food": crate::courier::food::status(),
        "quest_supply": crate::questsupply::status(),
        "loot_runners": crate::courier::loot::status(),
        "fish_desk": { "cooks": f.cook_target, "cooks_min": f.cooks, "cooks_max": f.cooks_max, "fish_in": f.fish_in, "fish_dropped": f.fish_dropped, "loads_turned_away": f.loads_turned_away,
            "line": f.fish_line.len(), "serving": f.cook_desks.iter().filter_map(|(k, d)| Some((k.clone(), d.current.clone()?))).collect::<HashMap<_, _>>() } })
}

// ---------------------------------------------------------------- planning
pub type Routes = HashMap<String, Route>;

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

/// Web walking's refusal of this trip, if it already gave one (no safe path, no path): None while it renders or when ready
pub(crate) fn refused(w: &World, goal: &Goal) -> Option<String> {
    match ww(w, goal) { Some(Lookup::Failed(why)) => Some(why), _ => None }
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

/// The thieves' one shared mark: of `near` (nid, distance from the site center) the nearest not barred (BAD_NPCS, within
/// BAD_NPC_FOR); when every one is barred, the one barred longest ago (it may have wandered back out; a still-unreachable one
/// times out once and is barred afresh, and the next oldest follows) instead of none.
fn thief_mark(near: &[(u16, i32)], bars: &[(u16, Instant)]) -> Option<u16> {
    let age = |nid: u16| bars.iter().filter(|(n, _)| *n == nid).map(|(_, t)| t.elapsed()).min().filter(|a| *a < BAD_NPC_FOR);
    near.iter().filter(|(n, _)| age(*n).is_none()).min_by_key(|(n, d)| (*d, *n)).map(|(n, _)| *n)
        .or_else(|| near.iter().max_by_key(|(n, _)| (age(*n), std::cmp::Reverse(*n))).map(|(n, _)| *n))
}

/// The mark of the Thief in crew slot `slot` at a site of `marks` marks: one mark (marks 1) is the whole crew's `thief_mark`; with
/// more, the nearest `marks` unbarred ones are shared round-robin by slot (two farmers, two marks, ~8 pickers each). All barred:
/// the oldest bar, as `thief_mark`. Bars are per npc, so each site's marks have their own.
fn site_mark(near: &[(u16, i32)], bars: &[(u16, Instant)], slot: usize, marks: usize) -> Option<u16> {
    if marks <= 1 { return thief_mark(near, bars); }
    let barred = |nid: u16| bars.iter().any(|(n, t)| *n == nid && t.elapsed() < BAD_NPC_FOR);
    let mut ok: Vec<(i32, u16)> = near.iter().filter(|(n, _)| !barred(*n)).map(|(n, d)| (*d, *n)).collect();
    ok.sort();
    ok.truncate(marks);
    if ok.is_empty() { return thief_mark(near, bars); }
    Some(ok[slot % ok.len()].1)
}
/// Can this bot walk onto the pile's tile (doors as booted)? A death pile behind a fence timed out 80 takes in 30 min at the farm
/// (2026-12-16: 3244,3244 from 3244,3243); without map data: yes.
fn pile_walkable(w: &World, x: i32, z: i32) -> bool {
    match (w.pos(), crate::webwalk::service::Service::get()) {
        (Some(p), Some(svc)) if p.2 == 0 => crate::webwalk::pathfinder::tile_reachable(&svc.graph().map, 0, (p.0, p.1), (x, z)),
        _ => true,
    }
}
/// A squad site's Thieves keep to marks within this many tiles of the site's centre: a mark further out (a third Farmer 36 tiles away)
/// pulled the Thief past the 25-tile leash and the plan walked it back to the centre (2026-12-16: 6% of the crew's snapshots).
const FARM_LEASH: i32 = 22;
/// the marks of a squad site as (nid, distance from the centre, can this Thief walk to it: doors as booted, shut)
fn farm_cands(w: &World, near: &[(u16, i32)]) -> Vec<(u16, i32, bool)> {
    let me = w.pos();
    let svc = crate::webwalk::service::Service::get();
    near.iter().map(|(nid, d)| {
        let walk = match (me, svc, w.npcs.list.iter().find(|n| n.nid == *nid)) {
            (Some(p), Some(svc), Some(n)) if p.2 == 0 => crate::webwalk::pathfinder::entity_reachable(&svc.graph().map, 0, (p.0, p.1), (n.x, n.z)),
            _ => true,
        };
        (*nid, *d, walk)
    }).collect()
}
/// The mark of a squad Thief: `site_mark` over the candidates within the leash that it can walk to. None: nothing to pick from here
/// (it walks back to the centre, which is where the marks are).
fn farm_mark(cands: &[(u16, i32, bool)], bars: &[(u16, Instant)], slot: usize, marks: usize) -> Option<u16> {
    let ok: Vec<(u16, i32)> = cands.iter().filter(|(_, d, walk)| *walk && *d <= FARM_LEASH).map(|(n, d, _)| (*n, *d)).collect();
    site_mark(&ok, bars, slot, marks)
}
/// The nearest mark within the leash that is NOT walkable from here (behind a door): the Thief web walks to it
fn farm_follow(cands: &[(u16, i32, bool)]) -> Option<u16> {
    cands.iter().filter(|(_, d, walk)| !*walk && *d <= FARM_LEASH).min_by_key(|(n, d, _)| (*d, *n)).map(|(n, _, _)| *n)
}
/// the Thief's place in its site's crew: its index among the site's members by name (stable while the crew is)
fn crew_slot(s: &Shared, site: &str, name: &str) -> usize {
    let mut v: Vec<&str> = s.roster.iter().filter(|m| m.site.as_deref() == Some(site) && !m.retired && m.job == Job::Thief).map(|m| m.name.as_str()).collect();
    v.sort();
    v.iter().position(|n| *n == name).unwrap_or(0)
}

/// ground coin stacks a thief failed to take: (x, z, when)
static BAD_TAKES: Mutex<Vec<(i32, i32, Instant)>> = Mutex::new(Vec::new());
/// npcs a thief timed out on (walked into a building with a shut door, out of reach): every thief skips them for
/// BAD_NPC_FOR, then tries again (they wander back out)
static BAD_NPCS: Mutex<Vec<(u16, Instant)>> = Mutex::new(Vec::new());
/// bar a pickpocket mark we couldn't reach (any job: the rc pod's bots fail outside the fleet's handler)
pub(crate) fn bar_mark(nid: u16) { let mut b = BAD_NPCS.lock(); b.retain(|e| e.1.elapsed() < BAD_NPC_FOR); b.push((nid, Instant::now())); }
/// was `nid` barred (BAD_NPCS) after `since`? A click already running on it ends early (exec OpNpcId)
pub(crate) fn barred_since(nid: u16, since: Instant) -> bool { bars_after(&BAD_NPCS.lock(), nid, since) }
fn bars_after(bars: &[(u16, Instant)], nid: u16, since: Instant) -> bool { bars.iter().any(|(n, t)| *n == nid && *t > since) }
const BAD_NPC_FOR: Duration = Duration::from_secs(600); // 90 s retried an unreachable mark every 30 s till the 12th failure relogged (Fen Beryl, 2026-11-26)
/// goal keys ("0,2596,3105~3") a Travel failed on with "no safe path": earn_fare skips them for 10 min instead of
/// retrying until the 12th failure relogs (Wyn Dyer at Yanille, 2026-11-22)
static BAD_GOALS: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
const BAD_GOAL_FOR: Duration = Duration::from_secs(600);

/// Danger exposure (nav.rs risk: tiles in reach × hostile spawns) above which a bot banks what it carries first.
/// Median route 74; Lumbridge → Draynor bank 300.
const RISKY_TRIP: i32 = 120;
/// F2P-side banks the fleet can reach (booths from the maps; Al Kharid is behind the toll gate)
/// plus the western hub's two (Ardougne south, Yanille): a Thief or Digger stranded west of White Wolf Mountain with
/// loot to bank held "no route toward a bank" (every east bank is exposed 332 > 330 from there, 2026-11-22: Finn Thatch)
pub(crate) const BANKS: [(u16, i32, i32); 9] = [(2213, 2947, 3367), (2213, 3011, 3354), (2213, 3091, 3243), (2213, 3095, 3489), (2213, 3186, 3436), (2213, 3252, 3419),
    (2213, 2656, 3283), (2213, 2614, 3094), (2213, 2724, 3494)];

thread_local! {
    /// set by `plan` for a member sworn to the Unbanked's oath (oath.rs): no plan of its banks
    static NO_BANK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn has_bankables(w: &World) -> bool { w.inv.slots.iter().flatten().any(|(o, _)| !KEEP.contains(o) || *o == COINS) }

/// The cheapest bank to reach (by nav cost), then deposit everything but the tools (coins too: they'd drop on a death
/// next to valuable tools)
fn bank_first(rt: &Routes, w: &World) -> Option<Vec<Action>> {
    // a sworn Unbanked (oath.rs) carries what it owns onto the risky road
    if NO_BANK.with(|c| c.get()) { return None; }
    let b =match nearest_bank(rt, w)? { Ok(b) => b, Err(trip) => return Some(trip) };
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
pub(crate) fn deposit_junk(w: &World) -> Vec<BankOp> {
    let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !KEEP.contains(o)).collect();
    v.sort(); v.dedup();
    v.into_iter().map(BankOp::DepositAll).collect()
}

fn has_notes(w: &World) -> bool { qm_trades().iter().any(|c| w.has(*c)) }

/// Per-session planner state: failures in a row, and the gather loop's own state (task::gather)
#[derive(Default)]
pub struct Rot { pub fails: u32, pub gather: gather::State, pub farm: crate::task::farming::State }

pub fn plan(m: &Member, w: &World, rt: &Routes, rot: &mut Rot, sh: &Arc<Mutex<Shared>>) -> Vec<Action> {
    let sworn = crate::oath::sworn(&sh.lock(), &m.name);
    // (tokio tasks share worker threads: the flag lives only for this plan, reset on every return)
    struct Reset;
    impl Drop for Reset { fn drop(&mut self) { NO_BANK.with(|c| c.set(false)); } }
    NO_BANK.with(|c| c.set(sworn));
    let _reset = Reset;
    // under the Dwarven Mine trapdoor (a pickaxe trip): buy, then up the ladder. Before recovery, which would take the
    // mine for a teleport
    if in_dwarf_mine(w) { return dwarf_plan(m, w); }
    let s = sites();
    let region = w.region();
    if region == Region::TutorialIsland {
        return vec![Action::AcceptDesign, Action::OpNpc { op: 1, ntype: NPC_GUIDE, until: Cond::NotRegion(Region::TutorialIsland), timeout: 30 }];
    }
    // teleported (a failed random event, docs/RECOVERY.md): upstairs, a cellar, Karamja. Web walking plans from
    // anywhere (stairs, ladders, boats), so the job's own trip brings it back; only the random-event stages (maze,
    // mime) are left to events.rs. Without webwalk data: the old recovery hops.
    if crate::webwalk::service::Service::get().is_none() {
        match crate::recovery::plan(m, w, rt) {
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
        let mut s = sh.lock();
        // our own work site out of reach: mark it and take another site rather than hold
        // unreachable for everyone only if even Lumbridge (with the boat fares) has no safe chain there; otherwise it's
        // where this bot stands (it holds and calls for help). 2026-11-17: one stray bot per site marked fishing,
        // the copper mine and every oak/willow site unreachable and the fleet reassigned itself away from them.
        let from_spawn = || {
            let Some(st) = m.site.as_deref().and_then(|n| sites().site(n)) else { return true };
            let mut probe = World::default(); probe.me.pos = Some((sites().spawn[0], sites().spawn[1], 0)); probe.inv.slots = vec![Some((COINS, 1000))];
            // (with the site's level: the Mining Guild's ladder takes Mining 60, and a level-1 probe found no way in)
            if st.skill == "mine" { probe.stats.insert(STAT_MINING, (0, st.min.max(1))); }
            match ww(&probe, &Goal::near(0, st.center[0], st.center[1], 10)) {
                Some(l) => !matches!(l, Lookup::Failed(_)),
                None => crate::nav::plan_trip(rt, &probe, (st.center[0], st.center[1]), 10).is_some(),
            }
        };
        let worker = matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief) && m.site.as_deref() == Some(what);
        if worker && !from_spawn() {
            let what = m.site.as_deref().unwrap_or(what);
            let first = !site_unreachable(what);
            { let mut u = UNREACHABLE.lock(); u.retain(|(_, t)| t.elapsed() < Duration::from_secs(3600)); if first { u.push((what.to_string(), Instant::now())); } }
            if first { s.event(format!("fleet: site {what} has no safe road from here; skipped for an hour")); }
            assign_job(&mut s, &m.name);
            return vec![];
        }
        s.live.entry(m.name.clone()).or_default().state = format!("HELP: no route toward {what}");
        // (which of coins / a blocked transport / levels broke the route: Cooks held east of the mountain with the fares, 2026-12-01)
        let why = format!("no route toward {what} [coins {}, fishing {}, avoided transports {:?}, fishing mode {}]", w.inv.count(COINS), w.level(STAT_FISHING), crate::travel::avoid().transports, crate::pantry::fishing(&m.name));
        if let Some(e) = crate::nav::help(&m.name, w.pos(), &why) { s.event(e); }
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
            let idle = crate::desk::current(sh, &qm_iron_desk()).is_none() && crate::desk::current(sh, &qm_in_desk()).is_none() && !in_trade(w);
            if idle && w.inv.slots.iter().flatten().any(|(o, _)| !qm_trades().contains(o)) {
                let mut junk: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !qm_trades().contains(o)).collect();
                junk.sort(); junk.dedup();
                return vec![Action::BankOps { booth: sites().booth(), ops: junk.into_iter().map(BankOp::DepositAll).collect(), timeout: 60 }];
            }
            vec![]
        }
        Job::Thief => {
            // Pickpocket men/women by the Lumbridge respawn: 8 xp + 3 coins at ~70% at level 1. A failure costs 1 HP
            // and an 8-tick stun; at 10 HP a thief dies about once a minute, and the respawn next door is the heal
            // (user's choice, 2026-11-17). A death keeps 1 coin (death.rs2 keeps 1 unit of the 3 priciest items), the
            // rest drops where we fell: pick our coins back up first.
            let Some(site) = m.site.as_deref().and_then(|n| s.site(n)) else { return vec![] };
            let c = (site.center[0], site.center[1]);
            // a stack we failed to take (behind a wall, someone else's) is skipped for 10 minutes
            let skip = |x: i32, z: i32| BAD_TAKES.lock().iter().any(|(bx, bz, t)| *bx == x && *bz == z && t.elapsed() < Duration::from_secs(600));
            if let Some((x, z, o, _)) = w.objs.iter().flat_map(|((x, z), v)| v.iter().filter(|(o, _)| *o == COINS).map(move |(o, n)| (*x, *z, *o, *n)))
                .filter(|(x, z, _, _)| w.dist(*x, *z) <= 30 && !skip(*x, *z) && pile_walkable(w, *x, *z)).min_by_key(|(x, z, _, _)| w.dist(*x, *z)) {
                return vec![Action::TakeObj { x, z, obj: o, timeout: 20 }];
            }
            // nothing but coins on a thief (user, 2026-11-17): bank everything else first. Tools stay in the bank for a
            // later job instead of dropping on the next death-heal.
            let other: Vec<u16> = { let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != COINS).collect(); v.sort(); v.dedup(); v };
            // A sworn Unbanked (oath.rs) never banks: what isn't coin is dropped where it stands, and the coins stay in
            // its purse until it falls (user, 2026-11-27).
            if !other.is_empty() && sworn { return vec![Action::Drop { keep: vec![COINS] }]; }
            if !other.is_empty() {
                let b = match nearest_bank(rt, w) { Some(Ok(b)) => b, Some(Err(trip)) => return trip, None => return lost("a bank") };
                return vec![Action::BankOps { booth: b, ops: other.into_iter().map(BankOp::DepositAll).collect(), timeout: 60 }];
            }
            // west of White Wolf Mountain without the boat fares the site is out of reach (exposed 332 > 330): thieve the
            // western marks (earn_fare) until the fares are in the purse, then the walk crosses by boat (2026-11-22: Pip Delver)
            if west_without_fares(w) { if let Some(v) = earn_fare(w, rt) { return v; } }
            // a far site's Thief with a batch walks to the Treasurer at the Lumbridge spot (an empty plan there: the coin desk runs);
            // without the batch it walks back (after a death the respawn is at Lumbridge: the same walk)
            if hand_in_trip(site, w.inv.count(COINS)) {
                if let Some(t) = treasury_spot() { if let Some(v) = go(rt, w, t, &cands(LUMBRIDGE_SITE, &["spawn", "tower"]), 3) { return v; } }
            }
            let Some(v) = go(rt, w, c, &cands(&site.name, &["spawn", "tower"]), 3) else { return lost(&site.name) };
            if !v.is_empty() && w.dist(c.0, c.1) > 25 { return v; }
            // one mark for the whole crew (user, 2026-11-17: preferred): the person nearest the site center, minus any
            // that walked out of reach (indoors behind a shut door: BAD_NPCS)
            // (all of them barred, which one shared bar per failed click makes likely for 72 thieves: the oldest bar is retried
            // rather than the whole crew standing at the center for ten minutes, 64% "thinking", 2026-12-11)
            let bars: Vec<(u16, Instant)> = BAD_NPCS.lock().clone();
            let near: Vec<(u16, i32)> = w.npcs.list.iter().filter(|n| site.npcs.contains(&n.ntype) && w.dist(n.x, n.z) <= 25)
                .map(|n| (n.nid, (n.x - c.0).abs().max((n.z - c.1).abs()))).collect();
            let slot = if site.marks() > 1 { crew_slot(&sh.lock(), &site.name, &m.name) } else { 0 };
            // a squad site's marks roam a field behind fences and doors (the farm: a Farmer penned in the coop, the yard centre behind a
            // gate): only a mark this Thief can walk to counts, within the leash; none: back to the site's centre (2026-12-16)
            if site.squad.is_some() {
                let cands = farm_cands(w, &near);
                return match farm_mark(&cands, &bars, slot, site.marks()) {
                    Some(nid) => vec![Action::OpNpcId { op: 3, nid, timeout: 30, until: Cond::Any(vec![Cond::Msg("You pick"), Cond::Msg("they're dead")]) }],
                    // a mark within the leash behind a door or gate (the Farmer wandered into the yard through the gate): web walk to it,
                    // which opens the door; once beside it the walk check passes (2026-12-16: the crew stood "thinking" at the centre)
                    None => match farm_follow(&cands).and_then(|nid| w.npcs.list.iter().find(|n| n.nid == nid)).map(|n| Goal::near(0, n.x, n.z, 1)) {
                        Some(goal) if refused(w, &goal).is_none() => vec![Action::Travel(goal)],
                        _ if !v.is_empty() => v,
                        _ => vec![Action::WalkNear(c.0, c.1, 3)],
                    },
                };
            }
            let mark = site_mark(&near, &bars, slot, site.marks());
            // Done only on a pick (or a dead mark). A fail stuns for 8 ticks, during which the server drops op3
            // without a word (pickpocket.rs2: `%stunned > map_clock` → return); the action re-clicks every 3 s and
            // gets through once the stun is over. 2026-11-17: ending on "You fail" made the next click land in the
            // stun and time out (~190 timeouts/min over 60 thieves).
            match mark {
                Some(nid) => vec![Action::OpNpcId { op: 3, nid, timeout: 30,
                    until: Cond::Any(vec![Cond::Msg("You pick"), Cond::Msg("they're dead")]) }],
                None => vec![Action::WalkNear(c.0, c.1, 3)],
            }
        }
        Job::Smith => smith_plan(m, w, rt, rot, sh).unwrap_or_else(|| lost("the smithy")),
        Job::Cutler => cutler_plan(w, sh),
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
            let (st, desk) = { let s = sh.lock(); (cook_station(&s, &m.name), desk_site_of(&s, &m.name)) };
            let (Some(st), Some(desk)) = (st, desk) else { return vec![] };
            let [id, x, z] = st;
            // a desk west of White Wolf Mountain (the guild) takes two boat fares: a Cook without them earns them first, like a
            // Fisher dealt there (live 2026-11-25: 10 coinless Cooks stood at Lumbridge, "no route toward the fish desk")
            if west_side(desk.center[0]) && w.pos().is_some_and(|p| !west_side(p.0) && p.1 < 6400 && p.2 == 0) && w.inv.count(COINS) < 2 * BOAT_FARE + 10 {
                // the treasury pays it (10 Cooks pickpocketing the same few marks took 15+ min); pickpocket only if it can't
                if let Some(v) = want_coins(m, w, rt, sh, 2 * BOAT_FARE + 10) { return v; }
                sh.lock().live.entry(m.name.clone()).or_default().state = "earning the boat fare".into();
                return earn_fare(w, rt).unwrap_or_default();
            }
            // the pantry's owner (the guild; pantry.rs) stands at the booth and never cooks: think runs it there
            let pantry = crate::pantry::is_pantry(desk);
            if pantry && crate::pantry::owner(&sh.lock(), desk).as_deref() == Some(m.name.as_str()) {
                let Some(v) = go(rt, w, crate::pantry::stand(desk), &[], 1) else { return lost("the pantry") };
                return v;
            }
            // a pantry Cook while the pantry is short of raw fish fishes at the guild like a Fisher (user, 2026-11-25: "Until the system
            // is saturated I don't think the chefs will have enough to cook, can they fish instead?"); it keeps Job::Cook (pantry::fishing)
            if pantry && crate::pantry::fishing(&m.name) {
                let mut f = m.clone(); f.job = Job::Fisher;
                return plan(&f, w, rt, rot, sh);
            }
            if let Some(raw) = desk.raw_ids().iter().copied().find(|o| w.has(*o)) {
                let Some(v) = go(rt, w, (x, z), &[], 3) else { return lost("a range") };
                if !v.is_empty() { return v; }
                return vec![Action::UseOnLoc { id: id as u16, x, z, obj: raw, until: Cond::CountBelow(raw, w.inv.count(raw)), timeout: 20 }];
            }
            // a cook carries nothing but what it's cooking: the food goes on the floor as it cooks (think), anything
            // else is dropped here (a net and coins kept made 27-fish loads not fit: 540 fish dropped in 13 min)
            // (coins stay: the boat fares were dropped on the spot by a Cook that had just been paid them, 2026-11-25)
            // (a pantry Cook keeps its note stacks: pantry.rs)
            let held: Vec<u16> = desk.held_ids().into_iter().chain(if pantry { desk.raw_ids().iter().chain(&desk.cooked).map(|o| crate::pantry::note(*o)).collect() } else { vec![] }).collect();
            if w.inv.slots.iter().flatten().any(|(o, _)| !held.contains(o) && *o != COINS) { return vec![Action::Drop { keep: held.iter().copied().chain([COINS]).collect() }]; }
            // a pantry Cook (pantry.rs): drops the burnt; a cooked note stack goes to the owner (think says `wts lobster <n>`); else one
            // bank visit at the booth deposits its raw notes and cooked fish and draws a pack (and the cooked fish as notes at
            // COOK_HANDIN); with nothing to draw, to the booth, where think asks the owner for a raw stack
            if pantry {
                if w.inv.slots.iter().flatten().any(|(o, _)| desk.burnt.contains(o)) { return vec![Action::Drop { keep: w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !desk.burnt.contains(o)).collect() }]; }
                let st = crate::pantry::stand(desk);
                if !crate::pantry::has_stack(w, desk, true) {
                    if let Some(ops) = crate::pantry::cook_bank_ops(w, desk) {
                        let Some(v) = go(rt, w, st, &[], 2) else { return lost("the guild bank") };
                        if !v.is_empty() { return v; }
                        return vec![Action::BankOps { booth: crate::pantry::booth(desk), ops, timeout: 60 }];
                    }
                }
                let Some(v) = go(rt, w, st, &[], 3) else { return lost("the pantry") };
                return v;
            }
            // idle: on the range's approach tile (the line starts beside it)
            let idle = desk.cook_idle.map(|t| (t[0], t[1])).unwrap_or((x, z));
            if in_room(desk, w.pos()) { return if w.dist(idle.0, idle.1) > 0 { vec![Action::WalkTo(idle.0, idle.1)] } else { vec![] }; }
            let Some(v) = go(rt, w, wait_tile(desk).unwrap_or(idle), &[], 1) else { return lost("the fish desk") };
            // at the door (cook_wait is the fishers' arrival tile, outside the room): in to the idle tile. The server paths
            // the click through the north door and down the x 2968 corridor. An empty plan here left 3 cooks "thinking"
            // at 2968,3218 for 30+ min, never in the room and so never at the desk (2026-11-17)
            if v.is_empty() { return vec![Action::WalkTo(idle.0, idle.1)]; }
            v
        }
        Job::Woodcutter | Job::Digger | Job::Fisher => {
            // the Greenwardens' Ranged trainer (ranger.rs) plans for itself: bank, Fred's chickens, the arrows back
            if m.job == Job::Woodcutter && crate::ranger::is(&m.name) { return crate::ranger::plan(&m.name, w, rt); }
            // a pilot's daily combat shift (farm.rs; Fishers and Diggers): food, kit, the pen; after it, the kit and leftovers to the bank
            // (a Digger's food: its own bank, else the cooks' desk; never the guild pantry, whose door wants Fishing 68)
            if crate::farm::shift_job(m.job) {
                let pantry = m.site.as_deref().and_then(|n| s.site(n)).and_then(|x| x.desk.as_deref().and_then(|n| s.site(n)).or(Some(x))).filter(|x| m.job == Job::Fisher && crate::pantry::is_pantry(x));
                if let Some(v) = crate::farm::shift_plan(&m.name, w, rt, pantry) { return v; }
            }
            let Some(site) = m.site.as_deref().and_then(|n| s.site(n)) else { return vec![] };
            let c = (site.center[0], site.center[1]);
            if under_level(m, w, site, sh) { return vec![]; }
            // the great migration (user, 2026-11-17): a western (hub) site is two boats away; short of the fares on
            // the mainland, earn them first by pickpocketing at Lumbridge (~25 picks)
            // (the guild has no `hub` key but sits west too: 29 coinless Fishers held at Lumbridge, "no route toward the guild bank", 2026-11-30)
            if (site.hub.is_some() || west_side(c.0)) && w.pos().is_some_and(|p| p.0 >= 2970 && p.1 < 6400) && w.inv.count(COINS) < 2 * BOAT_FARE + 10 {
                // (earn_fare None = no mark we can reach: hold, never fall through to the gather trip over the mountain)
                // the treasury first (a Fisher back from its combat shift with ~12 coins pickpocketed 12-39 in 4 h among 40 Thieves:
                // 9 of 43 stood at Lumbridge with no Fishing xp, 2026-12-15); only a treasury that can't pay sends it to earn_fare
                let cook = crate::pantry::fishing(&m.name);
                let ask = want_coins(m, w, rt, sh, fare_ask(cook));
                match fare_way(cook, ask.is_some()) {
                    FareWay::Treasury => return ask.unwrap_or_default(),
                    FareWay::Hold => return vec![], // a Cook waits for the treasury
                    FareWay::Earn => {
                        sh.lock().live.entry(m.name.clone()).or_default().state = "earning the boat fare".into();
                        return earn_fare(w, rt).unwrap_or_default();
                    }
                }
            }
            // and back: a western bot dealt an eastern site (a level reassignment) without the fares can't cross White
            // Wolf Mountain safely, so web walking refuses the trip; earn them at Yanille first. (Not gated on reachable():
            // once the failed lookup's cache expires it reads Pending, i.e. reachable, and the doomed trip ran again.)
            // (a tree tier too: its "centre" is the spawn, so Yanille woodcutters stranded there with 18 coins failed 420
            // trips to the knife desk and the trees, 2026-11-21)
            if site.hub.is_none() && c.0 >= 2970 && w.pos().is_some_and(|p| p.0 < 2850 && p.1 < 6400) && w.inv.count(COINS) < 2 * BOAT_FARE + 10 {
                sh.lock().live.entry(m.name.clone()).or_default().state = "earning the boat fare".into();
                return earn_fare(w, rt).unwrap_or_default();
            }
            if m.job == Job::Fisher { if let Some(v) = crate::casket::prep(w, &site) { return v; } }
            if let Some(v) = retool(m, rt, w, sh, &site) { return v; }
            // the Greenwardens' farm run (task::farming): when its crops are due the Woodcutter leaves the trees, works its
            // Falador patches and comes back. Off unless control fleet.farming is true: bots/data/farming.json carries the Farming
            // content's ids, so the switch goes on only after that content is live and gen-farming.py was rerun on it
            // (stat 19 alone isn't proof: it comes with stats-18-19, which can land first)
            if m.job == Job::Woodcutter && farming_on() && w.stats.contains_key(&crate::task::farming::STAT_FARMING) {
                if let Some(v) = farm_cycle(m, w, rot, sh) { return v; }
            }
            // a casket Fisher (Catherby's Big Net): open what it caught, bank the talisman (casket.rs)
            if m.job == Job::Fisher { if let Some(v) = crate::casket::step(m, w, rt, &site, sh) { return v; } }
            if m.job == Job::Woodcutter {
                if let Some(v) = headless_step(w, rt) { return v; }
                if let Some(v) = knife_trip(m, w, &site, sh) { return v; }
                // shafts stack, but a death drops them: bank them now and then
                if w.inv.count(ARROW_SHAFT) >= SHAFT_BANK {
                    match nearest_bank(rt, w) { Some(Ok(b)) => return vec![Action::BankOps { booth: b, ops: vec![BankOp::DepositAll(ARROW_SHAFT)], timeout: 60 }], Some(Err(trip)) => return trip, None => {} }
                }
                // a toll tier (maples, yews, magic trees; wood.rs): the Bowyer's work, the load to the bank, the boats west
                if let Some(v) = crate::wood::toll_step(m, w, rt, rot, &site, sh) { return v; }
            }
            // a better pickaxe (user, 2026-11-17; the book's tool order, 2026-11-22): a Digger whose level allows one buys it from
            // Nurmof (every site: the western hub's Diggers had kept bronze, travel goes by web walking now)
            if m.job == Job::Digger {
                if let Some(v) = pickaxe_trip(m, w, rt, rot, sh) { return v; }
            }
            // the faster tool is in the pack: bank the tiers it made junk (one op per think)
            if let Some(v) = stale_tools_trip(m, w, rt) { return v; }
            // the Ardougne hub: report our banked iron; while a courier collects at our haul bank, hand it all over as notes
            // (courier.rs shipments, user 2026-11-20)
            if m.job == Job::Digger && site.hub.is_some() && site.haul_bank.is_some_and(|b| (b[0] as u16, b[1], b[2]) == crate::courier::PICKUP_BOOTH) {
                if w.bank_seen { crate::courier::report_hub_iron(&m.name, w.bank.count(IRON) + w.inv.count(CERT_IRON)); }
                let courier = { let s = sh.lock(); crate::courier::collecting(&s) };
                if courier.is_some() && (w.has(CERT_IRON) || (w.bank_seen && w.bank.count(IRON) > 0)) {
                    let (px, pz) = crate::courier::PICKUP;
                    if w.has(CERT_IRON) {
                        let Some(v) = go(rt, w, (px, pz), &[], 3) else { return lost("the iron pickup") };
                        return v; // at the pickup: think hands the notes over (at_desk)
                    }
                    let b = crate::courier::PICKUP_BOOTH;
                    let Some(v) = go(rt, w, (b.1, b.2 + 1), &[], 3) else { return lost("the iron pickup") };
                    if !v.is_empty() { return v; }
                    let mut kinds: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !PICKAXES.contains(o) && *o != CERT_IRON && !is_food(*o)).collect();
                    kinds.sort(); kinds.dedup();
                    let mut ops: Vec<BankOp> = kinds.into_iter().map(BankOp::DepositAll).collect();
                    ops.push(BankOp::Withdraw { obj: IRON, got: CERT_IRON, noted: true, min: 1 });
                    return vec![Action::BankOps { booth: b, ops, timeout: 60 }];
                }
            }
            // an iron Digger banks its own ore (user 2026-11-17)
            // (Rimmington's ore is dropped, not banked, while the Quartermaster holds an iron surplus: iron_surplus_drops)
            let surplus = { let s = sh.lock(); iron_surplus_drops(&site.name, s.fleet.stock_of(CERT_IRON)) };
            if m.job == Job::Digger && site.haul_bank.is_some() && !surplus {
                if let Some(v) = iron_bank_trip(&site, w, rt) { return v; }
            }
            // a full fisher takes its raw catch to the fish desk (a cook with a short line), else drops it
            let desk = { let s = sh.lock(); desk_site_of(&s, &m.name) };
            // the pantry (the guild; pantry.rs): a full catch goes to the owner at the booth, where think asks it in chat and trades
            if m.job == Job::Fisher {
                if let Some(d) = desk.filter(|d| crate::pantry::is_pantry(d)) {
                    // a raw note stack: to the owner (think says `wts raw lobster <n>`)
                    let st = crate::pantry::stand(d);
                    if crate::pantry::has_stack(w, d, false) {
                        let Some(v) = go(rt, w, st, &[], 3) else { return lost("the pantry") };
                        return v;
                    }
                    // a full pack: banked by the Fisher itself at the guild booth with its junk (knives, axes, a Rimmington catch: the next
                    // pack is all fish), and once its bank holds FISHER_HANDIN of a kind, that kind comes out as a note stack. (User,
                    // 2026-11-25: "the fisher banks the fish and only trades them over when there are enough")
                    if let Some(ops) = crate::pantry::fisher_bank_ops(w, d, &pantry_junk(w, d, site.tool)) {
                        let Some(v) = go(rt, w, st, &[], 2) else { return lost("the guild bank") };
                        if !v.is_empty() { return v; }
                        // (one line per visit: the stack's progress; bank_seen false reads as an empty bank)
                        let (pk, bk): (u32, u32) = (d.raw_ids().iter().map(|o| w.inv.count(*o)).sum(), d.raw_ids().iter().map(|o| if w.bank_seen { w.bank.count(*o) } else { 0 }).sum());
                        sh.lock().event(format!("{}: PANTRY bank visit: {pk} raw in, bank {bk} (seen {}), stack at {}{}", m.name, w.bank_seen, crate::pantry::FISHER_HANDIN,
                            if ops.iter().any(|o| matches!(o, BankOp::Withdraw { .. })) { ": withdrawing the stack" } else { "" }));
                        return vec![Action::BankOps { booth: crate::pantry::booth(d), ops, timeout: 60 }];
                    }
                }
            }
            if m.job == Job::Fisher && w.free_slots() == 0 && desk.is_some_and(|d| !crate::pantry::is_pantry(d) && d.raw_ids().iter().any(|o| w.has(*o))) {
                let desk = desk.unwrap();
                let to = { let s = sh.lock(); if s.fleet.fish_line.iter().any(|n| n == &m.name) || serving(&s, &m.name).is_some() { wait_tile(desk) } else { cook_for(&s, desk) } };
                if to.is_none() && desk.raw.is_empty() { sh.lock().fleet.loads_turned_away += 1; } // line full: dropped below
                if let Some((x, z)) = to {
                    let Some(v) = go(rt, w, (x, z), &[], 3) else { return lost("the fish desk") };
                    if !v.is_empty() { return v; }
                }
            }
            // cooked fish handed back by a cook are dropped while walking (think: drop_food); not a stop here
            // two pieces of food against poison, once (kept, eaten only on a poison)
            if GATHER_FETCH { if let Some(v) = food_trip(&m.name, w, rt, sh) { return v; } }
            // a full pack: a woodcutter fletches the load first (shafts stack; bows are dropped on the next full pack)
            let process = if m.job == Job::Woodcutter { fletch_action(w, &site) } else { None };
            let source = match m.job {
                Job::Fisher => Source::Spot { ntype: site.npc.unwrap_or(0), at: site.spots.iter().map(|p| (p[0], p[1])).collect(), op: site.op },
                _ => {
                    // one Digger per rock (user, 2026-11-17: "one bot per ore, that will save a ton of running around")
                    // (a training site: every rock as it respawns, minetrain.rs)
                    let home = if crate::minetrain::home_rock(&site, m.job) { home_rank(&sh.lock(), &site.name, &m.name).map(|(rank, count)| Home { rank, count }) } else { None };
                    Source::Locs { locs: keys(&site.locs), per: site.cap.div_ceil(site.locs.len().max(1)).max(1), home }
                }
            };
            // a farming Woodcutter keeps its seeds, tools and notes through a full load (task::farming)
            let mut keep = KEEP.to_vec();
            if m.job == Job::Woodcutter { if let Some(d) = crate::task::farming::data() { keep.extend(d.kit()); } }
            // (a toll tier's load is banked by wood::toll_step, never dropped)
            let full = if site.bank_load { Full::Caller } else { Full::Drop { keep, process } };
            let g = Gather { task: match m.job { Job::Woodcutter => "wc", Job::Fisher => "fish", _ => "mine" }, source, full };
            if w.free_slots() == 0 { return run_gather(&g, &m.name, w, rot, sh); }
            // fishers arrive within 10 (the spots are in the water: "walk near center" timed out a few tiles short)
            let arrive = if m.job == Job::Fisher { 10 } else { 3 };
            if !site.spread {
                let Some(v) = go(rt, w, c, &cands(&site.name, &["doric", "spawn", "tower", "gerrant"]), arrive) else { return lost(&site.name) };
                // (a fisher following its spot stands up to ~25 tiles from the centre: don't walk it back; a Digger beside any of the
                // site's rocks is there: the Mining Guild's span 26 tiles, and its home rock 13 from the centre walked it back and forth)
                let there = w.dist(c.0, c.1) <= if m.job == Job::Fisher { 25 } else { 12 } || (m.job == Job::Digger && site.locs.iter().any(|l| w.dist(l[1], l[2]) <= 3));
                if !v.is_empty() && !there { return v; }
            }
            run_gather(&g, &m.name, w, rot, sh)
        }
        _ => vec![],
    }
}

/// A gatherer that stands idle (an empty plan, a back-off) inside a hostile spawn's reach walks to the nearest tile outside
/// it (Wyn Cooper idled at 2916,3335 in the Dark Wizards' Tower's reach and died, 2026-11-23).
fn hold_safe(name: &str, m: &Member, w: &World, exec: &mut Exec, sh: &Arc<Mutex<Shared>>) {
    if !matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher) || w.region() != Region::Surface || in_trade(w) { return; }
    // a combat shift fights inside the pen's reach: stepping out only for farm::tick to walk back in (Finn Turner, Juno Glazer 2026-11-30)
    if crate::farm::on_shift(name) { return; }
    let Some((x, z, 0)) = w.pos() else { return };
    // the nearest clear tile by walking, and a plain click there (the server's path): an escape is never sent through web
    // walking, whose risk cap refused the bot the danger it already stood in (audit F12: Ivo Hewer, 742 relogs, 2026-11-28)
    match crate::nav::escape_tile((x, z), 1, crate::nav::ESCAPE_STEPS) {
        None => {}
        Some(Some((tx, tz))) => {
            sh.lock().event(format!("{name}: holding at {x},{z} inside a hostile spawn's reach; stepping out to {tx},{tz}"));
            exec.set(vec![Action::WalkTo(tx, tz)]);
        }
        Some(None) => {
            // once a minute per bot: nothing to send (a Travel would be refused); the plan's next think may still lead out
            let say = {
                let mut l = ESCAPE_LOGGED.lock();
                let due = l.get(name).is_none_or(|t| t.elapsed() > Duration::from_secs(60));
                if due { l.insert(name.to_string(), Instant::now()); }
                due
            };
            if say { sh.lock().event(format!("{name}: holding at {x},{z} inside a hostile spawn's reach; no clear tile within {} steps", crate::nav::ESCAPE_STEPS)); }
        }
    }
}
/// BACKLOG 25: why a gatherer has no action queued ("thinking" was 41% of Fisher and 30% of Digger bot-hours, 2026-12-12 and the
/// silent ones logged nothing). One IDLE line per bot per 10 min: which gate (the plan, the backoff, a desk) and what the plan
/// branches read (shift, kit leftovers, pack, coins, backoff left).
fn idle_note(name: &str, m: &Member, w: &World, why: &str, backoff: Instant, trade_recent: bool, at_desk: bool, sh: &Arc<Mutex<Shared>>) {
    if !matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher) { return; }
    {
        let mut l = IDLE_LOGGED.lock();
        if l.get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(600)) { return; }
        l.insert(name.to_string(), Instant::now());
    }
    let left = backoff.saturating_duration_since(Instant::now()).as_secs();
    sh.lock().event(format!("{name}: IDLE {why}: {:?} site {:?} at {:?} region {:?} free {} coins {} shift {} pilot {} leftovers {} backoff {left}s trade_recent {trade_recent} at_desk {at_desk} gated {}",
        m.job, m.site, w.pos(), w.region(), w.free_slots(), w.inv.count(COINS), crate::farm::on_shift(name), crate::farm::is_pilot(name), crate::farm::shift_leftovers(w),
        crate::army::mountain_fragile(w)));
}
/// BACKLOG 29: 20 of 138 Diggers and Fishers sat on one surface tile for an hour in state "thinking" (Al Kharid and Lumbridge:
/// Oli Thatch at 3267,3220), with no log line and no IDLE line: so they never reached idle_note's three branches, i.e. they are
/// on stage (random event) or exec holds an action that is not gathering. Once per 10 min per bot, when it has not moved for 10 min
/// and is not clicking a loc/npc/bank: what exec holds, the stage, the open interfaces.
fn stall_note(name: &str, m: &Member, w: &World, exec: &Exec, on_stage: bool, at_desk: bool, sh: &Arc<Mutex<Shared>>) {
    if !matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher) { return; }
    let Some(p) = w.pos() else { return };
    let label = exec.label();
    if !on_stage && (label.starts_with("op") || label.starts_with("bank") || label.starts_with("take")) { STALL_AT.lock().remove(name); return; }
    {
        let mut a = STALL_AT.lock();
        let e = a.entry(name.to_string()).or_insert((p, Instant::now(), None));
        if e.0 != p { *e = (p, Instant::now(), None); return; }
        if e.1.elapsed() < Duration::from_secs(600) || e.2.is_some_and(|t: Instant| t.elapsed() < Duration::from_secs(600)) { return; }
        e.2 = Some(Instant::now());
    }
    sh.lock().event(format!("{name}: STALL {:?} site {:?} at {:?} region {:?}: on_stage {on_stage} exec '{label}' busy {} ({}) at_desk {at_desk} main_if {:?} chat {:?} in_trade {} backlog 29",
        m.job, m.site, p, w.region(), exec.busy(), exec.stall_debug(), w.main_if, w.chat, in_trade(w)));
}
static STALL_AT: std::sync::LazyLock<Mutex<HashMap<String, ((i32, i32, u8), Instant, Option<Instant>)>>> = std::sync::LazyLock::new(Default::default);
static IDLE_LOGGED: std::sync::LazyLock<Mutex<HashMap<String, Instant>>> = std::sync::LazyLock::new(Default::default);
/// hold_safe's "no way out" line, rate-limited per bot (taken and dropped before Shared: the lock order)
static ESCAPE_LOGGED: std::sync::LazyLock<Mutex<HashMap<String, Instant>>> = std::sync::LazyLock::new(Default::default);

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
    // a Woodcutter's tool is the book's: the best axe its level uses that Bob's stocks (a bronze axe is the floor), once per tier
    // an axeless Woodcutter has no "upgrade": it buys the bronze floor first (an "upgrade" returned None = work on = chopping with
    // no axe, 2026-11-22), the better tier on a later think
    let armed = AXES.iter().any(|p| w.inv.count(*p) > 0 || w.worn.count(*p) > 0);
    let upgrade = if m.job == Job::Woodcutter && armed { want_tool(m, w).filter(|b| b.npc == crate::ids::NPC_BOB) } else { None };
    // a Rimmington Fisher whose level allows a tier tool (the guild's lobster pot / harpoon) goes to buy it, a few at a time: best_site
    // deals the tier only to a bot holding the tool (Gerrant stocks 2 of each and restocks one per 400 ticks)
    let fish_up = if m.job == Job::Fisher { fish_upgrade(m, w, sh) } else { None };
    // a pantry Cook fishing (the Fisher clone of plan()) buys the guild's pot like an upgrade: the coins from the treasury, the price
    // plus the boat fares, Gerrant's or Harry's, and never a pickpocket (live 2026-11-25: six toolless Cooks stuck hurt at Yanille)
    let cook = m.job == Job::Fisher && crate::pantry::fishing(&m.name);
    let up = upgrade.is_some() || fish_up.is_some() || cook;
    let (tool, npc, slot, price, at, place) = match (&upgrade, m.job) {
        (Some(b), _) => (b.obj, b.npc, b.slot, b.price, [b.at.0, b.at.1], "bob"),
        (_, Job::Fisher) if fish_up.is_some() => { let (t, sl, pr) = fish_up.unwrap(); (t, NPC_GERRANT, sl, pr, s.gerrant, "gerrant") }
        (_, Job::Fisher) if here.tool.is_some() => (here.tool.unwrap_or(NET), NPC_GERRANT, here.tool_slot, here.tool_price, s.gerrant, "gerrant"),
        (_, Job::Fisher) => (NET, NPC_GERRANT, 0, 5, s.gerrant, "gerrant"),
        (_, Job::Woodcutter) => (AXE, crate::ids::NPC_BOB, 1, 18, s.bob, "bob"),
        _ => (BRONZE_PICKAXE, crate::ids::NPC_BOB, 0, 1, s.bob, "bob"),
    };
    // Gerrant sold out of the tier tool (2 in stock, one back per 400 ticks): Harry's in Catherby stocks the same two (a slot earlier),
    // on the way west to the guild
    let (npc, slot, at, place) = if (fish_up.is_some() || cook) && npc == NPC_GERRANT && tool_out(npc, tool) && !tool_out(NPC_HARRY, tool) { (NPC_HARRY, slot.saturating_sub(1), [2834, 3445], "harry") } else { (npc, slot, at, place) };
    if w.inv.count(tool) > 0 || w.worn.count(tool) > 0 { return None; }
    if tool == AXE && AXES.iter().any(|p| w.inv.count(*p) > 0 || w.worn.count(*p) > 0) { return None; } // any tier will do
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
    let price = cook_pot_price(price, cook);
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
        return if up { None } else { earn_fare(w, rt) }; // (a Cook is `up`: it waits for the treasury) an upgrade is no reason to pickpocket: work on, ask again
    }
    // the price in hand (paid, withdrawn or picked): off the treasury's book
    sh.lock().fleet.coin_need.remove(&m.name);
    // the site's own shop, else Gerrant's or Bob's
    let (npc, slot, (x, z), c) = match here.shop.filter(|_| !up) {
        Some([n, sl, x, z]) => (n as u16, sl as usize, (x, z), vec![]),
        None => (npc, slot, (at[0], at[1]), cands(place, &["spawn", "tower", "dbank", site])),
    };
    // sold out a moment ago (think, TOOL_OUT): pickpocket at Lumbridge meanwhile instead of waiting at the counter
    if tool_out(npc, tool) { if up { return None; } if let Some(v) = earn_fare(w, rt) { return Some(v); } }
    // straight there with the money (go_spend: no bank stop on the way)
    let v = go_spend(rt, w, (x, z), &c, 3)?;
    if !v.is_empty() { return Some(v); }
    Some(vec![Action::Shop { npc, sell: vec![], buy: Some((tool, slot)), until: Cond::Has(tool), timeout: 60 }])
}

/// What a Cook carries to buy its pot: the price plus the two boat fares the trip east and back takes (a Fisher's fish_upgrade does the same)
fn cook_pot_price(price: u32, cook: bool) -> u32 { if cook { price + 2 * BOAT_FARE + 10 } else { price } }

/// Fishers on their way to buy a tier tool: (name, tool, since). At most FISH_UPGRADERS at once, each for 20 min
static FISH_UP: Mutex<Vec<(String, u16, Instant)>> = Mutex::new(Vec::new());
const FISH_UPGRADERS: usize = 4;
const FISH_UP_FOR: Duration = Duration::from_secs(1200);
/// The tier tool a Fisher at a no-tool site should go and buy: (tool, Gerrant's stock slot, the coins to carry: the tool plus the
/// two boat fares the tier's walk needs). The best tier it qualifies for that has room, which it holds no tool for.
fn fish_upgrade(m: &Member, w: &World, sh: &Arc<Mutex<Shared>>) -> Option<(u16, usize, u32)> {
    let here = m.site.as_deref().and_then(|n| sites().site(n))?;
    if here.tool.is_some() || w.region() != Region::Surface { return None; }
    let lvl = w.level(STAT_FISHING);
    let s = sh.lock();
    let mut up = FISH_UP.lock();
    up.retain(|(n, t, at)| at.elapsed() < FISH_UP_FOR && s.live.get(n).is_some_and(|l| !l.inv.iter().any(|(o, _)| o == t)));
    let target = sites().sites.iter().filter(|x| x.kind == "fish" && x.crew.is_none() && x.tool.is_some() && lvl >= x.min && !site_unreachable(&x.name) && !bot_skips(&m.name, &x.name))
        .filter(|x| { let t = x.tool.unwrap_or(0); w.inv.count(t) == 0 && site_load(&s, &x.name, &m.name) + up.iter().filter(|(n, u, _)| *u == t && *n != m.name).count() < x.cap })
        .max_by_key(|x| (x.min, x.cap))?;
    let t = target.tool?;
    if !up.iter().any(|(n, _, _)| *n == m.name) {
        if up.len() >= FISH_UPGRADERS { return None; }
        up.push((m.name.clone(), t, Instant::now()));
    }
    Some((t, target.tool_slot, target.tool_price + 2 * BOAT_FARE + 10))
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
    let mut s = sh.lock();
    // best_site reads the fleet's stats, written at the end of think: today's level first, or it may deal this site again
    if let Some(e) = s.fleet.stats.get_mut(&m.name) { e.0[k] = w.level(stat); }
    assign_job(&mut s, &m.name);
    let moved = s.roster.iter().any(|x| x.name == m.name && x.site.as_deref() != Some(site.name.as_str()));
    if moved { s.event(format!("{}: {} level {} is under {}'s {}; reassigned", m.name, site.skill, w.level(stat), site.name, site.min)); }
    moved
}

pub(crate) fn keys(locs: &[[i32; 3]]) -> Vec<crate::claims::Key> { locs.iter().map(|l| (l[0] as u16, l[1], l[2])).collect() }

/// The farm run inside the Woodcutter job (docs/factions/features/farming.md, "Bots: the farm run"): every bot farms the
/// Falador patches (the house chops around Falador, Draynor and Varrock; Sarah's shop and the Draynor Master Farmer are
/// there). A finished run's RATE line, or a skipped one, goes to the event log.
/// Control "fleet.farming" (default false): the farm run is off until the key is set.
pub static FARMING_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn farming_on() -> bool { FARMING_ON.load(std::sync::atomic::Ordering::Relaxed) }

fn farm_cycle(m: &Member, w: &World, rot: &mut Rot, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let d = crate::task::farming::data()?;
    let now = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() / 60) as i64 + rot.farm.skew;
    let sp = crate::task::farming::Spec { site: "falador", now, keep: &KEEP };
    // a bird's nest (1/256 a log) is picked up and searched; a tree seed from it grows into a sapling the real way
    if !rot.farm.on_run {
        if let Some(v) = crate::task::farming::nest_step(d, w) { return Some(v); }
        if let Some(v) = crate::task::farming::sapling_step(d, &sp, w) { return Some(v); }
    }
    let v = crate::task::farming::step(d, &sp, w, &mut rot.farm);
    if let Some(r) = rot.farm.report.take() { sh.lock().event(format!("{}: {r}", m.name)); }
    for e in rot.farm.events.drain(..) { sh.lock().event(format!("{}: {e}", m.name)); }
    v
}


/// One step of the gather loop (task::gather) for `who`, with the fleet's claims table
pub(crate) fn run_gather(g: &Gather, who: &str, w: &World, rot: &mut Rot, sh: &Arc<Mutex<Shared>>) -> Vec<Action> {
    let mut s = sh.lock();
    gather::step(g, who, w, &mut rot.gather, &mut s.fleet.claims)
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

/// standing at the desk with something to trade
fn wants_desk(m: &Member, w: &World) -> bool {
    let s = sites();
    if w.dist(s.qm_spot[0], s.qm_spot[1]) > 6 || w.region() != Region::Surface { return false; }
    match m.job {
        Job::Digger => has_notes(w) || in_trade(w),
        // (and the stock notes a courier brings the Quartermaster's bank, stock.rs)
        Job::Carrier => has_notes(w) || crate::stock::has_certs(w) || in_trade(w),
        // (a furnace Smith's bar notes for the toll pile, tollpile.rs)
        Job::Smith => crate::tollpile::handing(&m.name, w, in_trade(w)),
        _ => false,
    }
}

// ---------------------------------------------------------------- iron banking (Diggers)
/// iron notes a Digger carries before it walks them to the Quartermaster (when its bank isn't the Quartermaster's; a site's own `haul`)
const HAUL_BATCH: u32 = 150;
/// both boat fares (nav.rs FARE)
pub(crate) const BOAT_FARE: u32 = 30;

/// Coins a Fisher asks the treasury for when short of the two boat fares: one shift's two fares (60) plus the two back (70), so the next
/// round trip is covered. A pantry Cook asks for the fares alone.
pub(crate) const FISHER_FARE_ASK: u32 = 2 * BOAT_FARE + (2 * BOAT_FARE + 10);
pub(crate) fn fare_ask(cook: bool) -> u32 { if cook { 2 * BOAT_FARE + 10 } else { FISHER_FARE_ASK } }
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum FareWay { Treasury, Earn, Hold }
/// How a bot short of the boat fares gets them: the treasury when it pays (`treasury_pays`: want_coins gave a plan); else a Cook holds
/// (waits for it) and anyone else pickpockets (earn_fare).
pub(crate) fn fare_way(cook: bool, treasury_pays: bool) -> FareWay { if treasury_pays { FareWay::Treasury } else if cook { FareWay::Hold } else { FareWay::Earn } }
/// Pickpocket men/women at the Lumbridge thieving site until we can pay the boats (thief plan's mark, one pick per action)
/// men and women west of White Wolf Mountain (map spawns of npc types 1-4): Yanille's east and west streets
const WEST_MARKS: [(i32, i32); 2] = [(2596, 3105), (2567, 3083)];
/// earn_fare rests below this many hitpoints until EARN_RESUME_HP
const EARN_MIN_HP: u8 = 6;
const EARN_RESUME_HP: u8 = 9;
pub(crate) fn earn_fare(w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let site = lumbridge_site()?;
    // Lumbridge when we can get there; past White Wolf Mountain without the two boat fares we can't (the mountain's
    // exposure is over MAX_RISK), so the nearest reachable men and women west of it (Yanille). Rhea Hewer, 14 coins at
    // (the mountain box's own x 2850..2870 counts as west, like army::mountain_fragile: Wyn Steel at 2855,3439 had no mark, held 28 min, 2026-11-26)
    // Yanille, retried the Lumbridge trip once a minute and relogged on the failures (2026-11-17).
    let c = std::iter::once((site.center[0], site.center[1])).chain(WEST_MARKS.iter().copied())
        .filter(|c| { let k = Goal::near(0, c.0, c.1, 3).key(); !BAD_GOALS.lock().iter().any(|(g, t)| *g == k && t.elapsed() < BAD_GOAL_FOR) })
        .filter(|c| w.pos().map_or(true, |p| (west_side(p.0) || p.0 <= crate::routes::MOUNTAIN.0.1) == west_side(c.0)) || w.inv.count(COINS) >= 2 * BOAT_FARE + 10)
        .filter(|c| w.dist(c.0, c.1) <= 25 || reachable(w, *c, 3)).min_by_key(|c| w.dist(c.0, c.1))?;
    let v = go(rt, w, c, &cands(&site.name, &["spawn", "tower"]), 3)?;
    if !v.is_empty() && w.dist(c.0, c.1) > 25 { return Some(v); }
    let bad: Vec<u16> = { let b = BAD_NPCS.lock(); b.iter().filter(|(_, t)| t.elapsed() < BAD_NPC_FOR).map(|(n, _)| *n).collect() };
    // marks we can walk up to (a man behind a fence or a shut door answers "I can't reach that!"): the closest few by distance
    let mut cand: Vec<&_> = w.npcs.list.iter().filter(|n| site.npcs.contains(&n.ntype) && w.dist(n.x, n.z) <= 25 && !bad.contains(&n.nid)).collect();
    cand.sort_by_key(|n| ((n.x - c.0).abs().max((n.z - c.1).abs()), n.nid));
    let mark = cand.into_iter().take(6).find(|n| w.dist(n.x, n.z) <= 1 || reachable(w, (n.x, n.z), 1));
    // no mark in sight: wait here for one (the rest of the plan would walk us off to where we can't pay or work)
    let Some(mark) = mark else { return Some(vec![Action::WalkNear(c.0, c.1, 3)]) };
    // Yanille's west mark stands inside a house (door 1533 at 2563,3082): the engine's op path doesn't open doors, so a
    // pick from outside the wall answers "I can't reach that!" for ever (Lux Dolomite, Beryl, Juno Peridot, Eli Azurite at
    // 2565..2569,3086, 115 min, 2026-12-01). Web walk beside the mark first (it opens the door).
    if west_side(c.0) && !at(w, (mark.x, mark.z), 1) {
        if let Some(v) = go(rt, w, (mark.x, mark.z), &[], 1) { if !v.is_empty() { return Some(v); } }
    }
    // a full pack takes no coins: Cora and Bram Thatch picked pockets at Lumbridge for hours with 25 raw fish and 0 coins
    // (2026-12-12; the army side: army::fare_gate, 489dbd18). Drop the smallest pile that is not kit to make the one slot.
    if let Some(keep) = fare_room(w) { return Some(vec![Action::Drop { keep }]); }
    // a failed pick hits 1 and stuns: not a Thief (whose death is its heal), so rest first (Diggers died here at 10 hp, 2026-11-22)
    if w.stats.get(&3).map_or(false, |s| s.1 < EARN_MIN_HP) { return Some(vec![Action::Wait { until: Cond::HpAtLeast(EARN_RESUME_HP), timeout: 300 }]); }
    Some(vec![Action::OpNpcId { op: 3, nid: mark.nid, timeout: 30, until: Cond::Any(vec![Cond::Msg("You pick"), Cond::Msg("they're dead")]) }])
}

/// A full pack with no coins can't take a pickpocket's coins: the `keep` list of a Drop that frees one slot (everything
/// but the smallest non-kit pile), or None when there is room, coins, or nothing but kit.
fn fare_room(w: &World) -> Option<Vec<u16>> {
    if w.free_slots() > 0 || w.inv.count(COINS) > 0 { return None; }
    let mut held: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).collect();
    held.sort(); held.dedup();
    let drop = held.iter().copied().filter(|o| !KEEP.contains(o)).min_by_key(|o| (w.inv.slots.iter().flatten().filter(|(h, _)| h == o).count(), *o))?;
    Some(held.into_iter().filter(|o| *o != drop).collect())
}

/// Iron notes the Quartermaster holds above which Rimmington's Diggers drop their ore instead of banking it (about 20 h of Smith use;
/// 142,774 notes were held on 2026-12-15 and a bank trip is 29-33% of a Digger's time). Only Rimmington: the Zoo's and Fight Arena's
/// iron feeds the Ardougne hub (owner's call pending). The stock is the one the fleet tracks (fleet.stock, the Quartermaster's bank).
pub const IRON_SURPLUS: u32 = 30_000;
/// true when the iron site `site` drops its ore rather than banking it, the Quartermaster holding `qm_iron_notes` iron notes
pub fn iron_surplus_drops(site: &str, qm_iron_notes: u32) -> bool { site == "iron_rimmington" && qm_iron_notes > IRON_SURPLUS }
/// The Quartermaster holds an iron surplus (`qm_iron_notes` over IRON_SURPLUS): the Smiths spend their idle time on iron (backlog 50,
/// 2026-12-16): furnace Smiths smelt it past FURNACE_IRON_CAP, and the xp lead smiths it into platebodies when it has no other bar
/// (stock.rs `pick_iron`, `xp_bars_iron`). Coal work (steel, mithril, adamant) always comes first.
pub fn iron_in_surplus(qm_iron_notes: u32) -> bool { qm_iron_notes > IRON_SURPLUS }
/// the xp lead's xp bars (stock.rs `xp_bars`), with iron last while the Quartermaster holds an iron surplus and the lead holds almost
/// none of the others (`xp_bars_iron`). Shared by the bar run (`anvil_short`) and the 88s' hand-back (`handback_bar`)
fn lead_xp_bars(s: &Shared, lead: &str, lvl: u8, made: &HashMap<u16, u32>) -> Vec<(u16, u32)> {
    let v = crate::stock::xp_bars(lvl, &|b| made.get(&b).copied().unwrap_or(0), &crate::toll::reserve);
    // (only bars the lead may smith for xp: steel it holds under the reserve is no work, 159 of it kept Bo Smith idle on 2026-12-16)
    let other: u32 = [STEEL_BAR, MITHRIL_BAR, ADAMANT_BAR].iter().filter(|b| smiths_bar(Some(lvl), **b) && crate::stock::xp_room(**b, made.get(b).copied().unwrap_or(0), crate::toll::reserve(**b)))
        .map(|b| bars_all_of(s, lead, *b)).sum();
    crate::stock::xp_bars_iron(v, lvl, iron_in_surplus(s.fleet.stock_of(CERT_IRON)), other)
}

/// An iron site's banking: a full load (or ore left over by the bank) → note it at the site's bank; a 150-note batch
/// (or every load, at the Quartermaster's own bank) → the Quartermaster, when there's a safe road and the site isn't a
/// regional hub (its iron stays banked for local smelters). None = nothing to bank yet.
fn iron_bank_trip(site: &Site, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let [bid, bx, bz] = site.haul_bank?;
    let qm = sites().qm();
    let qm_bank = (bx - qm.0).abs().max((bz - qm.1).abs()) <= 10;
    let (ore_obj, cert_obj) = (site.ore_obj(), site.cert_obj());
    let (notes, ore) = (w.inv.count(cert_obj), w.inv.count(ore_obj));
    let (flush, haul) = (site.flush.unwrap_or(28), site.haul.unwrap_or(HAUL_BATCH));
    if notes > 0 && (notes >= haul || qm_bank) && ore == 0 && site.hub.is_none() {
        if let Some(v) = go(rt, w, qm, &[], 3) { return Some(v); } // at the desk: partner_tick
    }
    if w.free_slots() == 0 || (ore > 0 && w.dist(bx, bz) <= 6) || ore >= flush {
        let v = go(rt, w, (bx, bz + 1), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let road = site.hub.is_none() && reachable(w, qm, 3);
        // everything but our pickaxes (and the poison food, food_trip): ore, gems, notes (un-noted on deposit), coins (a miner needs none at the rocks;
        // boat fares and pickaxe money come from the treasury or a pickpocketed fare), other jobs' tools (a net or axe
        // from an old job took an ore slot every trip: user, 2026-11-17), then the iron back as notes to deliver
        let mut kinds: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !PICKAXES.contains(o) && !is_food(*o)).collect();
        kinds.sort(); kinds.dedup();
        let mut ops: Vec<BankOp> = kinds.into_iter().map(BankOp::DepositAll).collect();
        if road { ops.push(BankOp::Withdraw { obj: ore_obj, got: cert_obj, noted: true, min: 1 }); }
        return Some(vec![Action::BankOps { booth: (bid as u16, bx, bz), ops, timeout: 60 }]);
    }
    None
}

// ---------------------------------------------------------------- bronze smithing (Job::Smith)
/// a smith's anvil: smiths in name order, dealt round the Varrock west anvils
fn smith_anvil(s: &Shared, sm: &Smithy, name: &str) -> [i32; 3] {
    let mut v: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired).map(|m| m.name.as_str()).collect();
    v.sort();
    sm.anvils[v.iter().position(|n| *n == name).unwrap_or(0) % sm.anvils.len().max(1)]
}

/// Bronze to Smithing 15 (user, 2026-11-17: the accounts the iron pipeline needs). Collect 13 copper + 13 tin (the
/// Diggers' dropped ore first, else mine it), smelt at the Lumbridge furnace (one use per bar) and drop the bars: a furnace
/// Smith only, never the Varrock anvils (user 2026-11-22). A level-up box stops a loop (authentic); the next use carries on.
fn smith_plan(m: &Member, w: &World, rt: &Routes, rot: &mut Rot, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    if w.level(STAT_SMITHING) >= 15 {
        if let Some(v) = carry_plan(m, w, rt, sh) { return Some(v); }
        if let Some(v) = keeper_plan(m, w, rt, sh) { return Some(v); }
        // the furnace output above the anvils' needs, into the Quartermaster's toll pile (tollpile.rs)
        if let Some(v) = crate::tollpile::plan(m, w, rt, sh) { return Some(v); }
        return iron_plan(m, w, rt, sh);
    }
    let sm = sites().smithy.as_ref()?;
    let mine = sites().site(&sm.mine)?;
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
    // no anvil leg (user 2026-11-22: furnace Smiths never walk to Varrock): the xp is the smelting, so the bars are dropped
    // once a pack-full stands (they are worth nothing: bronze gear no Steel wears)
    if pairs == 0 && bars >= 14 { return Some(vec![Action::Drop { keep: SMITH_KEEP.iter().copied().filter(|o| *o != BRONZE_BAR).collect() }]); }
    // collect: the scarcer of copper/tin, up to 13 each
    let c = (mine.center[0], mine.center[1]);
    let v = go(rt, w, c, &cands(&mine.name, &["spawn", "tower"]), 10)?;
    if !v.is_empty() && w.dist(c.0, c.1) > 12 { return Some(v); }
    let want: Vec<u16> = { let mut v = vec![]; if cu < 13 { v.push(COPPER); } if tin < 13 { v.push(TIN); } v.sort_by_key(|o| w.inv.count(*o)); v };
    if want.is_empty() || w.free_slots() == 0 { return Some(vec![Action::Drop { keep: vec![HAMMER, COINS, BRONZE_PICKAXE, BRONZE_BAR] }]); } // unbalanced, no room: start over
    // the Diggers' dropped ore first (working together: no rock taken from them)
    let skip = |x: i32, z: i32| BAD_TAKES.lock().iter().any(|(bx, bz, t)| *bx == x && *bz == z && t.elapsed() < Duration::from_secs(600));
    for o in &want {
        if let Some((x, z)) = w.objs.iter().filter(|(_, v)| v.iter().any(|(oo, _)| oo == o)).map(|(p, _)| *p)
            .filter(|(x, z)| w.dist(*x, *z) <= 15 && !skip(*x, *z)).min_by_key(|(x, z)| w.dist(*x, *z)) {
            return Some(vec![Action::TakeObj { x, z, obj: *o, timeout: 20 }]);
        }
    }
    // none on the ground: mine it (we keep the Digger's pickaxe)
    let rocks: &[u16] = if want[0] == COPPER { &[2090, 2091] } else { &[2094, 2095] };
    let bad = sh.lock().fleet.claims.unreachable();
    let locs: Vec<[i32; 3]> = mine.locs.iter().filter(|l| rocks.contains(&(l[0] as u16)) && !bad.contains(&(l[0] as u16, l[1], l[2]))).cloned().collect();
    if locs.is_empty() { return Some(vec![Action::WalkNear(c.0, c.1, 3)]); }
    Some(run_gather(&Gather { task: "smith", source: Source::Locs { locs: keys(&locs), per: 1, home: None }, full: Full::Caller }, &m.name, w, rot, sh))
}

/// The anvil menu (the book's ware: "Make 1"; the stock's piece: "Make 10") and, if it ever opens, the furnace's ("Smelt 10"
/// bronze); once per 1.2 s. Iron for xp is gone (slice 2, 2026-11-25: 45k iron platebodies sat unused).
fn smith_ui(name: &str, w: &World, out: &mut Out, last: &mut Option<Instant>) {
    if last.is_some_and(|t| t.elapsed() < Duration::from_millis(1200)) { return; }
    if w.chat == Some(IF_SMELTING) { out.if_button(COM_SMELT_BRONZE_10); *last = Some(Instant::now()); }
    // (the stock's piece first: a Smith that still holds a claim's wares and smiths for the stock, the xp lead's "Make 10", must not
    // get the claim's "Make 1" menu click: one piece a minute, 2026-11-26)
    else if let Some((g, sm)) = crate::stock::making(name).filter(|_| w.main_if == Some(IF_SMITHING)).and_then(|g| Some((g, g.smith.as_ref()?))).filter(|(_, sm)| sm.col > 0 && w.has(sm.bar.unwrap_or(0))) {
        out.inv_button(3, g.obj, sm.slot, COM_SMITH_COLS[(sm.col as usize).clamp(1, 5) - 1]); *last = Some(Instant::now());
    }
    else if w.main_if == Some(IF_SMITHING) && crate::supply::making(name).is_some_and(|g| g.smith.as_ref().is_some_and(|sm| sm.col > 0 && w.has(sm.bar.unwrap_or(0)))) {
        // a book item: "Make 1" of the claimed ware, at its menu column and slot (gear.json, from smithing.inv)
        let g = crate::supply::making(name).unwrap(); let sm = g.smith.as_ref().unwrap();
        out.inv_button(1, g.obj, sm.slot, COM_SMITH_COLS[(sm.col as usize).clamp(1, 5) - 1]); *last = Some(Instant::now());
    }
}

// ---------------------------------------------------------------- fletching (user, 2026-11-20)
// Woodcutters fletch a full load before they'd drop it: normal logs into arrow shafts, oak and willow logs into the best
// bow their level allows (the bows are then dropped; the shafts stack and are kept). The normal-tree sites are the shaft
// crew: a crew member moves up to the oaks only when an oak cutter with less Fletching takes its place (fletch_swaps), so
// the crew levels in turn and the normal trees always make shafts. Knives come from the Cutler's desk on the Varrock spawn.

/// The woodcutting tiers, one row a log (trees.dbrow levelrequired; cut_logs.dbrow fletch_bow_table: the shortbow and longbow
/// levels; normal logs make 15 arrow shafts from Fletching 1). The dealt tiers are the first three (normal, oak, willow: the
/// fletching cutover, fletch_swaps); maple, yew and magic are the crewed toll tiers (wood.rs).
pub struct Tier { pub name: &'static str, pub log: u16, pub wc: u8, pub short: u8, pub long: u8 }
impl Tier {
    /// the Fletching the tier's logs first make something at
    pub fn fletch_min(&self) -> u8 { if self.log == LOGS { 1 } else { self.short } }
}
pub const TIERS: [Tier; 6] = [
    Tier { name: "normal", log: LOGS, wc: 1, short: 5, long: 10 },
    Tier { name: "oak", log: OAK_LOGS, wc: 15, short: 20, long: 25 },
    Tier { name: "willow", log: WILLOW_LOGS, wc: 30, short: 35, long: 40 },
    Tier { name: "maple", log: crate::wood::MAPLE_LOGS, wc: 45, short: 50, long: 55 },
    Tier { name: "yew", log: crate::wood::YEW_LOGS, wc: 60, short: 65, long: 70 },
    Tier { name: "magic", log: crate::wood::MAGIC_LOGS, wc: 75, short: 80, long: 85 },
];
/// the tiers bots are dealt and swap between by Fletching (fletch_swaps)
pub const DEALT_TIERS: usize = 3;
/// a woodcut site's tree tier by its Woodcutting gate: the highest tier whose level the site asks (normal 0, oak 1, willow 2,
/// maple 3, yew 4, magic 5)
pub fn wc_tier(site: &Site) -> usize { TIERS.iter().rposition(|t| t.wc <= site.min.max(1)).unwrap_or(0) }
/// what to make of `log` at Fletching `lvl`: (make-menu, its Make X button). None: nothing yet (the logs are dropped)
pub fn fletch_pick(log: u16, lvl: u8) -> Option<(u16, u16)> {
    if log == LOGS { return Some((IF_MULTI3, MULTI3_MAKEX_SHAFTS)); }
    let t = TIERS.iter().find(|t| t.log == log)?;
    if lvl >= t.long { Some((IF_MULTI2, MULTI2_MAKEX_LONG)) } else if lvl >= t.short { Some((IF_MULTI2, MULTI2_MAKEX_SHORT)) } else { None }
}
/// the fletch step for a full load, if we hold a knife and logs our level can use
/// Headless arrows (BACKLOG 12): a woodcutter holding feathers (a Steel's hand-over, handover.rs) attaches them to its own banked
/// shafts: shafts out of the bank, a feather on a shaft until the feathers or the shafts are gone, the headless arrows back in.
/// None: nothing to do (no feathers and no headless arrows held, or the bank has no shafts to take).
fn headless_step(w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let feathers = w.inv.count(crate::farm::FEATHER);
    let (shafts, arrows) = (w.inv.count(ARROW_SHAFT), w.inv.count(HEADLESS_ARROW));
    // a full pack with no headless stack has no slot for the arrows: the server says "You do not have enough inventory space for
    // the headless arrows." and the use waits out its timeout and relogs (Sam Forger, 2026-12-10). Drop the junk first (what a
    // full-pack drop keeps: KEEP); nothing droppable: no step, the load's own full-pack flow goes on.
    if feathers > 0 && arrows == 0 && w.free_slots() == 0 {
        return w.inv.slots.iter().flatten().any(|(o, _)| !KEEP.contains(o)).then(|| vec![Action::Drop { keep: KEEP.to_vec() }]);
    }
    if feathers > 0 && shafts > 0 {
        return Some(vec![Action::UseOnHeld { obj: crate::farm::FEATHER, onto: ARROW_SHAFT, until: crate::exec::Cond::Any(vec![crate::exec::Cond::Lacks(crate::farm::FEATHER), crate::exec::Cond::Lacks(ARROW_SHAFT)]), timeout: 900 }]);
    }
    let withdraw = feathers > 0 && w.bank_seen && w.bank.count(ARROW_SHAFT) > 0;
    if !withdraw && !(feathers == 0 && arrows > 0) { return None; }
    let ops = if withdraw { vec![BankOp::Withdraw { obj: ARROW_SHAFT, got: ARROW_SHAFT, noted: false, min: 1 }] } else { vec![BankOp::DepositAll(HEADLESS_ARROW)] };
    Some(match nearest_bank(rt, w)? { Ok(b) => vec![Action::BankOps { booth: b, ops, timeout: 60 }], Err(trip) => trip })
}

/// The logs fletched are the dealt tiers' and, at a crewed tier that fletches (`Site.fletch`: the yews), its own log; never a
/// toll tier's that banks its logs (maple, magic).
pub(crate) fn fletch_action(w: &World, site: &Site) -> Option<Action> {
    if !w.has(KNIFE) || !w.stats.contains_key(&STAT_FLETCHING) { return None; }
    let lvl = w.level(STAT_FLETCHING);
    let own = site.log.filter(|_| site.fletch);
    TIERS[..DEALT_TIERS].iter().map(|t| t.log).chain(own).filter(|l| w.has(*l))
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
    let c = cutler(s)?;
    let mut v = vec![];
    if knives_of(s, partner) == 0 && knives_of(s, &c) > 0 { v.push((KNIFE, 1)); }
    if lacks_axe(s, partner) && axes_of(s, &c) > 0 { v.push((crate::stock::MITHRIL_AXE, 1)); }
    (!v.is_empty()).then_some(v)
}
/// the axe tiers the stock hands out and better (mithril 1355, adamant 1357, rune 1359)
const GOOD_AXES: [u16; 3] = [1355, 1357, 1359];
/// Woodcutting 21 (the mithril axe's level in the tool ladder; woodcut.rs2 itself has no level gate) and none of GOOD_AXES carried
/// or worn: the Cutler's axe is an upgrade (decision Q6, 2026-11-25: the 104 Woodcutters chopped with bronze and steel)
pub fn wants_axe(w: &World) -> bool {
    w.stats.contains_key(&STAT_WOODCUTTING) && w.level(STAT_WOODCUTTING) >= 21 && !GOOD_AXES.iter().any(|o| w.inv.count(*o) > 0 || w.worn.count(*o) > 0)
}
/// The Cutler holds what this Woodcutter lacks (a knife it has none of, a mithril axe it wants): it waits at the desk only then;
/// otherwise its plan runs and knife_trip drops the claim (a Woodcutter holding a knife, come for an axe the Cutler didn't have,
/// would stand at the desk with nothing to take until the next drop)
fn cutler_has_for(s: &Shared, w: &World) -> bool {
    let Some(c) = cutler(s) else { return false };
    (!w.has(KNIFE) && knives_of(s, &c) > 0) || (wants_axe(w) && axes_of(s, &c) > 0)
}
/// `wants_axe` from Shared (a Woodcutter's live pack and worn, its stats)
fn lacks_axe(s: &Shared, name: &str) -> bool {
    s.roster.iter().any(|m| m.name == name && m.job == Job::Woodcutter && !m.retired)
        && s.fleet.stats.get(name).is_some_and(|x| x.0[0] >= 21)
        && s.live.get(name).is_some_and(|l| !l.inv.iter().chain(l.worn.iter()).any(|(o, _)| GOOD_AXES.contains(o)))
}
fn axes_of(s: &Shared, name: &str) -> u32 { s.live.get(name).map(|l| l.inv.iter().filter(|(o, _)| *o == crate::stock::MITHRIL_AXE).map(|(_, n)| *n).sum()).unwrap_or(0) }
/// Woodcutters online that lack a mithril axe, less what the Cutler holds for them: what it takes off its tile
fn axe_demand(s: &Shared) -> u32 {
    let lacking = s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online) && lacks_axe(s, &m.name)).count() as u32;
    lacking.saturating_sub(cutler(s).map_or(0, |c| axes_of(s, &c)))
}
/// a woodcutter at a site whose logs its Fletching can use, without a knife (a death keeps only 3 items)
fn wants_knife(m: &Member, w: &World, site: &Site) -> bool {
    m.job == Job::Woodcutter && !w.has(KNIFE) && w.stats.contains_key(&STAT_FLETCHING) && w.level(STAT_FLETCHING) >= TIERS[wc_tier(site)].fletch_min()
        && (wc_tier(site) < DEALT_TIERS || site.fletch)
}
/// the Woodcutters whose knife-desk claim is for a mithril axe (knife_trip caps them by the Cutler's axes)
static AXE_SEEK: LazyLock<Mutex<std::collections::HashSet<String>>> = LazyLock::new(Default::default);
/// claims last this long (a trip from Rimmington and the wait in line)
const KNIFE_CLAIM: Duration = Duration::from_secs(20 * 60);
/// The way to the knife desk for a woodcutter that wants one, while the Cutler has stock for it: at most the Cutler's
/// stock set out at once (the rest keep cutting and dropping, and ask again next think). Empty: at the desk (think runs it).
fn knife_trip(m: &Member, w: &World, site: &Site, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let mut s = sh.lock();
    s.fleet.knife_claims.retain(|_, t| t.elapsed() < KNIFE_CLAIM);
    let c = cutler(&s);
    // (a mithril axe from the stock while the Cutler holds one: stock.rs axe_plan brings them)
    let axe = wants_axe(w) && c.as_ref().is_some_and(|c| axes_of(&s, c) > 0);
    if !wants_knife(m, w, site) && !axe { s.fleet.knife_claims.remove(&m.name); return None; }
    let c = c?;
    if !s.fleet.knife_claims.contains_key(&m.name) {
        if s.fleet.knife_claims.len() as u32 >= knives_of(&s, &c) + axes_of(&s, &c) { return None; }
        // (axe seekers: no more out at once than the Cutler holds axes; AXE_SEEK tracks them by name)
        if axe && !wants_knife(m, w, site) && s.fleet.knife_claims.keys().filter(|n| AXE_SEEK.lock().contains(*n)).count() as u32 >= axes_of(&s, &c) { return None; }
        if axe { AXE_SEEK.lock().insert(m.name.clone()); } else { AXE_SEEK.lock().remove(&m.name); }
        s.fleet.knife_claims.insert(m.name.clone(), Instant::now());
        let (k, a) = (knives_of(&s, &c), axes_of(&s, &c)); s.event(format!("{}: fetching a {} from {c} ({k} knives, {a} mithril axes in stock)", m.name, if axe { "mithril axe" } else { "knife" }));
    }
    drop(s);
    sh.lock().live.entry(m.name.clone()).or_default().state = if axe { "fetching a mithril axe".into() } else { "fetching a knife".into() };
    // a full pack: the Cutler's offer is refused by the server ("doesn't have enough inventory space"), and the partner then declines
    // (3 closes in a row, benched 60 s, 2026-11-25): drop all of one non-tool item (a log) first so the knife and axe have room
    let need = (!w.has(KNIFE)) as usize + axe as usize;
    if w.free_slots() < need.max(1) {
        // (a toll tier's load is the house's: no knife until the load is banked)
        if site.bank_load { return None; }
        if let Some(junk) = w.inv.slots.iter().flatten().map(|(o, _)| *o).find(|o| !KEEP.contains(o)) {
            let keep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != junk).collect();
            return Some(vec![Action::Drop { keep }]);
        }
    }
    if at_knife_spot(w) { return Some(vec![]); }
    Some(vec![Action::Travel(Goal::near(KNIFE_SPOT.0, KNIFE_SPOT.1, KNIFE_SPOT.2, 2))])
}
/// The Cutler: anything but knives and coins out, then stand on the spawn and take each knife as it appears (up to
/// KNIFE_STOCK). Between knives it stands (empty plan); think runs its desk when someone is in line.
fn cutler_plan(w: &World, sh: &Arc<Mutex<Shared>>) -> Vec<Action> {
    if w.inv.slots.iter().flatten().any(|(o, _)| !matches!(*o, KNIFE | COINS) && !AXES.contains(o)) { return vec![Action::Drop { keep: [&[KNIFE, COINS][..], &AXES].concat() }]; }
    if !(w.pos().is_some_and(|p| p.2 == KNIFE_SPOT.0) && w.dist(KNIFE_SPOT.1, KNIFE_SPOT.2) <= 1) {
        return vec![Action::Travel(Goal::near(KNIFE_SPOT.0, KNIFE_SPOT.1, KNIFE_SPOT.2, 0))];
    }
    let (x, z) = (KNIFE_SPOT.1, KNIFE_SPOT.2);
    // the mithril axes a courier dropped here (stock.rs axe_plan; visible 60 s after the drop): as many as the Woodcutters lack
    let demand = axe_demand(&sh.lock());
    if demand > 0 && w.free_slots() > 0 && w.objs.get(&(x, z)).is_some_and(|v| v.iter().any(|(o, _)| *o == crate::stock::MITHRIL_AXE)) {
        return vec![Action::TakeObj { x, z, obj: crate::stock::MITHRIL_AXE, timeout: 10 }];
    }
    // more knives than KNIFE_STOCK (it kept 24) while Woodcutters lack axes: drop the knives (it takes KNIFE_STOCK back at once,
    // its own drop shows to it first; the knife spawn refills) to make room for the axes
    if demand > 0 && w.inv.count(KNIFE) > KNIFE_STOCK {
        return vec![Action::Drop { keep: [&[COINS][..], &AXES].concat() }];
    }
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
    for lo in 0..DEALT_TIERS - 1 {
        if *moves + 2 > 4 { return; }
        let need = TIERS[lo + 1].fletch_min();
        let tier_of = |m: &Member| m.site.as_deref().and_then(|n| sites().site(n)).filter(|x| x.kind == "wc").map(|x| wc_tier(&x));
        let woodcutters: Vec<(String, String, usize, Option<u8>, u8)> = s.roster.iter()
            .filter(|m| m.job == Job::Woodcutter && !m.retired && online(s, &m.name))
            .filter_map(|m| Some((m.name.clone(), m.site.clone()?, tier_of(m)?, s.fleet.fletch.get(&m.name).copied(), skill_level(s, &m.name, "wc"))))
            .collect();
        let up = woodcutters.iter().filter(|(_, _, t, f, wc)| *t == lo && f.is_some_and(|f| f >= need) && *wc >= TIERS[lo + 1].wc)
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
    let mut tiers = [[0u32; 3]; TIERS.len()]; // per tier: woodcutters, with a knife, able to fletch there
    let mut levels = std::collections::BTreeMap::<u8, u32>::new();
    let mut shafts = 0u32;
    for m in s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired) {
        let Some(t) = m.site.as_deref().and_then(|n| sites().site(n)).filter(|x| x.kind == "wc").map(|x| wc_tier(&x)) else { continue };
        let f = s.fleet.fletch.get(&m.name).copied().unwrap_or(1);
        tiers[t][0] += 1;
        if knives_of(s, &m.name) > 0 { tiers[t][1] += 1; if f >= TIERS[t].fletch_min() { tiers[t][2] += 1; } }
        *levels.entry(f / 5 * 5).or_default() += 1;
        shafts += s.live.get(&m.name).map(|l| l.inv.iter().filter(|(o, _)| *o == ARROW_SHAFT).map(|(_, n)| *n).sum::<u32>()).unwrap_or(0);
    }
    let c = cutler(s);
    let tiers: Vec<serde_json::Value> = TIERS.iter().zip(tiers).map(|(n, t)| serde_json::json!({"tier": n.name, "woodcutters": t[0], "knives": t[1], "fletching": t[2]})).collect();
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
pub fn treasury_spot() -> Option<(i32, i32)> { lumbridge_site().map(|x| (x.center[0], x.center[1])) }
/// the Lumbridge thieving site: the treasury, the coin desks, earn_fare and the Unbanked's fallback stand on it (never "the first thieve site")
pub const LUMBRIDGE_SITE: &str = "thieve_lumbridge";
pub fn lumbridge_site() -> Option<&'static Site> { try_sites().and_then(|s| s.site(LUMBRIDGE_SITE)) }
/// A Thief of a far site (a squad's farm) holding a batch walks to the Treasurer at the Lumbridge spot to hand in: its coins are
/// worth a trip once it holds THEFT_BATCH, and Lumbridge's own Thieves are already at the desk (they never walk to it).
fn hand_in_trip(site: &Site, coins: u32) -> bool { site.name != LUMBRIDGE_SITE && coins >= THEFT_BATCH }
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
/// What the Smiths can make bars of right now, for the armour book (supply.rs): the bar objs and the best Smithing level
/// among them. A bar type counts while a smith holds or banks some, or the Quartermaster's stock feeds a pack of its
/// recipe (iron: a load of ore notes; steel and mithril: the ore and coal for a full pack).
pub fn smith_capacity(s: &Shared) -> (Vec<(u16, u32)>, u8) {
    let level = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired).filter_map(|m| s.fleet.stats.get(&m.name).map(|x| x.0[5])).max().unwrap_or(1);
    // the bars one Smith holds or has banked (a piece is smithed from one Smith's bars): what is makeable now, not what a
    // recipe could make (open mithril orders stood while no mithril bar existed, 2026-11-22)
    let stock: Vec<(u16, u32)> = sites().recipes.iter().filter(|r| r.level <= level).filter_map(|r| {
        let n = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired).map(|m| bars_all_of(s, &m.name, r.bar)).max().unwrap_or(0);
        (n > 0).then_some((r.bar, n))
    }).collect();
    (stock, level)
}

/// The bar an anvil Smith lacks, if any: some online anvil Smith holds and banks fewer than the oldest order's piece costs
/// (the bar of the oldest open order, else the stock's: stock.rs bars_wanted); the courier ferries it from the furnace Smiths' bars. (bar, how many
/// furnace-side bars exist). None: no anvil Smith is short.
pub fn anvil_short(s: &Shared) -> Option<(u16, u32)> {
    let short = anvil_short_list(s);
    // (one the furnace side can fill first: a bar it lacks must not hold up the next)
    short.iter().find(|(_, have)| *have >= crate::courier::BAR_MIN).or(short.first()).copied()
}
/// Every bar an anvil Smith is short of, in the order of `anvil_short` (the book's, the stock's, the lead's, then the second iron Smiths'), each with the
/// bars its keeper holds. The second bar run (courier.rs `carry_pick`) takes the first of these that is not out yet.
pub fn anvil_short_list(s: &Shared) -> Vec<(u16, u32)> {
    let anvils: Vec<&Member> = s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && m.anvil == Some(true) && s.live.get(&m.name).is_some_and(|l| l.online)).collect();
    let Some(lvl) = anvils.iter().filter_map(|m| s.fleet.stats.get(&m.name).map(|x| x.0[5])).max() else { return vec![] };
    let mut bars = crate::supply::book_bars(lvl);
    // no open order: the bars the stock wants (stock.rs; iron for xp only in the lead's list below: lead_xp_bars)
    if bars.is_empty() { bars = crate::stock::bars_wanted(lvl, &|o| crate::stock::have(s, o)); }
    // (the first bar of the book some anvil Smith is short of; what the keeper holds and banks pays the courier at the bar desk)
    let short_of = |bars: Vec<(u16, u32)>, who: &[&Member]| -> Vec<(u16, u32)> {
        bars.into_iter().filter(|(bar, per)| who.iter().any(|m| smiths_bar(smith_level(s, &m.name), *bar) && bars_all_of(s, &m.name, *bar) < (*per).max(ANVIL_BUF)))
            .map(|(bar, _)| (bar, bar_keeper_for(s, Some(bar)).map_or(0, |k| bars_all_of(s, &k, bar)))).collect()
    };
    let mut short = short_of(bars, &anvils.iter().copied().collect::<Vec<_>>());
    // then the xp lead's bars (stock.rs xp mode), from what the Smiths hold over the reserve. After the book's and the stock's, but a bar
    // the furnace side can fill comes first below: an open adamant order waiting on 4 of 8 bars held the lead's steel back for 4 min
    if let Some(lead) = xp_lead(s).and_then(|l| anvils.iter().copied().find(|m| m.name == l)) {
        let made = bar_counts(s);
        // (the lead keeps LEAD_BUF ahead: a run that started at under 20 bars left Cora Miller 14 of 31 min with none, 2026-12-14)
        let ahead: Vec<(u16, u32)> = lead_xp_bars(s, &lead.name, lvl, &made).into_iter().map(|(b, per)| (b, per.max(LEAD_BUF))).collect();
        for x in short_of(ahead, &[lead]) {
            if !short.iter().any(|(b, _)| *b == x.0) { short.push(x); }
        }
    }
    // and last, the iron of the second iron Smiths (`iron_second`): the lead's bars, and its iron, come first
    if !short.iter().any(|(b, _)| *b == IRON_BAR) && anvils.iter().any(|m| iron_second(s, &m.name) && bars_all_of(s, &m.name, IRON_BAR) < LEAD_BUF) {
        short.push((IRON_BAR, bar_keeper_for(s, Some(IRON_BAR)).map_or(0, |k| bars_all_of(s, &k, IRON_BAR))));
    }
    short
}
/// How many furnace Smiths hold at least `min` of `bar` (pack and bank): the keepers a second run of that bar could be paid by
pub fn keepers_with(s: &Shared, bar: u16, min: u32) -> usize {
    s.roster.iter().filter(|m| furnace_smith(s, &m.name) && bars_all_of(s, &m.name, bar) >= min).count()
}
/// The xp lead (stock.rs xp mode): the online anvil Smith with the most Smithing xp that is still under the stock's top piece. Only the
/// lead smiths for xp once every stock piece is at its raised target: the xp is bar-limited, so one Smith climbs to 77-88 instead of four
/// sharing the bars. A level 88 Smith has nothing more to gain; the next one leads.
pub fn xp_lead(s: &Shared) -> Option<String> {
    let top = crate::stock::top_level();
    s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && m.anvil == Some(true) && s.live.get(&m.name).is_some_and(|l| l.online))
        .filter_map(|m| s.fleet.stats.get(&m.name).filter(|x| x.0[5] < top).map(|x| (x.1[5], &m.name)))
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(a.1))).map(|(_, n)| n.clone())
}
/// An anvil Smith's pack holds bars it can smith now (a piece's worth of any kind its level uses, the biggest piece 5): it smiths on
/// instead of queuing at the bar desk for another kind. With a full pack (27 bars and the hammer) the courier's notes of a second kind
/// had no slot, so the lead stood at the desk 5 min with 27 mithril bars and a courier holding 398 mithril notes (2026-11-26).
pub fn holds_bars_to_smith(w: &World) -> bool {
    let lvl = w.stats.get(&STAT_SMITHING).map(|x| x.1);
    BARS.iter().filter(|b| smiths_bar(lvl, **b)).map(|b| w.inv.count(*b)).sum::<u32>() >= 5
}
/// an anvil Smith wants the courier's `bar` now: fewer than ANVIL_BUF of that bar in the pack (unnoted or noted) and the bank
/// (any type counted against a steel run kept the Smiths "full" of iron while the book waited for steel)
pub fn anvil_wants_bars(w: &World, bar: u16) -> bool { anvil_wants_bars_buf(w, bar, ANVIL_BUF) }
/// `anvil_wants_bars` with the Smith's own buffer (`anvil_buf`)
pub fn anvil_wants_bars_buf(w: &World, bar: u16, buf: u32) -> bool {
    smiths_bar(w.stats.get(&STAT_SMITHING).map(|x| x.1), bar)
        && w.inv.count(bar) + w.inv.count(bar_cert(bar)) + if w.bank_seen { w.bank.count(bar) } else { buf } < buf
}
/// the pack has a free slot, or a stack of `bar`'s note, for the courier's bars (supply.rs anvil_bar_load gives a full pack nothing). A lead holding
/// 27 steel bars and its hammer queued at the bar desk for more, never got a load, and sat there with its plan (and `making`) frozen: 0 Smithing xp
/// for 2 h (2026-12-14)
pub fn pack_takes_bar(w: &World, bar: u16) -> bool { w.free_slots() > 0 || w.inv.count(bar_cert(bar)) > 0 }
/// the bars this anvil Smith keeps ahead: LEAD_BUF for the xp lead (it smiths every bar it gets), ANVIL_BUF for the rest
pub fn anvil_buf(s: &Shared, name: &str) -> u32 { if xp_lead(s).as_deref() == Some(name) { LEAD_BUF } else { ANVIL_BUF } }
/// `anvil_buf` for one bar: a second iron Smith (`iron_second`) keeps LEAD_BUF of iron ahead and ANVIL_BUF of every other bar, so it is never
/// handed steel, mithril or adamant (those are the lead's)
pub fn anvil_buf_for(s: &Shared, name: &str, bar: u16) -> u32 { if bar == IRON_BAR && iron_second(s, name) { LEAD_BUF } else if xp_lead(s).as_deref() == Some(name) { LEAD_BUF } else { ANVIL_BUF } }
/// A second iron Smith (backlog 51, slice 2): while iron is in surplus, an online anvil Smith under the stock's top level that is not the xp
/// lead smiths iron platebodies for xp too. The "only the lead smiths for xp" rule was for bars that were short; iron is not (10k banked, 140k
/// ore notes). Only iron: the steel, mithril and adamant over the reserve stay the lead's.
pub fn iron_second(s: &Shared, name: &str) -> bool {
    iron_in_surplus(s.fleet.stock_of(CERT_IRON))
        && xp_lead(s).is_some_and(|l| l != name)
        && s.roster.iter().any(|m| m.name == name && m.job == Job::Smith && !m.retired && m.anvil == Some(true))
        && s.live.get(name).is_some_and(|l| l.online)
        && smith_level(s, name).is_some_and(|l| l < crate::stock::top_level())
}
/// The iron notes of a courier load the lead keeps back from a second iron Smith: one BAR_GIVE load, while the lead holds under LEAD_BUF
/// iron itself. `held` is what the courier carries of `bar`; what `partner` may be handed of it.
pub fn iron_share(s: &Shared, partner: &str, bar: u16, held: u32) -> u32 {
    if bar != IRON_BAR || !iron_second(s, partner) { return held; }
    let lead_short = xp_lead(s).is_some_and(|l| bars_all_of(s, &l, IRON_BAR) < LEAD_BUF);
    if lead_short { held.saturating_sub(crate::supply::BAR_GIVE) } else { held }
}
/// what the xp lead keeps ahead (pack + bank): two courier loads (supply.rs BAR_GIVE)
pub const LEAD_BUF: u32 = 120;
/// The bar a Smith at the top level (the lead's pick skips it: nothing more to gain) hands back to the xp lead: the first bar of the
/// lead's xp list (stock.rs xp_bars, best xp first) that the lead holds under LEAD_BUF and this Smith holds over ANVIL_BUF. The 88s
/// banked 5-6k steel and mithril while the lead stood idle with the furnace keepers dry (backlog 44, 2026-12-14).
pub fn handback_bar(s: &Shared, name: &str) -> Option<u16> {
    let lead = xp_lead(s).filter(|l| l != name)?;
    s.roster.iter().find(|m| m.name == name && m.job == Job::Smith && !m.retired && m.anvil == Some(true))?;
    if !s.live.get(name).is_some_and(|l| l.online) || smith_level(s, name)? < crate::stock::top_level() { return None; }
    let lvl = smith_level(s, &lead)?;
    let made = bar_counts(s);
    handback_pick(&lead_xp_bars(s, &lead, lvl, &made), lvl,
        &|b| bars_all_of(s, &lead, b), &|b| bars_all_of(s, name, b))
}
/// `handback_bar`'s choice from the lead's xp bars: what the lead holds (`lead_has`) and this Smith holds (`mine`)
pub fn handback_pick(xp: &[(u16, u32)], lead_lvl: u8, lead_has: &dyn Fn(u16) -> u32, mine: &dyn Fn(u16) -> u32) -> Option<u16> {
    xp.iter().map(|(b, _)| *b).find(|b| smiths_bar(Some(lead_lvl), *b) && lead_has(*b) < LEAD_BUF && mine(*b) > ANVIL_BUF)
}
/// The notes this top-level Smith offers the station courier now: (the bar's note, how many: BAR_GIVE at most, `held` of them in
/// pack and offer). Only while the courier holds under a load of that bar (one load at a time: the lead takes it at the bar desk, and
/// a courier left holding notes nobody takes starved the wares, 2026-11-24).
pub fn handback_give(s: &Shared, name: &str, held: &dyn Fn(u16) -> u32) -> Option<(u16, u32)> {
    let bar = handback_bar(s, name)?;
    let cert = bar_cert(bar);
    let n = held(cert).min(crate::supply::BAR_GIVE);
    let courier = crate::supply::station_courier(s)?;
    let c = s.live.get(&courier)?;
    let has: u32 = c.inv.iter().filter(|(o, _)| *o == bar || *o == cert).map(|(_, n)| *n).sum();
    (n > 0 && has < crate::supply::BAR_GIVE).then_some((cert, n))
}
/// An anvil Smith of this Smithing level (None: not known yet) can use `bar`: it reaches the stock's lowest piece of it (adamant: the
/// med helm, 73). Bars handed to one under it sat in its bank for good, and the bar runs went on for it (slice 4: three 67-68 anvils)
pub fn smiths_bar(level: Option<u8>, bar: u16) -> bool { level.is_none_or(|l| l >= crate::stock::bar_level(bar)) }
/// an anvil Smith's Smithing level as the fleet last saw it
pub fn smith_level(s: &Shared, name: &str) -> Option<u8> { s.fleet.stats.get(name).map(|x| x.0[5]) }
/// `anvil_wants_bars` read from Shared (the pack in Live, the bank as the Smith last saw it): an anvil Smith online at the
/// station that would queue at the bar desk for a bar `has` says the courier holds. An unseen bank wants nothing, like
/// `anvil_wants_bars`: a bar owner no Smith queues for held the ware desk too (Mira Tanner, 315 steel notes nobody took and
/// 0 room for wares: handed 0 for 25 min, 2026-11-24)
pub fn station_wants_bars(s: &Shared, has: &dyn Fn(u16) -> bool) -> bool {
    let (sx, sz) = crate::supply::STATION;
    let r = crate::supply::anvil_bar_desk().radius;
    s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && m.anvil == Some(true)).any(|m| {
        let here = s.live.get(&m.name).is_some_and(|l| l.online && l.pos.is_some_and(|(x, z, lv)| lv == 0 && (x - sx).abs().max((z - sz).abs()) <= r));
        let Some(bank) = s.fleet.bar_bank.get(&m.name).filter(|_| here) else { return false };
        // (a full pack takes no note: anvil_bar_load gives it nothing. Nia Fisher's 28 slots kept the adamant-note courier the desk owner for good while
        // the xp lead waited for the mithril another courier held, 2026-12-12)
        if s.live.get(&m.name).is_some_and(|l| l.inv.iter().filter(|(_, n)| *n > 0).count() >= 28) { return false; }
        BARS.iter().any(|b| has(*b) && smiths_bar(smith_level(s, &m.name), *b) && bars_of(s, &m.name, *b) + bank.get(b).copied().unwrap_or(0) < anvil_buf_for(s, &m.name, *b))
    })
}
/// the bars an anvil Smith keeps ahead (pack + bank): the ferry takes 2.5 min a way, and a Smith that waited for the courier at 0 bars
/// stood idle each trip
pub const ANVIL_BUF: u32 = 20;

/// The iron smith that keeps bars for the Steels. The pick sticks while that smith qualifies and isn't dry; otherwise
/// the iron smith holding the most bars (ties: first by name). The first-by-name rule picked Nia Fisher, who held none
/// and smelted on, while Una Wright carried 15 and Zed Sawyer 10; no Steel was ever paid (2026-11-18).
pub fn bar_keeper(s: &Shared) -> Option<String> { bar_keeper_for(s, None) }
/// The keeper for one bar type (None: any type): the furnace Smith holding the most of it, pack and bank (the furnace Smiths bank
/// their bars, so a keeper counted by pack alone stayed the one with an empty bank: no bar run ever started, 2026-11-22). The stored
/// pick sticks while it holds at least BAR_KEEP_MIN of that bar.
pub fn bar_keeper_for(s: &Shared, bar: Option<u16>) -> Option<String> {
    let smith = |n: &str| s.roster.iter().any(|m| m.name == n && m.job == Job::Smith && !m.retired && m.anvil != Some(true)) && s.fleet.stats.get(n).is_some_and(|x| x.0[5] >= 15);
    let have = |n: &str| match bar { Some(b) => bars_all_of(s, n, b), None => bars_all(s, n) };
    let dry = |n: &str| bars_all(s, n) == 0 && s.fleet.bar_dry.get(n).is_some_and(|t| t.elapsed() < BAR_DRY);
    if let Some(k) = &s.fleet.bar_keeper { if smith(k) && !dry(k) && (have(k) >= BAR_KEEP_MIN || (!s.fleet.bar_need.is_empty() && bar.map_or(bars_all(s, k) > 0, |b| bars_of(s, k, b) > 0))) { return Some(k.clone()); } }
    s.roster.iter().filter(|m| smith(&m.name) && !dry(&m.name))
        .max_by(|a, b| have(&a.name).cmp(&have(&b.name)).then_with(|| b.name.cmp(&a.name)))
        .map(|m| m.name.clone())
}
/// a stored keeper with fewer bars of the wanted type than this is replaced by the richest furnace Smith
const BAR_KEEP_MIN: u32 = 8;
/// The bar desk's step log: one army event per change of a bot's state (registered, keeper picked, fetching, on the
/// way, at the desk, dry, paid), so a desk that never pays shows where it stops
static BAR_STATE: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
pub fn bar_event(s: &mut Shared, who: &str, state: String) {
    let mut m = BAR_STATE.lock();
    if m.get(who) != Some(&state) { s.event(format!("bar desk: {who}: {state}")); m.insert(who.to_string(), state); }
}
/// the bars the smelters make (the bar desk hands out any of them)
pub const BARS: [u16; 4] = [IRON_BAR, STEEL_BAR, MITHRIL_BAR, ADAMANT_BAR];
/// a bar's banknote (obj.pack: cert_iron_bar 2352, cert_steel_bar 2354, cert_mithril_bar 2360: the bar's id + 1). Bars move
/// furnace → anvils as one noted stack (user 2026-11-23: "use the carriers to move the bars")
pub const fn bar_cert(bar: u16) -> u16 { bar + 1 }
/// the bar type of a bar or of its note
pub fn bar_type(obj: u16) -> Option<u16> { BARS.iter().copied().find(|b| *b == obj || bar_cert(*b) == obj) }
/// one bar type a bot holds, unnoted and noted
fn bars_of(s: &Shared, name: &str, bar: u16) -> u32 { s.live.get(name).map(|l| l.inv.iter().filter(|(o, _)| *o == bar || *o == bar_cert(bar)).map(|(_, n)| *n).sum()).unwrap_or(0) }
/// unnoted bars only (what a Steel can be handed)
fn raw_bars_of(s: &Shared, name: &str, bar: u16) -> u32 { s.live.get(name).map(|l| l.inv.iter().filter(|(o, _)| *o == bar).map(|(_, n)| *n).sum()).unwrap_or(0) }
/// one bar type a Smith holds plus what its bank held when last seen
pub(crate) fn bars_all_of(s: &Shared, name: &str, bar: u16) -> u32 { bars_of(s, name, bar) + s.fleet.bar_bank.get(name).and_then(|x| x.get(&bar)).copied().unwrap_or(0) }
/// bars of every type a bot holds (the keeper is the smith holding the most)
fn bars_all(s: &Shared, name: &str) -> u32 { BARS.iter().map(|b| bars_all_of(s, name, *b)).sum() }
/// bars still owed to the Steels in line (what they registered, less what they hold)
fn bar_demand(s: &Shared) -> u32 { s.fleet.bar_need.iter().map(|(n, (b, t))| t.saturating_sub(bars_of(s, n, *b))).sum() }
/// the first bar type still owed (by name), and how many
fn bar_owed(s: &Shared) -> Option<(u16, u32)> {
    let mut v: Vec<(&String, &(u16, u32))> = s.fleet.bar_need.iter().collect();
    v.sort();
    v.into_iter().map(|(n, (b, t))| (*b, t.saturating_sub(bars_of(s, n, *b)))).find(|(_, n)| *n > 0)
}
/// a Steel's shortfall, when the keeper holds it
fn bar_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    let (bar, t) = *s.fleet.bar_need.get(partner)?;
    let need = t.saturating_sub(bars_of(s, partner, bar));
    (need > 0 && raw_bars_of(s, &bar_keeper_for(s, Some(bar))?, bar) >= need).then(|| vec![(bar, need)])
}
/// The bar chain's DIAG line (BACKLOG 56): per window, bars smelted per bar type (and per furnace Smith), the notes through `bar_note`
/// and `bar_anvil` (and bars out to Steels) with the ticks a trade took, and where the bars sit now (furnace Smiths, anvil Smiths, couriers)
pub fn bar_flow_line(s: &Shared, secs: u64, smelted: &std::collections::BTreeMap<(String, u16), u64>, desks: &std::collections::BTreeMap<(&'static str, u16), crate::barflow::Hop>, runs: &crate::barflow::RunStats) -> String {
    let nm = |b: u16| match b { IRON_BAR => "iron", STEEL_BAR => "steel", MITHRIL_BAR => "mithril", ADAMANT_BAR => "adamant", _ => "?" };
    let h = |n: u64| n * 3600 / secs.max(1);
    let by_bar = |f: &dyn Fn(u16) -> u64| BARS.iter().map(|b| format!("{} {}", nm(*b), f(*b))).collect::<Vec<_>>().join(" ");
    let tot = |b: u16| smelted.iter().filter(|((_, x), _)| *x == b).map(|(_, n)| *n).sum::<u64>();
    let per_smith: std::collections::BTreeMap<&str, u64> = smelted.iter().fold(std::collections::BTreeMap::new(), |mut m, ((n, _), c)| { *m.entry(n.as_str()).or_default() += c; m });
    let hop = |d: &'static str, b: u16| desks.get(&(d, b)).copied().unwrap_or_default();
    let desk = |d: &'static str| BARS.iter().filter(|b| hop(d, **b).trades > 0).map(|b| { let x = hop(d, *b); format!("{} {} trades {} bars {:.1} ticks/trade {:.2} ticks/bar", nm(*b), x.trades, x.bars, x.ticks as f64 / x.trades as f64, x.ticks as f64 / x.bars.max(1) as f64) }).collect::<Vec<_>>().join(", ");
    let side = |anvil: bool| by_bar(&|b| s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && (m.anvil == Some(true)) == anvil).map(|m| bars_all_of(s, &m.name, b) as u64).sum());
    let couriers: u64 = crate::supply::couriers(s).iter().map(|c| s.live.get(c).map_or(0, |l| l.inv.iter().filter(|(o, _)| bar_type(*o).is_some()).map(|(_, n)| *n as u64).sum::<u64>())).sum();
    let keepers = BARS.iter().map(|b| format!("{} {}", nm(*b), bar_keeper_for(s, Some(*b)).map_or("-".to_string(), |k| format!("{k} ({})", bars_all_of(s, &k, *b))))).collect::<Vec<_>>().join(", ");
    // (BACKLOG 57: the bar-run slot. Per bar type runs started / left the spot with notes / mean seconds from registering to leaving; timeouts; the slot wait)
    let run_txt = format!("{} · timeouts {} · slot waits {} for {} s total · most runs out at once {}",
        BARS.iter().filter_map(|b| runs.by_bar.get(b).map(|r| format!("{} {} started {} paid {} s each", nm(*b), r.started, r.paid, r.secs / r.paid.max(1)))).collect::<Vec<_>>().join(", "),
        runs.timeouts, runs.slot_waits, runs.slot_wait_secs, runs.max_out);
    format!("DIAG bar flow {secs}s: smelted/h [{}] per Smith [{}] · bar_note [{}] · bar_anvil [{}] · bar_out [{}] · bar runs [{run_txt}] · held furnace side [{}] anvil side [{}] couriers carry {couriers} · keepers [{keepers}]",
        by_bar(&|b| h(tot(b))), per_smith.iter().map(|(n, c)| format!("{} {}", { let mut p = n.split(' '); format!("{}{}", p.next().unwrap_or(n), p.next().and_then(|x| x.chars().next()).map_or(String::new(), |c| format!(" {c}."))) }, h(*c))).collect::<Vec<_>>().join(" "),
        desk("bar_note"), desk("bar_anvil"), desk("bar_out"), side(false), side(true))
}
/// The keeper's plan while Steels are owed bars: bars out of the bank (unnoted: Thurgo takes real ones), then stand at
/// the spot (the desk runs in think). None: nobody is owed bars, or the bank has none (the iron plan smelts more).
fn keeper_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let (keeper, demand, owed) = { let s = sh.lock(); let owed = bar_owed(&s); (bar_keeper_for(&s, owed.map(|(b, _)| b)), bar_demand(&s), owed) };
    if keeper.as_deref() != Some(m.name.as_str()) || demand == 0 { return None; }
    let bar = owed.map_or(IRON_BAR, |(b, _)| b);
    // pin the pick for the run: a keeper holding bars stays the keeper (the pick flapped between two keepers and the loser banked its load)
    sh.lock().fleet.bar_keeper = Some(m.name.clone());
    let held = w.inv.count(bar);
    let banked = if w.bank_seen { w.bank.count(bar) } else { 1 };
    let want = owed.map_or(demand, |(_, n)| n).max(1); // (bar_load pays the whole shortfall: the keeper walked to the desk with 3 of 10 and never paid)
    if held >= want || (held > 0 && banked == 0) {
        // empty: at the spot, the desk takes over (think: keeping → at_desk)
        let v = go(rt, w, BAR_SPOT, &[], 2);
        let st = if v.as_ref().is_some_and(|v| v.is_empty()) { "keeper at the desk" } else { "keeper on the way to the desk" };
        bar_event(&mut sh.lock(), &m.name, format!("{st} (holding {held}, owed {demand})"));
        return v;
    }
    if banked == 0 {
        // nothing to give: the next keeper is someone with bars (bar_keeper), not us smelting on
        let mut s = sh.lock();
        s.fleet.bar_dry.insert(m.name.clone(), Instant::now());
        bar_event(&mut s, &m.name, format!("dry (holding {held}, none banked): another keeper"));
        return None;
    }
    bar_event(&mut sh.lock(), &m.name, format!("keeper fetching bars from the bank (holding {held}, owed {demand})"));
    let v = to_qm(rt, w)?;
    if !v.is_empty() { return Some(v); }
    // (the ore a smelter carries in first: a pack full of it has no room for bars)
    let mut kinds: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != bar).collect();
    kinds.sort(); kinds.dedup();
    let mut ops: Vec<BankOp> = kinds.into_iter().map(BankOp::DepositAll).collect();
    ops.push(BankOp::Withdraw { obj: bar, got: bar, noted: false, min: 1 });
    Some(vec![Action::BankOps { booth: sites().booth(), ops, timeout: 60 }])
}

// ---------------------------------------------------------------- bars to the anvils by Carrier (noted)
/// The furnace side of the bar carry (user 2026-11-23: "sure lets use the carriers to move the bars"): a Carrier registers
/// for a bar type (`fleet.bar_carry`, courier.rs ware_plan) and waits at BAR_SPOT; the keeper (the furnace Smith richest in
/// that bar) banks its pack, withdraws every bar of the type as notes and hands the one stack over (offer-all: no count
/// dialog, one slot at any count). The Carrier walks it to the Varrock west anvils (supply.rs `anvil_bar_desk`).
/// Radius 4: a Carrier still walking in is never picked (a walk click mid-window closes the trade).
pub fn bar_note_desk() -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: 0, name: "bar_note", flow: crate::desk::Flow::ToPartner, at: BAR_SPOT, radius: 4, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::Always }
}
fn furnace_smith(s: &Shared, n: &str) -> bool {
    s.roster.iter().any(|m| m.name == n && m.job == Job::Smith && !m.retired && m.anvil != Some(true)) && s.fleet.stats.get(n).is_some_and(|x| x.0[5] >= 15)
}
/// The keeper serving the bar carry for `bar`: the pinned one (`bar_note` desk owner) while it still has some of that bar or a
/// turn is open (its pack reads empty while the stack sits in the window), else the richest furnace Smith
pub fn note_keeper(s: &Shared, bar: u16) -> Option<String> {
    let d = s.desks.get("bar_note");
    if let Some(k) = d.and_then(|d| d.owner.clone()) {
        if furnace_smith(s, &k) && (bars_all_of(s, &k, bar) > 0 || d.is_some_and(|d| d.current.is_some())) { return Some(k); }
    }
    bar_keeper_for(s, Some(bar))
}
/// the first Carrier registered for a bar this keeper serves: (carrier, bar)
fn carry_for(s: &Shared, me: &str) -> Option<(String, u16)> {
    let mut v: Vec<(&String, &u16)> = s.fleet.bar_carry.iter().collect();
    v.sort();
    v.into_iter().find(|(_, b)| note_keeper(s, **b).as_deref() == Some(me)).map(|(c, b)| (c.clone(), *b))
}
/// the stack a Carrier takes: every note of its bar the keeper holds
fn note_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    let bar = *s.fleet.bar_carry.get(partner)?;
    let k = note_keeper(s, bar)?;
    s.live.get(&k)?.inv.iter().any(|(o, n)| *o == bar_cert(bar) && *n > 0).then(|| vec![(bar_cert(bar), 0)])
}
/// The keeper runs its desk this think: a turn is open (or a window is up) and it is the pinned keeper, or it holds the notes
/// a registered Carrier waits for. (Not "holds bars": offering the whole stack empties the pack, and a keeper gated on its pack
/// stopped ticking before "Accepted trade." and booked every finished trade as "closed without the load", 2026-11-22.)
pub fn note_turn(s: &Shared, me: &str, w: &World) -> bool {
    let pinned = s.desks.get("bar_note").and_then(|d| d.owner.as_deref()) == Some(me);
    let open = s.desks.get("bar_note").is_some_and(|d| d.current.is_some());
    (pinned && (open || in_trade(w))) || carry_for(s, me).is_some_and(|(_, b)| w.inv.count(bar_cert(b)) > 0)
}
/// The keeper's errand for a Carrier: with the Carrier at the spot, bank the pack and withdraw the bars as notes, then stand at
/// the spot (the think runs the desk). Notes only once the Carrier is here: earlier, the smelting loop's bank step would deposit
/// (un-note) them again. None: no Carrier for us, or it is not here yet (smelt on meanwhile).
fn carry_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let spec = bar_note_desk();
    let (carrier, bar, here) = {
        let s = sh.lock();
        let (c, b) = carry_for(&s, &m.name)?;
        let here = s.live.get(&c).is_some_and(|l| l.online && l.pos.is_some_and(|(x, z, lv)| lv == 0 && (x - spec.at.0).abs().max((z - spec.at.1).abs()) <= spec.radius));
        (c, b, here)
    };
    let cert = bar_cert(bar);
    let notes = w.inv.count(cert);
    if notes == 0 && !here { return None; }
    sh.lock().desks.entry("bar_note").or_default().owner = Some(m.name.clone());
    if notes > 0 {
        let v = go(rt, w, BAR_SPOT, &[], 1);
        bar_event(&mut sh.lock(), &m.name, format!("carry keeper: {notes} notes of bar {bar} for {carrier}, {}", if v.as_ref().is_some_and(|v| v.is_empty()) { "at the spot" } else { "to the spot" }));
        return v;
    }
    if w.bank_seen && w.bank.count(bar) == 0 && w.inv.count(bar) == 0 {
        let mut s = sh.lock();
        s.fleet.bar_dry.insert(m.name.clone(), Instant::now());
        if let Some(d) = s.desks.get_mut("bar_note") { d.owner = None; }
        bar_event(&mut s, &m.name, format!("carry keeper dry (no bar {bar} banked): another keeper"));
        return None;
    }
    bar_event(&mut sh.lock(), &m.name, format!("carry keeper: {carrier} waits; banking, bar {bar} out as notes"));
    let v = to_qm(rt, w)?;
    if !v.is_empty() { return Some(v); }
    let mut kinds: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).collect();
    kinds.sort(); kinds.dedup();
    let mut ops: Vec<BankOp> = kinds.into_iter().map(BankOp::DepositAll).collect();
    ops.push(BankOp::Withdraw { obj: bar, got: cert, noted: true, min: 1 });
    Some(vec![Action::BankOps { booth: sites().booth(), ops, timeout: 60 }])
}

// ---------------------------------------------------------------- better pickaxes (Nurmof, the Dwarven Mine)
/// Nurmof's pickaxe shop (dwarven_mine.inv; the tiers, prices and stock slots are the book's: gear.json shops)
const NURMOF: (u16, i32, i32) = (594, 2998, 9844);
const TRAPDOOR: (i32, i32) = (3019, 3450);
const DWARF_LADDER: (u16, i32, i32) = (1755, 3019, 9850);
/// bots on a tool trip (granted by `want_tool`): at most TOOL_TRIPS_MAX at once per pod, or 49 woodcutters left their trees for Bob's
/// counter together (his steel axe restocks one per 4 min). An entry ends when the tool is bought, or after TOOL_TRIP_FOR.
static TOOL_TRIPS: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
const TOOL_TRIPS_MAX: usize = 4;
/// the treasury's coins as of the last pickaxe_trip think (want_tool has no Shared: dwarf_plan and the sold-out mark read it too)
static TREASURY_COINS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const TOOL_TRIP_FOR: Duration = Duration::from_secs(600);
/// the tool the book orders for `m` now (supply::tool_buy), None when nothing better is for sale, the shop is sold out, or the
/// trips allowed at once are taken
fn want_tool(m: &Member, w: &World) -> Option<crate::supply::ToolBuy> {
    let mut trips = TOOL_TRIPS.lock();
    trips.retain(|(_, t)| t.elapsed() < TOOL_TRIP_FOR);
    // a Digger's order is what the treasury can pay now (supply::tool_buy_within), not always the best tier its level allows
    let bought = if m.job == Job::Digger {
        // (below ground the order is what the pack's coins pay: a treasury that grew meanwhile must not flip it to a dearer tier at the counter)
        let from_treasury = if w.region() == Region::Surface { TREASURY_COINS.load(std::sync::atomic::Ordering::Relaxed).saturating_sub(crate::supply::TREASURY_RESERVE) } else { 0 };
        // (a sold-out tier stays the order, as for every tool: the bot works on and asks again; Nurmof restocks ~2 adamant per 5 min)
        crate::supply::tool_buy_within(&m.name, m.job, w, Some(w.inv.count(COINS).saturating_add(from_treasury)), &|_, _| false)
    } else { crate::supply::tool_buy(&m.name, m.job, w) };
    let Some(b) = bought else { trips.retain(|(n, _)| *n != m.name); return None };
    if tool_out(b.npc, b.obj) { return None; }
    if !trips.iter().any(|(n, _)| *n == m.name) {
        if trips.len() >= TOOL_TRIPS_MAX { return None; }
        trips.push((m.name.clone(), Instant::now()));
    }
    Some(b)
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
    let mut v = COIN_WAITS.lock();
    let i = match v.iter().position(|e| e.0 == name) { Some(i) => i, None => { v.push((name.to_string(), None, None)); v.len() - 1 } };
    let since = *v[i].1.get_or_insert_with(Instant::now);
    if since.elapsed() < COIN_WAIT_MAX { return false; }
    v[i] = (name.to_string(), None, Some(Instant::now()));
    true
}
/// not waiting unpaid this think (paid, walked off, no need): the clock stops
fn coin_wait_end(name: &str) {
    let mut v = COIN_WAITS.lock();
    let Some(e) = v.iter_mut().find(|e| e.0 == name) else { return };
    e.1 = None;
    v.retain(|e| e.1.is_some() || e.2.is_some_and(|t| t.elapsed() < COIN_RETRY));
}
fn coin_refused(name: &str) -> bool { COIN_WAITS.lock().iter().any(|e| e.0 == name && e.2.is_some_and(|t| t.elapsed() < COIN_RETRY)) }

/// (shop npc, tool) a retool buy found sold out ("The shop has run out of stock."): Bob stocks 10 bronze axes and gets
/// one back a minute (stockrate 100). Meanwhile retool pickpockets at Lumbridge instead of waiting at the counter.
static TOOL_OUT: Mutex<Vec<(u16, u16, Instant)>> = Mutex::new(Vec::new());
const TOOL_OUT_FOR: Duration = Duration::from_secs(300);
fn tool_out(npc: u16, tool: u16) -> bool { TOOL_OUT.lock().iter().any(|(n, t, at)| *n == npc && *t == tool && at.elapsed() < TOOL_OUT_FOR) }
/// true when it wasn't marked yet (log it once)
fn mark_tool_out(npc: u16, tool: u16) -> bool {
    let mut v = TOOL_OUT.lock();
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
    let mut s = sh.lock();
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
    { let s = sh.lock(); TREASURY_COINS.store(treasurer(&s).map_or(0, |t| coins_of(&s, &t)), std::sync::atomic::Ordering::Relaxed); }
    let price = want_tool(m, w).filter(|b| b.npc == NURMOF.0)?.price;
    if w.inv.count(COINS) < price { return want_coins(m, w, rt, sh, price); } // None: the treasury can't fund it yet
    sh.lock().fleet.coin_need.remove(&m.name);
    let v = go(rt, w, (TRAPDOOR.0, TRAPDOOR.1 + 1), &cands("trapdoor", &["qm", "spawn"]), 2)?;
    if !v.is_empty() { return Some(v); }
    // World doesn't track loc changes: try "climb down" and "open, climb down" by turns (the open of a trapdoor that's
    // already open is ignored and times out; the next plan only climbs)
    let climb = Action::OpLoc { op: 1, id: 1570, x: TRAPDOOR.0, z: TRAPDOOR.1, until: Cond::LeftFloor(0, false), timeout: 15, resend: 6 };
    if rot.fails % 2 == 0 {
        Some(vec![Action::OpLoc { op: 1, id: 1568, x: TRAPDOOR.0, z: TRAPDOOR.1, until: Cond::Any(vec![Cond::Msg("trapdoor opens"), Cond::LeftFloor(0, false)]), timeout: 5, resend: 6 }, climb])
    } else { Some(vec![climb]) }
}

/// Bank the tools a faster one made junk (supply::stale_tools): one tier per plan, at the nearest bank
fn stale_tools_trip(m: &Member, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let old = crate::supply::stale_tools(m.job, w);
    if old.is_empty() || w.region() != Region::Surface { return None; }
    let ops = old.iter().collect::<std::collections::BTreeSet<_>>().into_iter().map(|o| BankOp::DepositAll(*o)).collect();
    match nearest_bank(rt, w)? { Ok(booth) => Some(vec![Action::BankOps { booth, ops, timeout: 60 }]), Err(trip) => Some(trip) }
}

/// Under the trapdoor: buy the pickaxe from Nurmof when we carry its price, then back up the ladder
fn dwarf_plan(m: &Member, w: &World) -> Vec<Action> {
    if let Some(crate::supply::ToolBuy { obj, slot, price, .. }) = want_tool(m, w).filter(|b| b.npc == NURMOF.0) {
        if w.inv.count(COINS) >= price * 85 / 100 {
            if w.dist(NURMOF.1, NURMOF.2) > 3 { return vec![Action::Travel(Goal::near(0, NURMOF.1 + 1, NURMOF.2, 2))]; } // webwalk: the shop room is 81 tiles round from the ladder, a plain walk stalled at 3004,9813 (2026-11-22)
            return vec![Action::Shop { npc: NURMOF.0, sell: vec![], buy: Some((obj, slot)), until: Cond::Has(obj), timeout: 40 }];
        }
    }
    if w.dist(DWARF_LADDER.1, DWARF_LADDER.2) > 2 { return vec![Action::Travel(Goal::near(0, DWARF_LADDER.1, DWARF_LADDER.2 + 1, 1))]; }
    vec![Action::OpLoc { op: 1, id: DWARF_LADDER.0, x: DWARF_LADDER.1, z: DWARF_LADDER.2, until: Cond::LeftFloor(0, true), timeout: 20, resend: 6 }]
}

// ---------------------------------------------------------------- iron smelting and smithing (Job::Smith at 15+)
/// The Quartermaster's iron-ore desk (swarm::desk): hands a smelter iron-ore notes from its stock
/// Whether `name` is the partner being served at the Quartermaster's iron or notes desk right now.
fn on_qm_turn(s: &Shared, name: &str) -> bool {
    ["qm_iron", "qm_in"].iter().any(|k| s.desks.get(*k).is_some_and(|d| d.current.as_deref() == Some(name)))
}
pub fn qm_iron_desk() -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: 0, name: "qm_iron", flow: crate::desk::Flow::ToPartner, at: sites().qm(), radius: 6, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::Always }
}
/// the Quartermaster's notes desk (swarm::desk): Diggers and carriers hand it their ore notes (clay, copper, iron)
pub fn qm_in_desk() -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: 0, name: "qm_in", flow: crate::desk::Flow::ToOwner, at: sites().qm(), radius: 6, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::IfHolding }
}
/// every note stack we hold (the partner's load at qm_in)
fn qm_notes_held(w: &World) -> crate::desk::Load {
    qm_trades().into_iter().filter(|c| w.inv.count(*c) > 0).map(|c| (c, 0)).chain(crate::stock::certs_held(w)).collect()
}
/// the notes a Digger or carrier holds (the owner's load at qm_in, from its live inventory)
fn qm_in_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    // a furnace Smith's toll-pile hand-in (tollpile.rs): the count it agreed
    if let Some(v) = crate::tollpile::qm_in_load(s, partner) { return Some(v); }
    if !s.roster.iter().any(|m| m.name == partner && matches!(m.job, Job::Digger | Job::Carrier)) { return None; }
    let l = s.live.get(partner)?;
    let v: crate::desk::Load = qm_trades().into_iter().filter(|c| l.inv.iter().any(|(o, n)| *o == *c && *n > 0)).map(|c| (c, 0)).chain(crate::stock::qm_load(s, partner)).collect();
    (!v.is_empty()).then_some(v)
}
fn qm_load(s: &Shared, spec: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    if spec.name == "qm_in" { qm_in_load(s, spec, partner) } else { qm_iron_load(s, spec, partner) }
}
/// the cooks' food desk (swarm::desk): the owner cook hands cooked shrimps to gatherers and couriers short of food
pub fn cook_food_desk() -> crate::desk::DeskSpec {
    // (at the cook's idle tile; radius 12 takes in the fishers' arrival tile outside the room)
    let at = cook_site().and_then(|st| st.cook_idle).map(|t| (t[0], t[1])).unwrap_or((2969, 3209));
    crate::desk::DeskSpec { level: 0, name: "cook_food", flow: crate::desk::Flow::ToPartner, at, radius: 12, timeout: Duration::from_secs(12), requeue: crate::desk::Requeue::Never }
}
/// the cook that owns the food desk: the first in name order (the others drop their cooked fish)
pub fn cook_food_owner(s: &Shared) -> Option<String> { s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && desk_site_of(s, &m.name).is_some_and(|d| d.raw.is_empty())).map(|m| m.name.clone()).min() }
/// shrimps the owner cook holds (its live inventory)
/// anchovies the owner cook holds (it keeps COOK_ANCHOVY_KEEP for the combat shifts)
fn cook_food_anchovies(s: &Shared) -> u32 { cook_food_owner(s).and_then(|o| s.live.get(&o).map(|l| l.inv.iter().filter(|(o, _)| *o == crate::farm::ANCHOVIES).map(|(_, n)| *n).sum())).unwrap_or(0) }
pub(crate) fn cook_food_stock_pub(s: &Shared) -> u32 { cook_food_stock(s) }
fn cook_food_stock(s: &Shared) -> u32 { cook_food_owner(s).and_then(|o| s.live.get(&o).map(|l| l.inv.iter().filter(|(o, _)| *o == crate::courier::SHRIMPS).map(|(_, n)| *n).sum())).unwrap_or(0) }
/// what the owner cook gives a gatherer or courier short of food: shrimps up to its want (and its pack's room)
fn cook_food_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    let job = s.roster.iter().find(|m| m.name == partner)?.job;
    let l = s.live.get(partner)?;
    let need = food_want(job, partner).saturating_sub(food_held(&l.inv));
    let room = 28u32.saturating_sub(l.inv.len() as u32);
    // a combat-shift fighter takes the owner's anchovies first (the shifts' training food), everyone else shrimps first
    let want = need.min(room);
    let order = if crate::farm::shift_job(job) && crate::farm::on_shift(partner) { [(crate::farm::ANCHOVIES, cook_food_anchovies(s)), (crate::courier::SHRIMPS, cook_food_stock(s))] }
        else { [(crate::courier::SHRIMPS, cook_food_stock(s)), (crate::farm::ANCHOVIES, cook_food_anchovies(s))] };
    let mut left = want;
    let load: crate::desk::Load = order.into_iter().map(|(o, have)| { let k = have.min(left); left -= k; (o, k) }).filter(|(_, k)| *k > 0).collect();
    (!load.is_empty()).then_some(load)
}
/// The bars one pack of ore makes is capped by the pack: a smelter takes at most this many packs' worth of notes at once
const SMELT_PACKS: u32 = 10;
/// a furnace Smith stops smelting plain iron at this many iron bars in its bank (the gate was SMITH_AT=100 of the one-Smith loop, which parked all six furnace Smiths at 1000 bars, 2026-11-22)
const FURNACE_IRON_CAP: u32 = 400;
/// the cap while the Quartermaster holds an iron surplus (iron_in_surplus): a furnace Smith with no coal work smelts iron on, up to this
const FURNACE_IRON_CAP_SURPLUS: u32 = 2_000;
/// the iron notes a smelter takes at one desk visit in a surplus (two packs): it comes back to the desk to see whether coal has come in
const SURPLUS_IRON_LOAD: u32 = 56;
/// the bar mix the smelters keep: steel 4 : mithril 1 : adamant 1 (a policy; the ores follow from the recipes, ore_shares). Adamantite
/// is respawn-bound (800 ticks a rock, scaled by the player count), so its weight only gives it a few Diggers; pick_recipe smelts it
/// first whenever a pack's worth is there, its bars being the fewest against the mix
const BAR_MIX: [(u16, u32); 3] = [(STEEL_BAR, 4), (MITHRIL_BAR, 1), (ADAMANT_BAR, 1)];
/// The steel the fleet holds over what the xp lead may smith (XP_RESERVE + the toll reserve) that smelters keep ahead of it (BACKLOG 56): past it
/// no new steel pack is smelted and the furnace time goes to iron (a trip of 13.5 iron bars is 506 Smithing xp with Hal's smithing, a 9-bar steel
/// trip nobody smiths 157). Steel was made at 1,308 bars/h against about 1,000 smithed, so the stock rose 1,700 in 110 min while 6 smelters
/// left Hal Weaver's iron at 48 bars/h (0 to 3k xp/h, 2026-12-16). The lead eats what is over the reserve, so the cap is a buffer of ~3 h.
pub const STEEL_AHEAD: u32 = 3_000;
/// `made` steel (fleet stock, `bar_counts`) is ahead of the lead by more than STEEL_AHEAD
fn steel_capped(made: u32) -> bool { made > crate::stock::xp_keep(STEEL_BAR, crate::toll::reserve(STEEL_BAR)) + STEEL_AHEAD }
fn mix_weight(bar: u16) -> u32 { BAR_MIX.iter().find(|(b, _)| *b == bar).map_or(0, |(_, w)| *w) }
fn cert_of(ore: u16) -> Option<u16> { sites().trades.iter().find(|t| t.ore == ore).map(|t| t.cert) }

/// a full pack of the recipe is within reach: its ore (a load's worth for plain iron) and coal
fn recipe_full(r: &Recipe, have: &dyn Fn(u16) -> u32) -> bool {
    if r.sec.is_none() { return have(r.ore) >= 28; }
    let (o, c) = r.loads();
    r.pack() > 0 && have(r.ore) >= o && r.sec.is_none_or(|x| have(x) >= c)
}
/// The recipe a smelter makes next: the steel or mithril recipe that a full pack of what is `have` (by ore obj) allows at
/// this Smithing level, the one whose bars `made` are fewest against the mix; else plain iron while any iron is within
/// reach (iron production carries on while coal ramps up); None = no ore to smelt (the Quartermaster's desk).
fn pick_recipe<'a>(rs: &'a [Recipe], lvl: u8, have: &dyn Fn(u16) -> u32, made: &dyn Fn(u16) -> u32) -> Option<&'a Recipe> {
    rs.iter().filter(|r| r.sec.is_some() && r.level <= lvl && mix_weight(r.bar) > 0 && !(r.bar == STEEL_BAR && steel_capped(made(STEEL_BAR))) && recipe_full(r, have))
        .min_by(|a, b| (made(a.bar) * mix_weight(b.bar)).cmp(&(made(b.bar) * mix_weight(a.bar))).then(b.level.cmp(&a.level)))
        .or_else(|| rs.iter().find(|r| r.sec.is_none() && r.level <= lvl && have(r.ore) >= 1))
}
/// the recipe a pack is loaded for: the highest the pack runs now (coal beats nothing: 2 coal turns iron into steel)
fn loaded_recipe(w: &World) -> Option<&'static Recipe> {
    let lvl = w.level(STAT_SMITHING);
    sites().recipes.iter().filter(|r| r.level <= lvl && w.inv.count(r.ore) >= r.n && r.sec.is_none_or(|x| w.inv.count(x) >= r.sec_n))
        .max_by_key(|r| (r.sec_n, r.level))
}
/// bars made so far, by type: what the smiths hold and last saw banked (fleet status "bars")
fn bar_counts(s: &Shared) -> HashMap<u16, u32> {
    let mut v: HashMap<u16, u32> = BARS.iter().map(|b| (*b, 0)).collect();
    for m in s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired) {
        for b in BARS { *v.entry(b).or_default() += bars_of(s, &m.name, b) + s.fleet.bar_bank.get(&m.name).and_then(|x| x.get(&b)).copied().unwrap_or(0); }
    }
    // and the Quartermaster's toll pile (tollpile.rs): bars the fleet holds, out of the anvils' reach. Counted, the xp and book gates
    // (made over XP_RESERVE + the reserve) see the reserve covered by the pile and never stall the book for bars moved into it
    for b in BARS { *v.entry(b).or_default() += crate::tollpile::held(s, b); }
    v
}
/// `bar_counts` plus the bars (and notes of them) the couriers carry: a steel stack riding to the anvils is still ahead of the lead (the cap
/// of `STEEL_AHEAD` read 6.2k at the Smiths while 2.2k more sat in the couriers' packs, and the first deploy never held back a pack, 2026-12-16)
fn bar_counts_with_couriers(s: &Shared) -> HashMap<u16, u32> {
    let mut v = bar_counts(s);
    for c in crate::supply::couriers(s) {
        for (o, n) in s.live.get(&c).map(|l| l.inv.as_slice()).unwrap_or_default() { if let Some(b) = bar_type(*o) { *v.entry(b).or_default() += *n; } }
    }
    v
}
/// bars the furnace Smiths hold and bank (armour_flow `smelted`: bars a Carrier brought an anvil Smith are not smelted again)
fn furnace_bars(s: &Shared) -> u64 {
    s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && m.anvil != Some(true)).map(|m| bars_all(s, &m.name) as u64).sum()
}
/// bars made, by recipe name (status JSON)
fn bars_by_name(s: &Shared) -> HashMap<String, u32> { let c = bar_counts(s); sites().recipes.iter().map(|r| (r.name.clone(), c.get(&r.bar).copied().unwrap_or(0))).collect() }
/// What the Quartermaster gives a smelter of this Smithing level: notes for up to SMELT_PACKS packs of the recipe its stock
/// allows (iron-ore notes only for plain iron, from a load's worth: 28)
fn qm_smelt_load(s: &Shared, lvl: u8, iron_banked: u32) -> Option<crate::desk::Load> {
    let made = bar_counts_with_couriers(s);
    let stock = |o: u16| cert_of(o).map_or(0, |c| s.fleet.stock_of(c));
    // (ore the house owes the Architect stays in the stock: the toll reserve, toll.rs, audit F3; never on a smelter's own ore)
    let stock = |o: u16| crate::toll::spendable(stock(o), crate::toll::reserve(o));
    let reserve = coal_reserve(&sites().recipes, lvl, &stock);
    let have = |o: u16| if o == COAL { stock(o).saturating_sub(reserve) } else { stock(o) };
    let r = pick_recipe(&sites().recipes, lvl, &have, &|b| made.get(&b).copied().unwrap_or(0))?;
    // plain iron only while this smelter's bank holds under FURNACE_IRON_CAP bars (steel and mithril always: the book wants them)
    // (and past it, FURNACE_IRON_CAP_SURPLUS, while the Quartermaster holds an iron surplus: pick_recipe takes plain iron only when no coal pack
    // is full, so coal work comes first; a small load, so the Smith is back at the desk for the next coal)
    let surplus = iron_in_surplus(s.fleet.stock_of(CERT_IRON));
    if r.sec.is_none() && iron_banked >= if surplus { FURNACE_IRON_CAP_SURPLUS } else { FURNACE_IRON_CAP } { return None; }
    let (ore_c, sec_c) = (cert_of(r.ore)?, r.sec.and_then(cert_of));
    let Some(sec_c) = sec_c else { let n = have(r.ore); return (n >= 28).then(|| vec![(ore_c, n.min(if surplus { SURPLUS_IRON_LOAD } else { 300 }))]) };
    let (o, c) = r.loads();
    let packs = (have(r.ore) / o).min(have(r.sec?) / c).min(SMELT_PACKS);
    (packs > 0).then(|| vec![(ore_c, packs * o), (sec_c, packs * c)])
}
/// The coal the Quartermaster keeps back from a smelter of `lvl` (slice 4, adamant): the coal for the ore notes it holds of every recipe
/// above that level, up to one SMELT_PACKS load of each. The smelters take the coal notes as fast as they come in (11 notes on hand,
/// 2026-11-25) and only one furnace Smith is at Smithing 70: without the reserve the 67s smelt the adamant pack's 24 coal as steel and
/// the adamantite notes never make a load.
fn coal_reserve(rs: &[Recipe], lvl: u8, stock: &dyn Fn(u16) -> u32) -> u32 {
    rs.iter().filter(|r| r.level > lvl && r.sec == Some(COAL) && r.n > 0).map(|r| (stock(r.ore) / r.n * r.sec_n).min(SMELT_PACKS * r.loads().1)).sum()
}
fn qm_iron_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    if !s.roster.iter().any(|m| m.name == partner && m.job == Job::Smith) { return None; }
    s.roster.iter().find(|m| m.job == Job::Quartermaster && !m.retired)?;
    qm_smelt_load(s, s.fleet.stats.get(partner).map_or(1, |x| x.0[5]), s.fleet.bar_bank.get(partner).and_then(|x| x.get(&IRON_BAR)).copied().unwrap_or(0))
}
/// what a smelter holds or has banked, as notes un-noted: counts by ore obj (the notes in the pack count as banked)
fn smelter_have(w: &World, obj: u16) -> u32 {
    w.inv.count(obj) + if w.bank_seen { w.bank.count(obj) } else { 0 } + cert_of(obj).map_or(0, |c| w.inv.count(c))
}
/// a smelter at the Quartermaster with nothing to smelt: no ore or notes on us, none in the bank, not off to smith
fn smelter_needs_ore(w: &World) -> bool {
    let lvl = w.level(STAT_SMITHING);
    lvl >= 15 && w.bank_seen && w.inv.count(IRON_BAR) == 0
        && pick_recipe(&sites().recipes, lvl, &|o| smelter_have(w, o), &|_| 0).is_none()
        && loaded_recipe(w).is_none() && !sites().trades.iter().any(|t| w.inv.count(t.cert) > 0)
}

/// The book's piece an anvil Smith keeps in its pack at the smithing bank step: only while keep_wares keeps it (no more than the open
/// orders and the claim can use; 0: none kept). Kept unconditionally, the xp lead's "Make 10" steel platebodies (the same obj as its
/// claim of 6) piled up in the pack: 23 of them, the hammer and 4 bars left no slot for a bar, and Zed Cooper livelocked at the booth
/// for 10 min, twice, with nothing smithed (armour_flow made 48, idle 73 min, 2026-11-29).
fn book_piece_kept(book: Option<u16>, wares: &[u16]) -> u16 { book.filter(|o| wares.contains(o)).unwrap_or(0) }

/// Iron (user, 2026-11-17: "iron will be the bulk of our training"). At Falador: un-note the Quartermaster's iron-ore
/// notes at the west bank, smelt them at the furnace one use per ore (50% become bars: no ring of forging), bank the
/// bars. With SMITH_AT bars banked (or nothing left to smelt), smith them at the Varrock west anvils: "Make 10" of
/// the most-bars iron item the level allows (25 xp a bar, 5 ticks an item), products banked.
fn iron_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    // The armour book (supply.rs, user 2026-11-22: "equip our bots with the best armor we can craft"): the oldest order this
    // Smith can make from the bars it holds or banks comes before xp items. Finished wares are handed to the armour courier at the anvils (supply.rs handover; the Smith never leaves its loop).
    let bars_at = |o: u16| w.inv.count(o) + if bar_type(o) == Some(o) { w.inv.count(bar_cert(o)) } else { 0 } + if w.bank_seen { w.bank.count(o) } else { 0 };
    // a Smith is a furnace or an anvil Smith, never both (m.anvil, assign_smith_roles): the furnace smelts and banks bars at
    // Falador, the anvil smiths at Varrock from the bars a courier brings
    let anvil = m.anvil == Some(true);
    if m.anvil.is_none() { return Some(vec![]); } // (assigned within 10 s)
    // (trade_mine keeps the last offer after the window closes: counted outside a trade it was a phantom ware, so six Smiths held claims
    // of 1 "made" for good and never smithed, 2026-11-23)
    // (the toll reserve, toll.rs: a bar is smithed for the book or the stock only while the fleet's Smiths hold more of it than the
    // reserve; a Smith's own bars are capped at what the fleet may spend. A kit for the combat-shift pilots comes out of the Smiths'
    // banked pieces first: make_next)
    let made = { let s = sh.lock(); bar_counts(&s) };
    let bars_free = |o: u16| { let keep = crate::toll::reserve(o); let n = bars_at(o); if keep == 0 { n } else { n.min(crate::toll::spendable(made.get(&o).copied().unwrap_or(0), keep)) } };
    // (a piece a steward reserved, `obj<id>` in the control: never handed out from this bank, the full reserve per holder as toll.rs says)
    let banked = |o: u16| if w.bank_seen { crate::toll::spendable(w.bank.count(o), crate::toll::reserve(o)) } else { 0 };
    let book = if anvil { crate::supply::make_next(&m.name, w.level(STAT_SMITHING), &|o| w.inv.count(o) + if in_trade(w) { w.trade_mine.count(o) } else { 0 }, &banked, &bars_free) } else { None };
    let make = book.as_ref().filter(|mk| mk.left > 0);
    // no open order: the stock's next piece (stock.rs, slice 2), from the bars this Smith holds or banks. Iron for xp only in
    // an iron surplus (iron_in_surplus, backlog 50: 45,123 iron platebodies sat unused when iron was short, 2026-11-25), and only the xp lead
    // with no steel, mithril or adamant bar to smith (stock.rs pick_iron): with nothing under target the Smith waits for bars at the anvils
    // (xp only from bars the fleet holds over XP_RESERVE + the toll reserve: toll.rs, audit F3)
    let stock = if anvil && make.is_none() && book.as_ref().is_none_or(|mk| mk.withdraw == 0) { let s = sh.lock();
        crate::stock::pick_iron(w.level(STAT_SMITHING), &bars_free, &|o| crate::stock::have(&s, o), xp_lead(&s).as_deref() == Some(m.name.as_str()),
            &|b| crate::stock::xp_room(b, made.get(&b).copied().unwrap_or(0), crate::toll::reserve(b)), iron_in_surplus(s.fleet.stock_of(CERT_IRON))) } else { None };
    // a second iron Smith (iron_second) smiths iron for xp when it has no stock piece to make (only the lead takes the other bars)
    let stock = stock.or_else(|| if anvil && make.is_none() && book.as_ref().is_none_or(|mk| mk.withdraw == 0) && iron_second(&sh.lock(), &m.name) { crate::stock::iron_piece(w.level(STAT_SMITHING), bars_free(IRON_BAR)) } else { None });
    if anvil { crate::stock::set_making(&m.name, stock.map(|g| g.obj)); }
    let target = make.map(|mk| mk.gear).or(stock);
    let (bar, per) = match target.and_then(|g| g.smith.as_ref()) {
        Some(sm) => (sm.bar.unwrap_or(STEEL_BAR), sm.bars),
        // (the bar the stock waits for: what the courier's bar runs bring, fleet.rs anvil_short)
        None => { let s = sh.lock(); crate::stock::bars_wanted(w.level(STAT_SMITHING), &|o| crate::stock::have(&s, o)).first().copied().unwrap_or((STEEL_BAR, 2)) }
    };
    let (bars, notes) = (w.inv.count(bar), sites().trades.iter().map(|t| w.inv.count(t.cert)).sum::<u32>());
    if w.bank_seen { sh.lock().fleet.bar_bank.insert(m.name.clone(), BARS.iter().map(|b| (*b, w.bank.count(*b))).collect()); }
    let bank_bars = if w.bank_seen { w.bank.count(bar) } else { 0 };
    // DIAG (2026-12-16, backlog 51): a furnace Smith at the surplus cap gets no iron load; once per 10 min, so the cap can be seen live
    if !anvil && w.bank_seen && w.bank.count(IRON_BAR) >= FURNACE_IRON_CAP {
        static CAPD: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
        let due = { let mut d = CAPD.lock(); let due = d.get(&m.name).is_none_or(|t| t.elapsed() > Duration::from_secs(600)); if due { d.insert(m.name.clone(), Instant::now()); } due };
        if due { let mut s = sh.lock(); let (surplus, n) = (iron_in_surplus(s.fleet.stock_of(CERT_IRON)), w.bank.count(IRON_BAR));
            s.event(format!("{}: DIAG furnace iron bank {n} bars (cap {}, surplus {surplus}): {}", m.name, if surplus { FURNACE_IRON_CAP_SURPLUS } else { FURNACE_IRON_CAP },
                if n >= if surplus { FURNACE_IRON_CAP_SURPLUS } else { FURNACE_IRON_CAP } { "at the cap, no iron load" } else { "under the cap" })); }
    }
    // BACKLOG 56: bars smelted (a furnace Smith's pack rising) and the chain's DIAG line, every barflow::WINDOW
    if !anvil { for b in BARS { crate::barflow::observe_pack(&m.name, b, w.inv.count(b)); } }
    if let Some((secs, smelted, desks)) = crate::barflow::take_window(false) { let mut s = sh.lock(); let line = bar_flow_line(&s, secs, &smelted, &desks, &crate::barflow::take_runs()); s.event(line); }
    let smelt = loaded_recipe(w);
    // Packs carry only the work (user, 2026-11-20: "smith inventories only filled with ore"): a smelter carries iron
    // ore and nothing else (the furnace needs no hammer: smelting.rs2 never checks for one; a hammer, coins and up to
    // three spare pickaxes left Vera Hewer 15 ore a trip), a smith at the anvils its hammer and bars. Everything else
    // (products, coins, pickaxes, gems, event junk) goes in the bank, and the hammer comes back out at Varrock.
    // (book wares waiting for a courier stay in the pack at every bank step: a Smith deposited its finished pieces at the
    // smelter's bank, and they were never delivered)
    let wares = if !anvil { vec![] } else { crate::supply::keep_wares(&m.name, &w.inv.slots.iter().flatten().map(|(o, _)| *o).collect::<Vec<_>>(), &|o| w.inv.count(o)) };
    // (and the stock notes it just took out for the courier, stock.rs hand_ops)
    let hand_certs = anvil && crate::stock::keep_certs(&m.name);
    // (a top-level Smith's bar notes for the xp lead stay in the pack: handback_bar)
    let hb = if anvil { let s = sh.lock(); handback_bar(&s, &m.name) } else { None };
    let hb_cert = hb.map(bar_cert);
    let junk_ops = |keep: &[u16]| -> Vec<BankOp> {
        let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keep.contains(o) && !wares.contains(o) && Some(*o) != hb_cert && !(hand_certs && crate::stock::is_cert(*o))).collect();
        v.sort(); v.dedup(); v.into_iter().map(BankOp::DepositAll).collect()
    };
    // smith only once everything is smelted (2026-11-17: at 15-19 a dagger takes 1 bar, so "bars >= per" sent a
    // smelter to Varrock after its first bar with 20+ ore unsmelted), with SMITH_AT bars in all (or nothing left to
    // smelt); at Varrock keep at it until the bars run out
    let all_bars = bank_bars + bars + w.inv.count(bar_cert(bar));
    let smithing = anvil && target.is_some() && all_bars >= per;
    // DIAG (2026-12-12): an anvil Smith with nothing to smith, once per 2 min: why the xp lead gets no bars (fix fb708a91 did not move it)
    if anvil && !smithing {
        static DIAG: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
        let due = { let mut d = DIAG.lock(); let due = d.get(&m.name).is_none_or(|t| t.elapsed() > Duration::from_secs(120)); if due { d.insert(m.name.clone(), Instant::now()); } due };
        if due {
            let mut s = sh.lock();
            let lead = xp_lead(&s);
            let per_bar: Vec<String> = [ADAMANT_BAR, MITHRIL_BAR, STEEL_BAR, IRON_BAR].iter().map(|b| format!("{b}: made {} keep {} free {} wants {} bank {} pack {}+{}n", made.get(b).copied().unwrap_or(0),
                crate::stock::xp_keep(*b, crate::toll::reserve(*b)), bars_free(*b), anvil_wants_bars(w, *b), if w.bank_seen { w.bank.count(*b) } else { 0 }, w.inv.count(*b), w.inv.count(bar_cert(*b)))).collect();
            let courier = crate::supply::station_courier(&s);
            let cinv = courier.as_ref().and_then(|c| s.live.get(c)).map(|l| l.inv.iter().filter(|(o, n)| *n > 0 && bar_type(*o).is_some()).copied().collect::<Vec<_>>());
            let load = crate::supply::anvil_bar_load(&s, &crate::supply::anvil_bar_desk(), &m.name);
            let line = format!("{}: DIAG smith idle: lead {:?} level {} bank_seen {} target {:?} book {:?} making stock {:?} supply {:?} · {} · courier {:?} holds {:?} load {:?} · holds_bars_to_smith {} desk-line {}",
                m.name, lead, w.level(STAT_SMITHING), w.bank_seen, target.map(|g| &g.name), book.as_ref().map(|b| (&b.gear.name, b.left, b.withdraw)), crate::stock::making(&m.name).map(|g| &g.name), crate::supply::making(&m.name).map(|g| &g.name),
                per_bar.join(" | "), courier, cinv, load, holds_bars_to_smith(w), crate::desk::in_line_locked(&s, &crate::supply::anvil_bar_desk(), &m.name));
            s.event(line);
        }
    }
    // the Carrier's noted bars (supply.rs anvil_bar_desk): into the bank (a deposit un-notes them), the book's bar out unnoted
    if anvil && BARS.iter().any(|b| Some(bar_cert(*b)) != hb_cert && w.inv.count(bar_cert(*b)) > 0) {
        let (bid, bx, bz) = VAR_W_BOOTH;
        let v = go(rt, w, (bx - 1, bz), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let mut ops = junk_ops(&[HAMMER, bar, book.as_ref().map_or(0, |mk| mk.gear.obj)]);
        ops.push(BankOp::Withdraw { obj: bar, got: bar, noted: false, min: 1 });
        sh.lock().event(format!("{}: bar carry: notes into the bank, bar {bar} out", m.name));
        return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }]);
    }
    // a book claim the Smith's bank holds (a kit's steel platebody from the xp lead's 8,690): out of the bank, unnoted, then handed to
    // the courier at the anvils like a fresh one (the think's ware_in handover)
    if let Some(mk) = book.as_ref().filter(|mk| mk.withdraw > 0) {
        let (bid, bx, bz) = VAR_W_BOOTH;
        let v = go(rt, w, (bx - 1, bz), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        // (the bars go in too, as for the stock hand-over: a pack of 27 bars and a hammer has no slot for the pieces. The next smithing
        // bank step takes them out again)
        let mut ops = junk_ops(&[HAMMER]);
        ops.push(BankOp::WithdrawN { obj: mk.gear.obj, n: w.inv.count(mk.gear.obj) + mk.withdraw });
        sh.lock().event(format!("{}: SUPPLY smith withdraws {} {} from its bank for the book", m.name, mk.withdraw, mk.gear.name));
        return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }]);
    }
    if anvil && !smithing && !w.bank_seen {
        // the bank not looked at yet (a fresh login): open it before waiting for bars
        let (bid, bx, bz) = VAR_W_BOOTH;
        let v = go(rt, w, (bx - 1, bz), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops: vec![], timeout: 30 }]);
    }
    // the stock pieces banked here go to the courier at the anvils as notes (stock.rs): out noted once HAND_MIN are in
    if anvil && crate::stock::hand_due(&m.name, w, { let s = sh.lock(); crate::supply::station_courier(&s).is_some() }, &|o| crate::stock::wanted(&sh.lock(), o)) {
        let (bid, bx, bz) = VAR_W_BOOTH;
        let v = go(rt, w, (bx - 1, bz), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        // (the bars go in too: a pack of 27 bars and a hammer has no slot for the notes, and every withdraw timed out at op 0; live
        // 2026-11-25, once RAISE kept the anvils smithing. The next smithing bank step takes them out again)
        let mut ops = junk_ops(&[HAMMER]);
        ops.extend(crate::stock::hand_ops(&m.name, w, &|o| crate::stock::wanted(&sh.lock(), o)));
        return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }]);
    }
    // a top-level Smith's banked bars back to the xp lead: out as notes (the courier takes BAR_GIVE a trade, the think's ware_in handover)
    if let Some(b) = hb.filter(|b| anvil && !smithing && w.bank_seen && w.inv.count(bar_cert(*b)) == 0 && w.bank.count(*b) > ANVIL_BUF) {
        if crate::stock::back_due(&m.name) {
            let (bid, bx, bz) = VAR_W_BOOTH;
            let v = go(rt, w, (bx - 1, bz), &[], 3)?;
            if !v.is_empty() { return Some(v); }
            let mut ops = junk_ops(&[HAMMER]);
            ops.push(BankOp::Withdraw { obj: b, got: bar_cert(b), noted: true, min: 1 });
            crate::stock::back_mark(&m.name);
            sh.lock().event(format!("[rcarmy] {}: BARS back to the lead: {} x {b} out as notes, {} a trade", m.name, w.bank.count(b), crate::supply::BAR_GIVE));
            return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }]);
        }
    }
    if anvil && !smithing {
        // no bars of this kind in the pack or the bank: wait beside the anvils for the courier's bars (the think joins the
        // bar desk; a Smith never goes to the furnace)
        let v = go(rt, w, crate::supply::STATION, &[], 5)?;
        let open = target.is_some() || { let s = sh.lock(); !crate::stock::bars_wanted(w.level(STAT_SMITHING), &|o| crate::stock::have(&s, o)).is_empty() };
        sh.lock().live.entry(m.name.clone()).or_default().state = if open { format!("waiting for bars at the anvils (need {per} of {bar})") } else { "no book order and the stock is full: idle at the anvils".into() };
        return Some(v);
    }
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
            let [aid, ax, az] = smith_anvil(&sh.lock(), sm, &m.name);
            let v = go(rt, w, (ax, az), &[], 3)?;
            if !v.is_empty() { return Some(v); }
            // a book item: one at a time ("Make 1", smith_ui), done when the product is in the pack
            if let Some(mk) = make {
                return Some(vec![
                    Action::UseOnLoc { id: aid as u16, x: ax, z: az, obj: bar, until: Cond::CountBelow(bar, bars), timeout: 20 },
                    Action::Wait { until: Cond::Any(vec![Cond::AtLeast(mk.gear.obj, mk.held + 1), Cond::Msg("Congratulations")]), timeout: 30 },
                ]);
            }
            // a stock piece: "Make 10" (smith_ui), done when 10 are made, the bars run short, or a level-up box stops it
            let left = (bars as i64 - (per * 10) as i64 + 1).max(1) as u32;
            return Some(vec![
                Action::UseOnLoc { id: aid as u16, x: ax, z: az, obj: bar, until: Cond::CountBelow(bar, bars), timeout: 20 },
                Action::Wait { until: Cond::Any(vec![Cond::CountBelow(bar, left), Cond::CountBelow(bar, per), Cond::Msg("Congratulations")]), timeout: 60 },
            ]);
        }
        // bank the products, take out bars (all of them that fit, or the rest)
        let (bid, bx, bz) = VAR_W_BOOTH;
        // the booths (a column at x 3186) are served from the west: (bx, bz + 1) is counter, which web walking can't
        // reach ("no path … to 0,3186,3437~3", Una Wright 2026-11-17)
        let v = go(rt, w, (bx - 1, bz), &[], 3)?;
        if !v.is_empty() { return Some(v); }
        let made = book_piece_kept(book.as_ref().map(|mk| mk.gear.obj), &wares);
        let mut ops = junk_ops(&[HAMMER, bar, made]);
        ops.push(BankOp::WithdrawOne(HAMMER));
        // min counts the bars already in the pack: a Smith holding 2 with 3 in the bank (5 in all) skipped a min-5 withdraw and looped (livelock, 2026-11-22)
        ops.push(BankOp::Withdraw { obj: bar, got: bar, noted: false, min: per.saturating_sub(w.inv.count(bar)).max(1) });
        return Some(vec![Action::BankOps { booth: (bid, bx, bz), ops, timeout: 60 }]);
    }
    // smelt: a loaded pack → the furnace, one use per bar (the ore goes either way; half the iron becomes bars; with 2+ coal
    // in the pack an iron ore makes steel, smelting.rs2)
    let [fid, fx, fz] = FAL_FURNACE;
    if let Some(r) = smelt {
        let v = go(rt, w, (fx, fz), &cands("furnace", &["falbank"]), 3)?;
        if !v.is_empty() { return Some(v); }
        let held = w.inv.count(r.ore);
        return Some(vec![Action::UseOnLoc { id: fid as u16, x: fx, z: fz, obj: r.ore, until: Cond::CountBelow(r.ore, held), timeout: 20 }]);
    }
    // bank: everything in, then the next recipe's load out (the Quartermaster's notes un-note on deposit): iron by the
    // pack-full, steel and mithril the exact ore and coal counts of a full pack
    let next = { let s = sh.lock(); let made = bar_counts_with_couriers(&s);
        let lvl = w.level(STAT_SMITHING);
        // the book's bar first (the order being made needs steel or mithril bars), else the mix
        let wanted = make.and_then(|mk| mk.gear.smith.as_ref()).and_then(|sm| sm.bar).filter(|b| w.inv.count(*b) + if w.bank_seen { w.bank.count(*b) } else { 0 } < per)
            .and_then(|b| sites().recipes.iter().find(|r| r.bar == b && r.level <= lvl && r.sec.is_some() && recipe_full(r, &|o| smelter_have(w, o))));
        wanted.or_else(|| pick_recipe(&sites().recipes, lvl, &|o| smelter_have(w, o), &|b| made.get(&b).copied().unwrap_or(0))) };
    if bars > 0 || notes > 0 || !w.bank_seen || next.is_some() || w.inv.slots.iter().flatten().next().is_some() {
        let v = to_qm(rt, w)?;
        if !v.is_empty() { return Some(v); }
        let mut ops = junk_ops(&[]);
        match next {
            Some(r) if r.sec.is_none() => ops.push(BankOp::Withdraw { obj: r.ore, got: r.ore, noted: false, min: 1 }),
            Some(r) => { let (o, c) = r.loads(); ops.push(BankOp::WithdrawN { obj: r.ore, n: o }); if let Some(x) = r.sec { ops.push(BankOp::WithdrawN { obj: x, n: c }); } }
            None => {}
        }
        return Some(vec![Action::BankOps { booth: sites().booth(), ops, timeout: 60 }]);
    }
    // nothing anywhere: the Quartermaster's ore desk (think: smelter_needs_ore → desk::partner_tick)
    to_qm(rt, w)
}

// ---------------------------------------------------------------- the fish desk (cooks at the Rimmington range/fire)
/// the Rimmington desk: the first fishing site with cooking locs and the shrimps/anchovies ids (no `raw` list)
fn cook_site() -> Option<&'static Site> { sites().sites.iter().find(|x| x.kind == "fish" && !x.cook.is_empty() && x.raw.is_empty()) }
/// the desk a member works (a fishing site with a range): its site's own, or the site's `desk`; the Rimmington desk for a
/// member with neither. Cooks and Fishers of one desk trade only among themselves (fish_tiers: the Fishing Guild has its own)
pub(crate) fn desk_site_of(s: &Shared, name: &str) -> Option<&'static Site> {
    let site = s.roster.iter().find(|m| m.name == name).and_then(|m| m.site.as_deref()).and_then(|n| sites().site(n));
    site.and_then(|x| x.desk.as_deref()).and_then(|n| sites().site(n)).or(site).filter(|x| x.kind == "fish" && !x.cook.is_empty()).or_else(cook_site)
}
/// a desk's Cooks in name order (the dealing of ranges is by position)
fn desk_cooks<'a>(s: &'a Shared, desk: &Site) -> Vec<&'a str> {
    let mut cooks: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && desk_site_of(s, &m.name).is_some_and(|d| d.name == desk.name)).map(|m| m.name.as_str()).collect();
    cooks.sort();
    cooks
}
/// a cook's range/fire: the desk's cooks in name order, dealt round the site's cooking locs
fn cook_station(s: &Shared, name: &str) -> Option<[i32; 3]> {
    let site = desk_site_of(s, name)?;
    let cooks = desk_cooks(s, site);
    let i = cooks.iter().position(|n| *n == name)?;
    Some(site.cook[i % site.cook.len()])
}
/// inside the fish desk's room (the desk site's cook_room; without one, within 6 of the range)
fn in_room(site: &Site, p: Option<(i32, i32, u8)>) -> bool {
    p.is_some_and(|(x, z, l)| l == 0 && match site.cook_room {
        Some([x0, z0, x1, z1]) => x >= x0 && x <= x1 && z >= z0 && z <= z1,
        None => site.cook.iter().any(|c| (x - c[1]).abs().max((z - c[2]).abs()) <= 6),
    })
}
/// where the line waits and idle cooks stand
fn wait_tile(site: &Site) -> Option<(i32, i32)> { site.cook_wait.map(|w| (w[0], w[1])).or_else(|| site.cook.first().map(|c| (c[1], c[2]))) }
/// cooks of this desk online and in the room
fn ready_cooks(s: &Shared, site: &Site) -> Vec<(String, u16)> {
    desk_cooks(s, site).into_iter()
        .filter_map(|n| { let l = s.live.get(n)?; if l.online && in_room(site, l.pos) { Some((n.to_string(), l.pid?)) } else { None } }).collect()
}
/// fishers in the one line that belong to this desk
fn line_len(s: &Shared, site: &Site) -> usize { s.fleet.fish_line.iter().filter(|n| desk_site_of(s, n).is_some_and(|d| d.name == site.name)).count() }
/// the line has room: shorter than COOK_LINE per cook at the desk
fn line_open(s: &Shared, site: &Site) -> bool { let n = ready_cooks(s, site).len(); n > 0 && line_len(s, site) < n * COOK_LINE }
/// where a full fisher should take its catch: the room's waiting tile, if the line has room
fn cook_for(s: &Shared, site: &Site) -> Option<(i32, i32)> { if line_open(s, site) { wait_tile(site) } else { None } }
/// what a guild Fisher banks at every visit besides its catch: everything but the one tool of its spot (user, 2026-11-25: "they
/// can probably get away with just holding the tool they are using and nothing else": coins, food, the other tool, event junk
/// and notes go in, and 27 slots are fish)
pub(crate) fn pantry_junk(w: &World, site: &Site, tool: Option<u16>) -> Vec<u16> {
    let keep = |o: u16| Some(o) == tool || site.raw_ids().contains(&o);
    let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !keep(*o)).collect();
    v.sort(); v.dedup();
    v
}
/// the cook serving this fisher right now
fn serving(s: &Shared, name: &str) -> Option<String> { s.fleet.cook_desks.iter().find(|(_, d)| d.current.as_deref() == Some(name)).map(|(c, _)| c.clone()) }
fn raw_count(inv: &[(u16, u32)], raw: &[u16]) -> u32 { inv.iter().filter(|(o, _)| raw.contains(o)).map(|(_, n)| *n).sum() }

/// A fisher at the desk: join the one line, wait for a cook to call it, then give all raw fish.
fn fish_give_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ft: &mut FTrade) {
    let cook_pid = {
        let mut s = sh.lock();
        match serving(&s, name) {
            Some(c) => s.live.get(&c).and_then(|l| l.pid),
            None => {
                if in_trade(w) { return; }
                if !s.fleet.fish_line.iter().any(|n| n == name) { s.fleet.fish_line.push_back(name.into()); }
                // wait in line like the RC runners: k-th in line on tile k of the room's line
                let desk = desk_site_of(&s, name);
                let k = s.fleet.fish_line.iter().filter(|n| desk_site_of(&s, n).map(|d| &d.name) == desk.map(|d| &d.name)).position(|n| n == name).unwrap_or(0);
                drop(s);
                if let Some(site) = desk { crate::line::stand(&site.name, k, w, out, &mut ft.moved); }
                return;
            }
        }
    };
    let Some(pid) = cook_pid else { return };
    let raw: Vec<u16> = { let s = sh.lock(); desk_site_of(&s, name).map(|d| d.raw_ids().to_vec()).unwrap_or_else(|| RAW_FISH.to_vec()) };
    if in_trade(w) { ft.seen = Some(Instant::now()); }
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            let mut all_in = true;
            for o in raw.iter().copied() {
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
    let mut s = sh.lock();
    let Some(t) = s.fleet.cook_desks.get(name).and_then(|d| d.done_at) else { return };
    let raw = desk_site_of(&s, name).map(|d| d.raw_ids().to_vec()).unwrap_or_else(|| RAW_FISH.to_vec());
    let got = raw_count(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>(), &raw);
    if in_trade(w) || (got == 0 && t.elapsed() < Duration::from_secs(2)) { return; }
    let d = s.fleet.cook_desks.entry(name.into()).or_default();
    d.done_at = None; let p = d.current.take().unwrap_or_default();
    s.fleet.fish_in += got as u64;
    s.event(format!("fish desk: {name} ← {got} raw fish from {p}"));
}

/// A cook at its station with nothing to cook: take the next fisher in its line, answer its request, accept the fish.
fn cook_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ft: &mut FTrade) {
    let mut s = sh.lock();
    // room for a load (a cooked fish or two still on its way to the floor: the next fisher that fits, or the next think)
    let free = |_: &[(u16, u32)]| w.free_slots() as u32;
    // a finished trade is booked by cook_book (every think: the cook leaves the desk to cook as soon as the fish land)
    if s.fleet.cook_desks.get(name).is_some_and(|d| d.done_at.is_some()) { return; }
    // Believe the window (2026-12-11): a fisher's window that opens after the 15 s pick timeout (or any clear) of its pair is the
    // pair's trade still: both sides closed it as an orphan 5 s later (Nils Tanner/Gwen Baker, Siv Hewer/Vera Chandl: the log's
    // "never traded (15 s)" line right before each orphan pair, serving_pairs without them). Adopt the window's Fisher of this desk.
    if in_trade(w) && s.fleet.cook_desks.get(name).is_none_or(|d| d.current.is_none()) {
        let adopt = crate::desk::window_partner(w).and_then(|p| s.roster.iter().find(|m| m.job == Job::Fisher && !m.retired && m.name.eq_ignore_ascii_case(&p)
            && desk_site_of(&s, &m.name).map(|d| &d.name) == desk_site_of(&s, name).map(|d| &d.name)).map(|m| m.name.clone()));
        if let Some(f) = adopt {
            s.fleet.fish_line.retain(|n| n != &f);
            let d = s.fleet.cook_desks.entry(name.into()).or_default();
            d.current = Some(f.clone()); d.picked = Some(Instant::now()); *ft = FTrade::default();
            s.event(format!("fish desk: {name} adopted the open window with {f} (its pair had been cleared)"));
        }
    }
    if s.fleet.cook_desks.get(name).is_none_or(|d| d.current.is_none()) {
        // the head of the one line that fits (in the room, holding raw fish, a load we have room for)
        let line: Vec<String> = s.fleet.fish_line.iter().cloned().collect();
        let mine = desk_site_of(&s, name);
        let raw = mine.map(|d| d.raw_ids().to_vec()).unwrap_or_else(|| RAW_FISH.to_vec());
        let mut next = None; let mut keep = VecDeque::new();
        for c in line {
            let Some(l) = s.live.get(&c) else { continue };
            if !l.online { continue; }
            // another desk's fisher stays in the line for its own cooks
            if desk_site_of(&s, &c).map(|d| &d.name) != mine.map(|d| &d.name) { keep.push_back(c); continue; }
            let n = raw_count(&l.inv, &raw);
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
    let raw_ids: Vec<u16> = desk_site_of(&s, name).map(|d| d.raw_ids().to_vec()).unwrap_or_else(|| RAW_FISH.to_vec());
    drop(s);
    if in_trade(w) { ft.seen = Some(Instant::now()); }
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            // we take, we don't give: the food went on the floor as we cooked (user, 2026-11-17)
            let all_in = w.trade_mine.used() == 0;
            if all_in && raw_ids.iter().any(|o| w.trade_other.count(*o) > 0) && (!ft.acc_main || ft.due(3000)) {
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
    /// the Quartermaster's note counts at the last think outside a trade (ore_in books the rises)
    qm_stock: Option<HashMap<u16, u32>>,
    ui_seen: (Option<u16>, Option<u16>, Instant), last_dismiss: Instant, last_wield: Instant,
    /// a fisher at the fish desk since (COOK_WAIT)
    desk_since: Option<Instant>,
    /// food drops sent while walking: (slot, when), so a slot isn't sent again before the inventory update lands
    food_drops: Vec<(usize, Instant)>,
    /// last furnace/anvil menu click (smith_ui)
    smith_click: Option<Instant>,
    /// the shared trade engine's per-session control (swarm::desk)
    dctl: crate::desk::DeskCtl,
    /// a Smith's trade control as a book deliverer (supply::deliver_serve)
    give: crate::desk::DeskCtl,
    /// the trout Fisher's feather meet (chatmarket::meet_tick, questsupply.rs)
    meet: crate::desk::DeskCtl,
    /// a combat-shift pilot taking its kit from the armour courier (farm::kit_tick, supply::fighter_tick)
    kit: crate::desk::DeskCtl }
impl Default for Sess {
    fn default() -> Self { let n = Instant::now(); Sess { ft: FTrade::default(), rot: Rot::default(), fails_row: 0, backoff: n, trade_since: None, trade_seen: None, qm_stock: None,
        ui_seen: (None, None, n), last_dismiss: n, last_wield: n, desk_since: None, food_drops: vec![], smith_click: None, dctl: Default::default(), give: Default::default(), meet: Default::default(), kit: Default::default() } }
}

/// Everything a fleet bot does in one think. rcarmy's session has already handled hot reload, pause and shutdown.
/// Some(reason) ends the session (it relogs).
pub fn think(name: &str, w: &mut World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ss: &mut Sess, ev: &mut EventCtl) -> Option<String> {
    let m = sh.lock().roster.iter().find(|m| m.name == name).cloned()?;
    let msgs: Vec<String> = w.messages.drain(..).collect();
    // events::interrupt reads the strange plant's answers from w.messages: draining them here hid every "not here for you" and
    // "You pick the fruit" from it, so no try was ever answered, the first trier kept the rotation's turn, and the owner died
    // beside an unpicked plant (Wyn Weaver, 2026-11-22: 109 tries, 0 answers)
    // (and the trade requests: the hand-over receiver below answers only one it sees in w.messages; b2533151 retained them after this drain had already dropped them, so Gus Fisher still never answered Ned Smith, 2026-11-30)
    w.messages.extend(msgs.iter().filter(|m| m.contains("not here for you") || m.contains("You pick the fruit") || m.ends_with(":tradereq:")).cloned());
    for msg in &msgs {
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Treasurer { crate::desk::heard_request(sh, &[&coin_in_desk(), &coin_out_desk()], who, w.frames); } }
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Smith { crate::desk::heard_request(sh, &[&bar_out_desk(), &bar_note_desk()], who, w.frames); } }
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Cutler { crate::desk::heard_request(sh, &[&knife_desk()], who, w.frames); } }
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Carrier { crate::courier::heard_request(sh, name, w, who); } }
        if let Some(who) = msg.strip_suffix(":tradereq:") { if m.job == Job::Quartermaster { crate::desk::heard_request(sh, &[&qm_iron_desk(), &qm_in_desk()], who, w.frames); } }
        if m.job == Job::Cook {
            if let Some(who) = msg.strip_suffix(":tradereq:") {
                sh.lock().fleet.cook_desks.entry(name.into()).or_default().req = Some((who.to_string(), Instant::now()));
                let owner = cook_food_owner(&sh.lock()).as_deref() == Some(name);
                if owner { crate::desk::heard_request(sh, &[&cook_food_desk()], who, w.frames); }
                // the pantry's owner (pantry.rs) answers on its two desks
                let pantry = { let s = sh.lock(); desk_site_of(&s, name).filter(|d| crate::pantry::is_pantry(d) && crate::pantry::owner(&s, d).as_deref() == Some(name)) };
                if let Some(d) = pantry { crate::desk::heard_request(sh, &[&crate::pantry::in_desk(d), &crate::pantry::out_desk(d)], who, w.frames); }
            }
            if msg.contains("Accepted trade") { let mut s = sh.lock(); let d = s.fleet.cook_desks.entry(name.into()).or_default(); if d.current.is_some() { d.done_at = Some(Instant::now()); } }
        }
        // the server says "Oh dear you are dead!" (no comma)
        if msg.contains("you are dead") {
            let killer = w.killer_npc();
            let key = format!("{} / {}", m.site.clone().unwrap_or_else(|| format!("{:?}", m.job)), killer.map(|k| k.to_string()).unwrap_or_else(|| "?".into()));
            let mut s = sh.lock();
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
            let shift = crate::farm::shift_died(name).map(|f| format!("; on shift, food {f}")).unwrap_or_default();
            s.event(format!("{name}: DIED near {:?} ({:?} at {:?}; nearest npc {killer:?}; doing {}; last flee {}; hp {:?}{shift})", w.pos(), m.job, m.site, exec.label(), ev.flee_note(), w.stats.get(&3)));
        }
        if msg.contains("can't reach") {
            // a resource behind a fence: skip it fleet-wide (rocks/trees of the work sites only)
            if let Some(Action::OpLoc { id, x, z, .. }) = exec.current.clone() {
                // drop our own click now (the server ended the interaction): the next step takes another loc instead
                // of resending this one until the timeout
                let (ours, _) = { let mut s = sh.lock(); let r = gather::on_refused(name, (id, x, z), &mut ss.rot.gather, &mut s.fleet.claims); if let Some(e) = &r.1 { s.event(e.clone()); } r };
                if ours { exec.set(vec![]); }
            }
        } else if msg.contains("You need") { sh.lock().event(format!("{name}: \"{msg}\"")); }
        // a retool buy at a sold-out shop (shop.rs2): stop asking now, not at the 60 s timeout; retool pickpockets
        // meanwhile (TOOL_OUT).
        if msg.contains("run out of stock") && (matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher) || (m.job == Job::Cook && crate::pantry::fishing(name))) { // (a pantry Cook buying the guild pot: 10 Cooks relogged on Gerrant out of stock, 2026-11-30)
            if let Some(Action::Shop { npc, buy: Some((tool, _)), .. }) = exec.current.clone() {
                if mark_tool_out(npc, tool) { sh.lock().event(format!("{name}: shop npc {npc} is out of {tool}; the gatherer works on for {} min, then tries again", TOOL_OUT_FOR.as_secs() / 60)); }
                out.close_modal(); w.main_if = None; exec.set(vec![]);
            }
        }
    }
    // a site worker whose site is gone (fleet-sites.json regenerated, e.g. a site moved away from aggressive monsters): deal a new one
    if matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher | Job::Thief) && m.site.as_deref().and_then(|n| sites().site(n)).is_none() {
        let mut s = sh.lock();
        // the Unbanked are never dealt a site by the fleet: a siteless one thieves (oath.rs)
        if crate::oath::member(&s, name) {
            let t = lumbridge_site().map(|x| x.name.clone());
            if let Some(mm) = member_mut(&mut s, name) { mm.job = Job::Thief; mm.site = t.clone(); }
            s.event(format!("{name}: Unbanked, site {:?} → {t:?} (thieving)", m.site)); s.save_roster();
            drop(s); exec.set(vec![]); return None;
        }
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
    let m = sh.lock().roster.iter().find(|m| m.name == name).cloned()?;
    // a courier eats every frame and escapes when it can't (courier.rs: the user's food/escape rules)
    // (questing as a guest, the quest role's survival tick eats instead: rcarmy runs it for every active quester)
    if m.job == Job::Carrier && !crate::quest::role::active(name) { crate::courier::tick(name, w, out, exec, sh); }
    // the Ranged trainer eats every frame and escapes when it can't (ranger.rs)
    if m.job == Job::Woodcutter && crate::ranger::is(name) { crate::ranger::tick(name, w, out, exec, sh); }
    if m.job == Job::Carrier { crate::supply::report_held(name, w); }
    // watchdogs: a trade window open 20 s is dead; any other interface stuck 30 s is closed
    if in_trade(w) { ss.trade_seen = Some(Instant::now()); let t = *ss.trade_since.get_or_insert_with(Instant::now);
      // a fish-desk window nobody owns (a hot reload reset the desk's partner mid-trade, 2026-11-19: 10 bots sat 20 s): close it at 5 s
      // (a pantry trade is desk.rs's, with its own timeouts: never an orphan)
      let pantry_bot = { let s = sh.lock(); desk_site_of(&s, name).is_some_and(crate::pantry::is_pantry) };
      // (a delivery or hand-over owns its window: deliver.rs / handover.rs)
      let orphan = !pantry_bot && !crate::deliver::busy(name) && !crate::handover::busy(name) && match m.job {
        // only a fisher holding raw fish is at the fish desk; empty-handed it is paid at the treasury (coin_out), not orphaned (2026-11-21)
        Job::Fisher => { let s = sh.lock(); serving(&s, name).is_none()
            // a full fisher paid at the treasury (coin_out/coin_in) still holds raw fish: that window is the desk's, not an orphan (Ike Fisher, 2026-11-21)
            && [coin_out_desk(), coin_in_desk()].iter().all(|sp| s.desks.get(sp.name).and_then(|d| d.current.as_deref()) != Some(name))
            && raw_count(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>(), desk_site_of(&s, name).map_or(&RAW_FISH[..], |d| d.raw_ids())) > 0 }
        Job::Cook => { let s = sh.lock(); s.fleet.cook_desks.get(name).is_none_or(|d| d.current.is_none()) }
        _ => false };
      let lim = if orphan { 5 } else { 20 };
      if t.elapsed() > Duration::from_secs(lim) {
        if orphan { let mut s = sh.lock();
          let cooks: Vec<String> = s.fleet.cook_desks.iter().filter(|(_, d)| d.current.is_some()).map(|(c, d)| format!("{c}→{}", d.current.clone().unwrap_or_default())).collect();
          let was_cook = s.fleet.cook_desks.contains_key(name);
          // every other desk that holds or queues us (which desk's window is this? 2026-11-22: orphan fishers outside reloads, partner unknown)
          let desk_view: Vec<String> = s.desks.iter().filter(|(_, d)| d.current.as_deref() == Some(name) || d.queue.iter().any(|n| n == name)).map(|(k, d)| format!("{k}:cur={}:me_cur={}:me_q={}", d.current.clone().unwrap_or_default(), d.current.as_deref() == Some(name), d.queue.iter().any(|n| n == name))).collect();
          let msg = format!("{name}: orphan trade with {:?} (other offers {} items {:?}, mine {}) desks [{}]: job {:?} was_cook_desk {was_cook} raw {} line {} line_has_me {} serving_pairs {}", crate::desk::window_partner(w), w.trade_other.used(), w.trade_other.slots.iter().flatten().take(3).collect::<Vec<_>>(), w.trade_mine.used(), desk_view.join(" "), m.job, raw_count(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>(), desk_site_of(&s, name).map_or(&RAW_FISH[..], |d| d.raw_ids())), s.fleet.fish_line.len(), s.fleet.fish_line.iter().any(|x| x == name), cooks.join(","));
          s.event(msg); }
        // (a combat-shift pilot's window in its pen is the armour courier's kit delivery: say so, the fix ledger matches on it)
        let kit = if crate::farm::on_shift(name) && crate::farm::in_pen(w) { format!(" (shift kit, partner {:?})", crate::desk::window_partner(w)) } else { String::new() };
        sh.lock().event(format!("{name}: watchdog: trade window open {lim} s; closing{kit}")); out.close_modal(); w.main_if = None; ss.trade_since = None;
    } } else { ss.trade_since = None; }
    if (w.main_if, w.chat) != (ss.ui_seen.0, ss.ui_seen.1) { ss.ui_seen = (w.main_if, w.chat, Instant::now()); }
    else if (w.main_if.is_some() || w.chat.is_some()) && !in_trade(w) && !exec.in_dialog() && !exec.label().starts_with("bank") && !exec.label().starts_with("fletch") && ss.ui_seen.2.elapsed() > Duration::from_secs(30) {
        // a level-up mesbox (chat 356, no main interface) left over from a dismissal inside a running loop (World keeps chat until
        // cleared; Vera Hewer, Smith mining, every ~23 min, 2026-11-21) is closed silently: the loop it sat behind kept running
        if !(w.main_if.is_none() && w.chat == Some(356) && exec.busy()) {
            sh.lock().event(format!("{name}: watchdog: interface {:?}/{:?} stuck 30 s; closing", w.main_if, w.chat));
        }
        out.resume(); out.close_modal(); w.main_if = None; w.chat = None; ss.ui_seen = (None, None, Instant::now());
    }
    if in_trade(w) && exec.busy() { exec.set(vec![]); }
    // wield the tool (frees a slot; woodcutting/mining work with it worn)
    // (not on a combat shift: a Digger fights with the banked sword it wields there, and the tool back in hand every 3 s made a
    // wield loop; the shift's return_plan unwields the sword, and this wields the pickaxe again)
    if !in_trade(w) && w.chat.is_none() && ss.last_wield.elapsed() > Duration::from_secs(3) && w.region() == Region::Surface && !crate::farm::on_shift(name) && !crate::ranger::is(name)
        && !crate::deliver::busy(name) && !crate::handover::busy(name) {
        let tool = match m.job { Job::Digger | Job::Woodcutter => crate::supply::tool_wield(m.job, w), Job::Smith => Some(BRONZE_PICKAXE), _ => None };
        if let Some(t) = tool { if let Some(slot) = w.inv.first_slot(t) { out.wield_slot(t, slot); ss.last_wield = Instant::now(); } }
    }
    // random events pre-empt the plan; ownership comes from the army's fleet-wide registry
    let on_stage = ev.mime_tick(w, out) || (!in_trade(w) && ev.cube_tick(w, out));
    // mime stage: EventCtl drives it; drop the stale "talk to the Old Man" op (it tripped the exec wedge watchdog)
    if w.region() == Region::MimeStage && exec.busy() { exec.set(vec![]); }
    // a pilot's combat shift starts or ends (farm.rs): a start drops the running gather step so the shift plan takes over.
    // (before the events: after a hot reload the shift restarts here, and a first think without it fled the cow it fought)
    if crate::farm::shift_job(m.job) && { let started = crate::farm::shift_note(name, w, sh).1; let ended = crate::farm::take_ended(name); started || ended } && !in_trade(w) { exec.set(vec![]); }
    if !on_stage {
        let trading = in_trade(w);
        let (owners, plant_turn) = crate::army::events_observe(name, w, sh, ev);
        // (a Fisher or Digger on a combat shift in its pen fights back: farm.rs shifts)
        ev.flee_attackers = m.job.flees_attackers() && !crate::ranger::is(name) && !(crate::farm::shift_job(m.job) && crate::farm::shift_fighting(name, w)) && (!crate::quest::role::active(name) || crate::quest::role::survival(name).is_none());
        ev.poison_care = ev.flee_attackers && m.job != Job::Thief;
        ev.note_target(exec.npc_target());
        if let Some(p) = ev.interrupt(name, w, trading, exec.busy(), &owners, &plant_turn) {
            if trading { out.close_modal(); w.main_if = None; }
            let was = exec.describe(); // before set(): it clears `current`, so the old line always read 'idle' (Iris Fletch died at the Dark Wizards' Tower, 2026-11-23)
            exec.set(p);
            // fled an npc attacking us: leave the locs beside it for a while, so the gather loop doesn't walk straight back
            if let Some((t, x, z)) = ev.fled_from.take() {
                let pool: Vec<crate::claims::Key> = m.site.as_deref().and_then(|n| sites().site(n)).map(|st| keys(&st.locs)).unwrap_or_default();
                let mut s = sh.lock();
                let bad = gather::on_danger(name, (x, z), &pool, &mut ss.rot.gather, &mut s.fleet.claims);
                s.event(format!("{name}: attacked by npc {t} at {x},{z} while exec '{}' (home {:?}, pos {:?}, hp {:?})", was, ss.rot.gather.home, w.pos(), w.stats.get(&3)));
                if !bad.is_empty() { s.event(format!("{name}: npc {t} attacked us at {x},{z}: {} work locs there skipped for {} min", bad.len(), crate::claims::REFUSED_FOR.as_secs() / 60)); }
            }
        }
        // one strange fruit is kept (KEEP): it cures poison (survive::poison_cure); a second is junk
        else if !exec.in_dialog() && ev.housekeeping(w, out, false, trading, if ev.poison_care && w.inv.count(crate::events::OBJ_TRIFFID_FRUIT) <= 1 { &[crate::events::OBJ_TRIFFID_FRUIT] } else { &[] }) == 2 && !exec.label().starts_with("wait") {
            exec.set(vec![Action::Wait { until: Cond::All(vec![Cond::Lacks(crate::events::OBJ_GENIE_LAMP), Cond::Lacks(crate::events::OBJ_PICKAXE_HANDLE)]), timeout: 6 }]);
        }
    }
    // (trade requests stay for the errand below: handover's receiver answers only a request it sees in w.messages, and this drain
    // hid them, so no fleet receiver ever answered its giver: Ned Smith → Bo Chandl 1900 swordfish, 2026-11-30)
    w.messages.retain(|m| m.ends_with(":tradereq:"));
    for l in ev.log.drain(..) { sh.lock().event(format!("{name}: {l}")); }
    // a delivery to the Architect (deliver.rs) or a hand-over (handover.rs: a steward's consolidation, docs/factions/STEWARDS.md
    // "Control keys"), for every fleet job (audit F1: fleet bots never reached deliver::tick). It starts only at a safe moment and
    // then owns the bot: no plan, no desk role, no meet, no drops; only exec and the live status run. The food couriers and the
    // woodcutters keep their own hand-over calls below (their gates know their desks); their deliveries start here.
    if !on_stage {
        let own_handover = m.job == Job::Woodcutter || crate::courier::food::desk_of(&m).is_some();
        let recent = in_trade(w) || ss.trade_seen.is_some_and(|t| t.elapsed() < Duration::from_millis(2500)) || ss.dctl.recent(Duration::from_secs(3));
        let turn = { let s = sh.lock(); crate::desk::turn_of(&s, name) };
        let safe = errand_safe(recent, exec.kind(), turn);
        let errand = (!own_handover && crate::handover::tick(name, w, out, exec, sh, safe && !crate::deliver::busy(name)))
            || crate::deliver::tick(name, w, out, exec, sh, safe && !crate::handover::busy(name));
        if errand {
            match exec.tick(w, out) {
                Status::Failed(why) => { sh.lock().event(format!("{name}: FAIL {why} (on a delivery/hand-over)")); }
                Status::Done => { ss.fails_row = 0; }
                _ => {}
            }
            publish_live(name, &m, w, exec, sh, Some("delivering"));
            w.messages.clear();
            return None;
        }
    }
    // (the trade requests stay again: the woodcutters' and food couriers' hand-over receivers below answer only one they see here, and this clear
    // dropped them: Fen Weaver never answered Pip Steel's 4 s requests for 20+ min, 2026-12-02)
    w.messages.retain(|m| m.ends_with(":tradereq:"));
    if m.job == Job::Cook { cook_book(name, w, sh); }
    let mut at_desk = wants_desk(&m, w);
    // a combat-shift pilot's kit (farm::kit_tick, supply.rs Orderer::Pilot): its orders on the book, and on its shift in its pen the
    // armour courier's delivery (it stands for the trade: no plan, no fight); a skill guardian on shift is left to the events
    if crate::farm::shift_job(m.job) && !on_stage {
        crate::farm::kit_tick(name, w, out, exec, sh, &mut ss.kit);
        if crate::farm::on_shift(name) { crate::farm::shift_guardian(name, w, sh); }
        // (hold_for_pickup, not picking: it refreshes the hold, and a stale one would park the pilot for good)
        if crate::farm::on_shift(name) && crate::supply::hold_for_pickup(name, w) { at_desk = true; }
    }
    // the fish desk: a cook idle at its station; a full fisher standing at a station with a cook there
    let my_desk = if matches!(m.job, Job::Cook | Job::Fisher) { let s = sh.lock(); desk_site_of(&s, name) } else { None };
    let fish_desk = match (m.job, my_desk) {
        // (the guild's Cooks and Fishers trade at the pantry instead: pantry.rs, below)
        (_, Some(d)) if crate::pantry::is_pantry(d) => false,
        (Job::Cook, Some(d)) => { let held = d.held_ids(); w.inv.slots.iter().flatten().all(|(o, _)| held.contains(o) || *o == COINS) && in_room(d, w.pos()) }
        // already in a line, or a cook here with a short one (else plan() drops the catch: no line of 8, 2026-11-17)
        (Job::Fisher, Some(d)) => in_trade(w) || (w.free_slots() == 0 && d.raw_ids().iter().any(|o| w.has(*o)) && {
            let s = sh.lock();
            s.fleet.fish_line.iter().any(|n| n == name) || serving(&s, name).is_some()
                || ((in_room(d, w.pos()) || wait_tile(d).is_some_and(|(x, z)| w.dist(x, z) <= 4)) && line_open(&s, d)) }),
        _ => false,
    };
    let my_raw: Vec<u16> = my_desk.map(|d| d.raw_ids().to_vec()).unwrap_or_else(|| RAW_FISH.to_vec());
    if m.job == Job::Fisher {
        if fish_desk && !in_trade(w) {
            if ss.desk_since.get_or_insert_with(Instant::now).elapsed() > COOK_WAIT {
                // waited too long: out of every line, drop the catch, back to fishing
                let mut s = sh.lock();
                s.fleet.fish_line.retain(|n| n != name);
                for d in s.fleet.cook_desks.values_mut() { if d.current.as_deref() == Some(name) { d.current = None; } }
                s.fleet.fish_dropped += raw_count(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>(), &my_raw) as u64;
                s.event(format!("{name}: fish desk wait over {} s; dropping the catch", COOK_WAIT.as_secs()));
                drop(s);
                exec.set(vec![Action::Drop { keep: KEEP.to_vec() }]);
                ss.desk_since = None;
            }
        } else if !fish_desk { ss.desk_since = None; }
    }
    at_desk |= fish_desk && !exec.busy();
    // the pantry at the Fishing Guild (pantry.rs): its owner at the booth; a Fisher with its catch or an empty Cook near it
    let pantry_win = in_trade(w) || ss.trade_seen.is_some_and(|t| t.elapsed() < Duration::from_millis(2500));
    let pantry_site = my_desk.filter(|d| crate::pantry::is_pantry(d));
    let pantry_owner = pantry_site.and_then(|d| crate::pantry::owner(&sh.lock(), d));
    let pantry_role: Option<(&'static Site, String, Option<bool>)> = match (pantry_site, pantry_owner.clone()) {
        (Some(d), Some(o)) => {
            let st = crate::pantry::stand(d);
            let near = |r: i32| w.region() == Region::Surface && w.pos().is_some_and(|p| p.2 == 0) && w.dist(st.0, st.1) <= r;
            let holds = |ids: &[u16]| w.inv.slots.iter().flatten().any(|(o, _)| ids.contains(o));
            let role = if o == name { near(3).then_some(None) }
                else if m.job == Job::Fisher {
                    // (a Fisher on a combat shift with no food asks the pantry for lobster: `wtb lobster 5`)
                    let sell = crate::pantry::has_stack(w, d, false);
                    let buy = !sell && (crate::farm::wants_pantry_food(name, w) || (pantry_win && crate::chatmarket::ask_dir(name) == Some(true)));
                    (sell || buy || pantry_win).then_some(Some(buy)).filter(|_| near(12))
                }
                // (a Cook with a cooked note stack sells it in, `wts`; one with nothing to cook or draw buys a raw stack, `wtb`)
                else if m.job == Job::Cook && !holds(d.raw_ids()) && !holds(&d.burnt) {
                    // (a Cook fishing for the pantry sells its raw note stacks like a Fisher, and never asks for raw fish)
                    let fishing = crate::pantry::fishing(name);
                    let sell = crate::pantry::has_stack(w, d, true) || (fishing && crate::pantry::has_stack(w, d, false)) || (pantry_win && crate::chatmarket::ask_dir(name) == Some(false));
                    let buy = !sell && !fishing && (pantry_win || (crate::pantry::cook_bank_ops(w, d).is_none() && !crate::pantry::has_stack(w, d, false)));
                    // (mid-window the stack is already out of the pack: the open ask's direction holds until the trade is over)
                    (sell || buy).then_some(Some(!sell)).filter(|_| near(12))
                }
                else { None };
            role.map(|r| (d, o, r))
        }
        _ => None,
    };
    if let Some(d) = pantry_site {
        // a pantry Cook's activity: cook, or fish while the pantry is short (hysteresis: pantry::fish_switch)
        if m.job == Job::Cook && pantry_owner.as_deref() != Some(name) {
            if let Some(e) = crate::pantry::note_mode(name, d, w) { sh.lock().event(e); exec.set(vec![]); }
        }
        // the load traded, or the bot left the pantry: its ask is over
        // (a Cook's sale done, it asks for a raw load: a fresh ask, not the answered sale)
        let flipped = matches!(&pantry_role, Some((_, _, Some(buy))) if crate::chatmarket::ask_dir(name).is_some_and(|a| a != *buy));
        if (pantry_role.is_none() || flipped) && !pantry_win { crate::pantry::done(name, d, sh); }
    }
    if pantry_role.is_some() && !exec.busy() { at_desk = true; }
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
            let mut s = sh.lock();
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
    let coin_target = sh.lock().fleet.coin_need.get(name).copied();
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
                let mut s = sh.lock();
                let why = coins_unpayable(&s, w, t).or_else(|| coin_wait_over(name).then(|| format!("unpaid for {} min", COIN_WAIT_MAX.as_secs() / 60)));
                match why {
                    None => Some(t),
                    Some(why) => { s.fleet.coin_need.remove(name); s.event(format!("{name}: no coins from the treasury ({why}); its need of {t} is dropped, retool gets them another way")); None }
                }
            }
        }
        _ => { coin_wait_end(name); coin_target }
    };
    // the Unbanked never trade the Charter's treasury: only Oathbreaker deals with other houses, and only at the Ditch
    // Exchange (docs/FACTIONS.md). Their coins stay their own.
    let unbanked = crate::oath::member(&sh.lock(), name);
    let coin_role: Option<(&crate::desk::DeskSpec, crate::desk::Load)> = match m.job {
        _ if unbanked => None,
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
        // (a toll-pile hand-in is due or under way: the plan withdraws the bars first, tollpile.rs)
        let pile = crate::tollpile::busy(name) || { let s = sh.lock(); crate::tollpile::due(&s, &m, w) };
        let wants = !pile && smelter_needs_ore(w) && w.dist(spec.at.0, spec.at.1) <= spec.radius && (in_trade(w) || qm_smelt_load(&sh.lock(), w.level(STAT_SMITHING), if w.bank_seen { w.bank.count(IRON_BAR) } else { 0 }).is_some());
        if wants && !exec.busy() { at_desk = true; }
        else if !wants && !in_trade(w) && crate::desk::in_line(sh, &spec, name) { crate::desk::leave(sh, &spec, name); }
    }
    // an armour courier delivering a book ware beside its Steel (supply.rs): the trade runs after the handover desk
    let book_give = m.job == Job::Carrier && !on_stage && crate::supply::giving(name, w, sh);
    if book_give { at_desk = true; }
    // a Carrier on a bar run (courier.rs ware_plan registered `bar_carry`): at the Falador bar spot, take the keeper's noted stack
    let note_spec = bar_note_desk();
    let bar_run: Option<(String, u16)> = if m.job == Job::Carrier && !on_stage && w.region() == Region::Surface && w.dist(note_spec.at.0, note_spec.at.1) <= note_spec.radius {
        let bar = sh.lock().fleet.bar_carry.get(name).copied();
        match bar {
            // paid: out of the line only; the keeper books the trade on its own think (`leave` would clear its turn first)
            // (or the run is over: no keeper came in CARRY_MAX)
            Some(b) if (w.inv.count(bar_cert(b)) > 0 || crate::courier::carry_over(name)) && !window_recent => {
                if w.inv.count(bar_cert(b)) > 0 { crate::courier::carry_paid(name, b); }
                sh.lock().fleet.bar_carry.remove(name);
                crate::desk::leave_paid(sh, &note_spec, name);
                None
            }
            Some(b) => { let k = note_keeper(&sh.lock(), b); k.map(|k| (k, bar_cert(b))) }
            None => None,
        }
    } else { None };
    if bar_run.is_some() && !exec.busy() { at_desk = true; }
    // an anvil Smith out of bars at the anvils, the courier there holding some: its bar desk (supply.rs anvil_bar_desk)
    let abar_spec = crate::supply::anvil_bar_desk();
    // (our ware_in turn with the courier is under way: see it through before asking for bars. The bar desk took over mid-window, the
    // Smith stopped accepting its own offer of stock notes, and the window sat 20 s to the watchdog: Zed Sawyer, 2026-11-25)
    let ware_turn = m.job == Job::Smith && crate::desk::current(sh, &crate::supply::ware_desk()).as_deref() == Some(name);
    let abar = if m.job == Job::Smith && m.anvil == Some(true) && !on_stage && !ware_turn && w.region() == Region::Surface && w.dist(abar_spec.at.0, abar_spec.at.1) <= abar_spec.radius {
        let s = sh.lock();
        // (in a window with the courier, see it through: the notes are in our pack a frame before the window closes)
        // (bars in the pack the plan has no piece to smith from do not count as "smiths on": the xp lead held 7 adamant bars with adamant under
        // XP_RESERVE, smithed nothing and never queued for the mithril the couriers held; 40k xp/h fell to 4k per 2 h, 2026-12-12)
        let smiths_on = holds_bars_to_smith(w) && (crate::stock::making(name).is_some() || crate::supply::making(name).is_some());
        crate::supply::station_courier(&s).filter(|c| !smiths_on && s.live.get(c).is_some_and(|l| l.inv.iter().any(|(o, n)| *n > 0 && bar_type(*o).is_some_and(|b| anvil_wants_bars_buf(w, b, anvil_buf_for(&s, name, b)) && pack_takes_bar(w, b))))
            || (window_recent && crate::desk::in_line_locked(&s, &abar_spec, name)))
    } else { None };
    if abar.is_some() && !exec.busy() { at_desk = true; }
    else if m.job == Job::Smith && !window_recent && crate::desk::in_line(sh, &abar_spec, name) {
        // paid (holding the notes): out of the line only, the courier books the trade on its think; `leave` cleared its turn first
        if w.inv.slots.iter().flatten().any(|(o, _)| BARS.iter().any(|b| bar_cert(*b) == *o)) { crate::desk::leave_paid(sh, &abar_spec, name) } else { crate::desk::leave(sh, &abar_spec, name) }
    }
    // a Smith with finished wares at the anvils, a courier stationed there: hand them over (supply.rs handover desk)
    let ware_spec = crate::supply::ware_desk();
    // (stock notes first, on both sides of ware_in: the courier's load_for does the same. Book wares first here while the courier
    // expected the notes left a window open 20 s to the watchdog, again and again: Zed Cooper / Wren Chandl, 2026-11-25)
    let handing = if m.job == Job::Smith && !on_stage { (if m.anvil == Some(true) { crate::stock::handover(name, w, sh) } else { None }).or_else(|| crate::supply::handover(name, w, sh)) } else { None };
    if handing.is_some() && !exec.busy() { at_desk = true; }
    else if m.job == Job::Smith && !window_recent && crate::desk::in_line(sh, &ware_spec, name) { crate::desk::leave(sh, &ware_spec, name); }
    // the cooks' food desk: a gatherer or courier short of food at the cooks (it waits FOOD_WAIT, then goes back to work);
    // the owner cook serves it between fish trades
    let food = cook_food_desk();
    let food_owner = m.job == Job::Cook && cook_food_owner(&sh.lock()).as_deref() == Some(name);
    let food_role = food_want(m.job, name) > 0 && crate::courier::food_errand(name) && (!fish_desk || crate::desk::current(sh, &food).as_deref() == Some(name)) && w.region() == Region::Surface && w.dist(food.at.0, food.at.1) <= food.radius
        && (in_trade(w) || (food_held(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>()) < food_want(m.job, name) && w.free_slots() > 0))
        && FOOD_SKIP.lock().get(name).is_none_or(|t| Instant::now() >= *t);
    if food_role {
        let since = *FOOD_AT.lock().entry(name.to_string()).or_insert_with(Instant::now);
        if since.elapsed() > FOOD_WAIT && !in_trade(w) {
            FOOD_AT.lock().remove(name); FOOD_TRIPS.lock().remove(name); crate::courier::food_errand_end(name);
            FOOD_SKIP.lock().insert(name.to_string(), Instant::now() + FOOD_NONE_FOR);
            crate::desk::leave(sh, &food, name);
            // (one lock at a time: `sh.lock().event(.. sh.lock() ..)` deadlocks the whole process)
            let stock = cook_food_stock(&sh.lock());
            sh.lock().event(format!("{name}: food: not served in {} s at the cooks (the owner holds {stock}): back to work, again in {} min", FOOD_WAIT.as_secs(), FOOD_NONE_FOR.as_secs() / 60));
        } else if !at_desk && !exec.busy() { at_desk = true; }
    } else {
        FOOD_AT.lock().remove(name);
        if !in_trade(w) && food_held(&w.inv.slots.iter().flatten().copied().collect::<Vec<_>>()) >= food_want(m.job, name) { crate::courier::food_errand_end(name); }
        if !in_trade(w) && crate::desk::in_line(sh, &food, name) { crate::desk::leave(sh, &food, name); }
    }
    let food_serving = food_owner && at_desk && !in_trade_legacy(sh, name) && (crate::desk::current(sh, &food).is_some() || crate::desk::has_work(sh, &food));
    // the bar keeper at its spot with bars while Steels are owed some (or mid-trade): the bar desk, not the plan
    // (the Steels' bar_out and the Carriers' bar_note: one owner, one partner at a time across both)
    let keeping = m.job == Job::Smith && {
        let s = sh.lock();
        // (a keeper whose turn at the Quartermaster's desks is on is a smelter then: keeping closed its qm_iron window as "no line of ours holds" on frame 4, 2026-12-09)
        !on_qm_turn(&s, name) && (bar_owed(&s).is_some_and(|(b, _)| bar_keeper_for(&s, Some(b)).as_deref() == Some(name) && w.inv.count(b) > 0) || (in_trade(w) && bar_keeper(&s).as_deref() == Some(name))
            || note_turn(&s, name, w))
    } && w.dist(BAR_SPOT.0, BAR_SPOT.1) <= 3 && w.region() == Region::Surface;
    if keeping && !exec.busy() { at_desk = true; }
    // the knife desk (fletching): the Cutler on the spawn while someone is in line; a woodcutter that came for a knife
    let kdesk = knife_desk();
    let cutling = m.job == Job::Cutler && at_knife_spot(w) && (window_recent || crate::desk::has_work(sh, &kdesk));
    if cutling && !exec.busy() { at_desk = true; }
    // (one lock: two in one expression deadlock)
    let knife_partner = m.job == Job::Woodcutter && at_knife_spot(w) && (window_recent || { let s = sh.lock(); cutler_has_for(&s, w) && s.fleet.knife_claims.contains_key(name) });
    if knife_partner && !exec.busy() { at_desk = true; }
    else if !window_recent && m.job == Job::Woodcutter && crate::desk::in_line(sh, &kdesk, name) { crate::desk::leave(sh, &kdesk, name); }
    // couriers (courier.rs shipments): the iron pickup at the Ardougne south bank, or the law desk beside a Steel
    // (not while its open window is the book delivery to its Steel: the ware/law desk read that window as its own and nobody offered the
    // ware, every supply_out trade of Tia Turner / Mira Tanner sat 20 s until the watchdog closed it, 2026-11-23)
    let delivery_window = book_give && in_trade(w) && delivery_window_of(crate::desk::window_partner(w).as_deref(), crate::supply::delivering_to(name).as_deref());
    // the food couriers (courier.rs food): the pantry pickup at the guild booth, their food desks at the Edgeville and Falador
    // west banks; the central one also meets a far Steel at its nearest bank (chatmarket.rs meet_tick, holder side)
    let food_desk = crate::courier::food::desk_of(&m);
    let is_lobster = food_desk.is_some();
    if food_desk == Some(crate::courier::food::CENTRAL) && !on_stage {
        let safe = crate::courier::food::meet_safe(name, w, sh, exec.busy());
        crate::chatmarket::meet_tick(name, w, out, exec, sh, &mut ss.meet, safe);
    }
    // a cross-pod hand-over from a food desk's stock (handover.rs, a noted entry: lobsters to crafter 2's line in swarm-rc,
    // BACKLOG 12): only between Steels, at its own booth; while it runs the desk waits (its bank_step would re-bank the notes)
    let handing_food = match food_desk {
        Some(i) if !on_stage => {
            let safe = !in_trade(w) && !window_recent && crate::courier::food::by_desk(i, w) && !crate::desk::has_work(sh, &crate::courier::food::spec(i)) && !crate::chatmarket::meeting(name);
            crate::handover::tick(name, w, out, exec, sh, safe)
        }
        _ => false,
    };
    if handing_food { at_desk = true; }
    // a cross-pod hand-over of feathers from a Steel to this woodcutter, who fletches its own banked shafts (headless_step; handover.rs, plain stack):
    // not mid-trade, not mid fletch batch (any op closes the make-menu), not at the knife desk
    let handing_feathers = m.job == Job::Woodcutter && !on_stage && !handing_food && {
        let safe = !in_trade(w) && !window_recent && !exec.label().starts_with("fletch") && !crate::desk::in_line(sh, &kdesk, name);
        crate::handover::tick(name, w, out, exec, sh, safe)
    };
    if handing_feathers { at_desk = true; }
    let lobster = match food_desk { Some(i) if !on_stage && !delivery_window && !handing_food => crate::courier::food::think(name, i, w, sh, window_recent), _ => None };
    if lobster.is_some() && !exec.busy() { at_desk = true; }
    // the loot runners (courier.rs loot): a desk at the meet spot by the pen
    let is_loot_runner = crate::courier::loot::is_runner(&m);
    let looting = is_loot_runner && !on_stage && !delivery_window && crate::courier::loot::think(name, &m, w, sh, window_recent);
    if looting && !exec.busy() { at_desk = true; }
    // just drafted mid-catch: the Fisher's spot action (until a full pack) would hold the runner for minutes (Gwen Miller)
    if (is_loot_runner || is_lobster) && exec.busy() && !in_trade(w) && [312u16, 325].iter().any(|n| [1, 3].iter().any(|op| exec.label() == format!("op{op} npc {n}"))) {
        sh.lock().event(format!("{name}: a drafted courier drops its fishing ({}): to work", exec.label()));
        exec.set(vec![]);
    }
    // the quest-supply producers (questsupply.rs): the trout Cook's desks at the Barbarian Village fire, the Fisher's hand-in,
    // and the Fisher's feather meet (chatmarket.rs meet_tick; never a holder: safe = false)
    let is_qsupply = crate::questsupply::is_producer(&m);
    if crate::questsupply::is_fisher(&m) && !on_stage { crate::chatmarket::meet_tick(name, w, out, exec, sh, &mut ss.meet, false); }
    let qsupply = if is_qsupply && !on_stage && !delivery_window { crate::questsupply::think(name, &m, w, sh, window_recent) } else { None };
    if qsupply.is_some() && !exec.busy() { at_desk = true; }
    let courier_desk = if m.job == Job::Carrier && !delivery_window && !is_lobster && !is_loot_runner && !is_qsupply { crate::courier::desk_now(name, w, sh, window_recent) } else { None };
    // (a Carrier's window open 6 s: which branch of the desk chain owns it; the deliverer's own note never fired for Mira Tanner
    // while Fen/Eli/Bo Steel logged an empty window from her, 2026-11-24)
    if m.job == Job::Carrier { crate::supply::stuck_note(name, w, sh, || format!("carrier chain: book_give {book_give} delivery_window {delivery_window} courier_desk {:?} at_desk {at_desk} on_stage {on_stage} partner {:?} delivering_to {:?} exec {}", courier_desk.as_ref().map(|d| d.name), crate::desk::window_partner(w), crate::supply::delivering_to(name), exec.describe())); }
    if courier_desk.is_some() && !exec.busy() { at_desk = true; }
    // a hub Digger holding its noted iron at the pickup while a courier collects there
    let pickup = crate::courier::pickup_desk();
    let collector = if m.job == Job::Digger && (w.has(CERT_IRON) || window_recent) && w.region() == Region::Surface && w.dist(pickup.at.0, pickup.at.1) <= 4 {
        let s = sh.lock(); crate::courier::collecting(&s)
    } else { None };
    if collector.is_some() && !exec.busy() { at_desk = true; }
    else if !window_recent && m.job == Job::Digger && crate::desk::in_line(sh, &pickup, name) { crate::desk::leave(sh, &pickup, name); }
    let trade_recent = ss.trade_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    if !on_stage && !exec.busy() && Instant::now() >= ss.backoff && !trade_recent && !at_desk {
        let routes = exec.routes.clone();
        let p = match crate::army::mountain_gated(name, w, &routes) { Some(v) => v, None => { let p = plan(&m, w, &routes, &mut ss.rot, sh); gate_mountain(w, &routes, p) } };
        if !p.is_empty() { exec.set(p); }
        else { idle_note(name, &m, w, "plan empty", ss.backoff, trade_recent, at_desk, sh); hold_safe(name, &m, w, exec, sh); }
    } else if !on_stage && !exec.busy() && !trade_recent && !at_desk { idle_note(name, &m, w, "backoff", ss.backoff, trade_recent, at_desk, sh); hold_safe(name, &m, w, exec, sh); }
    else if !on_stage && !exec.busy() { idle_note(name, &m, w, "desk or trade holds the plan", ss.backoff, trade_recent, at_desk, sh); }
    else { stall_note(name, &m, w, exec, on_stage, at_desk, sh); }
    // a Fisher or Digger on a combat shift in its pen: fight (farm::shift_tick runs duel::tick, which runs farm::tick)
    if crate::farm::shift_job(m.job) && !on_stage && !exec.busy() && !trade_recent && !at_desk && !in_trade(w) { crate::farm::shift_tick(name, w, out, sh); }
    // a shift fighter at a food desk (questsupply::trip from farm::fight_plan): ask for the food and take the trade
    if crate::farm::shift_job(m.job) && !on_stage && crate::farm::on_shift(name) { { crate::questsupply::steel_tick(name, w, out, sh, &mut ss.dctl, exec.busy()); crate::chatmarket::meet_tick(name, w, out, exec, sh, &mut ss.meet, false); } }
    if m.job == Job::Smith && !on_stage && !in_trade(w) { smith_ui(name, w, out, &mut ss.smith_click); }
    match if on_stage { Status::Running } else { exec.tick(w, out) } {
        // the bank has none of it: the snapshot (World::bank_lacks) steers the planner; no fail, no relog count
        Status::Failed(why) if why.kind == crate::exec::FailKind::BankLacks => { sh.lock().event(format!("{name}: {why}")); }
        Status::Failed(why) if why.kind == crate::exec::FailKind::Mountain => {
            let l = crate::army::mountain_refused(name, &why.action.as_ref().map_or("?".to_string(), |a| a.label()));
            ss.backoff = Instant::now() + Duration::from_secs(1);
            sh.lock().event(format!("{name}: {l} ({why})"));
        }
        Status::Failed(why) if ev.flee_ended_short(&why) => { sh.lock().event(format!("{name}: flee ended short ({why})")); }
        Status::Failed(why) => {
            ss.rot.fails += 1;
            if let Some(r) = crate::nav::failed_route(&why) { crate::nav::route_failed(r); }
            // "take 995 at x,z: timed out" (exec clears the action before reporting)
            if let Some((x, z)) = why.strip_prefix("take ").and_then(|r| r.split_once(" at ")).and_then(|(_, r)| r.split_once(':')).and_then(|(xy, _)| xy.split_once(','))
                .and_then(|(x, z)| Some((x.trim().parse::<i32>().ok()?, z.trim().parse::<i32>().ok()?))) {
                let mut b = BAD_TAKES.lock(); b.retain(|e| e.2.elapsed() < Duration::from_secs(600)); b.push((x, z, Instant::now()));
            }
            if let Some(k) = why.strip_prefix("webwalk: no safe path to ").and_then(|r| r.split_once(':')).map(|(k, _)| k.to_string()) {
                let mut b = BAD_GOALS.lock(); b.retain(|e| e.1.elapsed() < BAD_GOAL_FOR); b.push((k, Instant::now()));
            }
            // "op3 npc #N: gone or timed out": a mark out of reach (indoors behind a door); the fare-earners (earn_fare:
            // Yanille woodcutters, Otto Baker 2026-11-21) pick the same marks, so every job skips it for a while
            let mut barred_mark = false;
            {
                if let Some(nid) = why.strip_prefix("op3 npc #").and_then(|r| r.split_once(':')).and_then(|(n, _)| n.parse::<u16>().ok()) {
                    // a mark that merely left this Thief's view ("in_view=false") says nothing about the mark: a squad site's
                    // marks are not barred for the whole crew by one Thief losing sight of one (2026-12-16: 65 such bars an hour)
                    let squad = m.site.as_deref().and_then(|n| sites().site(n)).is_some_and(|x| x.squad.is_some());
                    if !(squad && why.contains("in_view=false")) {
                        let mut b = BAD_NPCS.lock(); b.retain(|e| e.1.elapsed() < BAD_NPC_FOR); b.push((nid, Instant::now()));
                        barred_mark = true;
                    }
                }
            }
            if why.contains(&format!("shop at npc {}", NURMOF.0)) {
                if let Some(b) = want_tool(&m, w) { mark_tool_out(NURMOF.0, b.obj); sh.lock().event(format!("{name}: Nurmof has no {} in stock; working on for {} min", b.obj, TOOL_OUT_FOR.as_secs() / 60)); }
            }
            // a Digger's home rock timing out again and again is unusable for now (task::gather)
            if ss.rot.farm.on_run { crate::task::farming::on_fail(&mut ss.rot.farm, w); }
            else if let Some(e) = gather::on_fail(name, &why, &mut ss.rot.gather) { sh.lock().event(e); }
            ss.backoff = Instant::now() + Duration::from_secs(1);
            // our own site has no safe path for this bot: skip it for this bot and deal another site; that is no failure toward a relog
            let mut redealt = false;
            if why.starts_with("webwalk: no safe path") && matches!(m.job, Job::Woodcutter | Job::Digger | Job::Fisher) {
                if let Some(site) = m.site.clone() {
                    skip_site_for(name, &site);
                    let mut s = sh.lock();
                    assign_job(&mut s, name);
                    redealt = member_mut(&mut s, name).is_some_and(|x| x.site.as_deref() != Some(site.as_str()));
                }
            }
            // no other site to deal (every one skipped, or stranded west of the mountain where every way is exposed): hold,
            // don't burn sessions. Retrying the same refusal every second ran 12 fails and a relog, forever (Gwen Thatch,
            // 49,821 fails, login 5 loops, 2026-12-09); the per-bot site skips expire in 15 min and the deal is retried then
            // (every job since 2026-12-10: a Cook, Carrier or Smith refused a route burned sessions the same way)
            let held = why.starts_with("webwalk: no safe path") && !redealt;
            if held { ss.backoff = Instant::now() + NO_SAFE_HOLD; }
            // held like that for ten minutes on the ground: boxed in (docs/RECOVERY.md). One dash to the nearest safe hub with the
            // risk cap lifted for that trip; a death on the way respawns it in Lumbridge, the home side (user, 2026-12-10)
            if held { if let Some((goal, hub)) = crate::recovery::boxed_in(&m, w) {
                crate::travel::grant_dash(name, &goal);
                sh.lock().event(format!("{name}: RECOVER start: boxed in at {:?} (every trip refused for {} min; last: {why}); one dash to {hub}, risk cap lifted for this trip (hp {:?}, coins {})",
                    w.pos(), crate::recovery::BOXED_AFTER.as_secs() / 60, w.stats.get(&3), w.inv.count(COINS)));
                exec.set(vec![Action::Travel(goal)]);
                ss.backoff = Instant::now();
            } }
            // the tree (rock) we clicked is recorded on our own tile: we stand inside its footprint, where no click reaches it, and
            // every retry timed out till the relog, three relogs an hour for days (Finn Forger at 3060,3311, Ren Turner at 2934,3438,
            // 2026-12-09). Step off it (west or south: a loc's tile is its south-west corner) and skip it like a refused loc.
            let on_tile = why.kind == crate::exec::FailKind::Timeout && why.loc().is_some_and(|l| w.pos().is_some_and(|p| (p.0, p.1) == (l.1, l.2)));
            if on_tile { if let (Some(l), Some(p)) = (why.loc(), w.pos()) {
                let (dx, dz) = [(-1, 0), (0, -1), (-1, -1), (-2, 0), (0, -2)][(ss.rot.fails as usize) % 5];
                out.move_click(p.0 + dx, p.1 + dz, false);
                let mut s = sh.lock();
                let (_, e) = gather::on_refused(name, l, &mut ss.rot.gather, &mut s.fleet.claims);
                if let Some(e) = e { s.event(e); }
                s.event(format!("{name}: loc {} at {},{} is on our own tile; stepping off toward {},{} and skipping it", l.0, l.1, l.2, p.0 + dx, p.1 + dz));
            } }
            let quiet = why.contains("loc") && why.contains("timed out"); // depleted rock / felled tree: expected
            // a crowded site times out on felled trees all the time; relogging fixes nothing (6,452 relogs by
            // 2026-11-16, each a login-server bcrypt). Those count 1 in 5 toward the relog (≈15 min of nothing).
            if !redealt && !held && !barred_mark && !on_tile && (!quiet || ss.rot.fails % 5 == 0) { ss.fails_row += 1; }
            { let mut s = sh.lock(); let l = s.live.entry(name.into()).or_default(); l.fails += 1; l.last_error = why.why.clone(); if !quiet { s.event(format!("{name}: FAIL {why}")); } }
            if ss.fails_row >= 12 { out.logout(); return Some(format!("too many failures (last: {why}); relogging")); }
        }
        Status::Done => { ss.fails_row = 0; ss.rot.fails = 0; gather::on_done(w, &mut ss.rot.gather); }
        _ => {}
    }
    // a cook drops its food as it cooks (user, 2026-11-17): one drop per think, in the same flush as exec's next use
    // click. The engine runs a drop as it reads the packet (OpHeldHandler) and the cook later in the tick (player
    // processing), so both land on one tick for free; mid-cook the server ignores both (player.delayed) and the drop
    // is resent after 1.2 s. Cheaper than handing the food back in the trade (offer clicks, room checks) or a Drop step.
    if m.job == Job::Cook && !in_trade(w) && !my_desk.is_some_and(|d| d.banks_fish()) {
        ss.food_drops.retain(|(_, t)| t.elapsed() < Duration::from_millis(1200));
        // (the food desk's owner keeps COOK_FOOD_KEEP shrimps for the gatherers, and drops the rest)
        let keep_shrimps = if cook_food_owner(&sh.lock()).as_deref() == Some(name) { COOK_FOOD_KEEP } else { 0 };
        let held_shrimps = (w.inv.count(crate::courier::SHRIMPS) as usize).saturating_sub(ss.food_drops.len());
        let keep_anch = if keep_shrimps > 0 { COOK_ANCHOVY_KEEP } else { 0 };
        let held_anch = (w.inv.count(crate::farm::ANCHOVIES) as usize).saturating_sub(ss.food_drops.len());
        // (the anchovies kept come out of the shrimps' share: the pack keeps room for the fishers' raw catch)
        let keep_shrimps = keep_shrimps.saturating_sub(held_anch.min(keep_anch as usize) as u32);
        let slot = w.inv.slots.iter().enumerate().find_map(|(i, x)| match x {
            Some((o, _)) if COOKED_FISH.contains(o) && !ss.food_drops.iter().any(|(j, _)| *j == i) && (*o != crate::courier::SHRIMPS || held_shrimps > keep_shrimps as usize)
                && (*o != crate::farm::ANCHOVIES || held_anch > keep_anch as usize) => Some((i, *o)),
            _ => None });
        if let Some((i, o)) = slot { out.drop_slot(o, i); ss.food_drops.push((i, Instant::now())); }
    }
    // stray chat boxes (level-ups) make us "busy" to other players
    if w.chat.is_some() && !on_stage && !exec.busy() && !in_trade(w) && ss.last_dismiss.elapsed() >= Duration::from_millis(1200) {
        out.resume(); out.close_modal(); w.chat = None; ss.last_dismiss = Instant::now();
    }
    if m.job == Job::Quartermaster && !exec.busy() && w.dist(sites().qm_spot[0], sites().qm_spot[1]) <= 8 {
        // the iron desk (to smelters) before the notes desk (from Diggers and carriers): one partner at a time
        let (iron, notes) = (qm_iron_desk(), qm_in_desk());
        // the stock is what it holds; a rise between two thinks outside a trade is a delivery (ore_in). The first look after a
        // (re)load only sets the baseline: a whole stock is not a delivery
        if !in_trade(w) {
            let now: HashMap<u16, u32> = qm_trades().into_iter().map(|c| (c, w.inv.count(c))).collect();
            let mut s = sh.lock();
            if let Some(was) = &ss.qm_stock { for (c, n) in &now { *s.fleet.ore_in.entry(*c).or_default() += n.saturating_sub(was.get(c).copied().unwrap_or(0)) as u64; } }
            s.fleet.stock = now.clone(); ss.qm_stock = Some(now);
        }
        crate::desk::owner_tick(name, &[&iron, &notes], w, out, sh, &mut ss.dctl, &qm_load);
    }
    // (the open window is the book delivery to the Steel we deliver to: it owns the window ahead of every desk role; Wren Chandl's Fen Steel window timed out 8x)
    else if delivery_window { crate::supply::deliver_serve(name, w, out, exec, sh, &mut ss.give); }
    else if let (Some(mode), true) = (&lobster, at_desk) { crate::courier::food::tick(name, mode, w, out, exec, sh, &mut ss.dctl); }
    else if looting && at_desk { crate::courier::loot::tick(name, &m, w, out, exec, sh, &mut ss.dctl); }
    else if let (Some(mode), true) = (&qsupply, at_desk) { crate::questsupply::tick(name, mode, w, out, exec, sh, &mut ss.dctl); }
    else if m.job == Job::Treasurer && at_desk { crate::chatmarket::owner_tick(name, &cout, w, out, sh); crate::desk::owner_tick(name, &[&cout, &cin], w, out, sh, &mut ss.dctl, &coin_load); }
    else if keeping && at_desk {
        crate::desk::owner_tick(name, &[&bar_out_desk(), &note_spec], w, out, sh, &mut ss.dctl, &|s: &Shared, sp: &crate::desk::DeskSpec, p: &str| if sp.name == "bar_note" { note_load(s, sp, p) } else { bar_load(s, sp, p) }); }
    else if cutling && at_desk { crate::desk::owner_tick(name, &[&kdesk], w, out, sh, &mut ss.dctl, &knife_load); }
    else if let (Some(spec), true) = (&courier_desk, at_desk) {
        if spec.name == "iron_pickup" { crate::desk::owner_tick(name, &[spec], w, out, sh, &mut ss.dctl, &crate::courier::pickup_load); }
        else if spec.name == "ware_in" {
            // the Smiths' wares in, the bars out to the anvil Smiths: one owner at the anvils
            let bars = crate::supply::anvil_bar_desk();
            { let mut s = sh.lock(); for k in ["ware_in", "bar_anvil"] { s.desks.entry(k).or_default().owner = Some(name.to_string()); } }
            // (a Smith's stock notes come in at ware_in too: stock.rs)
            crate::desk::owner_tick(name, &[spec, &bars], w, out, sh, &mut ss.dctl, &|s: &Shared, sp: &crate::desk::DeskSpec, p: &str| if sp.name == "ware_in" { crate::stock::ware_load(s, p).or_else(|| crate::supply::ware_load(s, sp, p)) } else { crate::supply::anvil_bar_load(s, sp, p) });
        }
        else { crate::desk::owner_tick(name, &[spec], w, out, sh, &mut ss.dctl, &crate::courier::law_load); }
    }
    else if let (Some((keeper, cert)), true) = (&bar_run, at_desk) { crate::desk::partner_tick(name, keeper, &note_spec, &vec![(*cert, 0)], w, out, sh, &mut ss.dctl); }
    else if let (Some(owner), true) = (&abar, at_desk) { crate::desk::partner_tick(name, owner, &abar_spec, &vec![], w, out, sh, &mut ss.dctl); }
    else if let (Some((owner, load)), true) = (&handing, at_desk) { crate::desk::partner_tick(name, owner, &ware_spec, load, w, out, sh, &mut ss.dctl); }
    else if let (Some(c), true) = (&collector, at_desk) { crate::desk::partner_tick(name, c, &pickup, &vec![(CERT_IRON, 0)], w, out, sh, &mut ss.dctl); }
    else if knife_partner && at_desk {
        let c = cutler(&sh.lock());
        // (the load the Cutler agreed at the pick: a knife, a mithril axe, or both)
        if let Some(c) = c { crate::desk::partner_tick(name, &c, &kdesk, &vec![], w, out, sh, &mut ss.dctl); }
    }
    else if let (Some((spec, load)), true) = (&coin_role, at_desk) {
        // (bind first: an `if let` keeps the guard alive through its block, and partner_tick locks Shared → deadlock, 2026-11-17)
        let t = treasurer(&sh.lock());
        if let Some(t) = t { crate::desk::partner_tick(name, &t, spec, load, w, out, sh, &mut ss.dctl); }
        // (a walk to the Treasurer that makes no progress, e.g. from inside the Lumbridge church: the web walker opens the doors)
        if let (Some((x, z)), Some(p)) = (ss.dctl.take_travel(), w.pos()) { exec.set(vec![Action::Travel(Goal::near(p.2, x, z, 0))]); }
    }
    else if book_give { crate::supply::deliver_serve(name, w, out, exec, sh, &mut ss.give); }
    else if m.job == Job::Smith && at_desk {
        let qm = sh.lock().roster.iter().find(|x| x.job == Job::Quartermaster && !x.retired).map(|x| x.name.clone());
        // (a toll-pile hand-in goes in at qm_in, tollpile.rs; else the smelter's ore comes out at qm_iron)
        let pile = crate::tollpile::load(name);
        if let Some(qm) = qm {
            if crate::tollpile::handing(name, w, in_trade(w)) && !pile.is_empty() { crate::desk::partner_tick(name, &qm, &qm_in_desk(), &pile, w, out, sh, &mut ss.dctl); }
            else { crate::desk::partner_tick(name, &qm, &qm_iron_desk(), &vec![], w, out, sh, &mut ss.dctl); }
        }
    }
    else if let (Some((d, _, None)), true) = (&pantry_role, at_desk) { crate::pantry::owner_tick(name, d, w, out, exec, sh, &mut ss.dctl); }
    else if let (Some((d, owner, Some(buy))), true) = (&pantry_role, at_desk) { crate::pantry::partner_tick(name, d, owner, *buy, w, out, sh, &mut ss.dctl); }
    else if food_serving { crate::desk::owner_tick(name, &[&food], w, out, sh, &mut ss.dctl, &cook_food_load); }
    else if food_role && at_desk {
        let owner = cook_food_owner(&sh.lock());
        if let Some(o) = owner { crate::desk::partner_tick(name, &o, &food, &vec![], w, out, sh, &mut ss.dctl); }
    }
    else if m.job == Job::Cook && at_desk { cook_tick(name, w, out, sh, &mut ss.ft); }
    else if m.job == Job::Fisher && at_desk { fish_give_tick(name, w, out, sh, &mut ss.ft); }
    else if at_desk && !exec.busy() {
        let qm = sh.lock().roster.iter().find(|x| x.job == Job::Quartermaster && !x.retired).map(|x| x.name.clone());
        if let Some(qm) = qm { crate::desk::partner_tick(name, &qm, &qm_in_desk(), &qm_notes_held(w), w, out, sh, &mut ss.dctl); }
    }
    publish_live(name, &m, w, exec, sh, if at_desk { Some("at the desk") } else { None });
    None
}

/// A delivery or hand-over may start now (pure): no trade window now or within the last seconds (`recent`), no fletch or bank
/// batch in flight (any op closes the make-menu; a half-run bank batch leaves the pack half-swapped), and no desk turn (`turn`:
/// desk::turn_of). The errand drops whatever else exec runs (a chop, a walk).
pub fn errand_safe(recent: bool, exec_kind: Option<&str>, turn: bool) -> bool {
    !recent && !turn && !matches!(exec_kind, Some("fletch" | "bank_ops" | "bank"))
}

/// The state text of a fleet bot's live row. A bot on a combat shift with nothing in exec is fighting (farm::shift_tick drives it,
/// not the plan): "combat shift", not "thinking". The snapshot's xp columns are wc/fish/mine/cook/thieve/smith, so a fight showed
/// as "thinking" with no xp gain and score.py counted it idle: 96 of 104 Fisher rows in the goblin pen (BACKLOG 29, 2026-12-12).
fn live_state(busy_label: Option<String>, idle_state: Option<&str>, prev: &str, on_shift: bool) -> String {
    if let Some(l) = busy_label { l }
    else if let Some(st) = idle_state { st.into() }
    else if prev.starts_with("lost") { prev.into() }
    else if on_shift { "combat shift".into() }
    else { "thinking".into() }
}
/// The live status a fleet think leaves (dashboard, Bot status): `idle_state` names a bot with nothing in exec
fn publish_live(name: &str, m: &Member, w: &World, exec: &Exec, sh: &Arc<Mutex<Shared>>, idle_state: Option<&str>) {
    {
        let mut s = sh.lock();
        let l = s.live.entry(name.into()).or_default();
        l.online = true; l.pos = w.pos(); l.pid = w.pid; l.region = format!("{:?}", w.region()); l.run_energy = w.run_energy;
        l.state = live_state(exec.busy().then(|| exec.label()), idle_state, &l.state, crate::farm::on_shift(name));
        l.inv = w.inv.slots.iter().flatten().copied().collect();
        if let Some(b) = crate::toll::bank_view(w) { l.bank = Some(b); }
        l.worn = w.worn.slots.iter().flatten().copied().collect();
        l.hp = w.stats.get(&3).map(|x| (x.1, crate::duel::base_level(x.0))).unwrap_or((0, 0));
        l.poison = w.poison_left();
        l.xp_total = w.xp_total(); l.xp_combat = w.xp_combat();
        let lv = [w.level(STAT_WOODCUTTING), w.level(STAT_FISHING), w.level(STAT_MINING), w.level(STAT_COOKING), w.level(STAT_THIEVING), w.level(STAT_SMITHING)];
        let xp = [w.xp(STAT_WOODCUTTING), w.xp(STAT_FISHING), w.xp(STAT_MINING), w.xp(STAT_COOKING), w.xp(STAT_THIEVING), w.xp(STAT_SMITHING)];
        s.fleet.stats.insert(name.to_string(), (lv, xp));
        if w.bank_seen && matches!(m.job, Job::Smith | Job::Carrier | Job::Quartermaster) { s.fleet.stock_seen.insert(name.to_string(), crate::stock::bank_counts(w)); }
        if w.stats.contains_key(&STAT_FLETCHING) { s.fleet.fletch.insert(name.to_string(), w.level(STAT_FLETCHING)); }
    }
}

#[cfg(test)]
mod bar_desk_tests {
    use super::*;
    #[test]
    fn rimmington_drops_its_iron_only_above_the_surplus() {
        assert!(!iron_surplus_drops("iron_rimmington", IRON_SURPLUS), "30,000 is not over 30,000");
        assert!(iron_surplus_drops("iron_rimmington", IRON_SURPLUS + 1));
        assert!(!iron_surplus_drops("iron_rimmington", 0), "no stock seen yet: bank");
        assert!(!iron_surplus_drops("iron_zoo", 142_774) && !iron_surplus_drops("iron_fight_arena", 142_774), "the hub's iron stays banked");
    }
    #[test]
    fn thief_mark_is_nearest_unbarred_else_oldest_bar() {
        let now = Instant::now();
        let near = [(10u16, 5), (11, 2), (12, 9)];
        assert_eq!(thief_mark(&near, &[]), Some(11));
        assert_eq!(thief_mark(&near, &[(11, now)]), Some(10));
        // every one barred: the oldest bar (12), not none; a lapsed bar counts as unbarred
        let bars = [(10, now), (11, now - Duration::from_secs(60)), (12, now - Duration::from_secs(300))];
        assert_eq!(thief_mark(&near, &bars), Some(12));
        let lapsed = [(10, now), (11, now), (12, now - BAD_NPC_FOR - Duration::from_secs(1))];
        assert_eq!(thief_mark(&near, &lapsed), Some(12));
        assert_eq!(thief_mark(&[], &bars), None);
    }
    #[test]
    fn a_running_click_ends_only_for_a_bar_made_after_it_began() {
        let t0 = Instant::now();
        let later = t0 + Duration::from_secs(5);
        assert!(bars_after(&[(7, later)], 7, t0));
        assert!(!bars_after(&[(7, t0 - Duration::from_secs(60))], 7, t0)); // barred before: the fallback mark is clicked
        assert!(!bars_after(&[(8, later)], 7, t0));
    }
    use crate::army::Live;

    /// the bar keeper being served at qm_iron is not keeping (keeping closed its window)
    #[test]
    fn keeper_on_qm_turn_is_not_keeping() {
        let mut s = Shared::default();
        assert!(!on_qm_turn(&s, "Tia"));
        s.desks.entry("qm_iron").or_default().current = Some("Tia".into());
        assert!(on_qm_turn(&s, "Tia") && !on_qm_turn(&s, "Una"));
        s.desks.get_mut("qm_iron").unwrap().current = None;
        s.desks.entry("qm_in").or_default().current = Some("Una".into());
        assert!(on_qm_turn(&s, "Una"));
    }

    /// the fleet's delivery / hand-over gate (audit F1): never with a trade window (now or just closed), a fletch or bank batch
    /// running, or a desk turn of the bot; a chop or a walk is dropped for it
    #[test]
    fn fleet_errand_gate() {
        assert!(errand_safe(false, None, false));
        assert!(errand_safe(false, Some("op_loc"), false), "a chop is dropped");
        assert!(errand_safe(false, Some("travel"), false));
        assert!(!errand_safe(true, None, false), "a trade window now or within 2.5 s");
        assert!(!errand_safe(false, Some("fletch"), false), "mid fletch batch");
        assert!(!errand_safe(false, Some("bank_ops"), false), "mid bank batch");
        assert!(!errand_safe(false, Some("bank"), false));
        assert!(!errand_safe(false, None, true), "a desk turn");
        let mut s = Shared::default();
        assert!(!crate::desk::turn_of(&s, "Rhea Mason"));
        s.desks.entry("bar_note").or_default().queue.push_back("Wren Chandl".into());
        assert!(crate::desk::turn_of(&s, "Wren Chandl"), "in a desk's line");
        s.desks.entry("bar_note").or_default().current = Some("Cy Chandl".into());
        assert!(crate::desk::turn_of(&s, "Cy Chandl"), "a desk's partner now");
        assert!(!crate::desk::turn_of(&s, "Rhea Mason"), "an owner not recorded on the desk");
        s.desks.entry("bar_note").or_default().owner = Some("Rhea Mason".into());
        assert!(crate::desk::turn_of(&s, "Rhea Mason"), "the holder with a partner");
    }

    /// the notes' ids are the content's (obj.pack cert_iron_bar 2352, cert_steel_bar 2354, cert_mithril_bar 2360, cert_adamantite_bar 2362)
    #[test]
    fn bar_notes_are_the_content_ids() {
        assert_eq!(BARS.map(bar_cert), [2352, 2354, 2360, 2362]);
        assert_eq!(bar_type(2354), Some(STEEL_BAR)); assert_eq!(bar_type(STEEL_BAR), Some(STEEL_BAR)); assert_eq!(bar_type(COINS), None);
    }
    fn carry_world() -> Shared {
        let mut s = Shared::default();
        for (n, anvil) in [("Rhea Mason", Some(false)), ("Cy Chandl", Some(false)), ("Nia Fisher", Some(true))] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, 64], [0; 6]));
        }
        for n in ["Aaa Shipper", "Bbb Shipper", "Ccc Shipper", "Wren Chandl"] { s.roster.push(Member { name: n.into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None }); }
        s.live.insert("Wren Chandl".into(), Live { online: true, pos: Some((2945, 3372, 0)), ..Default::default() });
        s.fleet.bar_bank.insert("Rhea Mason".into(), [(STEEL_BAR, 200)].into_iter().collect());
        s.fleet.bar_bank.insert("Cy Chandl".into(), [(STEEL_BAR, 30)].into_iter().collect());
        s.fleet.bar_carry.insert("Wren Chandl".into(), STEEL_BAR);
        s.fleet.stock.insert(CERT_IRON, crate::courier::IRON_WANT); // no iron shipper: every Carrier serves the anvils
        s
    }
    /// the Carrier's load is the keeper's whole note stack (offer-all, no count dialog); the keeper's turn outlives its empty pack
    #[test]
    fn a_full_pack_with_no_coins_drops_its_smallest_pile_before_picking_pockets() {
        let mut w = World::default();
        w.inv.slots = vec![Some((LOBSTER_POT, 1)), Some((NET, 1)), Some((HARPOON, 1))];
        w.inv.slots.extend(std::iter::repeat(Some((317u16, 1))).take(19)); // raw shrimps
        w.inv.slots.extend(std::iter::repeat(Some((321u16, 1))).take(6));  // raw anchovies
        assert_eq!(w.free_slots(), 0);
        let keep = fare_room(&w).expect("a full pack frees a slot");
        assert!(!keep.contains(&321) && keep.contains(&317) && keep.contains(&HARPOON), "the smallest non-kit pile goes: {keep:?}");
        w.inv.slots[27] = Some((COINS, 3));
        assert!(fare_room(&w).is_none(), "coins already stack");
        w.inv.slots = vec![Some((LOBSTER_POT, 1)); 28];
        assert!(fare_room(&w).is_none(), "kit is never dropped");
    }
    #[test]
    fn note_desk_load_and_turn() {
        let mut s = carry_world();
        let spec = bar_note_desk();
        assert_eq!(note_keeper(&s, STEEL_BAR).as_deref(), Some("Rhea Mason"), "the richest furnace Smith, banked bars counted");
        assert_eq!(note_load(&s, &spec, "Wren Chandl"), None, "no notes withdrawn yet");
        s.live.insert("Rhea Mason".into(), Live { online: true, inv: vec![(bar_cert(STEEL_BAR), 200)], ..Default::default() });
        s.fleet.bar_bank.insert("Rhea Mason".into(), [(STEEL_BAR, 0)].into_iter().collect());
        assert_eq!(note_load(&s, &spec, "Wren Chandl"), Some(vec![(2354, 0)]));
        let mut w = World::default(); w.inv.slots = vec![Some((2354, 200))];
        assert!(note_turn(&s, "Rhea Mason", &w), "holding the notes a Carrier waits for");
        assert!(!note_turn(&s, "Cy Chandl", &w));
        // the stack is in the window: pack and Live read empty; the pinned keeper with an open turn keeps the desk and the pick
        s.desks.entry("bar_note").or_default().owner = Some("Rhea Mason".into());
        s.desks.entry("bar_note").or_default().current = Some("Wren Chandl".into());
        s.live.get_mut("Rhea Mason").unwrap().inv.clear();
        assert!(note_turn(&s, "Rhea Mason", &World::default()), "it books the trade (gating on the pack booked every done trade as a fail)");
        assert_eq!(note_keeper(&s, STEEL_BAR).as_deref(), Some("Rhea Mason"));
        s.desks.get_mut("bar_note").unwrap().current = None;
        assert!(!note_turn(&s, "Rhea Mason", &World::default()), "booked: the plan runs again");
        assert_eq!(note_keeper(&s, STEEL_BAR).as_deref(), Some("Cy Chandl"), "dry pin: the next richest");
    }
    /// the anvils' load: the courier's notes, whole stack when it fits BAR_GIVE, else BAR_GIVE (the next short Smith gets the rest);
    /// an anvil Smith asks only while short of that bar
    #[test]
    fn anvil_bar_load_hands_notes() {
        let mut s = carry_world();
        let (sx, sz) = crate::supply::STATION;
        s.live.insert("Wren Chandl".into(), Live { online: true, pos: Some((sx, sz, 0)), inv: vec![(bar_cert(STEEL_BAR), 40), (COINS, 9)], ..Default::default() });
        s.live.insert("Nia Fisher".into(), Live { online: true, pos: Some((sx + 2, sz - 4, 0)), inv: vec![(HAMMER, 1)], ..Default::default() });
        let spec = crate::supply::anvil_bar_desk();
        assert_eq!(crate::supply::station_courier(&s).as_deref(), Some("Wren Chandl"));
        assert_eq!(crate::supply::anvil_bar_load(&s, &spec, "Nia Fisher"), Some(vec![(2354, 0)]), "all 40: offer-all");
        s.live.get_mut("Wren Chandl").unwrap().inv[0].1 = 200;
        assert_eq!(crate::supply::anvil_bar_load(&s, &spec, "Nia Fisher"), Some(vec![(2354, crate::supply::BAR_GIVE)]));
        s.live.get_mut("Nia Fisher").unwrap().inv = vec![(IRON_BAR, 1); 28];
        assert_eq!(crate::supply::anvil_bar_load(&s, &spec, "Nia Fisher"), None, "no free slot for the note");
        let mut w = World::default(); w.bank_seen = true; w.inv.slots = vec![Some((IRON_BAR, 1)); 27];
        assert!(anvil_wants_bars(&w, STEEL_BAR), "27 iron bars, no steel: wants the steel run");
        assert!(!anvil_wants_bars(&w, IRON_BAR));
        w.inv.slots = vec![Some((2354, 20))];
        assert!(!anvil_wants_bars(&w, STEEL_BAR), "notes held count");
    }
    /// a full pack (27 bars and the hammer) takes no note: the Smith does not queue at the bar desk, the plan runs and smiths
    #[test]
    fn full_pack_does_not_queue_for_bars() {
        let mut w = World::default();
        w.inv.slots = vec![Some((STEEL_BAR, 1)); 27]; w.inv.slots.push(Some((HAMMER, 1)));
        assert!(!pack_takes_bar(&w, STEEL_BAR));
        w.inv.slots.pop();
        assert!(pack_takes_bar(&w, STEEL_BAR));
    }
    /// the station courier mid-trade (its stack in the window: Live shows no bars) keeps the desks
    #[test]
    fn station_courier_sticks_mid_turn() {
        let mut s = carry_world();
        let (sx, sz) = crate::supply::STATION;
        for n in ["Mira Tanner", "Tia Turner"] {
            s.roster.push(Member { name: n.into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None });
            s.live.insert(n.into(), Live { online: true, pos: Some((sx, sz, 0)), ..Default::default() });
        }
        s.live.insert("Wren Chandl".into(), Live { online: true, pos: Some((sx, sz, 0)), ..Default::default() });
        let first = crate::supply::station_courier(&s);
        assert_eq!(first.as_deref(), Some("Mira Tanner"), "no bars: the first by name");
        let d = s.desks.entry("bar_anvil").or_default(); d.owner = Some("Wren Chandl".into()); d.current = Some("Nia Fisher".into());
        assert_eq!(crate::supply::station_courier(&s).as_deref(), Some("Wren Chandl"));
    }

    /// the keeper is the first iron smith by name; a Steel's load is its shortfall, only when the keeper holds it
    #[test]
    fn keeper_and_load() {
        let mut s = Shared::default();
        for (n, smith) in [("Zed Cooper", 52u8), ("Una Wright", 52), ("Ada Bronze", 5)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: None });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, smith], [0; 6]));
        }
        assert_eq!(bar_keeper(&s).as_deref(), Some("Una Wright"), "Ada is bronze-level, Una sorts before Zed");
        let spec = bar_out_desk();
        s.fleet.bar_need.insert("Ada Steel".into(), (IRON_BAR, 2));
        s.live.insert("Ada Steel".into(), Live { inv: vec![(IRON_BAR, 1)], ..Default::default() });
        assert_eq!(bar_load(&s, &spec, "Ada Steel"), None, "the keeper holds no bars");
        assert_eq!(bar_demand(&s), 1);
        s.live.insert("Una Wright".into(), Live { inv: vec![(IRON_BAR, 1); 5], ..Default::default() });
        assert_eq!(bar_load(&s, &spec, "Ada Steel"), Some(vec![(IRON_BAR, 1)]), "the shortfall, not the target");
        s.live.get_mut("Ada Steel").unwrap().inv.push((IRON_BAR, 1));
        assert_eq!(bar_load(&s, &spec, "Ada Steel"), None, "paid: nothing more");
        assert_eq!(bar_demand(&s), 0);
    }

    /// BACKLOG 56: the steel cap counts the steel notes a courier carries to the anvils
    #[test]
    fn courier_bars_count_ahead_of_the_lead() {
        let mut s = Shared::default();
        for n in ["Aaa Shipper", "Bbb Shipper", "Ccc Shipper", "Wren Chandl"] { s.roster.push(Member { name: n.into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None }); }
        for n in ["Aaa Shipper", "Bbb Shipper", "Ccc Shipper"] { s.live.insert(n.into(), Live { online: true, ..Default::default() }); }
        s.live.insert("Wren Chandl".into(), Live { online: true, inv: vec![(bar_cert(STEEL_BAR), 2_000), (IRON_BAR, 5), (COINS, 9)], ..Default::default() });
        let v = bar_counts_with_couriers(&s);
        assert_eq!((v[&STEEL_BAR], v[&IRON_BAR]), (2_000, 5), "notes and bars, not coins");
        assert_eq!(bar_counts(&s)[&STEEL_BAR], 0);
    }
    /// BACKLOG 56: the bar-flow DIAG line shows per-hour rates, per-bar trades and ticks, and where the bars sit
    #[test]
    fn bar_flow_line_reads_rates_and_holdings() {
        let mut s = Shared::default();
        s.roster.push(Member { name: "Una Wright".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(false) });
        s.roster.push(Member { name: "Hal Weaver".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) });
        s.fleet.stats.insert("Una Wright".into(), ([1, 1, 43, 1, 1, 53], [0; 6]));
        s.live.insert("Una Wright".into(), Live { inv: vec![(IRON_BAR, 7)], ..Default::default() });
        s.live.insert("Hal Weaver".into(), Live { inv: vec![(IRON_BAR, 40)], ..Default::default() });
        let mut sm = std::collections::BTreeMap::new(); sm.insert(("Una Wright".to_string(), IRON_BAR), 50u64);
        let mut ds = std::collections::BTreeMap::new(); ds.insert(("bar_note", IRON_BAR), crate::barflow::Hop { trades: 2, bars: 60, ticks: 36 });
        let mut rs = crate::barflow::RunStats::default(); rs.by_bar.insert(IRON_BAR, crate::barflow::Runs { started: 3, paid: 2, secs: 300 }); rs.slot_waits = 1; rs.slot_wait_secs = 90; rs.max_out = 2;
        let l = bar_flow_line(&s, 600, &sm, &ds, &rs);
        assert!(l.contains("iron 3 started 2 paid 150 s each") && l.contains("slot waits 1 for 90 s total · most runs out at once 2"), "{l}");
        assert!(l.contains("smelted/h [iron 300 steel 0"), "{l}");
        assert!(l.contains("per Smith [Una W. 300]") && l.contains("iron 2 trades 60 bars 18.0 ticks/trade 0.60 ticks/bar"), "{l}");
        assert!(l.contains("held furnace side [iron 7 ") && l.contains("anvil side [iron 40 "), "{l}");
    }
    /// the keeper is the iron smith holding the most bars, the pick sticks, and a dry smith (none held or banked) is
    /// passed over (live: Nia Fisher was picked with none while Una Wright held 15, 2026-11-18)
    #[test]
    fn keeper_has_the_bars() {
        let mut s = Shared::default();
        for n in ["Nia Fisher", "Una Wright", "Zed Sawyer"] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: None });
            s.fleet.stats.insert(n.into(), ([1, 1, 43, 1, 1, 53], [0; 6]));
        }
        s.live.insert("Una Wright".into(), Live { inv: vec![(IRON_BAR, 1); 15], ..Default::default() });
        s.live.insert("Zed Sawyer".into(), Live { inv: vec![(IRON_BAR, 1); 10], ..Default::default() });
        assert_eq!(bar_keeper(&s).as_deref(), Some("Una Wright"), "most bars held");
        // sticky: Una hands bars out and drops below Zed, still the keeper
        s.fleet.bar_keeper = Some("Una Wright".into());
        s.live.get_mut("Una Wright").unwrap().inv.truncate(9);
        assert_eq!(bar_keeper(&s).as_deref(), Some("Una Wright"));
        // below BAR_KEEP_MIN the pick is replaced by the richest (the empty-bank keeper never ferried, 2026-11-22)
        s.live.get_mut("Una Wright").unwrap().inv.truncate(4);
        assert_eq!(bar_keeper(&s).as_deref(), Some("Zed Sawyer"));
        s.live.get_mut("Una Wright").unwrap().inv.resize(9, (IRON_BAR, 1));
        // out of bars, nothing banked: dry, Zed next
        s.live.get_mut("Una Wright").unwrap().inv.clear();
        s.fleet.bar_dry.insert("Una Wright".into(), Instant::now());
        assert_eq!(bar_keeper(&s).as_deref(), Some("Zed Sawyer"));
        // banked bars count, per bar type: a Smith with 300 steel in the bank is the steel keeper
        s.live.get_mut("Una Wright").unwrap().inv.clear();
        s.fleet.bar_dry.clear();
        s.fleet.bar_keeper = Some("Zed Sawyer".into());
        s.fleet.bar_bank.insert("Nia Fisher".into(), [(STEEL_BAR, 300)].into_iter().collect());
        assert_eq!(bar_keeper_for(&s, Some(STEEL_BAR)).as_deref(), Some("Nia Fisher"));
        assert_eq!(bar_keeper_for(&s, Some(IRON_BAR)).as_deref(), Some("Zed Sawyer"));
        s.fleet.bar_bank.clear();
        s.live.get_mut("Zed Sawyer").unwrap().inv.clear();
        s.live.get_mut("Zed Sawyer").unwrap().inv.push((IRON_BAR, 1));
        // a stale pick of a dry smith (Nia) isn't kept
        s.fleet.bar_keeper = Some("Nia Fisher".into());
        s.fleet.bar_dry.insert("Nia Fisher".into(), Instant::now());
        assert_eq!(bar_keeper(&s).as_deref(), Some("Zed Sawyer"));
    }

    /// backlog 44: a top-level Smith hands back to the lead only a bar the lead wants (under LEAD_BUF, in its xp list) and it holds over ANVIL_BUF
    #[test]
    fn handback_only_what_the_lead_wants() {
        let xp = [(MITHRIL_BAR, 28), (STEEL_BAR, 28)];
        let none = |_: u16| 0;
        assert_eq!(handback_pick(&xp, 85, &none, &|b| if b == STEEL_BAR { 3000 } else { 0 }), Some(STEEL_BAR));
        assert_eq!(handback_pick(&xp, 85, &none, &|_| 3000), Some(MITHRIL_BAR), "best xp first");
        assert_eq!(handback_pick(&xp, 85, &|b| if b == MITHRIL_BAR { LEAD_BUF } else { 0 }, &|_| 3000), Some(STEEL_BAR), "the lead is full of mithril");
        assert_eq!(handback_pick(&xp, 85, &|_| LEAD_BUF, &|_| 3000), None, "the lead is full");
        assert_eq!(handback_pick(&xp, 85, &none, &|_| ANVIL_BUF), None, "it keeps its own buffer");
        assert_eq!(handback_pick(&[(ADAMANT_BAR, 8)], 60, &none, &|_| 3000), None, "a bar the lead cannot smith");
    }

    /// the 88s hand back; the lead and furnace Smiths do not, and one load at a time
    #[test]
    fn handback_gives_one_load_to_the_station_courier() {
        let mut s = Shared::default();
        for (n, lvl, xp) in [("Cora Miller", 85u8, 1_000_000u32), ("Zed Cooper", 88, 1_900_000)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, lvl], [0, 0, 0, 0, 0, xp]));
            s.live.insert(n.into(), Live { online: true, ..Default::default() });
        }
        s.fleet.bar_bank.insert("Zed Cooper".into(), [(STEEL_BAR, 9000)].into_iter().collect());
        assert_eq!(xp_lead(&s).as_deref(), Some("Cora Miller"));
        assert_eq!(handback_bar(&s, "Cora Miller"), None, "the lead keeps its own");
        assert_eq!(handback_bar(&s, "Zed Cooper"), Some(STEEL_BAR));
        s.live.get_mut("Zed Cooper").unwrap().online = false;
        assert_eq!(handback_bar(&s, "Zed Cooper"), None, "offline");
        s.live.get_mut("Zed Cooper").unwrap().online = true;
        s.fleet.bar_bank.insert("Cora Miller".into(), [(STEEL_BAR, LEAD_BUF)].into_iter().collect());
        assert_eq!(handback_bar(&s, "Zed Cooper"), None, "the lead holds LEAD_BUF");
    }

    /// a Smith holding a piece's worth of bars smiths on instead of queuing at the bar desk for another kind (full pack: no slot for the notes)
    #[test]
    fn a_smith_with_bars_skips_the_bar_desk() {
        let mut w = World::default();
        w.stats.insert(STAT_SMITHING, (1_300_000, 76));
        assert!(!holds_bars_to_smith(&w));
        w.inv.slots = vec![Some((MITHRIL_BAR, 1)); 4];
        assert!(!holds_bars_to_smith(&w), "4 bars: not a body's worth");
        w.inv.slots = vec![Some((MITHRIL_BAR, 1)); 27];
        assert!(holds_bars_to_smith(&w));
        w.inv.slots = vec![Some((ADAMANT_BAR, 1)); 27];
        w.stats.insert(STAT_SMITHING, (1_000_000, 72));
        assert!(!holds_bars_to_smith(&w), "adamant is no bar a 72 can use");
    }

    /// backlog 13: every stock piece at its raised target, the lead anvil Smith (most xp, online, under the top piece's level) is the only one
    /// the courier brings steel for, and only while the Smiths hold steel over the reserve
    #[test]
    fn xp_lead_gets_the_bars_over_the_reserve() {
        let mut s = Shared::default();
        for (n, anvil, lvl, xp) in [("Zed Cooper", true, 76u8, 1_359_526u32), ("Nia Fisher", true, 73, 1_047_293), ("Cy Chandl", false, 69, 684_735)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(anvil) });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, lvl], [0, 0, 0, 0, 0, xp]));
            s.live.insert(n.into(), Live { online: true, ..Default::default() });
        }
        assert_eq!(xp_lead(&s).as_deref(), Some("Zed Cooper"));
        s.live.get_mut("Zed Cooper").unwrap().online = false;
        assert_eq!(xp_lead(&s).as_deref(), Some("Nia Fisher"), "the lead is the best Smith online");
        s.live.get_mut("Zed Cooper").unwrap().online = true;
        s.fleet.stats.get_mut("Zed Cooper").unwrap().0[5] = 88;
        assert_eq!(xp_lead(&s).as_deref(), Some("Nia Fisher"), "an 88 has nothing more to gain");
        s.fleet.stats.get_mut("Zed Cooper").unwrap().0[5] = 76;
        // every stock piece at twice its target in the Smiths' banks: the stock wants no bar
        s.fleet.stock_seen.insert("Cy Chandl".into(), crate::stock::STOCK.iter().map(|(o, _, t)| (*o, t * 3)).collect());
        // the furnace Smith banks 30k steel
        s.fleet.bar_bank.insert("Cy Chandl".into(), [(STEEL_BAR, 30_000)].into_iter().collect());
        assert_eq!(anvil_short(&s), Some((STEEL_BAR, 30_000)), "the lead has none: a bar run");
        // the lead holds a pack-full, under LEAD_BUF: the run starts before it is out
        s.live.get_mut("Zed Cooper").unwrap().inv = vec![(STEEL_BAR, 27)];
        assert_eq!(anvil_short(&s), Some((STEEL_BAR, 30_000)));
        // LEAD_BUF held and banked: no run; the other anvil Smith holding none does not ask for xp bars
        s.fleet.bar_bank.insert("Zed Cooper".into(), [(STEEL_BAR, LEAD_BUF)].into_iter().collect());
        assert_eq!(anvil_short(&s), None);
        s.fleet.bar_bank.remove("Zed Cooper");
        // the reserve: the steel the Smiths hold is under it, so none goes to xp
        s.live.get_mut("Zed Cooper").unwrap().inv.clear();
        s.fleet.bar_bank.insert("Cy Chandl".into(), [(STEEL_BAR, 3_000)].into_iter().collect());
        assert_eq!(anvil_short(&s), None);
        // an adamant piece short (the book or the stock) with the furnace side holding 4 bars (a run needs BAR_MIN): the lead's steel still comes
        s.fleet.bar_bank.insert("Cy Chandl".into(), [(STEEL_BAR, 30_000), (ADAMANT_BAR, 4)].into_iter().collect());
        s.fleet.stock_seen.insert("Cy Chandl".into(), crate::stock::STOCK.iter().map(|(o, _, t)| (*o, if *o == 1331 { 0 } else { t * 3 })).collect());
        assert_eq!(anvil_short(&s), Some((STEEL_BAR, 30_000)), "the adamant bar the furnace can't fill yet does not hold the xp bars back");
    }
}

#[cfg(test)]
mod dead_node_tests {
    use super::*;

    /// a Digger's home rock: exec's typed timeout names the loc (Fail::loc), and three in a row give it up (task::gather);
    /// a wedge or another loc's timeout doesn't count
    #[test]
    fn home_rock_timeouts_come_typed_from_exec() {
        let mut e = Exec::new(Arc::new(Default::default()), Arc::new(Default::default()));
        let mut o = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        let mut w = World::default();
        w.me.pos = Some((2634, 3137, 0));
        w.inv.slots = vec![None; 28];
        let mut st = gather::State::default(); st.home = Some((2092, 2634, 3136));
        for k in 0..3 {
            e.set(vec![Action::OpLoc { op: 1, id: 2092, x: 2634, z: 3136, until: Cond::FreeAtMost(0), timeout: 0, resend: 3 }]);
            let f = (0..1000).find_map(|_| { std::thread::sleep(Duration::from_millis(1)); match e.tick(&w, &mut o) { Status::Failed(f) => Some(f), _ => None } }).expect("timed out");
            assert_eq!(f.loc(), Some((2092, 2634, 3136)), "{f}");
            assert_eq!(f.kind, crate::exec::FailKind::Timeout, "{f}");
            let ev = gather::on_fail("Ada Digger", &f, &mut st);
            assert_eq!(ev.is_some(), k == 2, "event only on the 3rd: {ev:?}");
        }
        assert_eq!(st.home_dead.map(|(k, _)| k), Some((2092, 2634, 3136)));
        let wedged = crate::exec::Fail::new("wedged: 'op1 loc 2092' still current after 40 s (deadline 35 s)".into(), None);
        assert!(gather::on_fail("Ada Digger", &wedged, &mut st).is_none());
    }

    /// under the Dwarven Mine the legs go by webwalk: the ladder is 81 tiles round from Nurmof's room, and a plain walk
    /// timed out at 3004,9813 for four bots (2026-11-22)
    #[test]
    fn dwarf_mine_legs_travel() {
        let mut w = World::default();
        w.me.pos = Some((3004, 9813, 0));
        w.inv.slots = vec![None; 28];
        let m = Member { name: "Ada Digger".into(), job: Job::Digger, stage: 0, retired: false, site: None, anvil: None };
        assert!(matches!(dwarf_plan(&m, &w).first(), Some(Action::Travel(_))));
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

    /// every hub site's haul bank is one of the fleet's banks (a bot stranded west must have a bank it can reach)
    #[test]
    fn hub_banks_are_fleet_banks() {
        let _ = load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json"));
        let Some(st) = try_sites() else { return };
        for x in st.sites.iter().filter(|x| x.hub.is_some()) {
            let [id, bx, bz] = x.haul_bank.unwrap();
            assert!(BANKS.contains(&(id as u16, bx, bz)), "{}: haul bank {bx},{bz} not in BANKS", x.name);
        }
    }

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

    /// a gatherer short of food walks to the cooks' food desk once, up to GATHER_FOOD, and keeps what it gets; trips are
    /// capped fleet-wide except beside the cooks; the western hub and a full pack don't go
    #[test]
    fn gatherer_food_trip() {
        load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let rt = Routes::new();
        let s = sites().sites.iter().find(|x| x.cook_room.is_some()).unwrap();
        let wait = s.cook_wait.unwrap();
        let bot = |at: (i32, i32), held: &[u16]| {
            let mut w = World::default();
            w.me.pos = Some((at.0, at.1, 0));
            w.inv.slots = vec![None; 28];
            w.inv.slots[0] = Some((AXE, 1));
            for (i, o) in held.iter().enumerate() { w.inv.slots[1 + i] = Some((*o, 1)); }
            w
        };
        let at_cooks = (wait[0], wait[1]);
        assert!(food_trip("Fay Fisher", &bot(at_cooks, &[]), &rt, &sh).is_some(), "short: to the desk");
        assert!(crate::courier::food_errand("Fay Fisher"), "on the errand: it stands at the desk");
        assert!(food_trip("Fay Fisher", &bot(at_cooks, &[315, 315]), &rt, &sh).is_none(), "two held: done");
        assert!(sh.lock().events.iter().any(|e| e.contains("Fay Fisher: food 2/2 held")), "booked once done");
        assert!(!FOOD_TRIPS.lock().contains_key("Fay Fisher"));
        // any food counts; it's kept from drops and deposits
        assert!(food_trip("Fay Fisher", &bot(at_cooks, &[2309, 315]), &rt, &sh).is_none());
        assert!(crate::quest::survive::FOOD.iter().all(|(f, _)| KEEP.contains(f)), "food never dropped or banked as junk");
        assert!(deposit_junk(&bot(at_cooks, &[315, 315, 1511])).len() == 1, "logs banked, the shrimps kept");
        // a full pack, the western hub: no trip
        let mut full = bot(at_cooks, &[]); full.inv.slots = vec![Some((1511, 1)); 28];
        assert!(food_trip("Fay Fisher", &full, &rt, &sh).is_none());
        assert!(food_trip("Wes Delver", &bot((2613, 3094), &[]), &rt, &sh).is_none(), "two boats away");
        // the fleet-wide cap: FOOD_TRIPS_MAX away from the cooks hold every slot; a bot beside the cooks still goes
        { let mut t = FOOD_TRIPS.lock(); for i in 0..FOOD_TRIPS_MAX { t.insert(format!("Far {i}"), Instant::now()); } }
        assert!(food_trip("Late Hewer", &bot((3164, 3272), &[]), &rt, &sh).is_none(), "every slot taken");
        assert!(food_trip("Kit Fisher", &bot(at_cooks, &[]), &rt, &sh).is_some(), "beside the cooks: no slot needed");
        { let mut t = FOOD_TRIPS.lock(); t.retain(|k, _| !k.starts_with("Far ")); }
        // a trip over FOOD_TRIP_FOR is given up and skipped a while
        FOOD_TRIPS.lock().insert("Old Hewer".into(), Instant::now() - FOOD_TRIP_FOR - Duration::from_secs(1));
        assert!(food_trip("Old Hewer", &bot(at_cooks, &[]), &rt, &sh).is_none());
        assert!(food_trip("Old Hewer", &bot(at_cooks, &[]), &rt, &sh).is_none(), "skipped");
    }

    /// qm_in: the Quartermaster takes every note stack a Digger or carrier holds (not a Smith's), and a smelter's iron
    /// still comes first; cook_food: the owner cook (first by name) gives a short bot shrimps up to its want and its pack's room
    #[test]
    fn qm_in_and_cook_food_loads() {
        load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        let mut s = Shared::default();
        let mem = |n: &str, job: Job| Member { name: n.into(), job, stage: 0, retired: false, site: None, anvil: None };
        s.roster = vec![mem("Dig Ger", Job::Digger), mem("Sam Smith", Job::Smith), mem("Car Rier", Job::Carrier), mem("Ann Cook", Job::Cook), mem("Zed Cook", Job::Cook), mem("Wes Hewer", Job::Woodcutter)];
        let live = |s: &mut Shared, n: &str, inv: &[(u16, u32)]| { s.live.entry(n.into()).or_default().inv = inv.to_vec(); };
        live(&mut s, "Dig Ger", &[(CERT_CLAY, 30), (CERT_IRON, 100), (AXE, 1)]);
        live(&mut s, "Sam Smith", &[(CERT_IRON, 100)]);
        live(&mut s, "Car Rier", &[]);
        let spec = qm_in_desk();
        assert_eq!(spec.flow, crate::desk::Flow::ToOwner);
        assert_eq!(qm_load(&s, &spec, "Dig Ger"), Some(vec![(CERT_CLAY, 0), (CERT_IRON, 0)]), "every stack it holds, all of it");
        assert_eq!(qm_load(&s, &spec, "Sam Smith"), None, "a smelter takes iron, it doesn't hand notes in");
        assert_eq!(qm_load(&s, &spec, "Car Rier"), None, "nothing held");
        // the owner is the first cook by name; gatherers are given up to GATHER_FOOD
        assert_eq!(cook_food_owner(&s).as_deref(), Some("Ann Cook"));
        let food = cook_food_desk();
        assert_eq!(food.flow, crate::desk::Flow::ToPartner);
        live(&mut s, "Ann Cook", &[(crate::courier::SHRIMPS, 12)]);
        live(&mut s, "Wes Hewer", &[(AXE, 1)]);
        assert_eq!(cook_food_load(&s, &food, "Wes Hewer"), None, "gatherers fetch no food (GATHER_FETCH off)");
        live(&mut s, "Ann Cook", &[]);
        live(&mut s, "Wes Hewer", &[(AXE, 1)]);
        assert_eq!(cook_food_load(&s, &food, "Wes Hewer"), None, "the owner has none");
        assert_eq!(cook_food_load(&s, &food, "Car Rier").is_none(), true);
        live(&mut s, "Ann Cook", &[(crate::courier::SHRIMPS, 12)]);
        assert_eq!(cook_food_load(&s, &food, "Car Rier"), Some(vec![(crate::courier::SHRIMPS, crate::courier::QUEST_FOOD)]), "a courier's want");
        // a giants Steel is given GIANT_FOOD (the owner keeps COOK_FOOD_KEEP of them)
        s.roster.push(mem("Ada Steel", Job::Duelist));
        live(&mut s, "Ada Steel", &[(crate::duel::BRONZE_SWORD, 1)]);
        live(&mut s, "Ann Cook", &[(crate::courier::SHRIMPS, COOK_FOOD_KEEP)]);
        assert_eq!(cook_food_load(&s, &food, "Ada Steel"), Some(vec![(crate::courier::SHRIMPS, crate::farm::GIANT_FOOD)]));
        assert!(COOK_FOOD_KEEP >= crate::farm::GIANT_FOOD);
        // a cook holding only anchovies serves a giants Steel; anchovies held count as food
        live(&mut s, "Ann Cook", &[(crate::farm::ANCHOVIES, COOK_FOOD_KEEP)]);
        assert_eq!(cook_food_load(&s, &food, "Ada Steel"), Some(vec![(crate::farm::ANCHOVIES, crate::farm::GIANT_FOOD)]));
        live(&mut s, "Ada Steel", &[(crate::duel::BRONZE_SWORD, 1), (crate::farm::ANCHOVIES, crate::farm::GIANT_FOOD)]);
        assert_eq!(cook_food_load(&s, &food, "Ada Steel"), None, "fed on anchovies");
        // a Fisher on a combat shift (farm.rs) wants SHIFT_FOOD, anchovies first, then shrimps; off shift, GATHER_FOOD shrimps
        s.roster.push(mem("Ike Fisher-cf", Job::Fisher));
        live(&mut s, "Ike Fisher-cf", &[(NET, 1)]);
        live(&mut s, "Ann Cook", &[(crate::courier::SHRIMPS, 12), (crate::farm::ANCHOVIES, 1), (crate::farm::ANCHOVIES, 1), (crate::farm::ANCHOVIES, 1)]);
        assert_eq!(cook_food_load(&s, &food, "Ike Fisher-cf"), None, "off shift: no food");
        crate::farm::test_on_shift("Ike Fisher-cf", true);
        assert_eq!(cook_food_load(&s, &food, "Ike Fisher-cf"), Some(vec![(crate::farm::ANCHOVIES, 3), (crate::courier::SHRIMPS, crate::farm::SHIFT_FOOD - 3)]));
        crate::farm::test_on_shift("Ike Fisher-cf", false);
        // off shift: shrimps first, then anchovies (they heal the same)
        live(&mut s, "Ann Cook", &[(crate::courier::SHRIMPS, 1), (crate::farm::ANCHOVIES, 1), (crate::farm::ANCHOVIES, 1)]);
        assert_eq!(cook_food_load(&s, &food, "Ike Fisher-cf"), None);
        assert!(KEEP.contains(&crate::farm::ANCHOVIES), "a fisher's full-pack drop keeps its anchovies");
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
        s.roster.push(Member { name: "Ada Cutler".into(), job: Job::Cutler, stage: 0, retired: false, site: None, anvil: None });
        let spec = knife_desk();
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), None, "the Cutler holds none");
        s.live.insert("Ada Cutler".into(), Live { inv: vec![(KNIFE, 1); 3], ..Default::default() });
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), Some(vec![(KNIFE, 1)]));
        s.live.insert("Bo Hewer".into(), Live { inv: vec![(KNIFE, 1)], ..Default::default() });
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), None, "already has one");
    }

    /// slice 2 (Q6): the Cutler hands a mithril axe to a Woodcutter (Woodcutting 21+) without mithril or better, with or
    /// without a knife; it takes axes off its tile only while its Woodcutters lack them
    #[test]
    fn cutler_hands_mithril_axes() {
        let mut s = Shared::default();
        s.roster.push(Member { name: "Ada Cutler".into(), job: Job::Cutler, stage: 0, retired: false, site: None, anvil: None });
        for n in ["Bo Hewer", "Cy Hewer", "Di Hewer"] {
            s.roster.push(Member { name: n.into(), job: Job::Woodcutter, stage: 0, retired: false, site: None, anvil: None });
            s.fleet.stats.insert(n.into(), ([70, 1, 1, 1, 1, 1], [0; 6]));
        }
        s.fleet.stats.insert("Di Hewer".into(), ([20, 1, 1, 1, 1, 1], [0; 6]));
        let on = |inv: Vec<(u16, u32)>, worn: Vec<(u16, u32)>| Live { online: true, inv, worn, ..Default::default() };
        s.live.insert("Bo Hewer".into(), on(vec![(KNIFE, 1), (1353, 1)], vec![(1351, 1)]));
        s.live.insert("Cy Hewer".into(), on(vec![(KNIFE, 1), (1355, 1)], vec![(1351, 1)]));
        s.live.insert("Di Hewer".into(), on(vec![(KNIFE, 1)], vec![(1351, 1)]));
        s.live.insert("Ada Cutler".into(), on(vec![(KNIFE, 1)], vec![]));
        let spec = knife_desk();
        assert_eq!(axe_demand(&s), 1, "Bo lacks one; Cy has mithril; Di is under Woodcutting 21");
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), None, "the Cutler holds no axe yet");
        s.live.insert("Ada Cutler".into(), on(vec![(KNIFE, 1), (1355, 1)], vec![]));
        assert_eq!(axe_demand(&s), 0, "the one it holds covers Bo");
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), Some(vec![(1355, 1)]));
        assert_eq!(knife_load(&s, &spec, "Cy Hewer"), None);
        s.live.insert("Bo Hewer".into(), on(vec![(1353, 1)], vec![(1351, 1)]));
        assert_eq!(knife_load(&s, &spec, "Bo Hewer"), Some(vec![(KNIFE, 1), (1355, 1)]), "both in one trade");
        let mut w = World::default();
        w.stats.insert(STAT_WOODCUTTING, (0, 70));
        w.inv.slots = vec![Some((1353, 1))];
        assert!(wants_axe(&w));
        // at the desk only while the Cutler holds what we lack
        assert!(cutler_has_for(&s, &w), "no knife, the Cutler has knives (and an axe)");
        w.inv.slots = vec![Some((1353, 1)), Some((KNIFE, 1))];
        assert!(cutler_has_for(&s, &w), "a knife; wants the axe the Cutler holds");
        s.live.insert("Ada Cutler".into(), on(vec![(KNIFE, 1)], vec![]));
        assert!(!cutler_has_for(&s, &w), "a knife, and the Cutler has no axe: not at the desk");
        w.worn.slots = vec![None, None, None, Some((1357, 1))];
        assert!(!wants_axe(&w), "adamant worn");
    }
}

#[cfg(test)]
mod ore_tests {
    use super::*;
    fn load() { let _ = load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")); }
    /// an anvil Smith handed a note stack banks it (the deposit un-notes it) and withdraws the bars unnoted, wherever it waits
    #[test]
    fn anvil_smith_unnotes_the_carry() {
        load();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let m = Member { name: "Nia Fisher".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) };
        let mut w = World::default();
        let (_, bx, bz) = VAR_W_BOOTH;
        w.me.pos = Some((bx - 1, bz, 0)); w.bank_seen = true;
        w.stats.insert(STAT_SMITHING, (13_034_431, 99));
        // (steel: the stock's bar, stock.rs; iron is smithed for nothing any more)
        w.inv.slots = vec![Some((HAMMER, 1)), Some((bar_cert(STEEL_BAR), 60))];
        let v = iron_plan(&m, &w, &Routes::default(), &sh).expect("a plan");
        let Some(Action::BankOps { ops, .. }) = v.first() else { panic!("{v:?}") };
        assert!(ops.iter().any(|o| matches!(o, BankOp::DepositAll(2354))), "{ops:?}");
        assert!(ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: STEEL_BAR, noted: false, .. })), "{ops:?}");
        assert!(!ops.iter().any(|o| matches!(o, BankOp::DepositAll(HAMMER))), "{ops:?}");
    }
    /// the smithing bank step keeps the book's piece only while keep_wares does: 23 xp platebodies for a claim of 6 go in the bank
    #[test]
    fn book_piece_kept_only_within_the_demand() {
        let body = 1119;
        assert_eq!(book_piece_kept(Some(body), &[body]), body, "within the claim: kept for the courier");
        assert_eq!(book_piece_kept(Some(body), &[]), 0, "over the demand (keep_wares dropped it): banked");
        assert_eq!(book_piece_kept(None, &[body]), 0);
    }
    fn recipes() -> Vec<Recipe> {
        let r = |name: &str, bar, level, ore, sec: Option<u16>, sec_n| Recipe { name: name.into(), bar, level, ore, n: 1, sec, sec_n };
        vec![r("iron", IRON_BAR, 15, IRON, None, 0), r("steel", STEEL_BAR, 30, IRON, Some(COAL), 2), r("mithril", MITHRIL_BAR, 50, MITHRIL_ORE, Some(COAL), 4)]
    }

    /// the Quartermaster's note list comes from content (generated trades): coal and mithril notes join clay, copper, iron
    #[test]
    fn trades_come_from_content() {
        load();
        let t = qm_trades();
        for c in [CERT_CLAY, CERT_COPPER, CERT_IRON, CERT_COAL, CERT_MITHRIL] { assert!(t.contains(&c), "{c} missing from {t:?}"); }
        assert_eq!(cert_of(COAL), Some(CERT_COAL));
        assert_eq!(cert_of(MITHRIL_ORE), Some(CERT_MITHRIL));
        // the generated recipes are the furnace's: steel 1 iron + 2 coal at 30, mithril 1 ore + 4 coal at 50
        let rs = &sites().recipes;
        let steel = rs.iter().find(|r| r.bar == STEEL_BAR).expect("steel recipe");
        assert_eq!((steel.level, steel.ore, steel.n, steel.sec, steel.sec_n), (30, IRON, 1, Some(COAL), 2));
        let mith = rs.iter().find(|r| r.bar == MITHRIL_BAR).expect("mithril recipe");
        assert_eq!((mith.level, mith.ore, mith.n, mith.sec, mith.sec_n), (50, MITHRIL_ORE, 1, Some(COAL), 4));
        // slice 4: adamantite notes are traded, and the furnace's adamant bar is 1 ore + 6 coal at 70 (4 bars a pack)
        assert!(t.contains(&CERT_ADAMANTITE), "{t:?}");
        let addy = rs.iter().find(|r| r.bar == ADAMANT_BAR).expect("adamant recipe");
        assert_eq!((addy.level, addy.ore, addy.n, addy.sec, addy.sec_n, addy.loads()), (70, ADAMANTITE_ORE, 1, Some(COAL), 6, (4, 24)));
    }

    /// slice 4: the adamantite sites (gen-fleet-sites.py, wild=True): Mining 70, every load into the Quartermaster's bank, no hostile
    /// spawn reaching a rock (the hobgoblin mine and the scorpions' rocks are out), the Wilderness one included
    #[test]
    fn adamantite_sites() {
        load();
        let v: Vec<&Site> = sites().sites.iter().filter(|x| x.ore == Some(ADAMANTITE_ORE)).collect();
        assert!(!v.is_empty(), "no adamantite site");
        let fal_w = sites().fal_w_booth;
        for x in &v {
            assert_eq!((x.min, x.cert, x.cap, x.haul_bank), (70, Some(CERT_ADAMANTITE), x.locs.len(), Some(fal_w)), "{}", x.name);
            assert!(x.flush.unwrap() <= 5, "{}: a slow ore banks early", x.name);
            for l in &x.locs { assert!(!(3070..=3090).contains(&l[1]) || !(3740..=3780).contains(&l[2]), "{}: a hobgoblin-mine rock {l:?}", x.name); }
        }
        assert!(v.iter().any(|x| x.name == "adamantite_lumbridge_swamp" && x.locs.len() == 2), "{:?}", v.iter().map(|x| &x.name).collect::<Vec<_>>());
        assert!(v.iter().any(|x| crate::webwalk::graph::in_wilderness(x.center[0], x.center[1])), "the Wilderness rock (Pirates' Hideout)");
    }

    /// a hand-over with a pack of bars: the bars go in first, or the noted withdraws find no slot (live 2026-11-25: five anvil Smiths
    /// with 27 mithril bars and a hammer timed out at op 0, every hand-over)
    #[test]
    fn hand_over_banks_the_bars_for_room() {
        load();
        let mut s = Shared::default();
        s.fleet.stock.insert(CERT_IRON, 1_000_000); // (no iron shipper: the Carrier is the armour courier)
        let (sx, sz) = crate::supply::STATION;
        s.roster.push(Member { name: "Wren Chandl".into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None });
        s.live.insert("Wren Chandl".into(), crate::army::Live { online: true, pos: Some((sx, sz, 0)), inv: vec![(COINS, 9)], ..Default::default() });
        let sh = Arc::new(Mutex::new(s));
        let m = Member { name: "Zz Handy".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) };
        let mut w = World::default();
        let (_, bx, bz) = VAR_W_BOOTH;
        w.me.pos = Some((bx - 1, bz, 0)); w.bank_seen = true;
        w.stats.insert(STAT_SMITHING, (1_000_000, 73));
        w.inv.slots = std::iter::once(Some((HAMMER, 1))).chain(std::iter::repeat_n(Some((MITHRIL_BAR, 1)), 27)).collect();
        w.bank.slots = vec![Some((1325, 10)), Some((MITHRIL_BAR, 100))];
        let v = iron_plan(&m, &w, &Routes::default(), &sh).expect("a plan");
        let Some(Action::BankOps { ops, .. }) = v.first() else { panic!("{v:?}") };
        let dep = ops.iter().position(|o| matches!(o, BankOp::DepositAll(MITHRIL_BAR))).expect("the bars in");
        let wd = ops.iter().position(|o| matches!(o, BankOp::Withdraw { obj: 1325, noted: true, .. })).expect("the scimitars out noted");
        assert!(dep < wd && !ops.iter().any(|o| matches!(o, BankOp::DepositAll(HAMMER))), "{ops:?}");
    }

    /// slice 4: a coal Digger at Mining 70 climbs to adamantite while it is short (coal short too: only a 70 can mine it), and an iron
    /// Digger (iron over its share) takes the coal rock it left; a 69 is never sent
    #[test]
    fn mining_70_diggers_climb_to_adamantite() {
        load();
        let mut s = Shared::default();
        s.fleet.stock.insert(CERT_IRON, 68_000);
        for (i, lvl) in [(0, 72u8), (1, 69), (2, 20)] {
            let n = format!("Dig {i}");
            s.roster.push(Member { name: n.clone(), job: Job::Digger, stage: 0, retired: false, site: Some(if i == 2 { "iron_rimmington" } else { "coal_falador_underground" }.into()), anvil: None });
            s.fleet.stats.insert(n, ([1, 1, lvl, 1, 1, 1], [0; 6]));
        }
        // (the fleet's 79 Diggers: the shares are of all of them; the rest on iron, so coal is short too)
        for i in 3..79 { s.roster.push(Member { name: format!("Dig {i}"), job: Job::Digger, stage: 0, retired: false, site: Some("iron_zoo".into()), anvil: None }); }
        let (coal, iron) = (sites().site("coal_falador_underground").unwrap(), sites().site("iron_rimmington").unwrap());
        let addy = sites().site("adamantite_lumbridge_swamp").unwrap();
        assert_eq!(ore_move(&s, "Dig 0", &coal, &addy), Some(" (ore level)"));
        assert_eq!(best_site(&s, "Dig 1").map(|x| x.ore), Some(Some(COAL)), "a 69 can't be dealt adamantite");
        assert_eq!(ore_move(&s, "Dig 2", &iron, &coal), Some(" (ore demand)"));
        assert_eq!(ore_move(&s, "Dig 0", &addy, &coal), None, "never back down while adamantite is short");
    }

    /// backlog 50: a furnace Smith smelts iron past FURNACE_IRON_CAP only while the Quartermaster holds an iron surplus, and coal work comes first
    #[test]
    fn furnace_iron_past_the_cap_only_in_a_surplus_and_after_coal() {
        load();
        let mut s = Shared::default();
        // no surplus: the 400 cap holds
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS); s.fleet.stock.insert(CERT_COAL, 0);
        assert_eq!(qm_smelt_load(&s, 67, FURNACE_IRON_CAP), None, "30,000 is not over 30,000");
        assert!(qm_smelt_load(&s, 67, 0).is_some_and(|l| l == vec![(CERT_IRON, 300)]), "under the cap: the old pack-load");
        // a surplus: past the cap, a small load, up to FURNACE_IRON_CAP_SURPLUS
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS + 1);
        assert_eq!(qm_smelt_load(&s, 67, FURNACE_IRON_CAP), Some(vec![(CERT_IRON, SURPLUS_IRON_LOAD)]));
        assert_eq!(qm_smelt_load(&s, 67, FURNACE_IRON_CAP_SURPLUS - 1), Some(vec![(CERT_IRON, SURPLUS_IRON_LOAD)]));
        assert_eq!(qm_smelt_load(&s, 67, FURNACE_IRON_CAP_SURPLUS), None);
        // coal on hand (60 notes: 2 steel packs): the coal work comes first, in a surplus or not
        s.fleet.stock.insert(CERT_COAL, 60);
        assert_eq!(qm_smelt_load(&s, 67, FURNACE_IRON_CAP), Some(vec![(CERT_IRON, 27), (CERT_COAL, 54)]), "3 steel packs, not iron");
        assert_eq!(qm_smelt_load(&s, 67, 0), Some(vec![(CERT_IRON, 27), (CERT_COAL, 54)]));
        // the iron is taken at the very time coal runs out again
        s.fleet.stock.insert(CERT_COAL, 10);
        assert_eq!(qm_smelt_load(&s, 67, 0), Some(vec![(CERT_IRON, SURPLUS_IRON_LOAD)]));
    }

    /// backlog 50: the xp lead's bar run brings iron only in an iron surplus and only when it holds no steel, mithril or adamant to smith
    #[test]
    fn xp_lead_gets_iron_only_when_it_has_no_other_bar() {
        let mut s = Shared::default();
        for (n, anvil, lvl, xp) in [("Zed Cooper", true, 76u8, 1_359_526u32), ("Cy Chandl", false, 69, 684_735)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(anvil) });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, lvl], [0, 0, 0, 0, 0, xp]));
            s.live.insert(n.into(), crate::army::Live { online: true, ..Default::default() });
        }
        s.fleet.stock_seen.insert("Cy Chandl".into(), crate::stock::STOCK.iter().map(|(o, _, t)| (*o, t * 3)).collect());
        // the furnace side banks 14,480 iron bars and 3,000 steel (under the 4,000 reserve: none for xp); no surplus yet
        s.fleet.bar_bank.insert("Cy Chandl".into(), [(IRON_BAR, 14_480), (STEEL_BAR, 3_000)].into_iter().collect());
        assert_eq!(anvil_short(&s), None, "no iron surplus, no steel over the reserve: nothing for the lead");
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS + 1);
        assert_eq!(anvil_short(&s), Some((IRON_BAR, 14_480)), "the surplus fills the idle gap");
        // steel over the reserve comes first (the same run list, best xp first)
        s.fleet.bar_bank.insert("Cy Chandl".into(), [(IRON_BAR, 14_480), (STEEL_BAR, 30_000)].into_iter().collect());
        assert_eq!(anvil_short(&s), Some((STEEL_BAR, 30_000)));
        // the lead holds steel to smith (10 or more): no iron run, whatever the furnace side holds
        s.fleet.bar_bank.insert("Zed Cooper".into(), [(STEEL_BAR, LEAD_BUF)].into_iter().collect());
        assert_eq!(anvil_short(&s), None, "steel in hand and on its way: iron waits");
        s.fleet.bar_bank.insert("Cy Chandl".into(), [(IRON_BAR, 14_480), (STEEL_BAR, 3_000)].into_iter().collect());
        assert_eq!(anvil_short(&s), Some((IRON_BAR, 14_480)), "the lead's own steel under the reserve is no xp work: iron fills the gap");
        // out of steel again, and the lead already holds LEAD_BUF iron: no run
        s.fleet.bar_bank.insert("Zed Cooper".into(), [(IRON_BAR, LEAD_BUF)].into_iter().collect());
        assert_eq!(anvil_short(&s), None);
        // the surplus gone: no iron
        s.fleet.bar_bank.remove("Zed Cooper");
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS);
        assert_eq!(anvil_short(&s), None);
    }

    fn iron_two(lead_iron: u32, hal_iron: u32) -> Shared {
        let mut s = Shared::default();
        for (n, lvl, xp) in [("Bo Smith", 75u8, 1_400_000u32), ("Hal Weaver", 68, 659_000), ("Zed Cooper", 88, 3_000_000)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, lvl], [0, 0, 0, 0, 0, xp]));
            s.live.insert(n.into(), crate::army::Live { online: true, ..Default::default() });
        }
        s.roster.push(Member { name: "Cy Chandl".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(false) });
        s.fleet.stats.insert("Cy Chandl".into(), ([1, 1, 1, 1, 1, 79], [0; 6]));
        s.live.insert("Cy Chandl".into(), crate::army::Live { online: true, ..Default::default() });
        s.fleet.stock_seen.insert("Cy Chandl".into(), crate::stock::STOCK.iter().map(|(o, _, t)| (*o, t * 3)).collect());
        s.fleet.bar_bank.insert("Cy Chandl".into(), [(IRON_BAR, 14_480), (STEEL_BAR, 3_000)].into_iter().collect());
        s.fleet.bar_bank.insert("Bo Smith".into(), [(IRON_BAR, lead_iron)].into_iter().collect());
        s.fleet.bar_bank.insert("Hal Weaver".into(), [(IRON_BAR, hal_iron), (STEEL_BAR, 58)].into_iter().collect());
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS + 1);
        s
    }

    /// backlog 51 slice 2: a second iron Smith is an online anvil Smith under the top level that is not the lead, only in an iron surplus
    #[test]
    fn second_iron_smith_is_not_the_lead_and_needs_a_surplus() {
        let mut s = iron_two(0, 0);
        assert_eq!(xp_lead(&s).as_deref(), Some("Bo Smith"));
        assert!(iron_second(&s, "Hal Weaver"));
        assert!(!iron_second(&s, "Bo Smith"), "the lead is not its own second");
        assert!(!iron_second(&s, "Zed Cooper"), "an 88 has nothing to gain");
        assert!(!iron_second(&s, "Cy Chandl"), "a furnace Smith is no anvil Smith");
        s.live.get_mut("Hal Weaver").unwrap().online = false;
        assert!(!iron_second(&s, "Hal Weaver"), "offline");
        s.live.get_mut("Hal Weaver").unwrap().online = true;
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS);
        assert!(!iron_second(&s, "Hal Weaver"), "no surplus");
        // with the lead offline the 68 leads, and has no second
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS + 1);
        s.live.get_mut("Bo Smith").unwrap().online = false;
        assert_eq!(xp_lead(&s).as_deref(), Some("Hal Weaver"));
        assert!(!iron_second(&s, "Hal Weaver"));
    }

    /// backlog 51 slice 2: the second iron Smith keeps LEAD_BUF of iron ahead and ANVIL_BUF of anything else (never steel, mithril, adamant), and
    /// the bar run brings iron for it last, after the lead's own list
    #[test]
    fn second_iron_smith_wants_only_iron_and_the_run_follows() {
        let s = iron_two(LEAD_BUF, 0);
        assert_eq!(anvil_buf_for(&s, "Hal Weaver", IRON_BAR), LEAD_BUF);
        assert_eq!(anvil_buf_for(&s, "Hal Weaver", STEEL_BAR), ANVIL_BUF);
        assert_eq!(anvil_buf_for(&s, "Bo Smith", STEEL_BAR), LEAD_BUF);
        // the lead holds LEAD_BUF iron, Hal none: the run is for Hal's iron
        assert_eq!(anvil_short(&s), Some((IRON_BAR, 14_480)));
        let s = iron_two(LEAD_BUF, 63);
        assert_eq!(anvil_short(&s), Some((IRON_BAR, 14_480)), "63 iron in its bank is under LEAD_BUF");
        let s = iron_two(LEAD_BUF, LEAD_BUF);
        assert_eq!(anvil_short(&s), None, "both hold LEAD_BUF iron (Hal's 58 steel is over ANVIL_BUF)");
        let mut s = iron_two(LEAD_BUF, 0);
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS);
        assert_eq!(anvil_short(&s), None, "no surplus: no iron for either");
    }

    /// backlog 51 slice 2: the lead keeps one BAR_GIVE load of the courier's iron while it holds under LEAD_BUF itself
    #[test]
    fn the_lead_keeps_a_load_of_iron_from_the_second_smith() {
        let s = iron_two(10, 0);
        let g = crate::supply::BAR_GIVE;
        assert_eq!(iron_share(&s, "Hal Weaver", IRON_BAR, 100), 100 - g);
        assert_eq!(iron_share(&s, "Hal Weaver", IRON_BAR, g), 0, "one load only: it is the lead's");
        assert_eq!(iron_share(&s, "Hal Weaver", STEEL_BAR, 100), 100, "other bars are not reserved here (they are not handed to it at all)");
        assert_eq!(iron_share(&s, "Bo Smith", IRON_BAR, 100), 100);
        let s = iron_two(LEAD_BUF, 0);
        assert_eq!(iron_share(&s, "Hal Weaver", IRON_BAR, 100), 100, "the lead is stocked");
    }

    /// slice 4: the coal for the adamantite notes on hand is kept back from smelters under Smithing 70 (the 67s took every coal note as
    /// it came in, so an adamant pack's 24 coal never stood at the desk), up to one SMELT_PACKS load
    #[test]
    fn adamant_coal_is_kept_for_the_adamant_smelter() {
        load();
        let mut s = Shared::default();
        s.fleet.stock.insert(CERT_IRON, 100_000); s.fleet.stock.insert(CERT_COAL, 30); s.fleet.stock.insert(CERT_ADAMANTITE, 4);
        let stock = |o: u16| cert_of(o).map_or(0, |c| s.fleet.stock_of(c));
        assert_eq!(coal_reserve(&sites().recipes, 67, &stock), 24, "4 adamantite x 6 coal");
        assert_eq!(coal_reserve(&sites().recipes, 73, &stock), 0);
        // a 67 at its iron cap gets nothing (without the reserve: 9 iron + 18 coal, a steel pack)
        assert_eq!(qm_smelt_load(&s, 67, FURNACE_IRON_CAP_SURPLUS), None); // (100,000 iron notes: a surplus, the higher cap)
        assert_eq!(qm_smelt_load(&s, 73, 0), Some(vec![(CERT_ADAMANTITE, 4), (CERT_COAL, 24)]), "the adamant pack");
        s.fleet.stock.insert(CERT_COAL, 60);
        assert_eq!(qm_smelt_load(&s, 67, FURNACE_IRON_CAP), Some(vec![(CERT_IRON, 18), (CERT_COAL, 36)]), "the coal over the reserve: 2 steel packs");
        // the reserve stops at one SMELT_PACKS load of adamant (240 coal) however many notes wait
        s.fleet.stock.insert(CERT_ADAMANTITE, 500);
        let stock = |o: u16| cert_of(o).map_or(0, |c| s.fleet.stock_of(c));
        assert_eq!(coal_reserve(&sites().recipes, 67, &stock), 240);
    }

    /// slice 4: adamant bars go only to anvil Smiths who can smith the stock's adamant (the med helm, 73): the courier hands a 67 its
    /// steel, never the adamant, and a 67 short of adamant starts no bar run
    #[test]
    fn adamant_bars_skip_the_anvils_under_73() {
        assert_eq!(crate::stock::bar_level(ADAMANT_BAR), 73);
        assert!(smiths_bar(Some(73), ADAMANT_BAR) && !smiths_bar(Some(72), ADAMANT_BAR) && smiths_bar(None, ADAMANT_BAR) && smiths_bar(Some(67), STEEL_BAR));
        let mut s = Shared::default();
        s.fleet.stock.insert(CERT_IRON, 1_000_000); // (no iron shipper: the Carrier is the armour courier)
        let (sx, sz) = crate::supply::STATION;
        s.roster.push(Member { name: "Wren Chandl".into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None });
        s.live.insert("Wren Chandl".into(), crate::army::Live { online: true, pos: Some((sx, sz, 0)), inv: vec![(bar_cert(ADAMANT_BAR), 40), (bar_cert(STEEL_BAR), 10), (COINS, 9)], ..Default::default() });
        for (n, lvl) in [("Hal Weaver", 67u8), ("Zed Cooper", 75)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) });
            s.live.insert(n.into(), crate::army::Live { online: true, pos: Some((sx, sz, 0)), inv: vec![(HAMMER, 1)], ..Default::default() });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, lvl], [0; 6]));
            s.fleet.bar_bank.insert(n.into(), HashMap::new());
        }
        let spec = crate::supply::anvil_bar_desk();
        assert_eq!(crate::supply::anvil_bar_load(&s, &spec, "Zed Cooper"), Some(vec![(bar_cert(ADAMANT_BAR), 0)]), "the 75 takes the bigger stack");
        assert_eq!(crate::supply::anvil_bar_load(&s, &spec, "Hal Weaver"), Some(vec![(bar_cert(STEEL_BAR), 0)]), "the 67: steel only");
        let mut w = World::default(); w.bank_seen = true; w.stats.insert(STAT_SMITHING, (0, 67));
        assert!(!anvil_wants_bars(&w, ADAMANT_BAR) && anvil_wants_bars(&w, STEEL_BAR));
        w.stats.insert(STAT_SMITHING, (0, 74));
        assert!(anvil_wants_bars(&w, ADAMANT_BAR));
    }

    /// every ore site names the ore and note of its rocks; coal and mithril sites exist, each with rocks and a bank
    #[test]
    fn ore_sites_exist() {
        load();
        for (ore, cert, min) in [(IRON, CERT_IRON, 15), (COAL, CERT_COAL, 30), (MITHRIL_ORE, CERT_MITHRIL, 55)] {
            let v: Vec<&Site> = sites().sites.iter().filter(|x| x.ore == Some(ore)).collect();
            assert!(!v.is_empty(), "no site for ore {ore}");
            for x in v {
                // (an underground site's min is its way in: the Mining Guild's ladder, Mining 60)
                assert_eq!(x.cert, Some(cert), "{}", x.name);
                assert!(x.min == min || (x.center[1] >= 6400 && x.min > min), "{}: min {}", x.name, x.min);
                assert!(!x.locs.is_empty() && x.haul_bank.is_some(), "{}", x.name);
            }
        }
        // a slow ore banks early and hauls small batches (mine.dbrow respawn: iron 20, coal 100, mithril 400 ticks)
        let f = |o: u16| sites().sites.iter().find(|x| x.ore == Some(o)).map(|x| (x.flush.unwrap(), x.haul.unwrap())).unwrap();
        assert_eq!(f(IRON).0, 28);
        assert!(f(COAL).0 < 28 && f(MITHRIL_ORE).0 < f(COAL).0, "{:?} {:?}", f(COAL), f(MITHRIL_ORE));
        assert!(f(MITHRIL_ORE).1 < f(COAL).1 && f(COAL).1 < f(IRON).1);
        // qm_in is one desk: a coal Digger spent 22% of an hour in its line at 15 notes a visit, so a visit carries ~45 min of ore (2026-12-15)
        assert!(f(COAL).0 >= 25 && f(MITHRIL_ORE).0 >= 7, "{:?} {:?}", f(COAL), f(MITHRIL_ORE));
    }

    /// slice 2: coal at the Mining Guild (gen-fleet-sites.py underground ore): Mining 60, banked on the surface, outside the
    /// Dwarven Mine box, and its Diggers are at work there (recovery::lost), not in a cellar a random event dropped them in
    #[test]
    fn mining_guild_coal() {
        load();
        let g: Vec<&Site> = sites().sites.iter().filter(|x| x.center[1] >= 6400).collect();
        let coal = g.iter().find(|x| x.ore == Some(COAL)).expect("an underground coal site");
        assert_eq!(coal.min, 60, "the guild ladder");
        assert!(coal.cap >= 30, "cap {}", coal.cap);
        // (pinned to the Quartermaster's bank: Falador east's booth is the one the Diggers' trips stalled at, gen-fleet-sites PINNED)
        assert_eq!(coal.haul_bank, Some(sites().fal_w_booth), "every load straight to the Quartermaster");
        for x in &g { for l in &x.locs { assert!(!((2960..=3080).contains(&l[1]) && (9780..=9900).contains(&l[2])), "{} rock in the Dwarven Mine box", x.name); } }
        let total: usize = sites().sites.iter().filter(|x| x.ore == Some(COAL)).map(|x| x.cap).sum();
        assert!(total >= 40, "coal slots {total} (13 before)");
        let mut w = World::default();
        w.me.pos = Some((coal.locs[0][1], coal.locs[0][2], 0));
        assert!(at_underground_site(&w));
        assert!(!crate::recovery::lost(Job::Digger, &w), "a Digger at the guild is at work");
        assert!(crate::recovery::lost(Job::Fisher, &w), "anyone else there was put there");
        w.me.pos = Some((3100, 9900, 0));
        assert!(!at_underground_site(&w) && crate::recovery::lost(Job::Digger, &w), "another cellar");
        w.me.pos = Some((2946, 3370, 0));
        assert!(!at_underground_site(&w));
    }

    /// slice 2: a hub (Ardougne) iron Digger is dealt an eastern coal site once iron is in surplus, though it can't pay the
    /// boats yet (its plan earns the fares at Yanille); while iron is short it stays west
    #[test]
    fn hub_iron_diggers_move_to_coal() {
        load();
        let hub = sites().sites.iter().find(|x| x.hub.is_some() && x.ore == Some(IRON)).expect("a hub iron site").name.clone();
        let mk = |iron: u32| {
            let mut s = Shared::default();
            s.fleet.stock.insert(CERT_IRON, iron);
            s.roster.push(Member { name: "Hub Dig".into(), job: Job::Digger, stage: 0, retired: false, site: Some(hub.clone()), anvil: None });
            s.fleet.stats.insert("Hub Dig".into(), ([1, 1, 70, 1, 1, 1], [0; 6]));
            s.live.insert("Hub Dig".into(), crate::army::Live { online: true, pos: Some((2600, 3230, 0)), ..Default::default() });
            s
        };
        let s = mk(140_000);
        let b = best_site(&s, "Hub Dig").expect("a site");
        assert_eq!(b.ore, Some(COAL), "dealt {}", b.name);
        assert!(b.center[0] >= WOLF_X, "east of the mountain: {}", b.name);
        let s = mk(0);
        let b = best_site(&s, "Hub Dig").expect("a site");
        assert!(b.center[0] < WOLF_X, "iron short: stays west ({})", b.name);
    }

    /// the Diggers' shares: an ore at its goal gets none, the rest follow the mix's need (iron 4 : mithril 1 : coal 12)
    #[test]
    fn shares_follow_stock() {
        let need = ore_need(&recipes());
        assert_eq!((need[&IRON], need[&MITHRIL_ORE], need[&COAL]), (4, 1, 12));
        let sh = ore_shares(&need, &|o| if o == IRON { 68_000 } else { 0 });
        assert_eq!(sh[&IRON], 0.0, "iron is stocked");
        assert!((sh[&COAL] - 12.0 / 13.0).abs() < 1e-9 && (sh[&MITHRIL_ORE] - 1.0 / 13.0).abs() < 1e-9);
        // all empty: the mix itself; all full: still the mix
        let sh = ore_shares(&need, &|_| 0);
        assert!((sh[&IRON] - 4.0 / 17.0).abs() < 1e-9 && (sh.values().sum::<f64>() - 1.0).abs() < 1e-9);
        let sh = ore_shares(&need, &|_| u32::MAX / 2);
        assert!((sh[&COAL] - 12.0 / 17.0).abs() < 1e-9);
        // coal filling up shifts the share to what is still short
        let sh = ore_shares(&need, &|o| if o == COAL { 6_000 } else { 0 });
        assert!(sh[&COAL] < 12.0 / 17.0 && sh[&IRON] > 4.0 / 17.0);
    }

    /// every Smith at 15+ is a furnace or an anvil Smith for good: the highest levels take the anvils, at most half of them, the
    /// bronze Smiths none; the keeper is a furnace Smith; a role never flips
    #[test]
    fn smiths_are_furnace_or_anvil_never_both() {
        let mut s = Shared::default();
        for (n, smith) in [("A", 70u8), ("B", 60), ("C", 55), ("D", 50), ("E", 40), ("F", 5)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: None });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, smith], [0; 6]));
        }
        assign_smith_roles(&mut s);
        let role = |s: &Shared, n: &str| s.roster.iter().find(|m| m.name == n).unwrap().anvil;
        assert_eq!(role(&s, "F"), None, "bronze: no role yet");
        let anvils: Vec<&str> = ["A", "B", "C", "D", "E"].into_iter().filter(|n| role(&s, n) == Some(true)).collect();
        assert!(!anvils.is_empty() && anvils.len() <= 2, "{anvils:?}");
        assert_eq!(anvils[0], "A", "the highest level takes an anvil");
        assert!(["A", "B", "C", "D", "E"].iter().all(|n| role(&s, n).is_some()));
        // the keeper is never an anvil Smith, even with the most bars
        for n in &anvils { s.fleet.bar_bank.insert(n.to_string(), [(IRON_BAR, 500)].into_iter().collect()); }
        assert!(bar_keeper(&s).is_some_and(|k| !anvils.contains(&k.as_str())));
        // F levels up: it gets a role, the others keep theirs
        s.fleet.stats.insert("F".into(), ([1, 1, 1, 1, 1, 15], [0; 6]));
        let before: Vec<_> = ["A", "B", "C", "D", "E"].iter().map(|n| role(&s, n)).collect();
        assign_smith_roles(&mut s);
        assert!(role(&s, "F").is_some());
        assert_eq!(before, ["A", "B", "C", "D", "E"].iter().map(|n| role(&s, n)).collect::<Vec<_>>());
    }

    /// backlog 55: idle top-level anvil Smiths turn furnace Smiths, 3 of them, never the last top anvil, only in an iron surplus and only once
    #[test]
    fn idle_tops_turn_furnace_smiths() {
        let mut s = iron_two(0, 0);
        for n in ["Cora Miller", "Nia Fisher", "Zed Sawyer"] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, 88], [0, 0, 0, 0, 0, 5_000_000]));
            s.live.insert(n.into(), crate::army::Live { online: true, ..Default::default() });
        }
        // (Zed Cooper from iron_two is the fourth 88)
        let role = |s: &Shared, n: &str| s.roster.iter().find(|m| m.name == n).unwrap().anvil;
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS);
        assert!(flip_idle_tops(&mut s, 3).is_empty(), "no surplus: no flip");
        s.fleet.stock.insert(CERT_IRON, IRON_SURPLUS + 1);
        s.live.get_mut("Cora Miller").unwrap().online = false;
        let turned = flip_idle_tops(&mut s, 3);
        assert_eq!(turned, ["Nia Fisher", "Zed Cooper", "Zed Sawyer"], "three online 88s, by name; the offline one waits");
        assert!(turned.iter().all(|n| role(&s, n) == Some(false)));
        assert_eq!(role(&s, "Cora Miller"), Some(true), "the fourth 88 keeps the anvils");
        assert_eq!((role(&s, "Bo Smith"), role(&s, "Hal Weaver")), (Some(true), Some(true)), "the anvil Smiths under 88 are not touched");
        s.live.get_mut("Cora Miller").unwrap().online = true;
        assert!(flip_idle_tops(&mut s, 3).is_empty(), "three furnace 88s already: nothing more, and the last 88 anvil stays");
        // a lost furnace 88 is replaced from the anvils only while one 88 would stay
        s.roster.iter_mut().find(|m| m.name == "Zed Sawyer").unwrap().retired = true;
        assert!(flip_idle_tops(&mut s, 3).is_empty(), "the last 88 at the anvils stays");
        // the stock's top piece sets "top": an 87 is not idle
        let mut t = iron_two(0, 0);
        t.fleet.stats.insert("Zed Cooper".into(), ([1, 1, 1, 1, 1, 87], [0; 6]));
        assert!(flip_idle_tops(&mut t, 3).is_empty());
    }

    /// the way back for the flipped 88s: by name only (other furnace Smiths, even at 88, stay), idempotent
    #[test]
    fn flipped_88s_go_back_by_name() {
        let mut s = iron_two(0, 0);
        for (n, anvil, lvl) in [("Nia Fisher", false, 88u8), ("Cora Miller", false, 88), ("Zed Sawyer", true, 88), ("Una Wright", false, 82), ("Omar Stone", false, 88)] {
            s.roster.push(Member { name: n.into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(anvil) });
            s.fleet.stats.insert(n.into(), ([1, 1, 1, 1, 1, lvl], [0; 6]));
        }
        s.roster.iter_mut().find(|m| m.name == "Zed Cooper").unwrap().anvil = Some(false);
        let role = |s: &Shared, n: &str| s.roster.iter().find(|m| m.name == n).unwrap().anvil;
        let mut back = restore_flipped_tops(&mut s);
        back.sort();
        assert_eq!(back, ["Cora Miller", "Nia Fisher", "Zed Cooper"]);
        assert_eq!((role(&s, "Omar Stone"), role(&s, "Una Wright")), (Some(false), Some(false)));
        assert!(restore_flipped_tops(&mut s).is_empty(), "idempotent");
    }

    /// a site this bot found no safe path to is skipped for that bot only, and assign_job deals another
    #[test]
    fn no_safe_path_site_is_skipped_per_bot() {
        load();
        let mut s = Shared::default();
        s.roster.push(Member { name: "Skip Me".into(), job: Job::Digger, stage: 0, retired: false, site: None, anvil: None });
        s.roster.push(Member { name: "Other".into(), job: Job::Digger, stage: 0, retired: false, site: None, anvil: None });
        for n in ["Skip Me", "Other"] { s.fleet.stats.insert(n.into(), ([1, 1, 70, 1, 1, 1], [0; 6])); }
        let first = best_site(&s, "Skip Me").expect("a site").name;
        skip_site_for("Skip Me", &first);
        let next = best_site(&s, "Skip Me").expect("a site").name;
        assert_ne!(first, next);
        assert_eq!(best_site(&s, "Other").unwrap().name, first, "other bots are unaffected");
    }

    /// a bot across White Wolf Mountain from a site, with under 2 boat fares + 10, is not dealt it (either direction)
    #[test]
    fn no_deal_across_the_mountain_without_fares() {
        load();
        let mut s = Shared::default();
        s.roster.push(Member { name: "Wyn".into(), job: Job::Digger, stage: 0, retired: false, site: None, anvil: None });
        s.fleet.stats.insert("Wyn".into(), ([1, 1, 70, 1, 1, 1], [0; 6]));
        let (hub, east): (Vec<_>, Vec<_>) = sites().sites.iter().filter(|x| x.kind == "mine" || x.ore.is_some()).partition(|x| x.center[0] < WOLF_X);
        assert!(!hub.is_empty() && !east.is_empty());
        let at = |s: &mut Shared, x: i32, coins: u32| { let l = s.live.entry("Wyn".into()).or_default(); l.pos = Some((x, 3200, 0)); l.inv = vec![(COINS, coins)]; };
        at(&mut s, 3241, 5);
        assert!(hub.iter().all(|x| !can_cross_to(&s, "Wyn", x)) && east.iter().all(|x| can_cross_to(&s, "Wyn", x)));
        assert!(best_site(&s, "Wyn").is_some_and(|x| x.center[0] >= WOLF_X));
        at(&mut s, 3241, 70);
        assert!(hub.iter().all(|x| can_cross_to(&s, "Wyn", x)));
        at(&mut s, 2590, 5);
        assert!(east.iter().all(|x| !can_cross_to(&s, "Wyn", x)) && hub.iter().all(|x| can_cross_to(&s, "Wyn", x)));
    }

    /// the central gate: a west bot's east Travel becomes earn_fare/wait with under 70 coins, passes with 100; mainland Falador is not west
    #[test]
    fn gate_mountain_sends_broke_karamja_to_the_bananas() {
        load();
        let rt = Routes::default();
        let mut w = World::default();
        w.me.pos = Some((2773, 3228, 0)); w.inv.slots = vec![Some((COINS, 0))];
        let east = vec![Action::Travel(Goal::near(0, 3243, 3162, 3))];
        let g = gate_mountain(&w, &rt, east.clone());
        assert!(g.iter().all(|a| !matches!(a, Action::Travel(t) if t.center().1 > 3000)) && g.iter().any(|a| matches!(a, Action::OpLoc { .. })), "{g:?}");
        w.inv.slots = vec![Some((COINS, 30))];
        assert!(matches!(gate_mountain(&w, &rt, east)[0], Action::Travel(_)));
    }

    #[test]
    fn gate_mountain_blocks_cross_without_fares() {
        load();
        let rt = Routes::default();
        let mut w = World::default();
        let east = vec![Action::Travel(Goal::near(0, 3226, 3222, 3))];
        let rimm = vec![Action::Travel(Goal::near(0, 2969, 3218, 1))];
        w.me.pos = Some((2627, 3147, 0)); w.inv.slots = vec![Some((COINS, 0))];
        for t in [&east, &rimm] { let g = gate_mountain(&w, &rt, t.clone()); assert!(!g.iter().any(|a| matches!(a, Action::Travel(x) if mountain_blocked(&w, x)))); assert!(!g.is_empty()); }
        w.inv.slots = vec![Some((COINS, 100))];
        assert!(matches!(gate_mountain(&w, &rt, east.clone())[0], Action::Travel(_)));
        w.me.pos = Some((2945, 3370, 0)); w.inv.slots = vec![Some((COINS, 0))];
        assert!(matches!(gate_mountain(&w, &rt, east)[0], Action::Travel(_)));
    }

    /// a Thief west of the mountain with few coins earns the fare first; with the fares, or in the east, it doesn't
    #[test]
    fn west_thief_earns_fare() {
        let mut w = World::default();
        w.me.pos = Some((2613, 3094, 0)); w.inv.slots = vec![Some((COINS, 5))];
        assert!(west_without_fares(&w));
        w.inv.slots = vec![Some((COINS, 70))];
        assert!(!west_without_fares(&w));
        w.me.pos = Some((3226, 3222, 0)); w.inv.slots = vec![Some((COINS, 5))];
        assert!(!west_without_fares(&w));
    }

    /// 41 Diggers dealt one at a time: iron is stocked and coal and mithril are empty, so coal and mithril fill to their rocks
    /// (one Digger per rock) and the overflow goes to iron
    #[test]
    fn diggers_split_by_demand() {
        load();
        let mut s = Shared::default();
        s.fleet.stock.insert(CERT_IRON, 68_000);
        let names: Vec<String> = (0..41).map(|i| format!("Dig {i:02}")).collect();
        for n in &names {
            s.roster.push(Member { name: n.clone(), job: Job::Digger, stage: 0, retired: false, site: None, anvil: None });
            s.fleet.stats.insert(n.clone(), ([1, 1, 70, 1, 1, 1], [0; 6]));
        }
        for n in &names {
            let x = best_site(&s, n).expect("a site");
            s.roster.iter_mut().find(|m| &m.name == n).unwrap().site = Some(x.name);
        }
        let by_ore = |o: u16| s.roster.iter().filter(|m| m.site.as_deref().and_then(|n| sites().site(n)).and_then(|x| x.ore) == Some(o)).count();
        let cap = |o: u16| sites().sites.iter().filter(|x| x.ore == Some(o)).map(|x| x.cap).sum::<usize>();
        let (c, m, i, a) = (by_ore(COAL), by_ore(MITHRIL_ORE), by_ore(IRON), by_ore(ADAMANTITE_ORE));
        eprintln!("coal {c}/{} mithril {m}/{} iron {i}/{} adamantite {a}/{}", cap(COAL), cap(MITHRIL_ORE), cap(IRON), cap(ADAMANTITE_ORE));
        // (slice 2: the Mining Guild's 35 coal rocks make room for every Digger on the short ores; iron, at 17x its goal, gets none.
        // Slice 4: adamant's mix weight 1 of 6 bars deals adamantite a few, up to its rocks)
        assert_eq!(i, 0, "coal {c} mithril {m} iron {i}");
        assert!(c >= 35 && m >= 1 && a >= 1 && a <= cap(ADAMANTITE_ORE) && c + m + a == 41, "coal {c} mithril {m} adamantite {a}");
    }

    /// what a smelter makes: steel from 9 iron + 18 coal in reach, mithril when mithril and coal allow and steel is ahead
    /// of the mix, plain iron while coal is short
    #[test]
    fn recipes_pick() {
        let rs = recipes();
        let have = |iron: u32, coal: u32, mith: u32| move |o: u16| match o { IRON => iron, COAL => coal, MITHRIL_ORE => mith, _ => 0 };
        let none = |_: u16| 0;
        assert_eq!(pick_recipe(&rs, 52, &have(100, 5, 0), &none).map(|r| r.bar), Some(IRON_BAR), "coal short: iron carries on");
        assert_eq!(pick_recipe(&rs, 52, &have(100, 18, 0), &none).map(|r| r.bar), Some(STEEL_BAR));
        assert_eq!(pick_recipe(&rs, 29, &have(100, 99, 0), &none).map(|r| r.bar), Some(IRON_BAR), "steel needs Smithing 30");
        assert_eq!(pick_recipe(&rs, 52, &have(0, 99, 5), &none).map(|r| r.bar), Some(MITHRIL_BAR));
        assert_eq!(pick_recipe(&rs, 49, &have(0, 99, 5), &none).map(|r| r.bar), None, "no iron and no Smithing 50: nothing");
        // both feasible: the one whose bars made are fewer against the 4 : 1 mix
        let both = have(100, 99, 5);
        assert_eq!(pick_recipe(&rs, 52, &both, &|b| if b == STEEL_BAR { 40 } else { 11 }).map(|r| r.bar), Some(STEEL_BAR), "40:11 is under 4:1 mithril-heavy");
        assert_eq!(pick_recipe(&rs, 52, &both, &|b| if b == STEEL_BAR { 40 } else { 9 }).map(|r| r.bar), Some(MITHRIL_BAR));
        assert_eq!(pick_recipe(&rs, 52, &have(0, 0, 0), &none).map(|r| r.bar), None);
        // a pack: 9 steel bars (9 iron + 18 coal), 5 mithril bars (5 + 20)
        assert_eq!((rs[1].pack(), rs[1].loads()), (9, (9, 18)));
        assert_eq!((rs[2].pack(), rs[2].loads()), (5, (5, 20)));
    }
    /// BACKLOG 56: no new steel pack once the fleet's steel is STEEL_AHEAD over what the lead may smith: iron carries on, mithril still goes by the mix
    #[test]
    fn steel_stops_when_it_is_ahead_of_the_lead() {
        let rs = recipes();
        let have = |iron: u32, coal: u32, mith: u32| move |o: u16| match o { IRON => iron, COAL => coal, MITHRIL_ORE => mith, _ => 0 };
        let keep = crate::stock::xp_keep(STEEL_BAR, 0);
        let made = |steel: u32| move |b: u16| if b == STEEL_BAR { steel } else { 11 };
        assert_eq!(pick_recipe(&rs, 52, &have(100, 99, 0), &made(keep + STEEL_AHEAD)).map(|r| r.bar), Some(STEEL_BAR), "at the cap: still steel");
        assert_eq!(pick_recipe(&rs, 52, &have(100, 99, 0), &made(keep + STEEL_AHEAD + 1)).map(|r| r.bar), Some(IRON_BAR), "over it: iron with the coal unspent");
        assert_eq!(pick_recipe(&rs, 52, &have(100, 99, 5), &made(keep + STEEL_AHEAD + 1)).map(|r| r.bar), Some(MITHRIL_BAR), "mithril is not held back");
        assert!(!steel_capped(keep + STEEL_AHEAD) && steel_capped(keep + STEEL_AHEAD + 1));
    }

    /// the Quartermaster's desk hands a smelter notes for the recipe the stock allows: iron and coal for steel
    #[test]
    fn qm_gives_steel_notes() {
        load();
        let mut s = Shared::default();
        s.roster.push(Member { name: "Sam Smith".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: None });
        s.roster.push(Member { name: "Quincy".into(), job: Job::Quartermaster, stage: 0, retired: false, site: None, anvil: None });
        s.fleet.stats.insert("Sam Smith".into(), ([1, 1, 1, 1, 1, 52], [0; 6]));
        s.fleet.stock.insert(CERT_IRON, 500);
        let spec = qm_iron_desk();
        assert_eq!(qm_iron_load(&s, &spec, "Sam Smith"), Some(vec![(CERT_IRON, 300)]), "no coal yet: iron notes");
        s.fleet.stock.insert(CERT_COAL, 100);
        assert_eq!(qm_iron_load(&s, &spec, "Sam Smith"), Some(vec![(CERT_IRON, 45), (CERT_COAL, 90)]), "5 packs of 9 + 18");
        s.fleet.stock.insert(CERT_COAL, 5000);
        assert_eq!(qm_iron_load(&s, &spec, "Sam Smith"), Some(vec![(CERT_IRON, 90), (CERT_COAL, 180)]), "10 packs at most");
        s.fleet.stock.insert(CERT_MITHRIL, 20);
        s.fleet.bar_bank.insert("Sam Smith".into(), [(STEEL_BAR, 100), (MITHRIL_BAR, 0)].into_iter().collect());
        assert_eq!(qm_iron_load(&s, &spec, "Sam Smith"), Some(vec![(CERT_MITHRIL, 20), (CERT_COAL, 80)]), "mithril is behind the mix: 4 packs of 5 + 20");
    }
}

/// the open trade window is with the Steel this Carrier is delivering a book ware to
fn delivery_window_of(partner: Option<&str>, to: Option<&str>) -> bool { matches!((partner, to), (Some(p), Some(t)) if p.eq_ignore_ascii_case(t)) }
#[cfg(test)]
mod delivery_window_tests {
    use super::delivery_window_of;
    #[test]
    fn only_the_delivery_target() {
        assert!(delivery_window_of(Some("fen steel"), Some("Fen Steel")));
        assert!(!delivery_window_of(Some("Ada Steel"), Some("Fen Steel")));
        assert!(!delivery_window_of(None, Some("Fen Steel")));
        assert!(!delivery_window_of(Some("Fen Steel"), None));
    }
}

#[cfg(test)]
mod fish_tier_tests {
    use super::*;
    use crate::army::Live;
    fn load() { let _ = load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")); }
    fn mem(n: &str, job: Job, site: &str) -> Member { Member { name: n.into(), job, stage: 0, retired: false, site: Some(site.into()), anvil: None } }
    fn fisher(s: &mut Shared, n: &str, lvl: u8, inv: Vec<(u16, u32)>) {
        s.roster.push(mem(n, Job::Fisher, "fish_rimmington"));
        s.fleet.stats.insert(n.into(), ([1, lvl, 1, 90, 1, 1], [0; 6]));
        s.live.insert(n.into(), Live { online: true, inv, pos: Some((2990, 3170, 0)), ..Default::default() });
    }

    /// the guild's data: pot, harpoon, bank and range, the fish ids; Rimmington stays the default desk
    #[test]
    fn guild_sites_come_from_content() {
        load();
        let g = sites().site("fish_guild").expect("fish_guild");
        assert_eq!((g.op, g.tool, g.min, g.npc), (1, Some(LOBSTER_POT), 68, Some(312)));
        assert!(g.raw.contains(&377) && g.cooked.contains(&379) && g.banks_fish());
        assert_eq!(g.cook[0][1..], [2616, 3396]);
        let h = sites().site("fish_guild_harpoon").expect("harpoon site");
        assert_eq!((h.op, h.tool, h.desk.as_deref()), (3, Some(HARPOON), Some("fish_guild")));
        assert_eq!(cook_site().unwrap().name, "fish_rimmington", "the food desk stays at Rimmington");
        assert!(cook_site().unwrap().raw_ids() == RAW_FISH && !cook_site().unwrap().banks_fish());
    }

    /// each member trades at its own desk; the harpoon site shares the guild's
    #[test]
    fn desks_are_per_site() {
        load();
        let mut s = Shared::default();
        s.roster = vec![mem("A Cook", Job::Cook, "fish_guild"), mem("B Cook", Job::Cook, "fish_rimmington"), mem("C Fish", Job::Fisher, "fish_guild_harpoon"), mem("D Fish", Job::Fisher, "fish_rimmington")];
        assert_eq!(desk_site_of(&s, "A Cook").unwrap().name, "fish_guild");
        assert_eq!(desk_site_of(&s, "B Cook").unwrap().name, "fish_rimmington");
        assert_eq!(desk_site_of(&s, "C Fish").unwrap().name, "fish_guild");
        assert_eq!(desk_site_of(&s, "D Fish").unwrap().name, "fish_rimmington");
        assert_eq!(cooks_at(&s, "fish_guild"), 1);
        assert_eq!(cook_food_owner(&s).as_deref(), Some("B Cook"), "a guild cook never owns the shrimp food desk");
        // the line is Rimmington's (the guild trades at its pantry: pantry.rs)
        s.fleet.fish_line = ["D Fish"].iter().map(|n| n.to_string()).collect();
        assert_eq!(line_len(&s, cook_site().unwrap()), 1);
        assert!(crate::pantry::is_pantry(sites().site("fish_guild").unwrap()));
    }

    /// the tier is dealt only to a bot holding its tool, at its level, with the boat fares; the Rimmington crew stays
    #[test]
    fn dealer_gates_the_guild() {
        load();
        let mut s = Shared::default();
        let coins = vec![(COINS, 200)];
        fisher(&mut s, "No Pot", 77, coins.clone());
        fisher(&mut s, "Has Pot", 77, vec![(COINS, 200), (LOBSTER_POT, 1)]);
        fisher(&mut s, "Low Pot", 60, vec![(COINS, 200), (LOBSTER_POT, 1)]);
        fisher(&mut s, "Poor Pot", 77, vec![(COINS, 5), (LOBSTER_POT, 1)]);
        let (g, h) = (sites().site("fish_guild").unwrap(), sites().site("fish_guild_harpoon").unwrap());
        for n in ["No Pot", "Low Pot", "Poor Pot"] { assert!(!can_deal(&s, n, g, false), "{n}"); assert!(can_deal(&s, n, sites().site("fish_rimmington").unwrap(), false), "{n} keeps Rimmington"); }
        assert!(can_deal(&s, "Has Pot", g, false) && !can_deal(&s, "Has Pot", h, false), "the pot is not a harpoon");
        // the cap is the reserve: a full guild takes nobody more (best_site never picks a site at its cap while one has room)
        for i in 0..g.cap { let n = format!("G{i} Fish"); s.roster.push(mem(&n, Job::Fisher, "fish_guild")); }
        assert!(site_load(&s, "fish_guild", "Has Pot") >= g.cap);
        fisher(&mut s, "Has Spear", 77, vec![(COINS, 200), (HARPOON, 1)]);
        assert!(can_deal(&s, "Has Spear", h, false) && !can_deal(&s, "Has Spear", g, false));
    }

    /// upgrades go a few at a time, to the best tier with room
    #[test]
    fn upgraders_are_limited() {
        load();
        FISH_UP.lock().clear();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let mut w = World::default();
        w.stats.insert(STAT_FISHING, (13_034_431, 77));
        w.me.pos = Some((2990, 3170, 0));
        let mut got = 0;
        for i in 0..8 {
            let n = format!("U{i} Fish");
            { let mut s = sh.lock(); fisher(&mut s, &n, 77, vec![]); }
            let m = sh.lock().roster.last().cloned().unwrap();
            if let Some((t, slot, price)) = fish_upgrade(&m, &w, &sh) { got += 1; assert_eq!((t, slot), (LOBSTER_POT, 4)); assert!(price >= 60 + 2 * BOAT_FARE); }
        }
        assert_eq!(got, FISH_UPGRADERS);
        FISH_UP.lock().clear();
    }

    fn cook_world(x: i32, z: i32, inv: Vec<Option<(u16, u32)>>) -> World {
        let mut w = World::default();
        w.me.pos = Some((x, z, 0)); w.bank_seen = true;
        w.stats.insert(STAT_COOKING, (13_034_431, 90));
        w.inv.slots = inv;
        w
    }

    /// the guild's Cooks are the highest-cooking Cooks of Rimmington (Fishers have Cooking 1: lobster needs 40); a weak guild Cook is sent back
    #[test]
    fn guild_cooks_are_drafted_by_cooking_level() {
        load();
        let mut s = Shared::default();
        let cook = |s: &mut Shared, n: &str, site: &str, lvl: u8| { s.roster.push(mem(n, Job::Cook, site)); s.fleet.stats.insert(n.into(), ([1, 77, 1, lvl, 1, 1], [0; 6])); s.live.insert(n.into(), Live { online: true, ..Default::default() }); };
        cook(&mut s, "Aa Owner", "fish_guild", 90); // the pantry's owner (pinned: never moved)
        cook(&mut s, "Weak Cook", "fish_guild", 1);
        for i in 0..12 { cook(&mut s, &format!("R{i:02} Cook"), "fish_rimmington", 60 + i as u8); }
        cook(&mut s, "Low Cook", "fish_rimmington", 20);
        cook(&mut s, "Weak Fisher Cook", "fish_rimmington", 99); s.fleet.stats.get_mut("Weak Fisher Cook").unwrap().0[1] = 30; // can't enter the guild
        fisher(&mut s, "Raw Fisher", 77, vec![]); // Cooking 90 in the helper: a Fisher qualifies too, but a Cook with more wins
        s.fleet.stats.get_mut("Raw Fisher").unwrap().0[3] = 1;
        let mut moves = 0;
        tier_cooks(&mut s, &mut moves);
        assert!(moves <= 4);
        assert_ne!(s.roster.iter().find(|m| m.name == "Weak Cook").unwrap().site.as_deref(), Some("fish_guild"), "the Cooking-1 guild Cook went back to site work");
        let at: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Cook && m.site.as_deref() == Some("fish_guild")).map(|m| m.name.as_str()).collect();
        assert!(at.contains(&"R11 Cook") && at.contains(&"R10 Cook"), "highest cooking first: {at:?}");
        assert!(!at.contains(&"Low Cook") && !at.contains(&"Raw Fisher") && !at.contains(&"Weak Fisher Cook"), "{at:?}");
    }

    /// short of guild Cooks with nobody to draft: Rimmington Cooks (Cooking 45+, Fishing under 68) go fish, at most TRAINEES_MAX
    /// (here 1: one vacancy), and the Rimmington draft doesn't take them straight back
    #[test]
    fn short_guild_trains_rimmington_cooks() {
        load();
        let mut s = Shared::default();
        let cook = |s: &mut Shared, n: &str, site: &str, f: u8, c: u8| { s.roster.push(mem(n, Job::Cook, site)); s.fleet.stats.insert(n.into(), ([1, f, 1, c, 1, 1], [0; 6])); s.live.insert(n.into(), Live { online: true, ..Default::default() }); };
        let g = sites().sites.iter().find(|x| x.name == "fish_guild").unwrap().cooks;
        for i in 0..g - 1 { cook(&mut s, &format!("G{i:02} Cook"), "fish_guild", 75, 80); }
        cook(&mut s, "Fish49 Cook", "fish_rimmington", 49, 91);
        cook(&mut s, "Fish13 Cook", "fish_rimmington", 13, 91);
        cook(&mut s, "Raw Cook", "fish_rimmington", 70, 20);
        let mut moves = 0;
        tier_cooks(&mut s, &mut moves);
        let job = |s: &Shared, n: &str| s.roster.iter().find(|m| m.name == n).unwrap().job;
        assert_eq!(job(&s, "Fish49 Cook"), Job::Fisher, "the best-fishing trainee fishes");
        assert_eq!(job(&s, "Fish13 Cook"), Job::Cook, "one vacancy, one trainee");
        assert_eq!(job(&s, "Raw Cook"), Job::Cook, "Cooking under 45 stays");
        assert!(cook_trainee(&s, "Fish49 Cook") && !cook_trainee(&s, "Raw Cook"));
        // at the door's level it is a qualified Fisher: tier_cooks drafts it
        s.fleet.stats.get_mut("Fish49 Cook").unwrap().0[1] = 68;
        tier_cooks(&mut s, &mut moves);
        assert_eq!(s.roster.iter().find(|m| m.name == "Fish49 Cook").unwrap().site.as_deref(), Some("fish_guild"));
        assert_eq!(job(&s, "Fish49 Cook"), Job::Cook);
        // nobody short: nobody trains
        let mut m2 = 0; train_cooks(&mut s, &mut m2); assert_eq!(m2, 0);
    }

    /// a Thief sworn to the Unbanked's oath (oath.rs) drops what isn't coin instead of banking it, and keeps its coins;
    /// the same Thief unsworn goes to bank. The Unbanked don't load the fleet's site (they never push its thieves off).
    #[test]
    fn sworn_thief_drops_instead_of_banking() {
        load();
        let site = lumbridge_site().expect("the Lumbridge thieving site").clone();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let m = mem("Hob Cutpurse", Job::Thief, &site.name);
        let mut w = World::default();
        w.me.pos = Some((site.center[0], site.center[1], 0));
        w.inv.slots = vec![Some((COINS, 90)), Some((526, 1))]; // bones
        sh.lock().roster.push(m.clone());
        let plain = plan(&m, &w, &Routes::default(), &mut Rot::default(), &sh);
        assert!(!plain.iter().any(|a| matches!(a, Action::Drop { .. })), "unsworn: banks, {plain:?}");
        let before = site_load(&sh.lock(), &site.name, "");
        sh.lock().kube = Some(crate::kube_bots::KubeView {
            sworn: ["Hob Cutpurse".to_string()].into(), unbanked: ["Hob Cutpurse".to_string()].into(), ..Default::default() });
        let v = plan(&m, &w, &Routes::default(), &mut Rot::default(), &sh);
        assert!(!v.iter().any(|a| matches!(a, Action::BankOps { .. } | Action::Bank { .. })), "{v:?}");
        assert!(matches!(v.first(), Some(Action::Drop { keep }) if keep == &vec![COINS]), "{v:?}");
        assert_eq!(site_load(&sh.lock(), &site.name, ""), before - 1);
    }

    fn thieves(s: &mut Shared, n: usize, site: &str, lvl: impl Fn(usize) -> u8) {
        for i in 0..n {
            let name = format!("T{i:02}");
            s.roster.push(mem(&name, Job::Thief, site));
            s.fleet.stats.insert(name.clone(), ([1, 1, 1, 1, lvl(i), 1], [0; 6]));
            s.live.insert(name, Live { online: true, ..Default::default() });
        }
    }

    /// the farm site is a squad: the 10 highest Thieving (names break ties), never dealt, and Lumbridge keeps the treasury
    #[test]
    fn the_farm_squad_is_the_ten_best_thieves() {
        load();
        let farm = sites().site("thieve_farms").expect("farm site").clone();
        assert_eq!((farm.kind.as_str(), farm.cap, farm.min, farm.squad, farm.pickers, farm.npcs.clone()), ("thieve", 10, 10, Some(10), 8, vec![7]));
        assert_eq!(farm.marks(), 2);
        assert_eq!(sites().site(LUMBRIDGE_SITE).unwrap().marks(), 1, "Lumbridge: one mark for the crew");
        assert_eq!(treasury_spot(), Some((3226, 3222)));
        let mut s = Shared::default();
        // levels 1..=60 by index: the top ten are T50..T59; the other squads take the next 24, 26 stay
        thieves(&mut s, 60, LUMBRIDGE_SITE, |i| (i + 1) as u8);
        for _ in 0..9 { let mut moves = 0; thieve_squad(&mut s, &mut moves); }
        let mut on: Vec<String> = s.roster.iter().filter(|m| m.site.as_deref() == Some("thieve_farms")).map(|m| m.name.clone()).collect();
        on.sort();
        assert_eq!(on, (50..60).map(|i| format!("T{i:02}")).collect::<Vec<_>>());
        assert_eq!(s.roster.iter().filter(|m| m.site.as_deref() == Some(LUMBRIDGE_SITE)).count(), 26);
        for k in 2..=4 { assert_eq!(s.roster.iter().filter(|m| m.site.as_deref() == Some(format!("thieve_farms_{k}").as_str())).count(), 8, "farm squad {k}"); }
        // nobody is dealt the farm; a squad member is not rebalanced away
        assert_ne!(best_site(&s, "T00").map(|x| x.name), Some("thieve_farms".into()));
        // a full squad stays as it is when levels move; a vacancy goes to the best of the rest
        s.fleet.stats.insert("T00".into(), ([1, 1, 1, 1, 99, 1], [0; 6]));
        let mut moves = 0; thieve_squad(&mut s, &mut moves); assert_eq!(moves, 0);
        member_mut(&mut s, "T55").unwrap().site = None;
        thieve_squad(&mut s, &mut moves);
        assert_eq!(s.roster.iter().find(|m| m.name == "T00").unwrap().site.as_deref(), Some("thieve_farms"));
        // only 4 moves per pass; under level 10 never picked
        let mut s2 = Shared::default();
        thieves(&mut s2, 12, "elsewhere", |i| if i < 6 { 5 } else { 20 });
        for _ in 0..4 { let mut m = 0; thieve_squad(&mut s2, &mut m); }
        assert_eq!(s2.roster.iter().filter(|m| m.site.as_deref() == Some("thieve_farms")).count(), 6, "only the six at level 20");
        let mut s3 = Shared::default();
        thieves(&mut s3, 12, "elsewhere", |_| 20);
        let mut m = 0; thieve_squad(&mut s3, &mut m); assert_eq!(m, 4, "four moves a pass");
        // the Lumbridge floor: 24 Thieves there, the squads take four and stop
        let mut s4 = Shared::default();
        thieves(&mut s4, LUMBRIDGE_FLOOR + 4, LUMBRIDGE_SITE, |_| 20);
        for _ in 0..4 { let mut m = 0; thieve_squad(&mut s4, &mut m); }
        assert_eq!(s4.roster.iter().filter(|m| m.site.as_deref() == Some(LUMBRIDGE_SITE)).count(), LUMBRIDGE_FLOOR);
    }

    /// each site has its own marks: Lumbridge one for all; the farm shares two marks by crew slot, bars are per npc
    #[test]
    fn site_marks_are_per_site() {
        let now = Instant::now();
        let near = [(10u16, 5), (11, 9), (12, 20)];
        for slot in 0..16 { assert_eq!(site_mark(&near, &[], slot, 1), Some(10), "one mark for all"); }
        let got: Vec<Option<u16>> = (0..16).map(|i| site_mark(&near, &[], i, 2)).collect();
        assert_eq!(got.iter().filter(|g| **g == Some(10)).count(), 8);
        assert_eq!(got.iter().filter(|g| **g == Some(11)).count(), 8);
        assert!(!got.contains(&Some(12)), "two farmers, two marks");
        // 10 barred: the next two nearest take over; all barred: the oldest bar; one visible: everyone on it
        assert_eq!(site_mark(&near, &[(10, now)], 0, 2), Some(11));
        assert_eq!(site_mark(&near, &[(10, now)], 1, 2), Some(12));
        assert_eq!(site_mark(&[(10, 5)], &[], 1, 2), Some(10));
        assert_eq!(site_mark(&near, &[(10, now), (11, now), (12, now)], 1, 2), thief_mark(&near, &[(10, now), (11, now), (12, now)]));
        assert_eq!(site_mark(&[], &[], 0, 2), None);
    }

    /// a squad Thief picks only a mark it can walk to, within the leash; with none it goes back to the centre
    #[test]
    fn a_farm_thief_picks_only_walkable_marks_in_leash() {
        let now = Instant::now();
        // (nid, distance from the centre, walkable): 10 walkable, 11 penned in (nearer), 12 beyond the leash
        let c = [(10u16, 8, true), (11, 3, false), (12, FARM_LEASH + 14, true)];
        for slot in 0..10 { assert_eq!(farm_mark(&c, &[], slot, 2), Some(10), "the penned one and the far one never"); }
        assert_eq!(farm_mark(&c, &[(10, now)], 0, 2), Some(10), "all of the reachable barred: the oldest bar, not the penned mark");
        assert_eq!(farm_mark(&[(11, 3, false), (12, 40, true)], &[], 0, 2), None, "none to pick: back to the centre");
        assert_eq!(farm_follow(&[(11, 3, false), (12, 40, true)]), Some(11), "the shut-in mark in the leash: follow it through the door");
        assert_eq!(farm_follow(&[(10, 8, true), (12, 40, false)]), None, "none behind a door in the leash");
        // two reachable Farmers share the crew by slot, as site_mark does
        let two = [(10u16, 8, true), (11, 9, true)];
        let got: Vec<_> = (0..4).map(|i| farm_mark(&two, &[], i, 2)).collect();
        assert_eq!(got, vec![Some(10), Some(11), Some(10), Some(11)]);
        // a lost sight bar of the field's Farmer by one Thief does not matter to the one that can see it: unbarred wins
        assert_eq!(farm_mark(&[(10, 8, true), (13, 12, true)], &[(10, now)], 0, 1), Some(13));
    }

    /// on the real map: the farm's centre is in the field with its Farmer; the coop's Farmer is behind a shut door; the old yard centre
    /// was behind a gate from both
    #[test]
    fn the_farm_centre_walks_to_the_field_farmer_not_the_coop_one() {
        load();
        let Some(g) = crate::webwalk::graph() else { eprintln!("SKIPPED: no webwalk collision.bin"); return };
        use crate::webwalk::pathfinder::entity_reachable as reach;
        let farm = sites().site("thieve_farms").unwrap();
        let c = (farm.center[0], farm.center[1]);
        assert!(reach(&g.map, 0, c, (3233, 3308)), "the field's Farmer from the centre");
        assert!(!reach(&g.map, 0, c, (3227, 3290)), "the coop's Farmer, shut in");
        assert!(reach(&g.map, 0, (3239, 3300), (3233, 3308)), "from the lane east of the fence");
        assert!(!reach(&g.map, 0, (3230, 3299), (3233, 3308)), "from the old centre, a yard behind a gate");
        // each squad site's centre is a tile beside its Farmer's spawn that walks to it, and a Thief walks there from Lumbridge
        for (name, spawn) in [("thieve_farms", (3233, 3308)), ("thieve_farms_2", (3262, 3325)), ("thieve_farms_3", (3165, 3324)), ("thieve_farms_4", (3154, 3293))] {
            let site = sites().site(name).unwrap_or_else(|| panic!("{name}"));
            assert!(reach(&g.map, 0, (site.center[0], site.center[1]), spawn), "{name}: the centre walks to its Farmer");
            assert_eq!((site.cap, site.squad, site.pickers), if name == "thieve_farms" { (10, Some(10), 8) } else { (8, Some(8), 8) });
        }
    }

    /// the pile test on the real map: the farm's centre walks to a tile of its own field, not to a pile behind a wall
    #[test]
    fn a_pile_behind_a_wall_is_not_walkable() {
        load();
        let Some(g) = crate::webwalk::graph() else { eprintln!("SKIPPED: no webwalk collision.bin"); return };
        use crate::webwalk::pathfinder::tile_reachable as walk;
        let c = sites().site("thieve_farms").unwrap().center;
        assert!(walk(&g.map, 0, (c[0], c[1]), (c[0] + 2, c[1])), "own field");
        assert!(walk(&g.map, 0, (c[0], c[1]), (c[0], c[1])), "own tile");
        assert!(!walk(&g.map, 0, (c[0], c[1]), (3230, 3299)), "the yard behind the gate");
    }

    /// a farm Thief with a batch walks to the Treasurer; Lumbridge's Thieves are already there; after a death it walks to the farm
    #[test]
    fn a_farm_thief_hands_in_at_the_treasury_then_returns() {
        load();
        let (farm, lum) = (sites().site("thieve_farms").unwrap(), sites().site(LUMBRIDGE_SITE).unwrap());
        assert!(hand_in_trip(farm, THEFT_BATCH) && hand_in_trip(farm, 5000));
        assert!(!hand_in_trip(farm, THEFT_BATCH - 1));
        assert!(!hand_in_trip(lum, 5000), "Lumbridge Thieves never walk to the desk");
        let sh = Arc::new(Mutex::new(Shared::default()));
        let m = mem("Far Thief", Job::Thief, "thieve_farms");
        sh.lock().roster.push(m.clone());
        let mut w = World::default();
        w.me.pos = Some((farm.center[0], farm.center[1], 0));
        w.inv.slots = vec![Some((COINS, THEFT_BATCH))];
        let goal = |v: &[Action]| v.iter().find_map(|a| if let Action::Travel(g) = a { Some(g.center()) } else { None });
        let v = plan(&m, &w, &Routes::default(), &mut Rot::default(), &sh);
        if let Some(c) = goal(&v) { assert_eq!((c.1, c.2), (3226, 3222), "to the treasury: {v:?}"); }
        else { assert!(!v.iter().any(|a| matches!(a, Action::OpNpcId { .. })), "no pick with a batch: {v:?}"); }
        // handed in, respawned at Lumbridge: back to the farm
        w.inv.slots = vec![Some((COINS, 1))];
        w.me.pos = Some((3222, 3218, 0));
        let v = plan(&m, &w, &Routes::default(), &mut Rot::default(), &sh);
        if let Some(c) = goal(&v) { assert!((c.1 - farm.center[0]).abs() <= 3 && (c.2 - farm.center[1]).abs() <= 3, "to the farm: {v:?}"); }
    }

    /// a coinless guild Cook east of the mountain earns the boat fares instead of failing "no route toward the fish desk"
    #[test]
    fn coinless_guild_cook_earns_the_fare() {
        load();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let m = mem("Far Cook", Job::Cook, "fish_guild");
        sh.lock().roster.push(m.clone());
        let w = cook_world(3229, 3219, vec![]);
        let v = plan(&m, &w, &Routes::default(), &mut Rot::default(), &sh);
        assert!(!v.iter().any(|a| matches!(a, Action::Travel(_) | Action::WalkTo(..))), "{v:?}");
        assert_eq!(sh.lock().live.get("Far Cook").map(|l| l.state.as_str()), Some("earning the boat fare"));
    }

    /// a Cook holding the paid boat fares keeps them (they were dropped as junk)
    #[test]
    fn cook_keeps_its_fares() {
        load();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let m = mem("Rich Cook", Job::Cook, "fish_guild");
        sh.lock().roster.push(m.clone());
        let w = cook_world(3248, 3209, vec![Some((COINS, 70))]);
        let v = plan(&m, &w, &Routes::default(), &mut Rot::default(), &sh);
        assert!(!v.iter().any(|a| matches!(a, Action::Drop { .. })), "{v:?}");
    }

    /// a guild Cook cooks the raw fish at the range, drops the burnt, banks the cooked at the guild booth; it never drops cooked
    /// a guild Fisher banks its junk at the booth after a delivery and keeps its tools, coins, food and catch
    #[test]
    fn guild_fisher_banks_junk_for_full_loads() {
        load();
        let g = sites().site("fish_guild").unwrap();
        let mut w = World::default();
        w.inv.slots = [(KNIFE, 1), (KNIFE, 1), (317, 1), (321, 1), (AXE, 1), (560, 40), (LOBSTER_POT, 1), (HARPOON, 1), (NET, 1), (COINS, 9), (315, 1), (377, 1), (crate::events::OBJ_TRIFFID_FRUIT, 1)].into_iter().map(Some).collect();
        // only the spot's tool stays (the pot at fish_guild): coins, food, the other tools, the fruit and event junk go in
        let mut want = vec![317, 321, 560, KNIFE, AXE, HARPOON, NET, COINS, 315, crate::events::OBJ_TRIFFID_FRUIT]; want.sort(); want.dedup();
        assert_eq!(pantry_junk(&w, g, g.tool), want);
        assert!(pantry_junk(&w, g, Some(HARPOON)).contains(&LOBSTER_POT), "a harpoon Fisher banks the pot");
    }

    /// headless arrows (BACKLOG 12): feathers and shafts in the pack are used up together; feathers with no shafts and none
    /// banked, or nothing held, is no step (the woodcutter chops on); the feathers and arrows are never junk
    #[test]
    fn woodcutter_attaches_handed_over_feathers_to_shafts() {
        let w0 = || { let mut w = World::default(); w.inv.slots = vec![None; 28]; w.bank_seen = true; w };
        let rt = Routes::new();
        let mut w = w0();
        assert!(headless_step(&w, &rt).is_none(), "nothing held");
        w.inv.slots[0] = Some((crate::farm::FEATHER, 5000));
        assert!(headless_step(&w, &rt).is_none(), "feathers, no shafts held or banked");
        w.inv.slots[1] = Some((ARROW_SHAFT, 20000));
        match headless_step(&w, &rt).as_deref() {
            Some([Action::UseOnHeld { obj, onto, .. }]) => assert_eq!((*obj, *onto), (crate::farm::FEATHER, ARROW_SHAFT)),
            o => panic!("{o:?}"),
        }
        assert!(KEEP.contains(&crate::farm::FEATHER) && KEEP.contains(&HEADLESS_ARROW), "never dropped or banked as junk by the loads");
    }

    /// a full pack with no headless-arrow stack: drop the junk first, never a feather-on-shaft use the server refuses (no slot);
    /// all-KEEP full pack: no step
    #[test]
    fn headless_step_frees_a_slot_in_a_full_pack() {
        let rt = Routes::new();
        let mut w = World::default(); w.inv.slots = vec![Some((1511, 1)); 28]; w.bank_seen = true;
        w.inv.slots[0] = Some((crate::farm::FEATHER, 500)); w.inv.slots[1] = Some((ARROW_SHAFT, 1635));
        match headless_step(&w, &rt).as_deref() { Some([Action::Drop { .. }]) => {}, o => panic!("{o:?}") }
        w.inv.slots[2] = Some((HEADLESS_ARROW, 5)); // an output stack exists: attach
        assert!(matches!(headless_step(&w, &rt).as_deref(), Some([Action::UseOnHeld { .. }])));
        let mut k = World::default(); k.inv.slots = vec![Some((KNIFE, 1)); 28];
        k.inv.slots[0] = Some((crate::farm::FEATHER, 5)); k.inv.slots[1] = Some((ARROW_SHAFT, 5));
        assert!(headless_step(&k, &rt).is_none(), "nothing droppable");
    }

    /// a toolless guild Cook buys its pot with the price plus the two boat fares, from the treasury (never pickpocketed); a Fisher's price is unchanged
    #[test]
    fn cook_pot_price_carries_fares() {
        assert_eq!(cook_pot_price(20, false), 20);
        assert_eq!(cook_pot_price(20, true), 20 + 2 * BOAT_FARE + 10);
    }

    #[test]
    fn guild_cook_cooks_and_hands_in() {
        load();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let m = mem("Gil Cook", Job::Cook, "fish_guild");
        sh.lock().roster.push(m.clone());
        sh.lock().roster.push(mem("Aa Owner", Job::Cook, "fish_guild")); // the pantry's owner: Gil is a Cook
        let rt = Routes::default();
        let mut rot = Rot::default();
        // standing at the range with raw lobsters: use them on the range
        let w = cook_world(2615, 3396, vec![Some((377, 10)), Some((379, 4))]);
        let v = plan(&m, &w, &rt, &mut rot, &sh);
        assert!(matches!(v.first(), Some(Action::UseOnLoc { id: 2728, x: 2616, z: 3396, obj: 377, .. })), "{v:?}");
        // cooked in hand, no raw: into its own bank at the booth (a stack goes to the owner at COOK_HANDIN)
        let w = cook_world(2585, 3417, vec![Some((379, 12)), Some((361, 3))]);
        let v = plan(&m, &w, &rt, &mut rot, &sh);
        assert!(matches!(v.first(), Some(Action::BankOps { ops, .. }) if ops.iter().any(|o| matches!(o, BankOp::DepositAll(379)))), "{v:?}");
        // a cooked note stack: to the owner at the booth (think trades it), not into the bank
        let w = cook_world(2585, 3417, vec![Some((380, 200))]);
        let v = plan(&m, &w, &rt, &mut rot, &sh);
        assert!(v.is_empty(), "at the booth: think hands the stack in ({v:?})");
        // raw notes from the owner: deposited and a pack drawn, in one visit; never dropped as junk
        let w = cook_world(2585, 3417, vec![Some((378, 200))]);
        let v = plan(&m, &w, &rt, &mut rot, &sh);
        assert!(matches!(v.first(), Some(Action::BankOps { ops, .. }) if matches!(ops[0], BankOp::DepositAll(378))), "{v:?}");
        // burnt ones are dropped first
        let w = cook_world(2615, 3396, vec![Some((381, 2)), Some((379, 4))]);
        let v = plan(&m, &w, &rt, &mut rot, &sh);
        assert!(matches!(v.first(), Some(Action::Drop { keep }) if keep.contains(&379) && !keep.contains(&381)), "{v:?}");
    }
}

#[cfg(test)]
mod origin_tests {
    use super::*;
    fn mem(n: &str, j: Job) -> Member { Member { name: n.into(), job: j, stage: 0, retired: false, site: None, anvil: None } }

    /// the password follows the account's origin, not its job (12 fleet accounts relogged on "invalid username or password", 2026-11-28)
    #[test]
    fn fleet_account_by_origin() {
        let f: std::collections::HashSet<String> = names().into_iter().collect();
        assert!(crate::army::names().iter().all(|n| !f.contains(n)), "the two name families never overlap");
        assert!(fleet_account("Gwen Reeve", Job::Miner), "a guild Fisher re-jobbed Miner is still a fleet account");
        assert!(fleet_account("Bram Glazer", Job::HideRunner));
        assert!(!fleet_account("Coral", Job::Carrier), "an army Hide Runner drafted as a loot Carrier keeps the army's password");
        assert!(!fleet_account("Tuff", Job::HideRunner));
        assert!(fleet_account("Rue Turncoat", Job::Thief), "neither family (the Unbanked): by job");
        assert!(!fleet_account("Tam Steel", Job::Duelist), "neither family (the Steels): by job");
        assert!(!job_ok("Gwen Reeve", Job::Carrier, Job::HideRunner) && !job_ok("Gwen Reeve", Job::Fisher, Job::Miner));
        assert!(job_ok("Gwen Reeve", Job::Fisher, Job::Carrier));
        assert!(job_ok("Coral", Job::HideRunner, Job::Carrier) && job_ok("Coral", Job::Carrier, Job::HideRunner) && job_ok("Tuff", Job::Miner, Job::HideRunner));
    }

    /// set_job (the RC planner's balancers: HideRunner → Miner, Miner → BankFerry …) refuses an RC job for a fleet account
    #[test]
    fn set_job_refuses_rc_jobs_for_fleet_accounts() {
        let mut s = Shared::default();
        s.roster = vec![mem("Gwen Reeve", Job::Carrier), mem("Coral", Job::HideRunner)];
        s.set_job("Gwen Reeve", Job::Miner);
        s.set_job("Coral", Job::Miner);
        assert_eq!(s.roster[0].job, Job::Carrier);
        assert_eq!(s.roster[1].job, Job::Miner, "an army account still balances");
    }

    /// the fleet accounts in RC jobs go back to fleet jobs on the next control poll; army accounts and foreign ones stay
    #[test]
    fn repair_rc_jobs_restores_fleet_accounts() {
        let mut s = Shared::default();
        s.roster = vec![mem("Gwen Reeve", Job::Miner), mem("Bram Glazer", Job::HideRunner), mem("Coral", Job::Miner), mem("Tuff", Job::HideRunner),
            mem("Cy Wright", Job::Carrier), mem("Bo Mason", Job::Miner)];
        s.kube = Some(crate::kube_bots::KubeView { foreign: ["Bo Mason".to_string()].into_iter().collect(), ..Default::default() });
        assert_eq!(repair_rc_jobs(&mut s), 2);
        let job = |s: &Shared, n: &str| s.roster.iter().find(|m| m.name == n).unwrap().job;
        assert!(job(&s, "Gwen Reeve").is_fleet() && job(&s, "Bram Glazer").is_fleet(), "{:?} {:?}", job(&s, "Gwen Reeve"), job(&s, "Bram Glazer"));
        assert_eq!((job(&s, "Coral"), job(&s, "Tuff"), job(&s, "Cy Wright"), job(&s, "Bo Mason")), (Job::Miner, Job::HideRunner, Job::Carrier, Job::Miner));
        assert_eq!(repair_rc_jobs(&mut s), 0, "once");
    }
}

/// The stewards' open orders dealt by best_site / rebalance (docs/AUTONOMY.md iteration 1)
#[cfg(test)]
mod order_tests {
    use super::*;
    use crate::army::Live;
    const CH: &str = "falador-charter";
    const MITHRIL: &str = "mithril_lumbridge_swamp";
    fn load() { let _ = load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")); }
    /// a Digger of `house` at Mining `lvl` on `site`
    fn dig(s: &mut Shared, n: &str, house: &str, lvl: u8, site: &str) {
        s.roster.push(Member { name: n.into(), job: Job::Digger, stage: 0, retired: false, site: Some(site.into()), anvil: None });
        s.fleet.stats.insert(n.into(), ([1, 1, lvl, 1, 1, 1], [0; 6]));
        s.live.insert(n.into(), Live { online: true, ..Default::default() });
        s.kube.get_or_insert_with(Default::default).faction.insert(n.into(), house.into());
    }
    fn order(house: &str, bots: usize, level: u8, sites: &[&str]) -> Order { Order { house: house.into(), job: "Digger".into(), sites: sites.iter().map(|x| x.to_string()).collect(), bots, level, skill: "mine".into(), train: false, ready: true } }
    fn train(house: &str, skill: &str, level: u8) -> Order { Order { house: house.into(), job: String::new(), sites: vec![], bots: 1, level, skill: skill.into(), train: true, ready: true } }

    #[test]
    fn the_control_key_parses_and_a_list_replaces() {
        let v = serde_json::json!([{"house": CH, "job": "Digger", "skill": "mine", "site_key": [MITHRIL, "mithril_falador_underground"], "bots": 2, "level": 55},
                                    {"house": CH, "job": "Digger", "site_key": null, "bots": 3, "level": 55}, {"house": CH, "site_key": "x", "bots": 0}]);
        assert_eq!(parse_orders(&v), vec![order(CH, 2, 55, &[MITHRIL, "mithril_falador_underground"])], "no site or no bots: dropped");
        assert!(parse_orders(&serde_json::Value::Null).is_empty(), "an absent key is no orders");
    }

    /// per site: the ordered bots less the house's bots already there; only for qualified bots of that house
    #[test]
    fn order_gaps_count_the_house_less_those_there() {
        load();
        let mut s = Shared::default();
        dig(&mut s, "A", CH, 70, "iron_rimmington");
        dig(&mut s, "B", CH, 70, MITHRIL);
        dig(&mut s, "C", "iron-oath", 70, MITHRIL); // another house's bot there doesn't count
        dig(&mut s, "Low", CH, 40, "iron_rimmington");
        let o = [order(CH, 3, 55, &[MITHRIL])];
        assert_eq!(order_gaps_with(&s, "A", &o).get(MITHRIL), Some(&2), "3 ordered, B is there");
        assert_eq!(order_gaps_with(&s, "B", &o).get(MITHRIL), Some(&3), "the bot itself is not counted as there");
        assert!(order_gaps_with(&s, "Low", &o).is_empty(), "Mining 40 is under the order's 55");
        assert!(order_gaps_with(&s, "C", &o).is_empty(), "the order is the Charter's");
        assert_eq!(order_gaps_with(&s, "A", &[order(CH, 1, 55, &[MITHRIL])]).get(MITHRIL), Some(&0), "filled");
        assert!(order_gaps_with(&s, "A", &[order(CH, 3, 55, &["trees_maple"])]).is_empty(), "a crewed site is wood.rs's");
    }

    /// an open gap beats the level band; a filled order or a full site doesn't
    #[test]
    fn best_site_puts_the_open_order_first() {
        load();
        let mut s = Shared::default();
        dig(&mut s, "A", CH, 70, "iron_rimmington");
        let plain = best_site_with(&s, "A", &[]).unwrap().name;
        assert_ne!(plain, MITHRIL, "without an order the band decides");
        assert_eq!(best_site_with(&s, "A", &[order(CH, 2, 55, &[MITHRIL])]).unwrap().name, MITHRIL);
        dig(&mut s, "B", CH, 70, MITHRIL);
        assert_eq!(best_site_with(&s, "A", &[order(CH, 1, 55, &[MITHRIL])]).unwrap().name, plain, "the order is filled by B");
        let cap = sites().site(MITHRIL).unwrap().cap;
        for i in 0..cap { dig(&mut s, &format!("F{i}"), "iron-oath", 70, MITHRIL); }
        assert_eq!(best_site_with(&s, "A", &[order(CH, 9, 55, &[MITHRIL])]).unwrap().name, plain, "a full site is not dealt for an order");
    }

    /// clay (iteration 12): the potter's clay site is dealt only on the Charter's order (clay is no smelter ore: ore_gaps never picks it)
    #[test]
    fn clay_is_dealt_only_on_the_charters_order() {
        load();
        const CLAY_SITE: &str = "clay_rimmington";
        let x = sites().site(CLAY_SITE).expect("clay site in fleet-sites.json (gen-fleet-sites.py ore_sites('clay'))");
        assert_eq!((x.ore, x.cert, x.min, x.cap, x.order_only), (Some(434), Some(435), 1, 2, true));
        assert!(x.haul_bank.is_some() && sites().trades.iter().any(|t| t.cert == 435), "banked and traded to the Quartermaster");
        let mut s = Shared::default();
        dig(&mut s, "A", CH, 70, "iron_rimmington");
        assert_ne!(best_site_with(&s, "A", &[]).unwrap().name, CLAY_SITE, "without an order the band decides");
        assert_eq!(best_site_with(&s, "A", &[order(CH, 2, 1, &[CLAY_SITE])]).unwrap().name, CLAY_SITE);
        assert_ne!(best_site_with(&s, "A", &[order("iron-oath", 2, 1, &[CLAY_SITE])]).unwrap().name, CLAY_SITE, "another house's order is not ours");
    }

    /// order_move: only off a site with no gap of its own, and not within the dwell of the last order move
    #[test]
    fn a_furnace_order_picks_a_qualified_smith_for_the_furnace() {
        let o = parse_orders(&serde_json::json!([{"house": "falador-charter", "job": "Smith", "site_key": ["furnace"], "bots": 1, "level": 85}]));
        assert!(furnace_order_ok(&o, "falador-charter", 85));
        assert!(!furnace_order_ok(&o, "falador-charter", 76), "below the order's level");
        assert!(!furnace_order_ok(&o, "iron-oath", 90), "another house's order");
        assert!(!furnace_order_ok(&[], "falador-charter", 99));
    }
    #[test]
    fn order_move_leaves_unordered_sites_and_dwells() {
        load();
        let mut s = Shared::default();
        dig(&mut s, "Dwell A", CH, 70, "iron_rimmington");
        let (c, b) = (sites().site("iron_rimmington").unwrap(), sites().site(MITHRIL).unwrap());
        let o = [order(CH, 1, 55, &[MITHRIL])];
        assert_eq!(order_move_with(&s, "Dwell A", &c, &b, &o), Some(" (order)"));
        assert_eq!(order_move_with(&s, "Dwell A", &c, &b, &[]), None, "no order, no move");
        // its own site has an open order of 2 with it excluded: it stays
        assert_eq!(order_move_with(&s, "Dwell A", &c, &b, &[order(CH, 2, 55, &["iron_rimmington"]), order(CH, 1, 55, &[MITHRIL])]), None);
        order_moved("Dwell A");
        assert_eq!(order_move_with(&s, "Dwell A", &c, &b, &o), None, "dwell: not moved again within 30 min");
        assert_eq!(order_move_with(&s, "Dwell A", &c, &sites().site("trees_maple").unwrap(), &o), None, "a crewed site is not a move target");
    }

    /// a Mining training order pins the house's best Digger below the target to the highest ore band its level allows
    #[test]
    fn a_mining_training_order_pins_the_best_bot_below_the_target() {
        load();
        let mut s = Shared::default();
        dig(&mut s, "Top", CH, 77, "iron_rimmington");
        dig(&mut s, "Mid", CH, 70, "iron_rimmington");
        dig(&mut s, "Done", CH, 85, "iron_rimmington");   // at the target already: never pinned
        dig(&mut s, "Other", "iron-oath", 80, "iron_rimmington");
        let o = [train(CH, "mine", 85)];
        assert_eq!(pin_bot_with(&s, CH, &o[0]).as_deref(), Some("Top"));
        let g = order_gaps_with(&s, "Top", &o);
        let top = sites().sites.iter().filter(|x| x.kind == "mine" && x.min <= 77).map(|x| x.min).max().unwrap();
        assert!(g.iter().any(|(n, v)| *v > 0 && sites().site(n).unwrap().min == top), "the pin's site is the highest band: {g:?}");
        assert!(order_gaps_with(&s, "Mid", &o).is_empty() && order_gaps_with(&s, "Other", &o).is_empty(), "one pin, the best bot");
        let pinned = best_site_with(&s, "Top", &o).unwrap();
        assert_eq!(pinned.min, top);
        let r = sites().site("iron_rimmington").unwrap();
        assert_eq!(order_move_with(&s, "Top", &r, &pinned, &o), Some(" (order)"), "Top moves up to the pin's site");
        assert_eq!(order_move_with(&s, "Mid", &r, &pinned, &o), None, "only the pinned bot");
        // a bot on a crew is never pinned; a fletch/craft order is the yew crew's
        s.roster.iter_mut().find(|m| m.name == "Top").unwrap().site = Some("trees_maple".into());
        assert_eq!(pin_bot_with(&s, CH, &o[0]).as_deref(), Some("Mid"));
        assert_eq!(pin_bot_with(&s, CH, &train(CH, "fletch", 85)), None);
        assert!(bowyer_trains_with(CH, &[train(CH, "craft", 10)]) && !bowyer_trains_with(CH, &[train(CH, "mine", 85)]) && !bowyer_trains_with("x", &[train(CH, "fletch", 85)]));
    }

    /// the pin's band is full (live 2026-12-01): the pin still gets the highest band, over its cap
    #[test]
    fn the_pin_takes_a_full_top_band() {
        load();
        let mut s = Shared::default();
        dig(&mut s, "Top", CH, 77, "iron_rimmington");
        let top = sites().sites.iter().filter(|x| x.kind == "mine" && x.min <= 77).map(|x| x.min).max().unwrap();
        let full: Vec<_> = sites().sites.iter().filter(|x| x.kind == "mine" && x.min == top).cloned().collect();
        for x in &full { for i in 0..x.cap { dig(&mut s, &format!("F {} {i}", x.name), "iron-oath", 77, &x.name); } }
        let o = [train(CH, "mine", 85)];
        let pinned = best_site_with(&s, "Top", &o).unwrap();
        assert_eq!(pinned.min, top, "full band still pinned");
        let r = sites().site("iron_rimmington").unwrap();
        assert_eq!(order_move_with(&s, "Top", &r, &pinned, &o), Some(" (order)"));
    }

    /// rebalance spends the 4-move budget on orders (the only test that calls it: it is rate-limited per process)
    #[test]
    fn rebalance_moves_at_most_four_for_an_order() {
        load();
        let mut s = Shared::default();
        for i in 0..6 { dig(&mut s, &format!("Bud {i}"), CH, 70, "iron_rimmington"); }
        set_orders(&serde_json::json!([{"house": CH, "job": "Digger", "site_key": [MITHRIL], "bots": 6, "level": 55}]));
        rebalance(&mut s);
        set_orders(&serde_json::json!([]));
        let moved: Vec<&str> = s.roster.iter().filter(|m| m.site.as_deref() == Some(MITHRIL)).map(|m| m.name.as_str()).collect();
        assert_eq!(moved.len(), 4, "the move budget: {moved:?}");
        assert!(moved.iter().all(|n| order_dwelling(n)), "each moved bot dwells");
    }
}

#[cfg(test)]
mod live_state_tests {
    use super::live_state;
    #[test]
    fn shift_fight_is_not_thinking() {
        assert_eq!(live_state(None, None, "thinking", true), "combat shift");
        assert_eq!(live_state(None, None, "thinking", false), "thinking");
        assert_eq!(live_state(Some("op3 npc 312".into()), None, "x", true), "op3 npc 312");
        assert_eq!(live_state(None, Some("at the desk"), "x", true), "at the desk");
        assert_eq!(live_state(None, None, "lost: no path", true), "lost: no path");
    }
}

#[cfg(test)]
mod fare_way_tests {
    use super::*;
    #[test]
    fn a_short_fisher_asks_the_treasury_before_it_pickpockets() {
        assert_eq!(fare_way(false, true), FareWay::Treasury);
        assert_eq!(fare_way(false, false), FareWay::Earn, "a treasury that can't pay (empty, offline, gave up): earn_fare");
        assert_eq!(fare_way(true, true), FareWay::Treasury);
        assert_eq!(fare_way(true, false), FareWay::Hold, "a Cook still waits");
    }
    #[test]
    fn a_fisher_is_topped_up_for_a_whole_round_trip() {
        assert_eq!(fare_ask(false), 130);
        assert!(fare_ask(false) >= 2 * BOAT_FARE + (2 * BOAT_FARE + 10), "this shift's two fares, then the two back");
        assert_eq!(fare_ask(true), 2 * BOAT_FARE + 10);
    }
}
