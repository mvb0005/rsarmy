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
/// Taverley dungeon cauldron (maps loc 2142). Reached through the room's east gate (loc 1557/1558 at 2898,9831): the
/// west cauldron doors (2889) animate the two suits of armour when opened from outside (prison_doors.rs2).
pub const AT_CAULDRON: (u8, i32, i32) = (0, 2893, 9831);
/// the four meats: guaranteed drops (drop tables _cow, _giantrat, _bear, _chicken), nearest spawns (maps NPC)
pub const COW: u16 = 81;
pub const AT_COWS: (u8, i32, i32) = (0, 2921, 3288); // Falador south farm
pub const GIANT_RAT: u16 = 87;
/// south of Port Sarim (maps NPC 87 at 2995,3191 / 2999,3194). The ones at 2930,3252 are inside Melzar's Maze (Dragon Slayer
/// key door): Kit and Vic Steel got "no path" after the locked melzardoor (2026-11-18)
pub const AT_GIANT_RATS: (u8, i32, i32) = (0, 2997, 3192);
pub const BLACK_BEAR: u16 = 106; // darkbear, level 19
pub const AT_BEARS: (u8, i32, i32) = (0, 2966, 3474); // north of Falador
pub const CHICKEN: u16 = 41;
/// Falador (maps NPC 41); the 2852,3371 pen west of Taverley has no walking path in
pub const AT_CHICKENS: (u8, i32, i32) = (0, 2966, 3346);
/// (raw, enchanted, npc, where): the order they're gathered in
const MEATS: [(u16, u16, u16, (u8, i32, i32)); 4] = [
    (RAW_RAT_MEAT, ENCHANTED_RAT_MEAT, GIANT_RAT, AT_GIANT_RATS),
    (RAW_BEEF, ENCHANTED_BEEF, COW, AT_COWS),
    (RAW_BEAR_MEAT, ENCHANTED_BEAR_MEAT, BLACK_BEAR, AT_BEARS),
    (RAW_CHICKEN, ENCHANTED_CHICKEN, CHICKEN, AT_CHICKENS),
];

/// Stages (quests.json; no leading "always" branch): 0 not started, 1 started (Sanfew), 2 spoken to Sanfew (meats), 3
/// ingredients handed in (Kaqemeex), 4 complete.
/// Dialogue (kaqemeex.rs2, sanfew.rs2): Kaqemeex is three menus, "I'm in search of a quest." → "What about the stone
/// circle full of dark wizards?" → "Ok, I will try and help."; Sanfew's first talk sets stage 2 and then asks "Where can I
/// find this cauldron? / Ok, I'll do that then." (Kit and Vic Steel failed there: no choice matched, 2026-11-18).
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: KAQEMEEX, at: AT_KAQEMEEX, choices: &["search of a quest", "stone circle full of dark wizards", "try and help"] },
        1 => Do::Talk { npc: SANFEW, at: AT_SANFEW, choices: &["help purify the varrock stone circle", "i'll do that then"] },
        2 => {
            if MEATS.iter().all(|m| w.has(m.1)) { return Do::Talk { npc: SANFEW, at: AT_SANFEW, choices: &[] }; }
            // every raw meat first (four kill sites around Falador / Taverley), then one dungeon trip dips them all
            if let Some(m) = MEATS.iter().find(|m| !w.has(m.0) && !w.has(m.1)) { return Do::Kill { npc: m.2, at: m.3, drop: m.0 }; }
            match MEATS.iter().find(|m| w.has(m.0) && !w.has(m.1)) {
                Some(m) => Do::UseOnLoc { obj: m.0, loc: CAULDRON_OF_THUNDER, at: AT_CAULDRON },
                None => Do::Talk { npc: SANFEW, at: AT_SANFEW, choices: &[] },
            }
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
        assert!(matches!(step(0, &World::default()), Do::Talk { npc: KAQEMEEX, choices, .. } if choices.iter().any(|c| c.contains("dark wizards"))));
        assert!(matches!(step(1, &World::default()), Do::Talk { npc: SANFEW, choices, .. } if choices.iter().any(|c| c.contains("do that then"))));
        // nothing yet: kill a giant rat first
        assert!(matches!(step(2, &World::default()), Do::Kill { npc: GIANT_RAT, drop: RAW_RAT_MEAT, .. }));
        assert!(matches!(step(2, &inv(&[(RAW_RAT_MEAT, 1)])), Do::Kill { npc: COW, drop: RAW_BEEF, .. }));
        assert!(matches!(step(2, &inv(&[(RAW_RAT_MEAT, 1), (RAW_BEEF, 1), (RAW_BEAR_MEAT, 1)])), Do::Kill { npc: CHICKEN, .. }));
        // all four raw: dip them one by one
        let raw = inv(&[(RAW_RAT_MEAT, 1), (RAW_BEEF, 1), (RAW_BEAR_MEAT, 1), (RAW_CHICKEN, 1)]);
        assert!(matches!(step(2, &raw), Do::UseOnLoc { obj: RAW_RAT_MEAT, loc: CAULDRON_OF_THUNDER, .. }));
        assert!(matches!(step(2, &inv(&[(ENCHANTED_RAT_MEAT, 1), (RAW_BEEF, 1), (RAW_BEAR_MEAT, 1), (RAW_CHICKEN, 1)])), Do::UseOnLoc { obj: RAW_BEEF, .. }));
        let all = inv(&[(ENCHANTED_BEEF, 1), (ENCHANTED_RAT_MEAT, 1), (ENCHANTED_BEAR_MEAT, 1), (ENCHANTED_CHICKEN, 1)]);
        assert!(matches!(step(2, &all), Do::Talk { npc: SANFEW, .. }));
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
