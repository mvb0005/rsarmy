//! The generic quester: any quest as data, staged the way a player stages it, from the quest list and the journal.
//!
//! **Stage detection.** Quest progress varps are server-only (`scope=perm`, no `transmit`), so a bot can't read them.
//! What the client does get:
//! - the quest list's colour per quest (`IF_SETCOLOUR` on `questlist:<quest>`, sent at login and on every change):
//!   red = not started, yellow = in progress, green = done;
//! - the journal: clicking the quest's entry runs `[if_button,questlist:<quest>]`, which re-sends the journal text for
//!   the current varp value as IF_SETTEXT on `questjournal_scroll:qj1..` (re-wrapped at 400 px by `split_init`).
//!
//! `bots/tools/gen-guides.py` exports every journal branch as normalised fragments (`bots/data/quests.json`). A stage's
//! new lines first appear at that stage and stay (struck through) at every later one, so **the current stage is the
//! highest stage any of whose lines is in the journal**. The quester re-reads the journal (one button, one tick)
//! before every step, so a relog, a hot reload or a step that silently didn't advance is always picked up.
//!
//! **Steps.** Each quest is a `fn(stage, &World) -> Do`: talk to an npc (with dialogue choices), pick up an item, or
//! done. Stage plus inventory decides; the quester holds no other state worth persisting.
//!
//! **Movement** goes through one seam, `go()`: webwalk's `Action::Travel` (any level, stairs, doors, boats).
//! `Run.teleport` (questbot --teleport, local test worlds only) replaces every trip with a `::tele` cheat, so the
//! quest logic is tested on its own, in seconds, independent of movement.
use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::exec::{Action, BankOp, Cond};
use crate::routes::Route;
use crate::world::World;

// ---------- the exported data (bots/data/quests.json) ----------

#[derive(Deserialize, Debug)]
pub struct Db { pub journal_coms: Vec<u16>, pub quests: HashMap<String, QData> }
#[derive(Deserialize, Debug)]
pub struct QData { pub title: String, pub com: u16, pub stages: Vec<Stage> }
/// one journal branch: its condition (for humans) and its new lines, each as fragments that must appear in order
#[derive(Deserialize, Debug)]
pub struct Stage { pub cond: String, pub frags: Vec<Vec<String>> }

pub fn db() -> Option<&'static Db> {
    static D: OnceLock<Option<Db>> = OnceLock::new();
    D.get_or_init(|| {
        let here = std::path::PathBuf::from("bots/data/quests.json");
        let p = if here.exists() { here } else { std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/quests.json")) };
        match std::fs::read(&p).map_err(anyhow::Error::from).and_then(|b| Ok(serde_json::from_slice::<Db>(&b)?)) {
            Ok(d) => Some(d),
            Err(e) => { eprintln!("[quest] no quest data at {}: {e} (python3 bots/tools/gen-guides.py)", p.display()); None }
        }
    }).as_ref()
}

// ---------- stage detection ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QState { NotStarted, InProgress, Done }

/// RGB555 as the server sends them (colour.constant ^red_rgb / ^yellow_rgb / ^green_rgb)
const RED: u16 = 0x7C00;
const GREEN: u16 = 0x03E0;
#[cfg(test)]
pub(crate) const GREEN_FOR_TESTS: u16 = GREEN;

/// The quest list's colour for this quest; None until the server sent it (login sends the whole list).
pub fn qstate(w: &World, com: u16) -> Option<QState> {
    w.if_colours.get(&com).map(|c| match *c { RED => QState::NotStarted, GREEN => QState::Done, _ => QState::InProgress })
}

/// gen-guides.py `norm`: colour tags off, lowercase, every run of non-alphanumerics → one space
pub fn norm(s: &str) -> String {
    let mut t = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        // @abc@ colour/format tags
        if b[i] == b'@' && i + 4 < b.len() && b[i + 4] == b'@' && b[i + 1..i + 4].iter().all(|c| c.is_ascii_alphanumeric()) { i += 5; continue; }
        t.push(b[i] as char); i += 1;
    }
    let mut out = String::with_capacity(t.len());
    let mut sp = false;
    for c in t.chars() {
        if c.is_ascii_alphanumeric() { if sp && !out.is_empty() { out.push(' '); } sp = false; out.push(c.to_ascii_lowercase()); } else { sp = true; }
    }
    out
}

/// The journal as the client holds it: every row in order, joined and normalised.
pub fn journal_text(w: &World, db: &Db) -> String {
    norm(&db.journal_coms.iter().filter_map(|c| w.texts.get(c)).map(String::as_str).collect::<Vec<_>>().join(" "))
}

fn line_in(text: &str, frags: &[String]) -> bool {
    if frags.is_empty() { return false; }
    let mut at = 0;
    for f in frags {
        match text[at..].find(f.as_str()) { Some(i) => at += i + f.len(), None => return false }
    }
    true
}

/// The journal's quest-complete branch (its lines end "QUEST COMPLETE!")
pub fn is_complete(q: &QData, stage: usize) -> bool {
    q.stages.get(stage).is_some_and(|s| s.frags.iter().flatten().any(|f| f.contains("quest complete")))
}

/// The current stage index (into `q.stages`) from normalised journal text: the highest stage with a line present.
///
/// A one-word line (a wrap fragment: waterfall's complete text ends "...which contained|ashes") doesn't count on its
/// own while the stage has a longer one: the tomb's "...amulet and ashes. I wonder" read as Done (2026-11-18). No
/// "needs quest complete" filter: priest's last stage merges "obtained the skull" with the complete lines.
pub fn stage_of(q: &QData, text: &str) -> Option<usize> {
    let one_word = |l: &Vec<String>| l.len() == 1 && !l[0].contains(' ');
    // a fragment that an earlier stage's journal also contains proves nothing: Goblin Diplomacy's stage 5 line "goblin
    // armour to try out instead" is in stage 3's "...Blue Goblin Armour to try out instead", so stage 3 read as 5 and
    // the Steel talked to the generals without the blue mail forever (Kit Steel livelock, 2026-11-18)
    let earlier = |i: usize, l: &Vec<String>| q.stages[..i].iter().flat_map(|s| s.frags.iter()).any(|m| line_in(&m.join(" "), l));
    q.stages.iter().enumerate().rev()
        .find(|(i, s)| {
            let all_short = s.frags.iter().all(one_word);
            let all_shared = s.frags.iter().all(|l| earlier(*i, l));
            s.frags.iter().any(|l| (all_short || !one_word(l)) && (all_shared || !earlier(*i, l)) && line_in(text, l))
        })
        .map(|(i, _)| i)
}

