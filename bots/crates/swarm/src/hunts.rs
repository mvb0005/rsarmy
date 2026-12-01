//! Oath hunts (W4, 2026-11-28): two farm pens for the Iron Oath's keystones, on the farm's own fighter loop (farm.rs PENS).
//! Everything a pen needs is data here; the farm code reads the fields (`min_prayer`, `runner`, `under`) and these helpers.
//!
//! - **Green dragons** (Slayer keystone: 3 dragon bones). npc 941 `green_dragon`, level 79, hp 75, 5 spawns at
//!   3078-3118, 3810-3821 (content maps m48_59), Wilderness level 37, single-way (not in maps/multiway.csv), huntmode
//!   cowardly (it never starts a fight), respawn 60 ticks. Every kill drops dragon bones and a green dragonhide
//!   (drop tables/scripts/green_dragon.rs2), so the keystone is 3 kills. Rev 274 has no antifire potion and the anti-dragon
//!   shield needs Dragon Slayer started; **Protect from Magic** (Prayer 37) caps the breath at 10 (npc/scripts/dragon.rs2
//!   `dragon_fire`: 1 attack in 4, else 30, or 50 when its magic roll wins). The melee peaks at 8. bots/data/npc_attack.json
//!   marks the dragons "magic" (gen-npc-combat.py, the ~dragon_fire rule), so the flick controller (duel.rs) protects magic.
//!   Model for a Steel (Attack 65, rune longsword, rune/adamant armour): ~1.7 hp lost per dragon attack (0.75 x 0.63 melee +
//!   0.25 x 5 breath), ~42 s a kill, ~30 hp a kill: 10 pieces of food cover a trip of 4-5 kills.
//! - **Fire giants** (Castle Wars keystone: 1 rune scimitar). npc 110 `firegiant`, level 86, hp 111, max hit 11, attack rate
//!   5, 5 spawns at 3046-3054, 10338-10347 in the deep Wilderness dungeon (m47_161; entrance stairs 3045,3927, Wilderness
//!   ~51), single-way. The rune scimitar is **1/128** (drop tables/scripts/fire_giant.rs2: `$random < 7` after `< 6`; the
//!   WORKS.md candidate said 3/128), plus big bones on every kill (the Oath's bulk toll). The Waterfall dungeon's 10 fire
//!   giants are behind the quest's door (webwalk finds no path). Protect from Melee (43) flicked: 0 damage, as at the hill
//!   giants. The food is for the walk: webwalk measures the trip from Edgeville at 584 exposure for a 62-hp Steel, over the
//!   330 cap until the food carried raises the budget (`Caps::risk_budget`: 60 heal is enough).
//!
//! Both pens are served by the hobgoblins' loot runner (courier.rs loot, its meet at 3088,3722, Wilderness ~26): the loot is
//! the Oath's (steward.py PEN_HOUSE "hobgoblins"), the runner banks it at Edgeville, and the steward collects it from there
//! bank to bank. Keystone drops are never buried or worn (`keystone_drop`).
use crate::farm::{Pen, BIG_BONES, NO_UNDER};

pub const GREEN_DRAGON: u16 = 941;
pub const FIRE_GIANT: u16 = 110;
pub const DRAGON_BONES: u16 = 536;
pub const GREEN_DRAGONHIDE: u16 = 1753;
pub const RUNE_SCIMITAR: u16 = 1333;
/// Protect from Magic (prayers.dbrow, duel.rs PROTECT_MAGIC)
pub const PROTECT_MAGIC_PRAYER: u8 = 37;

/// the green dragons, north of the hobgoblin mine (the zone: the spawns plus their wanderrange 4)
pub const DRAGONS: Pen = Pen { name: "dragons", npcs: &[GREEN_DRAGON], zone: (3072, 3804, 3124, 3827), camp: (3098, 3815), loot: DRAGON_BONES, cap: 3,
    bones: DRAGON_BONES, min_hp: 55, min_att: 55, max_att: 0, food: 10, from_spawn: "", from_tower: "", from_fal: "",
    min_prayer: PROTECT_MAGIC_PRAYER, runner: "hobgoblins", under: NO_UNDER };
/// the deep Wilderness dungeon's fire giant room (east of its door 1557 at 3044,10342; the spawns plus wanderrange 3)
pub const FIRE_GIANTS: Pen = Pen { name: "firegiants", npcs: &[FIRE_GIANT], zone: (3045, 10334, 3060, 10352), camp: (3050, 10342), loot: 0, cap: 3,
    bones: BIG_BONES, min_hp: 55, min_att: 60, max_att: 0, food: 8, from_spawn: "", from_tower: "", from_fal: "",
    min_prayer: crate::farm::PROTECT_PRAYER, runner: "hobgoblins", under: (3000, 10295, 3070, 10360) };

