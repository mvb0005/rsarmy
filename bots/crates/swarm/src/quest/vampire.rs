//! Vampire Slayer (questlist:vampire). Content: quest_vampire + morgan/harlow + cupboard scripts.
use super::{Do, Done, Link, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "vampire", step };

pub const MORGAN: u16 = 755;
pub const DR_HARLOW: u16 = 756;
pub const JOLLYBOAR_BARTENDER: u16 = 731;
pub const COUNT_DRAYNOR: u16 = 757;
pub const GARLIC_CUPBOARD_SHUT: u16 = 2612;
/// the shut cupboard's op1 is Open: it becomes this one for 300 ticks, whose op1 Search gives the garlic (cupboards.rs2)
pub const GARLIC_CUPBOARD_OPEN: u16 = 2613;
pub const COFFIN_CLOSED: u16 = 2614;
pub const STAKE: u16 = 1549;
pub const GARLIC: u16 = 1550;
pub const BEER: u16 = 1917;
pub const HAMMER: u16 = 2347;
/// Lumbridge General Store (lumbridge.inv generalshop1: stock7=hammer → shop slot 6), its shop keeper (op3 Trade)
pub const LUMBRIDGE_SHOPKEEPER: u16 = 520;
pub const AT_LUMBRIDGE_SHOP: (u8, i32, i32) = (0, 3209, 3247);
pub const LUMBRIDGE_HAMMER_SLOT: usize = 6;
pub const DRAYNOR_BOOTH: (u16, i32, i32) = crate::ids::LOC_BANK_BOOTH_DRAYNOR;
/// Morgan's spawn (gen-guides Content.spawns).
pub const AT_MORGAN: (u8, i32, i32) = (0, 3098, 3268);
/// Morgan's house cupboard coordinate (cupboards.rs2 `1_48_51_24_4`).
pub const AT_GARLIC_CUPBOARD: (u8, i32, i32) = (1, 3096, 3268);
/// Jolly Boar Inn / Dr Harlow area (gen-guides Content.spawns).
pub const AT_JOLLY_BOAR: (u8, i32, i32) = (0, 3277, 3492);
/// Count Draynor coffin location (guide + quest_vampire loc config).
pub const AT_COFFIN: (u8, i32, i32) = (0, 3077, 9775);