#[cfg(test)]
mod stage_read_tests {
    /// each stage's own journal lines read as that stage, not a later one that shares a line
    #[test]
    fn every_stage_reads_as_itself() {
        let Some(d) = super::db() else { return };
        let mut bad = vec![];
        // the quests the Steels do (the rest of quests.json has no spec yet)
        for id in super::role::ORDER {
            let q = &d.quests[super::qkey(id)];
            for (i, s) in q.stages.iter().enumerate() {
                if s.frags.is_empty() { continue; }
                let text: String = s.frags.iter().map(|l| l.join(" ")).collect::<Vec<_>>().join(" ");
                let got = super::stage_of(q, &text);
                if got.is_some_and(|g| g > i) { bad.push(format!("{id} stage {i} reads as {got:?}")); }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}

// ---------- quest specs ----------

/// What to do next.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// talk to the npc near `at` (level, x, z); click through, picking the first option containing one of `choices`
    Talk { npc: u16, at: (u8, i32, i32), choices: &'static [&'static str] },
    /// pick up a ground spawn of `obj` at one of `spots` (level 0); the bot waits at the first for a respawn
    Take { obj: u16, spots: &'static [(i32, i32)] },
    // added for cook: use `obj` on the nearest `npc` near `at` (a bucket on a cow) until we hold `gives`
    UseOnNpc { obj: u16, npc: u16, at: (u8, i32, i32), gives: u16 },
    // added for cook: op `op` on loc `loc` (pick wheat) until we hold `gives`; locs we can't see may be picked
    // (gone for a while), so each think tries the next of `at`
    OpLocAny { loc: u16, op: u8, at: &'static [(u8, i32, i32)], gives: u16 },
    // added for gobdip: op `op` on a loc at one of `at` (each think the next tile: a picked one is gone a while) until
    // the game says `msg` (one more of a thing we may already hold: the second onion)
    Pick { loc: u16, op: u8, at: &'static [(u8, i32, i32)], msg: &'static str },
    // added for cook: a fixed chain of loc interactions, each at its own place (grain in the hopper, the lever,
    // the flour bin). Every link's travel is planned up front: fine for --teleport and webwalk Travel, which plan at
    // run time; `go()` on the route graph plans from where we stand now.
    Chain(&'static [Link]),
    // added for hetty: generic loc/shop/bank/combat steps
    /// op a loc (`op` 1-5) at `at`; done when we hold `gets`, or (None) once the chat it opens is clicked through
    OpLoc { loc: u16, op: u8, at: (u8, i32, i32), gets: Option<u16> },
    /// one loc op send at `at` (for interactions where progression is asynchronous, e.g. opening a combat trigger)
    OpLocOnce { loc: u16, op: u8, at: (u8, i32, i32), timeout: u64 },
    /// use a held `obj` on a loc (cook on a range): done when `obj` is used up
    UseOnLoc { obj: u16, loc: u16, at: (u8, i32, i32) },
    /// withdraw all of `obj` from a bank booth (id, x, z) on level 0
    Withdraw { obj: u16, booth: (u16, i32, i32) },
    /// withdraw until `n` of `obj` are held (food: an exact count, never an overfilled pack)
    WithdrawN { obj: u16, n: u32, booth: (u16, i32, i32) },
    /// buy one `obj` from `npc`'s shop (op3 Trade) at shop slot `slot`
    Buy { npc: u16, at: (u8, i32, i32), obj: u16, slot: usize },
    /// attack `npc` (op2) near `at` until a ground `drop` shows up near us, then pick it up
    Kill { npc: u16, at: (u8, i32, i32), drop: u16 },
    // added for imp: like Kill, but any of `drops` ends the hunt and is looted (imps drop one random bead: a hunter
    // after the black one used to walk past a red one)
    KillAny { npc: u16, at: (u8, i32, i32), drops: &'static [u16] },
    // added for hunt: attack `npc` until none is within `r` of `at` (no drop to wait for: the Falador gardener who
    // stops the Pirate's Treasure dig)
    Clear { npc: u16, at: (u8, i32, i32), r: i32 },
    // added for sheep: use a held item on the nearest npc of a type found near `at` (shears on a sheep), one use
    UseOnNpcOnce { npc: u16, obj: u16, at: (u8, i32, i32), r: i32 },
    // added for sheep: use a held item on a loc at `loc` (level, x, z), standing within 1 of `stand` (wool on a
    // spinning wheel), repeated until none of `obj` is left
    UseOnLocAll { loc: u16, at: (u8, i32, i32), stand: (u8, i32, i32), obj: u16 },

    // added for haunted
    /// pick up the ground spawn of `obj` at (level, x, z), any floor; wait beside it for the respawn
    TakeAt { obj: u16, at: (u8, i32, i32) },
    // added for fluffs
    /// op the `npc` of this type standing nearest `at` (several of one type, one of them right: Gertrude's Cat's six
    /// kitten crates are npcs); done when `gives` is held or the message `msg` comes after the op
    OpNpcNear { npc: u16, op: u8, at: (u8, i32, i32), gives: u16, msg: &'static str },
    // added for haunted
    /// stand within `r` of `at`, use held `obj` on loc `loc` at (x, z); finished by `done`
    UseOnLocAt { obj: u16, loc: u16, x: i32, z: i32, at: (u8, i32, i32), r: i32, done: Done },
    // added for haunted
    /// use held `obj` on held `onto` (combine two items); finished by `done`
    UseOnHeld { obj: u16, onto: u16, done: Done },
    /// wear/wield an inventory item (e.g. ghostspeak amulet) before a dialogue step
    Wear { obj: u16 },
    /// use a held item on a ground item at a tile (added for quest::auto's Clock Tower override: water on the hot cog)
    UseOnObj { obj: u16, onto: u16, at: (u8, i32, i32), done: Done },
    // added for hunt: op1 a held item (read a message, dig with a spade), standing within `r` of `at` first if given
    OpHeld { obj: u16, at: Option<(u8, i32, i32)>, r: i32, done: Done },
    /// wait until `done` (or timeout)
    Wait { done: Done, timeout: u64 },
    // added for haunted
    /// stand within `r` of `at`, then operate locs in order (levers, doors, ladders, searches), each finished by its `done`
    Locs { at: (u8, i32, i32), r: i32, steps: &'static [LocOp] },
    // added for fortress
    /// stand on `at`, op the loc at (x, z), done once we stand on `land` (a quest door / secret wall web walking doesn't
    /// model: the op itself moves us through)
    OpLocLand { loc: u16, op: u8, x: i32, z: i32, at: (u8, i32, i32), land: (i32, i32) },
    // added for fortress
    /// the same through a dialogue: the op opens a chat, `choices` answer it, done on `land` (the banquet door's guard)
    OpLocChoose { loc: u16, op: u8, x: i32, z: i32, at: (u8, i32, i32), choices: &'static [&'static str], land: (i32, i32) },
    // added for elena
    /// op a loc whose script talks (the plague house door: a mourner's chat), answer `choices`, done when the chat closes
    OpLocTalk { loc: u16, op: u8, x: i32, z: i32, at: (u8, i32, i32), choices: &'static [&'static str] },
    // added for fortress
    /// just go there (a pocket's next link is elsewhere in it)
    Travel { at: (u8, i32, i32), r: i32 },
    // added for demon: attack `npc` near `at` until the fight opens a chat (Delrith at 0 hp: the incantation menu), then
    // click through picking `choices`
    Fight { npc: u16, at: (u8, i32, i32), choices: &'static [&'static str] },
    // added for squire
    /// use held `obj` on held `onto`, answer the menu that opens (`choices`), done once we hold `gives` (pot of flour on
    /// a jug of water: "Pastry dough.")
    Combine { obj: u16, onto: u16, choices: &'static [&'static str], gives: u16 },
    // added for waterfall
    /// talk to the nearest `npc` from where we stand, without walking to it: an approach trigger (apnpc) fires at
    /// range, and a script may check our tile (Hudon only hears us from the island's throw zone)
    /// `gets`: the dialogue isn't over until we hold it (a script that closes the chat, mes()es and p_delays before
    /// inv_add would otherwise read as finished, and re-talking cancels it: Golrie's pebble)
    TalkHere { npc: u16, choices: &'static [&'static str], gets: Option<u16> },
    // added for waterfall
    /// take a worn item off (the bank rule then banks it if the quest doesn't keep it)
    Unwield { obj: u16 },
    // added for waterfall
    /// buy from `npc`'s shop (op3 Trade, shop `slot`) until we carry at least `n` of `obj`
    BuyN { npc: u16, at: (u8, i32, i32), obj: u16, slot: usize, n: u32 },
    // added for squire's training (quest::squire::train): drop every one of these objs we hold, nothing else
    DropAll { objs: &'static [u16] },
    // added for demon: free `slots` inventory slots before a step that gives an item. A full pack loses the item: an
    // npc's inv_add drops the overflow under us (Captain Rovin's key, given once), a take times out (the drain key).
    // Lux and Mae Steel looped on Rovin at 28/28 (24 bones + other quests' items, 2026-11-18). Banks, at the nearest
    // bank, what this quest doesn't keep (other quests' items come back through their keep-list fetch), then `also`
    /// (this quest's own items that may go, e.g. Demon Slayer's bones: Traiborn's step withdraws them again)
    MakeRoom { slots: usize, also: &'static [u16] },
    // added for demon: a Talk that isn't over when the chat first closes. Traiborn takes bones one a tick with if_close
    // and p_delay(1) between; Talk's dialogue ended at the first close, the bot walked off and that interrupted his loop
    // after ~11 bones each time (qdemon3). Stay (sending nothing) until `until`, clicking any pages that come up
    TalkUntil { npc: u16, at: (u8, i32, i32), choices: &'static [&'static str], until: Until },
    // added for priestperil: rune essence from Aubury's mine (Rune Mysteries done): his op4 Teleport, the rock until
    // `keep` free slots are left (or the pack is too full), then the exit portal. The RC army's runner plan, as a step
    Essence { keep: usize },
    // added for sheepherder: one diseased sheep of type `npc`. Loose `bones` → take them; the sheep in the pen → feed it
    // the poison (we're inside); else herd the nearest one outside one prod at a time (sheepherder::push_from), going to
    // its `spawns` when none is in view
    Sheep { npc: u16, bones: u16, spawns: &'static [(i32, i32)] },
    // added for mcannon: op a loc whose script may open a choice (answered with `choices`) and prints one of `results`
    // when it's over, often after the chat has closed and a p_delay (a railing or cannon repair that randomly fails).
    // Waits for the result before the next plan: re-opping during the delay would interrupt the script, and counters
    // fed by those messages (World::mcannon_rails) would double up
    OpLocTry { loc: u16, op: u8, at: (u8, i32, i32), choices: &'static [&'static str], results: &'static [&'static str] },
    // added for biohazard: a Talk that ends once we hold `gets`, or on `msg` (an npc that only mes()es "isn't in a fit
    // state to talk" and opens no chat: the Varrock errand boy with nothing for us)
    TalkFor { npc: u16, at: (u8, i32, i32), choices: &'static [&'static str], gets: u16, msg: &'static str },
    // added for biohazard: attack `npc` near `at` until we hold `gets` (a kill whose loot goes straight into the pack:
    // the sick mourner's key, defeat_biohazard_mourner's inv_add)
    KillFor { npc: u16, at: (u8, i32, i32), gets: u16 },
    // added for quest::train: one op on a fishing spot npc of type `ntype` until the pack is full or the spot moves; none
    // in view: to the nearest of its `at` tiles (task::gather's Spot source)
    FishSpot { ntype: u16, at: &'static [(i32, i32)] },
    // added for quest::train: knife on the held `log`s, the make-menu's Make X for the whole load (fleet's fletch recipe)
    Fletch { log: u16 },
    // added for quest::train: light one held `log` with the tinderbox on a free tile of `field` (x0, z0, x1, z1):
    // where we stand unless a fire or loc is there or it refused ("You can't light a fire here."), else the nearest
    // free tile (train::fire_spot)
    Light { log: u16, field: (i32, i32, i32, i32) },
    // added for quest::train: pickpocket the nearest man or woman at Lumbridge (fleet::earn_fare, the Thieves' loop)
    Pickpocket,
    // added for quest::train: one log from train::trees(), one Steel a tree (task::gather's loop and claims:
    // train::chop_actions; role::train_step passes the bot's name and its gather state)
    Chop,
    // added for quest::train: the next obstacle of the Gnome Stronghold agility course from where we stand, the trip
    // there, or the Stronghold gate (train::agility_actions)
    Agility,
    // added for quest::train (Crafting): op `npc` near `at`, whose op opens main interface `main`, then click `button`
    // in it until `done` (the Al Kharid tanner: op3 → tanner 679, "tan all soft" 8686, done when no hide is left)
    NpcButton { npc: u16, op: u8, at: (u8, i32, i32), main: u16, button: u16, done: Done },
    // added for quest::train (Crafting): the needle on the held leather, then the leather menu's "make 10" `button`
    // (train::leather_button), one batch of ≤ 10 per plan
    CraftLeather { button: u16 },
    // added for death
    /// one game of dice with `npc` (Harold, death_guard_equiproom.rs2): talk, "Would you like to gamble?", answer the
    /// count dialog with `bet`, roll when the dice interface asks, continue; done on the payout message
    Dice { npc: u16, at: (u8, i32, i32), bet: u32 },
    // added for death
    /// op1 a held item whose script talks (the IOU: three chatplayer lines, then the combination), clicked through until
    /// `gives` is held
    OpHeldTalk { obj: u16, gives: u16 },
    Done,
}

// added for cook: one link of a `Do::Chain`
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Link {
    /// use `obj` on the loc at `at` (level, x, z)
    UseOnLoc { obj: u16, loc: u16, at: (u8, i32, i32), until: Until },
    /// op `op` on the loc at `at`
    OpLoc { loc: u16, op: u8, at: (u8, i32, i32), until: Until },
    /// talk to the npc near `at` and click through (added for hunt: Luthas before and after the crate)
    Talk { npc: u16, at: (u8, i32, i32), choices: &'static [&'static str] },
    /// op a loc whose answer is a chat (a mesbox, a "take it?" choice), then click it through picking `choices`
    /// (added for murder: the poison places' searches, the flypaper sacks, the silver items' barrels)
    OpLocTalk { loc: u16, op: u8, at: (u8, i32, i32), choices: &'static [&'static str] },
}

// added for cook: what completes a link
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Until { Has(u16), Lacks(u16), Msg(&'static str),
    /// fewer than n of obj held (added for hunt: pack bananas into the crate until one is left)
    CountBelow(u16, u32),
    /// standing within r of (x, z) (added for hunt: through Wydin's storeroom door)
    Near(i32, i32, i32),
    /// lacking obj, or this message arrived (added for hunt: "There's already some rum in here")
    LacksOrMsg(u16, &'static str) }
impl Until {
    fn cond(self) -> Cond { match self { Until::Has(o) => Cond::Has(o), Until::Lacks(o) => Cond::Lacks(o), Until::Msg(m) => Cond::Msg(m), Until::CountBelow(o, n) => Cond::CountBelow(o, n), Until::Near(x, z, r) => Cond::Near(x, z, r), Until::LacksOrMsg(o, m) => Cond::Any(vec![Cond::Lacks(o), Cond::Msg(m)]) } }
}

// added for haunted
/// What finishes a step (a const-friendly `exec::Cond`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Done { Has(u16), Lacks(u16), Msg(&'static str), Near(i32, i32, i32),
    /// a chat opens (a search that talks: `~chatplayer`): `Do::Locs` then clicks it through
    Chat,
    /// this main interface opens (added for hunt: the pirate message scroll, 1136)
    MainIf(u16),
    /// hitpoints back to at least this (quest::survive's gate)
    HpAtLeast(u8),
    /// no npc of this type within r of (x, z): it wandered off (added for squire: Sir Vyvin away from his cupboard)
    NpcGone(u16, i32, i32, i32),
    /// any of these messages (added for prince: the cell door's "You unlock the door" or its refusal while Keli is
    /// near, which used to wait out the whole timeout under the jail guards' hits)
    AnyMsg(&'static [&'static str]),
    /// we hold the first obj, or no longer hold the second (added for murder: comparing a suspect's print with the
    /// unknown one either matches, giving the killer's print, or destroys the suspect's print)
    HasOrLacks(u16, u16),
    /// standing on this level (added for fluffs: a ladder that lands on the same x, z one floor down prints nothing)
    Level(u8),
    /// near this tile, or a chat opens: a door that refuses with a dialog (added for ball: the shed door's "I can hear
    /// someone inside!" box left the use waiting out its whole timeout)
    NearOrChat(i32, i32, i32) }
impl Done {
    pub fn cond(self) -> Cond {
        match self { Done::Has(o) => Cond::Has(o), Done::Lacks(o) => Cond::Lacks(o), Done::Msg(m) => Cond::Msg(m), Done::Near(x, z, r) => Cond::Near(x, z, r), Done::Chat => Cond::ChatOpen, Done::MainIf(i) => Cond::MainIf(i), Done::HpAtLeast(n) => Cond::HpAtLeast(n), Done::NpcGone(t, x, z, r) => Cond::NpcGone(t, x, z, r),
            Done::HasOrLacks(a, b) => Cond::Any(vec![Cond::Has(a), Cond::Lacks(b)]),
            Done::AnyMsg(ms) => Cond::Any(ms.iter().map(|m| Cond::Msg(m)).collect()), Done::Level(l) => Cond::Level(l),
            Done::NearOrChat(x, z, r) => Cond::Any(vec![Cond::Near(x, z, r), Cond::ChatOpen]) }
    }
}

// added for haunted
/// one loc operation of a `Do::Locs` sequence
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocOp { pub loc: u16, pub x: i32, pub z: i32, pub op: u8, pub done: Done }

pub struct Quest {
    /// the quest-list component name (key in quests.json)
    pub id: &'static str,
    /// stage index (quests.json order) + what we carry → the next step
    pub step: fn(usize, &World) -> Do,
}

/// Every quest spec: one file per quest under quest/ (each exports `pub const QUEST: Quest`).
pub mod haunted;
pub mod manor;
pub mod romeojuliet;
pub mod role;
pub mod auto;
pub mod waterfall;
pub mod survive;
pub mod bank;
pub mod cook;
pub mod hetty;
pub mod runemysteries;
pub mod sheep;
pub mod doric;
pub mod priest;
pub mod druid;
pub mod vampire;
pub mod imp;
pub mod hunt;
pub mod prince;
pub mod gobdip;
pub mod squire;
pub mod train;
pub mod sheepherder;
pub mod priestperil;
pub mod demon;
pub mod fortress;
pub mod drunkmonk;
pub mod murder;
pub mod fluffs;
pub mod elena;
pub mod ball;
pub mod mcannon;
pub mod biohazard;
pub mod boxes;
pub mod death;
pub mod troll;
pub const QUESTS: &[Quest] = &[
    romeojuliet::QUEST,
    runemysteries::QUEST,
    cook::QUEST,
    hetty::QUEST,
    sheep::QUEST,
    haunted::QUEST,
    doric::QUEST,
    priest::QUEST,
    druid::QUEST,
    vampire::QUEST,
    imp::QUEST,
    hunt::QUEST,
    prince::QUEST,
    fluffs::QUEST,
    gobdip::QUEST,
    demon::QUEST,
    fortress::QUEST,
    waterfall::QUEST,
    elena::QUEST,
    drunkmonk::QUEST,
    murder::QUEST,
    ball::QUEST,
    mcannon::QUEST,
    squire::QUEST,
    sheepherder::QUEST,
    priestperil::QUEST,
    biohazard::QUEST,
    death::QUEST,
    troll::QUEST,
];
/// the quests.json key of a quest id: "auto:<id>" (quest::auto's compiled runner, which quest::role can put in ORDER)
/// is the same quest as "<id>"
pub fn qkey(id: &str) -> &str { id.strip_prefix("auto:").unwrap_or(id) }

pub fn quest(id: &str) -> Option<&'static Quest> {
    // "auto:<id>": the generic runner on the compiled graph (quest::auto), beside any hand spec of the same quest
    if let Some(a) = id.strip_prefix("auto:") { return auto::quest(a); }
    QUESTS.iter().find(|q| q.id == id)
}

/// What this bot still lacks to take this quest at all (stat levels and the items those levels would make), or None.
/// quest::role skips such a quest without marking it stuck, and takes it once the bot qualifies (added for squire).
pub fn missing(id: &str, w: &World) -> Option<String> {
    match id {
        "squire" => squire::missing(w),
        // only the picked Steels (death::PICKED: the law talisman, backlog item 6); quest::role treats the rest as done
        "death" => None,
        "troll" => troll::missing(w),
        "biohazard" => biohazard::missing(w),
        "ball" => ball::missing(w),
        id if train::reqs(id).is_some() => train::missing(id, w),
        // stage 9's fifty essence come from Aubury's mine, whose teleport needs Rune Mysteries
        "priestperil" => match db().and_then(|d| d.quests.get("runemysteries")).and_then(|q| qstate(w, q.com)) {
            Some(QState::Done) => None,
            _ => Some("Rune Mysteries (Aubury's essence mine)".into()),
        },
        // Trufitus starts it only after Druidic Ritual (`%druidquest = ^druid_complete`), whose 250 herblore xp is also
        // the level 3 that identifying the five herbs needs (herbs.obj identified_herb_level)
        "auto:junglepotion" => match db().and_then(|d| d.quests.get("druid")).and_then(|q| qstate(w, q.com)) {
            Some(QState::Done) => None,
            _ => Some("Druidic Ritual (herblore 3)".into()),
        },
        _ => None,
    }
}

/// Every quest in the Steels' rotation as this bot's quest list shows it, for the status JSON (rcarmy.json `quests`):
/// "done", "started", "todo", "needs: …" (quest::missing / eligible), or "?" until the server sent the colour.
pub fn status(w: &World) -> Vec<(&'static str, String)> {
    let Some(d) = db() else { return vec![] };
    role::ORDER.iter().map(|&id| {
        let st = d.quests.get(qkey(id)).and_then(|q| qstate(w, q.com));
        let s = match st {
            Some(QState::Done) => "done".to_string(),
            None => "?".to_string(),
            Some(s) => match missing(id, w) {
                Some(m) => format!("needs: {m}"),
                None if !eligible(id, w) => "needs: requirements (eligible)".to_string(),
                None => if s == QState::InProgress { "started".into() } else { "todo".into() },
            },
        };
        (id, s)
    }).collect()
}

/// shop npc → when an exec Shop last failed "out of stock" (Bob's 5 bronze pickaxes against 20 training Steels)
static SHOP_OUT: std::sync::LazyLock<parking_lot::Mutex<HashMap<u16, std::time::Instant>>> = std::sync::LazyLock::new(Default::default);
const SHOP_OUT_FOR: std::time::Duration = std::time::Duration::from_secs(3 * 60);
/// note an executor failure "shop at npc N: out of stock"
pub fn note_failure(why: &str) {
    if let Some(n) = why.strip_prefix("shop at npc ").and_then(|r| r.strip_suffix(": out of stock")).and_then(|n| n.parse::<u16>().ok()) {
        SHOP_OUT.lock().insert(n, std::time::Instant::now());
    }
}
/// this shop ran out within SHOP_OUT_FOR (restocks are slow: skip it meanwhile)
pub fn shop_out(npc: u16) -> bool { SHOP_OUT.lock().get(&npc).is_some_and(|t| t.elapsed() < SHOP_OUT_FOR) }
/// A shop restocks one of each item every INV_STOCKRATE ticks (100 ticks = 60 s, engine World.ts, aligned to the world
/// tick): one sold out within this long is waited out at the counter, not re-bought into the repeat guard. Wydin keeps 1
/// chocolate bar; with Tia Turner buying it first, Mira Tanner tried 6 times in seconds and gave Plague City up (2026-11-20)
pub const RESTOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(62);
/// this shop ran out within RESTOCK_WAIT: wait for the restock
pub fn restocking(npc: u16) -> bool { SHOP_OUT.lock().get(&npc).is_some_and(|t| t.elapsed() < RESTOCK_WAIT) }

/// tests that read or write SHOP_OUT (Bob's stock) hold this: marking Bob empty raced squire's
/// steel_trains_toward_the_quest, which then saw "Cooking" instead of the pickaxe buy (1 run in 5)
#[cfg(test)]
pub(crate) static SHOP_OUT_TEST: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

#[cfg(test)]
mod room_tests {
    /// Kit Steel's pack at Prince Ali stage 5: a full pack banks its most numerous spare to withdraw the key
    #[test]
    fn full_pack_makes_room_for_a_withdraw() {
        let mut w = crate::world::World::default();
        w.inv.slots = vec![None; 28];
        let mut i = 0;
        for (o, n) in [(2142u16, 9), (288, 8), (1951, 6), (1265, 4), (crate::ids::COINS, 1)] {
            for _ in 0..n { if i < 28 { w.inv.slots[i] = Some((o, 1)); i += 1; } }
        }
        assert_eq!(w.free_slots(), 0);
        assert_eq!(super::room_for_withdraw(&w, super::prince::KEY), Some(2142), "the 9 cooked meat");
        // all singletons: nothing obviously spare
        let mut w1 = crate::world::World::default();
        w1.inv.slots = (0..28u16).map(|k| Some((1000 + k, 1))).collect();
        assert_eq!(super::room_for_withdraw(&w1, super::prince::KEY), None);
    }
}

#[cfg(test)]
mod shop_out_tests {
    /// an empty Bob: training skips Mining for Cooking (no pickaxe to buy), and the bars wait for the Mining
    #[test]
    fn empty_pickaxe_shop_moves_training_on() {
        let _g = super::SHOP_OUT_TEST.lock();
        struct Restock;
        impl Drop for Restock { fn drop(&mut self) { super::SHOP_OUT.lock().remove(&519); } }
        let _r = Restock;
        use crate::world::World;
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.bank_seen = true;
        let lvl = |l: u8| (0..14_000_000u32).step_by(25).find(|x| crate::world::level_for_xp(*x) >= l).unwrap_or(0);
        for (s, l) in [(crate::ids::STAT_MINING, 2u8), (7, 4), (3, 35)] { w.stats.insert(s, (lvl(l), l)); }
        assert!(matches!(super::squire::train(&w, 0), Some((_, super::Do::Buy { .. }))));
        super::note_failure("shop at npc 519: out of stock");
        assert!(super::shop_out(519) && !super::shop_out(520));
        let (l, _) = super::squire::train(&w, 0).expect("cooking instead");
        assert!(l.contains("Cooking"), "{l}");
        w.stats.insert(7, (lvl(10), 10));
        assert_eq!(super::squire::wants(&w), None, "no bars while Mining is short");
    }
}

/// What the bot can train itself toward this quest's requirements (`missing`), as (label, step); None: nothing.
pub fn train(id: &str, w: &World, seed: usize) -> Option<(String, Do)> {
    match id {
        "squire" if missing(id, w).is_some() => squire::train(w, seed),
        _ => train::train(id, w, seed),
    }
}

/// Items this quest's requirements still lack that the fleet supplies (obj, how many more), once the bot trained what
/// it can itself (`train` has nothing). quest::role collects them at the fleet's desk.
/// The items a quest's next steps take that another bot can make, as (obj, count still lacking): the quest-supply path
/// (crate::questsupply) trades them to the Steel, and the spec gathers them itself only as the fallback. Empty: none now.
thread_local! {
    /// the coins the last Plan::NeedCoins was short of (a WithdrawN's count; 0: the treasury's default, quest::role::QUEST_COINS)
    pub static NEED_COINS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

pub fn needs(id: &str, w: &World) -> Vec<(u16, u32)> {
    match id { "death" => death::needs(w), _ => vec![] }
}

pub fn wants(id: &str, w: &World) -> Option<(u16, u32)> {
    match id { "squire" if missing(id, w).is_some() => squire::wants(w), _ => None }
}

// ---------- the planner ----------

/// One bot's run of one quest. Only `read_req` matters between thinks; everything else is re-derived.
pub struct Run { pub quest: &'static Quest, read_req: Option<u64>, pub stage: Option<usize>, pub last: Option<Do>,
    /// TEST WORLDS ONLY: travel by `::tele` (staff level ≥ 2) instead of walking
    pub teleport: bool,
    /// a shop said "You don't have enough coins." (message seq, coins we held): not enough until we hold more
    broke: Option<(u64, u32)>,
    /// the message seq when the journal was last read (Sheep Herder's herding skips re-reads until a sheep jumps)
    read_at: u64,
    /// the sheep being herded (npc nid): each colour has three copies a few tiles apart, and pushing whichever was
    /// nearest each think pushed each one once while all wandered back to their spawn (qsh5, 79 prods, 2026-11-19)
    herd: Option<u16>,
    /// the last prod planned: (sheep nid, its tile, the tile the push sends it to). Found on the same tile next think:
    /// the push didn't move it (another Steel or npc on the target tile, which blocks a sheep), so that target is
    /// avoided for a while (`herd_block`) instead of re-prodding the same way 6 times into a STUCK (Lux, Wyn Steel
    /// "op1 npc #6019: gone or timed out", 2026-11-22)
    pushed: Option<(u16, (i32, i32), (i32, i32))>,
    herd_block: Vec<((i32, i32), std::time::Instant)>,
    /// OpLocAny's chosen spot, kept while it still gives (the time rotation flipped between two equally near trees every
    /// 6 s and Lux Steel walked 2 tiles back and forth for 21 min on Karamja, 2026-11-22)
    any_at: Option<(i32, i32)>,
    /// consecutive Talk waits at an unreachable npc: ((npc, spawn), count) (see `talk_wait_step`)
    talk_waits: Option<((u16, (u8, i32, i32)), u32)>,
    /// when the food fetch (survive::supply) began, and whether it was given up (`food_cap`)
    food_since: Option<std::time::Instant>,
    food_waived: bool,
    /// the last step came from the low-hp gate (survive::gate): its food withdraw is the gate's, not the supply's
    pub gated: bool,
    /// the bank gave no food for a fight stage (`food_stall`): fetch it from the cows instead
    food_nobank: bool,
    /// the food withdraw last planned: (obj, held then, times planned with no gain); see `food_stall`
    food_try: Option<(u16, u32, u32)>,
    /// one-off lines for the army log (role.rs prints them with the bot's name)
    pub notes: Vec<String> }
/// The survival need (survive::need) of a quest stage, as this bot stands.
pub fn stage_need(id: &str, stage: usize, w: &World) -> Option<survive::Need> {
    survive::need(id, stage)
        // The Knight's Sword's food is for the ice dungeon: once the blurite (or the sword) is in hand it's done with
        // (qks1 walked back to the cows holding the finished sword for want of a 10th piece, 2026-11-18)
        .filter(|_| !(id == "squire" && (w.has(squire::BLURITE) || w.has(squire::SWORD))))
}
/// The food a stage's ration (or `at_least` pieces: the trip's risk budget, role.rs PATH_FOOD) still lacks, for the food
/// desks (questsupply FOOD): only where survive::supply would fetch it from the bank or the cows (not in a pocket, not with
/// raw meat to cook, and only what fits).
pub fn food_short(id: &str, stage: Option<usize>, at_least: u32, w: &World) -> u32 {
    let need = stage.and_then(|st| stage_need(id, st, w));
    let want = need.as_ref().map_or(0, |n| n.food).max(at_least);
    if want == 0 { return 0; }
    let n = survive::Need { food: want, safe: need.as_ref().map_or((0, 0, 0), |n| n.safe), pocket: need.as_ref().map_or(|_| false, |n| n.pocket) };
    match survive::supply(w, &n) {
        Some(Do::WithdrawN { .. }) | Some(Do::Kill { .. }) => want.saturating_sub(survive::food_count(w)).min(w.free_slots() as u32),
        _ => 0,
    }
}
/// How long one quest may spend fetching food before it goes on with what it carries (the low-hp gate still eats,
/// rests and banks): the cows can be unreachable, and the stage timer (45 min) is too long to lose to that.
pub const FOOD_CAP: std::time::Duration = std::time::Duration::from_secs(12 * 60);
/// Track the food fetch: true = fetch it (go on supplying), false = given up (cap reached; stays waived for the run).
pub fn food_cap(since: &mut Option<std::time::Instant>, waived: &mut bool, fetching: bool, now: std::time::Instant) -> bool {
    if *waived { return false; }
    if !fetching { *since = None; return true; }
    let t0 = *since.get_or_insert(now);
    if now.duration_since(t0) >= FOOD_CAP { *waived = true; return false; }
    true
}
/// A food withdraw planned again with nothing gained (the bank op ended empty: Ora Steel, ball 3, "WithdrawN 2142 planned 13
/// times in a row", 2026-11-23): true on the third plan, which gives the fetch up (`food_waived`) instead of looping.
pub fn food_stall(try_: &mut Option<(u16, u32, u32)>, fetch: Option<&Do>, held: impl Fn(u16) -> u32) -> bool {
    let Some(Do::WithdrawN { obj, .. }) = fetch else { *try_ = None; return false };
    let h = held(*obj);
    let k = match *try_ { Some((o, hh, k)) if o == *obj && hh == h => k + 1, _ => 1 };
    *try_ = Some((*obj, h, k));
    k > 2
}
/// What a Talk does at the k-th consecutive wait while standing on a reach tile of an npc it still can't reach
#[derive(Debug, PartialEq)]
pub enum TalkWait { Wait, Spawn, Offset, Stuck }
pub fn talk_wait_step(k: u32) -> TalkWait {
    match k { 0..=5 => TalkWait::Wait, 6..=8 => TalkWait::Spawn, 9..=11 => TalkWait::Offset, _ => TalkWait::Stuck }
}
impl Run {
    /// count one more consecutive wait for this (npc, spawn); a different key restarts at 0. Returns the count before it.
    fn talk_wait_count(&mut self, key: (u16, (u8, i32, i32))) -> u32 {
        let k = match self.talk_waits { Some((kk, n)) if kk == key => n, _ => 0 };
        self.talk_waits = Some((key, k + 1)); k
    }
}
impl Run { pub fn new(quest: &'static Quest) -> Self { Run { quest, food_try: None, food_since: None, food_waived: false, gated: false, food_nobank: false, read_req: None, stage: None, last: None, teleport: false, broke: None, read_at: 0, herd: None, pushed: None, herd_block: vec![], any_at: None, talk_waits: None, notes: vec![] } } }

/// What one `obj` costs at a quest shop, at most: the obj config's `cost` (content scripts/**/*.obj) times the shop's
/// buy multiplier (calc_shop_value: shopbuy - haggle*stock, per mille; 1.3 covers the general stores and a short
/// stock), plus 1. Unlisted objs: 1 coin; the shop's own "You don't have enough coins." catches the rest.
pub fn shop_price(obj: u16) -> u32 {
    let cost = match obj {
        1925 | 1013 | 1005 => 2,            // bucket, pink skirt, white apron
        1935 | 1265 => 1,                   // jug, bronze pickaxe
        1735 | 2347 => 1,                   // shears, hammer
        1951 | 221 => 3,                    // redberries, eye of newt
        1933 => 10,                         // pot of flour
        1139 => 24,                         // bronze med helm (Peksa)
        1101 => 210,                        // iron chainbody (Wayne)
        431 => 30,                          // karamja rum (Zambo)
        554..=566 => 4,                     // elemental runes (Betty)
        175 => 333,                         // antipoison(3) (Jiminua: 288 × 1.5)
        _ => 0,
    };
    cost * 13 / 10 + 1
}

/// Coins for `n` more of `obj` before a shop trip: Tam and Sol Steel stood at Peksa's with "You don't have enough
/// coins." x4 until the shop timed out, six times (fortress, 2026-11-18). Short: the bank if it covers it, else the
/// treasury (Plan::NeedCoins). After the shop's own refusal, "enough" means more coins than we held then.
fn coins_for(run: &mut Run, w: &World, rt: &HashMap<String, Route>, title: &str, obj: u16, n: u32) -> Option<Plan> {
    let coins = w.inv.count(crate::ids::COINS);
    if let Some(&(seq, _)) = w.recent.iter().rev().find(|(_, m)| m.contains("You don't have enough coins")) {
        if run.broke.is_none_or(|(s, _)| seq > s) { run.broke = Some((seq, coins)); }
    }
    let mut need = shop_price(obj) * n.max(1);
    match run.broke {
        Some((_, held)) if coins <= held => need = need.max(held + 1),
        // answered: keep the message's seq (it stays in w.recent), held 0 asks nothing more of the price
        Some((s, _)) => run.broke = Some((s, 0)),
        None => {}
    }
    if coins >= need { return None; }
    if !run.teleport { if let Some(v) = room_trip(w, crate::ids::COINS) { return Some(Plan::Act(v)); } }
    // an unseen bank (after a login) is looked in first: Action::Bank fails at once when it has none, and then it's seen
    if !w.bank_seen || w.bank.count(crate::ids::COINS) >= need - coins {
        let booth = bank::nearest(w);
        let Some(mut v) = to_booth(run, w, rt, booth) else { return Some(Plan::Stuck(format!("{}: no way to the bank for coins", title))) };
        v.push(Action::Bank { booth, obj: crate::ids::COINS, until: Cond::AtLeast(crate::ids::COINS, need), timeout: 60 });
        return Some(Plan::Act(v));
    }
    Some(Plan::NeedCoins)
}

#[derive(Debug)]
pub enum Plan { Act(Vec<Action>), Wait, Done, Stuck(String),
    /// a coin step with no coins in the bank: the caller gets them from the treasury (quest::role, fleet's coin desk)
    NeedCoins }

/// Next actions for this quest. Call when the executor is idle.
pub fn plan(run: &mut Run, w: &World, rt: &HashMap<String, Route>) -> Plan {
    let Some(db) = db() else { return Plan::Stuck("no bots/data/quests.json".into()) };
    let Some(q) = db.quests.get(run.quest.id) else { return Plan::Stuck(format!("{} not in quests.json", run.quest.id)) };
    let stage = match qstate(w, q.com) {
        Some(QState::Done) => { run.stage = Some(q.stages.len().saturating_sub(1)); return Plan::Done; }
        Some(QState::NotStarted) => 0,
        // no colour: the quest list is only sent at login and on a change, so a hot-reloaded World (or one from a
        // binary that predates IF_SETCOLOUR parsing) has none. The journal answers for every state.
        // added for sheepherder: herding outside the pen is one prod a think, and the journal only changes once the
        // sheep jumps the gate (its message). Re-reading it before every prod (1-4 s each) let the sheep wander back
        // towards its spawn between prods (qsh2, 2026-11-19)
        Some(QState::InProgress) | None if matches!(run.last, Some(Do::Sheep { .. })) && run.read_req.is_none()
            && run.stage.is_some() && w.pos().is_some_and(|p| !sheepherder::in_pen(p.0, p.1))
            && !w.msg_since(run.read_at, "jumps over the gate") => run.stage.unwrap(),
        Some(QState::InProgress) | None => {
            let qj = *db.journal_coms.first().unwrap_or(&0);
            match run.read_req {
                Some(f) if w.text_frame.get(&qj).is_some_and(|t| *t > f) => {
                    run.read_req = None;
                    run.read_at = w.msg_seq;
                    match stage_of(q, &journal_text(w, db)) {
                        // done = the journal says so; a stage that merely *contains* the complete lines isn't enough
                        // (priest's journal merges "obtained the skull" with them: Done on picking up the skull)
                        Some(s) if journal_text(w, db).contains("quest complete") => { run.stage = Some(s); return Plan::Done; }
                        Some(s) => s,
                        None => return Plan::Stuck(format!("{}: journal matches no stage: {:?}", q.title, journal_text(w, db))),
                    }
                }
                // (re-)open the journal: the next think reads it
                _ => {
                    run.read_req = Some(w.frames);
                    return Plan::Act(vec![Action::Button { com: q.com, until: Cond::TextAfter(qj, w.frames), timeout: 15 }]);
                }
            }
        }
    };
    run.stage = Some(stage);
    // survival (quest::survive): a stage that tanks monsters gets its food first
    let surv = stage_need(run.quest.id, stage, w);
    auto::set_current(run.quest.id);
    // the food fetch is capped (`food_cap`): Ada Steel spent 45 min at the cows ("I can't reach that!"), ball 3, 2026-11-22
    let fight = survive::fight_stage(run.quest.id, stage);
    let fetch = surv.as_ref().and_then(|n| survive::supply_with(w, n, run.food_nobank));
    if food_stall(&mut run.food_try, fetch.as_ref(), |o| w.inv.count(o)) { if fight { run.food_nobank = true } else { run.food_waived = true } }
    // (a fight stage never waives its food: the fetch goes on, from the cows once the bank came up empty)
    let fetch = if fight { fetch } else { food_cap(&mut run.food_since, &mut run.food_waived, fetch.is_some(), std::time::Instant::now()).then_some(fetch).flatten() };
    let d = match fetch { Some(s) => s, None => (run.quest.step)(stage, w) };
    // added for pen-exit: sheepherder ends inside its pen (a pocket webwalk can't leave: "no path", 184 tiles searched, Wyn
    // Steel 2026-11-21). Any other quest first walks out through the gate, which needs the suit worn.
    let in_pen = run.quest.id != "sheepherder" && w.pos().is_some_and(|p| p.2 == 0 && sheepherder::in_pen(p.0, p.1));
    let d = if in_pen {
        let suit = [sheepherder::JACKET, sheepherder::TROUSERS];
        match suit.iter().find(|o| w.worn.count(**o) == 0 && w.has(**o)) {
            Some(o) => Do::Wear { obj: *o },
            None => Do::OpLocLand { loc: sheepherder::GATE, op: 1, x: sheepherder::GATE_XZ.0, z: sheepherder::GATE_XZ.1,
                at: sheepherder::INSIDE_GATE, land: sheepherder::GATE_XZ },
        }
    } else { d };
    // low hp: no fight (or, on a stage that tanks, no step at all) until we've eaten, banked food, or rested back up
    // (Ula Steel walked from a flee into the cows' fight at 2 hp with no food, Waterfall 2026-11-18)
    // waterfall's keep list depends on the stage (Glarial's tomb refuses runes; the pillars need them)
    let base = if run.quest.id == "waterfall" { waterfall::keep_for(stage, w) } else { keep_items(run.quest.id) };
    // Demon Slayer's bones are for Traiborn (stage 2) only: at stage 0 a pack of 28 bones left no slot for Aris's coin
    // (Ivo Steel "no free slot for coins", 2026-11-18)
    let demon_keep: Vec<u16>;
    let base: &[u16] = if run.quest.id == "demon" && stage != 2 {
        demon_keep = base.iter().copied().filter(|o| *o != demon::BONES).collect();
        &demon_keep
    } else { base };
    let gated = survive::gate(w, &d, surv.as_ref(), base);
    let healing = gated.is_some();
    run.gated = healing;
    let d = gated.unwrap_or(d);
    run.last = Some(d.clone());
    // food is kept on every quest: the low-hp gate (survive::gate) eats it or banks for it before any fight
    // + the items of every other quest this bot has started (yellow in its quest list): a Steel moves between quests
    // (STUCK → next, the retry after 30 min), and banking a started quest's items cost a relog loop each time: Prince
    // Ali's key and disguise, Rune Mysteries' package (the NPCs don't hand them out again while the bank has them;
    // Ada, Bo, Ned, Ora Steel livelocked 10× each, 2026-11-18). The current quest's own list stays stage-specific.
    // (none on the way into Glarial's tomb: it refuses weapons, armour, runes, pickaxes… carried or worn)
    let exclusive = run.quest.id == "waterfall" && waterfall::tomb_entry(stage, w);
    let started: Vec<u16> = role::ORDER.iter()
        .filter(|_| !exclusive)
        .filter(|id| **id != run.quest.id)
        .filter(|id| db.quests.get(qkey(id)).and_then(|q| qstate(w, q.com)) == Some(QState::InProgress))
        .flat_map(|id| keep_items(id).iter().copied())
        // only the few-of-a-kind ones (a key, a package, a disguise): bulk that's easy to gather again goes to the bank.
        // Demon Slayer's 25 bones rode along through every other quest and filled the pack: Lux "shop: no inventory
        // space", Ivo "no free slot for coins" (28 bones), 2026-11-18. Demon Slayer re-withdraws banked bones itself.
        .filter(|o| w.inv.count(*o) <= 2)
        .collect();
    let pen_suit: &[u16] = if in_pen { &[sheepherder::JACKET, sheepherder::TROUSERS] } else { &[] };
    let keep: Vec<u16> = base.iter().copied().chain(survive::keep()).chain(started).chain(pen_suit.iter().copied()).collect();
    let mut extra = vec![];
    for (obj, _) in w.inv.slots.iter().flatten() {
        // random-event objects can't be banked (the events code opens / uses them): a strange box from an event left
        // qgob2 depositing it forever one talk short of Goblin Diplomacy's end (2026-11-18)
        if NO_BANK.contains(obj) { continue; }
        // coins stay with us: boat fares and purchases come up in any quest, and banking them made a Steel's next trip
        // "no path" (web walking plans a boat only when we can pay it; Ned, Lux Steel, Pirate's Treasure, 2026-11-18)
        if *obj == crate::ids::COINS { continue; }
        if !keep.contains(obj) && !extra.contains(obj) { extra.push(*obj); }
    }
    // food only rides along where the stage needs it: 8–10 cooked meat on every quest filled Gus's, Kit's and Tam's packs
    // in Prince Ali ("shop: no inventory space", a clay rock timing out at 28/28, 2026-11-18). Over 3 pieces on a stage
    // with no survival need: bank them (the low-hp gate fetches food from the bank before a fight). Never the quest's
    // own items (Witch's Potion's cooked meat).
    // (not while the low-hp gate is getting hp back: it withdraws food, and banking it again would loop)
    // (above PATH_FOOD, not 3: the role fetches PATH_FOOD pieces for a trip the risk budget refused, and banking them
    // here before the trip would loop fetch → bank → no path)
    if surv.is_none() && !healing && survive::food_count(w) > role::PATH_FOOD {
        for (o, _) in survive::FOOD {
            if w.has(*o) && !base.contains(o) && !extra.contains(o) { extra.push(*o); }
        }
    }
    // no bank trips from inside a pocket with no walking way out (Hudon's island, the rock, the ledge, the waterfall
    // dungeon, Golrie's room, Glarial's tomb): Sol Steel on the island tried to fetch a banked quest item from Draynor,
    // "no path" ×6 → STUCK (2026-11-18). The quest's own steps leave the pocket; the bank waits till then
    // + Prince Ali's cell (its door opens only from inside, prince::cell_out): after the rescue qbeer1 tried to bank food
    // from there, "no path … (18 tiles searched)" (2026-11-19)
    // + the Witch's House, its cellar, garden and shed (behind quest-locked doors; ball::escape is the way out)
    // + Priest in Peril's temple, cell and mausoleum rooms (quest doors and gates web walking can't pass)
    let pocket = waterfall::in_pocket(w) || prince::in_cell(w) || elena::in_pocket(w) || ball::in_property(w) || priestperil::in_pocket(w) || biohazard::in_pocket(w)
        || death::in_pocket(w) || troll::in_pocket(w);
    // worthless leftovers of the food supply (survive's cows and range) are dropped, not banked: a burnt piece sent qks1
    // from the Rimmington range to the Draynor bank and back on every batch (2026-11-18)
    const DROP: &[u16] = &[2146 /* burnt meat */, 1739 /* cowhide */, 526 /* bones */];
    if extra.iter().any(|o| DROP.contains(o)) {
        let mut keep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !(DROP.contains(o) && extra.contains(o))).collect();
        keep.sort(); keep.dedup();
        return Plan::Act(vec![Action::Drop { keep }]);
    }
    if !extra.is_empty() && !pocket {
        let booth = bank::nearest(w);
        // junk is no reason to cross White Wolf Mountain: the exec guard refuses a fragile bot's walk, the plan repeats, and Wyn Steel
        // stood at Burthorpe 77 min (the troll quest, 2026-12-01). Carry it until the quest's own steps take us across.
        if bank_across_mountain(w, booth) {
            return act(run, w, rt, &q.title, d);
        }
        let Some(mut v) = to_booth(run, w, rt, booth) else {
            return Plan::Stuck(format!("{}: no way to bank extra quest junk", q.title));
        };
        let ops = extra.into_iter().map(BankOp::DepositAll).collect::<Vec<_>>();
        v.push(Action::BankOps { booth, ops, timeout: 90 });
        return Plan::Act(v);
    }
    // and the other way: this quest's own items that another quest's bank-first rule banked (a Steel STUCK here does
    // the next quest, which banks them; back here it walked to Prince Ali's cell with the key in the bank: "use 2418:
    // not in inventory", Kit Steel ×2, 2026-11-18). Coins and food have their own rules; worn items aren't banked.
    if w.bank_seen && w.free_slots() > 2 && !pocket {
        let food: Vec<u16> = survive::keep().collect();
        let by_spec = fetched_by_spec(run.quest.id);
        if let Some(o) = base.iter().copied().filter(|o| *o != crate::ids::COINS && !food.contains(o) && !by_spec.contains(o))
            .find(|o| !w.has(*o) && w.worn.count(*o) == 0 && w.bank.count(*o) > 0)
        {
            return act(run, w, rt, &q.title, Do::Withdraw { obj: o, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR });
        }
    }
    act(run, w, rt, &q.title, d)
}

/// A pocket's way out (a `Do` from a quest's own `escape`/`leave`) as executor actions, for quest::role to run whatever
/// quest the bot is on. The one conversion every per-quest `escape_actions` uses: web-walk to the step's stand tile
/// `at` first (unless already within `r`), then the op. Dropping `at` and sending the bare op left the server to path
/// to the loc, and it can't from the wrong side of another door: Zed Steel on the Witch's House porch, "I can't reach
/// that!" and "op1 loc 2861 timed out" ×19 with two relogs (2026-11-22); Ula Steel at Baxtorian's door (2026-11-20).
/// None for a `Do` that isn't a loc/travel step (the caller's quest escape has no such way out).
pub fn escape_plan(w: &World, d: Do) -> Option<Vec<Action>> {
    use crate::webwalk::render::Goal;
    // A walk the server's own move click makes (the exact port, doors shut) is a WalkTo: the pockets' insides aren't
    // in web walking, and a short in-room leg needs no trip. Anything else (a door between, as on the
    // Witch's House porch; another level) is a web-walking trip.
    let to = |at: (u8, i32, i32), r: i32| -> Vec<Action> {
        let Some((px, pz, pl)) = w.pos() else { return vec![Action::Travel(Goal::near(at.0, at.1, at.2, r))] };
        if pl == at.0 && w.dist(at.1, at.2) <= r { return vec![]; }
        if pl == at.0 {
            if let Some(g) = crate::webwalk::graph() {
                let path = crate::webwalk::pathfinder::PathFinder::new().move_click(&g.map, pl, (px, pz), (at.1, at.2));
                if path.last() == Some(&(at.1, at.2)) { return vec![Action::WalkTo(at.1, at.2)]; }
            }
        }
        vec![Action::Travel(Goal::near(at.0, at.1, at.2, r))]
    };
    let mut v;
    match d {
        Do::Travel { at, r } => return Some(vec![Action::Travel(Goal::near(at.0, at.1, at.2, r))]),
        Do::OpLocLand { loc, op, x, z, at, land } => {
            v = to(at, 0);
            v.push(Action::OpLoc { op, id: loc, x, z, until: Cond::Near(land.0, land.1, 0), timeout: 30, resend: 10 });
        }
        Do::OpLocChoose { loc, op, x, z, at, choices, land } => {
            v = to(at, 0);
            v.push(Action::OpLoc { op, id: loc, x, z, until: Cond::Any(vec![Cond::ChatOpen, Cond::Near(land.0, land.1, 0)]), timeout: 30, resend: 10 });
            v.push(Action::Dialog { choices: choices.to_vec(), until: Cond::Near(land.0, land.1, 0), timeout: 60 });
        }
        // `at` is the loc's own tile here: its reach from the map data (as go_loc), else the bare op
        Do::OpLocOnce { loc, op, at, timeout } => {
            v = vec![];
            if let (Some(g), Some((px, pz, pl))) = (crate::webwalk::graph(), w.pos()) {
                if let Some(goal) = g.loc_goal(loc, at.0, at.1, at.2) {
                    if !goal.reached(g, pl, px, pz) { v.push(Action::Travel(goal)); }
                }
            }
            v.push(Action::OpLocOnce { op, id: loc, x: at.1, z: at.2, timeout });
        }
        Do::UseOnLocAt { obj, loc, x, z, at, r, done } => {
            v = to(at, r);
            v.push(Action::UseOnLoc { id: loc, x, z, obj, until: done.cond(), timeout: 30 });
        }
        Do::Locs { at, r, steps } => {
            v = to(at, r);
            v.extend(steps.iter().map(|s| Action::OpLoc { op: s.op, id: s.loc, x: s.x, z: s.z, until: s.done.cond(), timeout: 30, resend: 10 }));
        }
        _ => return None,
    }
    Some(v)
}

/// One step's actions (the second half of `plan`, after the stage and the bank-first rule): also used directly by
/// quest::role for chores outside a quest (earning the Karamja fare). `title` names the quest in Stuck reasons.
pub fn act(run: &mut Run, w: &World, rt: &HashMap<String, Route>, title: &str, d: Do) -> Plan {
    match d {
        Do::Done => Plan::Done,
        Do::TalkUntil { npc, at, choices, until } => {
            match act(run, w, rt, title, Do::Talk { npc, at, choices }) {
                Plan::Act(mut v) => {
                    if let Some(Action::Dialog { until: u, .. }) = v.last_mut() { *u = until.cond(); }
                    Plan::Act(v)
                }
                p => p,
            }
        }
        Do::TalkFor { npc, at, choices, gets, msg } => {
            let seq = w.msg_seq;
            let end = Cond::Any(vec![Cond::Has(gets), Cond::MsgAfter(seq, msg)]);
            match act(run, w, rt, title, Do::Talk { npc, at, choices }) {
                Plan::Act(mut v) => {
                    for a in v.iter_mut() {
                        match a {
                            Action::OpNpc { until, .. } => *until = Cond::Any(vec![Cond::ChatOpen, end.clone()]),
                            Action::Dialog { until, .. } => *until = end.clone(),
                            _ => {}
                        }
                    }
                    Plan::Act(v)
                }
                p => p,
            }
        }
        Do::KillFor { npc, at, gets } => {
            let Some(mut v) = go(run, w, rt, at, 2) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            // fighting back an attacker already (auto-retaliate): wait for the loot instead of clicking another npc
            if v.is_empty() && w.hurt_recently(6) { return Plan::Act(vec![Action::Wait { until: Cond::Has(gets), timeout: 8 }]); }
            v.push(Action::OpNpc { op: 2, ntype: npc, until: Cond::Has(gets), timeout: 90 });
            Plan::Act(v)
        }
        Do::Sheep { npc, bones, spawns } => {
            let lvl = w.pos().map(|p| p.2).unwrap_or(0);
            if let Some((x, z, _, _)) = w.nearest_obj(&[bones]).filter(|(x, z, _, _)| w.dist(*x, *z) <= KILL_LOOT_R) {
                return Plan::Act(take(run, w, (lvl, x, z), bones));
            }
            let Some((mx, mz, _)) = w.pos() else { return Plan::Wait };
            let ours = w.npcs.list.iter().filter(|n| n.ntype == npc);
            if sheepherder::in_pen(mx, mz) {
                if !ours.clone().any(|n| sheepherder::in_pen(n.x, n.z)) { return Plan::Act(vec![Action::Wait { until: Cond::ObjNear(bones, KILL_LOOT_R), timeout: 3 }]); }
                return Plan::Act(vec![Action::UseOnNpc { ntype: npc, obj: sheepherder::FEED, until: Cond::ObjNear(bones, KILL_LOOT_R), timeout: 20 }]);
            }
            // the sheep we were pushing vanished: it jumped the gate (deleted, re-added in the pen). Wait for the jump's
            // message (the journal then changes) instead of walking back to the spawn for another copy (qsh6, twice)
            if let Some(h) = run.herd {
                if !w.npcs.list.iter().any(|n| n.nid == h) {
                    run.herd = None;
                    return Plan::Act(vec![Action::Wait { until: Cond::Msg("jumps over the gate"), timeout: 3 }]);
                }
            }
            // the last prod left the sheep where it was: its target tile is taken (a player or npc there blocks a sheep;
            // we see npcs, not other players), so push around it for 30 s
            if let Some((nid, st, tg)) = run.pushed.take() {
                if w.npcs.list.iter().any(|n| n.nid == nid && (n.x, n.z) == st) {
                    run.notes.push(format!("sheep #{nid} didn't move from {},{} towards {},{} (we stood at {mx},{mz}): avoiding that tile", st.0, st.1, tg.0, tg.1));
                    run.herd_block.push((tg, std::time::Instant::now()));
                }
            }
            run.herd_block.retain(|(_, t)| t.elapsed() < std::time::Duration::from_secs(30));
            let taken: Vec<(i32, i32)> = run.herd_block.iter().map(|(p, _)| *p)
                .chain(w.npcs.list.iter().filter(|n| n.ntype != npc).map(|n| (n.x, n.z))).collect();
            let ok = |x: i32, z: i32, dx: i32, dz: i32| !taken.contains(&(x + dx, z + dz)) && sheepherder::step_ok(x, z, dx, dz);
            let mut outside: Vec<&rs_proto::npc::Npc> = ours.filter(|n| !sheepherder::in_pen(n.x, n.z)).collect();
            // the one we were herding first, then the nearest; skip any standing where no push works (a sheep that
            // wandered into a corner: "no herding path from 2612,3349", qsh6) until it wanders out again
            outside.sort_by_key(|n| (Some(n.nid) != run.herd, w.dist(n.x, n.z)));
            let any = !outside.is_empty();
            let picked = outside.into_iter().find_map(|n| sheepherder::push_from((n.x, n.z), &ok).map(|p| (n, p)));
            run.herd = picked.map(|(n, _)| n.nid);
            if picked.is_none() && any { return Plan::Act(vec![Action::Wait { until: Cond::Msg("\0"), timeout: 3 }]); }
            let Some((n, (px, pz))) = picked else {
                let (sx, sz) = spawns.iter().copied().min_by_key(|(x, z)| w.dist(*x, *z)).unwrap_or((0, 0));
                let Some(v) = go(run, w, rt, (0, sx, sz), 3) else { return Plan::Stuck(format!("{}: no way to the sheep at {sx},{sz}", title)) };
                return Plan::Act(if v.is_empty() { vec![Action::Wait { until: Cond::Msg("\0"), timeout: 2 }] } else { v });
            };
            if (mx, mz) != (px, pz) {
                // far off: web walking (doors, the farm's gates); next to it: one step
                if w.dist(px, pz) > 3 {
                    let Some(v) = go(run, w, rt, (0, px, pz), 0) else { return Plan::Stuck(format!("{}: no way behind the sheep at {px},{pz}", title)) };
                    return Plan::Act(v);
                }
                return Plan::Act(vec![Action::WalkTo(px, pz)]);
            }
            run.pushed = Some((n.nid, (n.x, n.z), (2 * n.x - px, 2 * n.z - pz)));
            Plan::Act(vec![Action::OpNpcId { op: 1, nid: n.nid, until: Cond::NpcGone(npc, n.x, n.z, 0), timeout: 4 }])
        }
        Do::OpLocTry { loc, op, at, choices, results } => {
            let seq = w.msg_seq;
            let Some(mut v) = go_loc(run, w, rt, loc, at, 3) else { return Plan::Stuck(format!("{}: no way to loc {loc} at {at:?}", title)) };
            let res: Vec<Cond> = results.iter().map(|m| Cond::MsgAfter(seq, m)).collect();
            let mut first = res.clone();
            first.push(Cond::ChatOpen);
            v.push(Action::OpLoc { op, id: loc, x: at.1, z: at.2, until: Cond::Any(first), timeout: 20, resend: 4 });
            v.push(Action::Dialog { choices: choices.to_vec(), until: Cond::Lacks(u16::MAX), timeout: 30 });
            v.push(Action::Wait { until: Cond::Any(res), timeout: 10 });
            Plan::Act(v)
        }
        Do::MakeRoom { slots, also } => {
            if w.free_slots() >= slots { return Plan::Done; }
            // waterfall's keep list is stage-specific: the static list lacks Golrie's key, so making room for the Unwield
            // banked the key, the bank-first rule withdrew it again, and the pack stayed full ("loop: Unwield planned 13
            // times", Ula Steel, 28/28, 2026-11-19)
            let own = if run.quest.id == "waterfall" { waterfall::keep_for(run.stage.unwrap_or(0), w) } else { keep_items(run.quest.id) };
            let mut objs: Vec<u16> = vec![];
            for (o, _) in w.inv.slots.iter().flatten() {
                if *o == crate::ids::COINS || NO_BANK.contains(o) || objs.contains(o) { continue; }
                if !own.contains(o) || also.contains(o) { objs.push(*o); }
            }
            // food last: a food withdraw into a full pack made room by banking the very food it was fetching, then fetched
            // it again ("WithdrawN 2142 planned 13 times" for Mae, Lux, Ula Steel, 2026-11-19)
            let food = |o: &u16| survive::FOOD.iter().any(|(f, _)| f == o) || survive::RAW.iter().any(|(r, _)| r == o);
            if objs.iter().any(|o| !food(o)) { objs.retain(|o| !food(o)); }
            if objs.is_empty() { return Plan::Stuck(format!("{}: inventory full of this quest's own items", title)); }
            let booth = bank::nearest(w);
            let Some(mut v) = to_booth(run, w, rt, booth) else { return Plan::Stuck(format!("{}: no way to the bank to make room", title)) };
            v.push(Action::BankOps { booth, ops: objs.into_iter().map(BankOp::DepositAll).collect(), timeout: 90 });
            Plan::Act(v)
        }
        Do::FishSpot { ntype, at } => {
            let g = crate::task::gather::Gather { task: "fish", source: crate::task::gather::Source::Spot { ntype, at: at.to_vec(), op: 1 }, full: crate::task::gather::Full::Caller };
            let v = crate::task::gather::step(&g, title, w, &mut crate::task::gather::State::default(), &mut crate::claims::Claims::default());
            if v.is_empty() { Plan::Wait } else { Plan::Act(v) }
        }
        Do::Fletch { log } => {
            let Some((menu, button)) = crate::fleet::fletch_pick(log, w.level(train::STAT_FLETCHING)) else { return Plan::Stuck(format!("{}: nothing to fletch from {log}", title)) };
            Plan::Act(vec![Action::Fletch { knife: crate::fleet::KNIFE, log, menu, button, timeout: 150 }])
        }
        Do::Light { log, field } => {
            if !w.has(log) { return Plan::Wait; }
            let refused = w.recent.iter().rev().find(|(_, m)| m.contains("can't light a fire") || m.starts_with("The fire catches") || m.starts_with("You get some") || m.starts_with("You attempt to light"))
                .is_some_and(|(_, m)| m.contains("can't light a fire"));
            let Some((x, z)) = train::fire_spot(w, field, refused) else { return Plan::Stuck(format!("{}: no free tile for a fire in {field:?}", title)) };
            let mut v = vec![];
            if w.dist(x, z) > 12 { v.push(Action::Travel(crate::webwalk::render::Goal::near(0, x, z, 0))); }
            else if w.dist(x, z) > 0 { v.push(Action::WalkTo(x, z)); }
            // always light after a move, so a refusal is read once. The use ends on the server's first answer: exec
            // re-sends a UseOnHeld every 3 s, and a re-send after the log hit the floor drops another log (stopping the
            // first) or fails "not both held" on the last one (Ora, Ula Steel, 2026-11-22). Then wait for the catch.
            let seq = w.msg_seq;
            let lit = || vec![Cond::MsgAfter(seq, "The fire catches"), Cond::MsgAfter(seq, "can't light a fire")];
            // the log leaving the pack (inv_dropslot, before any message) is the answer of every branch: a log lit
            // right after a catch prints no "You attempt" (%action_delay still ahead) and rolls for seconds
            let mut first = lit(); first.push(Cond::MsgAfter(seq, "You attempt to light")); first.push(Cond::CountBelow(log, w.inv.count(log)));
            v.push(Action::UseOnHeld { obj: crate::fleet::TINDERBOX, onto: log, timeout: 15, until: Cond::Any(first) });
            v.push(Action::Wait { until: Cond::Any(lit()), timeout: 45 });
            Plan::Act(v)
        }
        // (role::train_step runs it with the bot's own gather state; here, e.g. questbot, an unnamed one)
        Do::Chop => {
            let v = train::chop_actions("", w, &mut Default::default());
            if v.is_empty() { Plan::Wait } else { Plan::Act(v) }
        }
        Do::Agility => Plan::Act(train::agility_actions(w)),
        Do::NpcButton { npc, op, at, main, button, done } => {
            if done.cond().eval(w, 0) { return Plan::Wait; }
            let Some(mut v) = go(run, w, rt, at, 4) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            if w.main_if != Some(main) { v.push(Action::OpNpc { op, ntype: npc, until: Cond::MainIf(main), timeout: 30 }); }
            v.push(Action::Button { com: button, until: done.cond(), timeout: 20 });
            Plan::Act(v)
        }
        Do::CraftLeather { button } => {
            let n = w.inv.count(train::LEATHER);
            if n == 0 || !w.has(train::NEEDLE) || !w.has(train::THREAD) { return Plan::Wait; }
            let mut v = vec![];
            if w.main_if != Some(train::IF_LEATHER) {
                v.push(Action::UseOnHeld { obj: train::NEEDLE, onto: train::LEATHER, until: Cond::MainIf(train::IF_LEATHER), timeout: 15 });
            }
            // the button closes the menu and starts the batch (leather.rs2 craft_leather: if_close, then a weakqueue
            // item every 2 ticks): the first item, then the rest of the ten (or the load, the last reel, or a chat such as
            // a level-up box ending the batch early, exec's Fletch)
            v.push(Action::Button { com: button, until: Cond::CountBelow(train::LEATHER, n), timeout: 15 });
            let left = n.saturating_sub(10);
            let seq = w.msg_seq;
            v.push(Action::Wait { until: Cond::Any(vec![Cond::CountBelow(train::LEATHER, left + 1), Cond::MsgAfter(seq, "your last reel"), Cond::ChatOpen]), timeout: 40 });
            Plan::Act(v)
        }
        Do::Pickpocket => match crate::fleet::earn_fare(w, rt) {
            Some(v) => Plan::Act(v),
            None => Plan::Stuck(format!("{}: no men or women to pickpocket within reach", title)),
        },
        Do::DropAll { objs } => {
            // exec's Drop keeps a list: everything we hold that isn't one of `objs`
            let mut keep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !objs.contains(o)).collect();
            keep.sort(); keep.dedup();
            Plan::Act(vec![Action::Drop { keep }])
        }
        // added for demon
        Do::Fight { npc, at, choices } => {
            let Some(mut v) = go(run, w, rt, at, 4) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            v.extend([
                Action::OpNpc { op: 2, ntype: npc, until: Cond::ChatOpen, timeout: troll::fight_secs(npc).unwrap_or(120) },
                Action::Dialog { choices: choices.to_vec(), until: Cond::Lacks(u16::MAX), timeout: 60 },
            ]);
            Plan::Act(v)
        }
        Do::Talk { npc, at, choices } => {
            // radius 1: a Chebyshev radius counts through walls, and r=3 left a walker outside Juliet's closed door
            // (1533 at 3159,3427) 3 tiles from her, where OPNPC never paths in (2026-11-17)
            //
            // Aim at the npc where it stands now, not its spawn: npcs wander behind counters and into the next room, and
            // the spawn tile can sit in a pocket next to a wall (Sanfew's, 2897,3426). Zed Steel stood "within 1" of
            // Sanfew's spawn on the far side of a wall, Rex Steel next to the Lumbridge cook behind his counter; the
            // server paths to an npc itself (findPathToEntity, moveNear) and said "I can't reach that!" every time
            // (2026-11-18). So: talk straight away if the engine's own entity reach says we can get next to it from
            // here, else walk to it (web walking opens doors), and if it's somewhere nobody can get next to (we're
            // already beside it through a wall), wait for it to move: a timed-out wait isn't a failure for a Steel.
            let cur = w.pos().filter(|p| p.2 == at.0).and_then(|_| {
                w.npcs.list.iter().filter(|n| n.ntype == npc && (n.x - at.1).abs().max((n.z - at.2).abs()) <= TALK_NPC_RANGE)
                    .min_by_key(|n| w.dist(n.x, n.z)).map(|n| (n.x, n.z))
            });
            // Not reachable from here: walk to a tile the server can talk from, the npc's own reach (a tile N/E/S/W of
            // it with no wall between, like obj_reach), not "within 1", which counts across walls. Ned (3101,3258) inside
            // his shut house: Goal::near put qbeer1 on 3102,3258 outside the east wall, the talk timed out, and the
            // "beside it through a wall: wait" branch then kept it there (op1 npc 918 timed out 3×, 2026-11-19). Web
            // walking opens the door on the way to the reach goal. The wait stays for when we already stand on a tile
            // of that reach and still can't (another player or npc in the way).
            let mut v = match (cur, w.pos()) {
                (Some(n), Some(p)) if npc_reachable(at.0, (p.0, p.1), n) => { run.talk_waits = None; vec![] }
                (Some(n), Some(p)) if !run.teleport && p.2 == at.0
                    && crate::webwalk::graph().is_some_and(|g| npc_reach(at.0, n).reached(g, p.2, p.0, p.1)) => {
                    let k = run.talk_wait_count((npc, at));
                    match talk_wait_step(k) {
                        TalkWait::Wait => return Plan::Act(vec![Action::Wait { until: Cond::Msg("never"), timeout: 5 }]),
                        TalkWait::Spawn => return Plan::Act(vec![Action::Travel(npc_reach(at.0, (at.1, at.2)))]),
                        TalkWait::Offset => return Plan::Act(vec![Action::Travel(npc_reach(at.0, (at.1 + 2, at.2)))]),
                        TalkWait::Stuck => return Plan::Stuck(format!("{}: can't reach npc {npc} at {:?} after {k} waits (blocked or walled off)", title, at)),
                    }
                }
                (Some(n), Some(_)) if !run.teleport => vec![Action::Travel(npc_reach(at.0, n))],
                _ => match go(run, w, rt, at, TALK_R) {
                    Some(v) => v,
                    None => return Plan::Stuck(format!("{}: no way to {:?} (npc {npc})", title, at)),
                },
            };
            v.extend([
                Action::OpNpc { op: 1, ntype: npc, until: Cond::ChatOpen, timeout: 30 },
                Action::Dialog { choices: choices.to_vec(), until: Cond::Lacks(u16::MAX), timeout: 90 },
            ]);
            Plan::Act(v)
        }

        Do::Take { obj, spots } => {
            // a visible stack at a known spot first, else wait at the first spot for the respawn
            if let Some((x, z)) = spots.iter().copied().find(|(x, z)| w.objs.get(&(*x, *z)).is_some_and(|v| v.iter().any(|(o, _)| *o == obj))) {
                return Plan::Act(take(run, w, (0, x, z), obj));
            }
            let (x, z) = spots[0];
            let Some(mut v) = go(run, w, rt, (0, x, z), 6) else { return Plan::Stuck(format!("{}: no way to {obj} spawns", title)) };
            if v.is_empty() { v.push(Action::Wait { until: Cond::Has(obj), timeout: 5 }); }
            Plan::Act(v)
        }
        // added for cook
        Do::UseOnNpc { obj, npc, at, gives } => {
            let Some(mut v) = go(run, w, rt, at, 6) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            v.push(Action::UseOnNpc { ntype: npc, obj, until: Cond::Has(gives), timeout: 30 });
            Plan::Act(v)
        }
        // added for cook
        // added for gobdip
        Do::Pick { loc, op, at, msg } => {
            let (l, x, z) = at[(w.frames as usize / 10) % at.len()];
            let Some(mut v) = go_loc(run, w, rt, loc, (l, x, z), 3) else { return Plan::Stuck(format!("{}: no way to loc {loc} at {x},{z}", title)) };
            v.push(Action::OpLoc { op, id: loc, x, z, until: Cond::Msg(msg), timeout: 15, resend: 4 });
            Plan::Act(v)
        }
        Do::OpLocAny { loc, op, at, gives } => {
            // the loc each spot shows now (world.rs loc changes): a picked tree is the next stage (banana_tree.rs2
            // loc_change next_loc_stage, 500 ticks), and an op on the full tree's id there times out (Vic Steel at
            // 2909,3167, 2026-11-18). Spots still in a stage that gives, nearest first; none: wait for the respawn
            let fam = loc_stages(loc);
            let live: Vec<(u8, i32, i32, u16)> = at.iter().filter_map(|&(l, x, z)| {
                let cur = w.loc_changed(x, z).unwrap_or(loc);
                fam.contains(&cur).then_some((l, x, z, cur))
            }).collect();
            if live.is_empty() { return Plan::Wait; }
            // nearest, rotated by time among the equally near (two Steels don't both queue on one tree forever)
            let best = live.iter().map(|s| w.dist(s.1, s.2)).min().unwrap_or(0);
            let near: Vec<_> = live.iter().filter(|s| w.dist(s.1, s.2) <= best + 2).collect();
            let &(l, x, z, cur) = match run.any_at.and_then(|(ax, az)| live.iter().find(|s| (s.1, s.2) == (ax, az))) {
                Some(s) => s,
                None => near[(w.frames as usize / 10) % near.len()],
            };
            run.any_at = Some((x, z));
            let Some(mut v) = go_loc(run, w, rt, loc, (l, x, z), 3) else { return Plan::Stuck(format!("{}: no way to loc {loc} at {x},{z}", title)) };
            // one more (a slot fills), not "holds one": picking banana after banana (added for hunt)
            let free = w.free_slots();
            v.push(Action::OpLoc { op, id: cur, x, z, until: Cond::All(vec![Cond::Has(gives), Cond::FreeAtMost(free.saturating_sub(1))]), timeout: 15, resend: 4 });
            Plan::Act(v)
        }
        // added for cook
        Do::Chain(links) => {
            let mut v = vec![];
            for l in links {
                let (at, r, loc, acts) = match *l {
                    // one use per resend (6 s): packing ten bananas needs more than 20 s
                    Link::UseOnLoc { obj, loc, at, until } => (at, 3, Some(loc), vec![Action::UseOnLoc { id: loc, x: at.1, z: at.2, obj, until: until.cond(), timeout: 20 + 8 * w.inv.count(obj) as u64 }]),
                    Link::OpLoc { loc, op, at, until } => (at, 3, Some(loc), vec![Action::OpLoc { op, id: loc, x: at.1, z: at.2, until: until.cond(), timeout: 20, resend: 4 }]),
                    Link::OpLocTalk { loc, op, at, choices } => (at, 3, Some(loc), vec![
                        Action::OpLoc { op, id: loc, x: at.1, z: at.2, until: Cond::ChatOpen, timeout: 20, resend: 4 },
                        Action::Dialog { choices: choices.to_vec(), until: Cond::Lacks(u16::MAX), timeout: 60 },
                    ]),
                    Link::Talk { npc, at, choices } => (at, TALK_R, None, vec![
                        Action::OpNpc { op: 1, ntype: npc, until: Cond::ChatOpen, timeout: 30 },
                        Action::Dialog { choices: choices.to_vec(), until: Cond::Lacks(u16::MAX), timeout: 90 },
                    ]),
                };
                let g = match loc { Some(id) => go_loc(run, w, rt, id, at, r), None => go(run, w, rt, at, r) };
                let Some(g) = g else { return Plan::Stuck(format!("{}: no way to {at:?}", title)) };
                // later links: `go` saw where we stand now, not where the previous link leaves us
                if v.is_empty() || !g.is_empty() { v.extend(g); } else if run.teleport { v.push(tele(at, r)); }
                v.extend(acts);
            }
            Plan::Act(v)
        }
        // added for hetty
        Do::OpLoc { loc, op, at, gets } => {
            let Some(mut v) = go_loc(run, w, rt, loc, at, 4) else { return Plan::Stuck(format!("{}: no way to loc {loc} at {at:?}", title)) };
            let until = gets.map(Cond::Has).unwrap_or(Cond::ChatOpen);
            v.push(Action::OpLoc { op, id: loc, x: at.1, z: at.2, until, timeout: 30, resend: 5 });
            if gets.is_none() { v.push(Action::Dialog { choices: vec![], until: Cond::Lacks(u16::MAX), timeout: 60 }); }
            Plan::Act(v)
        }
        Do::UseOnLoc { obj, loc, at } => {
            let Some(mut v) = go_loc(run, w, rt, loc, at, 4) else { return Plan::Stuck(format!("{}: no way to loc {loc} at {at:?}", title)) };
            v.push(Action::UseOnLoc { id: loc, x: at.1, z: at.2, obj, until: Cond::CountBelow(obj, w.inv.count(obj).max(1)), timeout: 30 });
            Plan::Act(v)
        }
        Do::OpLocOnce { loc, op, at, timeout } => {
            let Some(mut v) = go_loc(run, w, rt, loc, at, 4) else { return Plan::Stuck(format!("{}: no way to loc {loc} at {at:?}", title)) };
            v.push(Action::OpLocOnce { op, id: loc, x: at.1, z: at.2, timeout });
            Plan::Act(v)
        }
        Do::Withdraw { obj, booth } => {
            if !run.teleport { if let Some(v) = room_trip(w, obj) { return Plan::Act(v); } }
            // coins: the treasury tops us up (Tam, Ivo, Gus Steel ran dry on Prince Ali / Pirate's Treasure, 2026-11-18)
            if obj == crate::ids::COINS && w.bank_lacks(obj) { return Plan::NeedCoins; }
            if w.bank_lacks(obj) { return Plan::Stuck(format!("{}: the bank has no {obj}", title)); }
            // the spec's Draynor means "a bank": the nearest by web-walking ETA (quest::bank)
            let booth = bank::resolve(booth, w);
            let Some(mut v) = to_booth(run, w, rt, booth) else { return Plan::Stuck(format!("{}: no way to the bank", title)) };
            // a full pack can't take it (coins stack onto held coins): room first, by banking the most numerous other
            // obj we hold two or more of (food, berries, spare pickaxes: all fetched or bought again when needed). Kit
            // Steel at stage 5 of Prince Ali, 28/28 (9 meat, 8 goblin mail, 6 redberries, 4 pickaxes): "withdraw 2418
            // timed out (open true, bank has 1)" ×6, STUCK (2026-11-18)
            if w.free_slots() == 0 && !(obj == crate::ids::COINS && w.has(obj)) {
                if let Some(x) = room_for_withdraw(w, obj) {
                    v.push(Action::BankOps { booth, ops: vec![BankOp::DepositAll(x)], timeout: 30 });
                }
            }
            // more than we hold: with `Has`, a bot holding 10 coins was "done" before the bank opened, never saw it, and
            // walked to the booth again every think (qshop1, fortress uniform, 2026-11-18)
            v.push(Action::Bank { booth, obj, until: Cond::AtLeast(obj, w.inv.count(obj) + 1), timeout: 60 });
            Plan::Act(v)
        }
        Do::WithdrawN { obj, n, booth } => {
            if w.inv.count(obj) >= n { return Plan::Wait; }
            // coins the bank can't cover: the treasury, for the whole count (Mae Steel's dice money for Harold: the bank's
            // last coins withdrawn over and over, "WithdrawN 995 planned 13 times", 2026-11-26)
            // (bank + pack short, not only an empty bank: Mae's banked coins went in and out 26 at a time and never ran out)
            if obj == crate::ids::COINS && w.bank_seen && w.bank.count(obj) + w.inv.count(obj) < n { NEED_COINS.with(|c| c.set(n)); return Plan::NeedCoins; }
            if w.bank_seen && w.bank.count(obj) == 0 { return Plan::Stuck(format!("{}: the bank has no {obj}", title)); }
            // a full pack: the bank op ends at once with nothing withdrawn and the same plan comes back (Mae Steel,
            // 28/28 with 7 goblin mails: "WithdrawN 2142 planned 13 times in a row", 2026-11-19). Room first
            if w.free_slots() == 0 { return act(run, w, rt, title, Do::MakeRoom { slots: 2, also: &[] }); }
            let booth = bank::resolve(booth, w);
            let Some(mut v) = to_booth(run, w, rt, booth) else { return Plan::Stuck(format!("{}: no way to the bank", title)) };
            // never more than fits, leaving one slot (a drop, a quest item)
            let room = (w.free_slots() as u32).saturating_sub(1).max(1);
            // (coins stack into one slot: the room cap made Mae Steel's dice money come out 26 coins a think, to the
            // 13-repeat STUCK, 2026-11-26)
            let target = if obj == crate::ids::COINS { n } else { w.inv.count(obj) + (n - w.inv.count(obj)).min(room) };
            v.push(Action::BankOps { booth, ops: vec![BankOp::WithdrawN { obj, n: target }], timeout: 60 });
            Plan::Act(v)
        }
        Do::Buy { npc, at, obj, slot } => {
            if let Some(p) = coins_for(run, w, rt, title, obj, 1) { return p; }
            // a full pack: the shop takes the coins and the item never lands ("no inventory space": Tam Steel at Bob's,
            // 4 STUCKs, 2026-11-19). Room first (banks other quests' items, junk)
            if w.free_slots() == 0 { return act(run, w, rt, title, Do::MakeRoom { slots: 1, also: &[] }); }
            let Some(mut v) = go(run, w, rt, at, 4) else { return Plan::Stuck(format!("{}: no way to shop npc {npc}", title)) };
            // at the counter of a shop that just sold out: wait for the restock (Plan::Wait is outside the repeat guard)
            if v.is_empty() && restocking(npc) { return Plan::Wait; }
            v.push(Action::Shop { npc, sell: vec![], buy: Some((obj, slot)), until: Cond::Has(obj), timeout: 60 });
            Plan::Act(v)
        }
        // added for hunt
        Do::Clear { npc, at, r } => {
            let Some(mut v) = go(run, w, rt, at, 4) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            v.push(Action::OpNpc { op: 2, ntype: npc, until: Cond::NpcGone(npc, at.1, at.2, r), timeout: 120 });
            Plan::Act(v)
        }
        Do::Kill { npc, at, drop } => {
            if let Some((x, z, _, _)) = w.nearest_obj(&[drop]).filter(|(x, z, _, _)| w.dist(*x, *z) <= KILL_LOOT_R) {
                return Plan::Act(take(run, w, (w.pos().map(|p| p.2).unwrap_or(0), x, z), drop));
            }
            let Some(mut v) = go(run, w, rt, at, 6) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            // added for gobdip: something is hitting us (Goblin Village's red goblins attack; single combat then refuses our
            // own target: "I'm already under attack!"). Auto-retaliate fights the attacker, whose drop table is often the
            // same: wait for a drop instead of clicking another npc. A timed-out wait isn't a quest failure.
            if v.is_empty() && w.hurt_recently(6) {
                return Plan::Act(vec![Action::Wait { until: Cond::ObjNear(drop, KILL_LOOT_R), timeout: 8 }]);
            }
            // (a long fight gets its own: troll::fight_secs, the generals' 140 hp)
            v.push(Action::OpNpc { op: 2, ntype: npc, until: Cond::ObjNear(drop, KILL_LOOT_R), timeout: troll::fight_secs(npc).unwrap_or(30) });
            Plan::Act(v)
        }
        // added for imp
        Do::KillAny { npc, at, drops } => {
            if let Some((x, z, o, _)) = w.nearest_obj(drops).filter(|(x, z, _, _)| w.dist(*x, *z) <= KILL_LOOT_R) {
                return Plan::Act(take(run, w, (w.pos().map(|p| p.2).unwrap_or(0), x, z), o));
            }
            let Some(mut v) = go(run, w, rt, at, 6) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            let until = Cond::Any(drops.iter().map(|d| Cond::ObjNear(*d, KILL_LOOT_R)).collect());
            v.push(Action::OpNpc { op: 2, ntype: npc, until, timeout: 90 });
            Plan::Act(v)
        }
        // added for sheep
        Do::UseOnNpcOnce { npc, obj, at, r } => {
            let Some(mut v) = go(run, w, rt, at, r) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            let have = w.inv.count(obj);
            // one use: done when anything in the inventory changed (shearing adds wool; an escape changes nothing
            // and the arm re-sends to the nearest npc)
            // (not with a full pack: FreeAtMost(0) held before the use was sent, so the action ended at once and the Steel
            // stood re-reading the journal into a LIVELOCK: Bo Steel at 28/28 by Trufitus with the Ardrigal, Jungle
            // Potion progress 4, 2026-11-22. A full pack gains nothing; the herb leaving it is CountBelow)
            let used = w.inv.used();
            let mut done = vec![Cond::CountBelow(obj, have)];
            if used < 28 { done.push(Cond::FreeAtMost(27 - used)); }
            v.push(Action::UseOnNpc { ntype: npc, obj, until: Cond::Any(done), timeout: 30 });
            Plan::Act(v)
        }
        // added for sheep
        Do::UseOnLocAll { loc, at, stand, obj } => {
            // the loc's own reach where we know it; the spec's stand tile otherwise
            let known = crate::webwalk::graph().and_then(|g| g.loc_goal(loc, at.0, at.1, at.2)).is_some();
            let v = if known { go_loc(run, w, rt, loc, at, 1) } else { go(run, w, rt, stand, 1) };
            let Some(mut v) = v else { return Plan::Stuck(format!("{}: no way to loc {loc} at {at:?}", title)) };
            v.push(Action::UseOnLoc { id: loc, x: at.1, z: at.2, obj, until: Cond::Lacks(obj), timeout: 30 + 6 * w.inv.count(obj) as u64 });
            Plan::Act(v)
        }
        // added for haunted
        // added for fluffs
        Do::OpNpcNear { npc, op, at, gives, msg } => {
            let near = |n: &&rs_proto::npc::Npc| (n.x - at.1).abs().max((n.z - at.2).abs());
            let target = w.npcs.list.iter().filter(|n| n.ntype == npc).min_by_key(near).filter(|n| near(n) <= 1).map(|n| n.nid);
            let Some(mut v) = go(run, w, rt, at, 1) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            match target {
                Some(nid) if v.is_empty() || w.dist(at.1, at.2) <= 2 => {
                    v.clear();
                    // a find shows a box first and adds the obj only once it's clicked past (kittens_mew: ~mesbox("You find
                    // a kitten!") then inv_add): qgc2 re-searched the right crate forever. A box ends the op; click it
                    v.push(Action::OpNpcId { op, nid, until: Cond::Any(vec![Cond::Has(gives), Cond::Msg(msg), Cond::ChatOpen]), timeout: 20 });
                    v.push(Action::Dialog { choices: vec![], until: Cond::All(vec![]), timeout: 15 });
                }
                _ => {}
            }
            Plan::Act(v)
        }
        Do::TakeAt { obj, at } => {
            // to where the server lets us take it (`obj_reach`: its tile or a wall-free side), then take it or wait
            // there for the respawn. Within 1 isn't enough: a spawn behind an npc in a 1-tile corridor (the closet
            // skeleton), or behind a wall (Ernest's poison)
            if !reaches_obj(w, at) {
                return Plan::Act(vec![if run.teleport { tele(at, 1) } else { Action::Travel(obj_reach(at.0, at.1, at.2)) }]);
            }
            if w.objs.get(&(at.1, at.2)).is_some_and(|s| s.iter().any(|(o, _)| *o == obj)) { Plan::Act(vec![Action::TakeObj { x: at.1, z: at.2, obj, timeout: 30 }]) }
            else { Plan::Act(vec![Action::Wait { until: Cond::Has(obj), timeout: 5 }]) }
        }
        Do::UseOnLocAt { obj, loc, x, z, at, r, done } => {
            // on Hudon's island the loc's reach isn't walkable (the rock is in the river): the spec's own stand tile, by
            // the server's pathfinding (go). qwf1 live: "no path from (0, 2512, 3481) to loc0,2512,3468", rope in hand
            let known = !waterfall::on_island(w) && crate::webwalk::graph().and_then(|g| g.loc_goal(loc, at.0, x, z)).is_some();
            let v = if known { go_loc(run, w, rt, loc, (at.0, x, z), r) } else { go(run, w, rt, at, r) };
            let Some(mut v) = v else { return Plan::Stuck(format!("{}: no way to loc {loc} at {at:?}", title)) };
            v.push(Action::UseOnLoc { id: loc, x, z, obj, until: done.cond(), timeout: 30 });
            Plan::Act(v)
        }
        Do::UseOnHeld { obj, onto, done } => Plan::Act(vec![Action::UseOnHeld { obj, onto, until: done.cond(), timeout: 15 }]),
        Do::Wear { obj } => Plan::Act(vec![Action::Wield { obj, until: Cond::Worn(obj), timeout: 15 }]),
        Do::UseOnObj { obj, onto, at, done } => {
            let Some(mut v) = go(run, w, rt, at, 1) else { return Plan::Stuck(format!("{}: no way to obj {onto} at {at:?}", title)) };
            v.push(Action::UseOnObj { x: at.1, z: at.2, obj: onto, use_obj: obj, until: done.cond(), timeout: 30 });
            Plan::Act(v)
        }
        // added for squire
        Do::Combine { obj, onto, choices, gives } => Plan::Act(vec![
            Action::UseOnHeld { obj, onto, until: Cond::Any(vec![Cond::ChatOpen, Cond::Has(gives)]), timeout: 15 },
            Action::Dialog { choices: choices.to_vec(), until: Cond::Has(gives), timeout: 30 },
        ]),
        // added for waterfall
        Do::TalkHere { npc, choices, gets } => Plan::Act(vec![
            Action::OpNpc { op: 1, ntype: npc, until: Cond::ChatOpen, timeout: 20 },
            Action::Dialog { choices: choices.to_vec(), until: gets.map_or(Cond::Lacks(u16::MAX), Cond::Has), timeout: 60 },
        ]),
        // added for waterfall
        Do::Unwield { obj } => {
            // the unwielded item needs a free slot (Ula Steel, Waterfall 5 at 28/28: "unwield 1325: inventory full" ×6)
            if w.free_slots() == 0 { return act(run, w, rt, title, Do::MakeRoom { slots: 1, also: &[] }); }
            Plan::Act(vec![Action::Unwield { obj, until: Cond::Has(obj), timeout: 15 }])
        }
        // added for waterfall
        Do::BuyN { npc, at, obj, slot, n } => {
            if let Some(p) = coins_for(run, w, rt, title, obj, n.saturating_sub(w.inv.count(obj))) { return p; }
            if w.free_slots() == 0 { return act(run, w, rt, title, Do::MakeRoom { slots: 1, also: &[] }); }
            let Some(mut v) = go(run, w, rt, at, 4) else { return Plan::Stuck(format!("{}: no way to shop npc {npc}", title)) };
            if v.is_empty() && restocking(npc) { return Plan::Wait; }
            v.push(Action::Shop { npc, sell: vec![], buy: Some((obj, slot)), until: Cond::AtLeast(obj, n), timeout: 90 });
            Plan::Act(v)
        }
        // added for hunt
        Do::OpHeld { obj, at, r, done } => {
            let mut v = match at { Some(a) => { let Some(v) = go(run, w, rt, a, r) else { return Plan::Stuck(format!("{}: no way to {a:?}", title)) }; v } None => vec![] };
            v.push(Action::OpHeld { obj, until: done.cond(), timeout: 20 });
            Plan::Act(v)
        }
        Do::Wait { done, timeout } => Plan::Act(vec![Action::Wait { until: done.cond(), timeout }]),
        // added for death
        Do::Dice { npc, at, bet } => {
            let Some(mut v) = go(run, w, rt, at, 1) else { return Plan::Stuck(format!("{}: no way to npc {npc} at {at:?}", title)) };
            if !v.is_empty() { return Plan::Act(v); }
            v.push(Action::OpNpc { op: 1, ntype: npc, until: Cond::ChatOpen, timeout: 20 });
            v.push(Action::Dialog { choices: vec!["Would you like to gamble?"], until: Cond::Lacks(u16::MAX), timeout: 40 });
            v.push(Action::Dice { bet, after: w.count_dialog_seq, timeout: 60 });
            Plan::Act(v)
        }
        // added for death
        Do::OpHeldTalk { obj, gives } => Plan::Act(vec![
            Action::OpHeld { obj, until: Cond::Any(vec![Cond::ChatOpen, Cond::Has(gives)]), timeout: 20 },
            Action::Dialog { choices: vec![], until: Cond::Has(gives), timeout: 40 },
        ]),
        // added for fortress
        Do::OpLocLand { loc, op, x, z, at, land } => {
            let Some(mut v) = go(run, w, rt, at, 0) else { return Plan::Stuck(format!("{}: no way to {at:?}", title)) };
            if !v.is_empty() { return Plan::Act(v); }
            v.push(Action::OpLoc { op, id: loc, x, z, until: Cond::Near(land.0, land.1, 0), timeout: 30, resend: 10 });
            Plan::Act(v)
        }
        Do::OpLocTalk { loc, op, x, z, at, choices } => {
            let Some(mut v) = go(run, w, rt, at, 0) else { return Plan::Stuck(format!("{}: no way to {at:?}", title)) };
            if !v.is_empty() { return Plan::Act(v); }
            v.push(Action::OpLoc { op, id: loc, x, z, until: Cond::ChatOpen, timeout: 30, resend: 10 });
            v.push(Action::Dialog { choices: choices.to_vec(), until: Cond::Lacks(u16::MAX), timeout: 60 });
            Plan::Act(v)
        }
        Do::OpLocChoose { loc, op, x, z, at, choices, land } => {
            let Some(mut v) = go(run, w, rt, at, 0) else { return Plan::Stuck(format!("{}: no way to {at:?}", title)) };
            if !v.is_empty() { return Plan::Act(v); }
            // (or straight through: the script talks only sometimes, e.g. Varrock's east gate searches us only at
            // biohazard varp 10..12; added for biohazard)
            v.push(Action::OpLoc { op, id: loc, x, z, until: Cond::Any(vec![Cond::ChatOpen, Cond::Near(land.0, land.1, 0)]), timeout: 30, resend: 10 });
            v.push(Action::Dialog { choices: choices.to_vec(), until: Cond::Near(land.0, land.1, 0), timeout: 60 });
            Plan::Act(v)
        }
        Do::Essence { keep } => {
            use crate::ids::{ESSENCE_ROCKS, LOC_ESSENCE_ROCK, LOC_MINE_PORTAL, MINE_PORTALS, NPC_AUBURY};
            use crate::world::Region;
            let nearest = |ps: &[(i32, i32)]| *ps.iter().min_by_key(|(x, z)| w.dist(*x, *z)).unwrap();
            if w.region() == Region::Mine {
                if w.free_slots() > keep {
                    let r = nearest(&ESSENCE_ROCKS);
                    return Plan::Act(vec![Action::OpLoc { op: 1, id: LOC_ESSENCE_ROCK, x: r.0, z: r.1, until: Cond::Any(vec![Cond::FreeAtMost(keep), Cond::Msg("too full")]), timeout: 300, resend: 30 }]);
                }
                let p = nearest(&MINE_PORTALS);
                return Plan::Act(vec![Action::OpLoc { op: 1, id: LOC_MINE_PORTAL, x: p.0, z: p.1, until: Cond::NotRegion(Region::Mine), timeout: 40, resend: 10 }]);
            }
            let Some(mut v) = go(run, w, rt, (0, 3253, 3401), 4) else { return Plan::Stuck(format!("{}: no way to Aubury", title)) };
            if !v.is_empty() { return Plan::Act(v); }
            v.push(Action::OpNpc { op: 4, ntype: NPC_AUBURY, until: Cond::Region(Region::Mine), timeout: 40 });
            Plan::Act(v)
        }
        Do::Travel { at, r } => {
            let Some(v) = go(run, w, rt, at, r) else { return Plan::Stuck(format!("{}: no way to {at:?}", title)) };
            Plan::Act(v)
        }
        Do::Locs { at, r, steps } => {
            let Some(mut v) = go(run, w, rt, at, r) else { return Plan::Stuck(format!("{}: no way to {at:?}", title)) };
            // a teleport first: the next think (re-reading the journal) runs the sequence from there
            if !v.is_empty() { return Plan::Act(v); }
            for s in steps.iter() {
                v.push(Action::OpLoc { op: s.op, id: s.loc, x: s.x, z: s.z, until: s.done.cond(), timeout: 30, resend: 10 });
                if s.done == Done::Chat { v.push(Action::Dialog { choices: vec![], until: Cond::Lacks(u16::MAX), timeout: 30 }); }
            }
            Plan::Act(v)
        }
    }
}

/// Can this bot take the quest now? (quests a bot can't route into or start: Black Knights' Fortress needs a sturdy bot
/// for the no-go box and 12 quest points; everything else is always eligible)
pub fn eligible(quest_id: &str, w: &World) -> bool {
    match quest_id { "fortress" => fortress::eligible(w), _ => true }
}

/// A loc and the stages it turns into while it still gives (OpLocAny): the banana tree full → four … one
/// (plantation.loc next_loc_stage: 2073 → 2077, then 2078 bananatreeempty). Anything else: itself.
pub fn loc_stages(loc: u16) -> Vec<u16> {
    match loc {
        hunt::BANANA_TREE_FULL => (hunt::BANANA_TREE_FULL..=hunt::BANANA_TREE_FULL + 4).collect(),
        _ => vec![loc],
    }
}

/// Quest progress the server never shows the client, kept per account across relogs. Hot reloads carry it in World
/// (serde); a relog starts a fresh World, so rcarmy saves it here every questing tick and restores it at login.
/// Today: Traiborn's bones (%demonstart isn't transmitted, the journal's "needs N more" is commented out in our
/// content, his dialogue only says "I still need more"). A process restart loses it: collecting falls back to 25.
pub mod carry {
    use std::collections::HashMap;
    use std::sync::LazyLock;
    use parking_lot::Mutex;
    use crate::world::World;
    static C: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
    pub fn save(name: &str, w: &World) {
        let mut c = C.lock();
        if c.get(name).copied().unwrap_or(0) != w.traiborn_given { c.insert(name.to_string(), w.traiborn_given); }
    }
    pub fn restore(name: &str, w: &mut World) {
        if let Some(n) = C.lock().get(name).copied() { w.traiborn_given = n; }
    }
}

/// Kept items the quest's own steps withdraw when they need them, so the keep-list fetch leaves them in the bank:
/// Demon Slayer's bones (Do::MakeRoom banks them to free a key slot; the fetch withdrew them at once, qdemon3)
fn fetched_by_spec(quest_id: &str) -> &'static [u16] {
    match quest_id { "demon" => &[demon::BONES], "death" => death::SPARE, _ => &[] }
}

/// this quest's own items that may be banked to make room for its supplies (quest::needs, crate::questsupply): `Do::MakeRoom`'s `also`
pub fn spare(id: &str) -> &'static [u16] {
    match id { "death" => death::SPARE, _ => &[] }
}

