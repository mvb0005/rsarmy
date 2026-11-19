//! Demon Slayer (questlist:demon). Content: scripts/quests/quest_demon (demon_slayer.rs2, delrith.rs2, demon_journal.rs2)
//! and areas/area_varrock/scripts/{gypsy,sir_prysin,captain_rovin}.rs2, area_draynor/scripts/traiborn.rs2.
//!
//! Gypsy Aris (1 coin) → Sir Prysin → three keys: Captain Rovin's (palace, 2nd floor), Wizard Traiborn's (25 bones, Wizards'
//! Tower 1st floor) and the one stuck in the palace kitchen drain (a bucket of water down the drain drops it in the Varrock
//! sewer for ~450 ticks) → Sir Prysin gives Silverlight → wield it, fight Delrith at the stone circle south of Varrock; at
//! 0 hp the incantation menu opens: "Carlem Aber Camerinthum Purchai Gabindo" (delrith.rs2, option 4). Delrith: 7 hp,
//! attack 32 (demon.npc): no match for a combat-30 Steel.
//!
//! The manhole east of the palace isn't a webwalk transport (its landing is wherever you stand + 6400), so going down is a
//! `Do::Locs` here; the sewer ladder back up is.
use super::{Do, Done, LocOp, Quest, Until};
use crate::world::World;

pub const QUEST: Quest = Quest { id: "demon", step };

// pack/npc.pack
pub const ARIS: u16 = 882;
pub const PRYSIN: u16 = 883;
pub const ROVIN: u16 = 884;
pub const TRAIBORN: u16 = 881;
pub const DELRITH: u16 = 879;
pub const CHICKEN: u16 = 41;
// pack/obj.pack
pub const COINS: u16 = 995;
pub const BONES: u16 = 526;
pub const BUCKET: u16 = 1925;
pub const BUCKET_WATER: u16 = 1929;
/// Traiborn's (the journal's "3rd key")
pub const KEY_TRAIBORN: u16 = 2399;
/// Captain Rovin's
pub const KEY_ROVIN: u16 = 2400;
/// the kitchen drain's (the journal's "1st key")
pub const KEY_DRAIN: u16 = 2401;
pub const SILVERLIGHT: u16 = 2402;
// pack/loc.pack
const SINK: u16 = 874;
const DRAIN: u16 = 2843;
const MANHOLE_SHUT: u16 = 881;
const MANHOLE_OPEN: u16 = 882;
/// map spawns (maps/*.jm2 NPC / LOC sections)
pub const AT_ARIS: (u8, i32, i32) = (0, 3203, 3424);
pub const AT_PRYSIN: (u8, i32, i32) = (0, 3204, 3473);
pub const AT_ROVIN: (u8, i32, i32) = (2, 3204, 3496);
pub const AT_TRAIBORN: (u8, i32, i32) = (1, 3112, 3162);
pub const AT_DELRITH: (u8, i32, i32) = (0, 3229, 3369);
/// the dark wizards around the stone circle (npc 172 and 174, max hit 4 each, aggressive)
pub const DARK_WIZARDS: [u16; 2] = [174, 172];
const WIZARD_R: i32 = 6;
/// the palace kitchen: sink2 at 3224,3494, the drain (wall decoration) at 3225,3495
pub const AT_KITCHEN: (u8, i32, i32) = (0, 3224, 3494);
/// where the washed-down key lands (demon_slayer.rs2: obj_add 0_50_154_25_41)
pub const KEY_SPOT: (i32, i32) = (3225, 9897);
/// the manhole east of the palace (3237,3458) and the tile north of it
const MANHOLE: (i32, i32) = (3237, 3458);
const AT_MANHOLE: (u8, i32, i32) = (0, 3237, 3459);
/// Lumbridge's chickens always drop bones (farm.rs CHICKENS)
const AT_CHICKENS: (u8, i32, i32) = (0, 3230, 3298);
/// Lumbridge General Store: stock4 = bucket_empty → shop slot 3 (lumbridge.inv generalshop1)
const BUCKET_SLOT: usize = 3;
const BONES_NEEDED: u32 = 25;

