//! Waterfall Quest (questlist:waterfall). Content: scripts/quests/quest_waterfall/scripts/*.rs2 (quest_waterfall,
//! almera, hudon, hadley, golrie, baxtorian_book, waterfall_pillars). Reward: 13,750 Attack and Strength xp each.
//!
//! Flow: Almera → the raft to Hudon's island (Hudon talks on landing) → swim off the island (washed downstream) → the
//! Book on Baxtorian upstairs in Hadley's tourist centre, read it → Golrie's key (a crate in the Tree Gnome Village
//! dungeon) → the key on Golrie's gate, talk to him for Glarial's pebble → out of the gate → the pebble on Glarial's
//! tombstone with no weapons, armour or runes carried or worn → in the tomb: the chest (Glarial's amulet) and the coffin
//! (the urn) → 6 air, 6 earth and 6 water runes (Betty, Port Sarim) and a rope (Ned, Draynor) → raft, rope on the
//! rock, rope on the tree, the ledge door (needs the amulet) → the waterfall dungeon: Baxtorian's key (crate), the key on
//! the two doors → the puzzle room: one of each rune on each of the six pillars, the amulet on the statue (the floor
//! rises) → the urn on the chalice.
//!
//! Pockets and their exits (anything we enter must have a way out; web walking models none of these):
//! - Hudon's island (reached by raft): swim at the rock, washed downstream to `FAIL` (2527,3413).
//! - the rock and the ledge: the overhanging tree's op1 ("You slip") also washes us to `FAIL` (8 damage).
//! - the waterfall dungeon: Baxtorian's door (2575,9861) back to the ledge.
//! - Golrie's room: the gate's op1 from inside lets us out.
//! - Glarial's tomb: web walking knows its ladder.
use super::{Do, Done, Link, LocOp, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "waterfall", step };

// npcs (pack/npc.pack) and their map spawns
pub const ALMERA: u16 = 304;
pub const HUDON: u16 = 305;
pub const GOLRIE: u16 = 306;
pub const AT_ALMERA: (u8, i32, i32) = (0, 2522, 3498);
// objs (pack/obj.pack)
pub const BOOK: u16 = 292;
pub const GOLRIE_KEY: u16 = 293;
pub const PEBBLE: u16 = 294;
pub const AMULET: u16 = 295;
pub const URN: u16 = 296;
/// glarials_urn_empty_waterfall_quest: what the chalice hands back (quest_waterfall.rs2 [oplocu,baxtorian_chalice…])
const URN_EMPTY: u16 = 297;
/// the reward's diamond (waterfall_quest_complete adds 2)
const DIAMOND: u16 = 1601;
pub const BAX_KEY: u16 = 298;
pub const ROPE: u16 = 954;
pub const AIR: u16 = 556;
pub const EARTH: u16 = 557;
pub const WATER: u16 = 555;
pub const COINS: u16 = crate::ids::COINS;
// locs (pack/loc.pack) at their map tiles
const RAFT: u16 = 1987;
const AT_RAFT: (i32, i32) = (2509, 3493);
const ROCK: u16 = 1996;
const AT_ROCK: (i32, i32) = (2512, 3468);
const TREE: u16 = 2020;
const AT_TREE: (i32, i32) = (2512, 3465);
const LEDGE_DOOR: u16 = 2010;
const AT_LEDGE_DOOR: (i32, i32) = (2511, 3464);
const BAX_DOOR: u16 = 2000; // dungeon → ledge
const AT_BAX_DOOR: (i32, i32) = (2575, 9861);
const BOOKCASE: u16 = 1989;
const AT_BOOKCASE: (u8, i32, i32) = (1, 2520, 3426);
const GOLRIE_CRATE: u16 = 1990;
const AT_GOLRIE_CRATE: (u8, i32, i32) = (0, 2548, 9565);
const GOLRIE_GATE: u16 = 1991;
const AT_GOLRIE_GATE: (i32, i32) = (2515, 9575); // wall on the tile's north edge: Golrie's room is north of it
const TOMBSTONE: u16 = 1992;
const AT_TOMBSTONE: (u8, i32, i32) = (0, 2558, 3444);
const COFFIN: u16 = 1993;
const AT_COFFIN: (u8, i32, i32) = (0, 2542, 9811);
const CHEST_SHUT: u16 = 1994;
const CHEST_OPEN: u16 = 1995;
const AT_CHEST: (u8, i32, i32) = (0, 2530, 9844);
const BAX_CRATE: u16 = 1999;
const AT_BAX_CRATE: (u8, i32, i32) = (0, 2589, 9888);
const KEY_DOOR: u16 = 2002;
const AT_SOUTH_DOOR: (i32, i32) = (2568, 9893);
const AT_RAISED_DOOR: (i32, i32) = (2604, 9900);
const AT_PUZZLE_DOOR: (i32, i32) = (2566, 9901);
const PILLAR: u16 = 2004;
const STATUE: u16 = 2006;
const AT_STATUE: (i32, i32) = (2565, 9916);
const CHALICE: u16 = 2014;
const AT_CHALICE: (i32, i32) = (2603, 9910);
/// where the river washes us (^waterfall_fail_coord 0_39_53_31_21)
pub const FAIL: (i32, i32) = (2527, 3413);
/// Ned (Draynor): a rope for 15 coins (prince.rs)
const NED: u16 = super::prince::NED;
const AT_NED: (u8, i32, i32) = super::prince::AT_NED;
/// Betty's magic shop (Port Sarim, port_sarim.inv magicshop): water stock2, air stock3, earth stock4 → shop slots 1-3
const BETTY: u16 = super::hetty::BETTY;
const AT_BETTY: (u8, i32, i32) = super::hetty::AT_BETTY;
const SLOT_WATER: usize = 1;
const SLOT_AIR: usize = 2;
const SLOT_EARTH: usize = 3;
/// coins for the boat fares west (≈60 each way), 18 runes and a rope
const COINS_NEEDED: u32 = 400;

