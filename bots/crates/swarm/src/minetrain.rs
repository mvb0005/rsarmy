//! Charter mining for the Season 1 tolls (W3 charter smithing, 2026-11-28; docs/factions/STEWARDS.md "Charter mining"):
//! - **the mithril toll's Diggers**: ore the house owes the Architect is no stock to the smelters (toll.rs reserve), so the Diggers'
//!   ore demand (fleet.rs `ore_gaps`) reads the stock over the reserve and weighs a reserved ore TOLL_ORE_WEIGHT times its mix
//!   need. Before it, the reserved 1,004 mithril notes read as a full stock (goal 1,000) and no Digger was sent to mithril;
//! - **Mining 85 training**: the runite rocks need Mining 85 and the Charter's best was 77 (~3k xp/h on the guild coal, one rock
//!   per Digger). Training sites (gen-fleet-sites.py `TRAIN`, `Site.train`) are 3-rock iron spots worked by one Digger with no home
//!   rock, the ore dropped: a rune pickaxe mines iron every 2 ticks at 77 and the three rocks respawn in ~12, about 25k xp/h. Their
//!   level gate (76-77) puts them above every ore site's band (fleet.rs best_site), so the best Diggers are dealt them and
//!   rebalance promotes them there; a Digger at TRAIN_TO leaves (`deal_ok`);
//! - **the runite keystone run**: the Wilderness runite rocks (3059,3885, level 46) are an ore site at Mining 85 whose ore no
//!   furnace recipe uses. It is dealt by its level band (85: above training) while the house holds fewer than KEYSTONE_ORE runite
//!   ore, banks every ore (flush 1) and hands it to the Quartermaster like any ore, whose bank the steward delivers from.
use std::collections::HashMap;

use crate::army::{Job, Shared};
use crate::fleet::Site;

/// a reserved ore counts this many times its mix need in the Diggers' ore demand (a small call: mithril 3 against coal 18 of the
/// 24-part mix sends ~1 Digger in 7 to mithril while the toll is owed, about the 14 safe mithril rocks; coal still gates steel)
pub const TOLL_ORE_WEIGHT: u32 = 3;
/// what the training sites train to: the runite rocks' level
pub const TRAIN_TO: u8 = 85;
pub const RUNITE_ORE: u16 = 451;
/// runite ore the house wants on hand: the Castle Wars keystone and the one the runite bar is smelted from
pub const KEYSTONE_ORE: u32 = 2;

/// The mix need with the toll weight (pure): an ore the house owes counts TOLL_ORE_WEIGHT times while `reserve` is on it
pub fn toll_need(need: &HashMap<u16, u32>, reserve: &dyn Fn(u16) -> u32) -> HashMap<u16, u32> {
    need.iter().map(|(o, n)| (*o, if reserve(*o) > 0 { n * TOLL_ORE_WEIGHT } else { *n })).collect()
}
/// the keystone ore site (runite): an ore no furnace recipe uses, dealt by its level band rather than by ore demand
pub fn keystone_site(x: &Site) -> bool { x.ore == Some(RUNITE_ORE) }
/// Runite ore the fleet holds: every member's pack (ore and notes) or its last bank view (bank + pack), the larger
pub fn runite_held(s: &Shared) -> u32 {
    s.roster.iter().filter(|m| !m.retired && m.job.is_fleet()).filter_map(|m| s.live.get(&m.name)).map(|l| {
        let pack: u32 = l.inv.iter().filter(|(o, _)| *o == RUNITE_ORE || *o == RUNITE_ORE + 1).map(|(_, n)| *n).sum();
        pack.max(l.bank.as_ref().and_then(|b| b.get("runite_ore")).copied().unwrap_or(0))
    }).sum()
}
/// A site this bot may be dealt, for the Charter's mining (pure on `level` and `runite`): a training site only under TRAIN_TO, the
/// runite rocks only while the house holds fewer than KEYSTONE_ORE
pub fn deal_ok_at(x: &Site, level: u8, runite: u32) -> bool {
    (!x.train || level < TRAIN_TO) && (!keystone_site(x) || runite < KEYSTONE_ORE)
}
pub fn deal_ok(s: &Shared, name: &str, x: &Site) -> bool {
    if !x.train && !keystone_site(x) { return true; }
    let level = s.fleet.stats.get(name).map_or(1, |v| v.0[2]);
    deal_ok_at(x, level, if keystone_site(x) { runite_held(s) } else { 0 })
}
/// a Digger works its own home rock (fleet.rs plan: one per rock), except on a training site, where it works every rock as each
/// respawns (task::gather without `home`)
pub fn home_rock(x: &Site, job: Job) -> bool { job == Job::Digger && !x.train }

#[cfg(test)]
mod tests {
    use super::*;
    fn site(json: serde_json::Value) -> Site { serde_json::from_value(json).unwrap() }
    #[test]
    fn a_reserved_ore_weighs_more() {
        let need: HashMap<u16, u32> = [(440, 4), (453, 18), (447, 1), (449, 1)].into_iter().collect();
        let w = toll_need(&need, &|o| if o == 447 { 1_000 } else { 0 });
        assert_eq!(w[&447], TOLL_ORE_WEIGHT);
        assert_eq!(w[&453], 18, "coal is not owed");
        assert_eq!(toll_need(&need, &|_| 0), need);
    }
    #[test]
    fn training_until_85_and_runite_until_two() {
        let train = site(serde_json::json!({"name": "train_varrock", "kind": "mine", "center": [3286, 3368], "skill": "mine", "min": 77, "cap": 1, "train": true}));
        let rune = site(serde_json::json!({"name": "runite_wilderness", "kind": "mine", "center": [3060, 3884], "skill": "mine", "min": 85, "cap": 1, "ore": 451, "cert": 452}));
        let coal = site(serde_json::json!({"name": "coal", "kind": "mine", "center": [0, 0], "skill": "mine", "min": 30, "cap": 5, "ore": 453, "cert": 454}));
        assert!(deal_ok_at(&train, 77, 0) && deal_ok_at(&train, 84, 0));
        assert!(!deal_ok_at(&train, 85, 0), "trained: off the training site");
        assert!(deal_ok_at(&rune, 85, 0) && deal_ok_at(&rune, 85, 1));
        assert!(!deal_ok_at(&rune, 85, 2), "two on hand: the keystone and the bar's");
        assert!(deal_ok_at(&coal, 1, 99));
        assert!(keystone_site(&rune) && !keystone_site(&coal) && !keystone_site(&train));
        assert!(!home_rock(&train, Job::Digger) && home_rock(&coal, Job::Digger) && !home_rock(&coal, Job::Fisher));
    }
    #[test]
    fn runite_on_hand_counts_packs_and_banks() {
        let mut s = Shared::default();
        for (n, j) in [("Ada Smith", Job::Quartermaster), ("Bram Miller", Job::Digger)] {
            s.roster.push(crate::army::Member { name: n.into(), job: j, stage: 0, retired: false, site: None, anvil: None });
        }
        s.live.entry("Bram Miller".into()).or_default().inv = vec![(RUNITE_ORE, 1)];
        assert_eq!(runite_held(&s), 1);
        s.live.entry("Ada Smith".into()).or_default().bank = Some([("runite_ore".to_string(), 1)].into_iter().collect());
        assert_eq!(runite_held(&s), 2);
    }
}
