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
const SPINNING_WHEEL_LOC: u16 = 2644;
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

/// The Bowyer: the fletching crew's member with the best Fletching (at least the yew longbow's 70), **and it stays the same one**:
/// a second yew crew member with a higher Fletching (Zed Delver 84 over Rhea Hewer 83, 2026-12-03, right after her yew keystone)
/// took the role while Rhea held the funnel's 2,000 log notes, her bowstrings and her Crafting 10. The name is kept on the volume
/// (`.tui/bowyer.json`) while it is still on the crew and fletches 70+; in a test (no kube view) nothing is kept.
const BOWYER_PATH: &str = ".tui/bowyer.json";
static BOWYER: Mutex<Option<String>> = Mutex::new(None);
pub fn bowyer(s: &Shared) -> Option<String> {
    let site = fleet::try_sites()?.sites.iter().find(|x| x.crew.is_some() && x.fletch)?;
    let crew: Vec<&Member> = s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired && m.site.as_deref() == Some(site.name.as_str()) && fletch_of(s, &m.name) >= STRING_YEW_AT).collect();
    let best = crew.iter().max_by_key(|m| (fletch_of(s, &m.name), std::cmp::Reverse(m.name.clone()))).map(|m| m.name.clone());
    if s.kube.is_none() { return best; }
    let mut kept = BOWYER.lock();
    if kept.is_none() { *kept = std::fs::read_to_string(BOWYER_PATH).ok().and_then(|t| serde_json::from_str::<String>(&t).ok()); }
    if let Some(k) = kept.as_ref().filter(|k| crew.iter().any(|m| &m.name == *k)) { return Some(k.clone()); }
    if let Some(b) = &best { let _ = std::fs::write(BOWYER_PATH, serde_json::to_string(b).unwrap_or_default()); }
    *kept = best.clone();
    best
}

/// The strung bows the Bowyer keeps in its bank (control fleet.bows: {"yew_longbow": n, "magic_longbow": n}; the keystones'
/// 1 each when absent). Once the steward has delivered one it makes the next, so its bank ends holding the target.
pub fn bow_target(s: &Shared, bow: u16) -> u32 {
    let name = if bow == YEW_LONGBOW { "yew_longbow" } else { "magic_longbow" };
    s.fleet.bows.get(name).copied().unwrap_or(if made(name) { 0 } else { 1 })
}