pub fn keep_items(quest_id: &str) -> &'static [u16] {
    match quest_id {
        "prince" => prince::KEEP,
        "fluffs" => fluffs::KEEP,
        "romeojuliet" => &[romeojuliet::BERRIES, romeojuliet::MESSAGE, romeojuliet::POTION],
        "runemysteries" => &[crate::ids::AIR_TALISMAN, crate::ids::RESEARCH_PACKAGE, crate::ids::RESEARCH_NOTES],
        "cook" => &[cook::BUCKET, cook::MILK, cook::POT, cook::FLOUR, cook::EGG, cook::GRAIN, crate::ids::COINS], // coins: the store bucket
        "hetty" => &[hetty::RATS_TAIL, hetty::ONION, hetty::RAW_BEEF, hetty::COOKED_MEAT, hetty::BURNT_MEAT, hetty::EYE_OF_NEWT, hetty::COINS],
        "sheep" => &[sheep::SHEARS, sheep::WOOL, sheep::BALL, crate::ids::COINS], // coins: shears from the general store
        "haunted" => &[haunted::GAUGE, haunted::FOOD, haunted::POISON, haunted::POISONED, haunted::KEY, haunted::TUBE, haunted::OIL, haunted::SPADE],
        "doric" => &[doric::CLAY, doric::COPPER_ORE, doric::IRON_ORE],
        "priest" => &[priest::AMULET_OF_GHOSTSPEAK, priest::GHOST_SKULL],
        "druid" => &[
            druid::RAW_BEEF,
            druid::RAW_RAT_MEAT,
            druid::RAW_BEAR_MEAT,
            druid::RAW_CHICKEN,
            druid::ENCHANTED_BEEF,
            druid::ENCHANTED_RAT_MEAT,
            druid::ENCHANTED_BEAR_MEAT,
            druid::ENCHANTED_CHICKEN,
        ],
        "hunt" => &[hunt::RUM, hunt::CHEST_KEY, hunt::MESSAGE, hunt::SPADE, hunt::BANANA, hunt::WHITE_APRON, crate::ids::COINS],
        "demon" => demon::KEEP,
        "fortress" => fortress::KEEP,
        "waterfall" => waterfall::keep(4),
        "sheepherder" => sheepherder::KEEP,
        "murder" => murder::KEEP,
        "elena" => elena::KEEP,
        "ball" => ball::KEEP,
        "mcannon" => mcannon::KEEP,
        "biohazard" => biohazard::KEEP,
        "death" => death::KEEP,
        "troll" => troll::KEEP,
        "drunkmonk" => drunkmonk::KEEP,
        "squire" => squire::KEEP,
        "priestperil" => priestperil::KEEP,
        "vampire" => &[vampire::STAKE, vampire::GARLIC, vampire::BEER, vampire::HAMMER, crate::ids::COINS],
        "gobdip" => gobdip::KEEP,
        "imp" => &[imp::BLACK_BEAD, imp::RED_BEAD, imp::WHITE_BEAD, imp::YELLOW_BEAD],
        // an auto quest (quest::auto): every obj its compiled graph knows
        _ => auto::keep(qkey(quest_id)),
    }
}

