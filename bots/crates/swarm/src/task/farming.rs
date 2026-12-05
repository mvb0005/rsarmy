//! `Farming`: the farm run (docs/factions/features/farming.md, "Bots: the farm run"). A cycle inside the Greenwardens'
//! Woodcutter job: when its crops are due, the bot leaves the trees, works every patch at its site, notes the produce
//! at the tool leprechaun, puts its tools back in his store and goes back to chopping.
//!
//! What the bot knows is what a client knows (memory: no-bot-convenience-server-changes):
//! - **The patch state is the loc it is sent** for the patch tile (the per-player loc view, `World::loc_changed`),
//!   decoded with `bots/data/farming.json` (gen-farming.py evaluates the content's own encoding). The loc doesn't
//!   tell herbs apart or show compost, so the bot remembers what it planted and composted; the messages confirm it.
//! - **Due time from its own actions and the clock:** a crop planted at minute t is grown by t + ticks × cycle at the
//!   latest (the first stage ends at the next growth tick, every later stage takes one cycle: Farming_tick), whatever
//!   the account's unseen tick offset. Seeing a stage on a later visit tightens it. A run starts when every planted
//!   patch is due (one trip per herb cycle, ~80 min, harvesting everything at once; grown crops never sicken), or when
//!   an empty patch can be planted.
//! - **The clock** is the caller's: wall minutes plus `State::skew` (only the test world's harness moves it, after it
//!   aged the bot's patches with `~farmadvance`: farmingrun).
//!
//! The run, one action per step, re-planned from what the bot sees (tick-exact: every action ends on its effect, the
//! inventory change or the message, and the next op goes out on that frame; the server drops ops sent while the
//! previous script's p_delay runs, and a 2-tick delay's effect lands on the first frame an op counts again):
//!  1. room in the pack (the caller's `keep` stays; logs are dropped like a full load), then travel to the leprechaun;
//!  2. tools: rake, seed dibber, spade and a watering can out of the leprechaun's store (Exchange: farming_tools.if),
//!     else bought once from Sarah's Farming Shop (Falador); an empty can is filled at the site's sink;
//!  3. each patch, nearest first: rake weeds, compost, plant (the best seed held), water; cure or wait out disease;
//!     dig up the dead; harvest the grown (a full pack: note the produce at the leprechaun, then on);
//!  4. produce used on the leprechaun (notes), tools stored, back to the trees.
//!
//! Seeds come only from Master Farmers (Thieving 38), monster drops and trades (user, 2026-11-27: no seed shop). A bot
//! with Thieving 38 and too few seeds pickpockets the site's nearest Master Farmer first.
use crate::exec::{Action, Cond};
use crate::webwalk::render::Goal;
use crate::world::World;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const STAT_FARMING: u8 = 19;
pub const STAT_THIEVING: u8 = 17;
/// Master Farmers want Thieving 38 (Master_Farmer)
pub const MF_THIEVING: u8 = 38;
/// free slots a run needs: four tools, two seed kinds, produce (a full pack notes at the leprechaun mid-harvest)
pub const ROOM: usize = 10;
/// Sarah's Farming Shop slots (content farming.inv farming_sarah_shop) and the price of a full kit with margin
const SARAH_SLOT: [(&str, usize); 5] = [("rake", 0), ("dibber", 1), ("spade", 3), ("can", 5), ("cure", 7)];
pub const KIT_COINS: u32 = 6 + 6 + 3 + 8 + 10;
/// pickpocket until this many seeds of the crop a patch would take are held (two plantings)
const SEED_TARGET: u32 = 2;
/// While its crops grow, a Woodcutter chops within this many tiles of the site's leprechaun: the patches stay in its
/// view (the build area's active zones reach at least 24 tiles; the patches lie within 8 of the leprechaun), so a
/// disease is seen at the growth tick that brings it and cured before the next one kills the crop (Disease_(Farming)).
/// Design call (third shift): watch the crops rather than schedule check visits.
pub const WATCH_RADIUS: i32 = 16;
/// coins for one plant cure at Sarah's (its value is 40)
pub const CURE_COINS: u32 = 50;
/// minutes before a skipped run is tried again
const SKIP_MIN: i64 = 30;