fn pos(w: &World) -> (u8, i32, i32) { w.pos().map(|(x, z, l)| (l, x, z)).unwrap_or((0, 0, 0)) }
fn within(w: &World, level: u8, x0: i32, x1: i32, z0: i32, z1: i32) -> bool {
    let (l, x, z) = pos(w);
    l == level && (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
}
use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&Area] = &[&ISLAND, &ROCK_BOX, &LEDGE, &DUNGEON, &PUZZLE_ROOM, &RAISED_ROOM, &BETWEEN_DOORS, &GOLRIE_ROOM, &TOMB];
/// Hudon's island (the raft lands at 2512,3481; the rope can only be thrown from 2510-2514,3476-3481)
/// (quest::boxes, 2026-11-22: the raft's landing pocket only, x 2510..2514 z 3474..3482; the old box x 2506..2518 z ..3490
/// took in tiles joined on foot to the west bank (x 2506..2511 z 3481..3490) and the east bank strip at x 2518)
pub const ISLAND: Area = Area::room("waterfall::on_island", &[(0, 2510, 2514, 3474, 3482)], &[(0, 2512, 3481)]);
pub fn on_island(w: &World) -> bool { ISLAND.at(w) }
/// where Hudon can hear us and the rope can be thrown from (hudon.rs2 / crossing_rock: inzone 0_39_54_14_20..18_25); his
/// spawn (2511,3484) is outside it: "Hudon can't hear you because of the noise of the waterfall"
pub fn in_throw_zone(w: &World) -> bool { within(w, 0, 2510, 2514, 3476, 3481) }
/// the rock in the river after the rope crossing (2513,3468), short of the tree
pub const ROCK_BOX: Area = Area::room("waterfall::at_rock", &[(0, 2510, 2516, 3466, 3471)], &[(0, 2513, 3468)]);
pub fn at_rock(w: &World) -> bool { ROCK_BOX.at(w) }
/// the ledge under the overhanging tree (the tree's rope drops us at 2511,3463)
pub const LEDGE: Area = Area::room("waterfall::on_ledge", &[(0, 2508, 2514, 3460, 3464)], &[(0, 2511, 3463)]);
pub fn on_ledge(w: &World) -> bool { LEDGE.at(w) }
/// the waterfall dungeon (Baxtorian's home), puzzle and raised rooms included: map square 40_154 (and 39_154's east
/// edge), so z from 9856. From z 9850 it took in the Dwarf Cannon cave's crate room (40_153, crate 2571,9850): every
/// Steel there off Waterfall was sent to Baxtorian's door in another cave, "no path from (0, 2570, 9850) to
/// 0,2575,9862~3" (Cy, Fen Steel, 2026-11-21)
pub const DUNGEON: Area = Area::region("waterfall::in_dungeon", &[(0, 2555, 2615, 9856, 9925)], &[(0, AT_BAX_DOOR.0, AT_BAX_DOOR.1), (0, 2604, 9901)],
    "the dungeon's halls and its key-door rooms (puzzle, raised, between the doors)");
pub fn in_dungeon(w: &World) -> bool { DUNGEON.at(w) }
pub const PUZZLE_ROOM: Area = Area::room("waterfall::in_puzzle_room", &[(0, 2558, 2573, 9902, 9918)], &[(0, 2564, 9915)]);
pub fn in_puzzle_room(w: &World) -> bool { PUZZLE_ROOM.at(w) }
/// from z 9901: the door (2604,9900) is a wall on its tile's north edge, and the key's teleport lands on 2604,9901
/// (^waterfall_raised_room_door_coord = 0_40_154_44_45). From 9902 the Steels on the landing tile read as "dungeon",
/// went for Baxtorian's door (unreachable from here) and relogged on "op1 loc 2000" timeouts (Cy, Zed, 2026-11-20)
pub const RAISED_ROOM: Area = Area::room("waterfall::in_raised_room", &[(0, 2596, 2611, 9901, 9918)], &[(0, 2604, 9901), (0, 2602, 9909)]);
pub fn in_raised_room(w: &World) -> bool { RAISED_ROOM.at(w) }
/// between the two key doors (north of the south door, south of the puzzle door)
fn on_south_door_tile(w: &World) -> bool { pos(w) == (0, AT_SOUTH_DOOR.0, AT_SOUTH_DOOR.1) }
/// (quest::boxes, 2026-11-22: x 2572..2575 is the hall east of the corridor, not between the doors)
pub const BETWEEN_DOORS: Area = Area::room("waterfall::between_doors", &[(0, 2560, 2571, 9894, 9901)], &[(0, AT_PUZZLE_DOOR.0, AT_PUZZLE_DOOR.1)]);
fn between_doors(w: &World) -> bool { BETWEEN_DOORS.at(w) }
/// Golrie's locked room (north of his gate)
pub const GOLRIE_ROOM: Area = Area::room("waterfall::in_golrie_room", &[(0, 2508, 2522, 9576, 9590)], &[(0, AT_GOLRIE_GATE.0, AT_GOLRIE_GATE.1 + 1)]);
pub fn in_golrie_room(w: &World) -> bool { GOLRIE_ROOM.at(w) }
/// any of the quest's pockets (no supply trip from inside one: quest::survive)
pub fn in_pocket(w: &World) -> bool { in_dungeon(w) || in_tomb(w) || on_island(w) || at_rock(w) || on_ledge(w) || in_golrie_room(w) }
/// Glarial's tomb (the tombstone's ladder lands at 2554,9844; the coffin is at 2542,9811): map square 39_153, so x up
/// to 2559 (x 2560.. is the Dwarf Cannon cave, which walks to 2563,9848)
pub const TOMB: Area = Area::region("waterfall::in_tomb", &[(0, 2518, 2559, 9800, 9852)], &[(0, 2554, 9844), (0, 2541, 9810)],
    "the tomb's halls and the chest room");
pub fn in_tomb(w: &World) -> bool { TOMB.at(w) }

