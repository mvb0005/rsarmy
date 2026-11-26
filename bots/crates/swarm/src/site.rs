//! The rune the army crafts (docs/BODY.md): everything site-specific about the bank pipeline, chosen at runtime by the
//! control flag `"rune": "air" | "body"` (default air). Locs and tiles come from bots/data/routes.json (gen-routes):
//! approach tiles in `_approach`, queue tiles in `_altar_queue` / `_altar_queue_body`.
use std::sync::atomic::{AtomicU8, Ordering};

use crate::exec::{Action, Cond};
use crate::ids::*;
use crate::world::{Region, World};

pub struct Site {
    pub name: &'static str,
    pub talisman: u16,
    pub rune: u16,
    /// the altar interior
    pub region: Region,
    pub ruins: (u16, i32, i32),
    pub altar: (u16, i32, i32),
    pub portal: (u16, i32, i32),
    /// where the crafter stands: the altar's engine-verified approach tile
    pub crafter_spot: (i32, i32),
    /// the exit portal's surface landing, next to the ruins: rescue/return desk, route endpoint
    pub outside: (i32, i32),
    /// the BankFerries' bank: stand tile and booth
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

pub static AIR: Site = Site {
    name: "air", talisman: AIR_TALISMAN, rune: AIR_RUNE, region: Region::AirAltar,
    ruins: LOC_AIR_RUINS, altar: LOC_AIR_ALTAR, portal: LOC_AIR_EXIT_PORTAL,
    crafter_spot: (2842, 4833), outside: (2983, 3288),
    bank: (3013, 3356), booth: (LOC_BANK_BOOTH, 3013, 3354),
    bank_to_ruins: "falador_bank_to_air_ruins", exit_to_bank: "air_exit_to_falador_bank",
    tower_to_ruins: "tower_to_air_ruins", tower_to_bank: "", exit_to_tower: "air_exit_to_tower_ladder",
    varrock_to_bank: "varrock_bank_to_falador_bank", bank_to_varrock: "falador_bank_to_varrock_bank",
};

/// Body: ruins 2457 south of Edgeville, temple arrival (2523,4838), exit portal lands (3050,3442) (runecraft.dbrow).
pub static BODY: Site = Site {
    name: "body", talisman: BODY_TALISMAN, rune: BODY_RUNE, region: Region::BodyAltar,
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
    name: "nature", talisman: NATURE_TALISMAN, rune: NATURE_RUNE, region: Region::NatureAltar,
    ruins: (2460, 2868, 3018), altar: (2486, 2399, 4840), portal: (2473, 2400, 4834),
    crafter_spot: (2400, 4839), outside: (2865, 3022),
    bank: (2655, 3283), booth: (LOC_BANK_BOOTH, 2656, 3283),
    bank_to_ruins: "", exit_to_bank: "", tower_to_ruins: "", tower_to_bank: "", exit_to_tower: "", varrock_to_bank: "", bank_to_varrock: "",
};

// statics, not consts: identity (std::ptr::eq) tells the sites apart, and a const is a fresh copy at every use
pub static ALL: [&Site; 3] = [&AIR, &BODY, &NATURE];
/// every rune a crafter may hold: keep-lists never drop either (the crafter carries up to MULE_AT of the old one)
pub const RUNES: [u16; 3] = [AIR_RUNE, BODY_RUNE, NATURE_RUNE];
pub const TALISMANS: [u16; 2] = [AIR_TALISMAN, BODY_TALISMAN];

static RUNE: AtomicU8 = AtomicU8::new(0);
pub fn site() -> &'static Site { if RUNE.load(Ordering::Relaxed) == 1 { &BODY } else { &AIR } }
/// set from the control file; returns true when it changed
pub fn set(body: bool) -> bool { RUNE.swap(body as u8, Ordering::Relaxed) != body as u8 }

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

pub fn enter_ruins() -> Action {
    let s = site();
    Action::UseOnLoc { id: s.ruins.0, x: s.ruins.1, z: s.ruins.2, obj: s.talisman, until: Cond::Region(s.region), timeout: 40 }
}
