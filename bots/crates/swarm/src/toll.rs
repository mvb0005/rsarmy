//! House-wide toll controls (docs/factions/STEWARDS.md "Control keys"), written by the steward planner (bots/tools/steward.py)
//! into each pod's control file:
//!
//!   `"reserve": {"steel_bar": 13100, "swordfish": 8200}`   the stock the house's own consumers must not spend
//!   `"steward": {"falador-charter": "Ada Chandl"}`          the steward account of each house (reported back in status)
//!
//! **The reserve** is the house's total across its banks; it is pod-local (one control file a pod). Item names are the
//! Architect's (architect::ITEMS, or `obj<id>`); 0 or a missing name clears it (`swarm.sh ctl` merges objects key by key,
//! so a key once written stays until set to 0). Approach: every consumer gate subtracts the *full* reserve from what that one
//! gate controls (a holder can't see the other holders' banks), so the house over-keeps until the steward consolidates the
//! stock, never under-keeps. Applied at:
//! - stock.rs `xp_bars` / `xp_room` (xp smithing above XP_RESERVE + the reserve; `made` is fleet-wide, so this one is exact);
//! - fleet.rs `iron_plan` `bars_free` (every anvil piece, the book's and the stock's: a Smith's bars capped at what the fleet's Smiths
//!   hold over the reserve; the shift kits come out of the Smiths' banked pieces first, supply.rs make_next);
//! - fleet.rs `qm_smelt_load` (the Quartermaster's ore stock handed to smelters);
//! - pantry.rs `reserve` (the cooked fish couriers draw);
//! - farm.rs `buries_obj` (big bones are banked, not buried, while big_bones is reserved).
//! Never in deliver.rs or handover.rs: those are the paths that spend it (to the steward, to the Architect).
use std::collections::HashMap;
use std::sync::LazyLock;
use parking_lot::Mutex;

static RESERVE: LazyLock<Mutex<HashMap<u16, u32>>> = LazyLock::new(Default::default);
static STEWARD: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

/// `{"<item>": N}` → base obj → N (unknown names and 0 are skipped)
pub fn parse_reserve(v: &serde_json::Value) -> HashMap<u16, u32> {
    v.as_object().map(|o| o.iter().filter_map(|(k, n)| {
        let obj = crate::architect::obj_of(k)?;
        let n = n.as_u64()? as u32;
        (n > 0).then_some((obj, n))
    }).collect()).unwrap_or_default()
}
/// `{"<house>": "<account>"}` (empty names skipped)
pub fn parse_steward(v: &serde_json::Value) -> HashMap<String, String> {
    v.as_object().map(|o| o.iter().filter_map(|(k, a)| a.as_str().filter(|a| !a.is_empty()).map(|a| (k.clone(), a.to_string()))).collect()).unwrap_or_default()
}
/// Apply the control keys; returns the event lines for what changed.
pub fn set_control(reserve: &serde_json::Value, steward: &serde_json::Value) -> Vec<String> {
    let mut ev = vec![];
    let r = parse_reserve(reserve);
    if std::mem::replace(&mut *RESERVE.lock(), r.clone()) != r { ev.push(format!("control: reserve → {}", serde_json::to_string(&named(&r)).unwrap_or_default())); }
    let s = parse_steward(steward);
    if std::mem::replace(&mut *STEWARD.lock(), s.clone()) != s { ev.push(format!("control: steward → {s:?}")); }
    ev
}
/// the reserve on a base obj (0: none). A note's obj is not looked up: callers pass the base obj.
pub fn reserve(obj: u16) -> u32 { RESERVE.lock().get(&obj).copied().unwrap_or(0) }
/// the steward account of a house, if the planner named one
pub fn steward(house: &str) -> Option<String> { STEWARD.lock().get(house).cloned() }
pub fn is_steward(name: &str) -> bool { STEWARD.lock().values().any(|a| a.eq_ignore_ascii_case(name)) }
/// The toll items this bot holds, read while its bank is open (the only time the bank view changes): bank + pack, unnoted and
/// notes summed, by Architect item name (architect::ITEMS: every item a Work asks for), zero counts left out. None: the bank is
/// not open now (the last view stands). Bot status `bank` (kube_bots.rs) carries it for the steward planner.
/// held items the planner routes that no Work asks for: the altar talismans (altar.rs; steward.py `talisman_moves` hands one
/// to an altar crafter from whoever banks it). (name, obj, notable)
/// (+ the Ranged trainer's kit, ranger.rs: steward.py `ranger_moves` hands a shortbow and iron arrows from whoever banks them)
pub const VIEW_EXTRA: &[(&str, u16, bool)] = &[("earth_talisman", 1440, true), ("fire_talisman", 1442, true), ("water_talisman", 1444, true),
    ("shortbow", 841, false), ("iron_arrow", 884, false), ("bronze_arrow", 882, false),
    // the Quartermaster's clay (bank + notes: she banks the Diggers' notes at once, so the pack alone read 0 while 2.7k sat in her bank, 2026-12-03)
    ("clay", 434, true)];