/// The way out of a waterfall pocket, for a Steel on any other quest (quest::role) or this quest's own steps.
pub fn escape(w: &World) -> Option<Do> {
    if on_island(w) { return Some(swim_off()); }
    if at_rock(w) { return Some(slip_off()); }
    if on_ledge(w) { return Some(barrel_off()); }
    if in_golrie_room(w) { return Some(golrie_out()); }
    // the raised (chalice) room is a closed pocket: op1 on its door from inside (not on the door's line, z 9901) teleports
    // to the puzzle door (baxtorian_door_2, x > 2600 → ^waterfall_original_room_door_coord). Every finished Steel sat here
    // relogging: "no path from (0, 2602, 9910)" (2026-11-19)
    if in_raised_room(w) {
        return Some(Do::Locs { at: (0, AT_RAISED_DOOR.0, AT_RAISED_DOOR.1 + 1), r: 1, steps: &[LocOp { loc: KEY_DOOR, x: AT_RAISED_DOOR.0, z: AT_RAISED_DOOR.1, op: 1, done: Done::Near(AT_PUZZLE_DOOR.0, AT_PUZZLE_DOOR.1, 3) }] });
    }
    if in_dungeon(w) && !in_puzzle_room(w) && !in_raised_room(w) && !between_doors(w) && !on_south_door_tile(w) {
        return Some(Do::Locs { at: (0, AT_BAX_DOOR.0, AT_BAX_DOOR.1 + 1), r: 3, steps: &[LocOp { loc: BAX_DOOR, x: AT_BAX_DOOR.0, z: AT_BAX_DOOR.1, op: 1, done: Done::Near(2511, 3463, 2) }] });
    }
    None
}

/// `escape` as executor actions (quest::role runs it whatever quest the bot is on)
pub fn escape_actions(w: &World) -> Option<Vec<crate::exec::Action>> {
    use crate::exec::Action;
    // between the two key doors (the teleport above lands here): the south door is locked on both sides for op1, so the key
    // opens it (a Steel past stage 5 still carries it; without it, nothing here helps)
    // the key from the north side only steps ONTO the door tile (open_and_close_door: entering = standing on the door's row,
    // so from 9894 dest = the door tile) and the wall is gone for 3 ticks; the bot must walk south at once. It used to wait
    // for Near(2568,9891) with no walk, stood on the tile with the wall back, and "can't reach" Baxtorian's door forever
    // (z 9893 isn't between_doors, so escape() sent it to the ledge door: 85 incidents, 2026-11-19)
    if w.has(BAX_KEY) {
        let (l, x, z) = pos(w);
        if l == 0 && x == AT_SOUTH_DOOR.0 && z == AT_SOUTH_DOOR.1 {
            // on the tile with the wall back: the key from here steps through to the north (between the doors)
            return Some(vec![Action::UseOnLoc { id: KEY_DOOR, x: AT_SOUTH_DOOR.0, z: AT_SOUTH_DOOR.1, obj: BAX_KEY, until: Done::Near(AT_SOUTH_DOOR.0, AT_SOUTH_DOOR.1 + 1, 0).cond(), timeout: 20 }]);
        }
        if between_doors(w) {
            return Some(vec![
                Action::UseOnLoc { id: KEY_DOOR, x: AT_SOUTH_DOOR.0, z: AT_SOUTH_DOOR.1, obj: BAX_KEY, until: Done::Near(AT_SOUTH_DOOR.0, AT_SOUTH_DOOR.1, 0).cond(), timeout: 30 },
                Action::WalkTo(AT_SOUTH_DOOR.0, AT_SOUTH_DOOR.1 - 2),
            ]);
        }
    }
    Some(match escape(w)? {
        // web-walk to the steps' spot first, as the quest runner's Do::Locs does (go): the bare op left the server's own
        // pathing to cross the dungeon, and it can't open door 1516 on the way to Baxtorian's door: Ula Steel, "I can't
        // reach that!" from 2568,9891 (2026-11-20)
        Do::Locs { at, r, steps } => {
            let (l, x, z) = pos(w);
            let mut v = vec![];
            if l != at.0 || (x - at.1).abs().max((z - at.2).abs()) > r { v.push(Action::Travel(crate::webwalk::render::Goal::near(at.0, at.1, at.2, r))); }
            v.extend(steps.iter().map(|s| Action::OpLoc { op: s.op, id: s.loc, x: s.x, z: s.z, until: s.done.cond(), timeout: 30, resend: 10 }));
            v
        }
        _ => return None,
    })
}

fn swim_off() -> Do {
    // op1 on the rock from the island: "the current is too strong" → washed to FAIL (aploc1 crossing_rock)
    Do::Locs { at: (0, 2512, 3479), r: 2, steps: &[LocOp { loc: ROCK, x: AT_ROCK.0, z: AT_ROCK.1, op: 1, done: Done::Near(FAIL.0, FAIL.1, 3) }] }
}
fn slip_off() -> Do {
    // op1 on the overhanging tree: "You slip and tumble over the water fall." → FAIL, 8 damage
    Do::Locs { at: (0, 2512, 3466), r: 3, steps: &[LocOp { loc: TREE, x: AT_TREE.0, z: AT_TREE.1, op: 1, done: Done::Near(FAIL.0, FAIL.1, 3) }] }
}
/// The ledge (2510-2512,3463, bridged tiles) can't reach the tree: it stands at 2512,3465 behind the blocked row 3464, so
/// op1 on it timed out forever (12 Steels relogging at 2511,3463, 2026-11-20). The ledge's own way out is the barrel on
/// it (barrel_waterfall_quest, 2512,3463, map m39_54 "1 16 7" on a bridge tile): "The barrel falls of the ledge." → FAIL
const BARREL: u16 = 2022;
const AT_BARREL: (i32, i32) = (2512, 3463);
fn barrel_off() -> Do {
    Do::Locs { at: (0, AT_BARREL.0 - 1, AT_BARREL.1), r: 1, steps: &[LocOp { loc: BARREL, x: AT_BARREL.0, z: AT_BARREL.1, op: 1, done: Done::Near(FAIL.0, FAIL.1, 3) }] }
}
fn golrie_out() -> Do {
    // from inside the gate's op1 just opens it and walks us out (waterfall_golrie_door, not outside)
    Do::Locs { at: (0, AT_GOLRIE_GATE.0, AT_GOLRIE_GATE.1 + 1), r: 3, steps: &[LocOp { loc: GOLRIE_GATE, x: AT_GOLRIE_GATE.0, z: AT_GOLRIE_GATE.1, op: 1, done: Done::Near(AT_GOLRIE_GATE.0, AT_GOLRIE_GATE.1, 0) }] }
}
fn raft() -> Do {
    Do::Locs { at: (0, AT_RAFT.0 + 1, AT_RAFT.1), r: 2, steps: &[LocOp { loc: RAFT, x: AT_RAFT.0, z: AT_RAFT.1, op: 1, done: Done::Near(2512, 3481, 3) }] }
}

