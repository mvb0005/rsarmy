//! Murder Mystery (questlist:murder). Content: quests/quest_murder/scripts/{quest_murder,murder_guard,anna..frank,
//! murder_journal}.rs2, areas/area_seers/scripts/poison_salesman.rs2.
//!
//! The killer is random per player (`%murdersus`, set when the guard takes us on) and never sent to the client, so the
//! spec derives it from what the game hands over instead of remembering anything:
//! - the thread on the study window is the killer's colour: green Anna/David, red Bob/Carol, blue Elizabeth/Frank;
//! - fingerprints: flour (a pot of flour from the kitchen barrel) on the dagger, flypaper (the kitchen sacks) on the
//!   dusted dagger gives the unknown print; the same for each suspect's silver item (their barrel). Using a suspect's
//!   print on the unknown one either matches (the killer's print, `KILLER_PRINT`) or destroys that suspect's print
//!   ("I guess that clears <Name>");
//! - poison: the salesman in Seers' (sets "spoken to the salesman"), then asking both suspects why they bought poison
//!   (only the killer advances), then searching both suspects' "poisoned" places (only the killer's sets the proof).
//!   Talking to the salesman again resets that progress, so all of it is one chain, run until the journal says
//!   "indisputable evidence" (murder_journal.rs2: shown once the poison proof is in).
//! - the guard then takes the thread + print + poison proof as conclusive and the quest completes.
use super::{Do, Done, Link, Quest};
use crate::ids::COINS;
use crate::world::World;

pub const QUEST: Quest = Quest { id: "murder", step };

// npcs (pack/npc.pack; spawns: maps m42_55 / m42_54 NPC)
pub const GUARD: u16 = 812;
pub const AT_GUARD: (u8, i32, i32) = (0, 2739, 3577);
pub const SALESMAN: u16 = 820;
pub const AT_SALESMAN: (u8, i32, i32) = (0, 2737, 3491);

// objs (pack/obj.pack)
pub const DAGGER: u16 = 1813; // murderweapon, ground spawn in the study
pub const DAGGER_DUST: u16 = 1814;
pub const UNKNOWN_PRINT: u16 = 1822; // murderfingerprint1
pub const KILLER_PRINT: u16 = 1815; // murderfingerprint
pub const FLYPAPER: u16 = 1811;
pub const THREAD_RED: u16 = 1808;
pub const THREAD_GREEN: u16 = 1809;
pub const THREAD_BLUE: u16 = 1810;
pub const POT: u16 = 1931;
pub const POT_FLOUR: u16 = 1933;
/// the dagger's ground spawn in the study (m42_55 OBJ 0 58 58)
pub const AT_DAGGER: (u8, i32, i32) = (0, 2746, 3578);

// locs (pack/loc.pack; m42_55 LOC)
pub const WINDOW: u16 = 2666; // smashed window: the thread
pub const AT_WINDOW: (u8, i32, i32) = (0, 2747, 3577);
pub const FLOUR_BARREL: u16 = 2662;
pub const AT_FLOUR: (u8, i32, i32) = (0, 2735, 3582);
pub const SACKS: u16 = 2663; // flypaper
pub const AT_SACKS: (u8, i32, i32) = (0, 2731, 3582);

/// One family member: who to ask about the poison, where the silver item is, and which place they "poisoned".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Suspect {
    pub name: &'static str,
    pub npc: u16,
    pub at: (u8, i32, i32),
    pub barrel: u16,
    pub at_barrel: (u8, i32, i32),
    pub item: u16,
    pub dust: u16,
    pub print: u16,
    pub poison_loc: u16,
    pub at_poison: (u8, i32, i32),
}

