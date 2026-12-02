//! The Greenwardens' toll wood (W2 wood & bows, 2026-11-28; docs/factions/WORKS.md "Tolls v2"): the Farming stretch of 2,000
//! maple logs, its keystones of 5 magic logs and 1 magic longbow, and the Castle Wars keystone of 1 yew longbow.
//!
//! - **The toll tiers** are data (bots/tools/gen-fleet-sites.py → fleet-sites.json `trees_maple`, `trees_yew`, `trees_magic`):
//!   each names its log, a default `crew` and `bank_load`. fleet.rs `TIERS` holds every tier's levels.
//! - **Crewed, not dealt:** best_site never deals a crewed tier (it deals the highest band with room, so every Woodcutter at
//!   WC 74-86 would pile on). `crews` fills each one to its target (control `fleet.crews`, else the site's `crew`) from the
//!   house's online Woodcutters, and sends the extra back to site work. The yew crew takes the best fletchers: they fletch
//!   their yews into unstrung longbows, the Fletching climb toward the magic longbow (85).
//! - **Banked, not dropped** ("bank non-essentials"): a full load goes to the nearest bank (fleet BANKS, the Seers' bank too),
//!   everything but the tools, coins and food, so the bank view (toll::bank_view → Bot status.bank) shows the house's stock to
//!   the steward planner (bots/tools/steward.py), which has the holder deliver it to the Architect. The coins stay: the
//!   western tiers are two boats from the east, and the Woodcutters (Hitpoints 10) have no safe walk over the mountain.
//! - **West of White Wolf Mountain** (the maples and magic trees): a crew member on the other side travels to the tier's
//!   centre first (the boats), since a spread tier has no centre walk and gather's mountain guard drops the trees across it.
//! - **The Bowyer** (the yew crew's best fletcher): a bowstring from scratch (Crafting 10 by spinning wool: shears, the
//!   Lumbridge sheep and castle wheel; then flax from Taverley spun on the Falador wheel), then a yew longbow at Fletching 70,
//!   and the magic longbow at 85 from a magic log it cuts itself. Each strung keystone goes to its bank at once.
use crate::army::{Job, Member, Shared};
use crate::exec::{Action, BankOp, Cond};
use crate::fleet::{self, Site};
use crate::fleet::Routes;
use crate::webwalk::render::Goal;
use crate::world::World;
use parking_lot::Mutex;
use std::sync::Arc;

pub const MAPLE_LOGS: u16 = 1517;
pub const YEW_LOGS: u16 = 1515;
pub const MAGIC_LOGS: u16 = 1513;
/// bows.obj / obj.pack: the unstrung longbows (66 yew, 70 magic) and the strung keystones (855, 859)
pub const UNSTRUNG_YEW_LONGBOW: u16 = 66;
pub const UNSTRUNG_MAGIC_LONGBOW: u16 = 70;
pub const YEW_LONGBOW: u16 = 855;
pub const MAGIC_LONGBOW: u16 = 859;
pub const BOW_STRING: u16 = 1777;
pub const FLAX: u16 = 1779;
pub const STAT_CRAFTING: u8 = 12;
/// spinning.struct [flax] levelrequire 10 (wool: 1, 2.5 xp; flax 15 xp)
pub const SPIN_FLAX_AT: u8 = 10;
/// stringing/bows.dbrow: the longbows' levels
pub const STRING_YEW_AT: u8 = 70;
pub const STRING_MAGIC_AT: u8 = 85;
/// the house whose Woodcutters crew the toll tiers (a delivery counts for the giver's house: works.py)
pub const HOUSE: &str = "greenwardens";
/// the flax nearest the east: three plants at Taverley (maps, loc 2646 `flax`, op2 Pick; gone 25 ticks after a pick,
/// pickables.rs2), clear of the white wolves (webwalk risk 0 from the spawn)
const FLAX_LOC: u16 = 2646;
const FLAX_AT: [(i32, i32); 3] = [(2887, 3424), (2888, 3423), (2890, 3438)];
/// the spinning wheel nearest Taverley: Falador (loc 2644 at 2981,3314, ground floor; risk 5)
const FLAX_WHEEL: (u8, i32, i32) = (0, 2981, 3314);
/// the general store's shears (lumbridge.inv generalshop1 stock3 → slot 2)
const SHEARS_SLOT: usize = 2;
const AT_SHOP: (i32, i32) = (3210, 3246);