#[derive(Deserialize, Debug, Clone)]
pub struct Shows { #[serde(rename = "type")] pub ptype: String, pub kind: String, pub stage: Option<u8>, pub crops: Vec<String> }
#[derive(Deserialize, Debug, Clone)]
pub struct Patch { pub patch: u16, #[serde(rename = "type")] pub ptype: String, pub label: String, pub base: u16, pub tiles: Vec<[i32; 2]> }
#[derive(Deserialize, Debug, Clone)]
pub struct Gardener { pub npc: u16, pub at: [i32; 2] }
#[derive(Deserialize, Debug, Clone)]
pub struct Site { pub patches: Vec<Patch>, pub leprechaun: [i32; 2], pub gardener: Gardener, pub water: Vec<[i32; 3]> }
#[derive(Deserialize, Debug, Clone)]
pub struct Crop { pub name: String, #[serde(rename = "type")] pub ptype: String, pub seed: u16, pub product: u16, pub note: Option<u16>, pub level: u8, pub ticks: u8, pub cycle: u32, pub seeds: u32 }
#[derive(Deserialize, Debug, Clone)]
pub struct Objs { pub rake: u16, pub dibber: u16, pub spade: u16, pub cans: Vec<u16>, pub compost: u16, pub supercompost: u16, pub cure: u16, pub bucket: u16, pub weeds: u16, pub vial: u16,
    #[serde(default)] pub secateurs: u16, #[serde(default)] pub trowel: u16 }
#[derive(Deserialize, Debug, Clone)]
pub struct Npcs { pub leprechaun: u16, pub master_farmer: u16, pub sarah: u16 }
#[derive(Deserialize, Debug, Clone)]
pub struct Coms { pub store: u16, pub store_grid: u16, pub store_side: u16 }
/// F2: a tree patch (one 3x3 base loc; the view is keyed by its south-west tile)
#[derive(Deserialize, Debug, Clone)]
pub struct TreeSite { pub patch: u16, pub base: u16, pub tile: [i32; 2], pub gardener: Gardener }
/// F2: a fruit tree, bush or hops patch (kind "fruit" / "bush" / "hops"); its view is keyed by each base tile
#[derive(Deserialize, Debug, Clone)]
pub struct F2Site { pub patch: u16, pub kind: String, pub base: u16, pub tiles: Vec<[i32; 2]>, pub gardener: Gardener }
#[derive(Deserialize, Debug, Clone)]
pub struct Tree { pub name: String, pub level: u8, pub ticks: u8, pub cycle: u32, pub seed: u16, pub seedling: u16, pub watered: u16, pub sapling: u16, pub roots: u16, pub payment: (u16, u32) }
#[derive(Deserialize, Debug, Clone)]
pub struct Data {
    #[serde(default)] pub tree_sites: HashMap<String, TreeSite>,
    #[serde(default)] pub trees: Vec<Tree>,
    #[serde(default)] pub f2_sites: HashMap<String, F2Site>,
    #[serde(default)] pub fruit_trees: Vec<Tree>,
    #[serde(default)] pub nests: Vec<u16>,
    #[serde(default)] pub empty_nest: u16,
    #[serde(default)] pub pot: u16,
    #[serde(default)] pub pot_filled: u16,
    pub children: HashMap<String, Shows>, pub sites: HashMap<String, Site>, pub crops: Vec<Crop>, pub master_farmers: Vec<[i32; 2]>,
    pub npcs: Npcs, pub sarah_at: [i32; 2], pub objs: Objs, pub coms: Coms, pub store_grid: Vec<String>,
}

impl Data {
    pub fn shows(&self, loc: u16) -> Option<&Shows> { self.children.get(&loc.to_string()) }
    pub fn crop(&self, name: &str) -> Option<&Crop> { self.crops.iter().find(|c| c.name == name) }
    /// a held watering can and its doses (0 = empty)
    pub fn can(&self, w: &World) -> Option<(u16, usize)> { self.objs.cans.iter().enumerate().rev().find(|(_, o)| w.has(**o)).map(|(d, o)| (*o, d)) }
    /// every farming item a run carries (kept by the caller's drops)
    pub fn kit(&self) -> Vec<u16> {
        let o = &self.objs;
        let mut v = vec![o.rake, o.dibber, o.spade, o.compost, o.supercompost, o.cure, o.bucket];
        v.extend(&o.cans);
        v.extend(self.crops.iter().map(|c| c.seed));
        v.extend(self.crops.iter().filter_map(|c| c.note));
        v.extend(self.crops.iter().map(|c| c.product));
        // F2: saplings and the tree tools (the logs a chop gives are the Woodcutter's own load)
        v.extend(self.trees.iter().chain(&self.fruit_trees).flat_map(|t| [t.sapling, t.seed, t.seedling, t.watered]));
        v.extend(self.trees.iter().map(|t| t.roots));
        v.extend(self.nests.iter().copied());
        if self.pot != 0 { v.extend([self.pot, self.pot_filled]); }
        if o.secateurs != 0 { v.push(o.secateurs); }
        if o.trowel != 0 { v.push(o.trowel); }
        v
    }
    fn grid_slot(&self, tool: &str) -> Option<usize> { self.store_grid.iter().position(|t| t == tool) }
}

static DATA: OnceLock<Option<Data>> = OnceLock::new();
/// bots/data/farming.json (gen-farming.py), built in; None if it doesn't parse
pub fn data() -> Option<&'static Data> {
    DATA.get_or_init(|| serde_json::from_str(include_str!("../../../../data/farming.json")).map_err(|e| eprintln!("[farming] farming.json: {e}")).ok()).as_ref()
}

/// What the bot remembers of one patch (by its index in the site's list).
#[derive(Default, Debug, Clone)]
pub struct Mem {
    /// the crop it planted (the loc shows every herb alike)
    pub crop: Option<String>,
    /// the minute by which it is grown, at the latest
    pub due: Option<i64>,
    /// compost (or supercompost) went on since the last harvest or clearing
    pub composted: bool,
}

/// Per-bot state (the session's planner state, beside the gather loop's).
#[derive(Default, Debug, Clone)]
pub struct State {
    pub site: Option<String>,
    pub mem: Vec<Mem>,
    /// on a run: from leaving the trees until the tools are back in the store
    pub on_run: bool,
    pub runs: u32,
    /// the frame we reached the leprechaun on this run, and what the run did (the RATE line)
    pub arrived: Option<u64>,
    pub did: Vec<String>,
    /// the leprechaun's store grid as the Exchange interface showed it on this run (None: not looked yet, so it may
    /// hold anything; a hot reload forgets nothing that matters: the bot looks before it buys)
    pub store: Option<Vec<Option<(u16, u32)>>>,
    /// minutes the caller's clock is ahead of the wall (test world only)
    pub skew: i64,
    /// the last finished run's report, taken by the caller
    pub report: Option<String>,
    /// the action last planned and its patch (for on_done)
    last: Option<(usize, &'static str)>,
    picks: u32,
    /// the frame of the last pickpocket sent (a stun is waited out before the next)
    pick_frame: u64,
    /// the patches are done: noting and storing (no more withdrawals this run)
    stowing: bool,
    /// a patch to Inspect next: the guarded fallback for a view the bot holds that the server's answer contradicts
    /// (op2 makes the server re-send it). Content re-sends every changed view (farming_update), so it should never
    /// fire; each time it does it logs a `FARM STALEVIEW` event (third shift: the cause of the one stale view in 75
    /// runs was a refusal after a growth-tick catch-up that didn't re-send the view; fixed in farming_patch.rs2)
    pub inspect: Option<usize>,
    /// the patch op in flight: (patch, the loc it was planned on, msg_seq when planned) for the stale-view check
    pending: Option<(usize, u16, u64)>,
    /// the frame a refusal arrived with the view unchanged (it gets 3 frames to land: same server tick, maybe a
    /// later TCP read)
    refused_at: Option<u64>,
    /// counts: views contradicted by the server's answer (STALEVIEW), refusals that came with a new view (a growth
    /// tick between the plan and the op: harmless, the next step plans on the new view), ops with no answer at all
    pub stale: u32,
    /// patches that drew a STALEVIEW this run: a second one skips the patch for the rest of the run (the Inspect
    /// didn't change what the bot is shown, so the next op would be refused again)
    stale_patches: Vec<usize>,
    pub races: u32,
    pub unanswered: u32,
    /// a refusal after the op's own success (a resend of the same op landing second)
    pub dups: u32,
    /// event lines for the caller's log (drained by the caller)
    pub events: Vec<String>,
    /// F2: the tree at the site's tree patch (Falador Park for Falador): what it is and the minute it is grown by
    pub tree: Option<String>,
    pub tree_due: Option<i64>,
    /// the tree patch was worked this run (one visit per run), and the bot is on its way there or at it
    tree_done: bool,
    tree_trip: bool,
    /// it has looked at its patches once (a fresh bot goes once to see them)
    pub looked: bool,
    /// a skipped run (no tools, no coins) is not tried again before this minute
    pub skip_until: Option<i64>,
}

impl State {
    /// the minute every planted patch is due by, if any patch is planted
    pub fn next_due(&self) -> Option<i64> { self.mem.iter().filter_map(|m| m.due).max() }
}

/// what the caller supplies each step
pub struct Spec<'a> {
    pub site: &'a str,
    /// the minute now (wall + State::skew)
    pub now: i64,
    /// what a run must not drop (the job's tools, coins)
    pub keep: &'a [u16],
}

/// The server's patch answers that contradict the view an op was planned on: each op is planned from the view, so any
/// of these means the server's state differs from what the bot was shown. (Compost's "already been treated" is the
/// bot's memory, not the view: compost doesn't show.)
const REFUSALS: [&str; 10] = ["needs weeding first", "nothing growing in this patch", "doesn't need watering", "doesn't need curing",
    "already been watered", "already been weeded", "You can only plant", "nothing to dig up", "something growing in this patch", "can't plant that"];

/// The answers that mean the op did what it was planned for: a refusal after one of these is a second send of the same
/// op landing after the first one worked (not a view problem)
const SUCCESSES: [&str; 9] = ["successfully clear", "You plant", "You treat the", "You water the", "restored to health",
    "You harvest the", "is now empty", "successfully cleared", "You begin to harvest"];

/// Check the last patch op's answer against the view it was planned on (see State::inspect). Some(wait) while a
/// refusal's view may still be on its way.
fn check_answer(site: &Site, w: &World, st: &mut State) -> Option<Vec<Action>> {
    let (i, id, seq) = st.pending?;
    let p = site.patches.get(i)?;
    let Some(m) = w.recent.iter().find(|(q, m)| *q > seq && REFUSALS.iter().any(|r| m.contains(r))).map(|(_, m)| m.clone()) else {
        st.pending = None; st.refused_at = None;
        return None;
    };
    if w.recent.iter().any(|(q, m)| *q > seq && SUCCESSES.iter().any(|r| m.contains(r))) {
        st.dups += 1;
        st.pending = None; st.refused_at = None;
        return None;
    }
    let now = shown(w, p);
    if now == Some(id) {
        let f = *st.refused_at.get_or_insert(w.frames);
        if w.frames < f + 3 {
            let t = nearest_tile(w, p);
            return Some(vec![Action::Wait { until: Cond::LocNot(t[0], t[1], id), timeout: 2 }]);
        }
        st.stale += 1;
        if st.stale_patches.contains(&i) {
            st.events.push(format!("FARM STALEVIEW {} again after an Inspect: patch skipped this run", p.label));
            st.stale_patches.push(i);
            st.pending = None; st.refused_at = None;
            return None;
        }
        st.stale_patches.push(i);
        st.inspect = Some(i);
        st.events.push(format!("FARM STALEVIEW {}: shown {id}, the server said \"{m}\" (fallback: Inspect)", p.label));
    } else {
        st.races += 1;
        st.events.push(format!("FARM race {}: the refusal came with a new view ({id} -> {now:?}): \"{m}\"", p.label));
    }
    st.pending = None; st.refused_at = None;
    None
}

/// every patch base is a centrepiece (shape 10); its tiles also hold the farmland's ground decor (shape 22)
const PATCH_SHAPE: u8 = 10;
fn shown(w: &World, p: &Patch) -> Option<u16> { p.tiles.iter().find_map(|t| w.loc_changed_shape(t[0], t[1], PATCH_SHAPE).filter(|id| *id != u16::MAX)) }
fn nearest_tile(w: &World, p: &Patch) -> [i32; 2] { *p.tiles.iter().min_by_key(|t| w.dist(t[0], t[1])).unwrap() }

/// the best crop of this patch type the bot can plant now: its level allows it and it holds the seeds
fn best_seed<'a>(d: &'a Data, w: &World, ptype: &str) -> Option<&'a Crop> {
    let lvl = w.level(STAT_FARMING);
    d.crops.iter().filter(|c| c.ptype == ptype && c.level <= lvl && w.inv.count(c.seed) >= c.seeds).max_by_key(|c| c.level)
}

/// the first patch at the site the bot is shown diseased
fn diseased_in_view(d: &Data, site: &Site, w: &World) -> Option<usize> {
    site.patches.iter().position(|p| shown(w, p).and_then(|id| d.shows(id)).is_some_and(|s| s.kind == "diseased"))
}

fn site_of<'a>(d: &'a Data, name: &str) -> Option<&'a Site> { d.sites.get(name) }

