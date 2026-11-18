//! The Restless Ghost (questlist:priest). Content: scripts/quests/quest_priest/scripts/{priest_journal,restless_ghost,quest_priest}.rs2.
//! Quest flow: Father Aereck → Father Urhney (amulet) → ghost (while amulet is worn) → skull at the Wizards' Tower
//! basement → use skull on the open coffin.
use super::{Do, Link, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "priest", step };

pub const FATHER_AERECK: u16 = 456;
pub const GHOST: u16 = 457;
pub const FATHER_URHNEY: u16 = 458;
pub const AMULET_OF_GHOSTSPEAK: u16 = 552;
pub const GHOST_SKULL: u16 = 553;
pub const SHUT_GHOST_COFFIN: u16 = 2145;
pub const OPEN_GHOST_COFFIN: u16 = 2146;
/// Quest-relevant points: church, Urhney's shack in Lumbridge swamp, graveyard coffin, and the skull in the Wizards'
/// Tower basement. `0_48_149_48_29` in quest_priest.rs2 decodes to x=3120,z=9565.
pub const AT_AERECK: (u8, i32, i32) = (0, 3243, 3207);
/// his map spawn (maps/m50_49.jm2 NPC 35,17): the old (3147,3176) was open swamp water, no arrival tile (rsarmy-4c, 2026-11-18)
pub const AT_URHNEY: (u8, i32, i32) = (0, 3235, 3153);
pub const AT_GHOST: (u8, i32, i32) = (0, 3249, 3192);
pub const AT_SKULL: (u8, i32, i32) = (0, 3120, 9565);

/// Stages (quests.json): 0 not started, 1 started, 2 got amulet, 3 spoke to ghost, 4 got skull, 5 complete.
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: FATHER_AERECK, at: AT_AERECK, choices: &["looking for a quest"] },
        1 => Do::Talk { npc: FATHER_URHNEY, at: AT_URHNEY, choices: &["aereck sent me to talk to you", "got a ghost haunting"] },
        2 => {
            if w.worn.count(AMULET_OF_GHOSTSPEAK) == 0 {
                if w.inv.count(AMULET_OF_GHOSTSPEAK) > 0 { return Do::Wear { obj: AMULET_OF_GHOSTSPEAK }; }
                return Do::Talk { npc: FATHER_URHNEY, at: AT_URHNEY, choices: &["lost the amulet"] };
            }
            Do::Talk { npc: GHOST, at: AT_GHOST, choices: &["problem is"] }
        }
        3 => Do::TakeAt { obj: GHOST_SKULL, at: AT_SKULL },
        4 => {
            if !w.has(GHOST_SKULL) { return Do::TakeAt { obj: GHOST_SKULL, at: AT_SKULL }; }
            Do::Chain(&[
                Link::OpLoc { loc: SHUT_GHOST_COFFIN, op: 1, at: AT_GHOST, until: Until::Msg("open the coffin") },
                Link::UseOnLoc { obj: GHOST_SKULL, loc: OPEN_GHOST_COFFIN, at: AT_GHOST, until: Until::Lacks(GHOST_SKULL) },
            ])
        }
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::{db, norm, stage_of};

    fn with_inv(items: &[(u16, u32)]) -> World {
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
    fn priest_steps() {
        assert!(matches!(step(0, &World::default()), Do::Talk { npc: FATHER_AERECK, .. }));
        assert!(matches!(step(1, &World::default()), Do::Talk { npc: FATHER_URHNEY, .. }));
        assert!(matches!(step(2, &with_inv(&[])), Do::Talk { npc: FATHER_URHNEY, .. }), "lost amulet: get a replacement");
        assert!(matches!(step(2, &with_inv(&[(AMULET_OF_GHOSTSPEAK, 1)])), Do::Wear { obj: AMULET_OF_GHOSTSPEAK }));
        let mut worn = World::default();
        worn.worn.slots = vec![None; 14];
        worn.worn.slots[0] = Some((AMULET_OF_GHOSTSPEAK, 1));
        assert!(matches!(step(2, &worn), Do::Talk { npc: GHOST, .. }));
        assert!(matches!(step(3, &World::default()), Do::TakeAt { obj: GHOST_SKULL, .. }));
        assert!(matches!(step(4, &with_inv(&[])), Do::TakeAt { obj: GHOST_SKULL, .. }), "lost skull: take it again");
        assert!(matches!(step(4, &with_inv(&[(GHOST_SKULL, 1)])), Do::Chain(_)));
        assert_eq!(step(5, &World::default()), Do::Done);
    }

    #[test]
    fn priest_journal_stages() {
        let q = &db().unwrap().quests["priest"];
        assert_eq!(q.stages.len(), 6);
        let s2 = norm("@str@Father Aereck asked me to help him deal with the Ghost in|@str@the graveyard next to the church.|@str@I found Father Urhney in the swamp south of Lumbridge. He|@str@gave me an Amulet of Ghostspeak to talk to the ghost.|@dbl@I should talk to the @dre@Ghost@dbl@ to find out why it is haunting the|@dre@graveyard crypt@dbl@.");
        assert_eq!(stage_of(q, &s2), Some(3));
        let s3 = norm("@str@I spoke to the Ghost and he told me he could not rest in|@str@peace because an evil wizard had stolen his skull.|@dbl@I should go and search the @dre@Wizard's Tower South West of|@dre@Lumbridge@dbl@ for the @dre@Ghost's Skull@dbl@.");
        assert_eq!(stage_of(q, &s3), Some(4));
    }
}