/// A Woodcutter of the house: the kube view's faction label (no view, as in a test: anyone)
fn of_house(s: &Shared, name: &str) -> bool { s.kube.as_ref().is_none_or(|k| k.faction.get(name).is_some_and(|f| f == HOUSE)) }
fn online(s: &Shared, name: &str) -> bool { s.live.get(name).is_some_and(|l| l.online) }
fn crewed(site: Option<&str>) -> bool { site.and_then(|n| fleet::sites().site(n)).is_some_and(|x| x.crew.is_some()) }
fn fletch_of(s: &Shared, name: &str) -> u8 { s.fleet.fletch.get(name).copied().unwrap_or(1) }

/// A crewed tier's target: control fleet.crews, else the house's open order for it (steward control "orders"), else the site's own `crew`
/// The fletching crew keeps one bot for a Fletching/Crafting training order of the house (the Bowyer's climb: fleet::bowyer_trains).
pub fn want(s: &Shared, site: &Site) -> usize {
    let train = (site.fletch && fleet::bowyer_trains(HOUSE)) as usize;
    s.fleet.crews.get(&site.name).copied().or_else(|| fleet::order_bots_for(HOUSE, &site.name).map(|n| n.max(train))).unwrap_or(site.crew.unwrap_or(0).max(train))
}

/// Every rebalance (fleet::rebalance, the wood process), within its move budget: each crewed tier toward its target, one move
/// per tier per pass. Fill: an online Woodcutter of the house with the tier's Woodcutting, not the steward, not on a crewed
/// tier, with the boat fares if the tier is across the mountain (fleet::can_cross_to); the yews take the best Fletching, the
/// others the best Woodcutting off the oaks and willows (the normal-tree shaft crew last). Over target: the lowest Woodcutting
/// goes back to site work (fleet::assign_job deals only the dealt tiers).
pub fn crews(s: &mut Shared, moves: &mut usize) {
    let Some(all) = fleet::try_sites() else { return };
    for site in all.sites.iter().filter(|x| x.kind == "wc" && x.crew.is_some()) {
        if *moves >= 4 { return; }
        let target = want(s, site);
        let on: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired && m.site.as_deref() == Some(site.name.as_str())).map(|m| m.name.clone()).collect();
        if on.len() > target {
            // (the fletching crew sheds its worst fletcher: the Bowyer and the training pin are its best; the others shed the lowest Woodcutting)
            let Some(n) = on.iter().min_by_key(|n| (if site.fletch { fletch_of(s, n) } else { 0 }, fleet::skill_level(s, n, "wc"), (*n).clone())).cloned() else { continue };
            s.event(format!("WOOD {n}: {} crew over target ({} of {target}) → site work", site.name, on.len()));
            fleet::assign_job(s, &n); *moves += 1;
            continue;
        }
        if on.len() == target { continue; }
        let Some(n) = pick(s, site) else { continue };
        let (cur, wc, f) = (s.roster.iter().find(|m| m.name == n).and_then(|m| m.site.clone()).unwrap_or_default(), fleet::skill_level(s, &n, "wc"), fletch_of(s, &n));
        if let Some(m) = fleet::member_mut(s, &n) { m.site = Some(site.name.clone()); }
        s.event(format!("WOOD {n}: {cur} → {} crew ({} of {target}; Woodcutting {wc}, Fletching {f})", site.name, on.len() + 1));
        s.save_roster(); *moves += 1;
    }
}

/// The next crew member for `site` (crews' rule), if any qualifies
pub fn pick(s: &Shared, site: &Site) -> Option<String> { pick_with(s, site, &crate::toll::is_steward) }
fn pick_with(s: &Shared, site: &Site, steward: &dyn Fn(&str) -> bool) -> Option<String> {
    let ok = |m: &&Member| m.job == Job::Woodcutter && !m.retired && online(s, &m.name) && !crewed(m.site.as_deref()) && of_house(s, &m.name) && !crate::ranger::is(&m.name)
        && !steward(&m.name) && !crate::oath::member(s, &m.name)
        && fleet::skill_level(s, &m.name, "wc") >= site.min && fleet::can_cross_to(s, &m.name, site);
    let shafts = |m: &Member| m.site.as_deref().and_then(|n| fleet::sites().site(n)).is_some_and(|x| fleet::wc_tier(x) == 0);
    let c = s.roster.iter().filter(ok);
    if site.fletch {
        c.max_by_key(|m| (fletch_of(s, &m.name), fleet::skill_level(s, &m.name, "wc"), std::cmp::Reverse(m.name.clone()))).map(|m| m.name.clone())
    } else {
        c.min_by_key(|m| (shafts(m), std::cmp::Reverse(fleet::skill_level(s, &m.name, "wc")), m.name.clone())).map(|m| m.name.clone())
    }
}