fn tool_held(d: &Data, w: &World, tool: &str) -> bool {
    let o = &d.objs;
    match tool { "rake" => w.has(o.rake), "dibber" => w.has(o.dibber), "spade" => w.has(o.spade), "can" => d.can(w).is_some(), _ => false }
}
const TOOLS: [&str; 4] = ["rake", "dibber", "spade", "can"];

/// Is a run due? Every planted patch is due by now, or an empty one can be planted with seeds held. A bot that has
/// never looked at its patches goes once.
pub fn due(d: &Data, sp: &Spec, w: &World, st: &State) -> bool {
    let Some(site) = site_of(d, sp.site) else { return false };
    if st.skip_until.is_some_and(|t| sp.now < t) { return false; }
    if !st.looked || st.mem.len() != site.patches.len() { return true; }
    // a diseased crop dies at its next growth tick unless cured (Disease_(Farming)): a disease the bot can see (it
    // chops within view of its patches) is a cure trip now, if it holds a cure or can buy one
    if diseased_in_view(d, site, w).is_some() && (w.has(d.objs.cure) || w.inv.count(crate::ids::COINS) >= CURE_COINS) { return true; }
    let planted: Vec<i64> = st.mem.iter().filter_map(|m| m.due).collect();
    if !planted.is_empty() && planted.iter().all(|t| *t <= sp.now) { return true; }
    site.patches.iter().zip(&st.mem).any(|(p, m)| m.crop.is_none() && best_seed(d, w, &p.ptype).is_some())
}

