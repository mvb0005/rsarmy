//! Biohazard (questlist:biohazard). Needs Plague City. Content: scripts/quests/quest_biohazard/scripts/*.rs2,
//! areas/area_ardougne_east/scripts/{elena,king_lathas}.rs2, areas/area_ardougne_west/scripts/{omart,kilron,mourner,
//! doors,nurse_sarah}.rs2, general_use/scripts/fence.rs2, areas/area_varrock/scripts/east_gate.rs2.
//!
//! Flow: Elena (East Ardougne) → Jerico → his cupboard's birdfeed on the watch tower → his pigeons released beside it →
//! Omart throws the rope ladder (West Ardougne) → a rotten apple into the mourners' stew (over the yard fence) → the
//! nurse's cupboard: a doctor's gown → worn, into the mourner HQ, upstairs, kill a sick mourner for the key → the gate →
//! the crate: Elena's distillator → back over with Kilron → Elena (three vials and a plague sample) → the Chemist in
//! Rimmington (touch paper) → each vial to its errand boy there (Hops broline, Chancy honey, DeVinci ethenea) → priest
//! gown and robe from Thessalia, worn → through Varrock's east gate (its guard takes any vial we carry) → the errand boys
//! give the vials back at the Dancing Donkey → Guidor (his wife lets a priest in) → Elena → King Lathas (complete).
//!
//! None of the quest's ways (the rope ladder, the yard fence, the HQ doors and gate, Varrock's east gate, Guidor's door)
//! is in web walking (quest-gated scripts), so the spec walks them itself: where the bot stands picks the next door.
//! The east gate leads into a pocket (Guidor, the Dancing Donkey's errand boys) web walking can't leave either.
//!
//! Hidden state: %bioerrand (which boy holds which vial) is server-only. A vial we don't hold is with its boy unless a
//! later message says otherwise: the Varrock boy's refusal or the guard's search ("He takes the vial of …", going east
//! only). Then Elena replaces it ("I've lost some of the stuff"), before any vial goes back to a Rimmington boy: she adds
//! every vial we don't hold, and a boy who already holds his ("given" bit) won't take another.
use super::{Do, Done, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "biohazard", step };

// npcs (pack/npc.pack) at their map spawns (maps/*.jm2 NPC)
pub const ELENA: u16 = 335; // elena2
pub const AT_ELENA: (u8, i32, i32) = (0, 2592, 3336);
pub const JERICO: u16 = 366;
pub const AT_JERICO: (u8, i32, i32) = (0, 2612, 3324);
pub const OMART: u16 = 350;
pub const AT_OMART: (u8, i32, i32) = (0, 2559, 3266);
pub const KILRON: u16 = 349;
pub const AT_KILRON: (u8, i32, i32) = (0, 2556, 3266);
/// mournerstew2: the sick mourners upstairs in the HQ (level 13, 19 hp); killing one gives the key (defeat_biohazard_mourner)
pub const MOURNER_UP: u16 = 370;
pub const AT_MOURNER_UP: (u8, i32, i32) = (1, 2549, 3325);
pub const CHEMIST: u16 = 367;
pub const AT_CHEMIST: (u8, i32, i32) = (0, 2934, 3210);
pub const GUIDOR: u16 = 343;
pub const AT_GUIDOR: (u8, i32, i32) = (0, 3285, 3381);
pub const LATHAS: u16 = 364; // kinglathas, upstairs in Ardougne castle
pub const AT_LATHAS: (u8, i32, i32) = (1, 2578, 3293);
/// Thessalia's clothes (varrock.inv clotheshop: stock11 priest_robe → slot 10, stock12 priest_gown → slot 11; 5 coins each)
const ROBE_SLOT: usize = 10;
const GOWN_SLOT: usize = 11;

// objs (pack/obj.pack)
pub const ETHENEA: u16 = 415;
pub const HONEY: u16 = 416; // liquid_honey
pub const BROLINE: u16 = 417; // sulphuric_broline
pub const SAMPLE: u16 = 418; // plaguesample
pub const PAPER: u16 = 419; // touch_paper
pub const DISTILLATOR: u16 = 420;
pub const BIRDFEED: u16 = 422;
pub const KEY: u16 = 423; // mournerkeytw
pub const PIGEONS: u16 = 424;
pub const PIGEONCAGE: u16 = 425;
pub const PRIEST_GOWN: u16 = 426;
pub const PRIEST_ROBE: u16 = 428;
pub const DOCTOR_GOWN: u16 = 430;
pub const APPLES: u16 = 1984; // rottenapples
pub const COINS: u16 = crate::ids::COINS;

// locs (pack/loc.pack) at their map tiles (webwalk locs.json: id, level, x, z, w, h, angle, shape)
pub const JERICO_CUPBOARD_SHUT: u16 = 2056; // 2611,3326 (op1 swaps it for the open one)
pub const JERICO_CUPBOARD_OPEN: u16 = 2057; // op1: objbox + chatplayer, then birdfeed (varp >= spoken_jerico)
const AT_JERICO_CUPBOARD: (u8, i32, i32) = (0, 2611, 3326);
pub const WATCHTOWER: u16 = 2067; // biowatchtower, the east side's wall pieces 2559..2563,3301..3306
pub const NURSE_CUPBOARD_SHUT: u16 = 2062; // 2517,3276, the nurse's hut (West Ardougne)
pub const NURSE_CUPBOARD_OPEN: u16 = 2063; // op1: the doctor's gown (varp >= poisoned_stew, none owned)
const AT_NURSE_CUPBOARD: (u8, i32, i32) = (0, 2517, 3276);
pub const FENCE: u16 = 2068; // mournerstewfence 2541,3331, east wall: street 2541,3331 ↔ yard 2542,3331
pub const CAULDRON: u16 = 2043; // mournercauldron 2543,3332, in the yard
pub const HQ_DOOR: u16 = 2036; // mournerstewdoor 2551,3320, north wall: street 2551,3320 → HQ 2551,3321 (gown worn)
pub const UP_DOOR: u16 = 2034; // mournerstewdoorup 1,2547,3325, west wall: 2546,3325 → 2547,3325 (gown worn)
pub const HQ_GATE: u16 = 2060; // mournerquaters_gater 1,2551,3325, east wall: 2551 → 2552 (key held)
pub const CRATE: u16 = 2064; // mournercrateup 1,2554,3327: the distillator
pub const GUIDOR_DOOR: u16 = 2032; // guidordoor 3282,3382, east wall: 3282 → 3283 (priest gown and robe worn)
pub const EAST_GATE: u16 = 2050; // guidorgatelclosed 3264,3405, west wall: 3263 → 3264 (east_gate.rs2: _varrock_gate)

