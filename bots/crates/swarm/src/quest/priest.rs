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
/// the skull's map spawn (maps/m48_149.jm2 OBJ 48,31); the old 3120,9565 was 2 tiles off, so the respawn wait never saw
/// a stack there and Kit Steel waited out the 45 min stage limit (2026-11-18)
pub const AT_SKULL: (u8, i32, i32) = (0, 3120, 9567);

/// Stages (quests.json index): this journal has a leading "always" branch (the heading), so the progress varp is one
/// behind: 0/1 not started (0 = the red quest list without a journal read), 2 started (find Urhney), 3 spoken to
/// Urhney (wear the amulet, talk to the ghost), 4 spoken to the ghost (skull), 5 obtained the skull (coffin; the
/// complete lines share this branch: done only when the journal says "QUEST COMPLETE"). Steels at "stage 2" got the
/// start-of-quest menu from Urhney while the spec asked for "lost the amulet" (2026-11-18).
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 | 1 => Do::Talk { npc: FATHER_AERECK, at: AT_AERECK, choices: &["looking for a quest"] },
        2 => Do::Talk { npc: FATHER_URHNEY, at: AT_URHNEY, choices: &["aereck sent me to talk to you", "got a ghost haunting"] },
        3 => {
            if w.worn.count(AMULET_OF_GHOSTSPEAK) == 0 {
                if w.inv.count(AMULET_OF_GHOSTSPEAK) > 0 { return Do::Wear { obj: AMULET_OF_GHOSTSPEAK }; }
                return Do::Talk { npc: FATHER_URHNEY, at: AT_URHNEY, choices: &["lost the amulet"] };
            }
            // the ghost is spawned (100 ticks) by opening the shut coffin or searching the open one
            // (check_restlessghost_spawn); Fen, Gus, Sol and Tam talked to nobody (2026-11-18). Bots can't see which
            // coffin is there: alternate open / search, like the garlic cupboard.
            if !w.npcs.list.iter().any(|n| n.ntype == GHOST && w.dist(n.x, n.z) <= 10) {
                // seen open (world.rs loc changes): search it; else alternate as before
                let open = w.loc_changed(AT_GHOST.1, AT_GHOST.2) == Some(OPEN_GHOST_COFFIN);
                if !open && (w.frames / 40) % 2 == 0 {
                    return Do::Chain(&[Link::OpLoc { loc: SHUT_GHOST_COFFIN, op: 1, at: AT_GHOST, until: Until::Msg("You open the coffin") }]);
                }
                return Do::OpLoc { loc: OPEN_GHOST_COFFIN, op: 1, at: AT_GHOST, gets: None };
            }
            Do::Talk { npc: GHOST, at: AT_GHOST, choices: &["problem is"] }
        }
        4 | 5 if !w.has(GHOST_SKULL) => {
            // banked by another quest's bank-first rule: [opobj3,ghostskull] then answers "You already have the
            // Ghost's skull." in a mesbox (no game message) and the take never lands. Gus Steel stood on the spawn
            // through 12 timed-out takes right after a login, his bank not yet seen (2026-11-18): look in it first.
            if !w.bank_seen || w.bank.count(GHOST_SKULL) > 0 {
                return Do::Withdraw { obj: GHOST_SKULL, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR };
            }
            Do::TakeAt { obj: GHOST_SKULL, at: AT_SKULL }
        }
        // holding it at "stage 4": the journal read predates the take (it sets obtained_skull)
        4 | 5 => {
            // the coffin is a shared loc: another Steel's open (loc_change, 300 ticks) leaves it open, and opening the shut
            // one then times out (Lux Steel, 2026-11-18). Open already: the skull straight in
            if w.loc_changed(AT_GHOST.1, AT_GHOST.2) == Some(OPEN_GHOST_COFFIN) {
                return Do::Chain(&[Link::UseOnLoc { obj: GHOST_SKULL, loc: OPEN_GHOST_COFFIN, at: AT_GHOST, until: Until::Lacks(GHOST_SKULL) }]);
            }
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
        assert!(matches!(step(1, &World::default()), Do::Talk { npc: FATHER_AERECK, .. }));
        assert!(matches!(step(2, &World::default()), Do::Talk { npc: FATHER_URHNEY, .. }));
        assert!(matches!(step(3, &with_inv(&[])), Do::Talk { npc: FATHER_URHNEY, .. }), "lost amulet: get a replacement");
        assert!(matches!(step(3, &with_inv(&[(AMULET_OF_GHOSTSPEAK, 1)])), Do::Wear { obj: AMULET_OF_GHOSTSPEAK }));
        let mut worn = World::default();
        worn.worn.slots = vec![None; 14];
        worn.worn.slots[0] = Some((AMULET_OF_GHOSTSPEAK, 1));
        // no ghost in view: summon it at the coffin first (frame 0: open the shut one)
        assert!(matches!(step(3, &worn), Do::Chain(_)));
        assert!(matches!(step(4, &World::default()), Do::Withdraw { obj: GHOST_SKULL, .. }), "bank unseen: look in it first");
        let mut seen = with_inv(&[]);
        seen.bank_seen = true;
        assert!(matches!(step(4, &seen), Do::TakeAt { obj: GHOST_SKULL, .. }));
        assert!(matches!(step(5, &seen), Do::TakeAt { obj: GHOST_SKULL, .. }), "lost skull: take it again");
        seen.bank.slots = vec![Some((GHOST_SKULL, 1))];
        assert!(matches!(step(5, &seen), Do::Withdraw { obj: GHOST_SKULL, .. }), "banked skull: withdraw it");
        assert!(matches!(step(4, &with_inv(&[(GHOST_SKULL, 1)])), Do::Chain(_)), "holding it at stage 4: the coffin");
        assert!(matches!(step(5, &with_inv(&[(GHOST_SKULL, 1)])), Do::Chain(l) if l.len() == 2));
        // another bot left the coffin open: the skull straight in
        let mut open = with_inv(&[(GHOST_SKULL, 1)]);
        open.locs.insert((AT_GHOST.1, AT_GHOST.2), vec![(10, OPEN_GHOST_COFFIN)]);
        assert!(matches!(step(5, &open), Do::Chain(l) if l.len() == 1));
        assert_eq!(step(6, &World::default()), Do::Done);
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

    #[test]
    fn journal_stage_mapping() {
        // the journal after Aereck: "I should find Father Urhney…" → stage 2 → Urhney's start menu
        let q = &super::super::db().unwrap().quests["priest"];
        let text = super::super::norm("@str@The Restless Ghost|@dbl@I should find @dre@Father Urhney@dbl@ who is an expert on @dre@ghosts@dbl@.|He lives in a shack in Lumbridge Swamp.");
        assert_eq!(super::super::stage_of(q, &text), Some(2));
    }
}