/// never deposited by the bank-first rule (random-event items: events.rs handles them)
const NO_BANK: &[u16] = &[crate::events::OBJ_STRANGE_BOX, crate::events::OBJ_GENIE_LAMP, crate::events::OBJ_PICKAXE_HANDLE];
/// how close to an npc's spawn a Talk travels (see the Talk arm)
const TALK_R: i32 = 1;
/// a visible npc of the talk's type this close to its spawn is the one we mean (it wandered)
const TALK_NPC_RANGE: i32 = 16;

/// Can a bot at `from` get next to an npc standing on `to` (level `level`)? The engine's own test: OPNPC paths with
/// findPathToEntity (shape -2), and says "I can't reach that!" when no path reaches it. Doors count as closed (web
/// walking opens them on the way). No map data: assume yes (the old behaviour).
pub fn npc_reachable(level: u8, from: (i32, i32), to: (i32, i32)) -> bool {
    use crate::webwalk::pathfinder::{reached, PathFinder, Target};
    let Some(g) = crate::webwalk::graph() else { return true };
    if reached(&g.map, level, from.0, from.1, to.0, to.1, 1, 1, 0, -2, 0) { return true; }
    thread_local! { static PF: std::cell::RefCell<PathFinder> = std::cell::RefCell::new(PathFinder::new()); }
    let t = Target { x: to.0, z: to.1, w: 1, h: 1, angle: 0, shape: -2, block_access: 0 };
    PF.with(|pf| !pf.borrow_mut().find_path(&g.map, level, from, t, false, 25).is_empty())
}
/// Pick up a ground stack: walk onto its tile first. A bare OPOBJ from off the tile is answered "I can't reach that!"
/// (Player.ts: an obj is reached only on its tile, and the server paths only for a MOVE_* click): the hetty cow's beef
/// two tiles away was never picked up (qmerge2, qhetty2, qhetty3, 2026-11-17).
/// A stack on a tile nobody can stand on (shears on Fred's table, the egg in the coop) is reached from next to it
/// (Player.inOperableDistance: reachedEntity || reachedObj); walking onto that tile timed out every time (Steels on
/// sheep and cook, 2026-11-18). So: onto a walkable tile, else beside it.
///
/// The exact rule (engine Player.inOperableDistance for an obj: reachedEntity || reachedObj): its own tile, or a tile
/// N/E/S/W of it with no wall between (rectangle-exclusive reach, shape -2). Travel goes to that, not to "near": Ernest's
/// poison (3097,3366) sits in a walled corner whose room has one door, and `Goal::near(r=1)` accepted 3098,3367 across
/// the wall; the server can't path a move click through a closed door, so it was "I can't reach that!" forever (Mae,
/// Zed, 2026-11-18).
pub fn obj_reach(level: u8, x: i32, z: i32) -> crate::webwalk::render::Goal {
    crate::webwalk::render::Goal::Loc { level, x, z, w: 1, h: 1, angle: 0, shape: -2, block_access: 0 }
}

