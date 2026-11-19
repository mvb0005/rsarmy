//! Goblin Diplomacy (questlist:gobdip). Content: quests/quest_gobdip/scripts/{quest_gobdip,goblin_mail}.rs2,
//! area_port_sarim/scripts/bartender.rs2 (start), area_falador/scripts/goblin_village/general_{bentnoze,wartface}.rs2,
//! area_draynor/scripts/aggie.rs2 (dyes: use 3 redberries / 2 onions / 2 woad leaves on her, 5 coins each),
//! area_falador/scripts/wyson_the_gardener.rs2 (2 woad leaves for 20 coins), skill_crafting dye_cape.rs2 (red + yellow
//! = orange), drop tables/scripts/goblin.rs2 (village goblins drop goblin mail 10/128).
//!
//! Three goblin mails, handed to the generals one per stage: orange (2), dark blue (3), plain brown (4); stage 5 (gave
//! brown) completes on the next talk. Everything is gathered once and the dyeing happens in the inventory.
use super::{Do, Done, Quest};
use crate::ids::COINS;
use crate::world::World;

pub const QUEST: Quest = Quest { id: "gobdip", step };

// npcs (pack/npc.pack) and their map spawns (maps/*.jm2 NPC sections)
pub const BARTENDER: u16 = 734; // rustyanchor_bartender
pub const BENTNOZE: u16 = 296;
pub const VILLAGE_GOBLIN: u16 = 298; // goblin_greenarmour: goblin_village_drop_table
pub const AGGIE: u16 = 922;
pub const WYSON: u16 = 36;
pub const AT_BARTENDER: (u8, i32, i32) = (0, 3045, 3257);
pub const AT_GENERALS: (u8, i32, i32) = (0, 2958, 3511);
pub const AT_VILLAGE_GOBLINS: (u8, i32, i32) = (0, 2953, 3500);
pub const AT_AGGIE: (u8, i32, i32) = (0, 3086, 3259);
pub const AT_WYSON: (u8, i32, i32) = (0, 3027, 3379);

// objs (pack/obj.pack)
pub const MAIL: u16 = 288; // goblin_armour (brown)
pub const MAIL_ORANGE: u16 = 286;
pub const MAIL_BLUE: u16 = 287; // goblin_armour_darkblue
pub const REDBERRIES: u16 = 1951;
pub const ONION: u16 = 1957;
pub const WOAD: u16 = 1793;
pub const RED_DYE: u16 = 1763;
pub const YELLOW_DYE: u16 = 1765;
pub const BLUE_DYE: u16 = 1767;
pub const ORANGE_DYE: u16 = 1769;

/// onion loc (pickables.rs2: oploc2 "You pick an onion.") and the field north of Rimmington (m46_50 LOC 3366)
pub const LOC_ONION: u16 = 3366;
pub const ONION_TILES: &[(u8, i32, i32)] = &[(0, 2946, 3249), (0, 2948, 3251), (0, 2950, 3253), (0, 2952, 3249), (0, 2946, 3253), (0, 2950, 3249)];
/// redberry ground spawns south-east of Varrock (m51_52 OBJ 1951); Wydin's store holds just one at a time
pub const BERRY_SPOTS: &[(i32, i32)] = &[(3267, 3371), (3271, 3366), (3278, 3374)];

pub const KEEP: &[u16] = &[MAIL, MAIL_ORANGE, MAIL_BLUE, REDBERRIES, ONION, WOAD, RED_DYE, YELLOW_DYE, BLUE_DYE, ORANGE_DYE, COINS];