/// ground spawns (maps/*.jm2 OBJ)
const PIGEON_SPOTS: &[(i32, i32)] = &[(2618, 3324), (2618, 3323), (2618, 3325)];
const APPLE_SPOTS: &[(i32, i32)] = &[(2535, 3333)];
/// where the pigeons fly: opheld1 pigeons needs inzone 0_39_51_63_35 .. 0_40_51_5_43 (x 2559..2565, z 3299..3307)
const PIGEON_STAND: (u8, i32, i32) = (0, 2561, 3300);
/// biohazard_climb_ladder's destinations: Omart's 0_39_51_60_3 (west), Kilron's 0_39_51_63_3 (east)
const WEST_LANDING: (i32, i32) = (2556, 3267);
const EAST_LANDING: (i32, i32) = (2559, 3267);

/// Everything the bank-first rule keeps (the pigeon cage stays behind)
pub const KEEP: &[u16] = &[COINS, ETHENEA, HONEY, BROLINE, SAMPLE, PAPER, DISTILLATOR, BIRDFEED, KEY, PIGEONS, PRIEST_GOWN,
    PRIEST_ROBE, DOCTOR_GOWN, APPLES];

/// One vial's errand: the Rimmington boy who takes it (chemist.rs2: "use my errand boys"), the Varrock boy who gives it
/// back, and the messages that tell where it is (hops.rs2, chancy.rs2, devinci.rs2, east_gate.rs2)
struct Errand {
    vial: u16,
    choice: &'static [&'static str],
    boy: u16,
    at_boy: (u8, i32, i32),
    back: u16,
    at_back: (u8, i32, i32),
    /// the Varrock boy holds nothing for us
    refused: &'static str,
    /// the east gate's guard searched us
    taken: &'static str,
    given: &'static str,
    got: &'static str,
    /// the Rimmington boy's chat when he already holds his vial (%bioerrand's given bit): he won't take a second. The
    /// start of a line: ~chatnpc wraps each line at 380 px into separate components, so a needle that spans the wrap
    /// never matches (DeVinci's "...I'm contemplating the| sublime." livelocked Ada Steel at 2934,3220, 2026-11-22)
    holds: &'static str,
}
/// %bioerrand's "correct" boys: Hops takes the broline, Chancy the honey, DeVinci the ethenea (any other vial is drunk,
/// gambled or painted away)
static ERRANDS: [Errand; 3] = [
    Errand { vial: BROLINE, choice: &["vial of sulphuric broline"], boy: 340, at_boy: (0, 2931, 3219), back: 341, at_back: (0, 3268, 3389),
        refused: "He isn't in a fit state to talk", taken: "He takes the vial of sulphuric broline",
        given: "You give him the vial of sulphuric broline", got: "He gives you the vial of sulphuric broline",
        holds: "I suppose I'd better get going" },
    Errand { vial: HONEY, choice: &["vial of liquid honey"], boy: 338, at_boy: (0, 2935, 3219), back: 339, at_back: (0, 3270, 3391),
        refused: "Chancy doesn't feel like talking", taken: "He takes the vial of liquid honey",
        given: "You give him the vial of liquid honey", got: "He gives you the vial of liquid honey",
        holds: "Look, I've got your vial but I'm not taking two" },
    Errand { vial: ETHENEA, choice: &["vial of ethenea"], boy: 336, at_boy: (0, 2933, 3219), back: 337, at_back: (0, 3274, 3390),
        refused: "does not feel sufficiently moved to talk", taken: "He takes the vial of ethenea",
        given: "You give him the vial of ethenea", got: "He gives you the vial of ethenea",
        holds: "Please don't distract me now, I'm contemplating the sublime" },
];
const REPLACED: &str = "Elena replaces your items";

use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&YARD, &HQ, &HQ_UP, &UP_SIDE, &STORE, &VARROCK_EAST, &GUIDOR_ROOM];
/// the stew yard north of the HQ (fence 2541,3331 west, the HQ's north wall z 3328 south, railing z 3334 north)
pub const YARD: Area = Area::room("biohazard::in_yard", &[(0, 2542, 2555, 3328, 3333)], &[(0, 2542, 3331)]);
pub fn in_yard(w: &World) -> bool { YARD.at(w) }
/// the HQ's ground floor (doors 2551,3320 south and 2551,3328 north; the spiral stairs at 2542,3324). Web walking reaches
/// 2540..2542,3321 and x 2556 from the street: not in it
pub const HQ: Area = Area::region("biohazard::in_hq", &[(0, 2543, 2555, 3321, 3327), (0, 2542, 2542, 3326, 3327)], &[(0, 2551, 3321)],
    "the hall and the stairs room west of its inner door (2546,3325), with the nook by the stairs at x 2542");
pub fn in_hq(w: &World) -> bool { HQ.at(w) }
/// the HQ's upper floor: the stairs' side (x <= 2546), the sick mourners' room, the crate room past the gate (x >= 2552)
pub const HQ_UP: Area = Area::region("biohazard::in_hq_up", &[(1, 2538, 2558, 3318, 3332)], &[AT_MOURNER_UP],
    "the upper floor's three rooms: up_side, the sick mourners' room, in_store");
