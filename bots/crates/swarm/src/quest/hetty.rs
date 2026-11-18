//! Witch's Potion (questlist:hetty). Content: scripts/areas/area_rimmington/scripts/hetty.rs2,
//! scripts/quests/quest_hetty/scripts/quest_hetty.rs2 (cauldron), drop tables/scripts/rat.rs2 (the rat's tail drops only
//! while the quest is started, and only if we hold none), skill_cooking cooking_generic.dbrow (`cooking_burn_meat`:
//! cooked meat on a range always burns), general_use/scripts/pickables.rs2 (onion: oploc2),
//! area_port_sarim/configs/port_sarim.inv (Betty's magicshop: stock9 = eye of newt, 3 gp).
//! Everything is within ~20 tiles of Hetty except the onion field (north), the cows, Betty and the 25 tutorial coins in
//! the bank (Draynor).
use super::{Do, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "hetty", step };

pub const HETTY: u16 = 307;
pub const RAT: u16 = 47;
pub const COW: u16 = 81;
pub const BETTY: u16 = 583;
pub const ONION: u16 = 1957;
pub const EYE_OF_NEWT: u16 = 221;
pub const RATS_TAIL: u16 = 300;
pub const RAW_BEEF: u16 = 2132;
pub const COOKED_MEAT: u16 = 2142;
pub const BURNT_MEAT: u16 = 2146;
pub const COINS: u16 = 995;
pub const LOC_ONION: u16 = 3366;
pub const LOC_RANGE: u16 = 2728;
pub const LOC_CAULDRON: u16 = 2024;
/// Betty's shop slot of the eye of newt (stock9, 0-based)
pub const NEWT_SLOT: usize = 8;
/// spawns (gen-guides Content.spawns)
pub const AT_HETTY: (u8, i32, i32) = (0, 2968, 3206);
pub const AT_RATS: (u8, i32, i32) = (0, 2958, 3204);
/// cows: the Lumbridge east field (farm.rs COWS camp: all 10 cows inside one fence, the fleet's proven cow pen). The
/// Rimmington cows near (2930,3270) are split by the trough fencing at z 3267-3269.
pub const AT_COWS: (u8, i32, i32) = (0, 3253, 3280);
pub const AT_BETTY: (u8, i32, i32) = (0, 3012, 3259);
pub const AT_ONION: (u8, i32, i32) = (0, 2950, 3249);
pub const AT_RANGE: (u8, i32, i32) = (0, 2970, 3209);
pub const AT_CAULDRON: (u8, i32, i32) = (0, 2967, 3205);
pub const DRAYNOR_BOOTH: (u16, i32, i32) = crate::ids::LOC_BANK_BOOTH_DRAYNOR;

/// Stages (quests.json): 0 not started, 1 started (bring the 4 ingredients), 2 objects given (drink), 3 complete.
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: HETTY, at: AT_HETTY, choices: &["I am in search of a quest", "Yes help me become one with my darker side"] },
        1 => {
            if !w.has(RATS_TAIL) { return Do::Kill { npc: RAT, at: AT_RATS, drop: RATS_TAIL }; }
            if !w.has(ONION) { return Do::OpLoc { loc: LOC_ONION, op: 2, at: AT_ONION, gets: Some(ONION) }; }
            if !w.has(BURNT_MEAT) {
                if w.has(COOKED_MEAT) { return Do::UseOnLoc { obj: COOKED_MEAT, loc: LOC_RANGE, at: AT_RANGE }; }
                if w.has(RAW_BEEF) { return Do::UseOnLoc { obj: RAW_BEEF, loc: LOC_RANGE, at: AT_RANGE }; }
                return Do::Kill { npc: COW, at: AT_COWS, drop: RAW_BEEF };
            }
            if !w.has(EYE_OF_NEWT) {
                if w.inv.count(COINS) < 3 { return Do::Withdraw { obj: COINS, booth: DRAYNOR_BOOTH }; }
                return Do::Buy { npc: BETTY, at: AT_BETTY, obj: EYE_OF_NEWT, slot: NEWT_SLOT };
            }
            Do::Talk { npc: HETTY, at: AT_HETTY, choices: &[] }
        }
        2 => Do::OpLoc { loc: LOC_CAULDRON, op: 1, at: AT_CAULDRON, gets: None },
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest::{db, norm, stage_of};

    fn with(objs: &[u16]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, o) in objs.iter().enumerate() { w.inv.slots[i] = Some((*o, if *o == COINS { 25 } else { 1 })); }
        w
    }

    #[test]
    fn hetty_steps() {
        assert!(matches!(step(0, &with(&[])), Do::Talk { npc: HETTY, .. }));
        assert!(matches!(step(1, &with(&[])), Do::Kill { npc: RAT, drop: RATS_TAIL, .. }));
        assert!(matches!(step(1, &with(&[RATS_TAIL])), Do::OpLoc { loc: LOC_ONION, op: 2, .. }));
        assert!(matches!(step(1, &with(&[RATS_TAIL, ONION])), Do::Kill { npc: COW, drop: RAW_BEEF, .. }));
        assert!(matches!(step(1, &with(&[RATS_TAIL, ONION, RAW_BEEF])), Do::UseOnLoc { obj: RAW_BEEF, .. }));
        assert!(matches!(step(1, &with(&[RATS_TAIL, ONION, COOKED_MEAT])), Do::UseOnLoc { obj: COOKED_MEAT, .. }), "cooked meat burns on a second cook");
        assert!(matches!(step(1, &with(&[RATS_TAIL, ONION, BURNT_MEAT])), Do::Withdraw { obj: COINS, .. }));
        assert!(matches!(step(1, &with(&[RATS_TAIL, ONION, BURNT_MEAT, COINS])), Do::Buy { npc: BETTY, obj: EYE_OF_NEWT, slot: NEWT_SLOT, .. }));
        assert!(matches!(step(1, &with(&[RATS_TAIL, ONION, BURNT_MEAT, EYE_OF_NEWT])), Do::Talk { npc: HETTY, .. }));
        assert!(matches!(step(2, &with(&[])), Do::OpLoc { loc: LOC_CAULDRON, gets: None, .. }));
        assert_eq!(step(3, &with(&[])), Do::Done);
    }

    #[test]
    fn hetty_journal_stages() {
        let q = &db().unwrap().quests["hetty"];
        assert_eq!(q.stages.len(), 4);
        let s1 = norm("@str@I spoke to Hetty in her house at Rimmington. Hetty told me|@str@she could increase my magic power if I can bring her|@str@certain ingredients for a potion.||@dbl@Hetty needs me to bring her the following:|@dre@An onion|");
        assert_eq!(stage_of(q, &s1), Some(1));
        let s2 = norm("@str@I brought her an onion, a rat's tail, a piece of burnt meat|@str@and an eye of newt which she used to make a potion.||@dbl@I should drink from the @dre@cauldron@dbl@ and improve my magic!");
        assert_eq!(stage_of(q, &s2), Some(2));
    }
}