/// Stages (quests.json, no leading "always" branch): 0 not started, 1 started (talk to the generals), 2 bring orange,
/// 3 bring blue, 4 bring brown, 5 gave brown (the next talk queues the completion), 6 complete.
fn step(stage: usize, w: &World) -> Do {
    let talk_generals = Do::Talk { npc: BENTNOZE, at: AT_GENERALS, choices: &["pick an armour colour"] };
    match stage {
        0 => Do::Talk { npc: BARTENDER, at: AT_BARTENDER, choices: &["Not very busy in here today"] },
        1 | 5 => talk_generals,
        2..=4 => {
            let (orange, blue) = (w.has(MAIL_ORANGE), w.has(MAIL_BLUE));
            // the one this stage takes, in hand: hand it over
            if (stage == 2 && orange) || (stage == 3 && blue) || (stage == 4 && w.has(MAIL)) { return talk_generals; }
            let need_orange = stage == 2 && !orange;
            let need_blue = stage <= 3 && !blue;
            // plain mails still to come by: one per colour still to dye, plus the brown one
            let plain_needed = need_orange as u32 + need_blue as u32 + 1;
            if w.inv.count(MAIL) < plain_needed {
                return Do::Kill { npc: VILLAGE_GOBLIN, at: AT_VILLAGE_GOBLINS, drop: MAIL };
            }
            // Aggie takes 5 a dye, Wyson 20: fetch them once, before the first purchase
            let coins = w.inv.count(COINS);
            if need_orange {
                if w.has(ORANGE_DYE) { return Do::UseOnHeld { obj: ORANGE_DYE, onto: MAIL, done: Done::Has(MAIL_ORANGE) }; }
                if w.has(RED_DYE) && w.has(YELLOW_DYE) { return Do::UseOnHeld { obj: RED_DYE, onto: YELLOW_DYE, done: Done::Has(ORANGE_DYE) }; }
                if !w.has(RED_DYE) {
                    if w.inv.count(REDBERRIES) >= 3 {
                        if coins < 5 { return withdraw_coins(); }
                        return Do::UseOnNpc { obj: REDBERRIES, npc: AGGIE, at: AT_AGGIE, gives: RED_DYE };
                    }
                    return Do::Take { obj: REDBERRIES, spots: BERRY_SPOTS };
                }
                if w.inv.count(ONION) >= 2 {
                    if coins < 5 { return withdraw_coins(); }
                    return Do::UseOnNpc { obj: ONION, npc: AGGIE, at: AT_AGGIE, gives: YELLOW_DYE };
                }
                return Do::Pick { loc: LOC_ONION, op: 2, at: ONION_TILES, msg: "You pick an onion" };
            }
            // need_blue
            if w.has(BLUE_DYE) { return Do::UseOnHeld { obj: BLUE_DYE, onto: MAIL, done: Done::Has(MAIL_BLUE) }; }
            if w.inv.count(WOAD) >= 2 {
                if coins < 5 { return withdraw_coins(); }
                return Do::UseOnNpc { obj: WOAD, npc: AGGIE, at: AT_AGGIE, gives: BLUE_DYE };
            }
            if coins < 25 { return withdraw_coins(); } // Wyson 20, then Aggie 5
            Do::Talk { npc: WYSON, at: AT_WYSON, choices: &["looking for woad leaves", "How about 20 coins"] }
        }
        _ => Do::Done,
    }
}