/// The tiles a talk to an npc on `n` works from: its own reach (N/E/S/W of it, no wall between; engine OPNPC reach,
/// shape -2), not a Chebyshev radius that counts across walls. Web walking routes there through doors.
pub fn npc_reach(level: u8, n: (i32, i32)) -> crate::webwalk::render::Goal {
    obj_reach(level, n.0, n.1)
}

/// Can we take the stack at `at` from where we stand (see `obj_reach`)? No map data: within 1.
pub fn reaches_obj(w: &World, at: (u8, i32, i32)) -> bool {
    let Some((px, pz, pl)) = w.pos() else { return false };
    if pl != at.0 { return false; }
    if (px, pz) == (at.1, at.2) { return true; }
    match crate::webwalk::graph() {
        Some(g) => obj_reach(at.0, at.1, at.2).reached(g, pl, px, pz),
        None => w.dist(at.1, at.2) <= 1,
    }
}

fn take(run: &Run, w: &World, at: (u8, i32, i32), obj: u16) -> Vec<Action> {
    let mut v = vec![];
    if !reaches_obj(w, at) {
        v.push(if run.teleport { tele(at, 1) } else { Action::Travel(obj_reach(at.0, at.1, at.2)) });
    }
    v.push(Action::TakeObj { x: at.1, z: at.2, obj, timeout: 30 });
    v
}