/// What the bank-first rule may keep at each stage: the tomb refuses runes (and weapons, armour), so runes only after it.
pub fn keep(stage: usize) -> &'static [u16] {
    match stage {
        0..=2 => &[COINS, BOOK],
        3 => &[COINS, BOOK, GOLRIE_KEY, PEBBLE],
        _ => &[COINS, PEBBLE, AMULET, URN, ROPE, AIR, EARTH, WATER, BAX_KEY],
    }
}

/// `keep` for this bot now: a stage-4-or-later bot going back into the tomb (outside it, short of the amulet or the urn)
/// keeps stage 3's list, so the bank-first rule banks the runes the tombstone refuses ("But nothing happens.", qpt2 live
/// with the pillar runes held, 2026-11-18)
pub fn keep_for(stage: usize, w: &World) -> &'static [u16] {
    // what the tombstone lets through (waterfall_can_enter_glarials_tomb: no runes, weapons, armour, arrows, wool…)
    // + Golrie's key: a stage-5+ bot that lost the amulet/urn and the pebble goes back for a new pebble (Golrie re-issues
    // it whenever none is held), and without the key on this list the bank-first rule banked it straight after the crate
    // gave it: Ula Steel searched Golrie's crate ("and find a large key") for 120 min (2026-11-19). Keys aren't refused.
    const TOMB_KEEP: &[u16] = &[COINS, PEBBLE, AMULET, URN, ROPE, BAX_KEY, GOLRIE_KEY];
    // inside the tomb too: with stage 4's list the take-banked-items-back rule walked qpt2 out of the tomb to fetch its
    // runes from Draynor before it had opened the chest (live)
    if needs_tomb(stage, w) { TOMB_KEEP } else { keep(stage) }
}

fn needs_tomb(stage: usize, w: &World) -> bool {
    (4..8).contains(&stage) && !in_dungeon(w) && (!w.has(AMULET) && w.worn.count(AMULET) == 0 || !w.has(URN))
}

/// On the way into Glarial's tomb (stage 3: Golrie's pebble, then the tombstone; or back in for the amulet / urn): the
/// bank-first rule keeps only this stage's list (+ food), not the other started quests' few-of-a-kind items. Demon
/// Slayer's Silverlight (a slash weapon) rode along that way and the tombstone answered "But nothing happens." until
/// Zed and Pip Steel gave up, 6 failures each (2026-11-19). The quests that own those items fetch them back themselves.
pub fn tomb_entry(stage: usize, w: &World) -> bool { (stage == 3 && !in_tomb(w)) || needs_tomb(stage, w) }

/// The gear stays off from the Unwield to the tombstone: the steps after it (the bank trip for the unwielded scimitar,
/// the walk to the tombstone) aren't Unwields, so supply's "wield the best scimitar we carry" put it straight back on
/// before the deposit; the deposit found nothing, the spec unwielded again: Ula Steel, "bank: [DepositAll(1329)]" ×730
/// at Varrock west bank (2026-11-20). Same condition as `pebble_and_tomb`'s Unwield (pebble held, out of Golrie's room).
pub fn gear_off(stage: usize, w: &World) -> bool {
    tomb_entry(stage, w) && !in_tomb(w) && w.has(PEBBLE) && !in_golrie_room(w) && !on_island(w)
}

/// coins for the trip west and the shopping, from the bank (while not in a pocket)
fn coins(w: &World) -> Option<Do> {
    if in_dungeon(w) || in_golrie_room(w) || in_tomb(w) || on_island(w) || at_rock(w) || on_ledge(w) { return None; }
    let bank_empty = w.bank_seen && w.bank.count(COINS) == 0;
    (w.inv.count(COINS) < COINS_NEEDED && !bank_empty).then_some(Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR })
}

/// Stages (quests.json index = the varp's order): 0 not started, 1 started, 2 spoken to Hudon, 3 read the book,
/// 4 entered the tomb, 5 entered the waterfall, 6 entered the puzzle room (its journal line repeats 5's, so 5 and 6
/// are told apart by where we stand), 7 placed the amulet, 8 complete.
fn step(stage: usize, w: &World) -> Do {
    let has = |o| w.has(o);
    if stage < 8 { if let Some(d) = coins(w) { return d; } }
    match stage {
        0 => Do::Talk { npc: ALMERA, at: AT_ALMERA, choices: &["How can I help?"] },
        // the raft lands us by Hudon, who talks at once (or talk to him from the island)
        // from the throw zone (apnpc1 fires at a distance): from beside him at 2511,3484 he can't hear us
        1 if on_island(w) && !in_throw_zone(w) => Do::Locs { at: (0, 2512, 3479), r: 0, steps: &[] },
        // TalkHere: Do::Talk would walk us to him (out of the zone) when he's not reachable from the zone tile
        1 if on_island(w) => Do::TalkHere { npc: HUDON, choices: &[], gets: None },
        1 => raft(),
        2 if on_island(w) => swim_off(),
        2 if !has(BOOK) => Do::OpLoc { loc: BOOKCASE, op: 1, at: AT_BOOKCASE, gets: Some(BOOK) },
        2 => Do::OpHeld { obj: BOOK, at: None, r: 0, done: Done::Msg("The book is old") },
        3 => pebble_and_tomb(w),
        4 => tomb(w),
        5 | 6 => dungeon(w),
        // the urn poured (the empty urn back): the reward is a queued script that runs once nothing is open; wait for it
        // (the diamond) with the journal closed, or the re-read journal blocks it forever (qwf1 live)
        7 if has(URN_EMPTY) && !has(URN) => Do::Wait { done: Done::Has(DIAMOND), timeout: 20 },
        7 if in_raised_room(w) => Do::UseOnLocAt { obj: URN, loc: CHALICE, x: AT_CHALICE.0, z: AT_CHALICE.1, at: (0, AT_CHALICE.0, AT_CHALICE.1 + 1), r: 1, done: Done::Msg("Treasure of Baxtorian") },
        // washed out after the floor rose: back in; the key on the puzzle door now lifts us to the raised room
        7 => dungeon(w),
        _ => Do::Done,
    }
}