/// open the manhole, then climb down (landing: where we stand + 6400 z)
const DOWN_SHUT: &[LocOp] = &[
    LocOp { loc: MANHOLE_SHUT, x: MANHOLE.0, z: MANHOLE.1, op: 1, done: Done::Msg("You pull back the cover") },
    LocOp { loc: MANHOLE_OPEN, x: MANHOLE.0, z: MANHOLE.1, op: 1, done: Done::Near(3237, 9859, 3) },
];
/// another bot left it open (400 ticks): climb straight down
const DOWN_OPEN: &[LocOp] = &[LocOp { loc: MANHOLE_OPEN, x: MANHOLE.0, z: MANHOLE.1, op: 1, done: Done::Near(3237, 9859, 3) }];

pub const KEEP: &[u16] = &[COINS, BONES, BUCKET, BUCKET_WATER, KEY_TRAIBORN, KEY_ROVIN, KEY_DRAIN, SILVERLIGHT];

fn underground(w: &World) -> bool { w.pos().is_some_and(|p| p.1 >= 6400) }
/// we poured the water and haven't been down since: the key is waiting in the sewer. (Just "the pour message is among the
/// last 64" sent a bot that died and lost its key back down to a spot whose key had long despawned, waiting forever.)
fn poured(w: &World) -> bool {
    w.recent.iter().rev().find_map(|(_, m)| if m.contains("washed the key down") { Some(true) } else if m.contains("climb down through the manhole") { Some(false) } else { None }).unwrap_or(false)
}

/// Stages (quests.json): 0 not started, 1 talked to Aris, 2 key hunt / bones (2..28), 3 Silverlight, 4 complete.
fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => {
            if w.inv.count(COINS) < 1 { return Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
            Do::Talk { npc: ARIS, at: AT_ARIS, choices: &["Ok, here you go", "Very interesting", "Who's Delrith", "Okay, where is he", "What is the magical incantation", "do my best to stop the demon"] }
        }
        1 => Do::Talk { npc: PRYSIN, at: AT_PRYSIN, choices: &["Gypsy Aris said", "I need to find Silverlight", "He's back and unfortunately", "So give me the keys", "Where can I find Captain Rovin", "better go key hunting"] },
        2 => keys(w),
        3 => {
            let worn = w.worn.count(SILVERLIGHT) > 0;
            if !worn && w.has(SILVERLIGHT) { return Do::Wear { obj: SILVERLIGHT }; }
            if !worn { return Do::Talk { npc: PRYSIN, at: AT_PRYSIN, choices: &[] }; } // lost it: Prysin's "need to kill" talk
            // the stone circle's dark wizards first: they attack anyone there (single combat: "I'm already under attack!"
            // on every click at Delrith) and five of them took qdemon3 from 35 to 0 in ~25 s, twice
            // to the circle first as a step of its own: planned from afar, travel + attack went in one plan before any
            // wizard was in view, and the attack on Delrith ran with five of them on us (qdemon3, run 9)
            if w.dist(AT_DELRITH.1, AT_DELRITH.2) > WIZARD_R + 2 || w.pos().is_some_and(|p| p.2 != AT_DELRITH.0) {
                return Do::Travel { at: AT_DELRITH, r: 4 };
            }
            // only the wizards on us (facing us): clearing every wizard in the circle while they respawn every 100 ticks
            // ate 15 food without ever reaching Delrith (qdth1, 2026-11-19); single combat only blocks Delrith while one
            // is actually attacking us
            let on_us = |n: &rs_proto::npc::Npc| w.pid.is_some_and(|p| n.face == p.wrapping_add(super::survive::FACE_PLAYER));
            if let Some(wiz) = DARK_WIZARDS.iter().copied().find(|t| w.npcs.list.iter().any(|n| n.ntype == *t && on_us(n)
                && (n.x - AT_DELRITH.1).abs().max((n.z - AT_DELRITH.2).abs()) <= WIZARD_R)) {
                // auto-retaliate fights the one on us; Clear would chase every wizard of that type in the circle
                let _ = wiz;
                return Do::Wait { done: Done::HpAtLeast(u8::MAX), timeout: 6 };
            }
            Do::Fight { npc: DELRITH, at: AT_DELRITH, choices: &["Carlem Aber Camerinthum Purchai Gabindo"] }
        }
        _ => Do::Done,
    }
}

