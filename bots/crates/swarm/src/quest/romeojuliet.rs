//! Romeo & Juliet (questlist:romeojuliet). Content: scripts/areas/area_varrock/scripts/{romeo,juliet,father_lawrence,apothecary}.rs2.
use super::{Do, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "romeojuliet", step };

pub const ROMEO: u16 = 639;
pub const JULIET: u16 = 637;
pub const LAWRENCE: u16 = 640;
pub const APOTHECARY: u16 = 638;
pub const BERRIES: u16 = 753;
pub const MESSAGE: u16 = 755;
pub const POTION: u16 = 756;
/// map spawns (npc spawns: gen-guides; berries: m51_52 OBJ, the bushes south-east of Varrock)
pub const AT_ROMEO: (u8, i32, i32) = (0, 3211, 3425);
pub const AT_JULIET: (u8, i32, i32) = (1, 3158, 3425);
pub const AT_LAWRENCE: (u8, i32, i32) = (0, 3254, 3475);
pub const AT_APOTHECARY: (u8, i32, i32) = (0, 3195, 3404);
pub const BERRY_SPOTS: &[(i32, i32)] = &[(3266, 3361), (3277, 3370), (3273, 3375)];

/// Romeo & Juliet. Stages (quests.json): 0 not started, 1 spoken Romeo, 2 spoken Juliet (carry her message), 3 passed
/// the message, 4 spoken Father Lawrence, 5 spoken the Apothecary (berries → potion → Juliet), 6 Juliet in the crypt
/// (tell Romeo), 7 complete. Content: scripts/areas/area_varrock/scripts/{romeo,juliet,father_lawrence,apothecary}.rs2.
fn step(stage: usize, w: &World) -> Do {
    const ROMEO_START: &[&str] = &["Can I help find her"];
    const JULIET_AGREE: &[&str] = &["I guess I could find him", "Certainly, I will do so"];
    let talk = |npc, at, choices| Do::Talk { npc, at, choices };
    match stage {
        0 => talk(ROMEO, AT_ROMEO, ROMEO_START),
        1 => talk(JULIET, AT_JULIET, JULIET_AGREE),
        // lost the message: Juliet writes another (juliet_deliver_letter)
        2 if !w.has(MESSAGE) => talk(JULIET, AT_JULIET, JULIET_AGREE),
        2 => talk(ROMEO, AT_ROMEO, &[]),
        3 => talk(LAWRENCE, AT_LAWRENCE, &[]),
        4 => talk(APOTHECARY, AT_APOTHECARY, &[]),
        5 if w.has(POTION) => talk(JULIET, AT_JULIET, &[]),
        5 if w.has(BERRIES) => talk(APOTHECARY, AT_APOTHECARY, &[]),
        5 => Do::Take { obj: BERRIES, spots: BERRY_SPOTS },
        6 => talk(ROMEO, AT_ROMEO, &[]),
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rj_steps() {
        let mut w = World::default();
        assert!(matches!(step(0, &w), Do::Talk { npc: ROMEO, .. }));
        assert!(matches!(step(2, &w), Do::Talk { npc: JULIET, .. }), "no message: back to Juliet");
        assert!(matches!(step(5, &w), Do::Take { obj: BERRIES, .. }));
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((BERRIES, 1));
        assert!(matches!(step(5, &w), Do::Talk { npc: APOTHECARY, .. }));
        assert_eq!(step(7, &w), Do::Done);
    }
}
