//! Witch's House (questlist:ball). Content: quest_ball (quest_ball.rs2, witch.rs2, witches_experiement.rs2,
//! witches_diary.rs2) + area_taverly boy.rs2.
//!
//! The boy north of Taverley → the key under the potted plant → the front door → the cellar (the shock gate needs
//! leather gloves worn) → the magnet in the cupboard → cheese in the porch's mouse hole, the magnet on the mouse → the
//! back door opens → (the diary upstairs: read now, the witch's catch no longer resets the quest) → the garden (Nora T.
//! Hagg patrols z 3463 between x 2904 and 2930 and catches anyone within 3 tiles in line of sight: teleported out, the
//! shed key and the ball taken) → the shed key in the fountain → the shed → the shapeshifter's four forms (levels 19, 30,
//! 42, 53; max hits 2-5) → the ball → back through the house → the boy.
//!
//! The house, its cellar and the garden are pockets behind quest-locked doors: web walking routes inside each, and the
//! doors, the ladder and the gate are explicit steps here.
use super::{Do, Done, LocOp, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "ball", step };

pub const BOY: u16 = 895;
pub const WITCH: u16 = 896;
/// the shapeshifter's forms: glob, spider, bear, wolf (each one's death spawns the next)
pub const SHAPES: [u16; 4] = [897, 898, 899, 900];
pub const MOUSE: u16 = 901;

pub const BALL: u16 = 2407;
pub const DIARY: u16 = 2408;
pub const DOORKEY: u16 = 2409;
pub const MAGNET: u16 = 2410;
pub const SHEDKEY: u16 = 2411;
pub const CHEESE: u16 = 1985;
pub const GLOVES: u16 = 1059;

const POT: u16 = 2867;
const FRONT_DOOR: u16 = 2861;
const CELLAR_DOWN: u16 = 1754;
const CELLAR_UP: u16 = 1755;
/// the shock gate's right leaf (2902,9873); bare hands get a shock and stay put
const GATE: u16 = 2866;
const CUPBOARD_SHUT: u16 = 2868;
const CUPBOARD_OPEN: u16 = 2869;
const MOUSE_HOLE: u16 = 2870;
const BACK_DOOR: u16 = 2862;
const FOUNTAIN: u16 = 2864;
const SHED_DOOR: u16 = 2863;

/// food carried to enter the shed (= survive::need for stage 3)
pub const SHED_FOOD: u32 = 20;
pub const AT_BOY: (u8, i32, i32) = (0, 2928, 3456);
const AT_POT: (u8, i32, i32) = (0, 2900, 3474);
/// outside the front door (the door is in the house's west wall at 2901,3473)
const OUT_FRONT: (u8, i32, i32) = (0, 2900, 3473);
const IN_FRONT: (i32, i32) = (2901, 3473);
/// the porch with the mouse hole (inzone 0_45_54_21_10..23_11) and the back door south of it
const PORCH: (u8, i32, i32) = (0, 2902, 3466);
const OUT_BACK: (i32, i32) = (2901, 3465);
const AT_FOUNTAIN: (u8, i32, i32) = (0, 2909, 3470);
/// outside the shed door (2934,3463); inside is east of it
const OUT_SHED: (u8, i32, i32) = (0, 2933, 3463);
const IN_SHED: (i32, i32) = (2934, 3463);
const AT_BALL: (u8, i32, i32) = (0, 2935, 3460);
/// Thessalia's clothes shop sells leather gloves (varrock.inv clotheshop stock3 → slot 2); Wydin sells cheese (stock9)
const GLOVES_SLOT: usize = 2;
const CHEESE_SLOT: usize = 8;

/// a weapon for the shapeshifter, if one is carried and none is worn: Silverlight (a Steel's from Demon Slayer), scimitars,
/// the starter bronze sword (an unarmed test account took 68 hp from the glob and the spider alone)
const WEAPONS: &[u16] = &[2402, 1333, 1331, 1329, 1325, 1323, 1321, 1277];
/// Items this quest keeps through the bank rule. Not the weapons: the rule withdraws every banked keep item, and a Steel
/// banks its spare scimitars (supply wields its best one)
pub const KEEP: &[u16] = &[crate::ids::COINS, GLOVES, CHEESE, DOORKEY, MAGNET, SHEDKEY, BALL, DIARY];
/// Body armour the shapeshifter fight needs (torso slot 4): steel, mithril, adamant, black or rune platebody. Every Steel that
/// finished wore one of these (Ada, Cy, Sol, Tam); Mae Steel (iron platebody, unarmed) burned 18 of 20 food per round and
/// fled at half hp for two hours, so food can't fix her (2026-11-24)
const MIN_BODY: &[u16] = &[1119, 1121, 1123, 1125, 1127];
/// What this Steel lacks to take the quest (quest::missing): None until its worn gear has arrived, or it wears the body armour.
pub fn missing(w: &World) -> Option<String> {
    if w.worn.slots.len() < 5 { return None; }
    let body = w.worn.slots.get(4).copied().flatten().map(|s| s.0);
    if body.is_some_and(|o| MIN_BODY.contains(&o)) { return None; }
    Some("Witch's House needs a steel or better platebody worn (the shapeshifter outlasts lighter gear)".into())
}
fn unarmed(w: &World) -> bool { w.worn.slots.get(3).is_none_or(|s| s.is_none()) }