/// a kill's drop lands on the npc's tile: picked up within this many tiles (added for hetty)
const KILL_LOOT_R: i32 = 12;
// added for sheep: the number right after `before` in the (normalised) journal, e.g. "i need to collect" → 17. Valid
// in a quest's step fn: the planner re-reads the journal just before every step.
pub fn journal_number(w: &World, before: &str) -> Option<u32> {
    let t = journal_text(w, db()?);
    let i = t.find(before)? + before.len();
    t[i..].trim_start().split(' ').next()?.parse().ok()
}

/// To where loc `loc` at `at` can be operated (webwalk `Graph::loc_goal`: the engine's reachedLoc with the loc's size,
/// rotation, shape and forceapproach), `Some(vec![])` when we already reach it. "Near" put bots on the wrong side or
/// across a wall: the Blue Moon chest opens from the north only (Mae Steel stood south), the banana crate (Kit, Vic):
/// "I can't reach that!" forever (2026-11-18). An unknown loc (older map data) or teleport mode: `go` as before.
pub fn go_loc(run: &Run, w: &World, rt: &HashMap<String, Route>, loc: u16, at: (u8, i32, i32), r: i32) -> Option<Vec<Action>> {
    if run.teleport { return go(run, w, rt, at, r); }
    let Some(g) = crate::webwalk::graph() else { return go(run, w, rt, at, r) };
    let Some(goal) = g.loc_goal(loc, at.0, at.1, at.2) else { return go(run, w, rt, at, r) };
    let (px, pz, pl) = w.pos()?;
    if goal.reached(g, pl, px, pz) { return Some(vec![]); }
    Some(vec![Action::Travel(goal)])
}

