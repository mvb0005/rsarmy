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
// pack/obj.pack
pub const RUM: u16 = 431;
pub const CHEST_KEY: u16 = 432;
pub const MESSAGE: u16 = 433;
pub const SPADE: u16 = 952;
pub const BANANA: u16 = 1963;
pub const WHITE_APRON: u16 = 1005;
/// Thessalia's clothes shop, Varrock (varrock.inv clotheshop: stock1 white_apron → slot 0, op3 Trade); the one apron
/// spawn (3010,3208) is inside the storeroom it unlocks
pub const THESSALIA: u16 = 548;
pub const AT_THESSALIA: (u8, i32, i32) = (0, 3204, 3417);
pub const APRON_SLOT: usize = 0;
pub const WYDIN: u16 = 557;
pub const AT_WYDIN: (u8, i32, i32) = (0, 3014, 3204);
/// food_store.rs2 [oploc1,wydindoor]: with Wydin near, only an employee wearing the apron gets through; the door
/// walks you through (open_and_close_door): in → 3011,3204, out → 3012,3204
pub const WYDIN_DOOR: u16 = 2069;
pub const AT_WYDIN_DOOR: (u8, i32, i32) = (0, 3012, 3204);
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

/// Wydin's storeroom: a closed room of 14 tiles (x 3009-3011, z 3204-3209) behind his door. The crate is against its west
/// wall: from outside (3008,3207) it's "I can't reach that!" (Ned Steel on foot, 2026-11-18; a teleport landed inside).
use super::boxes::Area;
/// this quest's boxes (quest::boxes checks them against the map)
pub const BOXES: &[&super::boxes::Area] = &[&STOREROOM];
pub const STOREROOM: Area = Area::room("hunt::in_storeroom", &[(0, 3009, 3011, 3204, 3209)], &[(0, 3010, 3207)]);
pub fn in_storeroom(w: &World) -> bool { STOREROOM.at(w) }

pub fn on_karamja(w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| karamja_at(x, z, l)) }
pub fn karamja_at(x: i32, z: i32, l: u8) -> bool { l == 0 && x < super::role::KARAMJA_EAST_X && z > 2880 && z < 3200 && !super::role::mainland_shore(x, z) }

/// Get the rum out of Wydin's storeroom: the crate from inside; outside, in through his door (an apron, bought: the one
/// spawn is inside; worn; hired: "Can I get a job here?" needs one held or worn, hired already = his employee menu)
fn wydin(w: &World) -> Do {
    if in_storeroom(w) { return Do::OpLoc { loc: GROCERY_CRATE, op: 1, at: AT_GROCERY_CRATE, gets: Some(RUM) }; }
    if w.worn.count(WHITE_APRON) == 0 {
        if w.has(WHITE_APRON) { return Do::Wear { obj: WHITE_APRON }; }
        return Do::Buy { npc: THESSALIA, at: AT_THESSALIA, obj: WHITE_APRON, slot: APRON_SLOT };
    }
    Do::Chain(&[
        Link::Talk { npc: WYDIN, at: AT_WYDIN, choices: &["Can I get a job here", "No, it's a complete mess"] },
        Link::OpLoc { loc: WYDIN_DOOR, op: 1, at: AT_WYDIN_DOOR, until: Until::Near(3011, 3204, 0) },
    ])
}