fn pebble_and_tomb(w: &World) -> Do {
    let has = |o| w.has(o);
    if on_island(w) { return swim_off(); }
    if !has(PEBBLE) {
        // his script closes the chat and p_delays before handing it over: wait for the pebble, don't re-talk
        if in_golrie_room(w) { return Do::TalkHere { npc: GOLRIE, choices: &[], gets: Some(PEBBLE) }; }
        if !has(GOLRIE_KEY) { return Do::OpLoc { loc: GOLRIE_CRATE, op: 1, at: AT_GOLRIE_CRATE, gets: Some(GOLRIE_KEY) }; }
        return Do::UseOnLocAt { obj: GOLRIE_KEY, loc: GOLRIE_GATE, x: AT_GOLRIE_GATE.0, z: AT_GOLRIE_GATE.1, at: (0, AT_GOLRIE_GATE.0, AT_GOLRIE_GATE.1), r: 0, done: Done::Msg("walk through") };
    }
    if in_golrie_room(w) { return golrie_out(); }
    // the tomb refuses anyone wearing weapons or armour (waterfall_can_enter_glarials_tomb); the bank rule takes them
    // (and any runes) out of the inventory once they're off
    if let Some((o, _)) = w.worn.slots.iter().flatten().next() { return Do::Unwield { obj: *o }; }
    Do::UseOnLocAt { obj: PEBBLE, loc: TOMBSTONE, x: AT_TOMBSTONE.1, z: AT_TOMBSTONE.2, at: AT_TOMBSTONE, r: 1, done: Done::Msg("You climb down") }
}

fn tomb(w: &World) -> Do {
    let has = |o| w.has(o);
    // outside the tomb still short of the amulet or the urn: back in through the tombstone (web walking has no way in,
    // the pebble is the only entrance). Ula and Sol Steel, back in Lumbridge after a flee, travelled to the chest
    // "with no path" from there (2026-11-18)
    if (!has(AMULET) || !has(URN)) && !in_tomb(w) { return pebble_and_tomb(w); }
    if !has(AMULET) {
        // the chest opens silently: alternate opening the shut one and searching the open one (another bot may have
        // left it open), like the garlic cupboard
        if (w.frames / 40) % 2 == 0 { return Do::OpLocOnce { loc: CHEST_SHUT, op: 1, at: AT_CHEST, timeout: 4 }; }
        return Do::OpLoc { loc: CHEST_OPEN, op: 1, at: AT_CHEST, gets: Some(AMULET) };
    }
    if !has(URN) { return Do::OpLoc { loc: COFFIN, op: 1, at: AT_COFFIN, gets: Some(URN) }; }
    into_waterfall(w)
}

/// From anywhere outside the dungeon with the amulet and the urn: rope and runes, then raft → rock → tree → ledge door.
fn into_waterfall(w: &World) -> Do {
    let has = |o| w.has(o);
    if on_ledge(w) {
        return Do::Locs { at: (0, 2511, 3463), r: 1, steps: &[LocOp { loc: LEDGE_DOOR, x: AT_LEDGE_DOOR.0, z: AT_LEDGE_DOOR.1, op: 1, done: Done::Near(2575, 9861, 3) }] };
    }
    if at_rock(w) {
        return Do::UseOnLocAt { obj: ROPE, loc: TREE, x: AT_TREE.0, z: AT_TREE.1, at: (0, 2513, 3468), r: 1, done: Done::Near(2511, 3463, 1) };
    }
    if on_island(w) {
        if !has(ROPE) { return swim_off(); }
        return Do::UseOnLocAt { obj: ROPE, loc: ROCK, x: AT_ROCK.0, z: AT_ROCK.1, at: (0, 2512, 3479), r: 1, done: Done::Near(2513, 3468, 1) };
    }
    if !has(ROPE) { return Do::Talk { npc: NED, at: AT_NED, choices: &["Yes, I would like some rope.", "Okay, please sell me some rope."] }; }
    for (rune, slot) in [(AIR, SLOT_AIR), (EARTH, SLOT_EARTH), (WATER, SLOT_WATER)] {
        if w.inv.count(rune) < 6 { return Do::BuyN { npc: BETTY, at: AT_BETTY, obj: rune, slot, n: 6 }; }
    }
    raft()
}

const PILLARS: [(i32, i32); 6] = [(2562, 9910), (2562, 9912), (2562, 9914), (2569, 9910), (2569, 9912), (2569, 9914)];
const RUNES: [u16; 3] = [AIR, EARTH, WATER];
/// one chain per rune type: that rune on each of the six pillars ("You remember putting that type of rune there." for
/// one already placed, which spends nothing, so both answers end a link: both mention a rune). Per type, because the
/// pillar bits aren't transmitted (%waterfall_golrie_and_puzzle): a re-planned 18-link chain restarted at an air link
/// with every air already spent and failed "use 556: not in inventory" (live qwater2); held runes = links left to do.
const RUNE_LINKS: [[Link; 6]; 3] = {
    let mut l = [[Link::UseOnLoc { obj: AIR, loc: PILLAR, at: (0, 2562, 9910), until: Until::Msg("rune") }; 6]; 3];
    let mut i = 0;
    while i < 18 {
        let (x, z) = PILLARS[i % 6];
        l[i / 6][i % 6] = Link::UseOnLoc { obj: RUNES[i / 6], loc: PILLAR, at: (0, x, z), until: Until::Msg("rune") };
        i += 1;
    }
    l
};

const PLACED: &str = "You place the rune on the stand.";
const REPEAT: &str = "You remember putting that type of rune there.";
/// The rune type to chain next on the pillars (index into RUNES), or None: every held type is proven placed.
fn rune_type(w: &World) -> Option<usize> {
    let held: Vec<usize> = (0..RUNES.len()).filter(|i| w.has(RUNES[*i])).collect();
    let repeats = w.recent.iter().rev().filter(|(_, m)| m == PLACED || m == REPEAT).take_while(|(_, m)| m == REPEAT).count();
    held.get(repeats / 6).copied()
}

