//! Pirate's Treasure (questlist:hunt). Content: scripts/quests/quest_hunt/scripts/{redbeard_frank,luthas,banana_crate,
//! food_store,pirate_message,dig}.rs2, general_use/scripts/spade.rs2, area_karamja/scripts/banana_tree.rs2.
//!
//! Stages (quests.json): 0 not started, 1 fetch the rum, 2 got the chest key, 3 read the note, 4 complete.
//!
//! The rum: bought from Zambo on Karamja, but the customs officers take any carried off the island, so it rides in
//! Luthas's banana crate. Employed by Luthas, use the rum on the crate, pack 10 bananas, Luthas pays: the crate goes to
//! Wydin's back room in Port Sarim, where searching his grocery crate gives the rum back (the storeroom's back door
//! needs no apron). The crate's state is server-only (%crate_rum, %crate_bananas, %hunt_store_employed), so the bot
//! tracks it in its inventory: on Karamja with the rum it picks 11 bananas and packs until ONE is left; one banana and
//! no rum = "the rum is waiting at Wydin's".
use super::{Do, Done, Link, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "hunt", step };

// pack/npc.pack, maps NPC
pub const FRANK: u16 = 375;
pub const LUTHAS: u16 = 379;
pub const ZAMBO: u16 = 568;
pub const GARDENER: u16 = 1217;
pub const AT_FRANK: (u8, i32, i32) = (0, 3053, 3250);
pub const AT_LUTHAS: (u8, i32, i32) = (0, 2939, 3154);
pub const AT_ZAMBO: (u8, i32, i32) = (0, 2925, 3143);
pub const AT_GARDENER: (u8, i32, i32) = (0, 2996, 3381);
// pack/obj.pack
pub const RUM: u16 = 431;
pub const CHEST_KEY: u16 = 432;
pub const MESSAGE: u16 = 433;
pub const SPADE: u16 = 952;
pub const BANANA: u16 = 1963;
// pack/loc.pack, maps LOC
pub const BANANA_CRATE: u16 = 2072;
pub const AT_BANANA_CRATE: (u8, i32, i32) = (0, 2943, 3151);
pub const GROCERY_CRATE: u16 = 2071;
/// Wydin's storeroom crate at 3009,3207, searched from 3008,3207 (reached through the back door 1530 at 3013,3210)
pub const AT_GROCERY_CRATE: (u8, i32, i32) = (0, 3009, 3207);
pub const CHEST: u16 = 2079;
/// upstairs in the Blue Moon Inn, Varrock
pub const AT_CHEST: (u8, i32, i32) = (1, 3218, 3396);
pub const BANANA_TREE_FULL: u16 = 2073;
/// every full banana tree on Luthas's plantation (maps LOC 2073): each Search gives one banana and changes the tree
pub const BANANA_TREES: &[(u8, i32, i32)] = &[(0, 2906, 3161), (0, 2906, 3164), (0, 2909, 3158), (0, 2909, 3161), (0, 2909, 3164), (0, 2909, 3167),
    (0, 2912, 3158), (0, 2912, 3161), (0, 2912, 3164), (0, 2915, 3158), (0, 2915, 3161), (0, 2915, 3164), (0, 2915, 3170), (0, 2918, 3155),
    (0, 2918, 3161), (0, 2918, 3164), (0, 2918, 3167), (0, 2918, 3170), (0, 2921, 3158), (0, 2921, 3161), (0, 2921, 3164), (0, 2921, 3167),
    (0, 2921, 3170), (0, 2924, 3155), (0, 2924, 3158), (0, 2924, 3161), (0, 2924, 3164), (0, 2924, 3167), (0, 2927, 3155), (0, 2927, 3161),
    (0, 2930, 3155), (0, 2930, 3158), (0, 2930, 3161)];
/// maps OBJ spade spawns: Falador park, next to the dig
pub const SPADE_SPOTS: &[(i32, i32)] = &[(2981, 3369)];
/// spade.rs2: digging within 1 of 0_46_52_55_55
pub const AT_DIG: (u8, i32, i32) = (0, 2999, 3383);
/// karamja.inv boozeshop: stock2 karamja_rum (30 gp) → shop slot 1
pub const RUM_SLOT: usize = 1;
/// the pirate message scroll (pack/interface.pack scroll)
const IF_SCROLL: u16 = 1136;
/// rum 30 + the Port Sarim ↔ Karamja fares (30 each way) + spare
const COINS_NEEDED: u32 = 100;

pub fn on_karamja(w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| l == 0 && x < 2990 && z > 2880 && z < 3200) }