/// a house keystone among the drops: always loot for the runner, never buried (dragon bones) and never worn (the scimitar
/// beats nothing a Steel needs as much as the Oath needs it in a bank)
pub const KEYSTONE_DROPS: [u16; 2] = [DRAGON_BONES, RUNE_SCIMITAR];
pub fn keystone_drop(o: u16) -> bool { KEYSTONE_DROPS.contains(&o) }
/// a whole keystone (works.yaml: 3 dragon bones, 1 rune scimitar) in the pack: the load goes to the runner now, not at
/// farm::WTS_AT free slots, since a Wilderness death would drop it (death.rs2 keeps the 3 priciest items: the Steel's gear)
pub const KEYSTONE_LOAD: [(u16, u32); 2] = [(DRAGON_BONES, 3), (RUNE_SCIMITAR, 1)];
pub fn keystone_due(load: &[(u16, u32)], held: &dyn Fn(u16) -> u32) -> bool {
    KEYSTONE_LOAD.iter().any(|(o, n)| load.iter().any(|(l, _)| l == o) && held(*o) >= *n)
}
/// other drops worth a slot here (farm::is_loot): the dragons' hides (Crafting)
pub fn hunt_loot(o: u16) -> bool { o == GREEN_DRAGONHIDE }

/// The house whose open Duelist orders (control "orders", fleet::order_bots_for) size the hunts: the Iron Oath's keystones
pub const HOUSE: &str = "iron-oath";
/// An order that closed (its item landed, or the gap closed) keeps its hunt this long, and an order that reopens inside it
/// finds the Steels still there: no flip-flop (the same dwell as fleet's order moves)
pub const DWELL: std::time::Duration = std::time::Duration::from_secs(30 * 60);
pub fn is_hunt(p: &Pen) -> bool { p.name == DRAGONS.name || p.name == FIRE_GIANTS.name }
/// the hunt's Steels now: the open order's bots (never over the pen's cap), else the last order's while inside the dwell, else 0.
/// `last`: the last open order's bots and how long ago it was seen. Pure, for the tests.
pub fn cap_with(p: &Pen, order: Option<usize>, last: Option<(usize, std::time::Duration)>) -> usize {
    match (order, last) {
        (Some(n), _) => n.min(p.cap),
        (None, Some((n, ago))) if ago < DWELL => n.min(p.cap),
        _ => 0,
    }
}
static SEEN: parking_lot::Mutex<Vec<(&'static str, usize, std::time::Instant)>> = parking_lot::Mutex::new(Vec::new());
/// the open order's size for a hunt now (fleet orders); remembers it for the dwell
pub fn order_cap(p: &Pen) -> usize {
    let order = crate::fleet::order_bots_for(HOUSE, p.name);
    let mut seen = SEEN.lock();
    if let Some(n) = order {
        match seen.iter_mut().find(|e| e.0 == p.name) { Some(e) => { e.1 = n; e.2 = std::time::Instant::now(); } None => seen.push((p.name, n, std::time::Instant::now())) }
    }
    cap_with(p, order, seen.iter().find(|e| e.0 == p.name).map(|e| (e.1, e.2.elapsed())))
}
/// a pen's cap in the deal: a hunt follows its order, every other pen its own cap
pub fn cap(p: &Pen) -> usize { if is_hunt(p) { order_cap(p) } else if p.name == crate::farm::DARK_WIZARDS.name { crate::farm::wizard_cap() } else { p.cap } }

/// a pen in the Wilderness (its zone, or the surface it lies under): fed and retreating at the Edgeville bank
pub fn wild(p: &Pen) -> bool {
    let z = if p.zone.1 >= 6400 { p.zone.1 - 6400 } else { p.zone.1 };
    z >= 3520
}
/// a fighter of these base levels may take pen `p`: hp, the better of attack/strength, and Prayer (`slack` levels below the
/// hp and attack gates for a fighter already there, so a level-up's rounding doesn't flip it; Prayer has none, it never drops)
pub fn fits(p: &Pen, hp: u8, att: u8, prayer: u8, slack: u8) -> bool {
    hp.saturating_add(slack) >= p.min_hp && att.saturating_add(slack) >= p.min_att && prayer >= p.min_prayer
}
/// in a pen's underground area (the dungeon around it and the way in)
pub fn under(p: &Pen, x: i32, z: i32) -> bool { (p.under.0..=p.under.2).contains(&x) && (p.under.1..=p.under.3).contains(&z) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farm::{self, PENS};

    /// every spawn (content maps) stands in its pen's zone; the camps too; both pens are in the Wilderness, single-way
    #[test]
    fn zones_hold_the_spawns() {
        for (x, z) in [(3078, 3810), (3092, 3810), (3098, 3821), (3107, 3812), (3118, 3820)] { assert!(DRAGONS.contains(x, z), "dragon {x},{z}"); }
        for (x, z) in [(3046, 10341), (3047, 10344), (3049, 10338), (3052, 10347), (3054, 10338)] { assert!(FIRE_GIANTS.contains(x, z), "fire giant {x},{z}"); }
        assert!(DRAGONS.contains(DRAGONS.camp.0, DRAGONS.camp.1) && FIRE_GIANTS.contains(FIRE_GIANTS.camp.0, FIRE_GIANTS.camp.1));
        assert!(!FIRE_GIANTS.contains(3039, 10343), "the shadow spiders west of the door stay out");
        assert!(wild(&DRAGONS) && wild(&FIRE_GIANTS) && wild(&farm::HOBGOBLINS) && !wild(&farm::GIANTS) && !wild(&farm::COWS));
        assert!(under(&FIRE_GIANTS, 3045, 10323), "the stairs' landing");
        assert!(under(&FIRE_GIANTS, 3050, 10342) && !under(&FIRE_GIANTS, 3045, 3927) && !under(&DRAGONS, 3098, 3815));
        assert!(PENS.iter().any(|p| p.name == DRAGONS.name) && PENS.iter().any(|p| p.name == FIRE_GIANTS.name));
    }

    /// the gates: Protect from Magic for the dragons, Protect from Melee for the fire giants; the strong Steels only
    #[test]
    fn prayer_and_level_gates() {
        assert!(fits(&DRAGONS, 62, 65, 37, 0) && !fits(&DRAGONS, 62, 65, 36, 0), "Protect from Magic is 37");
        assert!(fits(&FIRE_GIANTS, 62, 65, 43, 0) && !fits(&FIRE_GIANTS, 62, 65, 42, 0), "Protect from Melee is 43");
        assert!(!fits(&FIRE_GIANTS, 62, 58, 50, 0) && fits(&FIRE_GIANTS, 62, 58, 50, 5), "a holder keeps it 5 levels under");
        assert!(!fits(&DRAGONS, 52, 55, 40, 0), "Zed Steel (hp 52) stays out");
        assert!(fits(&farm::GIANTS, 40, 25, 1, 0), "the giants have no Prayer gate");
    }

    /// the deal (farm::assign_ranked with refresh's gate): 43+ Steels fill the fire giants (3) before the giants, 37-42 Steels the
    /// dragons (3) before the hobgoblins; nobody under 37 hunts; a second deal changes nothing
    #[test]
    fn deal_fills_the_hunts_first() {
        let names: Vec<String> = (0..20).map(|i| format!("H{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let prayer = |n: &str| -> u8 { let i: u8 = n[1..].parse().unwrap(); if i < 6 { 43 } else if i < 12 { 40 } else { 30 } };
        let ok = |n: &str, p: &Pen| fits(p, 62, 65, prayer(n), 0) && farm::recruit_ok(p, 65);
        let rank = |n: &str| if prayer(n) >= farm::PROTECT_PRAYER { 0 } else { 2 };
        let a = farm::assign_ranked(&refs, &PENS, &ok, &rank);
        let at = |m: &std::collections::HashMap<String, &'static Pen>, pen: &str| { let mut v: Vec<String> = m.iter().filter(|(_, p)| p.name == pen).map(|(n, _)| n.clone()).collect(); v.sort(); v };
        assert_eq!(at(&a, FIRE_GIANTS.name), ["H00", "H01", "H02"]);
        assert_eq!(at(&a, farm::GIANTS.name)[..3], ["H03", "H04", "H05"], "the other 43+ Steels flick at the giants");
        assert_eq!(at(&a, DRAGONS.name), ["H06", "H07", "H08"]);
        assert!(a.iter().filter(|(n, _)| prayer(n) < 37).all(|(_, p)| p.min_prayer == 0), "under 37: no hunt");
        let b = farm::assign_ranked(&refs, &PENS, &ok, &rank);
        assert_eq!((at(&b, FIRE_GIANTS.name), at(&b, DRAGONS.name)), (at(&a, FIRE_GIANTS.name), at(&a, DRAGONS.name)));
    }

    /// the flick controller's view of the two npcs: the dragons protect magic (the breath), the fire giants melee
    #[test]
    fn protect_styles() {
        use crate::duel::{npc_attack, Style};
        assert_eq!(npc_attack(GREEN_DRAGON).map(|a| a.style), Some(Style::Magic), "dragonfire: gen-npc-combat.py DRAGONFIRE");
        assert_eq!(npc_attack(FIRE_GIANT).map(|a| (a.style, a.rate)), Some((Style::Melee, 5)));
        assert_ne!(crate::duel::protect_for(Style::Magic, PROTECT_MAGIC_PRAYER), 0);
        assert_eq!(crate::duel::protect_for(Style::Magic, PROTECT_MAGIC_PRAYER - 1), 0);
    }

    /// the order sizes the hunt, with a dwell after it closes (no flip-flop), and the deal follows the caps
    #[test]
    fn orders_size_the_hunts() {
        use std::time::Duration as D;
        assert_eq!(cap_with(&DRAGONS, Some(2), None), 2);
        assert_eq!(cap_with(&DRAGONS, Some(9), None), DRAGONS.cap, "never over the pen's cap");
        assert_eq!(cap_with(&DRAGONS, None, None), 0, "no order, none seen: closed");
        assert_eq!(cap_with(&DRAGONS, None, Some((3, D::from_secs(600)))), 3, "closed 10 min ago: held");
        assert_eq!(cap_with(&DRAGONS, None, Some((3, DWELL))), 0, "past the dwell: released");
        assert_eq!(cap_with(&DRAGONS, Some(3), Some((3, D::from_secs(5000)))), 3, "reopened");
        let names: Vec<String> = (0..12).map(|i| format!("H{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let ok = |_: &str, p: &Pen| fits(p, 62, 65, 50, 0) && farm::recruit_ok(p, 65);
        let caps = |p: &Pen| if p.name == DRAGONS.name { 2 } else if p.name == FIRE_GIANTS.name { 0 } else { p.cap };
        let a = farm::assign_capped(&refs, &PENS, &ok, &|_| 0, &caps);
        assert_eq!(a.values().filter(|p| p.name == DRAGONS.name).count(), 2, "the order's 2");
        assert_eq!(a.values().filter(|p| p.name == FIRE_GIANTS.name).count(), 0, "no order, no hunt");
    }

    /// keystone drops are loot in their pens, never buried and never kept on the Steel; hides are loot too
    #[test]
    fn keystone_drops_go_to_the_runner() {
        assert!(farm::is_loot(DRAGON_BONES, &DRAGONS) && farm::is_loot(GREEN_DRAGONHIDE, &DRAGONS) && farm::is_loot(RUNE_SCIMITAR, &FIRE_GIANTS));
        assert!(!farm::buries_with(true, DRAGON_BONES, 0), "a Steel under 43 buries bones, never dragon bones");
        assert!(farm::buries_with(true, farm::BONES, 0));
        assert_eq!((DRAGONS.runner, FIRE_GIANTS.runner), ("hobgoblins", "hobgoblins"));
        assert!(farm::has_runner(&DRAGONS) && farm::has_runner(&FIRE_GIANTS) && !farm::has_runner(&farm::COWS));
    }

    /// a whole keystone in the load sends it now; two dragon bones wait for a full pack (WTS_AT), as any loot
    #[test]
    fn a_whole_keystone_goes_at_once() {
        let held = |n: u32| move |o: u16| if o == DRAGON_BONES { n } else if o == RUNE_SCIMITAR { 0 } else { 5 };
        let load = vec![(DRAGON_BONES, 0), (GREEN_DRAGONHIDE, 0)];
        assert!(!keystone_due(&load, &held(2)));
        assert!(keystone_due(&load, &held(3)));
        assert!(!keystone_due(&[(GREEN_DRAGONHIDE, 0)], &held(3)), "not in the load (a quest keeps it): no trip");
        assert!(keystone_due(&[(RUNE_SCIMITAR, 0)], &|o| u32::from(o == RUNE_SCIMITAR)));
        assert!(!farm::wants_runner(true, true, 20, 3), "2 bones and a hide at 20 free: not due by the slot rule");
    }
}