/// A keystone bow the Bowyer has strung and banked once, remembered on the volume (a deploy forgets memory; 2026-12-02): the
/// steward delivers it, the bank then reads 0 again, and without this the Bowyer would make a second one for nothing.
const MADE_PATH: &str = ".tui/bowyer-made.json";
fn made(bow: &str) -> bool { std::fs::read_to_string(MADE_PATH).ok().and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok()).is_some_and(|v| v.iter().any(|b| b == bow)) }
fn mark_made(bow: &str) {
    let mut v: Vec<String> = std::fs::read_to_string(MADE_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if !v.iter().any(|b| b == bow) { v.push(bow.to_string()); let _ = std::fs::write(MADE_PATH, serde_json::to_string(&v).unwrap_or_default()); }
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
    if !strung.is_empty() {
        for (o, n) in [(YEW_LONGBOW, "yew_longbow"), (MAGIC_LONGBOW, "magic_longbow")] { if w.has(o) { mark_made(n); } }
        return Some(("banking the strung longbow".into(), Some(at_bank(w, rt, strung)?)));
    }
    let need_yew = fl >= STRING_YEW_AT && have(w, YEW_LONGBOW) < yew_want;
    let need_magic = fl >= STRING_MAGIC_AT && have(w, MAGIC_LONGBOW) < magic_want;
    // 2b. the funnel: Fletching under 85 with the magic longbow still wanted, and the yew keystone out of the way
    if !need_yew && fl < STRING_MAGIC_AT && have(w, MAGIC_LONGBOW) < magic_want {
        if let Some((l, v)) = funnel_step(w) { return Some((l, Some(v))); }
    }
    if !need_yew && !need_magic { return None; }
    // 3. the bowstrings: made (string_step), or out of the bank. Both are made on the one flax trip (the magic longbow's
    //    comes due at 85, a flax trip from the west of the mountain, so it is spun now, while the Bowyer is east)
    let strings = need_yew as u32 + (have(w, MAGIC_LONGBOW) < magic_want) as u32;
    if have(w, BOW_STRING) < strings { return string_step(w, rt, strings - have(w, BOW_STRING)).map(|(s, v)| (s, Some(v))); }
    if !w.has(BOW_STRING) {
        return Some(("taking the bowstrings out of the bank".into(), Some(at_bank(w, rt, vec![BankOp::WithdrawN { obj: BOW_STRING, n: strings }])?)));
    }
    // 4a. an unstrung yew longbow already in the bank (older work: 714 at 2026-12-02): string it, no log to cut
    if need_yew && !w.has(UNSTRUNG_YEW_LONGBOW) && w.bank.count(UNSTRUNG_YEW_LONGBOW) > 0 {
        return Some(("taking an unstrung yew longbow out of the bank".into(), Some(at_bank(w, rt, vec![BankOp::WithdrawN { obj: UNSTRUNG_YEW_LONGBOW, n: 1 }])?)));
    }
    // 4b. a magic log out of the bank (the funnel's reserve: FUNNEL_KEEP), else it cuts one
    if need_magic && !need_yew && !w.has(MAGIC_LOGS) && !w.has(UNSTRUNG_MAGIC_LONGBOW) && w.bank.count(MAGIC_LOGS) > 0 {
        return Some(("taking a magic log out of the bank".into(), Some(at_bank(w, rt, vec![BankOp::WithdrawN { obj: MAGIC_LOGS, n: 1 }])?)));
    }
    // 4. the unstrung bow from a held log (a yew from the crew's own trees; a magic log it cut itself, one at a time)
    if !w.has(fleet::KNIFE) { return None; }
    for (log, due) in [(YEW_LOGS, need_yew), (MAGIC_LOGS, need_magic)] {
        if !due || !w.has(log) { continue; }
        let (menu, button) = fleet::fletch_pick(log, fl)?;
        return Some((format!("fletching a {} longbow", if log == YEW_LOGS { "yew" } else { "magic" }), Some(vec![Action::Fletch { knife: fleet::KNIFE, log, menu, button, timeout: 20 + 2 * w.inv.count(log) as u64 }])));
    }
    if need_magic && !need_yew { return Some(("cutting a magic log for the magic longbow".into(), None)); }
    None
}

/// The funnel's station: Seers' bank (fleet BANKS, chatmarket BANK_NAMES "seers"), where the magic and maple crews bank and the
/// steward's hand-overs (steward.py fletch_moves) bring the log stacks as notes. Fletching needs no station but a bank: the
/// Bowyer stands at the booth and cycles bank (deposit the bows, take the next load), fletch the whole pack, bank.
pub const FUNNEL_BANK: usize = 8;
/// the magic logs the funnel leaves for the magic longbow itself and a spare
pub const FUNNEL_KEEP: u32 = 5;
/// what the pack holds besides the logs: the knife and the coins (the boat fares); everything else goes to the bank
const FUNNEL_PACK: u32 = 26;

/// The funnel log kinds, best Fletching xp per log first (content skill_fletching cut_logs.dbrow, 2 ticks a log for all):
/// the magic shortbow at 80 (83.3 xp), the yew longbow at 70 (75), the maple longbow at 55 (58.3).
fn funnel_kinds(fl: u8) -> impl Iterator<Item = u16> { [(MAGIC_LOGS, 80), (YEW_LOGS, 70), (MAPLE_LOGS, 55)].into_iter().filter(move |(_, l)| fl >= *l).map(|(o, _)| o) }

/// logs usable by the funnel: the bank, the notes held and the pack (the magic ones less the keystone's reserve)
fn funnel_stock(w: &World, log: u16) -> u32 {
    let n = w.bank.count(log) + w.inv.count(log) + w.inv.count(log + 1);
    if log == MAGIC_LOGS { n.saturating_sub(FUNNEL_KEEP) } else { n }
}

/// The funnel's next step for the Bowyer, from the pack and the bank as last seen (a restart picks up where it was): None when
/// there is nothing to fletch (no knife, no logs anywhere: the crew's own work goes on, and a hand-over to us brings the logs).
pub fn funnel_step(w: &World) -> Option<(String, Vec<Action>)> {
    if !w.has(fleet::KNIFE) { return None; }
    let fl = w.level(fleet::STAT_FLETCHING);
    let b = fleet::BANKS[FUNNEL_BANK];
    // logs in the pack: fletch them all (one Make X)
    if let Some((log, n)) = funnel_kinds(fl).map(|l| (l, w.inv.count(l))).filter(|(_, n)| *n > 0).max_by_key(|(_, n)| *n) {
        let (menu, button) = fleet::fletch_pick(log, fl)?;
        return Some((format!("funnel: fletching {n} {} logs", log_name(log)), vec![Action::Fletch { knife: fleet::KNIFE, log, menu, button, timeout: 20 + 2 * n as u64 }]));
    }
    // no logs held: the bank (deposit the bows and notes, take the next load), after the walk to the booth
    let Some(log) = funnel_kinds(fl).find(|l| funnel_stock(w, *l) > 0) else {
        // starved: wait at the booth for the next hand-over; away from it the crew's own work goes on
        return (w.dist(b.1, b.2) <= 5).then(|| ("funnel: waiting for logs".to_string(), vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }]));
    };
    if w.dist(b.1, b.2) > 3 || w.pos().is_some_and(|p| p.2 != 0) { return Some(("funnel: to the bank".into(), vec![Action::Travel(Goal::near(0, b.1, b.2, 2))])); }
    let mut ops: Vec<BankOp> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != fleet::KNIFE && *o != crate::ids::COINS).collect::<std::collections::BTreeSet<_>>().into_iter().map(BankOp::DepositAll).collect();
    ops.push(BankOp::WithdrawN { obj: log, n: funnel_stock(w, log).min(FUNNEL_PACK) });
    Some((format!("funnel: banking and taking {} logs", log_name(log)), vec![Action::BankOps { booth: b, ops, timeout: 60 }]))
}
fn log_name(log: u16) -> &'static str { match log { MAGIC_LOGS => "magic", YEW_LOGS => "yew", _ => "maple" } }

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
        if let Some(goal) = wheel_goal(w, l, x, z) { return Some((label, vec![Action::Travel(goal)])); }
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