/// The Bowyer: the fletching crew's member with the best Fletching (at least the yew longbow's 70)
pub fn bowyer(s: &Shared) -> Option<String> {
    let site = fleet::try_sites()?.sites.iter().find(|x| x.crew.is_some() && x.fletch)?;
    s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired && m.site.as_deref() == Some(site.name.as_str()) && fletch_of(s, &m.name) >= STRING_YEW_AT)
        .max_by_key(|m| (fletch_of(s, &m.name), std::cmp::Reverse(m.name.clone()))).map(|m| m.name.clone())
}

/// The strung bows the Bowyer keeps in its bank (control fleet.bows: {"yew_longbow": n, "magic_longbow": n}; the keystones'
/// 1 each when absent). Once the steward has delivered one it makes the next, so its bank ends holding the target.
pub fn bow_target(s: &Shared, bow: u16) -> u32 {
    let name = if bow == YEW_LONGBOW { "yew_longbow" } else { "magic_longbow" };
    s.fleet.bows.get(name).copied().unwrap_or(1)
}

/// held and banked (the bank as last seen), notes too
fn have(w: &World, o: u16) -> u32 { w.inv.count(o) + w.inv.count(o + 1) + if w.bank_seen { w.bank.count(o) + w.bank.count(o + 1) } else { 0 } }

/// at the nearest bank: deposit `ops` (or the trip there); None: no bank reachable
fn at_bank(w: &World, rt: &Routes, ops: Vec<BankOp>) -> Option<Vec<Action>> {
    Some(match fleet::nearest_bank(rt, w)? { Ok(b) => vec![Action::BankOps { booth: b, ops, timeout: 60 }], Err(trip) => trip })
}

/// what a toll tier's load trip deposits: everything but the tools, coins and food (fleet::deposit_junk), and the Bowyer's
/// work in hand (bowstrings, flax, the shears and wool of its Crafting training)
fn load_ops(w: &World) -> Vec<BankOp> {
    const HELD: [u16; 4] = [BOW_STRING, FLAX, crate::quest::sheep::SHEARS, crate::quest::sheep::WOOL];
    fleet::deposit_junk(w).into_iter().filter(|o| !matches!(o, BankOp::DepositAll(x) if HELD.contains(x))).collect()
}

/// The far side of White Wolf Mountain from a spread tier's centre (the maples and magic trees are all west): travel there
/// first. None: on its side, underground or upstairs.
pub fn approach(w: &World, site: &Site) -> Option<Vec<Action>> {
    let (x, z, l) = w.pos()?;
    if l != 0 || z >= 6400 || !site.spread || fleet::west_side(x) == fleet::west_side(site.center[0]) { return None; }
    Some(vec![Action::Travel(Goal::near(0, site.center[0], site.center[1], 10))])
}

/// A crewed tier's own step for a Woodcutter, ahead of the gather loop (fleet::plan). None: gather on.
/// 1. the Bowyer's work (bowyer_step);
/// 2. a full pack: the yews are fletched first (fleet::fletch_action), then the load goes to the nearest bank, never dropped
///    (no bank reachable: wait, the load stays);
/// 3. across the mountain from the tier: to its centre.
pub fn toll_step(m: &Member, w: &World, rt: &Routes, rot: &mut fleet::Rot, site: &Site, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    if !site.bank_load { return None; }
    let (is_bowyer, targets) = { let s = sh.lock(); (bowyer(&s).as_deref() == Some(m.name.as_str()), (bow_target(&s, YEW_LONGBOW), bow_target(&s, MAGIC_LONGBOW))) };
    if is_bowyer {
        if let Some((state, v)) = bowyer_step(w, rt, targets) {
            if let Some(v) = v { sh.lock().live.entry(m.name.clone()).or_default().state = format!("bowyer: {state}"); return Some(v); }
            // the magic log is cut on its own tier
            if let Some(magic) = fleet::sites().sites.iter().find(|x| x.log == Some(MAGIC_LOGS)) {
                sh.lock().live.entry(m.name.clone()).or_default().state = format!("bowyer: {state}");
                if let Some(v) = approach(w, magic) { return Some(v); }
                let g = crate::task::gather::Gather { task: "wc", source: crate::task::gather::Source::Locs { locs: fleet::keys(&magic.locs), per: 1, home: None }, full: crate::task::gather::Full::Caller };
                return Some(fleet::run_gather(&g, &m.name, w, rot, sh));
            }
        }
    }
    if w.free_slots() == 0 {
        if let Some(a) = fleet::fletch_action(w, site) { return Some(vec![a]); }
        let ops = load_ops(w);
        if ops.is_empty() { return None; }
        return Some(at_bank(w, rt, ops).unwrap_or_else(|| vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }]));
    }
    approach(w, site)
}