pub const SUSPECTS: [Suspect; 6] = [
    Suspect { name: "Anna", npc: 814, at: (0, 2734, 3575), barrel: 2656, at_barrel: (0, 2733, 3575), item: 1796, dust: 1797, print: 1816, poison_loc: 2650, at_poison: (0, 2730, 3572) },
    Suspect { name: "Bob", npc: 815, at: (0, 2748, 3559), barrel: 2657, at_barrel: (0, 2733, 3578), item: 1798, dust: 1799, print: 1817, poison_loc: 2651, at_poison: (0, 2730, 3559) },
    Suspect { name: "Carol", npc: 816, at: (1, 2734, 3581), barrel: 2658, at_barrel: (1, 2733, 3581), item: 1800, dust: 1801, print: 1818, poison_loc: 2652, at_poison: (0, 2736, 3573) },
    Suspect { name: "David", npc: 817, at: (0, 2739, 3581), barrel: 2659, at_barrel: (1, 2733, 3578), item: 1802, dust: 1803, print: 1819, poison_loc: 2653, at_poison: (1, 2740, 3574) },
    Suspect { name: "Elizabeth", npc: 818, at: (1, 2746, 3581), barrel: 2660, at_barrel: (1, 2747, 3581), item: 1804, dust: 1805, print: 1820, poison_loc: 2654, at_poison: (0, 2747, 3563) },
    Suspect { name: "Frank", npc: 819, at: (0, 2742, 3577), barrel: 2661, at_barrel: (1, 2747, 3577), item: 1806, dust: 1807, print: 1821, poison_loc: 2655, at_poison: (0, 2746, 3573) },
];

/// the two suspects the thread's colour leaves (quest_murder.rs2 get_murder_thread)
pub fn suspects(w: &World) -> Option<[Suspect; 2]> {
    let [a, b, c, d, e, f] = SUSPECTS;
    if w.has(THREAD_GREEN) { Some([a, d]) } else if w.has(THREAD_RED) { Some([b, c]) } else if w.has(THREAD_BLUE) { Some([e, f]) } else { None }
}

pub const KEEP: &[u16] = &[DAGGER, DAGGER_DUST, UNKNOWN_PRINT, KILLER_PRINT, FLYPAPER, THREAD_RED, THREAD_GREEN, THREAD_BLUE, POT, POT_FLOUR,
    1796, 1797, 1798, 1799, 1800, 1801, 1802, 1803, 1804, 1805, 1806, 1807, 1816, 1817, 1818, 1819, 1820, 1821, COINS];

/// the poison proof is in: the journal's "started" branch switches to "I have indisputable evidence…"
fn poison_done(w: &World) -> bool {
    super::db().is_some_and(|d| super::journal_text(w, d).contains("indisputable evidence"))
}

/// a pot for the flour: held (empty or full), else the bank, else the Lumbridge castle kitchen's spawn (cook::POT_SPOTS)
fn pot(w: &World) -> Option<Do> {
    if w.has(POT) || w.has(POT_FLOUR) { return None; }
    if !w.bank_seen || w.bank.count(POT) > 0 { return Some(Do::Withdraw { obj: POT, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR }); }
    Some(Do::Take { obj: POT, spots: super::cook::POT_SPOTS })
}

/// fill the pot at the kitchen's flour barrel
const FLOUR: Do = Do::OpLoc { loc: FLOUR_BARREL, op: 2, at: AT_FLOUR, gets: Some(POT_FLOUR) };
/// one more flypaper ("There's some flypaper in there. Should I take it?")
const PAPER: Do = Do::Chain(&[Link::OpLocTalk { loc: SACKS, op: 2, at: AT_SACKS, choices: &["Yes, it might be useful"] }]);

/// Dust `item` with flour and lift a print off it with flypaper; None once we hold `print` (or the step that gives it).
fn lift(w: &World, item: u16, dust: u16, print: u16) -> Option<Do> {
    if w.has(print) { return None; }
    if w.has(dust) {
        if !w.has(FLYPAPER) { return Some(PAPER); }
        return Some(Do::UseOnHeld { obj: FLYPAPER, onto: dust, done: Done::Has(print) });
    }
    if !w.has(POT_FLOUR) { return Some(pot(w).unwrap_or(FLOUR)); }
    Some(Do::UseOnHeld { obj: POT_FLOUR, onto: item, done: Done::Has(dust) })
}

/// this suspect's print was compared and didn't match ("They don't seem to be the same. I guess that clears <Name>")
fn cleared(w: &World, s: &Suspect) -> bool {
    w.recent.iter().any(|(_, m)| m.contains("clears") && m.contains(s.name))
        || w.texts.values().any(|t| t.contains("clears") && t.contains(s.name))
}