/// The way to the Falador wheel, or None when we can operate it from here. The wheel has `forceapproach=south` turned by its
/// rotation (3 here: the EAST tile), so 2981,3315 north of it never worked (46 timeouts, 2026-12-02): the engine's reach
/// rule from the map data, else the east tile.
fn wheel_goal(w: &World, l: u8, x: i32, z: i32) -> Option<Goal> {
    let (px, pz, pl) = w.pos()?;
    match crate::webwalk::graph().and_then(|g| g.loc_goal(SPINNING_WHEEL_LOC, l, x, z).map(|goal| (g, goal))) {
        Some((g, goal)) => (!goal.reached(g, pl, px, pz)).then_some(goal),
        None => (pl != l || (px, pz) != (x + 1, z)).then(|| Goal::near(l, x + 1, z, 0)),
    }
}

/// status JSON (`fleet.wood`): each crewed tier's target and crew, and the Bowyer
pub fn status(s: &Shared) -> serde_json::Value {
    let Some(all) = fleet::try_sites() else { return serde_json::Value::Null };
    let tiers: serde_json::Map<String, serde_json::Value> = all.sites.iter().filter(|x| x.crew.is_some()).map(|x| {
        let on: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Woodcutter && !m.retired && m.site.as_deref() == Some(x.name.as_str())).map(|m| m.name.as_str()).collect();
        (x.name.clone(), serde_json::json!({"want": want(s, x), "crew": on}))
    }).collect();
    // the funnel's view for the steward (steward.py fletch_moves): the Bowyer's Fletching and the logs its bank shows (None: not seen yet)
    let funnel = bowyer(s).map(|who| {
        let bank = s.live.get(&who).and_then(|l| l.bank.clone());
        serde_json::json!({"who": who, "fletch": fletch_of(s, &who), "bank_magic": bank.as_ref().map(|b| b.get("magic_logs").copied().unwrap_or(0)), "bank_maple": bank.as_ref().map(|b| b.get("maple_logs").copied().unwrap_or(0))})
    });
    serde_json::json!({"tiers": tiers, "bowyer": bowyer(s), "funnel": funnel, "bows": {"yew_longbow": bow_target(s, YEW_LONGBOW), "magic_longbow": bow_target(s, MAGIC_LONGBOW)}})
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
        w.me.pos = Some((2982, 3314, 0));   // the east tile: forceapproach south turned by rotation 3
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
    fn the_funnel_cycles_bank_fletch_bank_at_seers_best_xp_first() {
        let b = fleet::BANKS[FUNNEL_BANK];
        let mut w = bowyer_world(83, 10); w.me.pos = Some((b.1, b.2 + 1, 0));
        w.bank.slots = vec![Some((YEW_LONGBOW, 1)), Some((MAGIC_LOGS, 1000)), Some((MAPLE_LOGS, 5000))];
        w.stats.insert(fleet::STAT_FLETCHING, (0, 83));
        w.inv.slots = vec![None; 28]; give(&mut w, fleet::KNIFE, 1); give(&mut w, crate::ids::COINS, 400);
        let step = |w: &World| funnel_step(w).unwrap();
        // empty pack: take the best log (magic shortbow 83.3 xp at 80), a full pack less the knife, coins and the axe's slot
        let (l, v) = step(&w);
        assert!(l.contains("magic"), "{l}");
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if ops.last() == Some(&BankOp::WithdrawN { obj: MAGIC_LOGS, n: FUNNEL_PACK })), "{v:?}");
        // the loaded pack: one Make X for all of it, a timeout that outlasts 26 logs at 2 ticks
        for _ in 0..FUNNEL_PACK { give(&mut w, MAGIC_LOGS, 1); }
        let (_, v) = step(&w);
        assert!(matches!(v.as_slice(), [Action::Fletch { log: MAGIC_LOGS, timeout, .. }] if *timeout >= 20 + 2 * 26), "{v:?}");
        // the bows (and junk) go back in the same visit as the next load: deposit first, withdraw last
        for s in w.inv.slots.iter_mut() { if matches!(s, Some((MAGIC_LOGS, _))) { *s = Some((72, 1)); } }
        let i = w.inv.slots.iter().rposition(|s| matches!(s, Some((72, _)))).unwrap(); w.inv.slots[i] = Some((MAGIC_LOGS + 1, 900));   // a hand-over's notes
        let (_, v) = step(&w);
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if ops.contains(&BankOp::DepositAll(72)) && ops.contains(&BankOp::DepositAll(MAGIC_LOGS + 1)) && !ops.contains(&BankOp::DepositAll(fleet::KNIFE)) && ops.last() == Some(&BankOp::WithdrawN { obj: MAGIC_LOGS, n: FUNNEL_PACK })), "{v:?}");
        // the magic longbow's reserve is never fletched: 5 left, then yews, then maples
        w.bank.slots = vec![Some((MAGIC_LOGS, FUNNEL_KEEP)), Some((MAPLE_LOGS, 5000))]; w.inv.slots = vec![None; 28]; give(&mut w, fleet::KNIFE, 1);
        assert!(step(&w).0.contains("maple"));
        // Fletching 70-79: no magic shortbow yet
        w.stats.insert(fleet::STAT_FLETCHING, (0, 75)); w.bank.slots = vec![Some((MAGIC_LOGS, 900)), Some((YEW_LOGS, 90))];
        assert!(step(&w).0.contains("yew"));
        // starved at the booth: wait there; away from it the crew's own work goes on
        w.bank.slots = vec![Some((MAGIC_LOGS, FUNNEL_KEEP))];
        assert!(matches!(step(&w).1.as_slice(), [Action::Wait { .. }]));
        w.me.pos = Some((2889, 3426, 0));
        assert!(funnel_step(&w).is_none());
        // far from the booth with logs banked: walk to Seers'
        w.bank.slots = vec![Some((MAGIC_LOGS, 900))]; w.stats.insert(fleet::STAT_FLETCHING, (0, 83));
        assert!(matches!(step(&w).1.as_slice(), [Action::Travel(_)]));
    }

    #[test]
    fn the_bowyer_runs_the_funnel_after_the_yew_keystone_and_strings_both_bows_on_one_flax_trip() {
        let b = fleet::BANKS[FUNNEL_BANK];
        let mut w = bowyer_world(83, 10); w.me.pos = Some((b.1, b.2 + 1, 0));
        w.bank.slots = vec![Some((YEW_LONGBOW, 1)), Some((MAGIC_LOGS, 1000))];
        let (l, _) = bowyer_step(&w, &Routes::default(), (1, 1)).unwrap();
        assert!(l.starts_with("funnel"), "{l}");
        // the yew keystone first (the bank holds none): both bowstrings spun on the one flax trip
        w.bank.slots = vec![Some((MAGIC_LOGS, 1000)), Some((UNSTRUNG_YEW_LONGBOW, 5))];
        let (l, _) = bowyer_step(&w, &Routes::default(), (1, 1)).unwrap();
        assert_eq!(l, "2 bowstrings from flax");
        // strings in hand: an unstrung yew longbow out of the bank, no log to cut
        give(&mut w, BOW_STRING, 1); give(&mut w, BOW_STRING, 1);
        w.me.pos = Some((b.1, b.2 + 1, 0));
        let (l, v) = bowyer_step(&w, &Routes::default(), (1, 1)).unwrap();
        assert_eq!(l, "taking an unstrung yew longbow out of the bank", "{v:?}");
        // at 85 the funnel is over: a magic log from the bank for the keystone, fletched, strung
        let mut w = bowyer_world(85, 10); w.me.pos = Some((b.1, b.2 + 1, 0));
        w.bank.slots = vec![Some((YEW_LONGBOW, 1)), Some((MAGIC_LOGS, 1000)), Some((BOW_STRING, 1))];
        give(&mut w, BOW_STRING, 1);
        assert_eq!(bowyer_step(&w, &Routes::default(), (1, 1)).unwrap().0, "taking a magic log out of the bank");
        give(&mut w, MAGIC_LOGS, 1); give(&mut w, BOW_STRING, 1);
        let (l, v) = bowyer_step(&w, &Routes::default(), (1, 1)).unwrap();
        assert!(l.contains("fletching a magic longbow") && matches!(v.unwrap().as_slice(), [Action::Fletch { log: MAGIC_LOGS, .. }]));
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
