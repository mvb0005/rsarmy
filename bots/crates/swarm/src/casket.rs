//! The casket Fishers (autonomy iteration 14, docs/AUTONOMY.md): the Altar's keystone `cosmic_talisman` (abyss/Altar, `ask_only` to the Charter).
//!
//! - **Content** (skill_fishing/scripts/fishing_spots/memberfish.rs2): the Big Net (op1 `Net`, Fishing 16) at a `memberfish` spot rolls
//!   `fish_roll_big_net` once per 6 ticks (`%action_delay` +5, the roll when it equals the clock, then the +5 again next tick), and every roll
//!   is `stat_random(fishing, 1, 2)` for a **casket**: `floor(1*(99-L)/98) + floor(2*(L-1)/98) + 1` of 256 (engine PlayerOps STAT_RANDOM) = 1 at L 16-49 (0.39 %), 2 at L 50-98
//!   (0.78 %), 3 at 99: the Fishers over 50 (the guild's 68+, which `pick` prefers) roll twice as many caskets.
//!   Opening one (`opheld1,casket`): `random(128)` < 124 and >= 116 is the **cosmic talisman**, 8/128 = 1/16 (the rest: coins, uncut sapphire,
//!   emerald, ruby, diamond, half keys). The item is added *before* the `~objbox` (p_pausebutton), so a click that closes the box loses nothing.
//!   Model at L 50+: 1,000 rolls/h = 7.8 caskets/h = 0.49 talismans/h a Fisher (measure it: status `casket`, the CASKET events).
//! - **Where**: Catherby (`fish_casket_catherby`: the `0_44_53_memberfish` spots 2836-2860,3423-3431, Harry's shop 2834,3445 sells the Big
//!   Net at stock slot 5, the booths 2807-2811,3442 are 30 tiles west). A crewed site (`crew`: never dealt by best_site, never a fish_upgrade
//!   target), like the wood tiers: `crews` fills it to its target from the Charter's online Fishers, `step` runs the rest.
//! - **Target**: control `fleet.crews`, else the Charter's open order for the site (steward.py CASKET_ORDER, bots = the shortfall in
//!   talismans x `PER_TALISMAN`), else the site's own `crew`.
//! - **Per Fisher**: the net from Harry's (fleet::retool, the site's own shop), cast; a held casket is opened at once (one `OpHeld` each; the
//!   modal an `objbox` leaves is resumed by exec); a talisman is banked at the Catherby booth (the planner reads Bot status `bank`, a pack
//!   alone doesn't count), where the steward finds it: a Fisher holding `cosmic_talisman` is a `caskets` pen holder (steward.py
//!   `loot_holders`), so the talisman is the Altar's and goes to the Architect through the Altar's own hand-over. Everything else the nets
//!   catch (boots, gloves, seaweed, mackerel, cod, oysters, the casket's gems) is dropped when the pack fills (fleet Full::Drop).
use crate::army::{Job, Member, Shared};
use crate::exec::{Action, BankOp, Cond};
use crate::fleet::{self, Routes, Site};
use crate::world::{Region, World};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub const CASKET: u16 = 405;
pub const COSMIC_TALISMAN: u16 = 1454;
pub const BIG_NET: u16 = 305;
/// the Charter's Fishers fish the caskets (steward.py CASKET_ORDER: the order is the Charter's, the talisman the Altar's)
pub const HOUSE: &str = "falador-charter";
/// caskets opened per plan (one think); the rest on the next
const OPEN_MAX: u32 = 8;

/// caskets opened and talismans banked since the pod started (status `casket`, the rate the report reads)
static OPENED: AtomicU64 = AtomicU64::new(0);
static BANKED: AtomicU64 = AtomicU64::new(0);
/// per bot: the `You catch a casket.` count already logged
static SEEN: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

fn is_casket_site(site: &Site) -> bool { site.kind == "fish" && site.crew.is_some() && site.tool == Some(BIG_NET) }
fn online(s: &Shared, name: &str) -> bool { s.live.get(name).is_some_and(|l| l.online) }
fn of_house(s: &Shared, name: &str) -> bool { s.kube.as_ref().is_none_or(|k| k.faction.get(name).is_some_and(|f| f == HOUSE)) }
fn on_crewed(s: &Shared, m: &Member) -> bool { m.site.as_deref().and_then(|n| fleet::sites().site(n)).is_some_and(|x| x.crew.is_some()) }

/// A casket tier's target: control fleet.crews, else the Charter's open order for it, else the site's own `crew`
pub fn want(s: &Shared, site: &Site) -> usize {
    s.fleet.crews.get(&site.name).copied().or_else(|| fleet::order_bots_for(HOUSE, &site.name)).unwrap_or(site.crew.unwrap_or(0))
}