fn step(stage: usize, w: &World) -> Do {
    let coins = w.inv.count(crate::ids::COINS);
    let bananas = w.inv.count(BANANA);
    match stage {
        0 => Do::Talk { npc: FRANK, at: AT_FRANK, choices: &["I'm in search of treasure"] },
        1 => {
            let rum = w.has(RUM);
            // got the rum in the storeroom: back out through Wydin's door (the map has no other way out)
            if rum && in_storeroom(w) {
                return Do::Chain(&[Link::OpLoc { loc: WYDIN_DOOR, op: 1, at: AT_WYDIN_DOOR, until: Until::Near(3012, 3204, 0) }]);
            }
            // rum on the mainland came out of Wydin's crate: hand it to Frank
            if rum && !on_karamja(w) { return Do::Talk { npc: FRANK, at: AT_FRANK, choices: &["Ok thanks"] }; }
            // a second rum (bought again after a reload) once the crate is done: Luthas has paid, the rum is on its way
            // to Wydin's. Go there (customs may take this bottle; Frank takes either)
            if rum && on_karamja(w) && bananas == 1 && w.msg_since(0, "Luthas hands you") { return wydin(w); }
            if rum && bananas < 11 { return Do::OpLocAny { loc: BANANA_TREE_FULL, op: 1, at: BANANA_TREES, gives: BANANA }; }
            if rum {
                // employed, rum in, bananas in until one is left, paid (the crate sails to Wydin's). A crate that has our
                // rum already says so ("There's already some rum in here...", Kit and Vic Steel used a second bottle on it
                // forever after a reload, 2026-11-18): on to the bananas
                return Do::Chain(&[
                    Link::Talk { npc: LUTHAS, at: AT_LUTHAS, choices: &["Could you offer me employment", "the crate isn't full yet"] },
                    Link::UseOnLoc { obj: RUM, loc: BANANA_CRATE, at: AT_BANANA_CRATE, until: Until::LacksOrMsg(RUM, "already some rum") },
                    Link::UseOnLoc { obj: BANANA, loc: BANANA_CRATE, at: AT_BANANA_CRATE, until: Until::CountBelow(BANANA, 2) },
                    Link::Talk { npc: LUTHAS, at: AT_LUTHAS, choices: &["I'll be on my way"] },
                ]);
            }
            // no rum but bananas on Karamja: the rum is stashed (we only pick while holding it); finish the crate rather
            // than buying another bottle (a reload mid-crate did that)
            if on_karamja(w) && bananas >= 2 {
                return Do::Chain(&[
                    Link::Talk { npc: LUTHAS, at: AT_LUTHAS, choices: &["Could you offer me employment", "the crate isn't full yet"] },
                    Link::UseOnLoc { obj: BANANA, loc: BANANA_CRATE, at: AT_BANANA_CRATE, until: Until::CountBelow(BANANA, 2) },
                    Link::Talk { npc: LUTHAS, at: AT_LUTHAS, choices: &["I'll be on my way"] },
                ]);
            }
            // one banana, no rum: the rum is in Wydin's storeroom
            if bananas == 1 { return wydin(w); }
            // start (or start over): money for the rum and both fares, then Zambo
            // coins from the bank only when holding none: Withdraw is done on holding any, so "fewer than 100" re-planned
            // it forever without opening the bank (qsheep2, 85 coins); the bank hands over all of them
            if coins == 0 && !on_karamja(w) { return Do::Withdraw { obj: crate::ids::COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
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
        assert!(matches!(step(1, &at(&[(crate::ids::COINS, 85)], MAINLAND)), Do::Buy { obj: RUM, .. }));
        // rum on Karamja: bananas to 11, then the crate chain
        assert!(matches!(step(1, &at(&[(RUM, 1), (BANANA, 3)], KARAMJA)), Do::OpLocAny { gives: BANANA, .. }));
        assert!(matches!(step(1, &at(&[(RUM, 1), (BANANA, 11)], KARAMJA)), Do::Chain(_)));
        // one banana, no rum: Wydin's storeroom; rum on the mainland: Frank
        // one banana, no rum: Wydin's storeroom (apron bought, worn, hired, the door; the crate from inside; out again)
        assert!(matches!(step(1, &at(&[(BANANA, 1)], KARAMJA)), Do::Buy { obj: WHITE_APRON, .. }));
        assert!(matches!(step(1, &at(&[(BANANA, 1), (WHITE_APRON, 1)], MAINLAND)), Do::Wear { obj: WHITE_APRON }));
        let mut worn = at(&[(BANANA, 1)], MAINLAND);
        worn.worn.slots = vec![None; 14]; worn.worn.slots[4] = Some((WHITE_APRON, 1));
        assert!(matches!(step(1, &worn), Do::Chain(_)));
        assert!(matches!(step(1, &at(&[(BANANA, 1)], (3010, 3207))), Do::OpLoc { loc: GROCERY_CRATE, gets: Some(RUM), .. }));
        assert!(matches!(step(1, &at(&[(RUM, 1), (BANANA, 1)], (3010, 3207))), Do::Chain(_)));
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

#[cfg(test)]
mod reach_tests {
    use super::*;

    /// webwalk Graph::loc_goal (locs.json): the tiles Mae, Kit and Vic stood on are not ones the engine reaches from
    #[test]
    fn chest_and_crate_reach() {
        let Some(g) = crate::webwalk::graph() else { return }; // no map data in this checkout
        let Some(chest) = g.loc_goal(CHEST, AT_CHEST.0, AT_CHEST.1, AT_CHEST.2) else { return };
        assert!(!chest.reached(g, 1, 3218, 3395), "south of the chest: forceapproach north");
        let crate_ = g.loc_goal(BANANA_CRATE, 0, AT_BANANA_CRATE.1, AT_BANANA_CRATE.2).expect("crate in locs.json");
        // the crate IS reached from where Kit and Vic stood: their failure was a second rum (see step), not reach
        assert!(crate_.reached(g, 0, 2942, 3151));
        let ok: Vec<(i32, i32)> = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))).map(|(dx, dz)| (2943 + dx, 3151 + dz)).filter(|(x, z)| crate_.reached(g, 0, *x, *z)).collect();
        assert!(!ok.is_empty(), "some tile reaches the crate");
        println!("crate reached from {ok:?}");
    }
}

#[cfg(test)]
mod crate_tests {
    use super::*;

    fn at(items: &[(u16, u32)], pos: (i32, i32)) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        let mut i = 0usize;
        for (obj, n) in items { for _ in 0..*n { w.inv.slots[i] = Some((*obj, 1)); i += 1; } }
        w.me.pos = Some((pos.0, pos.1, 0));
        w
    }

    #[test]
    fn no_second_rum() {
        // no rum, 11 bananas on Karamja (a reload after the rum went in): finish the crate, don't buy another bottle
        assert!(matches!(step(1, &at(&[(BANANA, 11)], (2925, 3150))), Do::Chain(_)));
        // a part-packed crate too
        assert!(matches!(step(1, &at(&[(BANANA, 5)], (2925, 3150))), Do::Chain(_)));
    }

    #[test]
    fn spade_trip_renders() {
        // Lux Steel, 2026-11-18: "leg (2982, 3370) → (2981, 3370): the server can't take that step". The spade lies on
        // the shed's table; the door's open variant cuts 2981,3370 off, so the trip ends on 2982,3369 (also in reach).
        let Some(g) = crate::webwalk::graph() else { return }; // no map data (scripts/gen-webwalk.sh)
        let caps = crate::webwalk::graph::Caps { hp: 38, combat: 34, ..Default::default() };
        let goal = crate::quest::obj_reach(0, SPADE_SPOTS[0].0, SPADE_SPOTS[0].1);
        let r = crate::webwalk::render::Search::new(g).render(g, (0, 2986, 3363), &goal, &caps, &Default::default()).expect("renders");
        let end = r.steps.iter().rev().find_map(|s| match s { crate::webwalk::render::Step::Walk { to, .. } => Some(*to), _ => None }).unwrap();
        assert!(goal.reached(g, 0, end.0, end.1), "ends in reach: {end:?}");
    }
}
