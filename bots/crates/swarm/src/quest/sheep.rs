//! Sheep Shearer (questlist:sheep). Content: scripts/areas/area_lumbridge/scripts/fred_the_farmer.rs2,
//! scripts/general_use/scripts/shear_sheep.rs2 (OPNPCU shears on `sheepunsheered`; 1 in 4 escapes),
//! scripts/skill_crafting/scripts/spinning/spinning.rs2 (wool used on a wheel spins one ball).
//!
//! `%sheep` goes 0 → 1 (started) → +1 per ball Fred takes (he takes every ball we carry, one conversation) → the 20th
//! ball completes it. The journal says "I need to collect N more balls of wool", so the step works in batches that fit
//! the inventory: shears, shear until full (or enough), spin it all at the Lumbridge castle wheel, hand it to Fred.
use super::{journal_number, Do, Quest};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "sheep", step };

pub const FRED: u16 = 758;
pub const SHEEP: u16 = 43; // sheepunsheered (shearing turns it into sheepsheered, 42, for 100 ticks)
pub const SHEARS: u16 = 1735;
pub const WOOL: u16 = 1737;
pub const BALL: u16 = 1759;
pub const SPINNING_WHEEL: u16 = 2644;
/// map spawns: Fred (gen-guides); his sheep field; the wheel upstairs in Lumbridge castle; shears (m49_51 OBJ)
pub const AT_FRED: (u8, i32, i32) = (0, 3189, 3273);
pub const AT_SHEEP: (u8, i32, i32) = (0, 3201, 3265);
pub const AT_WHEEL: (u8, i32, i32) = (1, 3209, 3212);
pub const STAND_WHEEL: (u8, i32, i32) = (1, 3209, 3213);
pub const SHEARS_SPOTS: &[(i32, i32)] = &[(3152, 3306)];

fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: FRED, at: AT_FRED, choices: &["I'm looking for a quest", "Yes okay. I can do that"] },
        1 => {
            let need = journal_number(w, "i need to collect").unwrap_or(20);
            batch(need, w)
        }
        _ => Do::Done,
    }
}

/// `need` balls still to hand over: what to do with what we carry
pub fn batch(need: u32, w: &World) -> Do {
    let (balls, wool, free) = (w.inv.count(BALL), w.inv.count(WOOL), w.free_slots());
    let enough = balls + wool >= need;
    if balls >= need || (balls > 0 && wool == 0 && free == 0) { return Do::Talk { npc: FRED, at: AT_FRED, choices: &[] }; }
    if wool > 0 && (enough || free == 0) { return Do::UseOnLocAll { loc: SPINNING_WHEEL, at: AT_WHEEL, stand: STAND_WHEEL, obj: WOOL }; }
    if !w.has(SHEARS) {
        // the one spawn is shared: four Steels queued for it while the Lumbridge General Store sells them (stock3 →
        // slot 2) for a few coins (2026-11-18). A visible spawn first, else buy if we can, else wait at the spawn.
        let spawned = SHEARS_SPOTS.iter().any(|(x, z)| w.objs.get(&(*x, *z)).is_some_and(|v| v.iter().any(|(o, _)| *o == SHEARS)));
        if !spawned && w.inv.count(crate::ids::COINS) < 5 && w.bank_seen && w.bank.count(crate::ids::COINS) >= 5 {
            return Do::Withdraw { obj: crate::ids::COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR };
        }
        if !spawned && w.inv.count(crate::ids::COINS) >= 5 {
            return Do::Buy { npc: super::vampire::LUMBRIDGE_SHOPKEEPER, at: super::vampire::AT_LUMBRIDGE_SHOP, obj: SHEARS, slot: 2 };
        }
        return Do::Take { obj: SHEARS, spots: SHEARS_SPOTS };
    }
    Do::UseOnNpcOnce { npc: SHEEP, obj: SHEARS, at: AT_SHEEP, r: 10 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(items: &[(u16, u32)], filler: usize) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        let mut i = 0;
        for (o, n) in items { for _ in 0..*n { w.inv.slots[i] = Some((*o, 1)); i += 1; } }
        for _ in 0..filler { w.inv.slots[i] = Some((1, 1)); i += 1; }
        w
    }

    #[test]
    fn sheep_batches() {
        assert!(matches!(step(0, &World::default()), Do::Talk { npc: FRED, .. }));
        assert!(matches!(batch(20, &inv(&[], 18)), Do::Take { obj: SHEARS, .. }));
        assert!(matches!(batch(20, &inv(&[(SHEARS, 1)], 18)), Do::UseOnNpcOnce { npc: SHEEP, .. }));
        // full of wool: spin it
        assert!(matches!(batch(20, &inv(&[(SHEARS, 1), (WOOL, 9)], 18)), Do::UseOnLocAll { obj: WOOL, .. }));
        // spun, still full: hand the batch to Fred
        assert!(matches!(batch(20, &inv(&[(SHEARS, 1), (BALL, 9)], 18)), Do::Talk { npc: FRED, .. }));
        // the last batch: enough wool (not full) → spin, then Fred
        assert!(matches!(batch(2, &inv(&[(SHEARS, 1), (WOOL, 2)], 0)), Do::UseOnLocAll { .. }));
        assert!(matches!(batch(2, &inv(&[(SHEARS, 1), (BALL, 2)], 0)), Do::Talk { npc: FRED, .. }));
        assert!(matches!(batch(3, &inv(&[(SHEARS, 1), (BALL, 2)], 0)), Do::UseOnNpcOnce { .. }));
        assert_eq!(step(2, &World::default()), Do::Done);
    }
}
