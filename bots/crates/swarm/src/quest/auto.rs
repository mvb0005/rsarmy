//! Generic quest runner: quests compiled from the content's RuneScript instead of a hand-written spec (user,
//! 2026-11-19: "a generic quest builder that can run on all quests ... we have web walking, so route to each place").
//!
//! `bots/tools/gen-quest-graph.py` statically walks every interaction handler (opnpcN, oplocN, oplocu, opnpcu, opheld*,
//! npc deaths, ...) through its @label jumps, queues and procs and writes `bots/data/quest-graph.json`: per quest, the
//! progress values each journal stage covers, every transition of the progress varp (trigger, target id + spawn
//! positions, the p_choice options on the path, the items the path checks for, the used item of a *u trigger), and an
//! item-source index (quest-internal handler paths first, then shops, npc drops, ground spawns, gathering handlers).
//!
//! The runner is a `Quest` like the hand specs (stage from the journal as usual), whose step is:
//! - the transitions out of the current stage's progress values; the one with the fewest missing items wins;
//! - every item it needs held → do it (talk with the choices, use the item on the npc/loc, op the loc, kill the npc);
//! - otherwise backward-chain the first missing item: the bank, then its sources, one or two levels deep (a source's
//!   used item / needs first), each source turned into the existing `Do` steps (Buy, TakeAt, OpLocAny, UseOnLoc, ...).
//! Travel, doors, survival and the quest role's failure budget are the hand specs' (quest::plan around `step`).
//!
//! Overrides: a puzzle the static graph can't express (a randomized culprit, a maze) goes in `OVERRIDES`: a fn that
//! sees (quest id, stage, World) first and returns Some(step) to take over, None to let the graph run.
//!
//! Registered as "auto:<id>" (quest::quest resolves it), so `questbot --quest auto:cook` runs the compiled graph next
//! to the hand spec "cook" without touching it.
//!
//! Status (2026-11-21, handoff): not production-ready; nothing in `quest::role::ORDER` is an `auto:` quest. Local batch
//! runs (`bots/tools/auto-batch.py`, teleport mode, Steel stats; table in `docs/quest-auto-coverage.md`, 2026-11-19,
//! before the qg/to/requires graph fields: re-run auto-batch.py before ranking quests by it) completed only quests that already have hand specs (cook 315 s,
//! romeojuliet 711 s on foot) and 0 of the 44 quests without one. What's missing, by batch blocker:
//! - dead stages (15 quests): a stage with no transition out. Stage 0 of upass and elemental_workshop has 0 transitions
//!   (unverified: progress isn't one plain varp, bit-packed or several varps?); legends/death stage 0 and arthur 1,2,4 likewise;
//!   mid-quest dead stages (blackarmgang 1, crest 4, hazeelcult 4, ikov 2, itexam 2, itwatchtower 2, scorpcatcher 3,
//!   tree 4) are progress set by a path the walker doesn't follow (unverified guess: timers, login triggers, other varps).
//! - dialogue (dragon, grail, murder, tbwt, troll): the path's p_choice text isn't on screen (conditional options,
//!   multi-page menus, an option chosen earlier in the same chat); the runner needs to re-plan per menu, not per path.
//! - targets (arena, biohazard, desertrescue, fluffs, priestperil, itgronigen, zanaris): npc op / use-on-npc time out
//!   with the npc not visible: script-spawned npcs, instanced or wrong-floor spawns; the graph has no position for them.
//! - item sources (druidspirit silver_sickle, hero lava_eel, eadgar thistle potion, totem tribal_totem): multi-step
//!   crafts the source index doesn't chain (more than two levels, or skill steps).
//! - `requires` overmatches: any other quest's varp the quest's handlers read counts (elena lists biohazard), so it's a
//!   hint, not a prerequisite list.
//! - never run on foot in a batch, and never run under quest::role's failure budget / MAX_STAGE.
//! 2026-11-21 follow-up: `auto:hazeelcult` is in ORDER (first auto quest). Its "dead stage 4" was verified: not an
//! unfollowed path but the journal parser collapsing the side branch (`if (%hazeelcult_side = evil) {...} else {...}`,
//! each with its own progress chain) into one stage; gen-guides now splits such a branch ("side" stages), and
//! `override_hazeel` covers the valves/raft, the armour drop, Ceril upstairs and the cupboard. The other two closest
//! quests are out of the Steels' reach, not generator bugs: crest needs 59 magic (all four blast spells on Chronozon,
//! `%crest_spells_levers_gauntlets`), 40 mining/smithing/crafting and a level-170 demon; viking needs 40 woodcutting,
//! 40 crafting, 25 fletching (viking_olaf.rs2), and its seven trials run on varps the graph doesn't track (its progress
//! varp only has 0 / 1..9 / 10: Brundt's talks).
//! 2026-11-21 (2): `auto:junglepotion` in ORDER. Five general generator fixes, found on the quests the Steels can do:
//! - journals of independent top-level `if`s (gen-guides "new_if"; Tree Gnome Village, Biohazard, Dragon Slayer): each
//!   progress value goes to the last stage shown at it, not to the first of an else-if chain;
//! - code after a `switch` whose arm falls through (Observatory's constellation switch, then `= ^itgronigen_complete`);
//! - label/queue parameter lists were glued onto the first statement (`(int $n)\nif (...)` read as a bare return);
//! - label/proc arguments bound to their parameters (`@trufitus_give_herb(snake_weed, ...)` checks `$herb`), and a
//!   switch on a bound argument walks only its own arm;
//! - item sources through nested procs and `inv_setslot` (identify a herb), with the held item as the source's need.
//! Still out of reach, closest first: itgronigen (no source for soda ash → molten glass; the telescope and lens mould
//! are past a dungeon ladder with a chat, a chest key and the keep gate), cog (rat cage behind `ctratgatec` + rat
//! poison, blue cog area not in web walking), arthur (Gawain/Lancelot open from 0 only, no source for the black
//! candle), death (two progress varps, one journal), tree (warlord level 112).
//! Next useful step: the next quests by batch distance whose requirements the Steels meet; re-run `auto-batch.py` first.
//! Alternatively use the graph as a draft generator for hand specs (ids, tiles, choices) rather than as the runtime.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

use serde::Deserialize;

use super::{Do, Done, LocOp, Quest};
use crate::world::World;

#[derive(Deserialize)]
struct Graph { quests: HashMap<String, Q> }

#[derive(Deserialize)]
struct Q {
    stages: Vec<Vec<i64>>,
    trans: Vec<T>,
    #[serde(default)] items: HashMap<String, Vec<Src>>,
    #[serde(default)] objs: HashMap<String, Option<u16>>,
}

#[derive(Deserialize, Clone)]
struct T {
    frm: i64,
    #[serde(default)] to: i64,
    /// the path checks the progress varp (false: it "opens" from any value, so it's a last resort)
    #[serde(default = "yes")] qg: bool,
    kind: String,
    #[serde(default)] choices: Vec<String>,
    #[serde(default)] needs: HashMap<String, u32>,
    id: Option<u16>,
    #[serde(default)] at: Vec<(u8, i32, i32)>,
    #[serde(default)] used: Option<String>,
    #[serde(default)] msgs: Vec<String>,
    #[serde(default)] guards: Vec<serde_json::Value>,
}

fn yes() -> bool { true }

#[derive(Deserialize, Clone)]
struct Src {
    how: String,
    #[serde(default)] kind: Option<String>,
    #[serde(default)] id: Option<u16>,
    #[serde(default)] slot: Option<usize>,
    #[serde(default)] at: Vec<(u8, i32, i32)>,
    #[serde(default)] used: Option<String>,
    #[serde(default)] choices: Vec<String>,
    #[serde(default)] needs: HashMap<String, u32>,
    #[serde(default)] frm: Option<Vec<i64>>,
}