pub fn in_hq_up(w: &World) -> bool { HQ_UP.at(w) }
pub const UP_SIDE: Area = Area::room("biohazard::up_side", &[(1, 2538, 2546, 3318, 3332)], &[(1, 2546, 3325)]);
fn up_side(w: &World) -> bool { UP_SIDE.at(w) }
/// the crate room past the gate (2551,3325..3326) only: x 2552..2555 z 3321..3323 is the sick mourners' room's east end,
/// whose Steels were sent to the gate from the crate side (quest::boxes, 2026-11-22)
pub const STORE: Area = Area::room("biohazard::in_store", &[(1, 2552, 2558, 3324, 3332)], &[(1, 2553, 3326)]);
fn in_store(w: &World) -> bool { STORE.at(w) }
/// Varrock's east pocket behind the members' gate (3264,3405): the Dancing Donkey, Guidor's house (web walking: 626
/// tiles from 3265,3405, none of them reachable from outside; 3288,3395 is outside again, and so is z 3375: Romeo &
/// Juliet's berry spot 3273,3375). quest::boxes (2026-11-22): x 3287 is inside its east wall; z 3408..3409 is the street
/// north of it, outside
pub const VARROCK_EAST: Area = Area::region("biohazard::in_varrock_east", &[(0, 3264, 3287, 3376, 3407)], &[(0, 3265, 3405)],
    "the streets behind the gate and the houses on them");
pub fn in_varrock_east(w: &World) -> bool { VARROCK_EAST.at(w) }
/// Guidor's room (brick walls: west x 3282 with the door, south z 3380, north z 3385, east x 3287)
pub const GUIDOR_ROOM: Area = Area::room("biohazard::in_guidor", &[(0, 3283, 3286, 3380, 3384)], &[(0, AT_GUIDOR.1, AT_GUIDOR.2)]);
pub fn in_guidor(w: &World) -> bool { GUIDOR_ROOM.at(w) }
/// the quest's own pockets web walking can't leave (West Ardougne itself is elena::in_west)
pub fn in_pocket(w: &World) -> bool { in_yard(w) || in_hq(w) || in_hq_up(w) || in_varrock_east(w) }

fn worn(w: &World, o: u16) -> bool { w.worn.count(o) > 0 }
fn has(w: &World, o: u16) -> bool { w.has(o) || worn(w, o) }
/// the newest message containing `needle` (0: none in the last 64)
fn last(w: &World, needle: &str) -> u64 { w.recent.iter().rev().find(|(_, m)| m.contains(needle)).map_or(0, |(s, _)| *s) }
/// this vial isn't with its boy: the Varrock boy refused, or the guard took it, after we last gave or got it
fn lost(w: &World, e: &Errand) -> bool {
    let bad = last(w, e.refused).max(last(w, e.taken));
    bad > 0 && bad > last(w, e.given).max(last(w, e.got)).max(last(w, REPLACED))
}

/// the chat said this within the last HOLDS_FRAMES ticks: just now, by the talk that ended the last step (each boy's line
/// is his own; a stale line from an earlier visit must not count, so only a fresh one does, and a missed one costs a talk)
fn said_now(w: &World, needle: &str) -> bool {
    let fresh = w.joined_text(|c| w.text_frame.get(&c).is_some_and(|f| w.frames.saturating_sub(*f) <= HOLDS_FRAMES));
    crate::world::text_has_norm(&fresh, needle)
}
/// 30 s: the dialog's last page, its click, the chat closing and the journal re-read come between (12 was tight). Nothing
/// at the Rimmington boys can make a line this fresh stale: only Elena, far away, hands out a vial again
const HOLDS_FRAMES: u64 = 50;

fn op_land(loc: u16, x: i32, z: i32, at: (u8, i32, i32), land: (i32, i32)) -> Do { Do::OpLocLand { loc, op: 1, x, z, at, land } }
/// through a door whose script may talk first (the HQ's "In you go doc.", the east gate's search)
fn op_talk_land(loc: u16, x: i32, z: i32, at: (u8, i32, i32), land: (i32, i32)) -> Do { Do::OpLocChoose { loc, op: 1, x, z, at, choices: &[], land } }

/// One step out of the quest's Varrock pocket (None: not in it)
fn out_of_varrock(w: &World) -> Option<Do> {
    if in_guidor(w) { return Some(op_land(GUIDOR_DOOR, 3282, 3382, (0, 3283, 3382), (3282, 3382))); }
    // from the east side the script teleports us to 3263,3405 (a search chat first at varp 10..12)
    if in_varrock_east(w) { return Some(op_talk_land(EAST_GATE, 3264, 3405, (0, 3264, 3405), (3263, 3405))); }
    None
}
/// One step out of the HQ and the yard to West Ardougne's street (None: not in them)
fn out_of_hq(w: &World) -> Option<Do> {
    if in_store(w) { return Some(op_land(HQ_GATE, 2551, 3325, (1, 2552, 3325), (2551, 3325))); }
    if in_hq_up(w) && !up_side(w) { return Some(op_land(UP_DOOR, 2547, 3325, (1, 2547, 3325), (2546, 3325))); }
    // the spiral stairs are in web walking
    if up_side(w) { return Some(Do::Travel { at: (0, 2551, 3322), r: 1 }); }
    if in_hq(w) { return Some(op_land(HQ_DOOR, 2551, 3320, (0, 2551, 3321), (2551, 3320))); }
    if in_yard(w) { return Some(op_land(FENCE, 2541, 3331, (0, 2542, 3331), (2541, 3331))); }
    None
}
/// One step out of a Plague City building (the plague house and its cellar, Bravek's office, the Rehnisons') to West
/// Ardougne's street
fn out_of_buildings(w: &World) -> Option<Do> {
    use super::elena;
    if elena::in_cell(w) || elena::in_cellar(w) || elena::in_plague_house(w) || elena::in_bravek_room(w) || elena::in_rehnisons(w) {
        return elena::leave(w);
    }
    None
}
/// One step back to East Ardougne (or anywhere web walking reaches) from wherever the quest left us
fn to_east(w: &World, stage: usize) -> Option<Do> {
    if let Some(d) = out_of_varrock(w).or_else(|| out_of_hq(w)) { return Some(d); }
    use super::elena;
    // Plague City's buildings, then the street: over the wall with Kilron once we've climbed Omart's ladder (varp >= 5),
    // else (and from the sewer or McGrubor's Wood) Plague City's own ways
    if let Some(d) = out_of_buildings(w) { return Some(d); }
    if elena::in_west(w) && stage >= 6 {
        return Some(Do::TalkUntil { npc: KILRON, at: AT_KILRON, choices: &["Yes I do"], until: Until::Near(EAST_LANDING.0, EAST_LANDING.1, 0) });
    }
    if elena::in_pocket(w) { return elena::leave(w); }
    None
}
/// Into West Ardougne over Omart's rope ladder (varp 4..7), with room for the apple, the gown, the key and the
/// distillator (there's no bank inside)
fn to_west(w: &World) -> Do {
    if let Some(d) = out_of_varrock(w) { return d; }
    if w.free_slots() < 6 { return Do::MakeRoom { slots: 6, also: &[PIGEONCAGE] }; }
    Do::TalkUntil { npc: OMART, at: AT_OMART, choices: &["lets do it"], until: Until::Near(WEST_LANDING.0, WEST_LANDING.1, 0) }
}
fn in_west(w: &World) -> bool { super::elena::in_west(w) || in_pocket(w) && !in_varrock_east(w) }