use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&HOUSE, &CELLAR, &PAST_GATE, &SHED, &GARDEN];
/// inside the house: the rooms, the porch, upstairs. The ground floor ends at z 3476: row 3477 is the street north of
/// its wall (quest::boxes: the box's edge cut open floor at 2901,3477 and 2904..2905,3477, 2026-11-22)
const HOUSE_RECTS: &[super::boxes::Rect] = &[(0, 2901, 2907, 3468, 3476), (0, 2901, 2903, 3466, 3467), (1, 2899, 2908, 3465, 3477)];
pub const HOUSE: Area = Area::region("ball::in_house", HOUSE_RECTS, &[(0, 2903, 3472), (1, 2901, 3470)], "the house's rooms, its porch and upstairs");
pub fn in_house(w: &World) -> bool { HOUSE.at(w) }
pub const CELLAR: Area = Area::region("ball::in_cellar", &[(0, 2890, 2915, 9865, 9885)], &[(0, 2899, 9874), (0, 2902, 9874)], "both sides of the shock gate");
pub fn in_cellar(w: &World) -> bool { CELLAR.at(w) }
/// the cellar west of the shock gate (the cupboard side)
pub const PAST_GATE: Area = Area::room("ball::past_gate", &[(0, 2890, 2902, 9865, 9885)], &[(0, 2899, 9874)]);
fn past_gate(w: &World) -> bool { PAST_GATE.at(w) }
pub const SHED: Area = Area::room("ball::in_shed", &[(0, 2934, 2937, 3459, 3467)], &[(0, 2934, 3459)]);
pub fn in_shed(w: &World) -> bool { SHED.at(w) }
pub const GARDEN: Area = Area::room("ball::in_garden", &[(0, 2901, 2933, 3460, 3467), (0, 2908, 2912, 3466, 3475)],
    &[(0, 2908, 3469)]).minus(HOUSE_RECTS);
pub fn in_garden(w: &World) -> bool { GARDEN.at(w) }
/// anywhere behind the locked doors: no supply trips from here (quest::survive Need.pocket)
pub fn in_property(w: &World) -> bool { in_house(w) || in_cellar(w) || in_garden(w) || in_shed(w) }

/// Read the diary this session: its pages' text stays in the client's text components (relog: read again, harmless)
fn diary_read(w: &World) -> bool { w.text_has("Pentember") }

/// The garden is a hedge maze with three lanes: Nora T. Hagg's corridor (she patrols z 3463 between x 2904 and 2930), a
/// south lane (z 3460) behind the hedge row z 3461, an upper lane (z 3466) behind the row z 3465. She catches anyone
/// within 3 tiles she can see (witch.rs2: huntall radius 3 + lineofsight, but a hedge right between the rows hides us),
/// so a lane tile is exposed only at a gap in its hedge row. Trips hop from cover to cover, and a hop goes only while
/// every exposed tile on it is clear of her by the hop's own duration (she walks a tile a tick, we run two).
/// south lane: the hedge row z 3461 covers these x (the map's hedge locs)
const COVER_SOUTH: &[i32] = &[2902, 2903, 2907, 2908, 2909, 2915, 2916, 2917, 2923, 2924, 2925, 2929, 2930, 2931, 2932];
/// upper lane: the hedge row z 3465 covers these x
const COVER_NORTH: &[i32] = &[2902, 2903, 2904, 2905, 2906, 2907, 2908, 2909, 2911, 2912, 2913, 2914, 2919, 2920, 2921, 2926, 2927, 2928, 2932];
/// back door → down the lane west of the hedges → the south lane east → the strip outside the shed door
const LANE_SOUTH: &[(i32, i32)] = &[(2901, 3465), (2901, 3464), (2901, 3462), (2901, 3460), (2903, 3460), (2908, 3460),
    (2916, 3460), (2924, 3460), (2931, 3460), (2933, 3460), (2933, 3463)];
/// outside the shed door → the upper lane west → the fountain's lawn
const LANE_NORTH: &[(i32, i32)] = &[(2933, 3463), (2933, 3466), (2927, 3466), (2920, 3466), (2913, 3466), (2912, 3467), (2910, 3469)];