/// The next actions of a farm run, or None when no run is on (the caller works its trees).
pub fn step(d: &Data, sp: &Spec, w: &World, st: &mut State) -> Option<Vec<Action>> {
    let site = site_of(d, sp.site)?;
    if st.site.as_deref() != Some(sp.site) { st.site = Some(sp.site.to_string()); st.mem = vec![Mem::default(); site.patches.len()]; }
    st.last = None;
    if let Some(v) = check_answer(site, w, st) { return Some(v); }
    if !st.on_run {
        if !due(d, sp, w, st) { return None; }
        st.on_run = true; st.arrived = None; st.did.clear(); st.picks = 0; st.stowing = false; st.store = None; st.tree_done = false; st.stale_patches.clear();
    }
    let o = &d.objs;
    let (lx, lz) = (site.leprechaun[0], site.leprechaun[1]);
    // 1. room, then the site
    let kit = d.kit();
    if w.free_slots() < ROOM && w.inv.slots.iter().flatten().any(|(ob, _)| !kit.contains(ob) && !sp.keep.contains(ob)) {
        return Some(vec![Action::Drop { keep: kit.iter().chain(sp.keep).copied().collect() }]);
    }
    // seeds first: a thief short of seeds for any patch pickpockets the nearest Master Farmer (Draynor, Ardougne)
    if w.level(STAT_THIEVING) >= MF_THIEVING && st.picks < 40 && w.free_slots() > 2 {
        let short = site.patches.iter().zip(&st.mem).any(|(p, m)| m.crop.is_none() && !d.crops.iter().any(|c| c.ptype == p.ptype && c.level <= w.level(STAT_FARMING) && w.inv.count(c.seed) >= c.seeds * SEED_TARGET));
        if short {
            if let Some(mf) = d.master_farmers.iter().min_by_key(|m| (m[0] - lx).abs().max((m[1] - lz).abs())) {
                if w.dist(mf[0], mf[1]) > 8 { return Some(vec![Action::Travel(Goal::near(0, mf[0], mf[1], 4))]); }
                // stunned (thieving.rs2: a few ticks, and an op meanwhile reads "I can't reach that!"): wait it out
                let stunned = w.recent.back().is_some_and(|(_, m)| m.contains("stunned")) && w.frames.saturating_sub(st.pick_frame) < 12;
                if stunned { return Some(vec![Action::Wait { until: Cond::Any(vec![]), timeout: 3 }]); }
                if let Some(nid) = w.npcs.list.iter().filter(|n| n.ntype == d.npcs.master_farmer).min_by_key(|n| w.dist(n.x, n.z)).map(|n| n.nid) {
                    st.picks += 1; st.last = Some((usize::MAX, "pick")); st.pick_frame = w.frames;
                    // done on thieving.rs2's own message: a pick (the seed came with it), a miss or a stun (the next think picks again)
                    return Some(vec![Action::OpNpcId { op: 3, nid, until: Cond::Any(vec![Cond::Msg("You pick the"), Cond::Msg("You fail to pick"), Cond::Msg("been stunned")]), timeout: 20 }]);
                }
            }
        }
    }
    // tools neither held nor in the store: Sarah's Farming Shop first (one trip; then the store keeps them)
    // the store's grid, while the Exchange interface shows it
    if w.main_if == Some(d.coms.store) { if let Some(g) = w.grids.get(&d.coms.store_grid) { st.store = Some(g.slots.clone()); } }
    if !st.stowing { if let Some(v) = buy_tools(d, w, st, sp.now) { return v; } }
    if !st.stowing {
    // an empty can: the site's sink (or fountain)
        if let Some((can, 0)) = d.can(w) {
            if let Some(src) = site.water.iter().min_by_key(|s| w.dist(s[1], s[2])) {
                // web-walk beside it first: Falador's nearest sink is behind three doors the server's own pathing won't open
                if w.dist(src[1], src[2]) > 1 { return Some(vec![Action::Travel(Goal::near(0, src[1], src[2], 1))]); }
                st.did.push("filled the can".into());
                return Some(vec![Action::UseOnLoc { id: src[0] as u16, x: src[1], z: src[2], obj: can, until: Cond::Has(o.cans[8]), timeout: 60 }]);
            }
        }
    }
    // on the way to (or at) the tree patch: finish there first
    if st.tree_trip && !st.stowing { if let Some(v) = tree_work(d, sp, w, st) { return Some(v); } }
    if w.dist(lx, lz) > 8 || w.pos().is_some_and(|p| p.2 != 0) { return Some(vec![Action::Travel(Goal::near(0, lx, lz, 3))]); }
    if st.arrived.is_none() { st.arrived = Some(w.frames); }
    let store_open = w.main_if == Some(d.coms.store);
    // 2. tools: out of the store, else Sarah's
    if !st.stowing {
    let missing: Vec<&str> = TOOLS.iter().copied().filter(|t| !tool_held(d, w, t)).collect();
    if !missing.is_empty() {
        // not looked in the store yet this run: open it (the grid shows what it holds)
        if st.store.is_none() { return Some(vec![open_store(d)]); }
        let found: Option<(usize, u16)> = missing.iter().find_map(|t| {
            let slot = d.grid_slot(t)?;
            let (obj, _) = st.store.as_ref()?.get(slot).copied().flatten()?;
            Some((slot, obj))
        });
        if let Some((slot, obj)) = found {
            if !store_open { return Some(vec![open_store(d)]); }
            return Some(vec![Action::InvButton { op: 1, obj, slot, com: d.coms.store_grid, until: Cond::Has(obj), timeout: 15 }]);
        }
        // the store lacks it: Sarah's (or no run)
        if let Some(v) = buy_tools(d, w, st, sp.now) { return v; }
    }
    if store_open { return Some(vec![close()]); }
    // 3. the patches, nearest first
    let mut order: Vec<usize> = (0..site.patches.len()).collect();
    order.sort_by_key(|i| { let t = nearest_tile(w, &site.patches[*i]); w.dist(t[0], t[1]) });
    if let Some(i) = st.inspect.take().filter(|i| *i < site.patches.len()) {
        let p = &site.patches[i];
        let t = nearest_tile(w, p);
        return Some(vec![Action::PatchOp { op: 2, obj: None, base: p.base, x: t[0], z: t[1], until: Cond::Msg("This is"), timeout: 20 }]);
    }
    for i in order {
        if st.stale_patches.iter().filter(|j| **j == i).count() > 1 { continue; }
        let p = &site.patches[i];
        let Some(id) = shown(w, p) else {
            // no view yet (the zone's views arrive on load): Inspect re-sends it
            let t = nearest_tile(w, p);
            st.last = Some((i, "inspect"));
            return Some(vec![Action::PatchOp { op: 2, obj: None, base: p.base, x: t[0], z: t[1], until: Cond::Msg("This is"), timeout: 20 }]);
        };
        let Some(s) = d.shows(id).cloned() else { continue };
        let m = &mut st.mem[i];
        let t = nearest_tile(w, p);
        st.pending = Some((i, id, w.msg_seq));
        let patch = |op: u8, obj: Option<u16>, until: Cond, timeout: u64| Action::PatchOp { op, obj, base: p.base, x: t[0], z: t[1], until, timeout };
        // an effect that changes the view ends only once the new view landed (it can trail the message or the
        // inventory by a packet; planning on the stale view re-ops a patch that already changed)
        let viewed = |c: Cond| Cond::All(vec![c, Cond::LocNot(t[0], t[1], id)]);
        match s.kind.as_str() {
            "weeds" => {
                m.crop = None; m.due = None;
                st.last = Some((i, "rake"));
                // ends on the clear-soil view itself: each weed raked re-sends the view, and ending on the first change
                // planned a second rake on an intermediate stage ("already been weeded": 125 of them in a 25-bot run)
                let clear = d.children.iter().find(|(_, c)| c.ptype == p.ptype && c.kind == "empty").and_then(|(k, _)| k.parse::<u16>().ok());
                let done = match clear { Some(c) => Cond::All(vec![Cond::Msg("successfully clear"), Cond::PatchShows(t[0], t[1], c)]), None => viewed(Cond::Msg("successfully clear")) };
                return Some(vec![patch(0, Some(o.rake), Cond::Any(vec![done, Cond::Msg("already been weeded"), Cond::Msg("enough inventory space")]), 40)]);
            }
            "empty" => {
                m.crop = None; m.due = None;
                let Some(c) = best_seed(d, w, &p.ptype) else { continue };
                if !m.composted {
                    if let Some(cp) = [o.supercompost, o.compost].into_iter().find(|c| w.has(*c)) {
                        m.composted = true; st.last = Some((i, "compost"));
                        return Some(vec![patch(0, Some(cp), Cond::Any(vec![Cond::CountBelow(cp, w.inv.count(cp)), Cond::Msg("already been treated")]), 20)]);
                    }
                }
                m.crop = Some(c.name.clone());
                m.due = Some(sp.now + c.ticks as i64 * c.cycle as i64);
                st.did.push(format!("planted {} ({})", c.name, p.label));
                st.last = Some((i, "plant"));
                return Some(vec![patch(0, Some(c.seed), Cond::Any(vec![viewed(Cond::CountBelow(c.seed, w.inv.count(c.seed))), Cond::Msg("You need"), Cond::Msg("can't plant")]), 20)]);
            }
            "growing" | "watered" | "diseased" => {
                // what grows here: our memory, else the one crop the loc can be
                if m.crop.is_none() && s.crops.len() == 1 { m.crop = Some(s.crops[0].clone()); }
                let ticks = m.crop.as_deref().and_then(|n| d.crop(n)).or_else(|| s.crops.iter().filter_map(|n| d.crop(n)).max_by_key(|c| c.ticks))
                    .map(|c| (c.ticks as i64, c.cycle as i64));
                if let (Some((tk, cy)), Some(stg)) = (ticks, s.stage) {
                    let ub = sp.now + (tk - stg as i64) * cy;
                    // a due time already past while the crop still grows (a disease stalled it a tick: Disease_(Farming))
                    // is replaced, or the bot would start a run on every think with nothing to do
                    m.due = Some(match m.due { Some(d0) if d0 > sp.now => d0.min(ub), _ => ub });
                }
                if s.kind == "diseased" {
                    if w.has(o.cure) {
                        st.did.push(format!("cured {}", p.label)); st.last = Some((i, "cure"));
                        return Some(vec![patch(0, Some(o.cure), Cond::Any(vec![viewed(Cond::CountBelow(o.cure, w.inv.count(o.cure))), Cond::Msg("doesn't need curing")]), 20)]);
                    }
                    // no cure held: Sarah's sells it (Falador; the bot's site), else it dies at its next tick and is dug
                    // up on the next visit
                    if sp.site == "falador" && w.inv.count(crate::ids::COINS) >= CURE_COINS {
                        st.pending = None;
                        let (sx, sz) = (d.sarah_at[0], d.sarah_at[1]);
                        if w.dist(sx, sz) > 6 { return Some(vec![Action::Travel(Goal::near(0, sx, sz, 3))]); }
                        st.did.push("bought a plant cure".into());
                        return Some(vec![Action::Shop { npc: d.npcs.sarah, sell: vec![], buy: Some((o.cure, 7)), until: Cond::Has(o.cure), timeout: 60 }]);
                    }
                    continue;
                }
                if s.kind == "growing" && p.ptype != "herb" {
                    if let Some((can, doses)) = d.can(w).filter(|(_, n)| *n > 0) {
                        let _ = doses;
                        st.last = Some((i, "water"));
                        return Some(vec![patch(0, Some(can), Cond::Any(vec![viewed(Cond::Lacks(can)), Cond::Msg("doesn't need watering"), Cond::Msg("already been watered")]), 20)]);
                    }
                }
            }
            "dead" => {
                st.did.push(format!("cleared dead {}", p.label));
                m.crop = None; m.due = None; m.composted = false; st.last = Some((i, "clear"));
                return Some(vec![patch(0, Some(o.spade), Cond::Any(vec![viewed(Cond::Msg("successfully cleared")), Cond::Msg("nothing to dig")]), 20)]);
            }
            "grown" => {
                if w.free_slots() == 0 {
                    if let Some(a) = note_action(d, w) { return Some(vec![a]); }
                    return Some(vec![Action::Drop { keep: kit.iter().chain(sp.keep).copied().collect() }]);
                }
                st.did.push(format!("harvested {} ({})", m.crop.clone().unwrap_or_else(|| s.crops.join("/")), p.label));
                st.last = Some((i, "harvest"));
                return Some(vec![patch(1, None, Cond::Any(vec![viewed(Cond::Any(vec![Cond::Msg("is now empty"), Cond::Msg("You harvest the")])), Cond::Msg("run out of inventory space"), Cond::Msg("You need a spade")]), 120)]);
            }
            _ => {}
        }
    }
    }
    // (no patch op planned: nothing to check)
    st.pending = None;
    // 3b. F2: the site's tree patch, with the tools still held
    if !st.stowing { if let Some(v) = tree_work(d, sp, w, st) { return Some(v); } }
    // 4. note the produce, store the tools, back to the trees
    st.stowing = true;
    if let Some(a) = note_action(d, w) { return Some(vec![a]); }
    for (i, t) in TOOLS.iter().enumerate() {
        let obj = match *t { "rake" => o.rake, "dibber" => o.dibber, "spade" => o.spade, _ => match d.can(w) { Some((c, _)) => c, None => continue } };
        let Some(slot) = w.inv.first_slot(obj) else { continue };
        if !store_open { return Some(vec![open_store(d)]); }
        let _ = i;
        return Some(vec![Action::InvButton { op: 3, obj, slot, com: d.coms.store_side, until: Cond::Lacks(obj), timeout: 15 }]);
    }
    if store_open { return Some(vec![close()]); }
    st.on_run = false;
    st.looked = true;
    st.runs += 1;
    let ticks = st.arrived.map(|f| w.frames.saturating_sub(f)).unwrap_or(0);
    st.report = Some(format!("RATE farm run {} at {}: {} ticks at the site · {} · next due in {} min", st.runs, sp.site, ticks,
        if st.did.is_empty() { "nothing to do".to_string() } else { st.did.join(", ") }, st.next_due().map_or(-1, |t| t - sp.now)));
    None
}