/// What to bank to make room for withdrawing `obj` into a full pack: the most numerous other obj held two or more of
/// (never coins, never `obj`); None if every obj is held once (nothing obviously spare).
pub fn room_for_withdraw(w: &World, obj: u16) -> Option<u16> {
    // junk first, even one piece: burnt meat, bones, cowhide (the cows' leftovers from a survival food run)
    const JUNK: &[u16] = &[2146 /* burnt meat */, 526 /* bones */, 1739 /* cowhide */];
    if let Some(o) = JUNK.iter().copied().find(|o| *o != obj && w.has(*o)) { return Some(o); }
    let mut counts: HashMap<u16, u32> = HashMap::new();
    for (o, _) in w.inv.slots.iter().flatten() {
        if *o != obj && *o != crate::ids::COINS && !NO_BANK.contains(o) { *counts.entry(*o).or_default() += 1; }
    }
    counts.into_iter().filter(|(_, n)| *n >= 2).max_by_key(|(o, n)| (*n, std::cmp::Reverse(*o))).map(|(o, _)| o)
}

/// A full pack and none of `obj` held (coins stack onto held coins): to the nearest bank and deposit what
/// room_for_withdraw picks, before any withdraw or coin grant. Mae Steel's survival food run (cooking beef) filled her
/// pack; the coin withdraw found an empty bank, the treasury refused ("no free slot for coins"), 6 STUCKs in a row
/// (Prince Ali, Goblin Diplomacy stage 3, 2026-11-19). None: room already, or nothing obviously spare.
pub fn room_trip(w: &World, obj: u16) -> Option<Vec<Action>> {
    if w.free_slots() > 0 || w.has(obj) && obj == crate::ids::COINS { return None; }
    // not from a pocket with no walking way out (the bank waits till the quest's steps leave it)
    if waterfall::in_pocket(w) || prince::in_cell(w) || elena::in_pocket(w) || ball::in_property(w) || priestperil::in_pocket(w) || biohazard::in_pocket(w) { return None; }
    let x = room_for_withdraw(w, obj)?;
    let booth = bank::nearest(w);
    if bank_across_mountain(w, booth) { return None; }
    let (px, pz, pl) = w.pos()?;
    let goal = crate::webwalk::graph().and_then(|g| g.loc_goal(booth.0, 0, booth.1, booth.2).map(|goal| (g, goal)));
    let mut v = match goal {
        Some((g, goal)) if goal.reached(g, pl, px, pz) => vec![],
        Some((_, goal)) => vec![Action::Travel(goal)],
        None => vec![Action::Travel(crate::webwalk::render::Goal::near(0, booth.1 + 1, booth.2, 3))],
    };
    v.push(Action::BankOps { booth, ops: vec![BankOp::DepositAll(x)], timeout: 30 });
    Some(v)
}

/// A fragile bot (the exec guard's `routes::guarded`) whose straight line to `booth` enters White Wolf Mountain: the walk would be refused.
pub fn bank_across_mountain(w: &World, booth: bank::Booth) -> bool {
    crate::routes::guarded(w) && w.pos().is_some_and(|p| crate::routes::segment_enters_mountain((p.0, p.1), (booth.1, booth.2)))
}

/// To a bank booth: Draynor as before (east of its booth, within 3); any other booth by its loc reach.
pub fn to_booth(run: &Run, w: &World, rt: &HashMap<String, Route>, booth: bank::Booth) -> Option<Vec<Action>> {
    // no way: a fragile bot at Burthorpe is refused the walk to Falador's bank every think (exec guard), the planner re-plans it, and
    // the bot stands there (Wyn Steel, Fletching training's knife withdraw, 69 refusals in 2 min after the junk-trip fix, 2026-12-01)
    if !run.teleport && bank_across_mountain(w, booth) { return None; }
    if booth == crate::ids::LOC_BANK_BOOTH_DRAYNOR { return go(run, w, rt, (0, booth.1 + 1, booth.2), 3); }
    go_loc(run, w, rt, booth.0, (0, booth.1, booth.2), 3)
}

/// The movement seam: actions that bring us within `r` of `at`, `Some(vec![])` when already there, None = no way.
/// `Action::Travel(Goal::near(level, x, z, r))` (webwalk), or a `::tele` in teleport test mode.
pub fn go(run: &Run, w: &World, rt: &HashMap<String, Route>, at: (u8, i32, i32), r: i32) -> Option<Vec<Action>> {
    let (level, x, z) = at;
    let here = w.pos()?;
    if here.2 == level && w.dist(x, z) <= r { return Some(vec![]); }
    if run.teleport { return Some(vec![tele(at, r)]); }
    // Hudon's island (Waterfall) is a raft-only pocket web walking has only 8 tiles of: "no path from (0, 2512, 3481)
    // to 2512,3479" between two island tiles. The server pathfinds a short click there itself
    if level == 0 && here.2 == 0 && waterfall::on_island(w) && w.dist(x, z) <= 15 { return Some(vec![Action::WalkNear(x, z, r)]); }
    // Gertrude's Cat: the broken fence lands us on its own tile, which web walking snaps to the outside ("no path from
    // (0, 3304, 3492)" with qgc1 on 3305,3493). One step into the yard first; from there it routes (upstairs too)
    if (here.0, here.1, here.2) == (fluffs::FENCE_AT.0, fluffs::FENCE_AT.1, 0) && (level != 0 || z > fluffs::FENCE_AT.1) {
        let off = (fluffs::FENCE_AT.0, fluffs::FENCE_AT.1 + 2);
        let mut v = vec![Action::WalkTo(off.0, off.1)];
        // all the way, so the step's own action (a use on Fluffs upstairs) runs on arrival, not one tile in
        let (dest, dr) = if level == 1 { (fluffs::LADDER_FOOT, 0) } else { ((x, z), r) };
        if let Some(hops) = fluffs::yard_path(off, dest, dr) { v.extend(hops.into_iter().map(|(hx, hz)| Action::WalkTo(hx, hz))); }
        if level == 1 { v.push(Action::Travel(crate::webwalk::render::Goal::near(level, x, z, r))); }
        return Some(v);
    }
    // the yard's ground floor: hop around the kitten crates (fluffs::yard_hop), the server's click path ignores them
    if level == 0 && here.2 == 0 && fluffs::in_mill(w) && fluffs::MILL.has(x, z, 0) {
        if let Some(hops) = fluffs::yard_path((here.0, here.1), (x, z), r) { return Some(hops.into_iter().map(|(hx, hz)| Action::WalkTo(hx, hz)).collect()); }
    }
    // up to the mill's upper floor from the yard: to the ladder's foot by the same crate-free path, then web walking
    // climbs (a click from elsewhere in the yard could stop at a crate on the way)
    if level == 1 && here.2 == 0 && fluffs::in_mill(w) && (here.0, here.1) != fluffs::LADDER_FOOT {
        if let Some(hops) = fluffs::yard_path((here.0, here.1), fluffs::LADDER_FOOT, 0) {
            let mut v: Vec<Action> = hops.into_iter().map(|(hx, hz)| Action::WalkTo(hx, hz)).collect();
            v.push(Action::Travel(crate::webwalk::render::Goal::near(level, x, z, r)));
            return Some(v);
        }
    }
    let _ = rt; // the signature stays: every quest spec's planner arm calls go(run, w, rt, ..)
    // webwalk: any level, doors, stairs, boats; Failed("webwalk: …") holds the bot (the executor reports it)
    Some(vec![Action::Travel(crate::webwalk::render::Goal::near(level, x, z, r))])
}

/// `::tele level,mx,mz,lx,lz` (ClientCheatHandler), done once we stand on that level within `r`
pub fn tele(at: (u8, i32, i32), r: i32) -> Action {
    let (level, x, z) = at;
    Action::Cheat { cmd: format!("tele {level},{},{},{},{}", x >> 6, z >> 6, x & 63, z & 63), until: Cond::All(vec![Cond::Level(level), Cond::Near(x, z, r)]), timeout: 15 }
}

/// For each quest's escape test: every tile of `tiles` where `esc` (the quest's own way-out `Do`) is a stand-tile step
/// (OpLocLand, OpLocChoose, Locs, UseOnLocAt) from off its `at` must get, from `actions` (the quest's
/// `escape_actions`), a walk to `at` before the op; on `at` the op alone. Returns how many off-tile cases it checked.
/// every tile of the boxes (level, x0, x1, z0, z1), for `check_escape_stands`
#[cfg(test)]
pub(crate) fn box_tiles(boxes: &[(u8, i32, i32, i32, i32)]) -> Vec<(i32, i32, u8)> {
    boxes.iter().flat_map(|&(l, x0, x1, z0, z1)| (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z, l)))).collect()
}

#[cfg(test)]
pub(crate) fn check_escape_stands(tiles: &[(i32, i32, u8)], world: &dyn Fn(i32, i32, u8) -> World,
    esc: &dyn Fn(&World) -> Option<Do>, actions: &dyn Fn(&World) -> Option<Vec<Action>>) -> usize {
    use crate::webwalk::render::Goal;
    let mut off = 0;
    for &(x, z, l) in tiles {
        let w = world(x, z, l);
        let Some(d) = esc(&w) else { continue };
        let (at, r) = match d {
            Do::OpLocLand { at, .. } | Do::OpLocChoose { at, .. } => (at, 0),
            Do::Locs { at, r, .. } | Do::UseOnLocAt { at, r, .. } => (at, r),
            _ => continue,
        };
        let v = actions(&w).unwrap_or_else(|| panic!("({x},{z},{l}): {d:?} but no escape actions"));
        let there = l == at.0 && (x - at.1).abs().max((z - at.2).abs()) <= r;
        let op = v.iter().position(|a| matches!(a, Action::OpLoc { .. } | Action::UseOnLoc { .. })).unwrap_or_else(|| panic!("({x},{z},{l}): no op in {v:?}"));
        if there {
            assert_eq!(op, 0, "({x},{z},{l}) on the stand tile {at:?}: the op alone, got {v:?}");
        } else {
            off += 1;
            let walk = v[..op].iter().any(|a| match a {
                Action::Travel(Goal::Near { level, x, z, r: gr }) => (*level, *x, *z) == at && *gr <= r,
                Action::WalkTo(wx, wz) => (*wx, *wz) == (at.1, at.2),
                _ => false,
            });
            assert!(walk, "({x},{z},{l}): {d:?} from off its stand tile {at:?} must walk there first, got {v:?}");
        }
    }
    off
}

#[cfg(test)]
mod tests {
    #[test]
    fn food_fetch_is_capped() {
        use std::time::{Duration, Instant};
        let (mut since, mut waived) = (None, false);
        let t = Instant::now();
        assert!(super::food_cap(&mut since, &mut waived, true, t));
        assert!(super::food_cap(&mut since, &mut waived, true, t + Duration::from_secs(300)));
        assert!(!super::food_cap(&mut since, &mut waived, true, t + super::FOOD_CAP), "cap reached: go on without");
        assert!(!super::food_cap(&mut since, &mut waived, false, t + super::FOOD_CAP * 2), "stays waived");
        let (mut s2, mut w2) = (None, false);
        assert!(super::food_cap(&mut s2, &mut w2, true, t));
        assert!(super::food_cap(&mut s2, &mut w2, false, t + Duration::from_secs(600)) && s2.is_none(), "fed: timer resets");
    }
    use super::*;

    fn pos(x: i32, z: i32, l: u8) -> World { let mut w = World::default(); w.me.pos = Some((x, z, l)); w }

    #[test]
    fn escape_plan_walks_to_the_stand_tile_first() {
        use crate::webwalk::render::Goal;
        let land = || Do::OpLocLand { loc: 2861, op: 1, x: 2901, z: 3473, at: (0, 2901, 3472), land: (2901, 3474) };
        // the porch (Zed Steel): to the door's tile, then the op
        assert!(matches!(escape_plan(&pos(2901, 3467, 0), land()).as_deref(),
            Some([Action::Travel(Goal::Near { level: 0, x: 2901, z: 3472, r: 0 }), Action::OpLoc { id: 2861, .. }])));
        // on it: the op alone; on another level at the same x,z: the walk too
        assert!(matches!(escape_plan(&pos(2901, 3472, 0), land()).as_deref(), Some([Action::OpLoc { id: 2861, .. }])));
        assert!(matches!(escape_plan(&pos(2901, 3472, 1), land()).as_deref(), Some([Action::Travel(_), Action::OpLoc { .. }])));
        let choose = Do::OpLocChoose { loc: 1, op: 1, x: 10, z: 10, at: (0, 10, 11), choices: &[], land: (10, 9) };
        assert!(matches!(escape_plan(&pos(15, 15, 0), choose).as_deref(), Some([Action::Travel(_), Action::OpLoc { .. }, Action::Dialog { .. }])));
        let locs = || Do::Locs { at: (0, 10, 11), r: 2, steps: &[LocOp { loc: 1, x: 10, z: 10, op: 1, done: Done::Near(10, 9, 0) }] };
        assert!(matches!(escape_plan(&pos(10, 13, 0), locs()).as_deref(), Some([Action::OpLoc { .. }])), "within r");
        assert!(matches!(escape_plan(&pos(10, 14, 0), locs()).as_deref(), Some([Action::Travel(_), Action::OpLoc { .. }])));
        let use_on = Do::UseOnLocAt { obj: 5, loc: 1, x: 10, z: 10, at: (0, 10, 11), r: 0, done: Done::Has(6) };
        assert!(matches!(escape_plan(&pos(12, 11, 0), use_on).as_deref(), Some([Action::Travel(_), Action::UseOnLoc { .. }])));
        assert!(matches!(escape_plan(&pos(12, 11, 0), Do::Travel { at: (0, 1, 1), r: 2 }).as_deref(), Some([Action::Travel(_)])));
        assert!(escape_plan(&pos(12, 11, 0), Do::Wait { done: Done::Has(1), timeout: 5 }).is_none());
    }

    fn rjq() -> &'static QData { db().expect("quests.json").quests.get("romeojuliet").unwrap() }

    /// the journal as the client sees it: source text wrapped at arbitrary points, tags kept
    fn wrapped(s: &str) -> String { s.split(' ').collect::<Vec<_>>().chunks(7).map(|c| c.join(" ")).collect::<Vec<_>>().join("|") }

    #[test]
    fn banana_tree_stages_give_until_empty() {
        let f = loc_stages(hunt::BANANA_TREE_FULL);
        assert_eq!(f, vec![2073, 2074, 2075, 2076, 2077], "full … one (2078 bananatreeempty doesn't give)");
        assert_eq!(loc_stages(2090), vec![2090]);
        // a picked tree shows its next stage; a deleted loc u16::MAX
        let mut w = World::default();
        w.locs.insert((2909, 3167), vec![(10, 2075)]);
        assert_eq!(w.loc_changed(2909, 3167), Some(2075));
        assert!(f.contains(&w.loc_changed(2909, 3167).unwrap()));
        w.locs.insert((2909, 3167), vec![(10, 2078)]);
        assert!(!f.contains(&w.loc_changed(2909, 3167).unwrap()));
        assert_eq!(w.loc_changed(2906, 3161), None, "unchanged: the static map's loc");
    }

    #[test]
    fn norm_strips_tags_and_punctuation() {
        assert_eq!(norm("@str@I found Juliet on the @dre@Western@dbl@ edge, and told @str@her!"), "i found juliet on the western edge and told her");
        assert_eq!(norm("can't"), "can t");
    }

    #[test]
    fn rj_stages_from_journal() {
        let q = rjq();
        // the journal text per stage, as romeojuliet_journal.rs2 builds it
        let s0 = "@dbl@I can start this quest by talking to @dre@Romeo@dbl@ in @dre@Varrock Square@dbl@.";
        let a = "@str@I have agreed to find Juliet for Romeo and tell her how he|@str@feels. For some reason he can't just do this himself.|";
        let b = "@str@I found Juliet on the Western edge of Varrock, and told @str@her about Romeo. She gave me a message to take back.|";
        let s1 = format!("{a}@dbl@I should go and speak to @dre@Juliet@dbl@. I can find her @dre@west@dbl@ of @dre@Varrock@dbl@.");
        let s2 = format!("{a}{b}@dbl@I should take the @dre@message@dbl@ from @dre@Juliet@dbl@ to @dre@Romeo@dbl@.");
        for (t, want) in [(s0.to_string(), 0), (s1, 1), (s2, 2)] {
            assert_eq!(stage_of(q, &norm(&wrapped(&t))), Some(want), "{t}");
        }
        assert_eq!(stage_of(q, &norm("nothing like a journal")), None);
    }

    #[test]
    fn every_quest_has_a_journal() {
        let d = db().unwrap();
        assert!(d.journal_coms.len() >= 30);
        for id in QUESTS.iter().map(|q| q.id) { assert!(d.quests.get(id).is_some_and(|q| q.stages.len() >= 2), "{id}"); }
        assert_eq!(d.quests["romeojuliet"].stages.len(), 8);
    }

    #[test]
    fn take_travels_to_reach_first() {
        let run = Run::new(quest("cook").unwrap());
        let mut w = World::default();
        w.me.pos = Some((3253, 3280, 0));
        let v = take(&run, &w, (0, 3252, 3278), 2132);
        assert!(matches!(v.as_slice(), [Action::Travel(_), Action::TakeObj { x: 3252, z: 3278, obj: 2132, .. }]), "{:?}", v.iter().map(|a| a.label()).collect::<Vec<_>>());
        w.me.pos = Some((3252, 3278, 0));
        assert!(matches!(take(&run, &w, (0, 3252, 3278), 2132).as_slice(), [Action::TakeObj { .. }]));
    }

