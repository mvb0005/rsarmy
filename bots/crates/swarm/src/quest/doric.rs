//! Doric's Quest (questlist:doric). Content: scripts/quests/quest_doric/scripts/{quest_doric,doric_journal}.rs2.
//! The quest itself only checks carrying 6 clay, 4 copper ore, and 2 iron ore when talking to Doric.
use super::{Do, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "doric", step };

pub const DORIC: u16 = 284;
pub const CLAY: u16 = 434;
pub const COPPER_ORE: u16 = 436;
pub const IRON_ORE: u16 = 440;
/// Doric's spawn (gen-guides): north of Falador.
pub const AT_DORIC: (u8, i32, i32) = (0, 2952, 3451);

/// Stages (quests.json): 0 not started, 1 started (bring ore), 2 complete.
fn step(stage: usize, _w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: DORIC, at: AT_DORIC, choices: &["I wanted to use your anvils", "Yes, I will get you materials"] },
        1 => Do::Talk { npc: DORIC, at: AT_DORIC, choices: &[] },
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::{db, norm, stage_of};

    fn inv(items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        let mut i = 0usize;
        for (obj, n) in items {
            for _ in 0..*n {
                w.inv.slots[i] = Some((*obj, 1));
                i += 1;
            }
        }
        w
    }

    #[test]
    fn doric_steps() {
        assert!(matches!(step(0, &World::default()), Do::Talk { npc: DORIC, .. }));
        assert!(matches!(step(1, &inv(&[(CLAY, 5), (COPPER_ORE, 4), (IRON_ORE, 2)])), Do::Talk { npc: DORIC, .. }));
        assert!(matches!(step(1, &inv(&[(CLAY, 6), (COPPER_ORE, 4), (IRON_ORE, 2)])), Do::Talk { npc: DORIC, .. }));
        assert_eq!(step(2, &World::default()), Do::Done);
    }

    #[test]
    fn doric_journal_stages() {
        let q = &db().unwrap().quests["doric"];
        assert_eq!(q.stages.len(), 3);
        let s1 = norm("@str@I have spoken to @dre@Doric||@dbl@I need to collect some items and bring them to @dre@Doric|@dre@6 Clay|@dre@4 Copper Ore|@dre@2 Iron Ore|");
        assert_eq!(stage_of(q, &s1), Some(1));
        let s2 = norm("@str@I have spoken to @dre@Doric||@str@I have collected some Clay, Copper Ore, and Iron Ore.||@str@Doric rewarded me for all my hard work.|@str@I can now use Doric's Anvils whenever I want.|@red@QUEST COMPLETE!");
        assert_eq!(stage_of(q, &s2), Some(2));
    }
}