fn step(stage: usize, w: &World) -> Do {
    match stage {
        0 => Do::Talk { npc: GUARD, at: AT_GUARD, choices: &["Sure, I'll help"] },
        1 => {
            // the thread first: it names the two suspects
            let Some(two) = suspects(w) else {
                return Do::Chain(&[Link::OpLocTalk { loc: WINDOW, op: 2, at: AT_WINDOW, choices: &[] }]);
            };
            // the killer's print
            if !w.has(KILLER_PRINT) {
                if !w.has(UNKNOWN_PRINT) {
                    if !w.has(DAGGER) && !w.has(DAGGER_DUST) { return Do::TakeAt { obj: DAGGER, at: AT_DAGGER }; }
                    if let Some(d) = lift(w, DAGGER, DAGGER_DUST, UNKNOWN_PRINT) { return d; }
                }
                // a suspect's print in hand: compare it (a match gives the killer's print, else it's destroyed)
                if let Some(s) = two.iter().find(|s| w.has(s.print)) {
                    return Do::UseOnHeld { obj: s.print, onto: UNKNOWN_PRINT, done: Done::HasOrLacks(KILLER_PRINT, s.print) };
                }
                // the next suspect not yet cleared: their silver item, then its print
                let s = two.iter().find(|s| !cleared(w, s)).unwrap_or(&two[1]);
                if !w.has(s.item) && !w.has(s.dust) {
                    return Do::Chain(match s.name {
                        "Anna" => &[Link::OpLocTalk { loc: 2656, op: 2, at: (0, 2733, 3575), choices: &[] }],
                        "Bob" => &[Link::OpLocTalk { loc: 2657, op: 2, at: (0, 2733, 3578), choices: &[] }],
                        "Carol" => &[Link::OpLocTalk { loc: 2658, op: 2, at: (1, 2733, 3581), choices: &[] }],
                        "David" => &[Link::OpLocTalk { loc: 2659, op: 2, at: (1, 2733, 3578), choices: &[] }],
                        "Elizabeth" => &[Link::OpLocTalk { loc: 2660, op: 2, at: (1, 2747, 3581), choices: &[] }],
                        _ => &[Link::OpLocTalk { loc: 2661, op: 2, at: (1, 2747, 3577), choices: &[] }],
                    });
                }
                if let Some(d) = lift(w, s.item, s.dust, s.print) { return d; }
            }
            // the poison proof: salesman, both suspects, both places, in one go (the salesman resets it)
            if !poison_done(w) {
                return Do::Chain(poison_chain(two[0].name));
            }
            // conclusive: thread + print + poison
            Do::Talk { npc: GUARD, at: AT_GUARD, choices: &["I know who did it"] }
        }
        _ => Do::Talk { npc: GUARD, at: AT_GUARD, choices: &["I know who did it"] },
    }
}

const ASK: &[&str] = &["buy poison"];
const SALES: Link = Link::Talk { npc: SALESMAN, at: AT_SALESMAN, choices: &["Talk about the Murder", "Who did you sell Poison"] };