/// Stages (quests.json): 0 not started, 1 started (find Harlow), 2 got Harlow lead + stake path, 3 complete.
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: MORGAN, at: AT_MORGAN, choices: &["up for an adventure"] },
        1 => Do::Talk { npc: DR_HARLOW, at: AT_JOLLY_BOAR, choices: &["morgan needs your help"] },
        2 => {
            if !w.has(STAKE) {
                if !w.has(BEER) {
                    if w.inv.count(crate::ids::COINS) < 2 { return Do::Withdraw { obj: crate::ids::COINS, booth: DRAYNOR_BOOTH }; }
                    return Do::Talk { npc: JOLLYBOAR_BARTENDER, at: AT_JOLLY_BOAR, choices: &["beer please"] };
                }
                return Do::Talk { npc: DR_HARLOW, at: AT_JOLLY_BOAR, choices: &[] };
            }
            if !w.has(GARLIC) {
                // Open the shut cupboard, then Search the open one (the old "op1 the shut one until garlic" opened it once,
                // then every resend named a loc that was gone: Wyn Steel, 2026-11-18). Bots can't see which is there (another
                // bot may have left it open for 300 ticks), so the plan alternates: open + search, or search directly.
                if (w.frames / 40) % 2 == 0 {
                    return Do::Chain(&[
                        Link::OpLoc { loc: GARLIC_CUPBOARD_SHUT, op: 1, at: AT_GARLIC_CUPBOARD, until: Until::Msg("You open the cupboard") },
                        Link::OpLoc { loc: GARLIC_CUPBOARD_OPEN, op: 1, at: AT_GARLIC_CUPBOARD, until: Until::Has(GARLIC) },
                    ]);
                }
                return Do::OpLoc { loc: GARLIC_CUPBOARD_OPEN, op: 1, at: AT_GARLIC_CUPBOARD, gets: Some(GARLIC) };
            }
            // a hammer: from the bank if it has one, else bought (Steels' banks had none: Wyn and Lux gave up on
            // "the bank has no 2347", 2026-11-18)
            if !w.has(HAMMER) {
                if w.bank_seen && w.bank.count(HAMMER) > 0 { return Do::Withdraw { obj: HAMMER, booth: DRAYNOR_BOOTH }; }
                if w.inv.count(crate::ids::COINS) < 20 { return Do::Withdraw { obj: crate::ids::COINS, booth: DRAYNOR_BOOTH }; }
                return Do::Buy { npc: LUMBRIDGE_SHOPKEEPER, at: AT_LUMBRIDGE_SHOP, obj: HAMMER, slot: LUMBRIDGE_HAMMER_SLOT };
            }
            // Open the coffin once to spawn Count Draynor, then wait for the stake to be consumed by the fight script.
            let fighting = w.npcs.list.iter().any(|n| n.ntype == COUNT_DRAYNOR && w.dist(n.x, n.z) <= 12);
            if !fighting { return Do::OpLocOnce { loc: COFFIN_CLOSED, op: 1, at: AT_COFFIN, timeout: 30 }; }
            Do::Wait { done: Done::Lacks(STAKE), timeout: 240 }
        }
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
            // coins stack in one slot; everything else one per slot
            if *obj == crate::ids::COINS { w.inv.slots[i] = Some((*obj, *n)); i += 1; continue; }
            for _ in 0..*n {
                w.inv.slots[i] = Some((*obj, 1));
                i += 1;
            }
        }
        w
    }

    #[test]
    fn vampire_steps() {
        assert!(matches!(step(0, &World::default()), Do::Talk { npc: MORGAN, .. }));
        assert!(matches!(step(1, &World::default()), Do::Talk { npc: DR_HARLOW, .. }));
        assert!(matches!(step(2, &inv(&[])), Do::Withdraw { obj: crate::ids::COINS, .. }));
        assert!(matches!(step(2, &inv(&[(crate::ids::COINS, 25)])), Do::Talk { npc: JOLLYBOAR_BARTENDER, .. }));
        assert!(matches!(step(2, &inv(&[(BEER, 1)])), Do::Talk { npc: DR_HARLOW, .. }));
        // frames 0: open + search; frames 40: the cupboard may be open already, search it
        assert!(matches!(step(2, &inv(&[(STAKE, 1)])), Do::Chain(_)));
        let mut w = inv(&[(STAKE, 1)]); w.frames = 40;
        assert!(matches!(step(2, &w), Do::OpLoc { loc: GARLIC_CUPBOARD_OPEN, gets: Some(GARLIC), .. }));
        // no hammer, bank unknown or empty of hammers: buy one (coins first)
        assert!(matches!(step(2, &inv(&[(STAKE, 1), (GARLIC, 1)])), Do::Withdraw { obj: crate::ids::COINS, .. }));
        assert!(matches!(step(2, &inv(&[(STAKE, 1), (GARLIC, 1), (crate::ids::COINS, 100)])), Do::Buy { obj: HAMMER, slot: LUMBRIDGE_HAMMER_SLOT, .. }));
        assert!(matches!(step(2, &inv(&[(STAKE, 1), (GARLIC, 1), (HAMMER, 1)])), Do::OpLocOnce { loc: COFFIN_CLOSED, .. }));
    }

    #[test]
    fn vampire_journal_stages() {
        let q = &db().unwrap().quests["vampire"];
        assert_eq!(q.stages.len(), 4);
        let s1 = norm("@str@I spoke to Morgan in Draynor Village. He told me that the|@str@locals are being attacked by a terrifying Vampire!||@dbl@I need to speak to @dre@Dr Harlow@dbl@ who can normally be found in the @dre@Jolly Boar Inn@dbl@ North East of @dre@Varrock@dbl@.");
        assert_eq!(stage_of(q, &s1), Some(1));
        let s2 = norm("@str@I have spoken to Dr Harlow. He seemed terribly drunk, and|@str@he kept asking me to buy him drinks.||@str@Dr Harlow gave me a stake to finish off the Vampire when|@str@I'm fighting it. I've got a hammer to drive the stake deep|@str@into the Vampire's chest.||");
        assert_eq!(stage_of(q, &s2), Some(2));
    }
}
