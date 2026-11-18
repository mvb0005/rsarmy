//! Monk's Friend (questlist:drunkmonk). Content: scripts/quests/quest_drunkmonk (+ configs/quest_drunkmonk.constant),
//! scripts/areas/area_ardougne_east/scripts/{brother_omad,brother_cedric}.rs2, ladders.rs2 (`wildymirrorladdertop1`).
//!
//! Flow: Brother Omad (start) → the thieves' cave under the ring of stones: the ladder only exists while the player
//! stands within 2 of 2561,3222 (`[timer,blanket_ladder]`, set when the quest starts and again at every login) →
//! the child's blanket on the cave floor → Omad → Brother Cedric (drunk in the forest) → a jug of water → Cedric's cart
//! needs logs → Omad: the party, then QUEST COMPLETE.
use super::{Do, LocOp, Done, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "drunkmonk", step };

// pack/npc.pack, pack/obj.pack, pack/loc.pack
pub const OMAD: u16 = 279;
pub const CEDRIC: u16 = 280;
pub const BLANKET: u16 = 90;
pub const JUG_WATER: u16 = 1937;
pub const LOGS: u16 = 1511;
pub const COINS: u16 = crate::ids::COINS;
/// the hidden ladder the timer adds at ^blanket_ladder_coord (0_40_50_1_22); op1 climbs to 0_40_150_1_21
pub const HIDDEN_LADDER: u16 = 1765;

/// map spawns (maps .jm2 NPC / OBJ sections)
pub const AT_OMAD: (u8, i32, i32) = (0, 2604, 3209);
pub const AT_CEDRIC: (u8, i32, i32) = (0, 2614, 3259);
pub const LADDER: (i32, i32) = (2561, 3222);
pub const CAVE_LANDING: (i32, i32) = (2561, 9621);
pub const AT_BLANKET: (u8, i32, i32) = (0, 2570, 9604);
pub const AT_JUG_WATER: (u8, i32, i32) = (0, 2568, 3102);
pub const LOGS_SPOTS: &[(i32, i32)] = &[(2458, 3191), (2462, 3187), (2464, 3191)];
pub const DRAYNOR_BOOTH: (u16, i32, i32) = crate::ids::LOC_BANK_BOOTH_DRAYNOR;
/// boat fares on the way west (web walking quoted 60 from Lumbridge)
const FARES: u32 = 60;

pub const KEEP: &[u16] = &[BLANKET, JUG_WATER, LOGS, COINS];

const LADDER_DOWN: &[LocOp] = &[LocOp { loc: HIDDEN_LADDER, x: LADDER.0, z: LADDER.1, op: 1, done: Done::Near(CAVE_LANDING.0, CAVE_LANDING.1, 3) }];

fn in_cave(w: &World) -> bool { w.pos().is_some_and(|p| p.1 >= 6400) }

/// an item from the bank if the bank (seen this session) has it, else `fallback`
fn from_bank_or(w: &World, obj: u16, fallback: Do) -> Do {
    if w.bank_seen && w.bank.count(obj) > 0 { Do::Withdraw { obj, booth: DRAYNOR_BOOTH } } else { fallback }
}

