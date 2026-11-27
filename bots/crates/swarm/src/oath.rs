//! The Unbanked and their oath (docs/FACTIONS.md, "The Unbanked"; user 2026-11-27).
//!
//! A bot's faction lives on its `Bot`: the label `rsarmy.dev/faction`. The Unbanked's sworn members carry a second
//! label, `rsarmy.dev/oath=unbanked`: they never bank or note. Oathbreaker leads the faction but carries no oath label,
//! because he holds the clan's only bank key.
//!
//! **Nothing enforces the oath** (user: "it's an oath"). The server and the planner never refuse a bank. The sworn's own
//! plans just never use one (fleet.rs, the Thief arm and `no_bank`). When a sworn member does stand in an open bank,
//! by any path, it has broken the oath and is **shunned**. The swarm drops both labels and notes the time and place
//! in the annotation `rsarmy.dev/shunned`. `bots/tools/factions.py sync` then labels the bot by its group, so it joins
//! another faction (fleet → the Falador Charter) and works as an ordinary member of it.
use std::sync::{Arc, Mutex};

use crate::army::Shared;
use crate::world::World;

pub const FACTION: &str = "unbanked";
pub const LABEL_FACTION: &str = "rsarmy.dev/faction";
pub const LABEL_OATH: &str = "rsarmy.dev/oath";
pub const ANNOT_SHUNNED: &str = "rsarmy.dev/shunned";

/// one of the Unbanked (Oathbreaker included): it trades with no other house's desk and is never re-jobbed or rebalanced
/// by the fleet
pub fn member(s: &Shared, name: &str) -> bool { s.kube.as_ref().is_some_and(|k| k.unbanked.contains(name)) }

/// sworn to the oath: it never banks or notes
pub fn sworn(s: &Shared, name: &str) -> bool { s.kube.as_ref().is_some_and(|k| k.sworn.contains(name)) }

/// Called every full think with the bank interface open. If `name` is sworn, the oath is broken: it is shunned (once)
/// and becomes an ordinary bot of its group. Returns true when this call shunned it.
pub fn bank_opened(name: &str, w: &World, sh: &Arc<Mutex<Shared>>) -> bool {
    let mut s = sh.lock().unwrap();
    if !sworn(&s, name) { return false; }
    let why = format!("opened a bank at {:?}", w.pos());
    shun(&mut s, name, &why);
    true
}

/// Shun `name` now: out of the Unbanked in memory at once, and queued for the controller to drop its labels.
pub fn shun(s: &mut Shared, name: &str, why: &str) {
    let Some(k) = s.kube.as_mut() else { return };
    k.sworn.remove(name);
    k.unbanked.remove(name);
    k.shunned.insert(name.to_string());
    k.shun.push((name.to_string(), why.to_string()));
    s.event(format!("{name}: OATH BROKEN: {why}; shunned from the Unbanked (labels dropped; factions.py sync gives it a faction by its group)"));
}

/// The metadata patch that shuns a Bot: both labels removed, the reason kept.
pub fn shun_patch(why: &str, at: &str) -> serde_json::Value {
    serde_json::json!({ "metadata": {
        "labels": { LABEL_FACTION: null, LABEL_OATH: null },
        "annotations": { ANNOT_SHUNNED: format!("{at} {why}") },
    }})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kube_bots::KubeView;

    fn shared(sworn: &[&str], unbanked: &[&str]) -> Arc<Mutex<Shared>> {
        let mut s = Shared::default();
        s.kube = Some(KubeView { sworn: sworn.iter().map(|x| x.to_string()).collect(),
                                 unbanked: unbanked.iter().map(|x| x.to_string()).collect(), ..Default::default() });
        Arc::new(Mutex::new(s))
    }

    #[test]
    fn a_sworn_member_who_banks_is_shunned_once() {
        let sh = shared(&["Hob Cutpurse"], &["Hob Cutpurse", "Oathbreaker"]);
        let w = World::default();
        assert!(bank_opened("Hob Cutpurse", &w, &sh));
        assert!(!bank_opened("Hob Cutpurse", &w, &sh), "shunned once");
        let s = sh.lock().unwrap();
        assert!(!member(&s, "Hob Cutpurse") && !sworn(&s, "Hob Cutpurse"));
        let k = s.kube.as_ref().unwrap();
        assert_eq!(k.shun.len(), 1);
        assert!(k.shunned.contains("Hob Cutpurse"));
    }

    #[test]
    fn oathbreaker_and_outsiders_bank_freely() {
        let sh = shared(&["Hob Cutpurse"], &["Hob Cutpurse", "Oathbreaker"]);
        let w = World::default();
        assert!(!bank_opened("Oathbreaker", &w, &sh), "he holds the bank key");
        assert!(!bank_opened("Ada Smith", &w, &sh));
        assert!(member(&sh.lock().unwrap(), "Oathbreaker"));
    }

    #[test]
    fn the_patch_drops_both_labels() {
        let p = shun_patch("opened a bank", "2026-11-27T00:00:00Z");
        assert!(p["metadata"]["labels"][LABEL_FACTION].is_null() && p["metadata"]["labels"][LABEL_OATH].is_null());
        assert_eq!(p["metadata"]["annotations"][ANNOT_SHUNNED], "2026-11-27T00:00:00Z opened a bank");
    }
}