fn dungeon(w: &World) -> Do {
    let has = |o| w.has(o);
    if !in_dungeon(w) {
        if !(has(AMULET) || w.worn.count(AMULET) > 0) || !has(URN) {
            // lost the amulet or the urn (a death): back to the tomb for them. Without the pebble too, pebble_and_tomb
            // fetches a new one first (Golrie's floor gives one to anyone not holding it, golrie.rs2; the chest and the
            // coffin re-issue the amulet and urn the same way). This used to return Done: the role logged "waterfall
            // COMPLETE" and marked it done with the quest still yellow (Ula Steel, over and over, 2026-11-19)
            // tomb(), not pebble_and_tomb(): inside the tomb that one still says "pebble on the tombstone", so qkm1 climbed
            // down and straight back up 23 times (live, 2026-11-19). tomb() searches the chest/coffin when in it and goes
            // through the tombstone (pebble first) when not.
            return tomb(w);
        }
        return into_waterfall(w);
    }
    if in_raised_room(w) { return Do::UseOnLocAt { obj: URN, loc: CHALICE, x: AT_CHALICE.0, z: AT_CHALICE.1, at: (0, AT_CHALICE.0, AT_CHALICE.1 + 1), r: 1, done: Done::Msg("Treasure of Baxtorian") }; }
    if in_puzzle_room(w) {
        // "held = not placed yet" only holds with exactly 6 of a type: qwf1 came in with 25 air (the take-banked-items-back
        // rule withdrew every banked air) and re-ran the air chain forever. A placement spends a rune ("You place the
        // rune on the stand."), a repeat spends nothing ("You remember putting that type of rune there."): each trailing
        // run of 6 repeats proves one more held type done (we always chain the first type not yet proven)
        if let Some(i) = rune_type(w) { return Do::Chain(&RUNE_LINKS[i]); }
        return Do::UseOnLocAt { obj: AMULET, loc: STATUE, x: AT_STATUE.0, z: AT_STATUE.1, at: (0, AT_STATUE.0, AT_STATUE.1 - 1), r: 1, done: Done::Msg("ground raises") };
    }
    if !has(BAX_KEY) { return Do::OpLoc { loc: BAX_CRATE, op: 1, at: AT_BAX_CRATE, gets: Some(BAX_KEY) }; }
    if between_doors(w) {
        return Do::UseOnLocAt { obj: BAX_KEY, loc: KEY_DOOR, x: AT_PUZZLE_DOOR.0, z: AT_PUZZLE_DOOR.1, at: (0, AT_PUZZLE_DOOR.0, AT_PUZZLE_DOOR.1 - 1), r: 0, done: Done::Msg("walk through") };
    }
    Do::UseOnLocAt { obj: BAX_KEY, loc: KEY_DOOR, x: AT_SOUTH_DOOR.0, z: AT_SOUTH_DOOR.1, at: (0, AT_SOUTH_DOOR.0, AT_SOUTH_DOOR.1 - 1), r: 0, done: Done::Msg("walk through") }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, z: i32, level: u8, items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.me.pos = Some((x, z, level));
        w
    }

    #[test]
    fn the_dwarf_cannon_cave_is_no_waterfall_pocket() {
        // the cannon crate (2571,9850) and the cave's west end (2563,9848) are in 40_153, not the dungeon or the tomb
        for (x, z) in [(2570, 9850), (2571, 9851), (2563, 9848), (2565, 9845)] {
            let w = at(x, z, 0, &[]);
            assert!(!in_dungeon(&w) && !in_tomb(&w) && !in_pocket(&w), "({x},{z})");
            assert!(escape_actions(&w).is_none(), "({x},{z}): no escape to Baxtorian's door");
        }
        assert!(in_dungeon(&at(2575, 9862, 0, &[])), "Baxtorian's door's landing");
        assert!(in_tomb(&at(2554, 9844, 0, &[])) && in_tomb(&at(2542, 9811, 0, &[])), "the tomb ladder and coffin");
    }

    #[test]
    fn stage5_back_for_the_pebble_keeps_golries_key() {
        // stage 5, no amulet/urn/pebble, at Golrie's crate holding the key it just found: the key must survive the
        // bank-first rule (Ula Steel searched the crate for 120 min while the key went to the bank each time)
        let w = at(2548, 9566, 0, &[(COINS, 500), (GOLRIE_KEY, 1)]);
        assert!(keep_for(5, &w).contains(&GOLRIE_KEY));
        assert!(matches!(step(5, &w), Do::UseOnLocAt { loc: GOLRIE_GATE, .. }), "key held: on to Golrie's gate, not the crate again");
        // in the tomb with the new pebble (just climbed down at 2554,9844): the chest, not back up to the tombstone
        let w = at(2554, 9844, 0, &[(COINS, 500), (PEBBLE, 1)]);
        assert!(matches!(step(5, &w), Do::OpLocOnce { loc: CHEST_SHUT, .. } | Do::OpLoc { loc: CHEST_OPEN, .. }), "{:?}", step(5, &w));
    }

    #[test]
    fn tomb_journal_is_stage_four_not_done() {
        // live (qwater2): "...amulet and ashes" matched the complete stage's wrap fragment "ashes" → Done in the tomb
        use crate::quest::{db, norm, stage_of};
        let q = &db().unwrap().quests["waterfall"];
        let tomb = norm("@str@I found a book in the tourist office about Baxtorian. The|@str@book tells of a sad love story about 2 elf lovers. It ends|@str@I have managed to enter the tomb of Glarial.|@str@There must be something that will help me down here.||@dbl@Inside the tomb I found Glarial's amulet and ashes. I wonder if I can find my way into Baxtorian's home through the waterfall?");
        assert_eq!(stage_of(q, &tomb), Some(4));
        let done = norm("@str@I found a @str@Chalice@str@ within @str@Baxtorian Falls@str@ which contained|@str@ashes|@red@QUEST COMPLETE!");
        assert_eq!(stage_of(q, &done), Some(q.stages.len() - 1));
    }

    #[test]
    fn rune_links_cover_every_pillar_and_rune() {
        let mut seen = std::collections::HashSet::new();
        for l in RUNE_LINKS.iter().flatten() {
            if let Link::UseOnLoc { obj, at, .. } = l { seen.insert((*obj, at.1, at.2)); }
        }
        assert_eq!(seen.len(), 18);
    }

    #[test]
    fn gear_stays_off_to_the_tombstone() {
        // Ula Steel at Varrock west bank, stage 5, the urn lost: the scimitar unwielded for the bank trip must not go back
        // on before the deposit (supply re-wielded it: "bank: [DepositAll(1329)]" x730, 2026-11-20)
        let unarmed = at(3185, 3438, 0, &[(COINS, 3073), (PEBBLE, 1), (GOLRIE_KEY, 1), (1329, 1)]);
        assert!(gear_off(5, &unarmed), "on the way to the tomb: keep it off");
        assert!(matches!(step(5, &unarmed), Do::UseOnLocAt { loc: TOMBSTONE, .. }), "the spec's own step isn't an Unwield");
        let mut run = super::super::Run::new(super::super::quest("waterfall").unwrap());
        run.stage = Some(5);
        run.last = Some(step(5, &unarmed));
        assert!(super::super::role::gear_off(&run, &unarmed), "so the role still says unwielding (supply leaves it off)");
        run.stage = Some(3);
        assert!(super::super::role::gear_off(&run, &unarmed), "stage 3 with the pebble too");
        // not before the pebble (Golrie's dungeon), not inside the tomb, not with the amulet and urn (fire giants next)
        assert!(!gear_off(3, &at(3185, 3438, 0, &[(COINS, 500)])));
        assert!(!gear_off(5, &at(2540, 9811, 0, &[(PEBBLE, 1)])));
        let done = at(3185, 3438, 0, &[(COINS, 500), (PEBBLE, 1), (AMULET, 1), (URN, 1)]);
        assert!(!gear_off(5, &done));
        run.stage = Some(5);
        run.last = Some(step(5, &done));
        assert!(!super::super::role::gear_off(&run, &done));
    }

    #[test]
    fn waterfall_steps() {
        let rich = [(COINS, 500)];
        assert!(matches!(step(0, &at(2522, 3496, 0, &rich)), Do::Talk { npc: ALMERA, .. }));
        assert!(matches!(step(0, &at(2522, 3496, 0, &[])), Do::Withdraw { obj: COINS, .. }), "coins for the trip first");
        assert!(matches!(step(1, &at(2515, 3495, 0, &rich)), Do::Locs { .. }), "the raft");
        assert!(matches!(step(1, &at(2512, 3481, 0, &[])), Do::TalkHere { npc: HUDON, .. }), "in the throw zone: talk from here");
        // beside Hudon's spawn (2511,3484) is joined on foot to the west bank, not to the raft's landing (quest::boxes;
        // webwalk route 0,2511,3484 → 0,2522,3496 walks): the raft, not a walk into the zone
        assert!(matches!(step(1, &at(2511, 3484, 0, &rich)), Do::Locs { steps: [LocOp { loc: RAFT, .. }], .. }), "beside Hudon: the raft");
        assert!(matches!(step(1, &at(2511, 3479, 0, &[])), Do::TalkHere { npc: HUDON, .. }), "in the zone");
        assert!(matches!(step(2, &at(2512, 3481, 0, &[])), Do::Locs { .. }), "swim off the island");
        assert!(matches!(step(2, &at(2525, 3420, 0, &rich)), Do::OpLoc { loc: BOOKCASE, .. }));
        assert!(matches!(step(2, &at(2525, 3420, 0, &[(COINS, 500), (BOOK, 1)])), Do::OpHeld { obj: BOOK, .. }));
        assert!(matches!(step(3, &at(2540, 9560, 0, &rich)), Do::OpLoc { loc: GOLRIE_CRATE, .. }));
        assert!(matches!(step(3, &at(2540, 9560, 0, &[(COINS, 500), (GOLRIE_KEY, 1)])), Do::UseOnLocAt { loc: GOLRIE_GATE, .. }));
        assert!(matches!(step(3, &at(2515, 9580, 0, &[(GOLRIE_KEY, 1)])), Do::TalkHere { npc: GOLRIE, gets: Some(PEBBLE), .. }));
        assert!(matches!(step(3, &at(2515, 9580, 0, &[(PEBBLE, 1)])), Do::Locs { .. }), "out of Golrie's room");
        let mut armed = at(2555, 3440, 0, &[(COINS, 500), (PEBBLE, 1)]);
        armed.worn.slots = vec![None; 14]; armed.worn.slots[3] = Some((1277, 1));
        assert!(matches!(step(3, &armed), Do::Unwield { obj: 1277 }), "weapons off before the tomb");
        assert!(matches!(step(3, &at(2555, 3440, 0, &[(COINS, 500), (PEBBLE, 1)])), Do::UseOnLocAt { loc: TOMBSTONE, .. }));
        assert!(matches!(step(4, &at(2540, 9811, 0, &[(AMULET, 1)])), Do::OpLoc { loc: COFFIN, .. }));
        // Ula/Sol Steel: stage 4 back in Lumbridge with neither: in through the tombstone (the only way in)
        assert!(matches!(step(4, &at(3229, 3219, 0, &[(COINS, 500), (PEBBLE, 1)])), Do::UseOnLocAt { loc: TOMBSTONE, obj: PEBBLE, .. }));
        assert!(matches!(step(4, &at(3229, 3219, 0, &[(COINS, 500), (PEBBLE, 1), (AMULET, 1)])), Do::UseOnLocAt { loc: TOMBSTONE, .. }), "the urn too");
        let full = [(COINS, 500), (AMULET, 1), (URN, 1)];
        assert!(matches!(step(4, &at(2530, 3420, 0, &full)), Do::Talk { npc: NED, .. }), "a rope");
        let roped = [(COINS, 500), (AMULET, 1), (URN, 1), (ROPE, 1)];
        assert!(matches!(step(4, &at(2530, 3420, 0, &roped)), Do::BuyN { obj: AIR, .. }));
        let ready = [(COINS, 500), (AMULET, 1), (URN, 1), (ROPE, 1), (AIR, 6), (EARTH, 6), (WATER, 6)];
        assert!(matches!(step(4, &at(2530, 3420, 0, &ready)), Do::Locs { .. }), "the raft");
        assert!(matches!(step(4, &at(2512, 3479, 0, &ready)), Do::UseOnLocAt { loc: ROCK, .. }));
        assert!(matches!(step(4, &at(2513, 3468, 0, &ready)), Do::UseOnLocAt { loc: TREE, .. }));
        assert!(matches!(step(4, &at(2511, 3463, 0, &ready)), Do::Locs { .. }), "the ledge door");
        assert!(matches!(step(5, &at(2575, 9862, 0, &ready)), Do::OpLoc { loc: BAX_CRATE, .. }));
        let keyed = [(AMULET, 1), (URN, 1), (ROPE, 1), (AIR, 6), (EARTH, 6), (WATER, 6), (BAX_KEY, 1)];
        assert!(matches!(step(5, &at(2585, 9885, 0, &keyed)), Do::UseOnLocAt { loc: KEY_DOOR, x: 2568, .. }));
        assert!(matches!(step(5, &at(2568, 9896, 0, &keyed)), Do::UseOnLocAt { loc: KEY_DOOR, x: 2566, .. }));
        assert!(matches!(step(6, &at(2566, 9905, 0, &keyed)), Do::Chain(_)), "the pillars");
        let no_air = [(AMULET, 1), (URN, 1), (BAX_KEY, 1), (EARTH, 3), (WATER, 6)];
        match step(6, &at(2566, 9905, 0, &no_air)) {
            Do::Chain(l) => assert!(l.iter().all(|k| matches!(k, Link::UseOnLoc { obj: EARTH, .. }))),
            d => panic!("airs spent: the earth chain, got {d:?}"),
        }
        assert!(matches!(step(6, &at(2566, 9905, 0, &[(AMULET, 1), (URN, 1), (BAX_KEY, 1)])), Do::UseOnLocAt { loc: STATUE, .. }));
        assert!(matches!(step(7, &at(2603, 9914, 0, &[(URN, 1)])), Do::UseOnLocAt { loc: CHALICE, .. }));
        // poured: wait for the queued reward with nothing open (qwf1 live: the journal re-read blocked it)
        assert!(matches!(step(7, &at(2603, 9914, 0, &[(URN_EMPTY, 1)])), Do::Wait { done: Done::Has(DIAMOND), .. }));
        assert_eq!(step(8, &World::default()), Do::Done);
    }

    #[test]
    fn surplus_runes_dont_loop_the_pillars() {
        // qwf1 live: 25 air in the puzzle room; the air chain ran forever
        let mut w = at(2566, 9905, 0, &[(AMULET, 1), (URN, 1), (BAX_KEY, 1), (AIR, 19), (EARTH, 6), (WATER, 6)]);
        let chain_of = |w: &World| match step(6, w) { Do::Chain(l) => match l[0] { Link::UseOnLoc { obj, .. } => obj, _ => 0 }, d => panic!("{d:?}") };
        for _ in 0..6 { w.recent.push_back((1, PLACED.into())); }
        assert_eq!(chain_of(&w), AIR, "airs placed, air still held: run it again (all repeats proves it)");
        for _ in 0..6 { w.recent.push_back((2, REPEAT.into())); }
        assert_eq!(chain_of(&w), EARTH, "six repeats: air is done, on to earth");
        w.inv.slots[4] = None; // earth placed and spent
        for _ in 0..6 { w.recent.push_back((3, PLACED.into())); }
        assert_eq!(chain_of(&w), AIR, "a placement breaks the streak: air proven again first");
        for _ in 0..6 { w.recent.push_back((4, REPEAT.into())); }
        assert_eq!(chain_of(&w), WATER);
        w.inv.slots[5] = None;
        for _ in 0..6 { w.recent.push_back((5, PLACED.into())); }
        for _ in 0..6 { w.recent.push_back((6, REPEAT.into())); }
        assert!(matches!(step(6, &w), Do::UseOnLocAt { loc: STATUE, .. }), "only proven air left: the statue");
    }

    #[test]
    fn back_to_the_tomb_without_runes() {
        // stage 4, outside, short of the urn: runes aren't kept (the tombstone refuses them), the amulet is
        let w = at(3229, 3219, 0, &[(COINS, 500), (PEBBLE, 1), (AMULET, 1), (AIR, 6)]);
        assert!(!keep_for(4, &w).contains(&AIR));
        assert!(keep_for(4, &w).contains(&AMULET));
        // both in hand: the runes are for the pillars
        let w = at(3229, 3219, 0, &[(COINS, 500), (AMULET, 1), (URN, 1), (AIR, 6)]);
        assert!(keep_for(4, &w).contains(&AIR));
        // inside the tomb before the urn: still no runes (qpt2 walked out to the bank for them)
        let w = at(2540, 9811, 0, &[(AMULET, 1)]);
        assert!(!keep_for(4, &w).contains(&AIR));
        // in the dungeon: stage 4's list (the pillars)
        let w = at(2575, 9870, 0, &[(AMULET, 1)]);
        assert_eq!(keep_for(5, &w), keep(5));
    }

    #[test]
    fn every_pocket_has_an_exit() {
        for (x, z) in [(2512, 3481), (2513, 3468), (2511, 3463), (2515, 9580), (2580, 9870), (2602, 9910)] {
            assert!(escape(&at(x, z, 0, &[])).is_some(), "{x},{z}");
        }
        assert!(escape(&at(3222, 3218, 0, &[])).is_none());
        assert!(escape_actions(&at(2566, 9898, 0, &[(BAX_KEY, 1)])).is_some());
        assert_eq!(escape_actions(&at(2566, 9898, 0, &[(BAX_KEY, 1)])).unwrap().len(), 2);
        assert_eq!(escape_actions(&at(2568, 9893, 0, &[(BAX_KEY, 1)])).unwrap().len(), 1);
        assert!(escape_actions(&at(2568, 9893, 0, &[])).is_none());
    }

    #[test]
    fn ledge_exits_by_the_barrel_and_the_raised_landing_by_its_door() {
        // the ledge can't reach the tree (op1 loc 2020 timed out for 12 Steels): the barrel on the ledge
        let a = escape_actions(&at(2511, 3463, 0, &[])).unwrap();
        assert!(matches!(a.as_slice(), [crate::exec::Action::OpLoc { id: BARREL, x: 2512, z: 3463, .. }]));
        // the rock still slips off by the tree
        assert!(matches!(escape(&at(2513, 3468, 0, &[])), Some(Do::Locs { steps: [LocOp { loc: TREE, .. }], .. })));
        // the key's teleport lands on 2604,9901: the raised room's door, not Baxtorian's (op1 loc 2000 timed out)
        let a = escape_actions(&at(2604, 9901, 0, &[])).unwrap();
        assert!(matches!(a.as_slice(), [crate::exec::Action::OpLoc { id: KEY_DOOR, x: 2604, z: 9900, .. }]));
        // and a Steel on the quest itself uses the urn on the chalice from there
        assert!(matches!(dungeon(&at(2604, 9901, 0, &[(URN, 1), (AMULET, 1), (BAX_KEY, 1)])), Do::UseOnLocAt { loc: CHALICE, .. }));
    }
}