/// all the bank's coins (Withdraw takes the whole stack: one trip covers the rest of the quest)
fn withdraw_coins() -> Do { Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR } }

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        let mut i = 0;
        for (o, n) in items {
            if *o == COINS { w.inv.slots[i] = Some((*o, *n)); i += 1; continue; }
            for _ in 0..*n { w.inv.slots[i] = Some((*o, 1)); i += 1; }
        }
        w
    }

    #[test]
    fn gobdip_steps() {
        assert!(matches!(step(0, &inv(&[])), Do::Talk { npc: BARTENDER, .. }));
        assert!(matches!(step(1, &inv(&[])), Do::Talk { npc: BENTNOZE, .. }));
        // stage 2 from nothing: three mails first
        assert!(matches!(step(2, &inv(&[(MAIL, 2)])), Do::Kill { npc: VILLAGE_GOBLIN, drop: MAIL, .. }));
        let three = &[(MAIL, 3), (COINS, 100)];
        assert!(matches!(step(2, &inv(three)), Do::Take { obj: REDBERRIES, .. }));
        assert!(matches!(step(2, &inv(&[(MAIL, 3), (COINS, 100), (REDBERRIES, 3)])), Do::UseOnNpc { obj: REDBERRIES, gives: RED_DYE, .. }));
        assert!(matches!(step(2, &inv(&[(MAIL, 3), (COINS, 100), (RED_DYE, 1), (ONION, 1)])), Do::Pick { loc: LOC_ONION, .. }));
        assert!(matches!(step(2, &inv(&[(MAIL, 3), (COINS, 100), (RED_DYE, 1), (ONION, 2)])), Do::UseOnNpc { obj: ONION, gives: YELLOW_DYE, .. }));
        assert!(matches!(step(2, &inv(&[(MAIL, 3), (COINS, 100), (RED_DYE, 1), (YELLOW_DYE, 1)])), Do::UseOnHeld { obj: RED_DYE, onto: YELLOW_DYE, .. }));
        assert!(matches!(step(2, &inv(&[(MAIL, 3), (COINS, 100), (ORANGE_DYE, 1)])), Do::UseOnHeld { obj: ORANGE_DYE, onto: MAIL, .. }));
        assert!(matches!(step(2, &inv(&[(MAIL, 2), (MAIL_ORANGE, 1)])), Do::Talk { npc: BENTNOZE, .. }));
        // stage 3: the blue one (woad from Wyson, dye from Aggie)
        assert!(matches!(step(3, &inv(&[(MAIL, 2), (COINS, 100)])), Do::Talk { npc: WYSON, .. }));
        assert!(matches!(step(3, &inv(&[(MAIL, 2), (COINS, 100), (WOAD, 2)])), Do::UseOnNpc { obj: WOAD, gives: BLUE_DYE, .. }));
        assert!(matches!(step(3, &inv(&[(MAIL, 2), (BLUE_DYE, 1)])), Do::UseOnHeld { obj: BLUE_DYE, onto: MAIL, .. }));
        assert!(matches!(step(3, &inv(&[(MAIL, 1), (MAIL_BLUE, 1)])), Do::Talk { npc: BENTNOZE, .. }));
        assert!(matches!(step(4, &inv(&[(MAIL, 1)])), Do::Talk { npc: BENTNOZE, .. }));
        assert!(matches!(step(4, &inv(&[])), Do::Kill { .. }));
        assert!(matches!(step(5, &inv(&[])), Do::Talk { npc: BENTNOZE, .. }));
        assert_eq!(step(6, &inv(&[])), Do::Done);
    }

    #[test]
    fn gobdip_journal_stages() {
        let q = &super::super::db().unwrap().quests["gobdip"];
        assert_eq!(q.stages.len(), 7);
        assert!(super::super::is_complete(q, 6));
        // the journal's own last lines per stage (gobdip_journal.rs2, normalized): stages 3 and 4 must not read as 5
        let n = super::super::norm;
        let s3 = n("I gave some Orange Goblin Armour to General Wartface and General Bentnoze, but they didn't like it. They asked me to bring them some Blue Goblin Armour to try out instead.");
        assert_eq!(super::super::stage_of(q, &s3), Some(3), "{s3}");
        let s4 = n("I gave some Blue Goblin Armour to General Wartface and General Bentnoze, but they didn't like it. They asked me to bring them some of their original Brown Goblin Armour to try out instead.");
        assert_eq!(super::super::stage_of(q, &format!("{s3} {s4}")), Some(4));
        let s5 = n("They asked me to bring them some of their original Brown Goblin Armour to try out instead. I gave General Wartface and General Bentnoze some of their original Brown Goblin Armour. I should see if they liked the Brown Goblin Armour.");
        assert_eq!(super::super::stage_of(q, &format!("{s3} {s5}")), Some(5));
    }
}