/// The site's tree patch (F2; Tree_patch): plant a held sapling in a weeded patch, prune a disease, check a grown
/// tree's health, chop it (the Woodcutter's own trade) to a stump, dig the stump up and plant again. Done once a run,
/// on the way back to the leprechaun with the run's tools. None: nothing to do there now.
fn tree_work(d: &Data, sp: &Spec, w: &World, st: &mut State) -> Option<Vec<Action>> {
    let v = tree_next(d, sp, w, st);
    st.tree_trip = v.is_some();
    v
}

fn tree_next(d: &Data, sp: &Spec, w: &World, st: &mut State) -> Option<Vec<Action>> {
    if st.tree_done { return None; }
    let ts = d.tree_sites.get(sp.site)?;
    let o = &d.objs;
    let lvl = w.level(STAT_FARMING);
    let sapling = d.trees.iter().filter(|t| t.level <= lvl && w.has(t.sapling)).max_by_key(|t| t.level);
    let due = st.tree_due.is_some_and(|t| t <= sp.now);
    if !due && !(st.tree.is_none() && sapling.is_some()) { st.tree_done = true; return None; }
    let (tx, tz) = (ts.tile[0], ts.tile[1]);
    if w.dist(tx + 1, tz + 1) > 6 || w.pos().is_some_and(|p| p.2 != 0) { return Some(vec![Action::Travel(Goal::near(0, tx + 1, tz + 1, 3))]); }
    let shown = w.loc_changed_shape(tx, tz, PATCH_SHAPE).filter(|id| *id != u16::MAX);
    let patch = |op: u8, obj: Option<u16>, until: Cond, timeout: u64| Action::PatchOp { op, obj, base: ts.base, x: tx, z: tz, until, timeout };
    let Some(id) = shown else { return Some(vec![patch(2, None, Cond::Msg("This is a tree patch"), 20)]) };
    let Some(s) = d.shows(id).cloned() else { st.tree_done = true; return None };
    let viewed = |c: Cond| Cond::All(vec![c, Cond::LocNot(tx, tz, id)]);
    match s.kind.as_str() {
        "weeds" if w.has(o.rake) => {
            let clear = d.children.iter().find(|(_, c)| c.ptype == "tree" && c.kind == "empty").and_then(|(k, _)| k.parse::<u16>().ok());
            let done = match clear { Some(c) => Cond::All(vec![Cond::Msg("successfully clear"), Cond::PatchShows(tx, tz, c)]), None => viewed(Cond::Msg("successfully clear")) };
            Some(vec![patch(0, Some(o.rake), Cond::Any(vec![done, Cond::Msg("already been weeded")]), 40)])
        }
        "empty" => {
            let Some(t) = sapling else { st.tree = None; st.tree_due = None; st.tree_done = true; return None };
            if !w.has(o.spade) { st.tree_done = true; return None; }
            st.tree = Some(t.name.clone());
            st.tree_due = Some(sp.now + t.ticks as i64 * t.cycle as i64);
            st.did.push(format!("planted {} sapling (tree)", t.name));
            Some(vec![patch(0, Some(t.sapling), Cond::Any(vec![viewed(Cond::CountBelow(t.sapling, w.inv.count(t.sapling))), Cond::Msg("You need"), Cond::Msg("needs weeding")]), 20)])
        }
        "diseased" if w.has(o.secateurs) => { st.did.push("pruned the tree".into()); Some(vec![patch(0, Some(o.secateurs), Cond::Any(vec![viewed(Cond::Msg("restored to health")), Cond::Msg("doesn't need pruning")]), 20)]) }
        "dead" | "stump" if w.has(o.spade) => {
            st.did.push(format!("dug up the {} (tree)", s.kind));
            st.tree = None; st.tree_due = None;
            Some(vec![patch(0, Some(o.spade), Cond::Any(vec![viewed(Cond::Msg("successfully cleared")), Cond::Msg("nothing to dig")]), 20)])
        }
        "grown" => { st.did.push("checked the tree's health".into()); Some(vec![patch(1, None, Cond::Any(vec![viewed(Cond::Msg("perfect health"))]), 20)]) }
        "checked" if w.free_slots() > 0 => {
            st.did.push("chopped the tree".into());
            // the chop loop runs until the stump (or a full pack): a long action, ended by the view
            Some(vec![patch(1, None, Cond::Any(vec![Cond::LocNot(tx, tz, id), Cond::Msg("too full to hold")]), 300)])
        }
        "growing" => {
            if let (Some(t), Some(stg)) = (s.crops.first().and_then(|n| d.trees.iter().find(|t| &t.name == n)), s.stage) {
                if st.tree.is_none() { st.tree = Some(t.name.clone()); }
                let ub = sp.now + (t.ticks as i64 - stg as i64) * t.cycle as i64;
                st.tree_due = Some(st.tree_due.map_or(ub, |d0| d0.min(ub)));
            }
            st.tree_done = true; None
        }
        _ => { st.tree_done = true; None }
    }
}