/// The Bowyer's next step: Some((what it is doing, the actions)), or Some((state, None)) when it needs a magic log cut (the
/// caller gathers one on the magic tier), or None when no bow is due or it can't make one yet (it cuts yews like the crew).
/// Every step is read from the pack, the bank as last seen and the levels, so a restart picks up where it was.
pub fn bowyer_step(w: &World, rt: &Routes, (yew_want, magic_want): (u32, u32)) -> Option<(String, Option<Vec<Action>>)> {
    if !w.bank_seen || !w.stats.contains_key(&fleet::STAT_FLETCHING) { return None; }
    let fl = w.level(fleet::STAT_FLETCHING);
    // 1. a held unstrung keystone bow and a bowstring: string it (one use, 75 / 91.5 xp)
    for (u, lvl, name) in [(UNSTRUNG_YEW_LONGBOW, STRING_YEW_AT, "yew"), (UNSTRUNG_MAGIC_LONGBOW, STRING_MAGIC_AT, "magic")] {
        if w.has(u) && w.has(BOW_STRING) && fl >= lvl && (u != UNSTRUNG_YEW_LONGBOW || have(w, YEW_LONGBOW) < yew_want) {
            return Some((format!("stringing a {name} longbow"), Some(vec![Action::UseOnHeld { obj: BOW_STRING, onto: u, until: Cond::CountBelow(BOW_STRING, w.inv.count(BOW_STRING)), timeout: 10 }])));
        }
    }
    // 2. a strung keystone in the pack: to the bank at once (a death keeps 3 items)
    let strung: Vec<BankOp> = [YEW_LONGBOW, MAGIC_LONGBOW].into_iter().filter(|o| w.has(*o)).map(BankOp::DepositAll).collect();
    if !strung.is_empty() { return Some(("banking the strung longbow".into(), Some(at_bank(w, rt, strung)?))); }
    let need_yew = fl >= STRING_YEW_AT && have(w, YEW_LONGBOW) < yew_want;
    let need_magic = fl >= STRING_MAGIC_AT && have(w, MAGIC_LONGBOW) < magic_want;
    if !need_yew && !need_magic { return None; }
    // 3. the bowstrings: made (string_step), or out of the bank
    let strings = need_yew as u32 + need_magic as u32;
    if have(w, BOW_STRING) < strings { return string_step(w, rt, strings - have(w, BOW_STRING)).map(|(s, v)| (s, Some(v))); }
    if !w.has(BOW_STRING) {
        return Some(("taking the bowstrings out of the bank".into(), Some(at_bank(w, rt, vec![BankOp::WithdrawN { obj: BOW_STRING, n: strings }])?)));
    }
    // 4. the unstrung bow from a held log (a yew from the crew's own trees; a magic log it cut itself, one at a time)
    if !w.has(fleet::KNIFE) { return None; }
    for (log, due) in [(YEW_LOGS, need_yew), (MAGIC_LOGS, need_magic)] {
        if !due || !w.has(log) { continue; }
        let (menu, button) = fleet::fletch_pick(log, fl)?;
        return Some((format!("fletching a {} longbow", if log == YEW_LOGS { "yew" } else { "magic" }), Some(vec![Action::Fletch { knife: fleet::KNIFE, log, menu, button, timeout: 30 }])));
    }
    if need_magic && !need_yew { return Some(("cutting a magic log for the magic longbow".into(), None)); }
    None
}