/// Stages (quests.json index = journal branch; no leading "always" branch): 0 not started, 1 spoken to Omad (blanket),
/// 2 blanket returned, 3 looking for Cedric, 4 Cedric wants water, 5 water given / fixing the cart (logs), 6 cart fixed
/// (tell Omad: the party), 7 complete.
fn step(stage: usize, w: &World) -> Do {
    // the far west costs boat fares; a Steel that banked its coins on an earlier quest takes some along
    let far = w.dist(AT_OMAD.1, AT_OMAD.2) > 150 && !in_cave(w);
    if stage < 7 && far && w.inv.count(COINS) < FARES && w.bank_seen && w.bank.count(COINS) >= FARES {
        return Do::Withdraw { obj: COINS, booth: DRAYNOR_BOOTH };
    }
    match stage {
        0 => Do::Talk { npc: OMAD, at: AT_OMAD, choices: &["Why can't you sleep", "Can I help at all"] },
        1 if w.has(BLANKET) => Do::Talk { npc: OMAD, at: AT_OMAD, choices: &[] },
        1 if in_cave(w) => Do::TakeAt { obj: BLANKET, at: AT_BLANKET },
        // stand by the ring of stones until the ladder appears, then climb down
        1 => Do::Locs { at: (0, LADDER.0, LADDER.1), r: 1, steps: LADDER_DOWN },
        2 => Do::Talk { npc: OMAD, at: AT_OMAD, choices: &["Who's Brother Cedric", "Where should I look"] },
        3 => Do::Talk { npc: CEDRIC, at: AT_CEDRIC, choices: &[] },
        4 if w.has(JUG_WATER) => Do::Talk { npc: CEDRIC, at: AT_CEDRIC, choices: &["Yes, I'd be happy to"] },
        4 => from_bank_or(w, JUG_WATER, Do::TakeAt { obj: JUG_WATER, at: AT_JUG_WATER }),
        // given water: the first talk agrees to help (→ fixing the cart), the next hands over the logs
        5 if w.has(LOGS) => Do::Talk { npc: CEDRIC, at: AT_CEDRIC, choices: &["Yes, I'd be happy to"] },
        5 => from_bank_or(w, LOGS, Do::Take { obj: LOGS, spots: LOGS_SPOTS }),
        6 => Do::Talk { npc: OMAD, at: AT_OMAD, choices: &[] },
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, z: i32, items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.me.pos = Some((x, z, 0));
        w
    }

    #[test]
    fn drunkmonk_steps() {
        let monastery = |items: &[(u16, u32)]| at(2600, 3210, items);
        assert!(matches!(step(0, &monastery(&[])), Do::Talk { npc: OMAD, .. }));
        // blanket: down the hidden ladder, take it in the cave, back to Omad
        assert!(matches!(step(1, &monastery(&[])), Do::Locs { .. }));
        assert!(matches!(step(1, &at(2562, 9620, &[])), Do::TakeAt { obj: BLANKET, .. }));
        assert!(matches!(step(1, &at(2570, 9605, &[(BLANKET, 1)])), Do::Talk { npc: OMAD, .. }));
        assert!(matches!(step(3, &monastery(&[])), Do::Talk { npc: CEDRIC, .. }));
        assert!(matches!(step(4, &monastery(&[])), Do::TakeAt { obj: JUG_WATER, .. }));
        assert!(matches!(step(4, &monastery(&[(JUG_WATER, 1)])), Do::Talk { npc: CEDRIC, .. }));
        assert!(matches!(step(5, &monastery(&[])), Do::Take { obj: LOGS, .. }));
        assert!(matches!(step(5, &monastery(&[(LOGS, 1)])), Do::Talk { npc: CEDRIC, .. }));
        assert!(matches!(step(6, &monastery(&[])), Do::Talk { npc: OMAD, .. }));
        assert_eq!(step(7, &monastery(&[])), Do::Done);
    }

    #[test]
    fn fares_first_when_far_and_broke() {
        let mut w = at(3222, 3218, &[]);
        w.bank_seen = true;
        w.bank.slots = vec![Some((COINS, 500))];
        assert!(matches!(step(0, &w), Do::Withdraw { obj: COINS, .. }));
        let w2 = at(3222, 3218, &[(COINS, 100)]);
        assert!(matches!(step(0, &w2), Do::Talk { npc: OMAD, .. }));
    }

    #[test]
    fn journal_has_eight_stages() {
        let q = &super::super::db().unwrap().quests["drunkmonk"];
        assert_eq!(q.stages.len(), 8);
        assert!(super::super::is_complete(q, 7));
    }
}