/// Bird nests (Bird_nest: 1/256 a log while woodcutting; content farming_nests.rs2): a nest on the ground near the bot is
/// picked up, a held one searched (its seed, ring or egg). The empty nest is junk (dropped with the logs).
pub fn nest_step(d: &Data, w: &World) -> Option<Vec<Action>> {
    if d.nests.is_empty() { return None; }
    if let Some(n) = d.nests.iter().copied().find(|n| w.has(*n)) {
        if w.free_slots() == 0 { return None; }
        return Some(vec![Action::OpHeld { obj: n, until: Cond::Lacks(n), timeout: 10 }]);
    }
    let (x, z, obj, _) = w.nearest_obj(&d.nests)?;
    if w.dist(x, z) > 15 || w.free_slots() == 0 { return None; }
    Some(vec![Action::TakeObj { x, z, obj, timeout: 20 }])
}

/// A tree or fruit tree seed held (a nest's): grown into a sapling the real way (Plant_pot, Seedling): an empty plant
/// pot filled from a weeded patch at the site (trowel held), the seed sown in it, the seedling watered; it becomes a
/// sapling at the next 5-minute tick wherever the bot is. None: nothing to do for it now (no seed, no pot, trowel or
/// water, or the seedling is growing).
pub fn sapling_step(d: &Data, sp: &Spec, w: &World) -> Option<Vec<Action>> {
    if d.pot == 0 || !w.has(d.objs.trowel) { return None; }
    let lvl = w.level(STAT_FARMING);
    let all: Vec<&Tree> = d.trees.iter().chain(&d.fruit_trees).collect();
    let can = d.can(w).filter(|(_, n)| *n > 0).map(|(c, _)| c);
    // a sown seedling: water it
    if let Some(t) = all.iter().find(|t| w.has(t.seedling)) {
        let c = can?;
        return Some(vec![Action::UseOnHeld { obj: c, onto: t.seedling, until: Cond::Lacks(t.seedling), timeout: 10 }]);
    }
    let seed = all.iter().filter(|t| t.level <= lvl && w.has(t.seed)).max_by_key(|t| t.level)?;
    can?;
    if w.has(d.pot_filled) {
        return Some(vec![Action::UseOnHeld { obj: seed.seed, onto: d.pot_filled, until: Cond::Lacks(d.pot_filled), timeout: 10 }]);
    }
    if !w.has(d.pot) { return None; }
    // soil from a weeded patch at the site (a raked one, or rake one first)
    let site = site_of(d, sp.site)?;
    let (lx, lz) = (site.leprechaun[0], site.leprechaun[1]);
    if w.dist(lx, lz) > 8 || w.pos().is_some_and(|p| p.2 != 0) { return Some(vec![Action::Travel(Goal::near(0, lx, lz, 3))]); }
    let kind = |p: &Patch| shown(w, p).and_then(|id| d.shows(id)).map(|s| s.kind.clone());
    if let Some(p) = site.patches.iter().find(|p| kind(p).as_deref() == Some("empty")) {
        let t = nearest_tile(w, p);
        return Some(vec![Action::PatchOp { op: 0, obj: Some(d.pot), base: p.base, x: t[0], z: t[1], until: Cond::Any(vec![Cond::Has(d.pot_filled), Cond::Msg("needs weeding")]), timeout: 20 }]);
    }
    if w.has(d.objs.rake) {
        if let Some(p) = site.patches.iter().find(|p| kind(p).as_deref() == Some("weeds")) {
            let t = nearest_tile(w, p);
            let clear = d.children.iter().find(|(_, c)| c.ptype == p.ptype && c.kind == "empty").and_then(|(k, _)| k.parse::<u16>().ok())?;
            return Some(vec![Action::PatchOp { op: 0, obj: Some(d.objs.rake), base: p.base, x: t[0], z: t[1],
                until: Cond::Any(vec![Cond::All(vec![Cond::Msg("successfully clear"), Cond::PatchShows(t[0], t[1], clear)]), Cond::Msg("already been weeded"), Cond::Msg("enough inventory space")]), timeout: 40 }]);
        }
    }
    None
}

/// the first harvested crop held that the leprechaun notes: used on him
fn note_action(d: &Data, w: &World) -> Option<Action> {
    let c = d.crops.iter().find(|c| c.note.is_some() && w.has(c.product))?;
    Some(Action::UseOnNpc { ntype: d.npcs.leprechaun, obj: c.product, until: Cond::Lacks(c.product), timeout: 20 })
}

fn open_store(d: &Data) -> Action { Action::OpNpc { op: 3, ntype: d.npcs.leprechaun, until: Cond::MainIf(d.coms.store), timeout: 20 } }
fn close() -> Action { Action::Dialog { choices: vec![], until: Cond::All(vec![]), timeout: 5 } }

/// the store may hold this tool: not looked yet this run, or the grid showed it
fn in_store(d: &Data, st: &State, tool: &str) -> bool {
    match (&st.store, d.grid_slot(tool)) { (None, _) => true, (Some(g), Some(i)) => g.get(i).copied().flatten().is_some(), _ => false }
}

/// Some(None): no run (no tools and too few coins); Some(Some(actions)): the next step of the shop trip
fn buy_tools(d: &Data, w: &World, st: &mut State, now: i64) -> Option<Option<Vec<Action>>> {
    let o = &d.objs;
    // anything the store may hold comes out first
    if TOOLS.iter().any(|t| !tool_held(d, w, t) && in_store(d, st, t)) { return None; }
    let t = *TOOLS.iter().find(|t| !tool_held(d, w, t))?;
    if w.main_if == Some(d.coms.store) { return Some(Some(vec![close()])); }
    if w.inv.count(crate::ids::COINS) < KIT_COINS {
        st.on_run = false;
        st.skip_until = Some(now + SKIP_MIN);
        st.report = Some(format!("FARM no {t} and {} coins (Sarah's kit is {KIT_COINS}): run skipped", w.inv.count(crate::ids::COINS)));
        return Some(None);
    }
    let (sx, sz) = (d.sarah_at[0], d.sarah_at[1]);
    if w.dist(sx, sz) > 6 || w.pos().is_some_and(|p| p.2 != 0) { return Some(Some(vec![Action::Travel(Goal::near(0, sx, sz, 3))])); }
    let (obj, slot) = match t { "can" => (o.cans[8], 5), _ => (match t { "rake" => o.rake, "dibber" => o.dibber, _ => o.spade }, SARAH_SLOT.iter().find(|(n, _)| *n == t).unwrap().1) };
    st.did.push(format!("bought {t}"));
    Some(Some(vec![Action::Shop { npc: d.npcs.sarah, sell: vec![], buy: Some((obj, slot)), until: Cond::Has(obj), timeout: 60 }]))
}

