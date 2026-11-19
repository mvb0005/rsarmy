//! Rune Mysteries (questlist:runemysteries). Content: scripts/areas/area_lumbridge/scripts/duke_horacio.rs2,
//! area_wizard_tower/scripts/sedridor.rs2, area_varrock/scripts/aubury.rs2. The RC army's hard-coded version is
//! army.rs (stage::DUKE..SEDRIDOR2); this is the same walk as a generic spec.
use super::{Do, Quest};
use crate::ids::{AIR_TALISMAN, NPC_AUBURY, NPC_DUKE, NPC_SEDRIDOR, RESEARCH_NOTES, RESEARCH_PACKAGE};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "runemysteries", step };

/// npc spawns (gen-guides): the Duke upstairs in Lumbridge castle, Sedridor in the Wizards' Tower basement, Aubury's shop
pub const AT_DUKE: (u8, i32, i32) = (1, 3212, 3220);
pub const AT_SEDRIDOR: (u8, i32, i32) = (0, 3103, 9571);
pub const AT_AUBURY: (u8, i32, i32) = (0, 3253, 3402);

/// Stages (quests.json): 0 not started, 1 started (carry the talisman), 2 given talisman, 3 received package,
/// 4 given package, 5 received notes, 6 complete. Every "lost it" case is the giver's own branch: the Duke re-gives
/// the talisman (duke_rune_mysteries_in_progress), Sedridor the package, Aubury the notes.
fn step(stage: usize, w: &World) -> Do {
    const DUKE: &[&str] = &["any quests", "Sure, no problem"];
    const SED: &[&str] = &["looking for the head wizard", "Ok, here you are", "Yes, certainly"];
    // Aubury's first option is "Yes please!" (his rune shop): without a package choice the Dialog fallback would open
    // the shop (the army's loop, 081423d), so the package choice is always named
    const AUB: &[&str] = &["sent here with a package"];
    let talk = |npc, at, choices| Do::Talk { npc, at, choices };
    // The givers re-give only when the item is gone everywhere: `~obj_gettotal` counts inv + bank + worn. A banked package
    // (another quest's bank-first rule) gets "Not yet..." from Sedridor and nothing else, forever: Ada, Bo, Ned, Ora Steel
    // livelocked in his basement ~10 times each (2026-11-18). So: not held → the bank first (an unseen bank is looked in),
    // the giver only once the bank is known not to have it.
    let banked = |o: u16| !w.bank_seen || w.bank.count(o) > 0;
    let fetch = |o: u16| Do::Withdraw { obj: o, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR };
    match stage {
        0 => talk(NPC_DUKE, AT_DUKE, DUKE),
        1 if !w.has(AIR_TALISMAN) && banked(AIR_TALISMAN) => fetch(AIR_TALISMAN),
        1 if !w.has(AIR_TALISMAN) => talk(NPC_DUKE, AT_DUKE, DUKE),
        1 | 2 => talk(NPC_SEDRIDOR, AT_SEDRIDOR, SED),
        3 if !w.has(RESEARCH_PACKAGE) && banked(RESEARCH_PACKAGE) => fetch(RESEARCH_PACKAGE),
        3 if !w.has(RESEARCH_PACKAGE) => talk(NPC_SEDRIDOR, AT_SEDRIDOR, SED),
        3 | 4 => talk(NPC_AUBURY, AT_AUBURY, AUB),
        5 if !w.has(RESEARCH_NOTES) && banked(RESEARCH_NOTES) => fetch(RESEARCH_NOTES),
        5 if !w.has(RESEARCH_NOTES) => talk(NPC_AUBURY, AT_AUBURY, AUB),
        5 => talk(NPC_SEDRIDOR, AT_SEDRIDOR, SED),
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(o: u16) -> World { let mut w = World::default(); w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((o, 1)); w.bank_seen = true; w }

    #[test]
    fn rm_banked_items_come_from_the_bank() {
        // unseen bank, nothing held: look in the bank before asking the giver (who counts the bank and gives nothing)
        let w = World::default();
        assert!(matches!(step(3, &w), Do::Withdraw { obj: RESEARCH_PACKAGE, .. }));
        assert!(matches!(step(1, &w), Do::Withdraw { obj: AIR_TALISMAN, .. }));
        assert!(matches!(step(5, &w), Do::Withdraw { obj: RESEARCH_NOTES, .. }));
        // the bank has it: withdraw
        let mut w = World::default();
        w.bank_seen = true;
        w.bank.slots = vec![Some((RESEARCH_PACKAGE, 1))];
        assert!(matches!(step(3, &w), Do::Withdraw { obj: RESEARCH_PACKAGE, .. }));
    }

    #[test]
    fn rm_steps() {
        let mut w = World::default();
        w.bank_seen = true; // the bank is known empty: "lost it" means the givers
        assert!(matches!(step(0, &w), Do::Talk { npc: NPC_DUKE, .. }));
        assert!(matches!(step(1, &w), Do::Talk { npc: NPC_DUKE, .. }), "lost the talisman: back to the Duke");
        assert!(matches!(step(1, &holding(AIR_TALISMAN)), Do::Talk { npc: NPC_SEDRIDOR, .. }));
        assert!(matches!(step(2, &w), Do::Talk { npc: NPC_SEDRIDOR, .. }));
        assert!(matches!(step(3, &w), Do::Talk { npc: NPC_SEDRIDOR, .. }), "lost the package: Sedridor re-sends it");
        assert!(matches!(step(3, &holding(RESEARCH_PACKAGE)), Do::Talk { npc: NPC_AUBURY, choices, .. } if choices.iter().any(|c| c.contains("package"))));
        assert!(matches!(step(4, &w), Do::Talk { npc: NPC_AUBURY, .. }));
        assert!(matches!(step(5, &w), Do::Talk { npc: NPC_AUBURY, .. }), "lost the notes: Aubury re-gives them");
        assert!(matches!(step(5, &holding(RESEARCH_NOTES)), Do::Talk { npc: NPC_SEDRIDOR, .. }));
        assert_eq!(step(6, &w), Do::Done);
    }

    #[test]
    fn rm_has_seven_stages() { assert_eq!(super::super::db().unwrap().quests["runemysteries"].stages.len(), 7); }
}