fn exposed(x: i32, z: i32) -> bool {
    if z <= 3460 { return !COVER_SOUTH.contains(&x); }
    if z == 3466 { return !COVER_NORTH.contains(&x); }
    z < 3466 // the corridor, the west lane, the strip; the lawn (z ≥ 3467) is out of her reach
}
/// every exposed tile from `from` to `to` (a straight hop) clear of the witch by 3 + the hop's ticks + slack
fn hop_clear(w: &World, from: (i32, i32), to: (i32, i32)) -> bool {
    let len = (to.0 - from.0).abs().max((to.1 - from.1).abs());
    let margin = 3 + (len + 1) / 2 + 3;
    let witches: Vec<(i32, i32)> = w.npcs.list.iter().filter(|n| n.ntype == WITCH).map(|n| (n.x, n.z)).collect();
    (0..=len).all(|i| {
        let t = if len == 0 { to } else { (from.0 + (to.0 - from.0) * i / len, from.1 + (to.1 - from.1) * i / len) };
        !exposed(t.0, t.1) || witches.iter().all(|wt| (wt.0 - t.0).abs().max((wt.1 - t.1).abs()) > margin)
    })
}
/// the witch far from one tile we'll stand on (the shed door's strip, the back door)
fn witch_clear(w: &World, at: (i32, i32)) -> bool { hop_clear(w, at, at) }
/// behind cover, a moment (a timed-out wait isn't a failure)
fn wait_witch() -> Do { Do::Wait { done: Done::NpcGone(WITCH, 2917, 3463, 40), timeout: 2 } }
/// the next hop along `path` toward its end (reversed: toward its start), or None once at the end
fn path_step(w: &World, path: &[(i32, i32)], reverse: bool) -> Option<Do> {
    let (x, z, _) = w.pos()?;
    let pts: Vec<(i32, i32)> = if reverse { path.iter().rev().copied().collect() } else { path.to_vec() };
    let d = |p: (i32, i32)| (p.0 - x).abs().max((p.1 - z).abs());
    let here = (0..pts.len()).min_by_key(|i| (d(pts[*i]), usize::MAX - *i))?;
    let next = if d(pts[here]) == 0 { here + 1 } else { here };
    let to = *pts.get(next)?;
    Some(if hop_clear(w, (x, z), to) { Do::Travel { at: (0, to.0, to.1), r: 0 } } else { wait_witch() })
}
/// the garden trips
fn to_shed(w: &World) -> Option<Do> {
    // from the lawn side: the upper lane back east; from the back door side: the south lane
    if w.pos().is_some_and(|p| p.1 >= 3466 || (p.0 >= 2908 && p.1 >= 3465)) { path_step(w, LANE_NORTH, true) } else { path_step(w, LANE_SOUTH, false) }
}
fn to_fountain(w: &World) -> Option<Do> {
    if w.pos().is_some_and(|p| p.0 == 2933 || p.1 >= 3466) { path_step(w, LANE_NORTH, false) } else { path_step(w, LANE_SOUTH, false) }
}
fn to_back_door(w: &World) -> Option<Do> {
    if w.pos().is_some_and(|p| p.1 >= 3466 && p.0 >= 2908) { return path_step(w, LANE_NORTH, true); }
    path_step(w, LANE_SOUTH, true)
}

fn enter_house(w: &World) -> Do {
    if !w.has(DOORKEY) { return Do::OpLoc { loc: POT, op: 1, at: AT_POT, gets: None }; }
    Do::OpLocLand { loc: FRONT_DOOR, op: 1, x: 2901, z: 3473, at: OUT_FRONT, land: IN_FRONT }
}
fn leave_house() -> Do { Do::OpLocLand { loc: FRONT_DOOR, op: 1, x: 2901, z: 3473, at: (0, IN_FRONT.0, IN_FRONT.1), land: (OUT_FRONT.1, OUT_FRONT.2) } }
fn cellar_down() -> Do {
    Do::Locs { at: (0, 2906, 3476), r: 0, steps: &[LocOp { loc: CELLAR_DOWN, x: 2907, z: 3476, op: 1, done: Done::Near(2907, 9876, 4) }] }
}
fn cellar_up() -> Do {
    Do::Locs { at: (0, 2907, 9877), r: 1, steps: &[LocOp { loc: CELLAR_UP, x: 2907, z: 9876, op: 1, done: Done::Near(2907, 3475, 3) }] }
}
/// through the shock gate either way (gloves worn), done on the far side
fn through_gate(w: &World) -> Do {
    if past_gate(w) {
        Do::Locs { at: (0, 2902, 9873), r: 0, steps: &[LocOp { loc: GATE, x: 2902, z: 9873, op: 1, done: Done::Near(2904, 9873, 1) }] }
    } else {
        Do::Locs { at: (0, 2903, 9873), r: 0, steps: &[LocOp { loc: GATE, x: 2902, z: 9873, op: 1, done: Done::Near(2901, 9873, 1) }] }
    }
}
/// down the stairs: web walking knows them (the trip up for the diary was its own), the top's op1 alone didn't move us
fn upstairs_down() -> Do { Do::Travel { at: (0, 2904, 3471), r: 2 } }
/// out of the porch into the garden, or back in
fn back_door_out(w: &World) -> Do {
    if !witch_clear(w, OUT_BACK) { return wait_witch(); }
    Do::OpLocLand { loc: BACK_DOOR, op: 1, x: 2901, z: 3465, at: (0, 2901, 3466), land: OUT_BACK }
}
fn back_door_in() -> Do { Do::OpLocLand { loc: BACK_DOOR, op: 1, x: 2901, z: 3465, at: (0, OUT_BACK.0, OUT_BACK.1), land: (2901, 3466) } }