pub fn bank_view(w: &crate::world::World) -> Option<std::collections::BTreeMap<String, u32>> {
    if w.main_if != Some(crate::ids::IF_BANK) { return None; }
    bank_snapshot(w)
}
/// The same view without the open-window gate, for an errand that just looked in its bank and closed it (handover.rs, deliver.rs). The status
/// only changed while a bank was open at the publish, so an errand's own visit never showed: Tuff's status kept 300 big bones its bank had
/// not held for hours and the steward re-issued the same empty delivery every 50 min; Gwen Miller's dragon bone, Ada Slate's 405 earth runes
/// and Wyn Weaver's chaos runes were the same phantoms (73 "nothing to give" errands, 2026-12-02).
pub fn bank_snapshot(w: &crate::world::World) -> Option<std::collections::BTreeMap<String, u32>> {
    if !w.bank_seen { return None; }
    Some(crate::architect::ITEMS.iter().chain(VIEW_EXTRA).filter_map(|(name, o, notable)| {
        let n = w.bank.count(*o) + w.inv.count(*o) + if *notable { w.bank.count(o + 1) + w.inv.count(o + 1) } else { 0 };
        (n > 0).then(|| (name.to_string(), n))
    }).collect())
}

/// an errand that looked in the bank: the status shows what is there now (`Shared::live`, published with the bot's next status)
pub fn publish_bank(name: &str, w: &crate::world::World, sh: &std::sync::Arc<parking_lot::Mutex<crate::army::Shared>>) {
    if let Some(b) = bank_snapshot(w) { sh.lock().live.entry(name.to_string()).or_default().bank = Some(b); }
}

/// what a consumer may spend of `have` under reserve `keep` (pure)
pub fn spendable(have: u32, keep: u32) -> u32 { have.saturating_sub(keep) }

fn named(r: &HashMap<u16, u32>) -> serde_json::Map<String, serde_json::Value> {
    r.iter().map(|(o, n)| (crate::architect::classify(*o).map(|c| c.0.to_string()).unwrap_or_else(|| format!("obj{o}")), (*n).into())).collect()
}
/// status JSON (`toll`): what this pod applied, so the planner can read it back
pub fn status() -> serde_json::Value {
    let r = RESERVE.lock().clone();
    let s = STEWARD.lock().clone();
    serde_json::json!({"reserve": named(&r), "steward": s})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserve_parses_names_and_clears_on_zero() {
        let r = parse_reserve(&serde_json::json!({"steel_bar": 13100, "swordfish": 8200, "big_bones": 0, "nonsense": 5, "obj1515": 7}));
        assert_eq!(r.get(&2353), Some(&13100));
        assert_eq!(r.get(&373), Some(&8200));
        assert_eq!(r.get(&532), None, "0 clears");
        assert_eq!(r.get(&1515), Some(&7), "obj<id> names any obj");
        assert_eq!(r.len(), 3, "an unknown name is skipped");
        assert!(parse_reserve(&serde_json::Value::Null).is_empty());
    }
    #[test]
    fn steward_parses() {
        let s = parse_steward(&serde_json::json!({"falador-charter": "Ada Chandl", "iron-oath": ""}));
        assert_eq!(s.get("falador-charter").map(String::as_str), Some("Ada Chandl"));
        assert!(!s.contains_key("iron-oath"));
    }
    #[test]
    fn bank_view_counts_toll_items_while_open() {
        let mut w = crate::world::World::default();
        w.bank_seen = true;
        w.bank.slots = vec![Some((2353, 900)), Some((1, 5)), Some((563, 40))];
        w.inv.slots = vec![Some((2354, 100)), Some((532, 3))];
        assert_eq!(bank_view(&w), None, "bank closed: the last view stands");
        w.main_if = Some(crate::ids::IF_BANK);
        let v = bank_view(&w).unwrap();
        assert_eq!(v.get("steel_bar"), Some(&1000), "bank + pack notes");
        assert_eq!(v.get("lawrune"), Some(&40));
        assert_eq!(v.get("big_bones"), Some(&3));
        assert_eq!(v.len(), 3, "only toll items, no zeros");
        w.bank.slots.push(Some((1442, 1)));
        w.inv.slots.push(Some((1441, 2)));
        let v = bank_view(&w).unwrap();
        assert_eq!(v.get("fire_talisman"), Some(&1), "the altar talismans are shown for the planner");
        assert_eq!(v.get("earth_talisman"), Some(&2), "noted too");
    }
    #[test]
    fn spendable_saturates() {
        assert_eq!(spendable(20_000, 13_100), 6_900);
        assert_eq!(spendable(100, 13_100), 0);
        assert_eq!(spendable(5, 0), 5);
    }
}
