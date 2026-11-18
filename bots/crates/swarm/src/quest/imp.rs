//! Imp Catcher (questlist:imp). Content: quest_imp + wizard_mizgog + wizard_grayzag scripts.
//! The quest itself is simple: start with Mizgog, collect 4 colored beads, then return.
use super::{Do, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "imp", step };

pub const MIZGOG: u16 = 706;
pub const IMP: u16 = 708;
pub const BLACK_BEAD: u16 = 1474;
pub const RED_BEAD: u16 = 1470;
pub const WHITE_BEAD: u16 = 1476;
pub const YELLOW_BEAD: u16 = 1472;
/// Wizards' Tower top floor (Mizgog / Grayzag area).
pub const AT_TOWER_TOP: (u8, i32, i32) = (2, 3103, 3163);
/// where imps spawn (maps NPC 708: three at 3009-3015,3307-3314, south of Falador); the tower roof has none (Ula Steel
/// attacked nothing there, 2026-11-18)
pub const AT_IMPS: (u8, i32, i32) = (0, 3012, 3311);
/// imp hunting spots (maps NPC 708, level 0, each outside the low-level no-go boxes and rendered from Falador south): the
/// Falador-south three, Draynor, Rimmington, Lumbridge north farm, Lumbridge, east of Lumbridge. Shared with Prince Ali
/// Rescue's ash hunt (`imp_spot`): one 3-imp cluster for every hunter meant queueing and "Someone else is fighting that."
pub const IMP_SPOTS: &[(u8, i32, i32)] = &[(0, 3012, 3311), (0, 3073, 3250), (0, 2941, 3236), (0, 3214, 3281), (0, 3217, 3226), (0, 3240, 3307)];
/// this bot's imp spot right now: spread by player index, moving on every ~3 min (imps teleport; a spot runs dry)
pub fn imp_spot(w: &World) -> (u8, i32, i32) {
    let k = (w.frames / 300) as usize + w.pid.unwrap_or(0) as usize;
    IMP_SPOTS[k % IMP_SPOTS.len()]
}
const BEADS: &[u16] = &[BLACK_BEAD, RED_BEAD, WHITE_BEAD, YELLOW_BEAD];

/// Stages (quests.json): 0 not started, 1 started (collect beads), 2 complete.
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: MIZGOG, at: AT_TOWER_TOP, choices: &["give me a quest", "give me a quest please"] },
        1 if w.has(BLACK_BEAD) && w.has(RED_BEAD) && w.has(WHITE_BEAD) && w.has(YELLOW_BEAD) => {
            Do::Talk { npc: MIZGOG, at: AT_TOWER_TOP, choices: &[] }
        }
        // any bead still missing ends a hunt (see BEADS); with all four held the arm above hands them in
        1 => Do::KillAny { npc: IMP, at: imp_spot(w), drops: BEADS },
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::{db, norm, stage_of};

    fn inv(objs: &[u16]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, o) in objs.iter().enumerate() {
            w.inv.slots[i] = Some((*o, 1));
        }
        w
    }

    #[test]
    fn imp_steps() {
        assert!(matches!(step(0, &World::default()), Do::Talk { npc: MIZGOG, .. }));
        // missing beads: hunt imps for any bead, at this bot's spot
        assert!(matches!(step(1, &inv(&[])), Do::KillAny { npc: IMP, drops: BEADS, .. }));
        assert!(matches!(step(1, &inv(&[BLACK_BEAD, RED_BEAD, WHITE_BEAD])), Do::KillAny { npc: IMP, .. }));
        assert!(matches!(step(1, &inv(&[BLACK_BEAD, RED_BEAD, WHITE_BEAD, YELLOW_BEAD])), Do::Talk { npc: MIZGOG, choices: [], .. }));
        assert_eq!(step(2, &World::default()), Do::Done);
    }

    #[test]
    fn imp_journal_stages() {
        let q = &db().unwrap().quests["imp"];
        assert_eq!(q.stages.len(), 3);
        let s1 = norm("@str@I have spoken to Wizard Mizgog.||@dbl@I need to collect some items by killing Imps.|@dre@1 Black Bead|@dre@1 Red Bead|@dre@1 White Bead|@dre@1 Yellow Bead|");
        assert_eq!(stage_of(q, &s1), Some(1));
        let s2 = norm("@str@I have spoken to Wizard Mizgog.||@str@I have collected all the beads.||@str@Wizard Mizgog thanked me for finding his beads and gave|@str@me an Amulet of Accuracy.|@red@QUEST COMPLETE!");
        assert_eq!(stage_of(q, &s2), Some(2));
    }

    #[test]
    fn imp_spots_spread() {
        // two hunters with different player indexes start at different spots; one hunter moves on after ~3 min
        let mut a = World::default(); a.pid = Some(1);
        let mut b = World::default(); b.pid = Some(2);
        assert_ne!(imp_spot(&a), imp_spot(&b));
        let first = imp_spot(&a);
        a.frames = 300;
        assert_ne!(imp_spot(&a), first);
        assert!(IMP_SPOTS.iter().all(|s| s.0 == 0));
        // all on the mainland, none needs a boat: Karamja's north shore (Musa Point) is south of z 3190 west of x 3000
        assert!(IMP_SPOTS.iter().all(|s| s.2 >= 3200 || s.1 >= 3000), "an imp spot on Karamja");
    }
}