/// The way out of the property for a Steel on any other quest (quest::role): the front door always lets us leave, the
/// ladder always climbs. A Steel in the garden got in through the back door, so it opens for it (oploc1 witchbackdoor:
/// %ballquest past the mouse door); in the shed, the key opens the door from inside, and op1 does once the experiment is
/// dead. No witch waits here: her catch teleports us outside the property (witch.rs2 p_teleport 0_45_54_49_0), which is
/// the point. Mae Steel sat in the garden's upper lane (2920,3466) on Jungle Potion, "no path from (0, 2920, 3466)
/// (100 tiles searched)" 1326 times (2026-11-21).
pub fn escape(w: &World) -> Option<Do> {
    if in_cellar(w) { return Some(if past_gate(w) { through_gate(w) } else { cellar_up() }); }
    if w.pos().is_some_and(|p| p.2 == 1) && in_house(w) { return Some(upstairs_down()); }
    if in_house(w) { return Some(leave_house()); }
    if in_shed(w) {
        if w.has(SHEDKEY) {
            return Some(Do::UseOnLocAt { obj: SHEDKEY, loc: SHED_DOOR, x: 2934, z: 3463, at: (0, IN_SHED.0, IN_SHED.1), r: 1, done: Done::Near(OUT_SHED.1, OUT_SHED.2, 0) });
        }
        return Some(Do::Locs { at: (0, IN_SHED.0, IN_SHED.1), r: 1, steps: &[LocOp { loc: SHED_DOOR, x: 2934, z: 3463, op: 1, done: Done::Near(OUT_SHED.1, OUT_SHED.2, 0) }] });
    }
    if in_garden(w) {
        // web walking routes inside the garden's pocket (56 tiles from the upper lane to the back door)
        if w.dist(OUT_BACK.0, OUT_BACK.1) > 0 { return Some(Do::Travel { at: (0, OUT_BACK.0, OUT_BACK.1), r: 0 }); }
        return Some(back_door_in());
    }
    None
}
pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
    // the front door from inside: from its own tile, then one op, done outside. Not from the porch: door 1530
    // (2902,3468) shuts it off from the rooms, so the server can't reach the front door ("I can't reach that!"):
    // Zed Steel, porch 2901,3467, "op1 loc 2861 at 2901,3473: timed out" x19 and two relogs, 2026-11-22. Web
    // walking routes the porch to the door tile through 1530 (super::escape_plan walks to each step's stand tile).
    super::escape_plan(w, escape(w)?)
}