fn graph() -> Option<&'static Graph> {
    static G: OnceLock<Option<Graph>> = OnceLock::new();
    G.get_or_init(|| {
        let here = std::path::PathBuf::from("bots/data/quest-graph.json");
        let p = if here.exists() { here } else { std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/quest-graph.json")) };
        let t = std::fs::read_to_string(&p).ok()?;
        serde_json::from_str(&t).map_err(|e| eprintln!("[quest::auto] {}: {e}", p.display())).ok()
    }).as_ref()
}

/// Recipes: items made through an interface button (spinning, the mill's hopper) the static graph can't follow from a
/// handler. obj name → (want n, World) → the next step toward holding n, or None to fall back to the graph's sources.
pub type Recipe = fn(u32, &World) -> Option<Do>;
const RECIPES: &[(&str, Recipe)] = &[("ball_of_wool", recipe_wool), ("pot_flour", recipe_flour)];

/// a pot, grain from the wheat field, the Lumbridge mill (quest::cook's MILL chain)
fn recipe_flour(n: u32, w: &World) -> Option<Do> {
    use super::cook::*;
    if w.inv.count(FLOUR) >= n { return None; }
    if !w.has(POT) { return Some(Do::Take { obj: POT, spots: POT_SPOTS }); }
    if !w.has(GRAIN) { return Some(Do::OpLocAny { loc: WHEAT, op: 2, at: WHEAT_AT, gives: GRAIN }); }
    Some(Do::Chain(MILL))
}

/// shears → shear the sheep → spin at the Lumbridge castle wheel (quest::sheep's batch without the hand-in)
fn recipe_wool(n: u32, w: &World) -> Option<Do> {
    use super::sheep::*;
    let (balls, wool) = (w.inv.count(BALL), w.inv.count(WOOL));
    if balls >= n { return None; }
    if wool > 0 && (balls + wool >= n || w.free_slots() == 0) { return Some(Do::UseOnLocAll { loc: SPINNING_WHEEL, at: AT_WHEEL, stand: STAND_WHEEL, obj: WOOL }); }
    if !w.has(SHEARS) { return Some(Do::Take { obj: SHEARS, spots: SHEARS_SPOTS }); }
    Some(Do::UseOnNpcOnce { npc: SHEEP, obj: SHEARS, at: AT_SHEEP, r: 10 })
}

/// a per-quest puzzle override: Some(step) takes the stage over
pub type Override = fn(&str, usize, &World) -> Option<Do>;
const OVERRIDES: &[(&str, Override)] = &[("cog", override_cog), ("hazeelcult", override_hazeel), ("junglepotion", override_jungle)];
/// items an override needs kept (not banked by the bank-first rule)
const OVERRIDE_KEEP: &[(&str, &[u16])] = &[("cog", &[1925, 1929]), ("hazeelcult", &[hazeel::ARMOUR]), ("junglepotion", &jungle::ANTIPOISON)];

/// Hazeel Cult, the good side (Clivet refused: the graph's shortest choice). Journal stages (quests.json, gen-guides'
/// side split): 0 Ceril, 1 Clivet, 2 Clivet again, 3..=6 the evil side (never taken), 7 = progress 4 good ("he jumped
/// onto a raft"), 8 = 6 good (armour dropped), 9 = 7 good (evidence). What the static graph can't see:
/// - the hideout is reached only by the sewer raft, and only with all five valves set (`%hazeelcult_valves`, a bit per
///   valve, never sent to the client; quest_hazeelcult.rs2 `count_correct_valves`): every visit turns all five
///   (idempotent: valve 3 left, the others right) and then boards the raft;
/// - Alomone's death drops the armour (`defeat_alomone_hazeel_cultist`): `Do::Kill` loots it, and kills him again if
///   it was lost (the drop comes back while nobody holds one);
/// - Ceril takes it only upstairs (`ceril_give_armour`: on level 0 he says "come upstairs" and returns);
/// - the evidence is the upstairs cupboard (open, then search), with Ceril and Jones within 6: both spawn beside it.
/// The way out of the hideout or a sewer island is any raft but the entrance one (`hazeel::escape_actions`).
fn override_hazeel(_id: &str, stage: usize, w: &World) -> Option<Do> {
    use hazeel::*;
    if let Some(r) = way_out(w) { return Some(r); }
    let hideout = in_hideout(w);
    match stage {
        7 if hideout => Some(Do::Kill { npc: ALOMONE, at: AT_ALOMONE, drop: ARMOUR }),
        7 => Some(Do::Chain(INTO_HIDEOUT)),
        8 if !w.has(ARMOUR) && hideout => Some(Do::Kill { npc: ALOMONE, at: AT_ALOMONE, drop: ARMOUR }),
        8 if !w.has(ARMOUR) && !w.bank_seen => Some(Do::Withdraw { obj: ARMOUR, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }),
        8 if !w.has(ARMOUR) && w.bank.count(ARMOUR) > 0 => Some(Do::Withdraw { obj: ARMOUR, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }),
        8 if !w.has(ARMOUR) => Some(Do::Chain(INTO_HIDEOUT)),
        _ if hideout => Some(Do::Locs { at: here(w), r: 40, steps: &[LocOp { loc: RAFT, x: RAFT_BACK.0, z: RAFT_BACK.1, op: 1, done: Done::Chat }] }),
        8 => Some(Do::Talk { npc: CERIL, at: AT_CERIL_UP, choices: &[] }),
        9 => Some(match w.loc_changed(CUPBOARD_AT.1, CUPBOARD_AT.2) {
            // the search's mesbox, clicked through, runs the rest (Ceril, Jones, the reward)
            Some(CUPBOARD_OPEN) => Do::OpLoc { loc: CUPBOARD_OPEN, op: 1, at: CUPBOARD_AT, gets: None },
            _ => Do::OpLocOnce { loc: CUPBOARD_SHUT, op: 1, at: CUPBOARD_AT, timeout: 4 },
        }),
        _ => None,
    }
}

/// a raft out of a sewer island (any stage), as a step
fn way_out(w: &World) -> Option<Do> {
    let (x, z) = hazeel::island_raft(w)?;
    Some(Do::Locs { at: here(w), r: 40, steps: spots_raft(x, z) })
}
fn spots_raft(x: i32, z: i32) -> &'static [super::LocOp] {
    static S: LazyLock<Mutex<HashMap<(i32, i32), &'static [super::LocOp]>>> = LazyLock::new(Default::default);
    *S.lock().unwrap().entry((x, z)).or_insert_with(|| Box::leak(Box::new([super::LocOp { loc: hazeel::RAFT, x, z, op: 1, done: Done::Chat }])))
}
fn here(w: &World) -> (u8, i32, i32) { w.pos().map(|(x, z, l)| (l, x, z)).unwrap_or((0, 3222, 3218)) }

