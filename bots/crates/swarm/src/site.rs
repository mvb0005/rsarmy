//! The rune sites (docs/BODY.md; the N-altar line, altar.rs): everything site-specific about an altar, one `Site` per
//! altar in `ALL`. Runelord's army crafts the one chosen at runtime by the control flag `"rune": "<site>"` (default air;
//! only a site with routes.json legs, air or body). The altar crafters (altar.rs) and crafter 2 work any site.
//! Locs and tiles come from bots/data/routes.json (gen-routes) and content: approach tiles in `_approach`, queue tiles in
//! `_altar_queue` / `_altar_queue_body`; the fire/earth/water rows from runecraft.dbrow, loc.pack and the webwalk ruins
//! transports (bots/data/webwalk/transports.json `ruins:<Name>@x,z`, `portal:<Name>@x,z`).
use std::sync::atomic::{AtomicU8, Ordering};

use crate::exec::{Action, Cond};
use crate::ids::*;
use crate::world::{Region, World};

pub struct Site {
    pub name: &'static str,
    pub talisman: u16,
    pub rune: u16,
    /// the Runecraft level it takes (runecraft.dbrow `level`)
    pub level: u8,
    /// xp per essence ×10 (runecraft.dbrow `experience`)
    pub xp10: u32,
    /// runes per essence = level / mult + 1 (runecraft.rs2; dbrow `multiplier`)
    pub mult: u8,
    /// the altar interior
    pub region: Region,
    pub ruins: (u16, i32, i32),
    pub altar: (u16, i32, i32),
    pub portal: (u16, i32, i32),
    /// where the crafter stands: the altar's engine-verified approach tile (air, body, nature); for fire/earth/water the
    /// ruins' landing inside the temple (a solo crafter only arrives there: the altar op paths from it)
    pub crafter_spot: (i32, i32),
    /// the exit portal's surface landing, next to the ruins: rescue/return desk, route endpoint
    pub outside: (i32, i32),
    /// the site's bank (BankFerries, a solo crafter): stand tile and booth
    pub bank: (i32, i32),
    pub booth: (u16, i32, i32),
    pub bank_to_ruins: &'static str,
    pub exit_to_bank: &'static str,
    pub tower_to_ruins: &'static str,
    pub tower_to_bank: &'static str,
    pub exit_to_tower: &'static str,
    pub varrock_to_bank: &'static str,
    pub bank_to_varrock: &'static str,
}

impl Site {
    /// runes one essence makes at Runecraft `level` (runecraft.rs2: level / multiplier + 1)
    pub fn runes_per_ess(&self, level: u8) -> u32 { level as u32 / self.mult.max(1) as u32 + 1 }
    /// essence crafted for an xp rise (rounded)
    pub fn ess_for_xp(&self, xp: u32) -> u32 { (xp * 10 + self.xp10 / 2) / self.xp10.max(1) }
    /// the army's bank pipeline runs here (routes.json legs): Runelord's line can switch to it
    pub fn routed(&self) -> bool { !self.bank_to_ruins.is_empty() }
}

pub static AIR: Site = Site {
    name: "air", talisman: AIR_TALISMAN, rune: AIR_RUNE, level: 1, xp10: 50, mult: 11, region: Region::AirAltar,
    ruins: LOC_AIR_RUINS, altar: LOC_AIR_ALTAR, portal: LOC_AIR_EXIT_PORTAL,
    crafter_spot: (2842, 4833), outside: (2983, 3288),
    bank: (3013, 3356), booth: (LOC_BANK_BOOTH, 3013, 3354),
    bank_to_ruins: "falador_bank_to_air_ruins", exit_to_bank: "air_exit_to_falador_bank",
    tower_to_ruins: "tower_to_air_ruins", tower_to_bank: "", exit_to_tower: "air_exit_to_tower_ladder",
    varrock_to_bank: "varrock_bank_to_falador_bank", bank_to_varrock: "falador_bank_to_varrock_bank",
};

/// Body: ruins 2457 south of Edgeville, temple arrival (2523,4838), exit portal lands (3050,3442) (runecraft.dbrow).
pub static BODY: Site = Site {
    name: "body", talisman: BODY_TALISMAN, rune: BODY_RUNE, level: 20, xp10: 75, mult: 46, region: Region::BodyAltar,
    ruins: (2457, 3052, 3444), altar: (2483, 2524, 4831), portal: (2470, 2523, 4825),
    crafter_spot: (2523, 4833), outside: (3050, 3442),
    bank: (3094, 3491), booth: (LOC_BANK_BOOTH, 3095, 3491),
    bank_to_ruins: "edgeville_bank_to_body_ruins", exit_to_bank: "body_exit_to_edgeville_bank",
    tower_to_ruins: "tower_to_body_ruins", tower_to_bank: "tower_to_edgeville_bank", exit_to_tower: "body_exit_to_tower_ladder",
    varrock_to_bank: "varrock_bank_to_edgeville_bank", bank_to_varrock: "edgeville_bank_to_varrock_bank",
};

