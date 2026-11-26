---
name: tick-perfect
description: Analyze and minimize the server ticks any bot interaction takes (trades, crafting, ops on players/locs/npcs, banking, dialogs, shops) by reasoning from the engine's tick order and measuring per-tick timelines. Use it whenever the user says a bot "feels slow", "waits too long", "wastes ticks", asks for "tick perfect"/"tick manipulation"/"frame perfect", wants an interaction rated or timed, or before writing any new multi-step bot interaction (design it tick-exact from the start). Also use when xp/h is below the computed ceiling.
---

# Tick-perfect bot interactions

**Priority rule (user, 2026-11-15): tick-perfect first try, slow and safe fallback.** Keep the primary path
tick-exact. Every retry, re-request or recovery must be slower and guarded: it waits until the interaction is clearly
dead (no window for several ticks, a timeout, an explicit refusal) and never fires on a tick-perfect timer. Today's
outages were fast fallbacks firing while the first attempt was still alive (the window gap below). If a trim can only
work by making the fallback fast, consistency wins.

The server runs one tick every 600 ms. Every bot interaction is a chain of packets, and each link can cost a whole
tick. The method: **derive the minimum from the engine, measure the real timeline per tick, close the gap one link at
a time, and rate every interaction so regressions show up.** Worked example (2026-11-15): crafter trade cycle 13–15 → 8 ticks
(~190 → ~337 essence/min capacity), commits `632a714`, `751c472` on `supply-tuning`.

## 1. The engine tick order (rev 274; re-verify in source before relying on it)
`server/engine/src/engine/World.ts` (cycle) → `processClientsIn` → npcs → `processPlayers` → outputs:
1. **Read every player's packets** (`processClientsIn`). Button handlers (`IF_BUTTON`, `INV_BUTTON*`: offer, accept,
   confirm, bank ops) **run immediately here**. Ops (`OPPLAYER*`, `OPLOC*`, `OPNPC*`) only *set an interaction*.