/// Hazeel Cult's places and ids (quest_hazeelcult.rs2; maps m40_50, m40_51 L1, m40_151; pack/{loc,npc,obj}.pack)
pub mod hazeel {
    use super::super::Link;
    use crate::world::World;
    pub const ARMOUR: u16 = 2405; // carnillean_armour
    pub const ALOMONE: u16 = 891;
    pub const AT_ALOMONE: (u8, i32, i32) = (0, 2609, 9670);
    pub const CERIL: u16 = 885;
    /// Ceril's upstairs spawn (his level-0 one sends us upstairs without taking the armour)
    pub const AT_CERIL_UP: (u8, i32, i32) = (1, 2573, 3268);
    pub const CUPBOARD_SHUT: u16 = 2850; // hazeelcbshut, m40_51 L1 13,3
    pub const CUPBOARD_OPEN: u16 = 2851;
    pub const CUPBOARD_AT: (u8, i32, i32) = (1, 2573, 3267);
    pub const RAFT: u16 = 2849; // hazeelsewerraft
    /// the entrance raft (0_40_151_7_15): with all five valves right it lands at the hideout (0_40_151_46_28)
    pub const RAFT_IN: (i32, i32) = (2567, 9679);
    /// the hideout's raft: back to the entrance (0_40_151_7_16)
    pub const RAFT_BACK: (i32, i32) = (2606, 9693);
    /// the islands' rafts (each goes back to the entrance) and where a short raft trip lands beside them
    const ISLANDS: [((i32, i32), (i32, i32)); 4] = [((2578, 9687), (2574, 9686)), ((2593, 9694), (2587, 9694)),
        ((2599, 9712), (2598, 9711)), ((2616, 9725), (2614, 9725))];
    // sewervalve1..5 (2844..=2848, m40_50): valve 3 sets its bit on op1 (Turn-left), the others on op2 (Turn-right)
    const fn valve(loc: u16, op: u8, x: i32, z: i32) -> Link {
        Link::OpLocTalk { loc, op, at: (0, x, z), choices: &[] }
    }
    pub const INTO_HIDEOUT: &[Link] = &[
        valve(2844, 2, 2562, 3247), valve(2845, 2, 2572, 3263), valve(2846, 1, 2585, 3245), valve(2847, 2, 2597, 3263),
        valve(2848, 2, 2609, 3243),
        // "The raft washes up the sewer, past the islands until it reaches the end of the sewer passage." (a mesbox)
        Link::OpLocTalk { loc: RAFT, op: 1, at: (0, RAFT_IN.0, RAFT_IN.1), choices: &[] },
    ];
    fn pos(w: &World) -> Option<(i32, i32)> { w.pos().filter(|p| p.2 == 0).map(|p| (p.0, p.1)) }
    /// the cult hideout (Alomone, the cultists, the hideout raft): reached only by the raft. Inside m40_151 (z from 9664):
    /// m40_150 below is the Clock Tower dungeon, whose bots must not be sent to this raft
    use super::super::boxes::Area;
    /// this quest's boxes (quest::boxes checks them against the map)
    pub const BOXES: &[&Area] = &[&HIDEOUT];
    pub const HIDEOUT: Area = Area::region("auto::hazeel::in_hideout", &[(0, 2598, 2623, 9664, 9700)], &[AT_ALOMONE],
        "the hideout's halls and Alomone's room");
    pub fn in_hideout(w: &World) -> bool { HIDEOUT.at(w) }
    /// on a sewer island (a raft trip with some valves wrong): its raft
    pub fn island_raft(w: &World) -> Option<(i32, i32)> {
        let (x, z) = pos(w)?;
        ISLANDS.iter().find(|((ix, iz), _)| (x - ix).abs().max((z - iz).abs()) <= 3).map(|(_, r)| *r)
    }
    /// on another quest but left in the hideout or on an island (a relog, a STUCK): the raft back to the entrance
    pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
        use crate::exec::{Action, Cond};
        let (x, z) = if in_hideout(w) { RAFT_BACK } else { island_raft(w)? };
        Some(vec![
            Action::OpLoc { op: 1, id: RAFT, x, z, until: Cond::ChatOpen, timeout: 30, resend: 10 },
            Action::Dialog { choices: vec![], until: Cond::Lacks(u16::MAX), timeout: 30 },
        ])
    }
}

/// Clock Tower, placing the four cogs (progress 1..=4). What the static graph can't see:
/// - which spindles already have a cog: `%cog_bits`, but the journal lists each ("I have successfully placed the Blue
///   Cog on its spindle"), so the journal decides;
/// - one cog at a time ("The cogs are too heavy to carry more than one"): place the held cog, or drop it when its
///   spindle is done (a respawned spare);
/// - the black cog is red hot (`[opobj3,blackcog]` needs `%cog_bits` cooled or worn ice gloves): pour a bucket of water
///   on it first (`[opobju,blackcog]`), the bucket filled at the nearest sink.
/// Jungle Potion: the Rogue's Purse grows only in the cave under Karamja (quest_junglepotion.rs2), and neither way in
/// nor out is in web walking: `[oploc2,pothole_cave_entrance]` (a "Would you like to enter the caves?" choice, then
/// p_telejump into the cave) and `[oploc1,jp_caverocksout]` (a mesbox, then p_telejump out). Inside, the graph's own
/// step picks the herb (oploc2 on rogues_purse_cave_full; the cave walks fine).
///
/// Poison (2026-11-22: Ula, Ada, Zed, Tam, Lux, Ned Steel died beside Trufitus): the tribesmen by the snake vine
/// (m43_47 spawns 2771,3014 and 2773,3017; tribesman `poison_severity=55`, poison.rs2: (sev + 4) / 5 damage every 30
/// ticks, ~330 hp in all) poison a Steel picking the snake weed, and the poison kills it at the next stop. Drink an
/// antipoison when poisoned (`%poison = min(%poison, -5)`: cured, ~90 s immune), and carry one from Jiminua's Jungle
/// Store in the village (karamja.inv `junglestore` stock14) for every herb stage.
///
/// Stage 0 holding the unidentified snake weed is progress 2 (`^junglepotion_found_snake_weed`): with that herb held the
/// journal shows only the shared header ("I spoke to Trufitus ...", `else if (inv_total(inv, unidentified_snake_weed) = 0)`
/// hides the rest), which quests.json lists under stage 0, so the Steels talked to Trufitus with the start choices and
/// got his "Of course!" menu (6 dialogue STUCKs, 2026-11-22). Identify it: the journal then reads stage 2.
fn override_jungle(_id: &str, stage: usize, w: &World) -> Option<Do> {
    use jungle::*;
    if poisoned(w) {
        if let Some(&o) = ANTIPOISON.iter().find(|o| w.has(**o)) {
            return Some(Do::OpHeld { obj: o, at: None, r: 0, done: Done::Msg(DRANK) });
        }
    }
    if stage == 0 && w.has(UNID_SNAKE) {
        return Some(Do::OpHeld { obj: UNID_SNAKE, at: None, r: 0, done: Done::Has(SNAKE) });
    }
    // progress 4/6/8/10 holding only the unidentified herb reads as 3/5/7/9 (the journal's `else` branch repeats the "I
    // need to pick" line): identify it, then the journal reads the found stage. Searching again picked one more each time,
    // until a full pack got "no place to store it" (Bo, Cy, Fen, Sol, Mae Steel at the palm, 28/28, 2026-11-22). Progress
    // 10 with the unidentified purse, outside the cave, fell through to the graph's in-cave pick: "no path from (0, 2823,
    // 3120) to loc0,2850,9476" (Kit Steel, 2026-11-22)
    if let Some(&(_, unid, _)) = HERBS.iter().find(|(get, unid, _)| *get == stage && matches!(stage, 3 | 5 | 7 | 9) && w.has(*unid)) {
        return Some(Do::OpHeld { obj: unid, at: None, r: 0, done: Done::Has(unid + 1) });
    }
    // the surplus of herbs already given (those extra searches): drop them, they fill the pack the next herb needs
    let given = HERBS.iter().filter(|(get, ..)| stage >= get + 2 && stage <= 11).count();
    let junk = &HERB_OBJS[..2 * given];
    if junk.iter().any(|o| w.has(*o)) { return Some(Do::DropAll { objs: junk }); }
    let purse = w.has(UNID_PURSE) || w.has(PURSE);
    if in_cave(w) {
        // stage 9 = ^junglepotion_get_rogues_purse, 10 = found (and lost since: the wall gives another from 9 up): pick
        // it here; anything else (picked, or relogged in here): out
        if matches!(stage, 9 | 10) && !purse { return None; }
        return Some(Do::OpLocChoose { loc: ROCKS_OUT.0, op: 1, x: ROCKS_OUT.1, z: ROCKS_OUT.2, at: ROCKS_OUT_AT, choices: &[], land: OUT_LAND });
    }
    // the herb stages: an antipoison from the village store first, when the coins are carried (Karamja has no bank: coins
    // from the bank or the treasury would be a trip off the island), with a margin for a dearer low-stock price
    if (1..=10).contains(&stage) && !ANTIPOISON.iter().any(|o| w.has(*o)) && w.inv.count(crate::ids::COINS) >= ANTIPOISON_COINS {
        return Some(Do::Buy { npc: JIMINUA, at: AT_JIMINUA, obj: ANTIPOISON[0], slot: ANTIPOISON_SLOT });
    }
    if matches!(stage, 9 | 10) && !purse {
        return Some(Do::OpLocChoose { loc: POTHOLE.0, op: 2, x: POTHOLE.1, z: POTHOLE.2, at: POTHOLE_AT, choices: &["Yes, I'll enter the cave."], land: CAVE_LAND });
    }
    None
}