/// salesman → ask both suspects → search both places, per colour pair (green Anna/David, red Bob/Carol, blue
/// Elizabeth/Frank)
fn poison_chain(first: &str) -> &'static [Link] {
    match first {
        "Anna" => &[SALES,
            Link::Talk { npc: 814, at: (0, 2734, 3575), choices: ASK }, Link::Talk { npc: 817, at: (0, 2739, 3581), choices: ASK },
            Link::OpLocTalk { loc: 2650, op: 2, at: (0, 2730, 3572), choices: &[] }, Link::OpLocTalk { loc: 2653, op: 2, at: (1, 2740, 3574), choices: &[] }],
        "Bob" => &[SALES,
            Link::Talk { npc: 815, at: (0, 2748, 3559), choices: ASK }, Link::Talk { npc: 816, at: (1, 2734, 3581), choices: ASK },
            Link::OpLocTalk { loc: 2651, op: 2, at: (0, 2730, 3559), choices: &[] }, Link::OpLocTalk { loc: 2652, op: 2, at: (0, 2736, 3573), choices: &[] }],
        _ => &[SALES,
            Link::Talk { npc: 818, at: (1, 2746, 3581), choices: ASK }, Link::Talk { npc: 819, at: (0, 2742, 3577), choices: ASK },
            Link::OpLocTalk { loc: 2654, op: 2, at: (0, 2747, 3563), choices: &[] }, Link::OpLocTalk { loc: 2655, op: 2, at: (0, 2746, 3573), choices: &[] }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inv(items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in items.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w.bank_seen = true;
        w
    }

    #[test]
    fn suspects_tables_agree() {
        for s in SUSPECTS {
            assert_eq!(s.dust, s.item + 1, "{}", s.name);
            assert!(KEEP.contains(&s.item) && KEEP.contains(&s.dust) && KEEP.contains(&s.print));
        }
        // the barrel arm and the poison chain use the same locs as the table
        for (first, i, j) in [("Anna", 0, 3), ("Bob", 1, 2), ("Elizabeth", 4, 5)] {
            let ch = poison_chain(first);
            let (a, b) = (SUSPECTS[i], SUSPECTS[j]);
            assert!(matches!(ch[1], Link::Talk { npc, .. } if npc == a.npc));
            assert!(matches!(ch[2], Link::Talk { npc, .. } if npc == b.npc));
            assert!(matches!(ch[3], Link::OpLocTalk { loc, at, .. } if loc == a.poison_loc && at == a.at_poison));
            assert!(matches!(ch[4], Link::OpLocTalk { loc, at, .. } if loc == b.poison_loc && at == b.at_poison));
        }
    }

    #[test]
    fn murder_order() {
        assert!(matches!(step(0, &inv(&[])), Do::Talk { npc: GUARD, .. }));
        // no thread: the window
        assert!(matches!(step(1, &inv(&[])), Do::Chain(&[Link::OpLocTalk { loc: WINDOW, .. }])));
        // thread, no dagger: the dagger
        assert!(matches!(step(1, &inv(&[(THREAD_RED, 1)])), Do::TakeAt { obj: DAGGER, .. }));
        // dagger, no pot: the pot (bank first)
        assert!(matches!(step(1, &inv(&[(THREAD_RED, 1), (DAGGER, 1)])), Do::Take { obj: POT, .. }));
        // pot: flour
        assert!(matches!(step(1, &inv(&[(THREAD_RED, 1), (DAGGER, 1), (POT, 1)])), Do::OpLoc { loc: FLOUR_BARREL, .. }));
        // flour: on the dagger
        assert!(matches!(step(1, &inv(&[(THREAD_RED, 1), (DAGGER, 1), (POT_FLOUR, 1)])), Do::UseOnHeld { obj: POT_FLOUR, onto: DAGGER, .. }));
        // dusted, no paper: the sacks
        assert!(matches!(step(1, &inv(&[(THREAD_RED, 1), (DAGGER_DUST, 1), (POT, 1)])), Do::Chain(&[Link::OpLocTalk { loc: SACKS, .. }])));
        assert!(matches!(step(1, &inv(&[(THREAD_RED, 1), (DAGGER_DUST, 1), (FLYPAPER, 1)])), Do::UseOnHeld { obj: FLYPAPER, onto: DAGGER_DUST, .. }));
        // unknown print, red thread: Bob's barrel (cup) first
        let w = inv(&[(THREAD_RED, 1), (DAGGER, 1), (UNKNOWN_PRINT, 1), (POT, 1)]);
        assert!(matches!(step(1, &w), Do::Chain(&[Link::OpLocTalk { loc: 2657, .. }])));
        // Bob's print in hand: compare it
        let w = inv(&[(THREAD_RED, 1), (UNKNOWN_PRINT, 1), (1817, 1)]);
        assert!(matches!(step(1, &w), Do::UseOnHeld { obj: 1817, onto: UNKNOWN_PRINT, .. }));
        // Bob cleared: Carol's barrel
        let mut w = inv(&[(THREAD_RED, 1), (UNKNOWN_PRINT, 1), (1798, 1), (POT, 1)]);
        w.recent.push_back((1, "They don't seem to be the same. I guess that clears Bob of the crime.".into()));
        assert!(matches!(step(1, &w), Do::Chain(&[Link::OpLocTalk { loc: 2658, .. }])));
        // killer's print, no poison proof: the chain
        let w = inv(&[(THREAD_RED, 1), (KILLER_PRINT, 1)]);
        assert!(matches!(step(1, &w), Do::Chain(c) if c.len() == 5));
    }
}