fn step(stage: usize, w: &World) -> Do {
    let coins = w.inv.count(crate::ids::COINS);
    let bananas = w.inv.count(BANANA);
    match stage {
        0 => Do::Talk { npc: FRANK, at: AT_FRANK, choices: &["I'm in search of treasure"] },
        1 => {
            let rum = w.has(RUM);
            // rum on the mainland came out of Wydin's crate: hand it to Frank
            if rum && !on_karamja(w) { return Do::Talk { npc: FRANK, at: AT_FRANK, choices: &["Ok thanks"] }; }
            if rum && bananas < 11 { return Do::OpLocAny { loc: BANANA_TREE_FULL, op: 1, at: BANANA_TREES, gives: BANANA }; }
            if rum {
                // employed, rum in, bananas in until one is left, paid (the crate sails to Wydin's)
                return Do::Chain(&[
                    Link::Talk { npc: LUTHAS, at: AT_LUTHAS, choices: &["Could you offer me employment", "the crate isn't full yet"] },
                    Link::UseOnLoc { obj: RUM, loc: BANANA_CRATE, at: AT_BANANA_CRATE, until: Until::Lacks(RUM) },
                    Link::UseOnLoc { obj: BANANA, loc: BANANA_CRATE, at: AT_BANANA_CRATE, until: Until::CountBelow(BANANA, 2) },
                    Link::Talk { npc: LUTHAS, at: AT_LUTHAS, choices: &["I'll be on my way"] },
                ]);
            }
            // one banana, no rum: the rum is in Wydin's storeroom
            if bananas == 1 { return Do::OpLoc { loc: GROCERY_CRATE, op: 1, at: AT_GROCERY_CRATE, gets: Some(RUM) }; }
            // start (or start over): money for the rum and both fares, then Zambo
            if coins < COINS_NEEDED && !on_karamja(w) { return Do::Withdraw { obj: crate::ids::COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
            Do::Buy { npc: ZAMBO, at: AT_ZAMBO, obj: RUM, slot: RUM_SLOT }
        }
        2 => {
            if w.has(MESSAGE) { return Do::OpHeld { obj: MESSAGE, at: None, r: 0, done: Done::MainIf(IF_SCROLL) }; }
            // Frank makes another key if it's lost (redbeard_frank.rs2)
            if !w.has(CHEST_KEY) { return Do::Talk { npc: FRANK, at: AT_FRANK, choices: &["Arr!"] }; }
            Do::UseOnLoc { obj: CHEST_KEY, loc: CHEST, at: AT_CHEST }
        }
        3 => {
            if !w.has(SPADE) { return Do::Take { obj: SPADE, spots: SPADE_SPOTS }; }
            // the gardener stops the dig while he's within 10 tiles (dig.rs2)
            if w.npcs.list.iter().any(|n| n.ntype == GARDENER && (n.x - AT_DIG.1).abs().max((n.z - AT_DIG.2).abs()) <= 10) {
                return Do::Clear { npc: GARDENER, at: AT_DIG, r: 10 };
            }
            Do::OpHeld { obj: SPADE, at: Some(AT_DIG), r: 1, done: Done::Msg("treasure") }
        }
        _ => Do::Done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(items: &[(u16, u32)], pos: (i32, i32)) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        let mut i = 0usize;
        for (obj, n) in items {
            if *obj == crate::ids::COINS { w.inv.slots[i] = Some((*obj, *n)); i += 1; continue; }
            for _ in 0..*n { w.inv.slots[i] = Some((*obj, 1)); i += 1; }
        }
        w.me.pos = Some((pos.0, pos.1, 0));
        w
    }
    const MAINLAND: (i32, i32) = (3053, 3250);
    const KARAMJA: (i32, i32) = (2925, 3150);

    #[test]
    fn hunt_rum_run() {
        assert!(matches!(step(0, &at(&[], MAINLAND)), Do::Talk { npc: FRANK, .. }));
        // no money: bank first; money: buy the rum (the boat out is web walking's)
        assert!(matches!(step(1, &at(&[], MAINLAND)), Do::Withdraw { obj: crate::ids::COINS, .. }));
        assert!(matches!(step(1, &at(&[(crate::ids::COINS, 200)], MAINLAND)), Do::Buy { obj: RUM, .. }));
        // rum on Karamja: bananas to 11, then the crate chain
        assert!(matches!(step(1, &at(&[(RUM, 1), (BANANA, 3)], KARAMJA)), Do::OpLocAny { gives: BANANA, .. }));
        assert!(matches!(step(1, &at(&[(RUM, 1), (BANANA, 11)], KARAMJA)), Do::Chain(_)));
        // one banana, no rum: Wydin's storeroom; rum on the mainland: Frank
        assert!(matches!(step(1, &at(&[(BANANA, 1)], KARAMJA)), Do::OpLoc { loc: GROCERY_CRATE, gets: Some(RUM), .. }));
        assert!(matches!(step(1, &at(&[(RUM, 1), (BANANA, 1)], MAINLAND)), Do::Talk { npc: FRANK, .. }));
    }

    #[test]
    fn hunt_key_note_dig() {
        assert!(matches!(step(2, &at(&[(CHEST_KEY, 1)], MAINLAND)), Do::UseOnLoc { obj: CHEST_KEY, loc: CHEST, .. }));
        assert!(matches!(step(2, &at(&[], MAINLAND)), Do::Talk { npc: FRANK, .. }));
        assert!(matches!(step(2, &at(&[(MESSAGE, 1)], MAINLAND)), Do::OpHeld { obj: MESSAGE, .. }));
        assert!(matches!(step(3, &at(&[], MAINLAND)), Do::Take { obj: SPADE, .. }));
        assert!(matches!(step(3, &at(&[(SPADE, 1)], MAINLAND)), Do::OpHeld { obj: SPADE, at: Some(AT_DIG), .. }));
        assert_eq!(step(4, &World::default()), Do::Done);
    }

    #[test]
    fn hunt_journal_stages() {
        let q = &super::super::db().unwrap().quests["hunt"];
        assert_eq!(q.stages.len(), 5);
        assert!(super::super::is_complete(q, 4));
    }
}