/// Jungle Potion's cave (map m44_148; locs from m44_48 / m44_148, ids from pack/{loc,obj}.pack)
pub mod jungle {
    use crate::world::World;
    pub const POTHOLE: (u16, i32, i32) = (2584, 2824, 3118); // pothole_cave_entrance, m44_48 8,46
    pub const POTHOLE_AT: (u8, i32, i32) = (0, 2824, 3117);
    pub const CAVE_LAND: (i32, i32) = (2830, 9520); // p_telejump(0_44_148_14_48)
    pub const ROCKS_OUT: (u16, i32, i32) = (2585, 2830, 9522); // jp_caverocksout, m44_148 14,50
    pub const ROCKS_OUT_AT: (u8, i32, i32) = (0, 2830, 9521);
    pub const OUT_LAND: (i32, i32) = (2823, 3120); // p_telejump(0_44_48_7_48)
    pub const UNID_PURSE: u16 = 1533; // unidentified_rogues_purse
    pub const PURSE: u16 = 1534; // rogues_purse
    pub const UNID_SNAKE: u16 = 1525; // unidentified_snake_weed
    pub const SNAKE: u16 = 1526; // snake_weed
    /// (the `^junglepotion_get_x` stage, unidentified, identified = unidentified + 1), pack/obj.pack
    pub const HERBS: [(usize, u16, u16); 5] = [(1, 1525, 1526), (3, 1527, 1528), (5, 1529, 1530), (7, 1531, 1532), (9, 1533, 1534)];
    /// HERBS' objs in stage order: the first 2n are the herbs of the first n stages
    pub const HERB_OBJS: [u16; 10] = [1525, 1526, 1527, 1528, 1529, 1530, 1531, 1532, 1533, 1534];
    /// 3doseantipoison, 2doseantipoison, 1doseantipoison, 4doseantipoison (pack/obj.pack); bought as 3 doses
    pub const ANTIPOISON: [u16; 4] = crate::quest::survive::ANTIPOISON;
    /// Jiminua (560, m43_48 15,50, indoors), shop_keeper of `junglestore`; antipoison is stock14 → slot 13
    pub const JIMINUA: u16 = 560;
    pub const AT_JIMINUA: (u8, i32, i32) = (0, 2767, 3122);
    pub const ANTIPOISON_SLOT: usize = 13;
    /// carried coins that buy one: cost 288 × the store's shop_sell_multiplier 1500 / 1000 (karamja.npc) = 432, plus a
    /// margin for the low-stock price
    pub const ANTIPOISON_COINS: u32 = 600;
    /// consume_messages.dbrow antipoison_potion_consume_messages
    pub const DRANK: &str = "You drink some of your antipoison potion";
    /// poison still due (World::poison, tracked from its hits: severity 55 reads as 55 from its first 11-damage hit and
    /// lasts its 55 × 30 ticks, ~16 min; a drink or a death ends it)
    pub fn poisoned(w: &World) -> bool { w.poison_left() > 0 }
    /// this quest's boxes (quest::boxes checks them against the map)
    pub const BOXES: &[&super::super::boxes::Area] = &[&CAVE];
    pub const CAVE: super::super::boxes::Area = super::super::boxes::Area::region("auto::jungle::in_cave", &[(0, 2816, 2879, 9472, 9535)],
        &[(0, CAVE_LAND.0, CAVE_LAND.1), ROCKS_OUT_AT], "the cave's passages");
    pub fn in_cave(w: &World) -> bool { CAVE.at(w) }
    /// a Steel left in the cave (another quest's turn, a relog): climb the rocks out
    pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
        use crate::exec::{Action, Cond};
        if !in_cave(w) { return None; }
        Some(vec![
            Action::OpLoc { op: 1, id: ROCKS_OUT.0, x: ROCKS_OUT.1, z: ROCKS_OUT.2, until: Cond::ChatOpen, timeout: 30, resend: 10 },
            Action::Dialog { choices: vec![], until: Cond::Near(OUT_LAND.0, OUT_LAND.1, 0), timeout: 30 },
        ])
    }
}

fn override_cog(_id: &str, stage: usize, w: &World) -> Option<Do> {
    const BUCKET: u16 = 1925;
    const WATER: u16 = 1929;
    const SINK: (u16, i32, i32) = (874, 2591, 3188); // sink2 east of the tower
    // (colour, cog, spindle loc, spindle spot, cog spawn): gen-quest-graph's positions
    const COGS: [(&str, u16, u16, (u8, i32, i32), (u8, i32, i32)); 4] = [
        ("blue", 22, 32, (1, 2569, 3240), (0, 2574, 9633)),
        ("white", 20, 31, (2, 2567, 3241), (0, 2577, 9655)),
        ("red", 23, 29, (0, 2568, 3243), (0, 2583, 9613)),
        ("black", 21, 30, (0, 2570, 9642), (0, 2613, 9639)),
    ];
    const DROP: [&[u16]; 4] = [&[22], &[20], &[23], &[21]];
    if stage != 1 { return None; }
    let j = super::db().map(|d| super::journal_text(w, d)).unwrap_or_default();
    // the journal's interface text may be gone (closed since it was read): then nothing counts as placed yet, the cogs
    // go blue → white → red → black, and a spindle that's already done says so ("already placed": the spare is dropped
    // once the journal shows it). Bailing out here let the graph pick the hot black cog first on a fresh account.
    let placed = |c: &str| j.contains(&format!("successfully placed the {c} cog"));
    // holding a cog: onto its spindle, or drop a spare
    for (i, (c, cog, pole, pole_at, _)) in COGS.iter().enumerate() {
        if w.has(*cog) {
            let spare = placed(c) || (w.recent.iter().rev().take(4).any(|(_, t)| t.contains("already placed a cog")));
            return Some(if spare { Do::DropAll { objs: DROP[i] } } else { Do::UseOnLoc { obj: *cog, loc: *pole, at: *pole_at } });
        }
    }
    // the refusal and the cooling are mesboxes (interface text, not game messages): look in both
    let recent = |m: &str| w.recent.iter().rev().take(12).any(|(_, t)| t.contains(m)) || w.texts.values().any(|t| t.contains(m));
    for (c, cog, _, _, spawn) in COGS.iter() {
        if placed(c) { continue; }
        // the hot cog: water on it once the take was refused (and not since cooled)
        if *c == "black" && recent("red hot") && !recent("cools down") {
            if w.has(WATER) { return Some(Do::UseOnObj { obj: WATER, onto: *cog, at: *spawn, done: Done::Msg("cools down") }); }
            if w.has(BUCKET) { return Some(Do::UseOnLocAt { obj: BUCKET, loc: SINK.0, x: SINK.1, z: SINK.2, at: (0, SINK.1, SINK.2 + 1), r: 2, done: Done::Has(WATER) }); }
            return Some(Do::Withdraw { obj: BUCKET, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR });
        }
        return Some(Do::TakeAt { obj: *cog, at: *spawn });
    }
    None
}

