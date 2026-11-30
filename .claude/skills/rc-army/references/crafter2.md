# Crafter 2 and its Feeders

Moved verbatim from SKILL.md. Read when touching crafter2.rs or the second crafter.

## Crafter 2 and its Feeders (2026-11-26; `swarm/src/crafter2.rs`, docs/toolkit/12-second-crafter.md)
- Control `"crafter2": "<name>"` (Quartz) makes the crafter. Feeders (`Job::Feeder`) are **new accounts**: raise `runners`,
  and each fresh Runner that finishes Rune Mysteries with an air talisman becomes a Feeder while `feeders < feeders_target`.
  On disk both are Miners (a Feeder with site "feeder"); the key and `crafter2::restore` re-apply them.
- The line runs on **air** (Falador east bank, the Air Altar) up to 44. Crafter 2 owns `swarm::desk` "crafter2" on the
  altar's approach tile (order-agnostic: login order doesn't matter). A load is exactly 25 by count: crafter 2 keeps its
  talisman, a banana and its runes, and banks the runes every 5,000.
- **Split**: `feeders_target` = `crafter2_share` (0.5) × (mined − Runelord's use)/h ÷ 680, capped at `crafter2_feeders_max`
  (15). Status `split` (and the CRAFTER2 line every 5 min) shows mined_h, runelord_ess_h, crafter2_ess_h, feeders and
  courier_notes. A Feeder with an empty bank takes one 8,100-note chunk from Ike at the Edgeville miners' desk. It is
  released the moment the notes land. Nobody draws below 1.7M courier notes.
- Pitfalls hit live: the courier re-queued within 3 s and dealt 8,100 six times (f53bc9c); crafting before the desk booked
  the trade read every trade as "closed without the load" (only the tick crafts, once `desk::current` is None; the planner never does). Banana: slot 4.
  **Every hot reload costs Runelord a hole.** Five deploys in 40 min read as xph10 125k / xph60 139k. 12 quiet minutes
    later it was 150.7k at cycle 8.18, with 35 ferries and the courier stock intact. Batch RC deploys.

- **Nature line (2026-11-26, `crafter2::line()`):** at Runecraft 44 with a nature talisman held or banked, crafter 2 moves
  to the Karamja temple (stand (2400,4839), desk `crafter2_nature`). Ardougne south is the bank (boat 30 each way).
  - The first 2 Feeders holding a nature talisman are **Ferries**. Each owns desk `c2ferry0/1` on the portal landing
    (2865,3022), takes a hauler's 25, goes in, and gives them to crafter 2.
  - Every other Feeder **hauls**: 25 essence + one round trip's fare (60; the rest stays banked) from Ardougne to the landing. A
    hauler without a fare waits at the bank (`Wait never`).
  - Crafter 2 banks nature runes at 2,000.
  - Status: `split.line`, `split.ferries`, and the CRAFTER2 line's `line … ferries …`.
- **Cross-pod hand-overs** (`swarm/src/handover.rs`): the same `handover` list goes into BOTH pods' ctl files, e.g.
  `SWARM=swarm-rc scripts/swarm.sh ctl '{"handover":[{"from":"Gus Steel","to":"Quartz","obj":1462,"n":1,"bank":"edgeville"}]}'`
  plus the same call without SWARM. The bank names are chatmarket's `BANK_NAMES`.
  - Log: `HANDOVER <from> → <to> <obj> xN at <bank>: giver|receiver starts`, then `…: done, gave/got …` or `abandoned`
    (20 min; retried after 10).
  - Finished keys persist in `.tui/handover.json`, so leaving the list in place is harmless.
  - The giver starts only at a safe moment: no quest step and no fight target for a Steel.
  - Use it for talismans and coins between any two accounts, same pod or not.
  - Pitfalls hit live (2026-11-26), all fixed in handover.rs:
    - A Steel offered its talisman into the Buyer's supply window. It now acts only in a window with its partner.
    - A full pack can't withdraw. The bulkiest kind goes in first.
    - WithdrawN takes 10 a tick, ~4 min per 1,000 coins. A stack ≥ 100 comes out whole and offer-X gives exactly n.
    - Twelve receivers asking one giver stalled its bank visit. Receivers only answer.
    - pinfo names outlive the view, so pids are taken only from `others.order`.
    - A giver's "gave" once counted any drop. A talisman that went to another Steel read as given. It now needs a
      window with the receiver (else `LOST`).
- **Food (BACKLOG 12, 2026-11-26, f7d9f11):** the line's food comes from a fleet food desk by a **noted** hand-over:
  `{"from":"Ada Chandl","to":"<member>","obj":379,"n":100,"bank":"falador west","noted":true}` in BOTH ctl files. Banks hold
  items unnoted, so `noted` counts bank + pack (both forms), withdraws the stack as notes and offers n notes (key ends
  `:noted`). The food couriers run `handover::tick` from `fleet::think` only at their own booth with no desk work; their
  desk waits meanwhile. List only **online** receivers: the giver serves entries in order and waits up to 20 min on each.
  - Nature line: crafter 2, Ferries and haulers carry FOOD_NATURE (2) and tick-eat (`crafter2::eat_tick`, log
    `CRAFTER2 FOOD ate`); the load is **23** there (`crafter2::load()`; crafter 2 holds talisman, fare, runes, 2 food). No
    food anywhere: wait at the bank (never leave the mainland without it). Air carries none; the old 30-min waiver is gone.
  - Status `split.food_short` (pack + bank < 10), `split.food`, `split.eats`; the CRAFTER2 line shows `food short`.
    New Feeders get their entry from control `food_auto` (below).
  - Crafter 2 takes FOOD_C2_TRIP (4) out of the bank and eats down to 2 in the temple before a load; on Karamja anyone eats
    at base − 6 hp (`EAT_MARGIN`; a spider hits 5).
  - Control `crafter2_line`: `"air"` pins the line on air (status `line_control`), `"auto"` (default) moves to nature at 44.
  - Pitfalls hit live (2026-11-27), fixed: `WithdrawN`'s n is the count to **hold** (the fare top-up "60 − held" took nothing
    and looped bank visits to a livelock); a hauler still walking at the landing declined every Ferry window (62 fails in
    18 min: it stops its walk within `LANDING_R`); a giver's stale resumed bank view read 0 coins and marked three
    hand-overs done unrun ("nothing to give" now needs a bank open in the errand); a bank `Wait never` counted as a
    failure and relogged broke Feeders every 4 min. Coins for broke Feeders: Ula Pumice (48k) gave 1,000 each.
  - A third jungle-spider nest sits on the landing approach (spawns 2844-2853, 3054-3063, reach 11); fleeing a snake there
    pushed Quartz into it and then north into nest 1. Webwalk v14 (efeb8e8) routes south of it.
  - **The Ferry hand-off (2026-11-27, 0ff18dc):** 355 of 355 "closed without the load" at c2ferry0/1 matched 355 hauler
    `cancelling 'travel to 0,2655,3283~1' (trade window open)`. In the frame between the two trade screens (`main_if` None,
    trace `3323 - 3443 -`) the offered 23 read as 0, the planner sent the hauler to the bank, and that step closed the
    confirm screen. The shared tile was not the cause: each desk answers only its own partner. Fix: rcarmy's `trade_recent`
    covers the crafter-2 desk ctl (`qc2.recent(3 s)`), eat_tick waits 1.5 s after a window, and the Ferry desks' radius is
    LANDING_R. **Any new DeskCtl in rcarmy must join `trade_recent`.**
  - Pinned to air while in the nature temple, crafter 2 dropped its nature talisman and food (the Drop kept only the line's
    talisman), then looped on a Drop that kept its coins: 20 min idle (ab0f650 keeps both talismans, coins and off-line food).
    Its talisman came back by hand-over from Fen Steel's bank.
  - **food_auto** (control, both pods): `{"from":"Ada Chandl","obj":379,"n":100,"bank":"falador west","noted":true,
    "peers":["swarm-rc-status:9300"]}`. The RC pod's status `split.food_want` lists online nature-line members under
    FOOD_LOW. Both pods turn each name into the hand-written entry (same key, so nobody is fed twice); swarm-0 reads the
    names from `peers` every 30 s. No more per-Feeder entries.
- **Nature-line pitfalls (2026-11-26):**
  - recovery's "lost on Karamja" shipped Feeders and crafter 2 home, and the 10-min stranded rule retired 4 haulers
    waiting at the landing. Both exempt the line now.
  - **Jungle spiders kill the 10-hp haulers.** Two nests sit on the only rendered routes: (2796-2799, 3104-3116) on the
    Musa/Port Sarim side and (2767-2768, 3204-3210) south of Brimhaven. 8 deaths in the first ~40 min. This blocks
    BACKLOG 9.