/// Nature (crafter 2's line from Runecraft 44, docs/toolkit/12-second-crafter.md): ruins 2460 on Karamja (north of
/// Shilo), temple arrival (2400,4835), altar 2486 (2399,4840) 3x3, exit portal 2473 (2400,4834) → (2865,3022)
/// (runecraft.dbrow, locs.json). Members only (the world is). No bank on Karamja without Shilo Village: Ardougne south
/// (the 30-coin Ardougne ⇄ Brimhaven boat, ~105 s each way). No routes.json legs: web walking only.
pub static NATURE: Site = Site {
    name: "nature", talisman: NATURE_TALISMAN, rune: NATURE_RUNE, level: 44, xp10: 90, mult: 91, region: Region::NatureAltar,
    ruins: (2460, 2868, 3018), altar: (2486, 2399, 4840), portal: (2473, 2400, 4834),
    crafter_spot: (2400, 4839), outside: (2865, 3022),
    bank: (2655, 3283), booth: (LOC_BANK_BOOTH, 2656, 3283),
    bank_to_ruins: "", exit_to_bank: "", tower_to_ruins: "", tower_to_bank: "", exit_to_tower: "", varrock_to_bank: "", bank_to_varrock: "",
};

/// Fire (Runecraft 14): ruins 2456 (3312,3254) north of the Duel Arena, temple arrival (2576,4848), altar 2482 (2584,4837)
/// 3x3, exit portal 2469 (2574,4850) → (3310,3252). Bank: Al Kharid (booths at x 3268), 51 ticks to the ruins, risk 0
/// (webwalk, 2026-11-28); both lie east of the toll gate, so the cycle never pays it. Web walking only.
pub static FIRE: Site = Site {
    name: "fire", talisman: FIRE_TALISMAN, rune: FIRE_RUNE, level: 14, xp10: 70, mult: 35, region: Region::FireAltar,
    ruins: (2456, 3312, 3254), altar: (2482, 2584, 4837), portal: (2469, 2574, 4850),
    crafter_spot: (2576, 4848), outside: (3310, 3252),
    bank: (3269, 3167), booth: (LOC_BANK_BOOTH, 3268, 3167),
    bank_to_ruins: "", exit_to_bank: "", tower_to_ruins: "", tower_to_bank: "", exit_to_tower: "", varrock_to_bank: "", bank_to_varrock: "",
};

/// Earth (Runecraft 9): ruins 2455 (3305,3473) north-east of Varrock, temple arrival (2657,4830), altar 2481 (2657,4840)
/// 3x3, exit portal 2468 (2655,4829) → (3303,3477). Bank: Varrock east, 39 ticks to the ruins, risk 0. Web walking only.
pub static EARTH: Site = Site {
    name: "earth", talisman: EARTH_TALISMAN, rune: EARTH_RUNE, level: 9, xp10: 65, mult: 26, region: Region::EarthAltar,
    ruins: (2455, 3305, 3473), altar: (2481, 2657, 4840), portal: (2468, 2655, 4829),
    crafter_spot: (2657, 4830), outside: (3303, 3477),
    bank: (3253, 3420), booth: (LOC_BANK_BOOTH, 3253, 3419),
    bank_to_ruins: "", exit_to_bank: "", tower_to_ruins: "", tower_to_bank: "", exit_to_tower: "", varrock_to_bank: "", bank_to_varrock: "",
};

/// Water (Runecraft 5): ruins 2454 (3184,3164) in the Lumbridge swamp, temple arrival (2725,4832), altar 2480 (2715,4835)
/// 3x3, exit portal 2467 (2727,4832) → (3182,3162). Bank: Draynor, 70 ticks to the ruins, risk 120 for a 10-hp bot (the
/// swamp's spawns, under the 330 cap). Web walking only.
pub static WATER: Site = Site {
    name: "water", talisman: WATER_TALISMAN, rune: WATER_RUNE, level: 5, xp10: 60, mult: 19, region: Region::WaterAltar,
    ruins: (2454, 3184, 3164), altar: (2480, 2715, 4835), portal: (2467, 2727, 4832),
    crafter_spot: (2725, 4832), outside: (3182, 3162),
    bank: (3092, 3243), booth: LOC_BANK_BOOTH_DRAYNOR,
    bank_to_ruins: "", exit_to_bank: "", tower_to_ruins: "", tower_to_bank: "", exit_to_tower: "", varrock_to_bank: "", bank_to_varrock: "",
};

// statics, not consts: identity (std::ptr::eq) tells the sites apart, and a const is a fresh copy at every use.
// The order is the index Runelord's flag is kept as: append only.
pub static ALL: [&Site; 6] = [&AIR, &BODY, &NATURE, &FIRE, &EARTH, &WATER];
/// every rune a crafter may hold: keep-lists never drop any (the crafter carries up to MULE_AT of the old one)
pub const RUNES: [u16; 6] = [AIR_RUNE, BODY_RUNE, NATURE_RUNE, FIRE_RUNE, EARTH_RUNE, WATER_RUNE];
/// the talismans of Runelord's line (its BankFerries swap them at the bank after a switch): not every site's
pub const TALISMANS: [u16; 2] = [AIR_TALISMAN, BODY_TALISMAN];