/// The distillator: gown on, into the HQ, upstairs, the key off a sick mourner, the gate, the crate (varp 6 and 7)
fn distillator(w: &World) -> Do {
    if !in_west(w) { return to_west(w); }
    if in_yard(w) { return op_land(FENCE, 2541, 3331, (0, 2542, 3331), (2541, 3331)); }
    if !worn(w, DOCTOR_GOWN) {
        if w.has(DOCTOR_GOWN) { return Do::Wear { obj: DOCTOR_GOWN }; }
        if let Some(d) = out_of_hq(w).or_else(|| out_of_buildings(w)) { return d; }
        if w.bank_seen && w.bank.count(DOCTOR_GOWN) > 0 { return to_east(w, 6).unwrap_or(Do::Withdraw { obj: DOCTOR_GOWN, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
        // the nurse's cupboard: open it (no message), then search the open one (another bot may have left it open)
        if w.loc_changed(AT_NURSE_CUPBOARD.1, AT_NURSE_CUPBOARD.2) == Some(NURSE_CUPBOARD_OPEN) {
            return Do::OpLoc { loc: NURSE_CUPBOARD_OPEN, op: 1, at: AT_NURSE_CUPBOARD, gets: Some(DOCTOR_GOWN) };
        }
        return Do::OpLocOnce { loc: NURSE_CUPBOARD_SHUT, op: 1, at: AT_NURSE_CUPBOARD, timeout: 3 };
    }
    if in_store(w) { return Do::OpLoc { loc: CRATE, op: 1, at: (1, 2554, 3327), gets: Some(DISTILLATOR) }; }
    if in_hq_up(w) && !up_side(w) {
        if !w.has(KEY) { return Do::KillFor { npc: MOURNER_UP, at: AT_MOURNER_UP, gets: KEY }; }
        return op_land(HQ_GATE, 2551, 3325, (1, 2551, 3325), (2552, 3325));
    }
    if up_side(w) { return op_land(UP_DOOR, 2547, 3325, (1, 2546, 3325), (2547, 3325)); }
    if in_hq(w) { return Do::Travel { at: (1, 2546, 3325), r: 0 }; }
    if let Some(d) = out_of_buildings(w) { return d; }
    op_talk_land(HQ_DOOR, 2551, 3320, (0, 2551, 3320), (2551, 3321))
}

/// varp 12: the vials by errand boy to Varrock's east pocket, the priest's clothes on, Guidor
fn smuggle(w: &World) -> Do {
    let all = ERRANDS.iter().all(|e| w.has(e.vial)) && w.has(SAMPLE) && w.has(PAPER);
    let priest = worn(w, PRIEST_GOWN) && worn(w, PRIEST_ROBE);
    if in_varrock_east(w) {
        if in_guidor(w) {
            if all { return Do::Talk { npc: GUIDOR, at: AT_GUIDOR, choices: &["come to ask your assistance", "sent by your old pupil Elena", "what does that mean exactly"] }; }
            return out_of_varrock(w).unwrap_or(Do::Done);
        }
        // collect what the boys carried here (each one for a vial we lack and haven't lost)
        if let Some(e) = ERRANDS.iter().find(|e| !w.has(e.vial) && !lost(w, e)) {
            return Do::TalkFor { npc: e.back, at: e.at_back, choices: &[], gets: e.vial, msg: e.refused };
        }
        if all {
            for o in [PRIEST_GOWN, PRIEST_ROBE] { if !worn(w, o) && w.has(o) { return Do::Wear { obj: o }; } }
            if priest { return op_land(GUIDOR_DOOR, 3282, 3382, (0, 3282, 3382), (3283, 3382)); }
        }
        // something's lost (or the clothes): out (the guard searches only going east), to Elena
        return out_of_varrock(w).unwrap_or(Do::Done);
    }
    if let Some(d) = to_east(w, 13) { return d; }
    // a lost vial first: Elena adds every vial we don't hold, so none may be with a boy then (a boy holding his own
    // refuses another: "I suppose I'd better get going", and the Talk would loop)
    if !w.has(SAMPLE) || ERRANDS.iter().any(|e| !w.has(e.vial) && lost(w, e)) {
        return Do::Talk { npc: ELENA, at: AT_ELENA, choices: &["lost some of the stuff"] };
    }
    // a vial whose boy already holds his (Elena replaced every vial we didn't hold, his too): he refuses a second, and the
    // Talk looped into a LIVELOCK (Ada Steel at 2932,3219, 2026-11-22). Drop it: the boy brings his to Varrock, and the
    // east gate's guard would take this one
    if let Some(e) = ERRANDS.iter().find(|e| w.has(e.vial) && said_now(w, e.holds)) {
        return Do::DropAll { objs: std::slice::from_ref(&e.vial) };
    }
    // every vial we carry to its boy in Rimmington (never through the east gate: its guard takes them)
    if let Some(e) = ERRANDS.iter().find(|e| w.has(e.vial)) {
        return Do::Talk { npc: e.boy, at: e.at_boy, choices: e.choice };
    }
    if !w.has(PAPER) { return Do::Talk { npc: CHEMIST, at: AT_CHEMIST, choices: &[] }; }
    for (o, slot) in [(PRIEST_GOWN, GOWN_SLOT), (PRIEST_ROBE, ROBE_SLOT)] {
        if worn(w, o) { continue; }
        if w.has(o) { return Do::Wear { obj: o }; }
        return Do::Buy { npc: super::hunt::THESSALIA, at: super::hunt::AT_THESSALIA, obj: o, slot };
    }
    op_talk_land(EAST_GATE, 3264, 3405, (0, 3263, 3405), (3264, 3405))
}

/// Stages (quests.json index → %biohazard): 0 not started, 2 started (1), 3 spoken Jerico (2), 4 birdfeed thrown (3),
/// 5 pigeons released (4), 6 over the wall (5), 7 stew poisoned (6), 9 found the distillator (7), 11 given it to Elena
/// (10), 13 spoken to the Chemist (12), 14 Guidor's findings (14), 15 told Elena (15), 16 complete. Indices 1, 8, 10
/// and 12 are "done that" lines of the stage after them.
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 | 2 | 15 if to_east(w, stage).is_some() => to_east(w, stage).unwrap(),
        0 => Do::Talk { npc: ELENA, at: AT_ELENA, choices: &["try to retrieve it"] },
        2 => Do::Talk { npc: JERICO, at: AT_JERICO, choices: &[] },
        1 | 3 | 4 if to_east(w, stage).is_some() => to_east(w, stage).unwrap(),
        1 | 3 if w.has(BIRDFEED) => Do::UseOnLocAt { obj: BIRDFEED, loc: WATCHTOWER, x: 2561, z: 3301, at: (0, 2561, 3300), r: 1, done: Done::Lacks(BIRDFEED) },
        // Jerico's cupboard refuses while birdfeed is in the bank
        1 | 3 if w.bank_seen && w.bank.count(BIRDFEED) > 0 => Do::Withdraw { obj: BIRDFEED, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR },
        1 | 3 if w.loc_changed(AT_JERICO_CUPBOARD.1, AT_JERICO_CUPBOARD.2) == Some(JERICO_CUPBOARD_OPEN) => {
            // the search shows a box and a chat before the inv_add: OpLoc without `gets` clicks it through
            Do::OpLoc { loc: JERICO_CUPBOARD_OPEN, op: 1, at: AT_JERICO_CUPBOARD, gets: None }
        }
        1 | 3 => Do::OpLocOnce { loc: JERICO_CUPBOARD_SHUT, op: 1, at: AT_JERICO_CUPBOARD, timeout: 3 },
        4 if !w.has(PIGEONS) => Do::Take { obj: PIGEONS, spots: PIGEON_SPOTS },
        4 => Do::OpHeld { obj: PIGEONS, at: Some(PIGEON_STAND), r: 0, done: Done::Lacks(PIGEONS) },
        5 => to_west(w),
        // the stew: an apple, over the fence, into the cauldron
        6 if !in_west(w) => to_west(w),
        6 if in_yard(w) && w.has(APPLES) => Do::UseOnLocAt { obj: APPLES, loc: CAULDRON, x: 2543, z: 3332, at: (0, 2543, 3331), r: 1, done: Done::Lacks(APPLES) },
        6 if in_yard(w) => op_land(FENCE, 2541, 3331, (0, 2542, 3331), (2541, 3331)),
        6 if out_of_hq(w).or_else(|| out_of_buildings(w)).is_some() => out_of_hq(w).or_else(|| out_of_buildings(w)).unwrap(),
        6 if !w.has(APPLES) => Do::Take { obj: APPLES, spots: APPLE_SPOTS },
        6 => op_land(FENCE, 2541, 3331, (0, 2541, 3331), (2542, 3331)),
        7 => distillator(w),
        // lost the distillator: the crate again (it gives one while %biohazard <= found_distillator)
        9 if !w.has(DISTILLATOR) => distillator(w),
        9 if to_east(w, stage).is_some() => to_east(w, stage).unwrap(),
        // Elena's four inv_adds each need inv_freespace > 1 (the distillator's slot frees one)
        9 if w.free_slots() < 4 => Do::MakeRoom { slots: 4, also: &[] },
        9 => Do::TalkUntil { npc: ELENA, at: AT_ELENA, choices: &[], until: Until::Lacks(DISTILLATOR) },
        8 | 11 if to_east(w, stage).is_some() => to_east(w, stage).unwrap(),
        8 | 11 if !w.has(SAMPLE) || ERRANDS.iter().any(|e| !w.has(e.vial)) => Do::Talk { npc: ELENA, at: AT_ELENA, choices: &["lost some of the stuff"] },
        // not "carrying a plague sample": the chemist confiscates it
        8 | 11 => Do::Talk { npc: CHEMIST, at: AT_CHEMIST, choices: &["Elena's friend", "guy called Guidor"] },
        10 | 13 => smuggle(w),
        12 | 14 if to_east(w, stage).is_some() => to_east(w, stage).unwrap(),
        12 | 14 => Do::Talk { npc: ELENA, at: AT_ELENA, choices: &[] },
        15 => Do::Talk { npc: LATHAS, at: AT_LATHAS, choices: &["I don't understand"] },
        _ => Do::Done,
    }
}

/// Plague City must be done: once %biohazard >= started, Plague City's mud patch refuses the dig (mud_patch.rs2)
pub fn missing(w: &World) -> Option<String> {
    let d = super::db()?;
    let q = d.quests.get("elena")?;
    (super::qstate(w, q.com) != Some(super::QState::Done)).then(|| "Plague City".to_string())
}

/// For quest::role: a Steel on another quest still in the HQ, its yard or Varrock's east pocket leaves first (West
/// Ardougne's street is Plague City's escape)
pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
    if !in_pocket(w) { return None; }
    super::escape_plan(w, out_of_varrock(w).or_else(|| out_of_hq(w))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// every way out from off its stand tile walks there before the op (the HQ doors, Varrock's east gate)
    #[test]
    fn escape_walks_to_each_stand_tile() {
        let tiles = super::super::box_tiles(&[(0, 2535, 2560, 3315, 3340), (1, 2535, 2560, 3315, 3335), (0, 3260, 3290, 3372, 3410)]);
        let esc = |w: &World| if in_pocket(w) { out_of_varrock(w).or_else(|| out_of_hq(w)) } else { None };
        let n = super::super::check_escape_stands(&tiles, &|x, z, l| at(x, z, l, &[]), &esc, &escape_actions);
        assert!(n > 0, "no off-tile escape checked");
    }

    fn at(x: i32, z: i32, l: u8, items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.worn.slots = vec![None; 14];
        w.me.pos = Some((x, z, l));
        w.bank_seen = true;
        w
    }
    fn wear(w: &mut World, objs: &[u16]) { for (i, o) in objs.iter().enumerate() { w.worn.slots[4 + i] = Some((*o, 1)); } }
    fn msg(w: &mut World, m: &str) { w.msg_seq += 1; w.recent.push_back((w.msg_seq, m.to_string())); }
    const EAST: (i32, i32) = (2600, 3320);

    #[test]
    fn over_the_wall() {
        let e = |items: &[(u16, u32)]| at(EAST.0, EAST.1, 0, items);
        assert!(matches!(step(0, &e(&[])), Do::Talk { npc: ELENA, .. }));
        assert!(matches!(step(2, &e(&[])), Do::Talk { npc: JERICO, .. }));
        // birdfeed: the cupboard (shut, then open), then onto the tower
        assert!(matches!(step(3, &e(&[])), Do::OpLocOnce { loc: JERICO_CUPBOARD_SHUT, .. }));
        let mut w = e(&[]);
        w.locs.insert((AT_JERICO_CUPBOARD.1, AT_JERICO_CUPBOARD.2), vec![(10, JERICO_CUPBOARD_OPEN)]);
        assert!(matches!(step(3, &w), Do::OpLoc { loc: JERICO_CUPBOARD_OPEN, gets: None, .. }));
        assert!(matches!(step(3, &e(&[(BIRDFEED, 1)])), Do::UseOnLocAt { loc: WATCHTOWER, .. }));
        // pigeons: take, release by the tower
        assert!(matches!(step(4, &e(&[])), Do::Take { obj: PIGEONS, .. }));
        assert!(matches!(step(4, &e(&[(PIGEONS, 1)])), Do::OpHeld { obj: PIGEONS, at: Some(PIGEON_STAND), .. }));
        // Omart's ladder, with room first
        assert!(matches!(step(5, &e(&[])), Do::TalkUntil { npc: OMART, until: Until::Near(2556, 3267, 0), .. }));
        let full: Vec<(u16, u32)> = (0..24).map(|i| (2000 + i, 1)).collect();
        assert!(matches!(step(5, &e(&full)), Do::MakeRoom { slots: 6, .. }));
    }

    #[test]
    fn the_stew_and_the_distillator() {
        let west = |items: &[(u16, u32)]| at(2540, 3300, 0, items);
        // east of the wall at varp 5: Omart again
        assert!(matches!(step(6, &at(EAST.0, EAST.1, 0, &[])), Do::TalkUntil { npc: OMART, .. }));
        assert!(matches!(step(6, &west(&[])), Do::Take { obj: APPLES, .. }));
        assert!(matches!(step(6, &west(&[(APPLES, 1)])), Do::OpLocLand { loc: FENCE, land: (2542, 3331), .. }));
        assert!(matches!(step(6, &at(2542, 3331, 0, &[(APPLES, 1)])), Do::UseOnLocAt { loc: CAULDRON, .. }));
        // the apples' street tile (2535,3333) is outside the Rehnisons' house: never their door from inside
        for st in [6, 7, 8] {
            for inv in [&[][..], &[(APPLES, 1)][..]] {
                let d = step(st, &at(2535, 3333, 0, inv));
                assert!(!matches!(d, Do::OpLocLand { loc: super::super::elena::REHNISON_DOOR, .. }), "stage {st}: {d:?}");
            }
        }
        // stage 7: out of the yard, the gown from the nurse, worn, into the HQ
        assert!(matches!(step(7, &at(2542, 3331, 0, &[])), Do::OpLocLand { loc: FENCE, land: (2541, 3331), .. }));
        assert!(matches!(step(7, &west(&[])), Do::OpLocOnce { loc: NURSE_CUPBOARD_SHUT, .. }));
        let mut w = west(&[]);
        w.locs.insert((AT_NURSE_CUPBOARD.1, AT_NURSE_CUPBOARD.2), vec![(10, NURSE_CUPBOARD_OPEN)]);
        assert!(matches!(step(7, &w), Do::OpLoc { loc: NURSE_CUPBOARD_OPEN, gets: Some(DOCTOR_GOWN), .. }));
        assert!(matches!(step(7, &west(&[(DOCTOR_GOWN, 1)])), Do::Wear { obj: DOCTOR_GOWN }));
        let gowned = |x, z, l, items: &[(u16, u32)]| { let mut w = at(x, z, l, items); wear(&mut w, &[DOCTOR_GOWN]); w };
        assert!(matches!(step(7, &gowned(2540, 3300, 0, &[])), Do::OpLocChoose { loc: HQ_DOOR, land: (2551, 3321), .. }));
        assert!(matches!(step(7, &gowned(2551, 3322, 0, &[])), Do::Travel { at: (1, 2546, 3325), .. }));
        assert!(matches!(step(7, &gowned(2543, 3325, 1, &[])), Do::OpLocLand { loc: UP_DOOR, land: (2547, 3325), .. }));
        assert!(matches!(step(7, &gowned(2548, 3325, 1, &[])), Do::KillFor { npc: MOURNER_UP, gets: KEY, .. }));
        assert!(matches!(step(7, &gowned(2548, 3325, 1, &[(KEY, 1)])), Do::OpLocLand { loc: HQ_GATE, land: (2552, 3325), .. }));
        assert!(matches!(step(7, &gowned(2552, 3325, 1, &[(KEY, 1)])), Do::OpLoc { loc: CRATE, gets: Some(DISTILLATOR), .. }));
        // stage 9: the same doors out, Kilron, room, Elena
        let d = &[(DISTILLATOR, 1)];
        assert!(matches!(step(9, &gowned(2552, 3325, 1, d)), Do::OpLocLand { loc: HQ_GATE, land: (2551, 3325), .. }));
        assert!(matches!(step(9, &gowned(2549, 3325, 1, d)), Do::OpLocLand { loc: UP_DOOR, land: (2546, 3325), .. }));
        assert!(matches!(step(9, &gowned(2544, 3325, 1, d)), Do::Travel { at: (0, _, _), .. }));
        assert!(matches!(step(9, &gowned(2551, 3321, 0, d)), Do::OpLocLand { loc: HQ_DOOR, land: (2551, 3320), .. }));
        assert!(matches!(step(9, &gowned(2540, 3300, 0, d)), Do::TalkUntil { npc: KILRON, .. }));
        assert!(matches!(step(9, &gowned(EAST.0, EAST.1, 0, d)), Do::TalkUntil { npc: ELENA, until: Until::Lacks(DISTILLATOR), .. }));
        let mut full: Vec<(u16, u32)> = (0..25).map(|i| (2000 + i, 1)).collect();
        full.push((DISTILLATOR, 1));
        assert!(matches!(step(9, &gowned(EAST.0, EAST.1, 0, &full)), Do::MakeRoom { slots: 4, .. }));
        // lost it on the way east: back over, the crate again
        assert!(matches!(step(9, &gowned(EAST.0, EAST.1, 0, &[])), Do::TalkUntil { npc: OMART, .. }));
    }

    #[test]
    fn a_boy_holding_his_vial_refuses_a_second() {
        // Elena replaced the broline Hops already holds: his "get going" just now drops ours, then Chancy's honey
        let kit = &[(SAMPLE, 1), (PAPER, 1), (BROLINE, 1), (HONEY, 1)];
        let mut w = at(2932, 3219, 0, kit);
        w.frames = 1000;
        w.texts.insert(4885, "I suppose I'd better get going.|I'll meet you at the Dancing Donkey Inn.".into());
        w.text_frame.insert(4885, 995);
        assert!(matches!(step(13, &w), Do::DropAll { objs: &[BROLINE] }));
        // a stale line (an earlier visit) doesn't count: the talk again
        w.frames = 1100;
        assert!(matches!(step(13, &w), Do::Talk { npc: 340, .. }));
        // Chancy's and DeVinci's own lines, each for his vial only
        let mut w = at(2934, 3219, 0, &[(SAMPLE, 1), (PAPER, 1), (HONEY, 1), (ETHENEA, 1)]);
        w.texts.insert(4885, "Look, I've got your vial but I'm not taking two.|I always like to play the percentages.".into());
        w.text_frame.insert(4885, 0);
        assert!(matches!(step(13, &w), Do::DropAll { objs: &[HONEY] }));
        w.texts.insert(4885, "Oh, it's you again.|Please don't distract me now, I'm contemplating the sublime.".into());
        assert!(matches!(step(13, &w), Do::DropAll { objs: &[ETHENEA] }));
        // live, ~chatnpc wraps at 380 px: one component per line, the wrap splitting "contemplating the| sublime." (Ada
        // Steel's LIVELOCK at 2934,3220, 2026-11-22). Each needle is a line's start, so it survives the wrap
        let mut w = at(2934, 3219, 0, &[(SAMPLE, 1), (PAPER, 1), (ETHENEA, 1)]);
        w.frames = 1000;
        for (c, t) in [(4883, "Oh, it's you again."), (4884, "Please don't distract me now, I'm contemplating the"), (4885, "sublime.")] {
            w.texts.insert(c, t.into());
            w.text_frame.insert(c, 975);
        }
        assert!(matches!(step(13, &w), Do::DropAll { objs: &[ETHENEA] }));
        // Chancy's, wrapped anywhere after its start
        let mut w = at(2934, 3219, 0, &[(SAMPLE, 1), (PAPER, 1), (HONEY, 1)]);
        w.texts.insert(4884, "Look, I've got your vial but I'm not".into());
        w.text_frame.insert(4884, 0);
        w.texts.insert(4885, "taking two.".into());
        w.text_frame.insert(4885, 0);
        assert!(matches!(step(13, &w), Do::DropAll { objs: &[HONEY] }));
    }

    #[test]
    fn said_now_needs_fresh_frames() {
        let mut w = at(2934, 3219, 0, &[]);
        w.frames = 1000;
        w.texts.insert(4884, "I'm contemplating the".into());
        w.texts.insert(4885, "sublime.".into());
        w.text_frame.insert(4884, 975);
        w.text_frame.insert(4885, 975);
        assert!(said_now(&w, "contemplating the sublime"));
        assert!(!said_now(&w, "contemplating the sublime and more"));
        w.text_frame.insert(4885, 900); // one half stale: the joined fresh text no longer holds the phrase
        assert!(!said_now(&w, "contemplating the sublime"));
        w.text_frame.insert(4884, 900);
        assert!(!said_now(&w, "contemplating"));
    }

    #[test]
    fn chemicals_to_guidor() {
        let kit: &[(u16, u32)] = &[(SAMPLE, 1), (HONEY, 1), (BROLINE, 1), (ETHENEA, 1)];
        let e = |items: &[(u16, u32)]| at(EAST.0, EAST.1, 0, items);
        assert!(matches!(step(11, &e(kit)), Do::Talk { npc: CHEMIST, .. }));
        assert!(matches!(step(11, &e(&kit[..3])), Do::Talk { npc: ELENA, choices: &["lost some of the stuff"], .. }));
        // varp 12: each vial to its Rimmington boy
        let mut k: Vec<(u16, u32)> = kit.to_vec(); k.push((PAPER, 1));
        assert!(matches!(step(13, &e(&k)), Do::Talk { npc: 340, choices: &["vial of sulphuric broline"], .. }));
        let rest = &[(SAMPLE, 1), (PAPER, 1)];
        // then the priest's clothes, worn, then the gate
        assert!(matches!(step(13, &e(rest)), Do::Buy { obj: PRIEST_GOWN, slot: 11, .. }));
        let mut w = e(rest); wear(&mut w, &[PRIEST_GOWN]);
        assert!(matches!(step(13, &w), Do::Buy { obj: PRIEST_ROBE, slot: 10, .. }));
        wear(&mut w, &[PRIEST_GOWN, PRIEST_ROBE]);
        assert!(matches!(step(13, &w), Do::OpLocChoose { loc: EAST_GATE, land: (3264, 3405), .. }));
        assert!(matches!(step(13, &e(&[(SAMPLE, 1)])), Do::Talk { npc: CHEMIST, .. }), "touch paper again");
        // in the pocket: the boys give the vials back, then Guidor's door, Guidor
        let mut w = at(3266, 3400, 0, rest); wear(&mut w, &[PRIEST_GOWN, PRIEST_ROBE]);
        assert!(matches!(step(13, &w), Do::TalkFor { npc: 341, gets: BROLINE, .. }));
        msg(&mut w, "He isn't in a fit state to talk.");
        assert!(matches!(step(13, &w), Do::TalkFor { npc: 339, gets: HONEY, .. }), "a refusal: the broline is lost, the next boy");
        let mut w = at(3266, 3400, 0, &[(SAMPLE, 1), (PAPER, 1), (BROLINE, 1), (HONEY, 1), (ETHENEA, 1)]);
        wear(&mut w, &[PRIEST_GOWN, PRIEST_ROBE]);
        assert!(matches!(step(13, &w), Do::OpLocLand { loc: GUIDOR_DOOR, land: (3283, 3382), .. }));
        w.me.pos = Some((3284, 3382, 0));
        assert!(matches!(step(13, &w), Do::Talk { npc: GUIDOR, .. }));
        // a lost vial: out of the pocket, Elena replaces it, back to the Rimmington boys
        let mut w = at(3266, 3400, 0, rest);
        msg(&mut w, "He isn't in a fit state to talk.");
        msg(&mut w, "Chancy doesn't feel like talking.");
        msg(&mut w, "Artist does not feel sufficiently moved to talk.");
        assert!(matches!(step(13, &w), Do::OpLocChoose { loc: EAST_GATE, land: (3263, 3405), .. }));
        w.me.pos = Some((3263, 3405, 0));
        assert!(matches!(step(13, &w), Do::Talk { npc: ELENA, .. }));
        msg(&mut w, REPLACED);
        assert!(!lost(&w, &ERRANDS[0]), "replaced: the next give counts again");
        // mixed: Hops refused, the honey and ethenea came back; outside, Elena first (not Chancy, who'd hold his again)
        let mut w = at(3266, 3400, 0, &[(SAMPLE, 1), (PAPER, 1), (HONEY, 1), (ETHENEA, 1)]);
        msg(&mut w, "You give him the vial of sulphuric broline.");
        msg(&mut w, "He isn't in a fit state to talk.");
        msg(&mut w, "He gives you the vial of liquid honey.");
        assert!(matches!(step(13, &w), Do::OpLocChoose { loc: EAST_GATE, .. }));
        w.me.pos = Some((3263, 3405, 0));
        assert!(matches!(step(13, &w), Do::Talk { npc: ELENA, .. }));
        // Guidor's findings: out of his room and the pocket, Elena, then the king
        assert!(matches!(step(14, &at(3284, 3382, 0, &[])), Do::OpLocLand { loc: GUIDOR_DOOR, land: (3282, 3382), .. }));
        assert!(matches!(step(14, &at(3270, 3390, 0, &[])), Do::OpLocChoose { loc: EAST_GATE, land: (3263, 3405), .. }));
        assert!(matches!(step(14, &e(&[])), Do::Talk { npc: ELENA, .. }));
        assert!(matches!(step(15, &e(&[])), Do::Talk { npc: LATHAS, .. }));
        assert_eq!(step(16, &e(&[])), Do::Done);
    }

    #[test]
    fn escapes() {
        assert!(escape_actions(&at(2600, 3320, 0, &[])).is_none());
        assert!(escape_actions(&at(2540, 3300, 0, &[])).is_none(), "the street is Plague City's escape");
        assert!(escape_actions(&at(3270, 3390, 0, &[])).is_some_and(|v| v.len() == 3), "to the gate, the op, its chat");
        assert!(escape_actions(&at(2552, 3325, 1, &[])).is_some());
        assert!(escape_actions(&at(2545, 3330, 0, &[])).is_some());
    }
}