/// The next crew member: an online Fisher of the house that can fish the net (Fishing 16), is not the steward, an Oath member or already on a
/// crew, and can reach the site (fleet::can_cross_to: the boats' fares). The ones on the site's side of the mountain first (the guild's
/// Fishers walk it), the best Fishing, then by name.
pub fn pick(s: &Shared, site: &Site) -> Option<String> {
    let west = |x: i32| x < 2970;
    s.roster.iter()
        .filter(|m| m.job == Job::Fisher && !m.retired && online(s, &m.name) && !on_crewed(s, m) && of_house(s, &m.name)
            && !crate::toll::is_steward(&m.name) && !crate::oath::member(s, &m.name) && fleet::skill_level(s, &m.name, "fish") >= site.min && fleet::can_cross_to(s, &m.name, site))
        .min_by_key(|m| {
            let l = s.live.get(&m.name);
            let side = l.and_then(|l| l.pos).is_some_and(|p| west(p.0) == west(site.center[0]));
            // a pack with room and the net's price in hand: the guild's Fishers walk in with 27 raw lobsters, and retool banked them at the
            // nearest FLEET bank, Yanille's, 320 tiles of hostile npcs away (Gus Fisher hp 5, Ivo Potter stuck there, 2026-12-03)
            let items = l.map_or(28, |l| l.inv.iter().filter(|(o, _)| !fleet::KEEP.contains(o)).count());
            let coins: u32 = l.map_or(0, |l| l.inv.iter().filter(|(o, _)| *o == crate::ids::COINS).map(|(_, n)| *n).sum());
            (!side, items > 12, coins < site.tool_price, std::cmp::Reverse(fleet::skill_level(s, &m.name, "fish")), items, m.name.clone())
        }).map(|m| m.name.clone())
}

/// Every rebalance (fleet::rebalance), within its move budget: each casket tier toward its target, one move per tier per pass. Over target:
/// the lowest Fishing goes back to site work.
pub fn crews(s: &mut Shared, moves: &mut usize) {
    let Some(all) = fleet::try_sites() else { return };
    for site in all.sites.iter().filter(|x| is_casket_site(x)) {
        if *moves >= 4 { return; }
        let target = want(s, site);
        let on: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Fisher && !m.retired && m.site.as_deref() == Some(site.name.as_str())).map(|m| m.name.clone()).collect();
        if on.len() > target {
            let Some(n) = on.iter().min_by_key(|n| (fleet::skill_level(s, n, "fish"), (*n).clone())).cloned() else { continue };
            s.event(format!("CASKET {n}: {} crew over target ({} of {target}) → site work", site.name, on.len()));
            fleet::assign_job(s, &n); *moves += 1;
            continue;
        }
        if on.len() == target { continue; }
        let Some(n) = pick(s, site) else { continue };
        let (cur, lvl) = (s.roster.iter().find(|m| m.name == n).and_then(|m| m.site.clone()).unwrap_or_default(), fleet::skill_level(s, &n, "fish"));
        if let Some(m) = fleet::member_mut(s, &n) { m.site = Some(site.name.clone()); }
        s.event(format!("CASKET {n}: {cur} → {} crew ({} of {target}; Fishing {lvl})", site.name, on.len() + 1));
        s.save_roster(); *moves += 1;
    }
}

/// The ops of the pack's talismans: banked, so the planner sees them (Bot status `bank`)
pub fn bank_ops(w: &World) -> Vec<BankOp> { if w.inv.count(COSMIC_TALISMAN) > 0 { vec![BankOp::DepositAll(COSMIC_TALISMAN)] } else { vec![] } }

/// Before retool: a crew member without the net whose pack is nearly full drops its catch. retool would bank the pack at the nearest fleet
/// bank, and for a guild Fisher that is Yanille's (the guild booth is no fleet BANKS entry): a 320-tile walk it should not make.
pub fn prep(w: &World, site: &Site) -> Option<Vec<Action>> {
    if !is_casket_site(site) || w.region() != Region::Surface || crate::army::in_trade(w) { return None; }
    (w.inv.count(BIG_NET) == 0 && w.free_slots() < 4 && w.inv.slots.iter().flatten().any(|(o, _)| !fleet::KEEP.contains(o))).then(|| vec![Action::Drop { keep: fleet::KEEP.to_vec() }])
}