thread_local! { static CURRENT: RefCell<&'static str> = const { RefCell::new("") }; }
/// quest::plan sets this before calling a quest's step (the step fn has no id argument)
pub fn set_current(id: &'static str) { CURRENT.with(|c| *c.borrow_mut() = id); }

/// "auto:<id>" → a Quest whose step runs the compiled graph (leaked once per id)
pub fn quest(id: &str) -> Option<&'static Quest> {
    static Q: LazyLock<Mutex<HashMap<String, &'static Quest>>> = LazyLock::new(Default::default);
    graph()?.quests.get(id)?;
    let mut m = Q.lock().unwrap();
    Some(*m.entry(id.to_string()).or_insert_with(|| {
        let id: &'static str = Box::leak(id.to_string().into_boxed_str());
        Box::leak(Box::new(Quest { id, step }))
    }))
}

/// every obj this quest's graph knows (needed, used, a source's input): the bank-first rule keeps them
pub fn keep(id: &str) -> &'static [u16] {
    static K: LazyLock<Mutex<HashMap<String, &'static [u16]>>> = LazyLock::new(Default::default);
    let Some(q) = graph().and_then(|g| g.quests.get(id)) else { return &[] };
    let mut m = K.lock().unwrap();
    m.entry(id.to_string()).or_insert_with(|| {
        let mut v: Vec<u16> = q.objs.values().flatten().copied().collect();
        // + what an override uses (Clock Tower's bucket: banked by the bank-first rule, withdrawn again, 25 times)
        if let Some((_, k)) = OVERRIDE_KEEP.iter().find(|(q, _)| *q == id) { v.extend_from_slice(k); }
        Box::leak(v.into_boxed_slice())
    })
}

/// `&'static` strings/slices for the Do steps, leaked once each
fn s(x: &str) -> &'static str {
    static S: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Default::default);
    let mut m = S.lock().unwrap();
    m.entry(x.to_string()).or_insert_with(|| Box::leak(x.to_string().into_boxed_str()))
}
fn ss(v: &[String]) -> &'static [&'static str] {
    static S: LazyLock<Mutex<HashMap<Vec<String>, &'static [&'static str]>>> = LazyLock::new(Default::default);
    let key = v.to_vec();
    if let Some(x) = S.lock().unwrap().get(&key) { return x; }
    let leaked: &'static [&'static str] = Box::leak(v.iter().map(|x| s(x)).collect::<Vec<_>>().into_boxed_slice());
    S.lock().unwrap().insert(key, leaked);
    leaked
}
fn spots(v: &[(u8, i32, i32)]) -> &'static [(u8, i32, i32)] {
    static S: LazyLock<Mutex<HashMap<Vec<(u8, i32, i32)>, &'static [(u8, i32, i32)]>>> = LazyLock::new(Default::default);
    let key = v.to_vec();
    if let Some(x) = S.lock().unwrap().get(&key) { return x; }
    let leaked: &'static [(u8, i32, i32)] = Box::leak(v.to_vec().into_boxed_slice());
    S.lock().unwrap().insert(key, leaked);
    leaked
}

/// the spawn nearest to us (same level first)
fn nearest(w: &World, at: &[(u8, i32, i32)]) -> Option<(u8, i32, i32)> {
    let me = w.pos().unwrap_or((3222, 3218, 0));
    at.iter().copied().min_by_key(|(l, x, z)| ((*l != me.2) as i32 * 100_000) + (x - me.0).abs().max((z - me.1).abs()))
}

fn obj_id(q: &Q, name: &str) -> Option<u16> { q.objs.get(name).copied().flatten() }

fn missing(q: &Q, w: &World, needs: &HashMap<String, u32>, used: &Option<String>) -> Vec<String> { missing_x(q, w, needs, used, 1) }
fn missing_x(q: &Q, w: &World, needs: &HashMap<String, u32>, used: &Option<String>, k: u32) -> Vec<String> {
    let mut m: Vec<String> = needs.iter().filter(|(o, n)| obj_id(q, o).is_none_or(|i| w.inv.count(i) < **n * k)).map(|(o, _)| o.clone()).collect();
    if let Some(u) = used { if obj_id(q, u).is_none_or(|i| !w.has(i)) && !m.contains(u) { m.push(u.clone()); } }
    m.sort();
    m
}

/// a transition we can act on now: its trigger turned into a step
fn act(q: &Q, w: &World, t: &T) -> Option<Do> {
    let id = t.id?;
    // a held item needs no place (opheld*: use it where we stand)
    let here = w.pos().map(|(x, z, l)| (l, x, z)).unwrap_or((0, 3222, 3218));
    let at = if t.kind.starts_with("opheld") { here } else { nearest(w, &t.at)? };
    let used = t.used.as_deref().and_then(|u| obj_id(q, u));
    let done = t.msgs.last().map(|m| Done::Msg(s(&m.chars().take(40).collect::<String>()))).unwrap_or(Done::Chat);
    let op = |k: &str| k.trim_start_matches(|c: char| c.is_alphabetic()).parse::<u8>().unwrap_or(1);
    Some(match t.kind.as_str() {
        "opnpc1" | "apnpc1" | "opnpc3" | "opnpc4" | "opnpc5" => Do::Talk { npc: id, at, choices: ss(&t.choices) },
        // op2 is "Attack" on a fighting npc but often "Talk-to" on a quest npc: fight only what has combat stats and no
        // dialogue on the path (the batch: Fight Arena's, Chompy Bird's, Tourist Trap's op2 npcs timed out as kills)
        "opnpc2" if !t.choices.is_empty() || !super::survive::combat().contains_key(&id) => Do::Fight { npc: id, at, choices: ss(&t.choices) },
        "opnpc2" | "ai_queue3" => Do::Clear { npc: id, at, r: 8 },
        "opnpcu" | "apnpcu" => Do::UseOnNpcOnce { npc: id, obj: used?, at, r: 8 },
        // UseOnLoc walks to the loc's own reach (UseOnLocAt stood on the loc's tile: Clock Tower's red pole timed out)
        "oplocu" | "aplocu" => Do::UseOnLoc { obj: used?, loc: id, at },
        k if k.starts_with("oploc") || k == "aploc1" => Do::OpLocOnce { loc: id, op: op(k), at, timeout: 12 },
        k if k.starts_with("opobj") => Do::TakeAt { obj: id, at },
        "opheldu" => Do::UseOnHeld { obj: used?, onto: id, done },
        k if k.starts_with("opheld") => Do::OpHeld { obj: id, at: None, r: 0, done },
        _ => return None,
    })
}