/// a site by its name ("fire"), any case
pub fn by_name(name: &str) -> Option<&'static Site> { ALL.into_iter().find(|s| s.name.eq_ignore_ascii_case(name.trim())) }
fn index(s: &Site) -> u8 { ALL.iter().position(|x| std::ptr::eq(*x, s)).unwrap_or(0) as u8 }

/// Runelord's site (an index into ALL)
static RUNE: AtomicU8 = AtomicU8::new(0);
pub fn site() -> &'static Site { ALL.get(RUNE.load(Ordering::Relaxed) as usize).copied().unwrap_or(&AIR) }
/// Set Runelord's site from the control flag `"rune"`: a site with routes (air, body); anything else, or nothing, is
/// air. Returns true when it changed.
pub fn set(name: Option<&str>) -> bool {
    let i = index(pick(name));
    RUNE.swap(i, Ordering::Relaxed) != i
}
/// the site the flag names (pure): a routed one, else air
pub fn pick(name: Option<&str>) -> &'static Site { name.and_then(by_name).filter(|s| s.routed()).unwrap_or(&AIR) }

/// the site whose altar interior this region is
pub fn of_region(r: Region) -> Option<&'static Site> { ALL.into_iter().find(|s| s.region == r) }
pub fn in_altar(w: &World) -> bool { of_region(w.region()).is_some() }
/// inside an altar that isn't the current site's (left over from a switch)
pub fn wrong_altar(w: &World) -> bool { of_region(w.region()).is_some_and(|s| !std::ptr::eq(s, site())) }

/// leave whichever altar we're in by its own exit portal
pub fn exit_altar(w: &World) -> Action {
    let s = of_region(w.region()).unwrap_or(site());
    Action::OpLoc { op: 1, id: s.portal.0, x: s.portal.1, z: s.portal.2, until: Cond::NotRegion(s.region), timeout: 30, resend: 6 }
}

pub fn enter_ruins() -> Action { enter(site()) }
/// use the site's talisman on its ruins (into the temple)
pub fn enter(s: &Site) -> Action {
    Action::UseOnLoc { id: s.ruins.0, x: s.ruins.1, z: s.ruins.2, obj: s.talisman, until: Cond::Region(s.region), timeout: 40 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(x: i32, z: i32) -> World { let mut w = World::default(); w.me.pos = Some((x, z, 0)); w }

    /// every site's temple tiles read as its region, and its surface tiles don't (fire/earth/water read as Surface
    /// before 2026-11-28: no exit, no in-altar gate fired there)
    #[test]
    fn site_tiles_and_regions_agree() {
        for s in ALL {
            for (what, (x, z)) in [("crafter spot", s.crafter_spot), ("altar", (s.altar.1, s.altar.2)), ("portal", (s.portal.1, s.portal.2))] {
                assert_eq!(at(x, z).region(), s.region, "{} {what} {x},{z}", s.name);
            }
            for (what, (x, z)) in [("outside", s.outside), ("bank", s.bank), ("ruins", (s.ruins.1, s.ruins.2))] {
                assert_eq!(at(x, z).region(), Region::Surface, "{} {what} {x},{z}", s.name);
            }
            assert!(std::ptr::eq(of_region(s.region).unwrap(), s), "{}: one site per region", s.name);
            assert!(RUNES.contains(&s.rune), "{}: its rune is kept", s.name);
            assert!(std::ptr::eq(by_name(s.name).unwrap(), s));
        }
    }

    /// runes per essence and xp per essence against content (runecraft.dbrow, runecraft.rs2)
    #[test]
    fn runes_and_xp_per_essence() {
        assert_eq!(FIRE.runes_per_ess(14), 1);
        assert_eq!(FIRE.runes_per_ess(35), 2);
        assert_eq!(FIRE.runes_per_ess(77), 3, "Quartz at 77: 3 fire");
        assert_eq!(WATER.runes_per_ess(77), 5);
        assert_eq!(EARTH.runes_per_ess(77), 3);
        assert_eq!(EARTH.runes_per_ess(78), 4);
        assert_eq!(BODY.runes_per_ess(99), 3, "Runelord: 3 body a essence");
        assert_eq!(AIR.runes_per_ess(77), 8);
        assert_eq!(AIR.ess_for_xp(125), 25);
        assert_eq!(BODY.ess_for_xp(195), 26);
        assert_eq!(NATURE.ess_for_xp(225), 25);
        assert_eq!(FIRE.ess_for_xp(189), 27);
    }

    /// the control flag picks a routed site by name; an unrouted or unknown one is air
    #[test]
    fn rune_flag() {
        assert_eq!(pick(Some("body")).name, "body");
        assert_eq!(pick(Some(" BODY ")).name, "body");
        assert_eq!(pick(Some("fire")).name, "air", "fire has no routes: air");
        assert_eq!(pick(Some("nonsense")).name, "air");
        assert_eq!(pick(None).name, "air");
    }
}
