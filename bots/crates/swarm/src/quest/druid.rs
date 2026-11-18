//! Druidic Ritual (questlist:druid). Content: scripts/areas/area_taverly/scripts/{kaqemeex,sanfew}.rs2 and
//! scripts/quests/quest_druid/scripts/quest_druid.rs2.
use super::{Do, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "druid", step };

pub const SANFEW: u16 = 454;
pub const KAQEMEEX: u16 = 455;
pub const CAULDRON_OF_THUNDER: u16 = 2142;
pub const RAW_BEEF: u16 = 2132;
pub const RAW_RAT_MEAT: u16 = 2134;
pub const RAW_BEAR_MEAT: u16 = 2136;
pub const RAW_CHICKEN: u16 = 2138;
pub const ENCHANTED_BEEF: u16 = 522;
pub const ENCHANTED_RAT_MEAT: u16 = 523;
pub const ENCHANTED_BEAR_MEAT: u16 = 524;
pub const ENCHANTED_CHICKEN: u16 = 525;
/// Kaqemeex coordinate verified from content cheat script (`npc_find(0_45_54_45_30, kaqemeex, 7, 0)`).
pub const AT_KAQEMEEX: (u8, i32, i32) = (0, 2925, 3486);
/// Sanfew in Taverley village (south of the druid circle).
/// upstairs (maps NPC 454: level 1, 2897,3426); on the ground floor Kit and Vic could never reach him (2026-11-18)
pub const AT_SANFEW: (u8, i32, i32) = (1, 2897, 3426);
/// Taverley dungeon cauldron (guide + content loc).
pub const AT_CAULDRON: (u8, i32, i32) = (0, 2893, 9831);

/// Stages (quests.json): 0 not started, 1 started, 2 spoken Sanfew, 3 ingredients handed in, 4 complete.
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: KAQEMEEX, at: AT_KAQEMEEX, choices: &["search of a quest", "try and help"] },
        1 => Do::Talk { npc: SANFEW, at: AT_SANFEW, choices: &["help purify the varrock stone circle"] },
        2 => {
            if w.has(ENCHANTED_BEEF) && w.has(ENCHANTED_RAT_MEAT) && w.has(ENCHANTED_BEAR_MEAT) && w.has(ENCHANTED_CHICKEN) {
                return Do::Talk { npc: SANFEW, at: AT_SANFEW, choices: &[] };
            }
            if w.has(RAW_BEEF) && !w.has(ENCHANTED_BEEF) { return Do::UseOnLoc { obj: RAW_BEEF, loc: CAULDRON_OF_THUNDER, at: AT_CAULDRON }; }
            if w.has(RAW_RAT_MEAT) && !w.has(ENCHANTED_RAT_MEAT) { return Do::UseOnLoc { obj: RAW_RAT_MEAT, loc: CAULDRON_OF_THUNDER, at: AT_CAULDRON }; }
            if w.has(RAW_BEAR_MEAT) && !w.has(ENCHANTED_BEAR_MEAT) { return Do::UseOnLoc { obj: RAW_BEAR_MEAT, loc: CAULDRON_OF_THUNDER, at: AT_CAULDRON }; }
            if w.has(RAW_CHICKEN) && !w.has(ENCHANTED_CHICKEN) { return Do::UseOnLoc { obj: RAW_CHICKEN, loc: CAULDRON_OF_THUNDER, at: AT_CAULDRON }; }
            Do::Talk { npc: SANFEW, at: AT_SANFEW, choices: &["what was i meant to be doing again"] }
        }
        3 => Do::Talk { npc: KAQEMEEX, at: AT_KAQEMEEX, choices: &[] },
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
    fn druid_steps() {
        assert!(matches!(step(0, &World::default()), Do::Talk { npc: KAQEMEEX, .. }));
        assert!(matches!(step(1, &World::default()), Do::Talk { npc: SANFEW, .. }));
        assert!(matches!(step(2, &inv(&[(RAW_BEEF, 1)])), Do::UseOnLoc { obj: RAW_BEEF, .. }));
        assert!(matches!(step(2, &inv(&[(RAW_RAT_MEAT, 1)])), Do::UseOnLoc { obj: RAW_RAT_MEAT, .. }));
        assert!(matches!(step(2, &inv(&[(RAW_BEAR_MEAT, 1)])), Do::UseOnLoc { obj: RAW_BEAR_MEAT, .. }));
        assert!(matches!(step(2, &inv(&[(RAW_CHICKEN, 1)])), Do::UseOnLoc { obj: RAW_CHICKEN, .. }));
        assert!(matches!(step(2, &inv(&[(ENCHANTED_BEEF, 1), (ENCHANTED_RAT_MEAT, 1), (ENCHANTED_BEAR_MEAT, 1), (ENCHANTED_CHICKEN, 1)])), Do::Talk { npc: SANFEW, .. }));
        assert!(matches!(step(2, &World::default()), Do::Talk { npc: SANFEW, choices, .. } if choices.iter().any(|c| c.contains("meant"))));
        assert!(matches!(step(3, &World::default()), Do::Talk { npc: KAQEMEEX, .. }));
        assert_eq!(step(4, &World::default()), Do::Done);
    }

    #[test]
    fn druid_journal_stages() {
        let q = &db().unwrap().quests["druid"];
        assert_eq!(q.stages.len(), 5);
        let s2 = norm("@str@I told Kaqemeex I would help them prepare their ceremony.||@dre@Sanfew@dbl@ told me for the ritual they would need me to place|@dre@raw bear meat@dbl@, @dre@raw chicken@dbl@, @dre@raw rat meat@dbl@ and @dre@raw beef@dbl@ in|the@dre@ Cauldron of Thunder@dbl@ in the @dre@dungeon South@dbl@ of @dre@Taverley");
        assert_eq!(stage_of(q, &s2), Some(2));
    }
}