/// Stage 2: the three keys, then Sir Prysin.
fn keys(w: &World) -> Do {
    // down here only for the drain key: take it if it's there, else back up (it lasts ~450 ticks; pour again)
    if underground(w) {
        let there = w.objs.get(&KEY_SPOT).is_some_and(|v| v.iter().any(|(o, _)| *o == KEY_DRAIN));
        // walk to the spot (its zone shows the key on the way); standing there without it, it's gone: back up, pour again
        // a full pack can't take it: up to make room first (keys() above ground)
        if !w.has(KEY_DRAIN) && w.free_slots() > 0 && (there || w.dist(KEY_SPOT.0, KEY_SPOT.1) > 1) { return Do::Take { obj: KEY_DRAIN, spots: &[KEY_SPOT] }; }
        // up the sewer ladder to the manhole: a trip, no talk (Prysin's key-progress menu dragged a bot back into his key
        // menus); on the surface the next think pours again
        return Do::Locs { at: AT_MANHOLE, r: 3, steps: &[] };
    }
    if w.has(KEY_TRAIBORN) && w.has(KEY_ROVIN) && w.has(KEY_DRAIN) { return Do::Talk { npc: PRYSIN, at: AT_PRYSIN, choices: &[] }; }
    // Rovin's key and the drain key need a free slot: his inv_add drops the key under a full pack and he gives it once;
    // a take with no room times out (Lux, Mae Steel looped at 28/28, 2026-11-18). Bones may go: Traiborn's step below
    // withdraws them again
    if (!w.has(KEY_ROVIN) || !w.has(KEY_DRAIN)) && w.free_slots() == 0 { return Do::MakeRoom { slots: 2, also: &[BONES] }; }
    if !w.has(KEY_ROVIN) { return Do::Talk { npc: ROVIN, at: AT_ROVIN, choices: &["this is important", "There's a demon who wants"] }; }
    if !w.has(KEY_DRAIN) {
        if poured(w) { return Do::Locs { at: AT_MANHOLE, r: 1, steps: if (w.frames / 40) % 2 == 0 { DOWN_SHUT } else { DOWN_OPEN } }; }
        if w.has(BUCKET_WATER) {
            return Do::UseOnLocAt { obj: BUCKET_WATER, loc: DRAIN, x: 3225, z: 3495, at: AT_KITCHEN, r: 2, done: Done::Msg("You pour the liquid") };
        }
        if w.has(BUCKET) { return Do::UseOnLocAt { obj: BUCKET, loc: SINK, x: 3224, z: 3494, at: AT_KITCHEN, r: 2, done: Done::Has(BUCKET_WATER) }; }
        if w.bank_seen && w.bank.count(BUCKET) > 0 { return Do::Withdraw { obj: BUCKET, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
        if w.inv.count(COINS) < 5 { return Do::Withdraw { obj: COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
        return Do::Buy { npc: super::vampire::LUMBRIDGE_SHOPKEEPER, at: super::vampire::AT_LUMBRIDGE_SHOP, obj: BUCKET, slot: BUCKET_SLOT };
    }
    // Traiborn: the first talk (key hunt) asks for the bones, the next ones hand them over one by one
    // Traiborn counts on the server and takes what we carry one by one: 25 bones + coins, bucket and two keys is 29 slots,
    // so a full inventory hands over what it has, then the next load (at most two trips; one at a time took ~25 round
    // trips after a lost key reset his count to 25 again)
    // what he still wants (28 - %demonstart, a varp we don't see): the journal's "Traiborn needs N more bones" where a
    // content build has it (demon_journal.rs2 comments it out in ours), else 25 less what we handed him this session.
    // Hand in as soon as we hold that many, never collect past it (qdemon3 handed 11, walked back to the chickens
    // holding 13 and collected toward 25 again)
    let remaining = super::journal_number(w, "traiborn needs")
        .unwrap_or_else(|| BONES_NEEDED.saturating_sub(w.traiborn_given)).max(1);
    let bones = w.inv.count(BONES);
    let hand_in = bones >= remaining || (bones > 0 && w.free_slots() == 0);
    if !hand_in {
        // banked bones (MakeRoom banks them to free a key slot): withdraw them, the chickens make up the rest
        if w.bank_seen && w.bank.count(BONES) > 0 { return Do::Withdraw { obj: BONES, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }; }
        return Do::Kill { npc: CHICKEN, at: AT_CHICKENS, drop: BONES };
    }
    // stay until he has taken every bone we carry or handed the key over: his give loop closes the chat between bones
    // (if_close, p_delay), and walking off then interrupted it after ~11 (qdemon3)
    Do::TalkUntil { npc: TRAIBORN, at: AT_TRAIBORN, choices: &["key given to you by Sir Prysin", "looking after it for him", "keys knocking around", "I'll get the bones for you"],
        until: Until::LacksOrMsg(BONES, "Traiborn hands you a key") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        let mut i = 0;
        for (o, n) in items {
            if *o == COINS || *o == BONES && *n > 1 && i + *n as usize > 28 { w.inv.slots[i] = Some((*o, *n)); i += 1; continue; }
            for _ in 0..*n { w.inv.slots[i] = Some((*o, 1)); i += 1; }
        }
        w
    }

    #[test]
    fn full_pack_makes_room_before_a_key() {
        // 26 bones + coins + bucket = 28/28, no Rovin key: bank first (his key would drop under us)
        let w = inv(&[(BONES, 26), (COINS, 10), (BUCKET, 1)]);
        assert_eq!(w.free_slots(), 0);
        assert!(matches!(step(2, &w), Do::MakeRoom { slots: 2, also } if also.contains(&BONES)));
        // with room: Rovin
        let w = inv(&[(BONES, 20), (COINS, 10)]);
        assert!(matches!(step(2, &w), Do::Talk { npc: ROVIN, .. }));
        // both keys, full pack: no room needed (Traiborn takes the bones)
        let w = inv(&[(BONES, 25), (COINS, 10), (KEY_ROVIN, 1), (KEY_DRAIN, 1)]);
        assert!(matches!(step(2, &w), Do::TalkUntil { npc: TRAIBORN, .. }));
    }

    #[test]
    fn delrith_after_the_circle_is_clear() {
        let mut w = inv(&[]);
        w.worn.slots = vec![None; 14];
        w.worn.slots[3] = Some((SILVERLIGHT, 1));
        w.me.pos = Some((3222, 3218, 0));
        assert!(matches!(step(3, &w), Do::Travel { .. }), "walk to the circle as its own step");
        w.me.pos = Some((3229, 3366, 0));
        w.pid = Some(9);
        let wiz = rs_proto::npc::Npc { nid: 1, ntype: 174, x: 3226, z: 3364, anim: 0xffff, anim_n: 0, face: 0xffff };
        w.npcs.list.push(wiz);
        assert!(matches!(step(3, &w), Do::Fight { npc: DELRITH, .. }), "a wizard not on us: straight to Delrith");
        w.npcs.list[0].face = 9 + super::super::survive::FACE_PLAYER;
        assert!(matches!(step(3, &w), Do::Wait { .. }), "a wizard on us: fight it back (auto-retaliate), not Delrith");
        w.npcs.list.clear();
        assert!(matches!(step(3, &w), Do::Fight { npc: DELRITH, .. }));
    }

    #[test]
    fn traiborn_gets_only_the_bones_he_still_needs() {
        let Some(db) = super::super::db() else { return };
        let with_journal = |items: &[(u16, u32)], text: &str| {
            let mut w = inv(items);
            w.texts.insert(db.journal_coms[0], text.to_string());
            w
        };
        let keys = [(KEY_ROVIN, 1), (KEY_DRAIN, 1), (COINS, 10)];
        // he still needs 5: 5 in hand → hand in; 4 → one more chicken
        let mut five = keys.to_vec(); five.push((BONES, 5));
        assert!(matches!(step(2, &with_journal(&five, "Traiborn needs 5 more bones.")), Do::TalkUntil { npc: TRAIBORN, .. }));
        let mut four = keys.to_vec(); four.push((BONES, 4));
        assert!(matches!(step(2, &with_journal(&four, "Traiborn needs 5 more bones.")), Do::Kill { npc: CHICKEN, .. }));
        // no count in the journal yet: the full 25
        assert!(matches!(step(2, &with_journal(&five, "")), Do::Kill { npc: CHICKEN, .. }));
        // our content's journal has no count: 20 handed this session, 5 in hand → hand in
        let mut w = with_journal(&five, "");
        w.traiborn_given = 20;
        assert!(matches!(step(2, &w), Do::TalkUntil { npc: TRAIBORN, .. }));
    }

    #[test]
    fn demon_steps() {
        assert!(matches!(step(0, &inv(&[])), Do::Withdraw { obj: COINS, .. }));
        assert!(matches!(step(0, &inv(&[(COINS, 10)])), Do::Talk { npc: ARIS, .. }));
        assert!(matches!(step(1, &inv(&[])), Do::Talk { npc: PRYSIN, .. }));
        assert!(matches!(step(2, &inv(&[])), Do::Talk { npc: ROVIN, .. }));
        // the drain key: bucket → water → pour
        let k2 = inv(&[(KEY_ROVIN, 1), (COINS, 10)]);
        assert!(matches!(step(2, &k2), Do::Buy { obj: BUCKET, .. }));
        assert!(matches!(step(2, &inv(&[(KEY_ROVIN, 1), (BUCKET, 1)])), Do::UseOnLocAt { obj: BUCKET, loc: SINK, .. }));
        assert!(matches!(step(2, &inv(&[(KEY_ROVIN, 1), (BUCKET_WATER, 1)])), Do::UseOnLocAt { obj: BUCKET_WATER, loc: DRAIN, .. }));
        // bones for Traiborn, then Traiborn
        assert!(matches!(step(2, &inv(&[(KEY_ROVIN, 1), (KEY_DRAIN, 1)])), Do::Kill { npc: CHICKEN, drop: BONES, .. }));
        assert!(matches!(step(2, &inv(&[(KEY_ROVIN, 1), (KEY_DRAIN, 1), (BONES, 25)])), Do::TalkUntil { npc: TRAIBORN, .. }));
        assert!(matches!(step(2, &inv(&[(KEY_ROVIN, 1), (KEY_DRAIN, 1), (KEY_TRAIBORN, 1)])), Do::Talk { npc: PRYSIN, .. }));
        // Silverlight: wield, then Delrith
        assert!(matches!(step(3, &inv(&[(SILVERLIGHT, 1)])), Do::Wear { obj: SILVERLIGHT }));
        let mut w = World::default();
        w.worn.slots = vec![None; 14];
        w.worn.slots[3] = Some((SILVERLIGHT, 1));
        w.me.pos = Some((AT_DELRITH.1, AT_DELRITH.2 - 2, 0)); // at the circle (far away: walk there first)
        assert!(matches!(step(3, &w), Do::Fight { npc: DELRITH, .. }));
        assert_eq!(step(4, &World::default()), Do::Done);
    }

    #[test]
    fn poured_is_newer_than_the_last_trip_down() {
        let mut w = World::default();
        assert!(!poured(&w));
        w.recent.push_back((1, "Ok, I think I've washed the key down to the sewer.".into()));
        assert!(poured(&w));
        w.recent.push_back((2, "You climb down through the manhole.".into()));
        assert!(!poured(&w), "been down since: pour again");
    }

    #[test]
    fn demon_journal_stages() {
        let q = &super::super::db().unwrap().quests["demon"];
        assert_eq!(q.stages.len(), 5);
        assert!(super::super::is_complete(q, 4));
    }
}