/// Bowstrings, `n` more: Crafting under 10 trains by spinning wool (shears from the Lumbridge general store, the Lumbridge
/// sheep, the castle wheel; the balls are dropped: a training by-product worth nothing to the house); at 10, flax from Taverley
/// spun on the Falador wheel. The spun strings stay in the pack (the load trip keeps them).
pub fn string_step(w: &World, rt: &Routes, n: u32) -> Option<(String, Vec<Action>)> {
    use crate::quest::sheep::{AT_SHEEP, AT_WHEEL, BALL, SHEARS, SHEEP, SPINNING_WHEEL, STAND_WHEEL, WOOL};
    let cr = w.level(STAT_CRAFTING);
    if cr < SPIN_FLAX_AT {
        let label = format!("Crafting {cr}/{SPIN_FLAX_AT} on wool");
        if w.has(BALL) {
            let keep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != BALL).collect();
            return Some((label, vec![Action::Drop { keep }]));
        }
        if w.has(WOOL) && (w.free_slots() == 0 || w.pos().is_some_and(|p| p.2 == AT_WHEEL.0)) {
            if !w.pos().is_some_and(|p| p.2 == STAND_WHEEL.0 && w.dist(STAND_WHEEL.1, STAND_WHEEL.2) <= 2) {
                return Some((label, vec![Action::Travel(Goal::near(STAND_WHEEL.0, STAND_WHEEL.1, STAND_WHEEL.2, 1))]));
            }
            return Some((label, vec![Action::UseOnLoc { id: SPINNING_WHEEL, x: AT_WHEEL.1, z: AT_WHEEL.2, obj: WOOL, until: Cond::Lacks(WOOL), timeout: 30 + 6 * w.inv.count(WOOL) as u64 }]));
        }
        if !w.has(SHEARS) {
            if w.inv.count(crate::ids::COINS) == 0 || w.free_slots() == 0 { return None; }
            if w.dist(AT_SHOP.0, AT_SHOP.1) > 3 || w.pos().is_some_and(|p| p.2 != 0) { return Some((label, vec![Action::Travel(Goal::near(0, AT_SHOP.0, AT_SHOP.1, 2))])); }
            return Some((label, vec![Action::Shop { npc: crate::ids::NPC_GENERAL_STORE, sell: vec![], buy: Some((SHEARS, SHEARS_SLOT)), until: Cond::Has(SHEARS), timeout: 60 }]));
        }
        if w.dist(AT_SHEEP.1, AT_SHEEP.2) > 10 || w.pos().is_some_and(|p| p.2 != 0) { return Some((label, vec![Action::Travel(Goal::near(0, AT_SHEEP.1, AT_SHEEP.2, 6))])); }
        // one shear: done when the wool count rises (an escape changes nothing and the next think shears again)
        return Some((label, vec![Action::UseOnNpc { ntype: SHEEP, obj: SHEARS, until: Cond::AtLeast(WOOL, w.inv.count(WOOL) + 1), timeout: 20 }]));
    }
    let label = format!("{n} bowstring{} from flax", if n == 1 { "" } else { "s" });
    let flax = w.inv.count(FLAX);
    if flax > 0 && (flax >= n || w.free_slots() == 0) {
        let (l, x, z) = FLAX_WHEEL;
        if w.dist(x, z) > 2 || w.pos().is_some_and(|p| p.2 != l) { return Some((label, vec![Action::Travel(Goal::near(l, x, z + 1, 1))])); }
        return Some((label, vec![Action::UseOnLoc { id: SPINNING_WHEEL, x, z, obj: FLAX, until: Cond::Lacks(FLAX), timeout: 30 + 6 * flax as u64 }]));
    }
    if w.free_slots() == 0 { return at_bank(w, rt, load_ops(w)).map(|v| (label, v)); }
    // the nearest standing plant (a picked one is gone 25 ticks)
    let up = FLAX_AT.iter().filter(|(x, z)| w.loc_changed(*x, *z).is_none_or(|id| id == FLAX_LOC)).min_by_key(|(x, z)| w.dist(*x, *z)).copied();
    let (x, z) = up.unwrap_or(FLAX_AT[0]);
    if w.dist(x, z) > 10 || w.pos().is_some_and(|p| p.2 != 0) { return Some((label, vec![Action::Travel(Goal::near(0, x, z, 2))])); }
    if up.is_none() { return Some((label, vec![Action::Wait { until: Cond::Msg("never"), timeout: 15 }])); }
    Some((label, vec![Action::OpLoc { op: 2, id: FLAX_LOC, x, z, until: Cond::AtLeast(FLAX, flax + 1), timeout: 15, resend: 3 }]))
}