/// Stages (quests.json): 0 not started, 1 started, 2 found the magnet, 3 back door unlocked (varp 3, or 5 once the diary
/// is read), 4 the shapeshifter dead, 5 complete.
fn step(stage: usize, w: &World) -> Do {
    let gloves_on = w.worn.count(GLOVES) > 0;
    match stage {
        0 => Do::Talk { npc: BOY, at: AT_BOY, choices: &["What's the matter?", "Ok, I'll see what I can do."] },
        1 | 2 => {
            // supplies first, from outside: leather gloves (worn for the gate), cheese for the mouse
            if !in_property(w) {
                if !gloves_on {
                    if w.has(GLOVES) { return Do::Wear { obj: GLOVES }; }
                    return Do::Buy { npc: super::hunt::THESSALIA, at: super::hunt::AT_THESSALIA, obj: GLOVES, slot: GLOVES_SLOT };
                }
                if !w.has(CHEESE) { return Do::BuyN { npc: super::hunt::WYDIN, at: super::hunt::AT_WYDIN, obj: CHEESE, slot: CHEESE_SLOT, n: 2 }; }
                return enter_house(w);
            }
            if in_garden(w) || in_shed(w) { return back_door_in(); }
            if stage == 1 {
                if !gloves_on {
                    if w.has(GLOVES) { return Do::Wear { obj: GLOVES }; }
                    return escape(w).unwrap_or_else(leave_house);
                }
                if in_cellar(w) {
                    if !past_gate(w) { return through_gate(w); }
                    // the shut cupboard's op1 swaps it for the open one (500 ticks, no message); the open one's op1 gives
                    // the magnet. Another bot may have left it open.
                    if w.loc_changed(2898, 9873) == Some(CUPBOARD_OPEN) {
                        return Do::OpLoc { loc: CUPBOARD_OPEN, op: 1, at: (0, 2898, 9873), gets: None };
                    }
                    return Do::OpLocOnce { loc: CUPBOARD_SHUT, op: 1, at: (0, 2898, 9873), timeout: 3 };
                }
                if w.pos().is_some_and(|p| p.2 == 1) { return upstairs_down(); }
                return cellar_down();
            }
            // stage 2: the magnet onto the mouse, which the cheese lures out of the porch's hole
            if in_cellar(w) { return if past_gate(w) { through_gate(w) } else { cellar_up() }; }
            if w.pos().is_some_and(|p| p.2 == 1) { return upstairs_down(); }
            if !w.has(MAGNET) {
                // lost (banked by another quest's rule, or a relog): the cupboard again
                return cellar_down();
            }
            if !w.has(CHEESE) { return leave_house(); }
            if w.npcs.list.iter().any(|n| n.ntype == MOUSE && (n.x - 2903).abs() <= 2 && (n.z - 3466).abs() <= 2) {
                return Do::UseOnNpcOnce { npc: MOUSE, obj: MAGNET, at: PORCH, r: 2 };
            }
            Do::UseOnLocAt { obj: CHEESE, loc: MOUSE_HOLE, x: 2903, z: 3466, at: PORCH, r: 0, done: Done::Chat }
        }
        3 => {
            // armed for the fight
            // (only into an empty weapon slot: swapping what supply wielded would alternate with it)
            if unarmed(w) {
                if let Some(o) = WEAPONS.iter().find(|o| w.has(**o)) { return Do::Wear { obj: *o }; }
            }
            // the shed's four forms need the stage's food (survive::need), and no supply trip runs behind these doors: out
            // to the cows / range first (Kit and Ivo Steel fought it with 0-1 food and fled, 2026-11-23). Once in the shed
            // the fight goes on (the flee rule and the tick-eater handle it).
            if !in_shed(w) && super::survive::food_count(w) < SHED_FOOD && w.free_slots() > 1 { if let Some(d) = escape(w) { return d; } }
            if !in_property(w) { return enter_house(w); }
            if in_cellar(w) { return if past_gate(w) { through_gate(w) } else { cellar_up() }; }
            if in_house(w) {
                // the diary first: read after the door unlocks, the witch's catch no longer resets the quest
                if !diary_read(w) {
                    if !w.has(DIARY) { return Do::TakeAt { obj: DIARY, at: (1, 2900, 3473) }; }
                    return Do::OpHeld { obj: DIARY, at: None, r: 0, done: Done::MainIf(837) };
                }
                if w.pos().is_some_and(|p| p.2 == 1) { return upstairs_down(); }
                return if w.dist(PORCH.1, PORCH.2) > 1 { Do::Travel { at: PORCH, r: 0 } } else { back_door_out(w) };
            }
            if in_shed(w) {
                if let Some(t) = SHAPES.iter().find(|t| w.npcs.list.iter().any(|n| n.ntype == **t)) {
                    return Do::Clear { npc: *t, at: (0, 2936, 3463), r: 8 };
                }
                // no shapeshifter yet: reaching for the ball calls it
                return Do::TakeAt { obj: BALL, at: AT_BALL };
            }
            // the garden
            if !w.has(SHEDKEY) {
                if w.dist(AT_FOUNTAIN.1, AT_FOUNTAIN.2) > 2 { if let Some(d) = to_fountain(w) { return d; } }
                return Do::OpLoc { loc: FOUNTAIN, op: 2, at: AT_FOUNTAIN, gets: None };
            }
            if w.dist(OUT_SHED.1, OUT_SHED.2) > 0 { if let Some(d) = to_shed(w) { return d; } }
            if !witch_clear(w, (OUT_SHED.1, OUT_SHED.2)) { return wait_witch(); }
            // the door refuses while anyone is inside ("I can hear someone inside!", a chat box, no message): the use ends
            // on that box and we wait it out here, not 30 s of re-clicks that fail the step (Cy, Bo Steel, 2026-11-22)
            if w.chat_has("hear someone inside") { return Do::Wait { done: Done::Lacks(SHEDKEY), timeout: 10 }; }
            Do::UseOnLocAt { obj: SHEDKEY, loc: SHED_DOOR, x: 2934, z: 3463, at: OUT_SHED, r: 0, done: Done::NearOrChat(IN_SHED.0 + 1, IN_SHED.1, 1) }
        }
        4 => {
            let has_ball = w.has(BALL);
            if in_shed(w) {
                if !has_ball { return Do::TakeAt { obj: BALL, at: AT_BALL }; }
                return Do::Locs { at: (0, IN_SHED.0, IN_SHED.1), r: 0, steps: &[LocOp { loc: SHED_DOOR, x: 2934, z: 3463, op: 1, done: Done::Near(OUT_SHED.1, OUT_SHED.2, 0) }] };
            }
            if in_garden(w) {
                if !has_ball {
                    if w.dist(OUT_SHED.1, OUT_SHED.2) > 0 { if let Some(d) = to_shed(w) { return d; } }
                    return Do::OpLocLand { loc: SHED_DOOR, op: 1, x: 2934, z: 3463, at: OUT_SHED, land: IN_SHED };
                }
                if w.dist(OUT_BACK.0, OUT_BACK.1) > 0 { if let Some(d) = to_back_door(w) { return d; } }
                return back_door_in();
            }
            if in_cellar(w) { return if past_gate(w) { through_gate(w) } else { cellar_up() }; }
            if in_house(w) {
                if w.pos().is_some_and(|p| p.2 == 1) { return upstairs_down(); }
                if has_ball { return leave_house(); }
                return if w.dist(PORCH.1, PORCH.2) > 1 { Do::Travel { at: PORCH, r: 0 } } else { back_door_out(w) };
            }
            if has_ball { return Do::Talk { npc: BOY, at: AT_BOY, choices: &[] }; }
            enter_house(w)
        }
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// every way out from off its stand tile walks there before the op (the porch, Zed Steel 2026-11-22)
    #[test]
    fn escape_walks_to_each_stand_tile() {
        let n = super::super::check_escape_stands(&super::super::box_tiles(&[(0, 2890, 2945, 3450, 3485)]), &|x, z, l| at(x, z, l), &escape, &escape_actions);
        assert!(n > 0, "no off-tile escape checked");
    }

    fn at(x: i32, z: i32, l: u8) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((x, z, l));
        w
    }

    /// Out of the garden and the shed on another quest: to the back door, through it into the porch (then the house's
    /// own escape, the front door); the shed by its key, else op1
    #[test]
    fn garden_and_shed_escape() {
        use crate::exec::Action;
        // Mae Steel's tile, the garden's upper lane
        assert!(matches!(escape_actions(&at(2920, 3466, 0)).as_deref(), Some([Action::Travel(_)])));
        assert!(matches!(escape_actions(&at(OUT_BACK.0, OUT_BACK.1, 0)).as_deref(), Some([Action::OpLoc { id: BACK_DOOR, until: crate::exec::Cond::Near(2901, 3466, 0), .. }])));
        assert!(matches!(escape_actions(&at(2901, 3466, 0)).as_deref(), Some([Action::Travel(_), Action::OpLoc { id: FRONT_DOOR, .. }])), "the porch: to the front door's tile (through door 1530), then the door");
        // Zed Steel's porch tile: op'd from there the front door is unreachable behind door 1530
        assert!(matches!(escape_actions(&at(2901, 3467, 0)).as_deref(), Some([Action::Travel(_), Action::OpLoc { id: FRONT_DOOR, .. }])));
        assert!(matches!(escape_actions(&at(IN_FRONT.0, IN_FRONT.1, 0)).as_deref(), Some([Action::OpLoc { id: FRONT_DOOR, .. }])), "on the door tile: just the op");
        let mut w = at(2935, 3460, 0);
        assert!(matches!(escape_actions(&w).as_deref(), Some([Action::Travel(_) | Action::WalkTo(..), Action::OpLoc { id: SHED_DOOR, op: 1, .. }])), "shed, no key: to the door first");
        w.inv.slots[0] = Some((SHEDKEY, 1));
        assert!(matches!(escape_actions(&w).as_deref(), Some([Action::Travel(_) | Action::WalkTo(..), Action::UseOnLoc { id: SHED_DOOR, obj: SHEDKEY, .. }])), "shed, the key");
        // outside the property: nothing (the boy's spot, just north of the garden's upper lane)
        assert!(escape_actions(&at(AT_BOY.1, AT_BOY.2, 0)).is_none() && escape_actions(&at(2920, 3468, 0)).is_none());
    }

    #[test]
    fn zones() {
        assert!(in_house(&at(2904, 3472, 0)) && in_house(&at(2902, 3466, 0)) && in_house(&at(2900, 3473, 1)));
        assert!(!in_property(&at(2900, 3473, 0)), "outside the front door");
        assert!(in_cellar(&at(2907, 9877, 0)) && past_gate(&at(2898, 9873, 0)) && !past_gate(&at(2903, 9873, 0)));
        assert!(in_garden(&at(2901, 3464, 0)) && in_garden(&at(2910, 3470, 0)) && in_garden(&at(2933, 3463, 0)));
        assert!(in_shed(&at(2934, 3463, 0)) && !in_garden(&at(2934, 3463, 0)) && in_garden(&at(2933, 3463, 0)));
    }

    #[test]
    fn iron_body_parks_the_quest_until_steel() {
        let mut w = at(3220, 3218, 0);
        assert!(missing(&w).is_none(), "worn gear not read yet");
        w.worn.slots = vec![None; 14];
        w.worn.slots[4] = Some((1115, 1));
        assert!(missing(&w).is_some(), "iron platebody");
        w.worn.slots[4] = Some((1119, 1));
        assert!(missing(&w).is_none(), "steel platebody");
    }

    #[test]
    fn stage_one_gathers_outside_first() {
        let w = at(3220, 3218, 0);
        assert!(matches!(step(1, &w), Do::Buy { obj: GLOVES, .. }), "gloves first");
        let mut w = at(3220, 3218, 0);
        w.worn.slots = vec![None; 14];
        w.worn.slots[9] = Some((GLOVES, 1));
        assert!(matches!(step(1, &w), Do::BuyN { obj: CHEESE, .. }));
        w.inv.slots[0] = Some((CHEESE, 1));
        assert!(matches!(step(1, &w), Do::OpLoc { loc: POT, .. }), "then the key under the pot");
        w.inv.slots[1] = Some((DOORKEY, 1));
        assert!(matches!(step(1, &w), Do::OpLocLand { loc: FRONT_DOOR, .. }));
    }

    #[test]
    fn garden_hops_wait_for_the_witch() {
        let witch = |x: i32, z: i32| rs_proto::npc::Npc { nid: 1, ntype: WITCH, x, z, anim: 0xffff, anim_n: 0, face: 0xffff };
        // on the south lane at cover (2908,3460); the next hop to (2916,3460) crosses the gap 2910-2914
        let mut w = at(2908, 3460, 0);
        w.npcs.list.push(witch(2912, 3463));
        assert!(matches!(to_shed(&w), Some(Do::Wait { .. })), "she's right over the gap: wait behind the hedge");
        w.npcs.list[0].x = 2928;
        assert!(matches!(to_shed(&w), Some(Do::Travel { at: (0, 2916, 3460), .. })), "she's far east: hop");
        // a hop along cover only is never held
        let mut w = at(2915, 3460, 0);
        w.npcs.list.push(witch(2916, 3463));
        assert!(matches!(path_step(&w, &[(2915, 3460), (2917, 3460)], false), Some(Do::Travel { .. })));
        // the lawn is out of her reach; the trip to the fountain ends there
        let w = at(2910, 3469, 0);
        assert!(to_fountain(&w).is_none());
    }

    fn fed(mut w: World) -> World { for i in 8..28 { w.inv.slots[i] = Some((2142, 1)); } w }

    #[test]
    fn stage_three_needs_food_before_the_property() {
        let mut w = at(OUT_SHED.1, OUT_SHED.2, 0); // outside the shed door, the key in hand, no food
        w.inv.slots[0] = Some((SHEDKEY, 1));
        assert!(matches!(step(3, &w), Do::Travel { .. } | Do::OpLocLand { .. }), "no food: back out, not the shed: {:?}", step(3, &w));
        for i in 1..21 { w.inv.slots[i] = Some((2142, 1)); }
        assert!(matches!(step(3, &w), Do::UseOnLocAt { obj: SHEDKEY, .. } | Do::Wait { .. } | Do::Travel { .. }), "20 food: on to the shed");
        assert!(!matches!(step(3, &w), Do::OpLocLand { loc: BACK_DOOR, .. }));
    }

    #[test]
    fn stage_three_full_pack_goes_on_with_what_fits() {
        // Mae Steel (2026-11-24): the shed needs 20 meat; a pack with no spare slot can't carry more, so it must not
        // walk back out for food it can't hold
        let mut w = at(OUT_SHED.1, OUT_SHED.2, 0);
        w.inv.slots[0] = Some((SHEDKEY, 1));
        for i in 1..28 { w.inv.slots[i] = Some((if i < 9 { 2142 } else { 1511 }, 1)); }
        assert!(matches!(step(3, &w), Do::UseOnLocAt { obj: SHEDKEY, .. } | Do::Wait { .. } | Do::Travel { .. }), "{:?}", step(3, &w));
    }

    #[test]
    fn stage_three_diary_key_shed_fight() {
        let npc = |ntype: u16, x: i32, z: i32| rs_proto::npc::Npc { nid: 2, ntype, x, z, anim: 0xffff, anim_n: 0, face: 0xffff };
        // a carried weapon is wielded first
        let mut w = fed(at(2928, 3456, 0));
        w.worn.slots = vec![None; 14];
        w.inv.slots[0] = Some((1333, 1));
        assert!(matches!(step(3, &w), Do::Wear { obj: 1333 }));
        w.worn.slots[3] = Some((1325, 1));
        assert!(!matches!(step(3, &w), Do::Wear { .. }), "armed already: no swap");
        // in the house, diary unread: take it upstairs, then read it
        let mut w = fed(at(2904, 3471, 0));
        assert!(matches!(step(3, &w), Do::TakeAt { obj: DIARY, .. }));
        w.inv.slots[0] = Some((DIARY, 1));
        assert!(matches!(step(3, &w), Do::OpHeld { obj: DIARY, .. }));
        // diary read: out the back door from the porch
        w.texts.insert(1, "12th of Pentember".into());
        w.me.pos = Some((PORCH.1, PORCH.2, 0));
        assert!(matches!(step(3, &w), Do::OpLocLand { loc: BACK_DOOR, .. }));
        // garden without the shed key: to the fountain, then search it
        let w = fed(at(2910, 3469, 0));
        assert!(matches!(step(3, &w), Do::OpLoc { loc: FOUNTAIN, op: 2, .. }));
        // at the shed door with the key, the witch far: unlock it
        let mut w = fed(at(OUT_SHED.1, OUT_SHED.2, 0));
        w.inv.slots[0] = Some((SHEDKEY, 1));
        w.npcs.list.push(npc(WITCH, 2905, 3463));
        assert!(matches!(step(3, &w), Do::UseOnLocAt { obj: SHEDKEY, loc: SHED_DOOR, .. }));
        // someone inside: the door's refusal box is up, so wait it out instead of re-clicking the key
        let mut w2 = fed(at(OUT_SHED.1, OUT_SHED.2, 0));
        w2.inv.slots[0] = Some((SHEDKEY, 1));
        w2.chat = Some(4882);
        w2.texts.insert(4885, "I'd better not go in there yet... I think I can hear someone inside!".into());
        assert!(matches!(step(3, &w2), Do::Wait { .. }), "{:?}", step(3, &w2));
        // in the shed: fight whichever form is up; none up: reach for the ball (calls the glob)
        let mut w = fed(at(2935, 3463, 0));
        assert!(matches!(step(3, &w), Do::TakeAt { obj: BALL, .. }));
        w.npcs.list.push(npc(SHAPES[2], 2935, 3462));
        assert!(matches!(step(3, &w), Do::Clear { npc: 899, .. }));
    }

    #[test]
    fn stage_four_ball_home() {
        // in the shed without the ball: take it; with it: out the shed door
        let mut w = at(2935, 3461, 0);
        assert!(matches!(step(4, &w), Do::TakeAt { obj: BALL, .. }));
        w.inv.slots[0] = Some((BALL, 1));
        assert!(matches!(step(4, &w), Do::Locs { .. }));
        // at the back door with the ball: in; in the house: out the front; outside: the boy
        let mut w = at(OUT_BACK.0, OUT_BACK.1, 0);
        w.inv.slots[0] = Some((BALL, 1));
        assert!(matches!(step(4, &w), Do::OpLocLand { loc: BACK_DOOR, .. }));
        w.me.pos = Some((2904, 3471, 0));
        assert!(matches!(step(4, &w), Do::OpLocLand { loc: FRONT_DOOR, land: (2900, 3473), .. }));
        w.me.pos = Some((2900, 3473, 0));
        assert!(matches!(step(4, &w), Do::Talk { npc: BOY, .. }));
        // caught by the witch (ball taken, teleported out): back in for another
        w.inv.slots[0] = None;
        w.inv.slots[1] = Some((DOORKEY, 1));
        assert!(matches!(step(4, &w), Do::OpLocLand { loc: FRONT_DOOR, .. }));
        assert!(matches!(step(5, &w), Do::Done));
    }

    #[test]
    fn spec_is_registered() {
        assert!(super::super::quest("ball").is_some());
        assert!(super::super::role::ORDER.contains(&"ball"));
        assert_eq!(super::super::role::cap_of("ball"), Some(1), "the shed takes one player at a time");
    }
}