/// a step toward holding `o` (bank, then its sources), or None
fn get(q: &Q, w: &World, vals: &[i64], o: &str, depth: u8) -> Option<Do> { get_n(q, w, vals, o, 1, depth) }
fn get_n(q: &Q, w: &World, vals: &[i64], o: &str, n: u32, depth: u8) -> Option<Do> {
    let oid = obj_id(q, o)?;
    if !w.bank_seen || w.bank.count(oid) > 0 {
        return Some(Do::Withdraw { obj: oid, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR });
    }
    if let Some((_, r)) = RECIPES.iter().find(|(name, _)| *name == o) {
        if let Some(d) = r(n, w) { return Some(d); }
    }
    let srcs = q.items.get(o)?;
    // quest-internal sources open at this stage first; then buy (coins), take, gather/use, kill
    // cost = tiles to the nearest spawn + a per-kind cost (a kill or a gather takes a while; quest-internal first)
    let me = w.pos().unwrap_or((3222, 3218, 0));
    let dist = |s: &Src| s.at.iter().map(|(l, x, z)| (x - me.0).abs().max((z - me.1).abs()) + if *l as i32 != me.2 as i32 { 30 } else { 0 })
        .min().unwrap_or(100_000);
    let rank = |s: &Src| dist(s) + match s.how.as_str() {
        "quest" => 0, "buy" => 30, "take" => 20, "kill" => 150,
        _ if s.used.is_some() => 40, _ => 60,
    };
    let mut order: Vec<&Src> = srcs.iter()
        .filter(|s| s.how != "quest" || s.frm.as_ref().is_none_or(|f| f.iter().any(|v| vals.contains(v))))
        .collect();
    order.sort_by_key(|s| rank(s));
    for src in order {
        // what this source itself needs: its used item and checked items, one or two levels down
        let need = missing(q, w, &src.needs, &src.used);
        if let Some(n) = need.first() {
            if depth >= 2 || n == o { continue; }
            if let Some(d) = get(q, w, vals, n, depth + 1) { return Some(d); }
            continue;
        }
        let held = src.how.starts_with("opheld") || src.kind.as_deref().is_some_and(|k| k.starts_with("opheld"));
        let here = w.pos().map(|(x, z, l)| (l, x, z)).unwrap_or((0, 3222, 3218));
        let Some(at) = (if held { Some(here) } else { nearest(w, &src.at) }) else { continue };
        let used = src.used.as_deref().and_then(|u| obj_id(q, u));
        let d = match src.how.as_str() {
            "buy" if n > 1 => Do::BuyN { npc: src.id?, at, obj: oid, slot: src.slot.unwrap_or(0), n },
            "buy" => Do::Buy { npc: src.id?, at, obj: oid, slot: src.slot.unwrap_or(0) },
            "take" => Do::TakeAt { obj: oid, at },
            "kill" => Do::Kill { npc: src.id?, at, drop: oid },
            "quest" => match src.kind.as_deref().unwrap_or("") {
                k if k.contains("npcu") => Do::UseOnNpcOnce { npc: src.id?, obj: used?, at, r: 8 },
                k if k.contains("npc") => Do::Talk { npc: src.id?, at, choices: ss(&src.choices) },
                k if k.contains("locu") => Do::UseOnLocAt { obj: used?, loc: src.id?, x: at.1, z: at.2, at, r: 1, done: Done::Has(oid) },
                // the handler's own op (Jungle Potion's herbs are picked with op2, "Search")
                k if k.contains("loc") => Do::OpLocAny { loc: src.id?, op: k.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(1), at: spots(&[at]), gives: oid },
                "opheldu" => Do::UseOnHeld { obj: used?, onto: src.id?, done: Done::Has(oid) },
                _ => continue,
            },
            k if k.starts_with("oploc") => Do::OpLocAny { loc: src.id?, op: k[5..].parse().unwrap_or(1), at: spots(&src.at), gives: oid },
            k if k.starts_with("oplocu") || k.starts_with("aplocu") => Do::UseOnLocAt { obj: used?, loc: src.id?, x: at.1, z: at.2, at, r: 1, done: Done::Has(oid) },
            k if k.starts_with("opnpcu") => Do::UseOnNpc { obj: used?, npc: src.id?, at, gives: oid },
            k if k.starts_with("opnpc") => Do::Talk { npc: src.id?, at, choices: ss(&src.choices) },
            "opheldu" => Do::UseOnHeld { obj: used?, onto: src.id?, done: Done::Has(oid) },
            // an item op that turns the held item into this one (identify a herb: the graph's source needs it held)
            k if k.starts_with("opheld") => Do::OpHeld { obj: src.id?, at: None, r: 0, done: Done::Has(oid) },
            _ => continue,
        };
        return Some(d);
    }
    None
}

/// (quest, stage) → how often each step was planned at it: a step planned over and over without the stage moving is
/// failing (Clock Tower's red-hot black cog: "take timed out" forever while three other cogs waited), so after
/// TRIES it's skipped for a while and the next candidate gets a turn
/// Keyed per bot (the player index): a fleet-wide count made 20 Steels' first Ceril talks at Hazeel Cult stage 0 skip
/// to the next candidate, Alomone's kill in the raft-only hideout ("no path … 2609,9670", relog loops, 2026-11-21).
static TRIED: LazyLock<Mutex<HashMap<(String, usize, Option<u16>), (std::time::Instant, HashMap<String, u32>)>>> = LazyLock::new(Default::default);
const TRIES: u32 = 8;
const RESET: std::time::Duration = std::time::Duration::from_secs(600);
fn tried(id: &str, stage: usize, w: &World, d: &Do) -> u32 {
    let k = format!("{d:?}");
    TRIED.lock().unwrap().get(&(id.to_string(), stage, w.pid)).and_then(|(_, m)| m.get(&k).copied()).unwrap_or(0)
}
fn note(id: &str, stage: usize, w: &World, d: Do) -> Do {
    let mut m = TRIED.lock().unwrap();
    let e = m.entry((id.to_string(), stage, w.pid)).or_insert_with(|| (std::time::Instant::now(), HashMap::new()));
    if e.0.elapsed() > RESET { *e = (std::time::Instant::now(), HashMap::new()); }
    *e.1.entry(format!("{d:?}")).or_default() += 1;
    d
}