/// A finished action: what the bot now knows (the planted crop and its due time were written when planned).
pub fn on_fail(st: &mut State, w: &World) {
    // a plant that failed keeps nothing: the next look at the patch decides again
    if let Some((i, "plant")) = st.last { if let Some(m) = st.mem.get_mut(i) { m.crop = None; m.due = None; } }
    // a patch op the server never answered (no refusal, nothing changed): an op on a type the server no longer shows
    // this player is dropped (OpLocHandler: neither the base nor the view), which is the other face of a stale view
    if let Some((i, _id, seq)) = st.pending {
        let answered = w.recent.iter().any(|(q, m)| *q > seq && REFUSALS.iter().any(|r| m.contains(r)));
        if !answered {
            st.unanswered += 1; st.inspect = Some(i); st.pending = None;
            st.events.push(format!("FARM STALEVIEW? patch #{i}: the op timed out with no answer (fallback: Inspect)"));
        }
    }
    st.last = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot(at: (i32, i32)) -> World {
        let mut w = World::default();
        w.me.pos = Some((at.0, at.1, 0));
        w.inv.slots = vec![None; 28];
        w.stats.insert(STAT_FARMING, (0, 30));
        w
    }
    fn give(w: &mut World, obj: u16, n: u32) { let i = w.inv.slots.iter().position(|s| s.is_none()).unwrap(); w.inv.slots[i] = Some((obj, n)); }
    fn kit(d: &Data, w: &mut World) { for o in [d.objs.rake, d.objs.dibber, d.objs.spade, d.objs.cans[8]] { give(w, o, 1); } }
    fn spec(now: i64) -> Spec<'static> { Spec { site: "falador", now, keep: &[] } }
    fn child(d: &Data, ptype: &str, kind: &str, crop: Option<&str>) -> u16 {
        d.children.iter().find(|(_, s)| s.ptype == ptype && s.kind == kind && crop.is_none_or(|c| s.crops.iter().any(|x| x == c))).map(|(k, _)| k.parse().unwrap()).unwrap()
    }
    fn show_all(d: &Data, w: &mut World, f: impl Fn(&Patch) -> u16) {
        for p in &d.sites["falador"].patches { let id = f(p); for t in &p.tiles { w.locs.insert((t[0], t[1]), vec![(10, id)]); } }
    }

    /// the data parses and every patch type decodes weeds, empty, growing, grown, diseased and dead
    #[test]
    fn data_decodes_every_state() {
        let d = data().expect("farming.json");
        for t in ["allotment", "flower", "herb"] {
            for k in ["weeds", "empty", "growing", "grown", "diseased", "dead"] { child(d, t, k, None); }
        }
        assert!(d.sites["falador"].patches.len() == 4 && !d.sites["falador"].water.is_empty());
    }

    /// a fresh bot travels to its site, takes its tools, rakes the weeds, plants the best seed it holds, waters it;
    /// with nothing left to do it stores its tools and the run ends with a RATE report
    #[test]
    fn a_run_from_weeds_to_planted() {
        let d = data().unwrap();
        let site = &d.sites["falador"];
        let mut st = State::default();
        let mut w = bot((3222, 3222));
        kit(d, &mut w);
        let potato = d.crop("potato").unwrap().clone();
        give(&mut w, potato.seed, 6);
        assert!(matches!(step(d, &spec(1000), &w, &mut st).unwrap().as_slice(), [Action::Travel(_)]));
        w.me.pos = Some((site.leprechaun[0], site.leprechaun[1] - 1, 0));
        let weeds = child(d, "allotment", "weeds", None);
        show_all(d, &mut w, |p| if p.ptype == "allotment" { weeds } else { child(d, &p.ptype, if p.ptype == "herb" { "growing" } else { "watered" }, None) });
        let v = step(d, &spec(1000), &w, &mut st).unwrap();
        assert!(matches!(v.as_slice(), [Action::PatchOp { obj: Some(o), .. }] if *o == d.objs.rake), "{v:?}");
        // raked: the allotment shows clear soil; the potato goes in, due 4 ticks x 10 min later at the latest
        let empty = child(d, "allotment", "empty", None);
        show_all(d, &mut w, |p| if p.ptype == "allotment" { empty } else { child(d, &p.ptype, if p.ptype == "herb" { "growing" } else { "watered" }, None) });
        let v = step(d, &spec(1000), &w, &mut st).unwrap();
        assert!(matches!(v.as_slice(), [Action::PatchOp { obj: Some(o), .. }] if *o == potato.seed), "{v:?}");
        assert!(st.mem.iter().any(|m| m.crop.as_deref() == Some("potato") && m.due == Some(1040)));
    }

    /// a grown crop is harvested with op1 on the type shown; with the pack full the produce is noted first
    #[test]
    fn harvest_then_note() {
        let d = data().unwrap();
        let site = &d.sites["falador"];
        let mut st = State { on_run: true, ..Default::default() };
        let mut w = bot((site.leprechaun[0], site.leprechaun[1]));
        kit(d, &mut w);
        let grown = child(d, "herb", "grown", None);
        let growing = |p: &Patch| child(d, &p.ptype, "watered", None);
        show_all(d, &mut w, |p| if p.ptype == "herb" { grown } else if p.ptype == "flower" { child(d, "flower", "watered", None) } else { growing(p) });
        let v = step(d, &spec(5000), &w, &mut st).unwrap();
        assert!(matches!(v.as_slice(), [Action::PatchOp { op: 1, obj: None, .. }]), "{v:?}");
        let guam = d.crop("guam").unwrap();
        while w.free_slots() > 0 { give(&mut w, guam.product, 1); }
        let v = step(d, &spec(5000), &w, &mut st).unwrap();
        assert!(matches!(v.as_slice(), [Action::UseOnNpc { obj, .. }] if *obj == guam.product), "{v:?}");
    }

    /// not due: no run (the Woodcutter chops); every planted patch due: a run
    #[test]
    fn due_waits_for_every_patch() {
        let d = data().unwrap();
        let mut w = bot((3222, 3222));
        kit(d, &mut w);
        let mut st = State { looked: true, ..Default::default() };
        st.site = Some("falador".into());
        st.mem = vec![Mem { crop: Some("potato".into()), due: Some(1040), composted: false }, Mem { crop: Some("guam".into()), due: Some(1080), composted: false },
                      Mem { crop: Some("marigold".into()), due: Some(1020), composted: false }, Mem { crop: Some("onion".into()), due: Some(1040), composted: false }];
        assert!(step(d, &spec(1050), &w, &mut st).is_none());
        assert!(step(d, &spec(1080), &w, &mut st).is_some());
    }

    /// a failed op on a patch (a stale view): the next step Inspects that patch (the server re-sends its view)
    #[test]
    fn failed_op_inspects() {
        let d = data().unwrap();
        let site = &d.sites["falador"];
        let mut st = State { on_run: true, looked: true, ..Default::default() };
        let mut w = bot((site.leprechaun[0], site.leprechaun[1]));
        kit(d, &mut w);
        give(&mut w, d.crop("potato").unwrap().seed, 6);
        let empty = child(d, "allotment", "empty", None);
        show_all(d, &mut w, |p| if p.ptype == "allotment" { empty } else { child(d, &p.ptype, if p.ptype == "herb" { "growing" } else { "watered" }, None) });
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::PatchOp { obj: Some(_), .. }]));
        on_fail(&mut st, &w);
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::PatchOp { op: 2, obj: None, .. }]));
    }

    /// the stale-view guard: a refusal against the view the op was planned on waits 3 frames for the view, then logs
    /// STALEVIEW and Inspects; a refusal that came with a new view is a race (no Inspect); a refusal after the op's own
    /// success is a resend (nothing)
    #[test]
    fn refusal_against_the_view() {
        let d = data().unwrap();
        let site = &d.sites["falador"];
        let setup = || {
            let mut w = bot((site.leprechaun[0], site.leprechaun[1]));
            kit(d, &mut w);
            give(&mut w, d.crop("potato").unwrap().seed, 6);
            let empty = child(d, "allotment", "empty", None);
            show_all(d, &mut w, |p| if p.ptype == "allotment" { empty } else { child(d, &p.ptype, if p.ptype == "herb" { "growing" } else { "watered" }, None) });
            w
        };
        let say = |w: &mut World, m: &str| { w.msg_seq += 1; let q = w.msg_seq; w.recent.push_back((q, m.to_string())); };
        // stale: the view never changes
        let mut w = setup();
        let mut st = State { on_run: true, looked: true, ..Default::default() };
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::PatchOp { obj: Some(_), .. }]));
        say(&mut w, "This patch needs weeding first.");
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::Wait { .. }]), "a refusal's view gets 3 frames");
        w.frames += 3;
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::PatchOp { op: 2, obj: None, .. }]));
        assert_eq!((st.stale, st.races), (1, 0));
        assert!(st.events.iter().any(|e| e.starts_with("FARM STALEVIEW")));
        // a race: the refusal came with the weedy view
        let mut w = setup();
        let mut st = State { on_run: true, looked: true, ..Default::default() };
        let _ = step(d, &spec(0), &w, &mut st);
        say(&mut w, "This patch needs weeding first.");
        let weeds = child(d, "allotment", "weeds", None);
        show_all(d, &mut w, |p| if p.ptype == "allotment" { weeds } else { child(d, &p.ptype, if p.ptype == "herb" { "growing" } else { "watered" }, None) });
        let v = step(d, &spec(0), &w, &mut st).unwrap();
        assert!(matches!(v.as_slice(), [Action::PatchOp { obj: Some(o), .. }] if *o == d.objs.rake), "{v:?}");
        assert_eq!((st.stale, st.races, st.inspect), (0, 1, None));
        // a resend after success
        let mut w = setup();
        let mut st = State { on_run: true, looked: true, ..Default::default() };
        let _ = step(d, &spec(0), &w, &mut st);
        say(&mut w, "You treat the allotment with compost.");
        say(&mut w, "This patch has already been weeded.");
        let _ = step(d, &spec(0), &w, &mut st);
        assert_eq!((st.stale, st.races, st.dups), (0, 0, 1));
    }

    /// F2: with the patches done and an oak sapling held, the run goes to Falador Park's tree patch and plants it
    /// (spade held); a grown tree there is checked, then chopped
    #[test]
    fn tree_patch_on_the_run() {
        let d = data().unwrap();
        let site = &d.sites["falador"];
        let ts = &d.tree_sites["falador"];
        let mut w = bot((site.leprechaun[0], site.leprechaun[1]));
        kit(d, &mut w);
        let oak = d.trees.iter().find(|t| t.name == "oak").unwrap().clone();
        give(&mut w, oak.sapling, 1);
        let grownish = |p: &Patch| child(d, &p.ptype, if p.ptype == "herb" { "growing" } else { "watered" }, None);
        show_all(d, &mut w, grownish);
        let mut st = State { on_run: true, looked: true, store: Some(vec![None; 9]), ..Default::default() };
        let v = step(d, &spec(0), &w, &mut st).unwrap();
        assert!(matches!(v.as_slice(), [Action::Travel(_)]), "{v:?}");
        w.me.pos = Some((ts.tile[0] + 1, ts.tile[1] - 1, 0));
        let tchild = |k: &str| d.children.iter().find(|(_, s)| s.ptype == "tree" && s.kind == k).map(|(id, _)| id.parse::<u16>().unwrap()).unwrap();
        w.locs.insert((ts.tile[0], ts.tile[1]), vec![(10, tchild("empty"))]);
        let v = step(d, &spec(0), &w, &mut st).unwrap();
        assert!(matches!(v.as_slice(), [Action::PatchOp { obj: Some(o), .. }] if *o == oak.sapling), "{v:?}");
        assert_eq!(st.tree_due, Some(160));
        // a later run: grown, then checked: check-health (op1), then the chop (op1 on the checked tree)
        let mut st = State { on_run: true, looked: true, store: Some(vec![None; 9]), tree: Some("oak".into()), tree_due: Some(100), tree_trip: true, ..Default::default() };
        w.locs.insert((ts.tile[0], ts.tile[1]), vec![(10, tchild("grown"))]);
        assert!(matches!(step(d, &spec(200), &w, &mut st).unwrap().as_slice(), [Action::PatchOp { op: 1, obj: None, .. }]));
        w.locs.insert((ts.tile[0], ts.tile[1]), vec![(10, tchild("checked"))]);
        assert!(matches!(step(d, &spec(200), &w, &mut st).unwrap().as_slice(), [Action::PatchOp { op: 1, obj: None, timeout: 300, .. }]));
    }

    /// a disease in view starts a cure run at once (the crops not yet due)
    #[test]
    fn disease_in_view_starts_a_run() {
        let d = data().unwrap();
        let mut w = bot((3053, 3319));
        kit(d, &mut w);
        give(&mut w, d.objs.cure, 1);
        let mut st = State { looked: true, ..Default::default() };
        st.site = Some("falador".into());
        st.mem = vec![Mem { crop: Some("potato".into()), due: Some(1040), composted: false }, Mem::default(), Mem::default(), Mem::default()];
        let sick = d.children.iter().find(|(_, s)| s.ptype == "allotment" && s.kind == "diseased").map(|(k, _)| k.parse::<u16>().unwrap()).unwrap();
        show_all(d, &mut w, |p| if p.patch == 0 { sick } else { child(d, &p.ptype, if p.ptype == "herb" { "growing" } else { "watered" }, None) });
        assert!(step(d, &spec(1000), &w, &mut st).is_some(), "a diseased crop in view should start a run");
    }

    /// a crop seen growing past the due time the bot had (a disease stalled it) gets a new due time, not a run per think
    #[test]
    fn stalled_crop_is_not_due_again() {
        let d = data().unwrap();
        let site = &d.sites["falador"];
        let mut w = bot((site.leprechaun[0], site.leprechaun[1]));
        kit(d, &mut w);
        let growing = |p: &Patch| { let c = child(d, &p.ptype, if p.ptype == "herb" { "growing" } else { "watered" }, Some(if p.ptype == "herb" { "guam" } else if p.ptype == "flower" { "marigold" } else { "potato" })); c };
        show_all(d, &mut w, growing);
        let mut st = State { looked: true, store: Some(vec![None; 9]), ..Default::default() };
        st.site = Some("falador".into());
        st.mem = (0..4).map(|_| Mem { crop: None, due: Some(900), composted: false }).collect();
        st.mem[0].crop = Some("potato".into());
        // due (900 < 1000): a run; its pass over the patches finds everything still growing (on to stowing the tools)
        assert!(step(d, &spec(1000), &w, &mut st).is_some());
        assert!(st.mem.iter().all(|m| m.due.is_some_and(|t| t > 1000)), "{:?}", st.mem);
        st.on_run = false;
        assert!(!due(d, &spec(1001), &w, &st), "not due again");
    }

    /// no tools held, none stored: Sarah's shop (with the coins), else the run is skipped
    #[test]
    fn tools_from_sarah() {
        let d = data().unwrap();
        let site = &d.sites["falador"];
        let mut w = bot((site.leprechaun[0], site.leprechaun[1]));
        let mut st = State::default();
        // not looked in the store yet: Exchange first (a hot reload forgets nothing it needs)
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::OpNpc { op: 3, .. }]));
        // the grid shows a rake: Remove 1 on its slot
        w.main_if = Some(d.coms.store);
        let mut g = rs_proto::inv::Inv::default(); g.slots = vec![None; 9]; g.slots[0] = Some((d.objs.rake, 1));
        w.grids.insert(d.coms.store_grid, g);
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::InvButton { op: 1, slot: 0, .. }]));
        // an empty store and no coins: no run
        w.grids.get_mut(&d.coms.store_grid).unwrap().slots[0] = None;
        let _ = step(d, &spec(0), &w, &mut st);
        w.main_if = None;
        let v = step(d, &spec(0), &w, &mut st);
        assert!(v.is_none() && st.report.as_deref().unwrap_or("").starts_with("FARM no rake"), "{v:?} {:?}", st.report);
        give(&mut w, crate::ids::COINS, 100);
        let mut st = State { store: Some(vec![None; 9]), on_run: true, looked: true, ..Default::default() };
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::Travel(_)]));
        w.me.pos = Some((d.sarah_at[0], d.sarah_at[1] + 1, 0));
        assert!(matches!(step(d, &spec(0), &w, &mut st).unwrap().as_slice(), [Action::Shop { buy: Some((o, 0)), .. }] if *o == d.objs.rake));
    }
}