/// A casket Fisher's own step, ahead of the gather loop (fleet::plan, after retool so the net is in the pack). None: fish on.
/// 1. a held casket is opened (one OpHeld each, up to OPEN_MAX);
/// 2. a held talisman goes to the site's bank booth.
pub fn step(m: &Member, w: &World, rt: &Routes, site: &Site, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    if !is_casket_site(site) || w.region() != Region::Surface || crate::army::in_trade(w) { return None; }
    let n = w.inv.count(CASKET);
    // caught (the game message) vs held vs opened: where do the caskets go? (2026-12-03: ~1,600 rolls, no casket in any pack snapshot)
    let fresh = {
        let mut seen = SEEN.lock();
        let i = seen.iter().position(|(k, _)| *k == m.name).unwrap_or_else(|| { seen.push((m.name.clone(), w.caskets_caught)); seen.len() - 1 });
        let d = w.caskets_caught.saturating_sub(seen[i].1);
        seen[i].1 = w.caskets_caught;
        d
    };
    if fresh > 0 {
        sh.lock().event(format!("CASKET {}: caught {fresh} (total {}; held {n}, free {}, Fishing {})", m.name, w.caskets_caught, w.free_slots(), w.level(crate::fleet::STAT_FISHING)));
    }
    if n > 0 {
        let k = n.min(OPEN_MAX);
        OPENED.fetch_add(k as u64, Ordering::Relaxed);
        { let mut g = sh.lock(); g.live.entry(m.name.clone()).or_default().state = format!("opening {k} casket(s)"); g.event(format!("CASKET {}: opening {k} (Fishing {})", m.name, w.level(crate::fleet::STAT_FISHING))); }
        return Some((0..k).map(|i| Action::OpHeld { obj: CASKET, until: Cond::CountBelow(CASKET, n - i), timeout: 15 }).collect());
    }
    let ops = bank_ops(w);
    if !ops.is_empty() {
        let [id, bx, bz] = site.bank?;
        let v = fleet::go(rt, w, (bx, bz - 2), &[], 2)?;
        if !v.is_empty() { return Some(v); }
        BANKED.fetch_add(w.inv.count(COSMIC_TALISMAN) as u64, Ordering::Relaxed);
        sh.lock().event(format!("CASKET {}: a cosmic talisman to the {} bank", m.name, site.name));
        return Some(vec![Action::BankOps { booth: (id as u16, bx, bz), ops, timeout: 60 }]);
    }
    // a full pack of the nets' junk (boots, gloves, seaweed, mackerel, oysters, the casket's gems): dropped, never taken to a fish desk
    if w.free_slots() == 0 { return Some(vec![Action::Drop { keep: fleet::KEEP.to_vec() }]); }
    None
}

/// Bot-pod status `casket`: the crew by site and the counters the report reads (opened / banked since this pod started)
pub fn status(s: &Shared) -> serde_json::Value {
    let Some(all) = fleet::try_sites() else { return serde_json::Value::Null };
    let crews: serde_json::Map<String, serde_json::Value> = all.sites.iter().filter(|x| is_casket_site(x)).map(|x| {
        let on: Vec<&str> = s.roster.iter().filter(|m| m.job == Job::Fisher && !m.retired && m.site.as_deref() == Some(x.name.as_str())).map(|m| m.name.as_str()).collect();
        (x.name.clone(), serde_json::json!({ "want": want(s, x), "on": on }))
    }).collect();
    serde_json::json!({ "crews": crews, "opened": OPENED.load(Ordering::Relaxed), "banked": BANKED.load(Ordering::Relaxed) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_match_the_content_pack() {
        let pack = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../server/content/pack/obj.pack")).unwrap_or_default();
        if pack.is_empty() { return; }
        for (id, name) in [(CASKET, "casket"), (COSMIC_TALISMAN, "cosmic_talisman"), (BIG_NET, "big_net")] {
            assert!(pack.lines().any(|l| l == format!("{id}={name}")), "{name} is {id}");
        }
    }

    #[test]
    fn the_net_and_the_finds_are_never_dropped_or_banked_as_junk() {
        for o in [BIG_NET, CASKET, COSMIC_TALISMAN] { assert!(fleet::KEEP.contains(&o), "{o}"); }
    }

    /// 0.78 % of the rolls (2/256) for a casket, 1/16 of those a talisman: ~0.49 talismans/h a Fisher at 1,000 rolls/h
    #[test]
    fn the_modelled_rate() {
        let rolls: f64 = 3600.0 / (6.0 * 0.6);
        let (caskets, talismans): (f64, f64) = (rolls * 2.0 / 256.0, rolls * 2.0 / 256.0 / 16.0);
        assert!((caskets - 7.8).abs() < 0.1 && (talismans - 0.49).abs() < 0.02, "{caskets} {talismans}");
    }

    #[test]
    fn a_netless_full_pack_is_dropped_before_the_shop_trip() {
        let Some(all) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).ok() else { return };
        let v: serde_json::Value = serde_json::from_str(&all).unwrap();
        let site: Site = serde_json::from_value(v["sites"].as_array().unwrap().iter().find(|x| x["name"] == "fish_casket_catherby").unwrap().clone()).unwrap();
        let mut w = World::default();
        w.me.pos = Some((2600, 3414, 0));
        w.inv.slots = (0..28).map(|i| Some((if i == 0 { 301 } else { 377 }, 1))).collect();
        assert!(matches!(prep(&w, &site).as_deref(), Some([Action::Drop { .. }])));
        w.inv.slots[1] = Some((BIG_NET, 1));
        assert!(prep(&w, &site).is_none(), "with the net it fishes on");
    }

    #[test]
    fn a_held_talisman_is_banked_and_nothing_else() {
        let mut w = World::default();
        w.inv.slots = vec![Some((BIG_NET, 1)), Some((COSMIC_TALISMAN, 1))];
        assert!(matches!(bank_ops(&w).as_slice(), [BankOp::DepositAll(COSMIC_TALISMAN)]));
        w.inv.slots = vec![Some((BIG_NET, 1))];
        assert!(bank_ops(&w).is_empty());
    }
}