2. NPCs.
3. **Players, in `playerLoop` order** (`processPlayers`): clear a finished delay, resume scripts, queues, timers,
   then `processInteraction` (the op's script runs here, if `canAccess()` = not protected and not busy).
4. Each client gets one frame (one `PLAYER_INFO`) with the results.

Consequences that cost us ticks:
- **A bot reacts at best one tick later**: it sees tick T's result in frame T, and its reply is read at T+1.
- **Buttons in the same batch run in order** within step 1, so "offer then accept" in one batch both count in one tick.
- **`playerLoop` order = login order** when bots share an IP (one hash bucket, appended on login:
  `World.ts` ~line 920). Whose packets are read first in step 1, and whose op runs first in step 3, depends on who
  logged in later. Design so **both orders work**, or check which order you're in; a relog can flip it.
  Iteration is head-first and `add` appends at the tail (`datastruct/HashTable.ts`), so **earlier login = read first**.
  The crafter's 8-tick cycle needs it read *after* its giver. **After a world restart, relog Runelord once every ferry
  is back online** (pause, then unpause him: `kubectl --context rsarmy -n rsarmy patch bot runelord --type merge -p
  '{"spec":{"paused":true}}'`, then `false`). A keeper deploy keeps the order (no one relogs); a recreate rebuilds it
  (the crafter logs in last). Measured 2026-11-17: Runelord came back early, and
  3-tick closes went from 20–28% of loads to 85%. One relog brought them to 0 of 60.
  **Since acb388f (2026-11-25) the wrong order costs nothing at the close:** both sides send a blind confirm (the giver the
  frame after its accept, the crafter batched with its re-accept), so whichever is read second completes the trade in the
  same tick. A button for a screen not yet open is dropped silently (`IfButtonHandler`: `isComponentVisible`), so blind
  buttons are a safe primary-path trick; blind *ops* are not (they walk or reset the interaction).
- **Time off the other bot's actions in your own frames, not a shared wall clock.** Another session's "I saw X" Instant
  carries its think jitter. Read the action from your own PLAYER_INFO (`World.player_anim`: pid → (seq, frame)) and count frames.
- **`p_delay(n)`** (`engine/script/handlers/PlayerOps.ts`): `delayedUntil = tick + 1 + n`; the delay is cleared in
  step 3 of that tick, *after* packets were read. **Ops sent while delayed are dropped**
  (`network/game/client/handler/OpPlayerHandler.ts`: `if (player.delayed) return false`). They aren't queued.
  So after a delay starting in tick C, the first op that counts is read in tick **C+n+2**. Send it on frame C+n+1.
- **`busy()` = delayed or a modal open** (`Player.ts`). Scripts that check `.busy` (the trade request in
  `server/content/scripts/interface_trade/scripts/trade.rs2`) answer "is busy at the moment" and the op is gone.
- An interaction kept pending while *not* delayed survives (`processInteraction` only clears it on validation failure).
- Read the content script for each step: `p_delay`, `.busy` checks, and status resets (e.g. any offer change resets
  both trade accepts in `trade.rs2`; the craft ends with `p_delay(3)` in `skill_runecraft/scripts/runecraft.rs2`).

## 2. Derive the ideal timeline first
Write the chain as a table: tick, what is read/run, and why it can't be earlier. Count from the event that starts
the cycle. Crafter cycle (tick 0 = load lands):

| tick | event |
|---|---|
| 0 | both confirms read in step 1 → essence moves, windows close |
| 1 | altar click (sent on frame 0) runs in step 3 → xp, `p_delay(3)` |
| 2–5 | delayed; 5 is lost because the delay clears after packets were read |
| 6 | both sides' trade requests (sent on frame 5) read → second op processed opens the window |
| 7 | giver's offer+accept and crafter's accept (sent at window open) read → confirm screen |
| 8 | both confirms → next tick 0 |

Anything above the ideal is a link to fix. Anything needing a content/engine change (e.g. removing the craft delay)
is a **cheat: ask the user first**.

Duel Arena cycle (to be measured with frame counts; ideal not yet derived): challenge op → rules screen (leader
toggles No movement, varp 286 shows it) → both accept → confirm → both accept → `duel_arena_prepare_start` teleport
→ 4-tick countdown → fight → death → `~duel_reset_all` → lobby. The tick data that matters: ticks from challenge to rules
screen, rules → confirm, confirm → teleport, the countdown, and lobby → next challenge. Measured in wall time,
2026-11-15: setup 1–11 s, fight 23–60 s at combat ~10.

## 3. Measure: per-tick timeline and ratings
- **Count frames, not milliseconds.** `World.frames` (`bots/crates/swarm/src/world.rs`) increments per
  `PLAYER_INFO` = one per server tick. Wall-clock thresholds slip a tick on frame jitter (a 2100 ms threshold fired a
  tick early ~1 in 4 cycles, 2026-11-15). Use frames within one session. Across sessions, use wall time from a shared
  `Instant` with a half-tick margin, and make a late send harmless.
- **Timeline trace** (`army::tt(sh, "label")`, `army::tt_land`): first occurrence of each event, in ms after cycle start,
  logged as `TT <bot>: cycle N ms (~T ticks): c.click 0 · c.xp 601 · g.req 2982 …` (`c.` = desk/crafter side, `g.` = giver).
  Add `tt` calls at every send and every observed state change of a new interaction before optimizing it.
- **Ratings** (`MainStats::rate_landing`): one `RATE <partner>: 27 ess · craft 1t · open 5t · close 2t · cycle 8t (100%)`
  line per trade, from the crafter's own frame clock. Rolling averages are in the RC pod's status under `main.trades`
  (`SWARM=swarm-rc scripts/swarm.sh state`). Give every new interaction type a RATE line.
- Collect after a deploy (`SWARM=swarm-rc scripts/swarm.sh deploy`; bots stay logged in, login order is kept):
  ```bash
  kubectl --context rsarmy -n rsarmy logs swarm-rc-0 -c rcarmy --since=3m | grep -aE "RATE |TT " > /tmp/x.log
  grep RATE /tmp/x.log | sed -E 's/.*open ([0-9]+)t · close ([0-9]+)t · cycle ([0-9]+)t.*/open \1 close \2 cycle \3/' | sort | uniq -c
  ```
  Success signal: the most common bucket equals the ideal. Long outliers with late `g.req`/`c.req` mean the partner
  wasn't there yet (supply-bound), not a timing bug.

## 4. Fix patterns that worked (and the bugs behind them)
- **Act on the frame the state lands, even if the client still shows the old UI.** Essence arriving means the trade
  completed. The confirm window's close came a frame later, so `in_trade()` blocked the instant craft click for 2 extra ticks.
- **Time a request to the first tick the target is free**, and **send from both sides at once**: whichever op runs
  second opens the window, in either login order. Bounces ("busy") are retried on the very next frame, not after 1.2 s.
- **Batch packets that may share a tick**: offer + accept together; the crafter accepts blind at window open. If its
  accept is read before the offer, the offer resets it, so re-accept on the first frame that shows the offer.
- **One op per side.** A second pending op after a window opened makes that player walk and closes the trade
  ("Other player declined trade"). Never send an op on a non-adjacent player from a bot that must not move.
- **Think on frame arrival** (`think.reset_immediately()` in `bin/rcarmy.rs`), not on a timer: a 300 ms think
  loop alone adds up to half a tick per link.

## 4b. Prayer flicking (Protect from Melee; docs/PRAYER.md has the source lines)
- **Drain = a 5-tick player timer**, set when the first prayer goes on and cleared when the last goes off
  (`skill_prayer/scripts/prayer.rs2`). Two consequences:
  - On for < 5 ticks costs 0.
  - **Off + on in one batch re-arms it with no tick unprotected.** Both buttons run in `processClientsIn`, before the
    npcs check `%prayer14`.
- `duel::flick_frame` therefore keeps it up for the whole fight and re-arms every **4 frames**:
  - sent on f, the timer is due at f+6;
  - the re-arm is read at f+5, and still in time a tick late.
  - Result: 0 points with full protection. It's better than a predicted 1-tick flick, since there's no phase to lose.
- **Every toggle runs `p_clearpendingaction`**, which drops our attack. Batch button(s) then OPNPC2. Our swing is
  `%action_delay`, so the re-op costs no tick.
- The button is dropped while busy (`p_finduid` needs canAccess). **Trust varp 97**: it arrives before that tick's
  PLAYER_INFO, so the varp held at frame T is what the npc saw in tick T.
  - Retry a toggle only 2 frames later; a toggle that lands late would flip it back.
  - A dropped re-arm is invisible in the varp. Only the point drain shows it (mode `hold`).
- **The npc hit has no delay**: the attack anim (priority 6, beats the block anim's 5), the protection check and the
  hitsplat all land in one tick. After a flinch (`attackrate/2`), hits come exactly every `attackrate` ticks.
- **Packet limit:** 5 USER_EVENT packets per tick (`ClientGameProtCategory.ts`). The re-arm batch is 3; anything past 5
  spills to the next tick.
- Measure with the `FLICK` line (blocked / unprotected / drained per h) and the first 30 `FLICK probe` lines of a process.

## 5. Pitfalls
- **The window gap.** Between two screens of one interaction (trade main → confirm, duel rules → confirm), the client
  shows no window for a frame. Code that sends an op when no window is up (re-request, re-challenge) fires in that
  frame and cancels the interaction. Guard every such op with "a window was up in the last ~1.5–2.5 s". Hit twice on
  2026-11-15: crafter mule trades all killed (RC stalled), and duels reopened their rules screen up to 131 times
  (setup 5 min → 1–11 s after the guard). Instrument a new interaction with counts of screen entries per cycle; a
  count above 1 is this bug.
- A dropped op is silent: no message, nothing. Only the trace shows it (a `c.req` with no window after it).
- `p_delay` arithmetic is off by one if you count from the frame where you *sent* the click. Count from the frame
  where its effect (xp) appears.
- Hot reload resets in-memory timing state. Ignore the first cycle after a reload.
- Verify every engine claim above in source when the engine is updated (`git -C server/engine log`), since upstream moves.