/// status JSON (`fleet.wood`): each crewed tier's target and crew, and the Bowyer
pub fn status(s: &Shared) -> serde_json::Value {
    let Some(all) = fleet::try_sites() else { return serde_json::Value::Null };
    let tiers: serde_json::Map<String, serde_json::Value> = all.sites.iter().filter(|x| x.crew.is_some()).map(|x| {
        let on: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired && m.site.as_deref() == Some(x.name.as_str())).map(|m| m.name.as_str()).collect();
        (x.name.clone(), serde_json::json!({"want": want(s, x), "crew": on}))
    }).collect();
    serde_json::json!({"tiers": tiers, "bowyer": bowyer(s), "bows": {"yew_longbow": bow_target(s, YEW_LONGBOW), "magic_longbow": bow_target(s, MAGIC_LONGBOW)}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::army::Live;

    fn load() { let _ = fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")); }
    fn site(n: &str) -> &'static Site { fleet::sites().site(n).unwrap() }
    fn world(x: i32, z: i32) -> World {
        let mut w = World::default();
        w.me.pos = Some((x, z, 0));
        w.inv.slots = vec![None; 28];
        w.bank_seen = true;
        w
    }
    fn give(w: &mut World, obj: u16, n: u32) { let i = w.inv.slots.iter().position(|s| s.is_none()).unwrap(); w.inv.slots[i] = Some((obj, n)); }
    fn shared() -> Shared {
        let mut s = Shared::default();
        s.roster_path = std::env::temp_dir().join(format!("wood_roster_{}.json", std::process::id())).to_string_lossy().into_owned();
        s
    }
    fn woodcutter(s: &mut Shared, name: &str, site: &str, wc: u8, fletch: u8, coins: u32) {
        s.roster.push(Member { name: name.into(), job: Job::Woodcutter, stage: crate::army::stage::DONE, retired: false, site: Some(site.into()), anvil: None });
        s.live.insert(name.into(), Live { online: true, pos: Some((3200, 3230, 0)), inv: vec![(crate::ids::COINS, coins)], ..Default::default() });
        s.fleet.stats.insert(name.into(), ([wc, 1, 1, 1, 1, 1], [0; 6]));
        s.fleet.fletch.insert(name.into(), fletch);
    }
    fn site_of(s: &Shared, n: &str) -> String { s.roster.iter().find(|m| m.name == n).unwrap().site.clone().unwrap() }

    #[test]
    fn the_toll_tiers_are_crewed_banked_and_never_dealt() {
        load();
        for (n, log, lvl) in [("trees_maple", MAPLE_LOGS, 45), ("trees_yew", YEW_LOGS, 60), ("trees_magic", MAGIC_LOGS, 75)] {
            let x = site(n);
            assert_eq!((x.log, x.min, x.bank_load, x.crew.is_some()), (Some(log), lvl, true, true), "{n}");
            assert!(!x.locs.is_empty(), "{n}: reachable trees");
            assert_eq!(fleet::TIERS[fleet::wc_tier(x)].log, log, "{n}: its tier row");
        }
        assert!(site("trees_maple").locs.iter().all(|l| fleet::west_side(l[1])), "every maple is west");
        assert!(fleet::west_side(site("trees_maple").center[0]) && fleet::west_side(site("trees_magic").center[0]));
        assert!(site("trees_yew").fletch && !site("trees_maple").fletch && !site("trees_magic").fletch);
        // the dealt tiers keep their rows
        assert_eq!(fleet::wc_tier(site("trees_willow")), 2);
        // a WC 86 Woodcutter is dealt a dealt tier, never a crewed one
        let mut s = shared();
        woodcutter(&mut s, "Ada Hewer", "trees_willow", 86, 80, 500);
        fleet::assign_job(&mut s, "Ada Hewer");
        assert!(!crewed(Some(&site_of(&s, "Ada Hewer"))), "{}", site_of(&s, "Ada Hewer"));
    }

    #[test]
    fn crews_fill_from_the_house_yews_by_fletching_and_send_the_extra_back() {
        load();
        let mut s = shared();
        woodcutter(&mut s, "Ada Hewer", "trees_willow", 86, 70, 500);
        woodcutter(&mut s, "Bo Hewer", "trees_oak", 84, 80, 500);
        woodcutter(&mut s, "Cy Hewer", "trees_normal", 85, 60, 500);
        woodcutter(&mut s, "Dee Hewer", "trees_willow", 70, 79, 0);   // no fares: never sent west
        woodcutter(&mut s, "Eve Hewer", "trees_willow", 50, 60, 500);   // WC 50: maples only
        s.fleet.crews = [("trees_maple".to_string(), 1), ("trees_yew".to_string(), 1), ("trees_magic".to_string(), 1)].into_iter().collect();
        let mut moves = 0;
        crews(&mut s, &mut moves);
        assert_eq!(moves, 3);
        // the maples (first in the file) take the best Woodcutting off the oaks/willows: Ada (86)
        assert_eq!(site_of(&s, "Ada Hewer"), "trees_maple");
        // the yews take the best Fletching left: Bo (80); Dee has no fares but the yews are east
        assert_eq!(site_of(&s, "Bo Hewer"), "trees_yew");
        // the magic trees (WC 75, west): Cy (85), the shaft crew, is the only one left with the level and the fares
        assert_eq!(site_of(&s, "Cy Hewer"), "trees_magic");
        assert_eq!(site_of(&s, "Dee Hewer"), "trees_willow");
        assert_eq!(bowyer(&s).as_deref(), Some("Bo Hewer"));
        // at target: nothing moves
        let mut moves = 0;
        crews(&mut s, &mut moves);
        assert_eq!(moves, 0);
        // a target lowered: the crew member goes back to a dealt tier
        s.fleet.crews.insert("trees_maple".into(), 0);
        crews(&mut s, &mut moves);
        assert!(!crewed(Some(&site_of(&s, "Ada Hewer"))));
    }

    #[test]
    fn crews_take_only_the_house_and_never_the_steward() {
        load();
        let mut s = shared();
        woodcutter(&mut s, "Ada Hewer", "trees_willow", 86, 70, 500);
        woodcutter(&mut s, "Lena Reeve", "trees_willow", 86, 70, 500);
        let mut k = crate::kube_bots::KubeView::default();
        k.faction.insert("Ada Hewer".into(), "falador-charter".into());
        k.faction.insert("Lena Reeve".into(), HOUSE.into());
        s.kube = Some(k);
        assert_eq!(pick_with(&s, site("trees_maple"), &|n| n == "Lena Reeve"), None, "Ada is the Charter's, Lena the steward");
        assert_eq!(pick_with(&s, site("trees_maple"), &|_| false).as_deref(), Some("Lena Reeve"));
    }

    #[test]
    fn a_full_toll_load_is_fletched_if_yew_then_banked_never_dropped() {
        load();
        let rt = Routes::default();
        let sh = Arc::new(Mutex::new(shared()));
        let m = Member { name: "Ada Hewer".into(), job: Job::Woodcutter, stage: crate::army::stage::DONE, retired: false, site: Some("trees_maple".into()), anvil: None };
        // at the Seers' bank with 25 maples, an axe, a knife and coins
        let b = fleet::BANKS.iter().find(|b| fleet::west_side(b.1) && b.2 > 3450).copied().expect("the Seers' bank");
        let mut w = world(b.1, b.2 - 1);
        give(&mut w, 1359, 1); give(&mut w, fleet::KNIFE, 1); give(&mut w, crate::ids::COINS, 400);
        for _ in 0..25 { give(&mut w, MAPLE_LOGS, 1); }
        w.stats.insert(fleet::STAT_FLETCHING, (0, 80));
        let mut rot = fleet::Rot::default();
        let v = toll_step(&m, &w, &rt, &mut rot, site("trees_maple"), &sh).unwrap();
        match v.as_slice() {
            [Action::BankOps { ops, .. }] => assert_eq!(ops, &vec![BankOp::DepositAll(MAPLE_LOGS)], "the maples only: never the coins, axe or knife"),
            v => panic!("{v:?}"),
        }
        // the yews: fletched first (Fletching 80: longbows), and the bows banked
        let mut w = world(3087, 3471);
        give(&mut w, 1359, 1); give(&mut w, fleet::KNIFE, 1); give(&mut w, crate::ids::COINS, 400);
        for _ in 0..25 { give(&mut w, YEW_LOGS, 1); }
        w.stats.insert(fleet::STAT_FLETCHING, (0, 80));
        let v = toll_step(&m, &w, &rt, &mut rot, site("trees_yew"), &sh).unwrap();
        assert!(matches!(v.as_slice(), [Action::Fletch { log: YEW_LOGS, .. }]), "{v:?}");
        // the maple tier never fletches its logs
        let mut w2 = world(b.1, b.2 - 1);
        give(&mut w2, fleet::KNIFE, 1);
        for _ in 0..27 { give(&mut w2, MAPLE_LOGS, 1); }
        w2.stats.insert(fleet::STAT_FLETCHING, (0, 80));
        assert!(fleet::fletch_action(&w2, site("trees_maple")).is_none());
    }

    #[test]
    fn an_eastern_crew_member_takes_the_boats_to_a_western_tier() {
        load();
        let w = world(2944, 3354);   // Falador, inside the mountain guard's box
        let v = approach(&w, site("trees_maple")).unwrap();
        assert!(matches!(v.as_slice(), [Action::Travel(g)] if fleet::west_side(g.center().1)), "{v:?}");
        assert!(approach(&world(2725, 3480), site("trees_maple")).is_none(), "on its side: gather on");
        assert!(approach(&w, site("trees_yew")).is_none(), "the yews are centred east");
    }

    fn bowyer_world(fletch: u8, craft: u8) -> World {
        let mut w = world(3200, 3230);
        give(&mut w, 1359, 1); give(&mut w, fleet::KNIFE, 1); give(&mut w, crate::ids::COINS, 400);
        w.stats.insert(fleet::STAT_FLETCHING, (0, fletch));
        w.stats.insert(STAT_CRAFTING, (0, craft));
        w
    }
    fn label(w: &World) -> String { bowyer_step(w, &Routes::default(), (1, 1)).map(|(l, _)| l).unwrap_or_default() }

    #[test]
    fn the_bowyer_trains_crafting_on_wool_then_spins_flax() {
        use crate::quest::sheep::{SHEARS, SHEEP, WOOL, BALL};
        // Crafting 4, no shears: the general store
        let w = bowyer_world(80, 4);
        let v = bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap();
        assert!(matches!(v.as_slice(), [Action::Travel(_)]), "{v:?}");
        let mut w = bowyer_world(80, 4); w.me.pos = Some((3210, 3246, 0));
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::Shop { buy: Some((SHEARS, 2)), .. }]));
        // shears, at the sheep: shear
        give(&mut w, SHEARS, 1); w.me.pos = Some((3201, 3265, 0));
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::UseOnNpc { ntype: SHEEP, obj: SHEARS, .. }]));
        assert_eq!(label(&w), "Crafting 4/10 on wool");
        // a full pack of wool: to the castle wheel, then spin
        while w.free_slots() > 0 { give(&mut w, WOOL, 1); }
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::Travel(_)]));
        w.me.pos = Some((3209, 3213, 1));
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::UseOnLoc { obj: WOOL, .. }]));
        // balls of wool are dropped
        for s in w.inv.slots.iter_mut() { if matches!(s, Some((WOOL, _))) { *s = Some((BALL, 1)); } }
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::Drop { keep }] if !keep.contains(&BALL) && keep.contains(&SHEARS)));
        // Crafting 10: flax at Taverley, 2 for the two bows, then the Falador wheel
        let mut w = bowyer_world(85, 10); w.me.pos = Some((2889, 3426, 0));
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::OpLoc { op: 2, id: FLAX_LOC, .. }]));
        assert_eq!(label(&w), "2 bowstrings from flax");
        give(&mut w, FLAX, 1); give(&mut w, FLAX, 1);
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::Travel(_)]));
        w.me.pos = Some((2981, 3315, 0));
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::UseOnLoc { obj: FLAX, .. }]));
    }

    #[test]
    fn the_bowyer_fletches_strings_and_banks_one_yew_longbow_then_waits_for_85() {
        let mut w = bowyer_world(80, 10);
        give(&mut w, BOW_STRING, 1); give(&mut w, BOW_STRING, 1);
        // a yew log in hand: fletch it (Fletching 80: the longbow)
        give(&mut w, YEW_LOGS, 1);
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::Fletch { log: YEW_LOGS, .. }]));
        // the unstrung longbow: string it
        for s in w.inv.slots.iter_mut() { if matches!(s, Some((YEW_LOGS, _))) { *s = Some((UNSTRUNG_YEW_LONGBOW, 1)); } }
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::UseOnHeld { obj: BOW_STRING, onto: UNSTRUNG_YEW_LONGBOW, .. }]));
        // strung: banked (no bank reachable on an empty route table: None, the crew's own work goes on)
        for s in w.inv.slots.iter_mut() { if matches!(s, Some((UNSTRUNG_YEW_LONGBOW, _))) { *s = Some((YEW_LONGBOW, 1)); } }
        let b = fleet::BANKS[3]; w.me.pos = Some((b.1, b.2, 0));
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::BankOps { ops, .. }] if ops == &vec![BankOp::DepositAll(YEW_LONGBOW)]));
        // banked: no yew bow due, and Fletching 80 is under the magic longbow's 85: nothing for the Bowyer
        w.inv.slots.iter_mut().for_each(|s| if matches!(s, Some((YEW_LONGBOW, _))) { *s = None; });
        w.bank.slots = vec![Some((YEW_LONGBOW, 1))];
        assert!(bowyer_step(&w, &Routes::default(), (1, 1)).is_none());
        // at 85: a magic log to cut (the caller gathers it), then fletched
        w.stats.insert(fleet::STAT_FLETCHING, (0, 85));
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)), Some((_, None))));
        give(&mut w, MAGIC_LOGS, 1);
        assert!(matches!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().1.unwrap().as_slice(), [Action::Fletch { log: MAGIC_LOGS, .. }]));
    }

    #[test]
    fn the_bow_target_comes_from_control() {
        let mut s = shared();
        assert_eq!((bow_target(&s, YEW_LONGBOW), bow_target(&s, MAGIC_LONGBOW)), (1, 1));
        s.fleet.bows.insert("yew_longbow".into(), 0);
        assert_eq!(bow_target(&s, YEW_LONGBOW), 0);
        let w = { let mut w = bowyer_world(80, 10); w.bank.slots = vec![]; w };
        assert!(bowyer_step(&w, &Routes::default(), (0, 1)).is_none(), "no yew bow wanted, 80 under 85");
    }
}