    #[test]
    fn craft_leather_sews_a_batch_of_ten_from_the_menu() {
        // added for quest::train Crafting: the needle on the leather opens the menu, its make-10 button, then the batch
        static Q: Quest = Quest { id: "auto:elemental_workshop", step: |_, _| Do::Done };
        let mut w = World::default();
        w.me.pos = Some((3276, 3191, 0));
        w.inv.slots = vec![None; 28];
        let mut run = Run::new(&Q);
        let d = Do::CraftLeather { button: 8636 };
        w.inv.slots[0] = Some((train::NEEDLE, 1));
        w.inv.slots[1] = Some((train::THREAD, 10));
        for i in 2..16 { w.inv.slots[i] = Some((train::LEATHER, 1)); }
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d.clone()) else { panic!("no plan") };
        let [Action::UseOnHeld { obj: train::NEEDLE, onto: train::LEATHER, until: Cond::MainIf(train::IF_LEATHER), .. }, Action::Button { com: 8636, .. }, Action::Wait { until, .. }] = v.as_slice() else { panic!("{v:?}") };
        for i in 2..7 { w.inv.slots[i] = None; }
        assert!(!until.eval(&w, 0), "9 of 14 left: the batch of ten runs on");
        for i in 7..12 { w.inv.slots[i] = None; }
        assert!(until.eval(&w, 0), "4 left: the ten are made");
        w.main_if = Some(train::IF_LEATHER);
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d.clone()) else { panic!("no plan") };
        assert!(matches!(v.as_slice(), [Action::Button { .. }, Action::Wait { .. }]), "the menu already open: only the button: {v:?}");
        w.inv.slots[1] = None;
        assert!(matches!(act(&mut run, &w, &HashMap::new(), "t", d), Plan::Wait), "no thread: nothing sent");
    }

    #[test]
    fn npc_button_opens_the_interface_then_clicks() {
        // added for quest::train Crafting: the tanner's op3 opens his interface, "tan all soft" until no hide is left
        static Q: Quest = Quest { id: "auto:elemental_workshop", step: |_, _| Do::Done };
        let mut w = World::default();
        w.me.pos = Some((3275, 3192, 0));
        w.inv.slots = vec![None; 28];
        w.inv.slots[0] = Some((train::COW_HIDE, 1));
        let mut run = Run::new(&Q);
        let d = Do::NpcButton { npc: train::TANNER, op: 3, at: train::AT_TANNER, main: train::IF_TANNER, button: train::TAN_ALL_SOFT, done: Done::Lacks(train::COW_HIDE) };
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d.clone()) else { panic!("no plan") };
        assert!(matches!(v.as_slice(), [Action::OpNpc { op: 3, ntype: train::TANNER, until: Cond::MainIf(train::IF_TANNER), .. }, Action::Button { com: train::TAN_ALL_SOFT, until: Cond::Lacks(train::COW_HIDE), .. }]), "{v:?}");
        w.main_if = Some(train::IF_TANNER);
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d.clone()) else { panic!("no plan") };
        assert!(matches!(v.as_slice(), [Action::Button { .. }]), "{v:?}");
        w.inv.slots[0] = Some((train::LEATHER, 1));
        assert!(matches!(act(&mut run, &w, &HashMap::new(), "t", d), Plan::Wait), "tanned: done");
    }

    #[test]
    fn light_lights_once_per_answer_and_moves_on_a_refusal() {
        // added for quest::train Firemaking: the use ends on the server's first answer (no re-send drops a second log),
        // a refusal moves a tile and lights there in the same plan (never walks tile to tile on one refusal)
        static Q: Quest = Quest { id: "auto:seaslug", step: |_, _| Do::Done };
        let mut w = World::default();
        w.me.pos = Some((3195, 3240, 0));
        w.inv.slots = vec![None; 28];
        let mut run = Run::new(&Q);
        let d = Do::Light { log: crate::fleet::LOGS, field: train::FIRE_FIELD };
        assert!(matches!(act(&mut run, &w, &HashMap::new(), "t", d.clone()), Plan::Wait), "no logs held: nothing to light");
        w.inv.slots[0] = Some((crate::fleet::TINDERBOX, 1));
        w.inv.slots[1] = Some((crate::fleet::LOGS, 1));
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d.clone()) else { panic!("no plan") };
        let [Action::UseOnHeld { timeout: 15, until, .. }, Action::Wait { .. }] = v.as_slice() else { panic!("{v:?}") };
        assert!(!until.eval(&w, 0));
        w.inv.slots[1] = None;
        assert!(until.eval(&w, 0), "the log left the pack, no message (chained light): the use is answered");
        w.inv.slots[1] = Some((crate::fleet::LOGS, 1));
        w.recent.push_back((1, "You can't light a fire here.".into()));
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d.clone()) else { panic!("no plan") };
        assert!(matches!(v.as_slice(), [Action::WalkTo(..), Action::UseOnHeld { .. }, Action::Wait { .. }]), "{v:?}");
        w.recent.push_back((2, "You attempt to light the logs.".into()));
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d) else { panic!("no plan") };
        assert!(matches!(v.as_slice(), [Action::UseOnHeld { .. }, Action::Wait { .. }]), "a newer attempt: the refusal is old, {v:?}");
    }

    #[test]
    fn talk_for_and_kill_for_end_on_the_item_or_the_refusal() {
        // added for biohazard: the Varrock errand boy gives a vial in a chat, or only mes()es a refusal (no chat); the sick
        // mourner's key goes straight into the pack
        static Q: Quest = Quest { id: "biohazard", step: |_, _| Do::Done };
        let mut w = World::default();
        w.me.pos = Some((3268, 3389, 0));
        w.inv.slots = vec![None; 28];
        let mut run = Run::new(&Q);
        run.teleport = true;
        let d = Do::TalkFor { npc: 341, at: (0, 3268, 3389), choices: &[], gets: 417, msg: "isn't in a fit state" };
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d) else { panic!("no plan") };
        assert!(v.iter().any(|a| matches!(a, Action::OpNpc { op: 1, until: Cond::Any(c), .. } if c.len() == 2)), "{v:?}");
        assert!(matches!(v.last(), Some(Action::Dialog { until: Cond::Any(_), .. })), "{v:?}");
        let d = Do::KillFor { npc: 370, at: (0, 3268, 3389), gets: 423 };
        let Plan::Act(v) = act(&mut run, &w, &HashMap::new(), "t", d) else { panic!("no plan") };
        assert!(matches!(v.last(), Some(Action::OpNpc { op: 2, until: Cond::Has(423), .. })), "{v:?}");
    }

    #[test]
    fn coin_withdraw_with_an_empty_bank_needs_coins() {
        // a coin step with none in the bank: the treasury (quest::role), not a STUCK quest
        static Q: Quest = Quest { id: "cook", step: |_, _| Do::Withdraw { obj: crate::ids::COINS, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR } };
        let mut w = World::default();
        let com = db().unwrap().quests["cook"].com;
        w.if_colours.insert(com, RED);
        w.bank_seen = true;
        w.inv.slots = vec![None; 28];
        w.bank.slots = vec![None; 8];
        let mut run = Run::new(&Q);
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::NeedCoins));
    }

    #[test]
    fn coin_withdraw_n_takes_the_whole_stack_or_asks_the_treasury_for_it() {
        // Mae Steel's dice money (Death Plateau, 1100): withdrawn 26 coins a think by the room cap, to a 13-repeat STUCK
        static Q: Quest = Quest { id: "cook", step: |_, _| Do::WithdrawN { obj: crate::ids::COINS, n: 1100, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR } };
        let mut w = World::default();
        w.if_colours.insert(db().unwrap().quests["cook"].com, RED);
        w.bank_seen = true;
        w.inv.slots = vec![None; 28];
        w.bank.slots = vec![Some((crate::ids::COINS, 5000))];
        w.me.pos = Some((3092, 3243, 0));
        let mut run = Run::new(&Q);
        run.teleport = true;
        let p = plan(&mut run, &w, &HashMap::new());
        assert!(matches!(&p, Plan::Act(v) if v.iter().any(|a| matches!(a, Action::BankOps { ops, .. } if ops == &vec![BankOp::WithdrawN { obj: crate::ids::COINS, n: 1100 }]))), "all 1100 in one go: {p:?}");
        // bank + pack short of it: the treasury for the whole count
        w.bank.slots = vec![Some((crate::ids::COINS, 264))];
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::NeedCoins));
        assert_eq!(NEED_COINS.with(|c| c.get()), 1100);
    }

    #[test]
    fn a_sold_out_shop_is_waited_out_at_the_counter() {
        // Mira Tanner at Wydin's: 6 × "out of stock" in seconds, then the repeat guard gave Plague City up (2026-11-20)
        static Q: Quest = Quest { id: "cook", step: |_, _| Do::Buy { npc: 557, at: (0, 3014, 3204), obj: 1973, slot: 7 } };
        let mut w = World::default();
        w.if_colours.insert(db().unwrap().quests["cook"].com, RED);
        w.me.pos = Some((3014, 3204, 0));
        w.inv.slots = vec![None; 28];
        w.inv.slots[0] = Some((crate::ids::COINS, 300));
        let mut run = Run::new(&Q);
        run.teleport = true;
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if matches!(v.last(), Some(Action::Shop { .. }))), "in stock: shop");
        note_failure("shop at npc 557: out of stock");
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Wait), "just sold out: wait for the restock");
        SHOP_OUT.lock().insert(557, std::time::Instant::now() - RESTOCK_WAIT);
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if matches!(v.last(), Some(Action::Shop { .. }))), "restocked: shop again");
    }

    /// a Withdraw of an item the seen bank lacks (Bank ended FailKind::BankLacks) is not planned again
    #[test]
    fn withdraw_not_repeated_after_bank_lacks() {
        static Q: Quest = Quest { id: "cook", step: |_, _| Do::Withdraw { obj: 1265, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR } };
        let mut w = World::default();
        w.if_colours.insert(db().unwrap().quests["cook"].com, RED);
        w.me.pos = Some((3092, 3243, 0));
        w.inv.slots = vec![None; 28];
        w.bank.slots = vec![None; 8];
        let mut run = Run::new(&Q);
        run.teleport = true;
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if matches!(v.last(), Some(Action::Bank { .. }))), "bank unseen: look");
        w.bank_seen = true;
        assert!(!matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if v.iter().any(|a| matches!(a, Action::Bank { .. }))), "bank seen empty: no second withdraw");
    }

    #[test]
    fn food_withdraw_gives_up_after_two_empty_plans() {
        let d = Do::WithdrawN { obj: 2142, n: 14, booth: crate::ids::LOC_BANK_BOOTH_DRAYNOR };
        let mut t = None;
        assert!(!super::food_stall(&mut t, Some(&d), |_| 0));
        assert!(!super::food_stall(&mut t, Some(&d), |_| 0));
        assert!(super::food_stall(&mut t, Some(&d), |_| 0), "third plan, nothing gained");
        let mut t = None;
        for h in 0..6 { assert!(!super::food_stall(&mut t, Some(&d), |_| h), "progress resets"); }
    }

    #[test]
    fn no_bank_trip_across_the_mountain_for_a_fragile_bot() {
        // Wyn Steel at Burthorpe, Falador's west booth: the walk's first leg enters White Wolf Mountain (2026-12-01)
        let falador: bank::Booth = (crate::ids::LOC_BANK_BOOTH_DRAYNOR.0, 2946, 3367);
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((2856, 3525, 0));
        assert!(bank_across_mountain(&w, falador), "Burthorpe to Falador crosses it");
        assert!(to_booth(&Run::new(&FAKE), &w, &HashMap::new(), falador).is_none());
        assert!(room_trip(&w, 1).is_none() || w.free_slots() > 0);
        w.me.pos = Some((2946, 3380, 0));
        assert!(!bank_across_mountain(&w, falador), "at Falador it doesn't");
    }
    static FAKE: Quest = Quest { id: "cook", step: |_, _| Do::Wait { done: Done::Chat, timeout: 5 } };

    #[test]
    fn buy_without_the_price_gets_coins_first() {
        // Tam/Sol Steel at Peksa's: "You don't have enough coins." until the shop timed out (fortress, 2026-11-18)
        static Q: Quest = Quest { id: "cook", step: |_, _| Do::Buy { npc: 538, at: (0, 3076, 3429), obj: 1139, slot: 0 } };
        let mut w = World::default();
        w.if_colours.insert(db().unwrap().quests["cook"].com, RED);
        w.me.pos = Some((3076, 3429, 0));
        w.inv.slots = vec![None; 28];
        w.inv.slots[0] = Some((crate::ids::COINS, 10));
        w.bank_seen = true;
        w.bank.slots = vec![None; 8];
        let mut run = Run::new(&Q);
        run.teleport = true;
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::NeedCoins), "10 coins for a 24-coin helm, none banked");
        w.bank.slots[0] = Some((crate::ids::COINS, 500));
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if matches!(v.last(), Some(Action::Bank { .. }))), "banked coins: withdraw");
        w.inv.slots[0] = Some((crate::ids::COINS, 40));
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if matches!(v.last(), Some(Action::Shop { .. }))), "40 coins: shop");
        // the shop itself refuses at 40 (a pricier stock than the table): more than 40 first
        w.msg_seq = 7;
        w.recent.push_back((7, "You don't have enough coins.".into()));
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if matches!(v.last(), Some(Action::Bank { .. }))), "refused: coins first");
        w.inv.slots[0] = Some((crate::ids::COINS, 300));
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if matches!(v.last(), Some(Action::Shop { .. }))), "topped up: shop again");
        w.inv.slots[0] = Some((crate::ids::COINS, 40));
        assert!(matches!(plan(&mut run, &w, &HashMap::new()), Plan::Act(v) if matches!(v.last(), Some(Action::Shop { .. }))), "an old refusal is forgotten");
    }

    #[test]
    fn no_colours_reads_the_journal() {
        // a hot-reloaded World has no quest-list colours: the planner opens the journal instead of waiting
        let w = World::default();
        let mut run = Run::new(quest("cook").unwrap());
        match plan(&mut run, &w, &HashMap::new()) {
            Plan::Act(v) => assert!(matches!(v.as_slice(), [Action::Button { .. }]), "{v:?}"),
            p => panic!("{p:?}"),
        }
        let q = &db().unwrap().quests["cook"];
        assert!(is_complete(q, q.stages.len() - 1) && !is_complete(q, 0));
    }

    #[test]
    fn obj_reach_is_the_engines() {
        // Ernest's poison (3097,3366) in Draynor Manor: an L wall corner on its west and north edges, a wall north of
        // 3098,3366. 3098,3367 is within 1 (what the old "near" goal accepted) but across the wall.
        let Some(g) = crate::webwalk::graph() else { return }; // no map data (scripts/gen-webwalk.sh)
        let goal = obj_reach(0, 3097, 3366);
        assert!(!goal.reached(g, 0, 3098, 3367), "across the wall");
        assert!(goal.reached(g, 0, 3098, 3366), "east side, no wall between");
        assert!(!goal.reached(g, 0, 3098, 3365), "diagonal never reaches");
        // Cook's Assistant's bucket (3225,3294): Ada, Bo, Ned stood at 3224,3294 with "I can't reach that!"
        let bucket = obj_reach(0, 3225, 3294);
        println!("bucket from 3224,3294: {}", bucket.reached(g, 0, 3224, 3294));
        for (x, z) in [(3225, 3294), (3226, 3294), (3225, 3295), (3225, 3293)] { println!("  from {x},{z}: {}  flags {:#x}", bucket.reached(g, 0, x, z), g.map.get(x, z, 0)); }
        println!("  3224,3294 flags {:#x}", g.map.get(3224, 3294, 0));
        assert!(!bucket.reached(g, 0, 3224, 3294), "the Steels' tile is across a wall");
    }

    #[test]
    fn full_pack_makes_room_before_coins() {
        // Mae Steel: 28/28 of cooked and burnt meat after a survival food run, no coins: the treasury refused "no free
        // slot for coins" (2026-11-19). Room first, burnt meat before the food
        let mut w = World::default();
        w.me.pos = Some((3093, 3243, 0));
        w.inv.slots = vec![Some((2142, 1)); 28];
        w.inv.slots[5] = Some((2146, 1));
        let v = room_trip(&w, crate::ids::COINS).expect("full pack, no coins: room first");
        assert!(matches!(v.last(), Some(Action::BankOps { ops, .. }) if matches!(ops.as_slice(), [BankOp::DepositAll(2146)])));
        // coins held: they stack, no room needed
        w.inv.slots[0] = Some((crate::ids::COINS, 5));
        assert!(room_trip(&w, crate::ids::COINS).is_none());
        // a free slot: no trip
        w.inv.slots[0] = None;
        assert!(room_trip(&w, crate::ids::COINS).is_none());
    }

    #[test]
    fn talk_waits_escalate_then_stick() {
        assert_eq!(talk_wait_step(0), TalkWait::Wait);
        assert_eq!(talk_wait_step(5), TalkWait::Wait);
        assert_eq!(talk_wait_step(6), TalkWait::Spawn);
        assert_eq!(talk_wait_step(9), TalkWait::Offset);
        assert_eq!(talk_wait_step(12), TalkWait::Stuck);
        let mut r = Run::new(&QUESTS[0]);
        let key = (7u16, (0u8, 10, 10));
        assert_eq!((0..13).map(|_| r.talk_wait_count(key)).last(), Some(12));
        assert_eq!(r.talk_wait_count((8, (0, 10, 10))), 0);
    }
    #[test]
    fn npc_reach_through_walls() {
        // 2026-11-18 (needs bots/data/webwalk): the Lumbridge cook wanders out of his kitchen through its north door
        // (1536 at 3207,3217); a bot inside with the door shut can't get next to him, which is when the server said
        // "I can't reach that!" to Cy and Rex Steel. Inside, at his spawn, he's reachable; Sanfew in his room too.
        if crate::webwalk::graph().is_none() { return; }
        assert!(npc_reachable(0, (3208, 3216), (3209, 3215)), "the cook at his spawn, from inside the kitchen");
        // Ned (3101,3258) in his Draynor house: the tile east of him is across the house wall, so it isn't his reach,
        // and from there he isn't reachable with the door shut (qbeer1's rope talk timed out 3×, 2026-11-19); at least
        // one of his four sides inside the house is
        let g = crate::webwalk::graph().unwrap();
        assert!(!npc_reach(0, (3101, 3258)).reached(g, 0, 3102, 3258), "outside the east wall is not Ned's reach");
        assert!(!npc_reachable(0, (3102, 3258), (3101, 3258)), "nor reachable from there with the door shut");
        assert!([(3100, 3258), (3101, 3257), (3101, 3259)].iter().any(|(x, z)| npc_reach(0, (3101, 3258)).reached(g, 0, *x, *z)),
            "a tile inside next to him is");
        assert!(!npc_reachable(0, (3208, 3216), (3207, 3219)), "the cook outside the shut kitchen door");
        assert!(npc_reachable(1, (2897, 3425), (2899, 3427)), "Sanfew in his room");
        assert!(npc_reachable(1, (2897, 3425), (2897, 3426)), "Sanfew on his spawn, next to Zed's tile");
    }

    #[test]
    fn tele_cheat_format() {
        // Juliet's room: square 49,53, local 22,33 (the format questbot/travelbot --tele use)
        match tele(romeojuliet::AT_JULIET, 3) { Action::Cheat { cmd, .. } => assert_eq!(cmd, "tele 1,49,53,22,33"), a => panic!("{a:?}") }
    }
}