/// The step for this stage of an auto quest (the quest id comes from `set_current`).
pub fn step(stage: usize, w: &World) -> Do {
    let id = CURRENT.with(|c| *c.borrow());
    let wait = Do::Wait { done: Done::Chat, timeout: 5 };
    if let Some((_, f)) = OVERRIDES.iter().find(|(q, _)| *q == id) {
        if let Some(d) = f(id, stage, w) { return d; }
    }
    let Some(q) = graph().and_then(|g| g.quests.get(id)) else { return wait };
    let Some(vals) = q.stages.get(stage) else { return wait };
    // the transitions out of this stage that we can reach (a target with an id and a spawn)
    let lacks_ok = |t: &T| t.guards.iter().all(|g| {
        g.get(0).and_then(|k| k.as_str()) != Some("lacks")
            || g.get(1).and_then(|o| o.as_str()).and_then(|o| obj_id(q, o)).is_none_or(|i| !w.has(i))
    });
    // Hazeel Cult's Alomone (his death "opens" from every progress value) is in the raft-only hideout: override_hazeel
    // goes there itself at stages 7/8; from the graph he is a doomed Travel ("no path … 2609,9670")
    let reachable = |t: &T| !(id == "hazeelcult" && t.id == Some(hazeel::ALOMONE));
    let open: Vec<&T> = q.trans.iter().filter(|t| vals.contains(&t.frm) && t.id.is_some() && (!t.at.is_empty() || t.kind.starts_with("opheld")) && lacks_ok(t) && reachable(t)).collect();
    // a counter: the same trigger with the same single need at several values of this stage (hand in one per value);
    // gather them all before going (the npc takes every one we carry in one talk)
    let reps = |t: &T| -> u32 {
        if t.needs.len() != 1 || t.needs.values().next() != Some(&1) { return 1; }
        open.iter().filter(|u| u.kind == t.kind && u.id == t.id && u.needs == t.needs).count().clamp(1, 27) as u32
    };
    let mut cands: Vec<(&T, Vec<String>, u32)> = open.iter().map(|t| { let k = reps(t); (*t, missing_x(q, w, &t.needs, &t.used, k), k) }).collect();
    // fewest missing items first; then the shortest dialogue (a longer path is usually a detour)
    // fewest missing items; a transition that checks the progress varp before one that doesn't; the smallest jump
    // (a late-stage kill "open" from every value isn't the next step); the shortest dialogue
    cands.sort_by_key(|(t, m, _)| (m.len(), !t.qg, (t.to - t.frm).max(0), t.choices.len()));
    // two passes: skip steps that keep failing at this stage; if every candidate does, take the first anyway
    for pass in 0..2 {
        for (t, m, k) in &cands {
            let d = if m.is_empty() { act(q, w, t) }
                else { m.iter().filter_map(|o| get_n(q, w, vals, o, t.needs.get(o).copied().unwrap_or(1) * k, 0)).find(|d| pass == 1 || tried(id, stage, w, d) < TRIES) };
            if let Some(d) = d {
                if pass == 1 || tried(id, stage, w, &d) < TRIES { return note(id, stage, w, d); }
            }
        }
    }
    wait
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_ids_resolve_for_the_role() {
        // quest::role can put "auto:<id>" in ORDER: it resolves to the compiled runner, keyed as "<id>" in quests.json
        assert_eq!(super::super::qkey("auto:cog"), "cog");
        assert_eq!(super::super::qkey("cook"), "cook");
        if graph().is_none() { return; } // no compiled graph in this checkout
        let q = super::super::quest("auto:cog").expect("auto:cog");
        assert_eq!(q.id, "cog");
        assert!(super::super::db().is_some_and(|d| d.quests.contains_key(q.id)));
    }

    fn at(x: i32, z: i32, level: u8, items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.me.pos = Some((x, z, level));
        w.bank_seen = true;
        w
    }

    #[test]
    fn hazeel_journal_splits_the_two_sides() {
        // gen-guides' side split: the good side's progress 4/6/7 are stages 7/8/9, each read as itself, and the graph
        // gives them their own progress values (they overlap the evil side's)
        let Some(d) = super::super::db() else { return };
        let q = &d.quests["hazeelcult"];
        assert_eq!(q.stages.len(), 10);
        let text = |i: usize| q.stages[i].frags.iter().map(|l| l.join(" ")).collect::<Vec<_>>().join(" ");
        for i in 0..10 { assert_eq!(super::super::stage_of(q, &text(i)), Some(i), "stage {i}"); }
        // the good side at progress 6 also shows progress 4's struck lines: still 8
        assert_eq!(super::super::stage_of(q, &format!("{} {}", text(7), text(8))), Some(8));
        let Some(g) = graph().and_then(|g| g.quests.get("hazeelcult")) else { return };
        assert_eq!(&g.stages[7..], &[vec![4], vec![6], vec![7]]);
    }

    #[test]
    fn jungle_stages_one_value_each() {
        // gen-guides marks Jungle Potion's journal as twelve independent `if (%junglepotion = ^x)` blocks (new_if): each
        // progress value is its own stage, and every stage's lines read as that stage
        let Some(g) = graph().and_then(|g| g.quests.get("junglepotion")) else { return };
        for i in 0..12 { assert_eq!(g.stages[i], vec![i as i64], "stage {i}"); }
        assert_eq!(g.stages[12], vec![12, 13]);
        let Some(d) = super::super::db() else { return };
        let q = &d.quests["junglepotion"];
        let text = |i: usize| q.stages[i].frags.iter().map(|l| l.join(" ")).collect::<Vec<_>>().join(" ");
        for i in 0..q.stages.len() { assert_eq!(super::super::stage_of(q, &text(i)), Some(i), "stage {i}"); }
    }

    #[test]
    fn jungle_steps() {
        use super::jungle::*;
        let Some(q) = quest("junglepotion") else { return };
        set_current(q.id);
        let village = |items: &[(u16, u32)]| at(2808, 3086, 0, items);
        // progress 1: pick the snake weed (the vine's op2 "Search")
        match (q.step)(1, &village(&[])) {
            Do::OpLocOnce { loc: 2575, op: 2, .. } => {}
            d => panic!("{d:?}"),
        }
        // progress 2: identify it (the graph's opheld1 source), then hand it over
        assert_eq!((q.step)(2, &village(&[(1525, 1)])), Do::OpHeld { obj: 1525, at: None, r: 0, done: Done::Has(1526) });
        match (q.step)(2, &village(&[(1526, 1)])) {
            Do::Talk { npc: 740, .. } | Do::UseOnNpcOnce { npc: 740, obj: 1526, .. } => {}
            d => panic!("{d:?}"),
        }
        // lost the unidentified herb at progress 2: pick another (a quest-internal source, op2)
        match (q.step)(2, &village(&[])) {
            Do::OpLocAny { loc: 2575, op: 2, .. } => {}
            d => panic!("{d:?}"),
        }
        // progress 9: into the cave by the pothole, pick the purse inside, out by the rocks
        assert!(matches!((q.step)(9, &village(&[])), Do::OpLocChoose { loc: 2584, op: 2, land: CAVE_LAND, .. }));
        match (q.step)(9, &at(2830, 9520, 0, &[])) {
            Do::OpLocOnce { loc: 2583, op: 2, .. } => {}
            d => panic!("{d:?}"),
        }
        assert!(matches!((q.step)(10, &at(2850, 9478, 0, &[(UNID_PURSE, 1)])), Do::OpLocChoose { loc: 2585, op: 1, land: OUT_LAND, .. }));
        // progress 10 outside: identify, then to Trufitus
        assert_eq!((q.step)(10, &village(&[(UNID_PURSE, 1)])), Do::OpHeld { obj: UNID_PURSE, at: None, r: 0, done: Done::Has(PURSE) });
        assert!(matches!((q.step)(10, &village(&[(PURSE, 1)])), Do::UseOnNpcOnce { npc: 740, obj: PURSE, .. }));
        // found, then lost: back into the cave for another (the wall picks from progress 9 up)
        assert!(matches!((q.step)(10, &village(&[])), Do::OpLocChoose { loc: 2584, op: 2, land: CAVE_LAND, .. }));
        match (q.step)(10, &at(2830, 9520, 0, &[])) {
            Do::OpLocOnce { loc: 2583, op: 2, .. } | Do::OpLocAny { loc: 2583, op: 2, .. } => {}
            d => panic!("{d:?}"),
        }
        // progress 4 holding only the unidentified ardrigal reads as 3: identify it, don't search the palm again
        assert_eq!((q.step)(3, &village(&[(177, 1), (1527, 1)])), Do::OpHeld { obj: 1527, at: None, r: 0, done: Done::Has(1528) });
        assert_eq!((q.step)(7, &village(&[(177, 1), (1531, 3)])), Do::OpHeld { obj: 1531, at: None, r: 0, done: Done::Has(1532) });
        // progress 10 holding only the unidentified purse reads as 9: identify it (out of the cave too), don't plan the
        // in-cave wall from the surface
        assert_eq!((q.step)(9, &village(&[(177, 1), (1533, 1)])), Do::OpHeld { obj: 1533, at: None, r: 0, done: Done::Has(1534) });
        assert_eq!((q.step)(9, &at(2823, 3120, 0, &[(177, 1), (1533, 1)])), Do::OpHeld { obj: 1533, at: None, r: 0, done: Done::Has(1534) });
        // the surplus of herbs already given: dropped (snake weed and ardrigal at progress 5), the current one kept
        assert!(matches!((q.step)(5, &village(&[(177, 1), (1527, 1), (1528, 1)])), Do::DropAll { objs } if objs == &[1525, 1526, 1527, 1528]));
        assert!(!matches!((q.step)(4, &village(&[(177, 1), (1528, 1), (1527, 1)])), Do::DropAll { objs } if objs.contains(&1527)));
        assert!(!matches!((q.step)(2, &village(&[(177, 1), (1526, 1)])), Do::DropAll { .. }));
        // progress 2 with the unidentified herb held reads as stage 0 (the journal shows only the shared header): identify
        assert_eq!((q.step)(0, &village(&[(UNID_SNAKE, 1)])), Do::OpHeld { obj: UNID_SNAKE, at: None, r: 0, done: Done::Has(SNAKE) });
        // a herb stage with the coins and no antipoison: one from Jiminua first; with one held, the herb
        assert_eq!((q.step)(1, &village(&[(crate::ids::COINS, 1000)])), Do::Buy { npc: JIMINUA, at: AT_JIMINUA, obj: 175, slot: 13 });
        assert!(matches!((q.step)(1, &village(&[(crate::ids::COINS, 1000), (177, 1)])), Do::OpLocOnce { loc: 2575, .. }));
        // poisoned (the vine's tribesmen): drink whatever dose is held, before anything else
        let mut p = village(&[(UNID_SNAKE, 1), (177, 1)]);
        p.poison = Some(crate::world::Poison { sev: 55, at: 0, hits: 1 });
        assert_eq!((q.step)(0, &p), Do::OpHeld { obj: 177, at: None, r: 0, done: Done::Msg(DRANK) });
        // the antipoison is kept from the bank-first rule
        assert!(super::keep("junglepotion").contains(&175));
        // a Steel left in the cave on another quest climbs out
        assert!(escape_actions(&at(2840, 9500, 0, &[])).is_some());
        assert!(escape_actions(&village(&[])).is_none());
    }

    #[test]
    fn jungle_every_progress_value_plans_an_act() {
        // every %junglepotion value (junglepotion.constant 0..13) × whatever herb the journal's inventory branches can
        // hold, at the village and with a full pack: the stage it reads as plans an action that isn't already done before
        // it is sent. Bo Steel at 28/28 by Trufitus with the Ardrigal (progress 4) planned UseOnNpcOnce, whose until held
        // at once, and stood re-reading the journal into a LIVELOCK, then died there (2026-11-22)
        use crate::exec::{Action, Cond};
        use super::jungle::{HERBS, HERB_OBJS};
        let Some(q) = quest("junglepotion") else { return };
        set_current(q.id);
        let Some(d) = super::super::db() else { return };
        let jq = &d.quests["junglepotion"];
        // the stage the journal reads at each progress value with `held` (junglepotion_journal.rs2): a found stage
        // without its identified herb repeats the get stage's line; progress 2 with the unidentified weed shows only
        // the header (stage 0); 12 and 13 are complete (the quest list is green: Plan::Done before any step)
        let reads = |p: usize, held: &[u16]| -> Option<usize> {
            match p {
                2 if held.contains(&1525) && !held.contains(&1526) => Some(0),
                2 | 4 | 6 | 8 | 10 => Some(if held.contains(&HERBS[p / 2 - 1].2) { p } else { p - 1 }),
                12 | 13 => None,
                _ => Some(p),
            }
        };
        let unwait = |c: &Cond, w: &World| c.eval(w, 0);
        for p in 0..=13usize {
            for herb in std::iter::once(None).chain(HERB_OBJS.iter().copied().map(Some)) {
                for full in [false, true] {
                    let mut items: Vec<(u16, u32)> = vec![(177, 1)];
                    if let Some(h) = herb { items.push((h, 1)); }
                    let held: Vec<u16> = items.iter().map(|(o, _)| *o).collect();
                    let Some(stage) = reads(p, &held) else { continue };
                    assert!(stage < jq.stages.len());
                    let mut w = at(2808, 3086, 0, &items);
                    if full { for i in items.len()..28 { w.inv.slots[i] = Some((5000 + i as u16, 1)); } }
                    let d = (q.step)(stage, &w);
                    assert!(!matches!(d, Do::Wait { .. }), "progress {p} holding {held:?} (stage {stage}, full {full}): {d:?}");
                    let mut run = super::super::Run::new(q);
                    run.teleport = true;
                    match super::super::act(&mut run, &w, &HashMap::new(), "t", d.clone()) {
                        super::super::Plan::Act(v) => {
                            assert!(!v.is_empty(), "progress {p} holding {held:?} (full {full}): {d:?} planned nothing");
                            let until = match v.last().unwrap() {
                                Action::UseOnNpc { until, .. } | Action::OpHeld { until, .. } | Action::OpLoc { until, .. }
                                | Action::Shop { until, .. } | Action::Wait { until, .. } => Some(until),
                                _ => None,
                            };
                            if let Some(u) = until { assert!(!unwait(u, &w), "progress {p} holding {held:?} (full {full}): {d:?} is done before it starts: {u:?}"); }
                        }
                        super::super::Plan::Wait => panic!("progress {p} holding {held:?} (full {full}): {d:?} waits"),
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn hazeel_good_side_steps() {
        use super::hazeel::*;
        let Some(q) = quest("hazeelcult") else { return };
        set_current(q.id);
        let ardy = |items: &[(u16, u32)]| at(2580, 3250, 0, items);
        // Clivet: the graph's first options ("What do you mean?", then "You're crazy") are the good side
        match (q.step)(2, &ardy(&[])) {
            Do::Talk { npc: 893, choices, .. } => assert!(choices.iter().any(|c| c.contains("crazy")), "{choices:?}"),
            d => panic!("{d:?}"),
        }
        // progress 4 (good): the valves and the raft, then Alomone once in the hideout
        assert_eq!((q.step)(7, &ardy(&[])), Do::Chain(INTO_HIDEOUT));
        assert_eq!((q.step)(7, &at(2606, 9692, 0, &[])), Do::Kill { npc: ALOMONE, at: AT_ALOMONE, drop: ARMOUR });
        // progress 6: the armour dropped (looted by Kill), out by the hideout raft, Ceril upstairs
        assert_eq!((q.step)(8, &at(2609, 9671, 0, &[])), Do::Kill { npc: ALOMONE, at: AT_ALOMONE, drop: ARMOUR });
        match (q.step)(8, &at(2609, 9671, 0, &[(ARMOUR, 1)])) {
            Do::Locs { steps, .. } => assert_eq!((steps[0].loc, steps[0].x, steps[0].z), (RAFT, RAFT_BACK.0, RAFT_BACK.1)),
            d => panic!("{d:?}"),
        }
        assert_eq!((q.step)(8, &ardy(&[(ARMOUR, 1)])), Do::Talk { npc: CERIL, at: AT_CERIL_UP, choices: &[] });
        // lost it outside: the bank if it's there, else back in for another kill
        assert_eq!((q.step)(8, &ardy(&[])), Do::Chain(INTO_HIDEOUT));
        // progress 7: the upstairs cupboard, opened first
        assert!(matches!((q.step)(9, &at(2574, 3267, 1, &[])), Do::OpLocOnce { loc: CUPBOARD_SHUT, .. }));
        // a sewer island (some valve wrong): its raft back, whatever the stage
        match (q.step)(7, &at(2578, 9687, 0, &[])) {
            Do::Locs { steps, .. } => assert_eq!((steps[0].x, steps[0].z), (2574, 9686)),
            d => panic!("{d:?}"),
        }
        // valve 3 is turned left (op1), the others right (op2)
        let ops: Vec<u8> = INTO_HIDEOUT.iter().filter_map(|l| match l { super::super::Link::OpLocTalk { op, loc, .. } if *loc != RAFT => Some(*op), _ => None }).collect();
        assert_eq!(ops, vec![2, 2, 1, 2, 2]);
        // on another quest, left in the hideout: the raft out
        assert!(escape_actions(&at(2608, 9675, 0, &[])).is_some());
        assert!(escape_actions(&at(2566, 9683, 0, &[])).is_none());
    }

    #[test]
    fn hazeel_never_plans_the_hideout_from_the_graph() {
        let Some(q) = quest("hazeelcult") else { return };
        set_current(q.id);
        let mut w = at(2580, 3250, 0, &[]);
        w.pid = Some(7);
        // another Steel planned Ceril's talk many times: ours still talks (the skip count is per bot)
        let mut other = at(2580, 3250, 0, &[]);
        other.pid = Some(8);
        for _ in 0..TRIES + 2 { let _ = (q.step)(0, &other); }
        assert!(matches!((q.step)(0, &w), Do::Talk { npc: 885, .. }), "{:?}", (q.step)(0, &w));
        // and even after our own tries run out, no stage before 7 sends us to Alomone in the hideout
        for stage in 0..7 {
            for _ in 0..TRIES + 2 {
                let d = (q.step)(stage, &w);
                let to_hideout = match &d { Do::Clear { at, .. } | Do::Kill { at, .. } | Do::Talk { at, .. } => *at == hazeel::AT_ALOMONE, _ => false };
                assert!(!to_hideout, "stage {stage}: {d:?}");
            }
        }
    }

    #[test]
    fn cook_compiles_to_talk_then_ingredients() {
        let Some(q) = quest("cook") else { return }; // no graph in this checkout (gitignored data): nothing to test
        set_current(q.id);
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        // stage 0: the cook, "What's wrong?" → "Yes, I'll help you."
        match (q.step)(0, &w) { Do::Talk { choices, .. } => assert!(choices.iter().any(|c| c.contains("help you")), "{choices:?}"), d => panic!("{d:?}") }
        // stage 1 with nothing: the bank first, then a source per ingredient
        assert!(matches!((q.step)(1, &w), Do::Withdraw { .. }));
        w.bank_seen = true;
        let d = (q.step)(1, &w);
        assert!(!matches!(d, Do::Wait { .. }), "an ingredient source: {d:?}");
    }
}
