//! Cook's Assistant (questlist:cook). Content: scripts/areas/area_lumbridge/scripts/cook.rs2 (the cook),
//! quests/quest_cook, npc/scripts/cow_milking.rs2 (bucket on a cow), general_use/scripts/windmills.rs2 (grain →
//! hopper → lever → flour bin, `%flour` per player), general_use/scripts/pickables.rs2 (wheat op2 → grain).
//! Stages (quests.json): 0 not started, 1 started (bring milk, an egg, flour), 2 complete.
//! The tutorial leaves an empty bucket and an empty pot in the pack; spawns are the fallback.
use super::{Do, Link, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "cook", step };

pub const COOK: u16 = 278;
pub const COW: u16 = 81;
pub const BUCKET: u16 = 1925;
pub const MILK: u16 = 1927;
pub const POT: u16 = 1931;
pub const FLOUR: u16 = 1933;
pub const EGG: u16 = 1944;
pub const GRAIN: u16 = 1947;
pub const WHEAT: u16 = 313;
pub const HOPPER: u16 = 2714; // hopper_lumbridge (category hopper_nonfull; %hopper_full is a varp, the loc stays)
pub const LEVER: u16 = 2718; // hopperlevers1
pub const BIN_FULL: u16 = 1782; // millbase_flour: what millbase (1781) turns into once the lever drops grain

/// map spawns (gen-guides / maps/*.jm2)
pub const AT_COOK: (u8, i32, i32) = (0, 3209, 3215); // m50_50 9,15
pub const AT_COWS: (u8, i32, i32) = (0, 3243, 3295); // m50_51 43,31
pub const EGG_SPOTS: &[(i32, i32)] = &[(3226, 3301), (3229, 3299)]; // m50_51 OBJ
pub const BUCKET_SPOTS: &[(i32, i32)] = &[(3225, 3294)]; // m50_51 OBJ
/// Lumbridge General Store (lumbridge.inv generalshop1: stock4 bucket_empty → shop slot 3)
pub const LUMBRIDGE_BUCKET_SLOT: usize = 3;

/// The one bucket spawn is shared by every Steel on this quest (four of them queued there, 2026-11-18); the Lumbridge
/// General Store sells them. A visible spawn first, else buy (coins from the bank if needed), else wait at the spawn.
fn bucket(w: &World) -> Do {
    let spawned = BUCKET_SPOTS.iter().any(|(x, z)| w.objs.get(&(*x, *z)).is_some_and(|v| v.iter().any(|(o, _)| *o == BUCKET)));
    if !spawned {
        let coins = w.inv.count(crate::ids::COINS);
        if coins < 5 && w.bank_seen && w.bank.count(crate::ids::COINS) >= 5 {
            return Do::Withdraw { obj: crate::ids::COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR };
        }
        if coins >= 5 {
            return Do::Buy { npc: super::vampire::LUMBRIDGE_SHOPKEEPER, at: super::vampire::AT_LUMBRIDGE_SHOP, obj: BUCKET, slot: LUMBRIDGE_BUCKET_SLOT };
        }
    }
    Do::Take { obj: BUCKET, spots: BUCKET_SPOTS }
}
pub const POT_SPOTS: &[(i32, i32)] = &[(3210, 3212)]; // m50_50 OBJ, the castle kitchen
pub const WHEAT_AT: &[(u8, i32, i32)] = &[(0, 3153, 3300), (0, 3153, 3301), (0, 3153, 3302), (0, 3153, 3303)]; // m49_51 LOC
/// the Lumbridge mill (hopperlevers1 params: millbase_coord 0_49_51_30_43, hopper_coord 2_49_51_30_43)
pub const AT_HOPPER: (u8, i32, i32) = (2, 3166, 3307);
pub const AT_LEVER: (u8, i32, i32) = (2, 3166, 3305);
pub const AT_BIN: (u8, i32, i32) = (0, 3166, 3307);

/// grain into the Lumbridge mill hopper, the lever, the flour into a pot (also quest::auto's pot-of-flour recipe)
pub const MILL: &[Link] = &[
    Link::UseOnLoc { obj: GRAIN, loc: HOPPER, at: AT_HOPPER, until: Until::Lacks(GRAIN) },
    Link::OpLoc { loc: LEVER, op: 1, at: AT_LEVER, until: Until::Msg("grain slides down") },
    Link::OpLoc { loc: BIN_FULL, op: 1, at: AT_BIN, until: Until::Has(FLOUR) },
];

fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: COOK, at: AT_COOK, choices: &["What's wrong?", "Yes, I'll help you."] },
        1 if w.has(MILK) && w.has(EGG) && w.has(FLOUR) => Do::Talk { npc: COOK, at: AT_COOK, choices: &[] },
        1 if !w.has(EGG) => Do::Take { obj: EGG, spots: EGG_SPOTS },
        1 if !w.has(MILK) && !w.has(BUCKET) => bucket(w),
        1 if !w.has(MILK) => Do::UseOnNpc { obj: BUCKET, npc: COW, at: AT_COWS, gives: MILK },
        1 if !w.has(POT) => Do::Take { obj: POT, spots: POT_SPOTS },
        1 if !w.has(GRAIN) => Do::OpLocAny { loc: WHEAT, op: 2, at: WHEAT_AT, gives: GRAIN },
        1 => Do::Chain(MILL),
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(objs: &[u16]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, o) in objs.iter().enumerate() { w.inv.slots[i] = Some((*o, 1)); }
        w
    }

    #[test]
    fn cook_steps() {
        assert!(matches!(step(0, &with(&[])), Do::Talk { npc: COOK, .. }));
        // the tutorial pack: bucket + pot → egg first, then milk, then wheat, then the mill
        assert!(matches!(step(1, &with(&[BUCKET, POT])), Do::Take { obj: EGG, .. }));
        assert!(matches!(step(1, &with(&[BUCKET, POT, EGG])), Do::UseOnNpc { obj: BUCKET, npc: COW, gives: MILK, .. }));
        assert!(matches!(step(1, &with(&[POT, EGG])), Do::Take { obj: BUCKET, .. }), "lost the bucket, no coins: the spawn");
        let mut w = with(&[POT, EGG]); w.inv.slots[5] = Some((crate::ids::COINS, 50));
        assert!(matches!(step(1, &w), Do::Buy { obj: BUCKET, slot: LUMBRIDGE_BUCKET_SLOT, .. }), "no spawn visible, coins: buy it");
        assert!(matches!(step(1, &with(&[MILK, EGG])), Do::Take { obj: POT, .. }), "lost the pot");
        assert!(matches!(step(1, &with(&[MILK, EGG, POT])), Do::OpLocAny { loc: WHEAT, gives: GRAIN, .. }));
        assert_eq!(step(1, &with(&[MILK, EGG, POT, GRAIN])), Do::Chain(MILL));
        assert!(matches!(step(1, &with(&[MILK, EGG, FLOUR])), Do::Talk { npc: COOK, choices: [], .. }));
        assert_eq!(step(2, &with(&[])), Do::Done);
    }
}
