# Backlog: what triage sprints pull from

Each triage cycle is a **sprint** (user, 2026-11-26): after the watchdog's briefs get their debug agents, any free agent
slot (at most 3 agents at once in total) takes the **top `ready` item** here. One item = one agent, small enough to ship
and verify in one cycle. The agent marks the item `doing <date>` when it starts and moves it to **Done** with its sha and
the live numbers when it merges. New ideas, open follow-ups from agent reports, and parked triage items that keep
recurring go in **Ready** (ranked) or **Later**. Keep entries to 2-4 lines: goal, why, exit criterion.

Ranking: fleet progression first (user priority: gear tiers, combat levels, prayer), then throughput, then hygiene.

## Ready (ranked)

2. **Combat shifts for Diggers** (farm.rs shift code, which is Fisher-only today). **doing 2026-11-26**. Diggers are 10 hp, so the adamantite
   sites with guards stay closed: the hobgoblin mine (7 rocks, 24 hobgoblins) and the Dwarven Mine's 3 (king scorpions).
   Extend the shift pilot to Diggers (same food rules: pantry or bank, no unfed shift).
   Exit: median Digger HP ≥ 20 within 48 h; adamantite/h projected for when the hobgoblin mine opens.
4. **Why a shift Fisher never unnotes its lobsters** (farm.rs shift_plan bank visit). Eli Chandl took 184 × 5 notes
   (920 lobsters) before 71c7964 stopped the repeat. The bank visit that should unnote them was never proven. The
   "SHIFT postponed [bank food, desk tried, pantry]" instrument is live: read it, prove the cause, fix it.
   Exit: a shift Fisher with cooked notes withdraws them unnoted on its next bank visit (log line).
6. **Troll Stronghold quest for law talismans** (quest skill; use the `quester` agent). Law talismans have no drop
   source in rev 274; Dunstan gives one per account. Add the quest spec, run it for 2-3 Steels.
   Exit: 2+ Steels hold a law talisman (banked).
7. **More Cooks for the guild** (fleet.rs tier Cooks). Only 7 Cooks qualify (Cooking 45 plus Fishing 68 for the door).
   Train Cooks' Fishing while the pantry is short (they fish already, 82b0ef1), or let guild Fishers with Cooking 45+
   cook. Exit: 10+ guild Cooks, and the pantry's raw stock no longer piles up.

8. **Runelord picks his own strange plant only between crafts** (events.rs plant wait, army.rs crafter). Measured
   (65345eb): idle is 0.67% of ticks, but 4 holes of 43-56 ticks in 6.3 h are Runelord's own triffid plant in the altar.
   He re-picks every 2 s, and each pick closes a ferry's trade (Pebble was benched after 3). Pick only in the free tick
   after a craft. Exit: no hole ≥ 30 ticks from his plant in a 4 h window.

## Later

- Adamant smithing levels: Smiths at 73-75 need 77-88 for adamant full helm, kite, legs and body. Plan the xp route.
- Woodcutters' 18.5M banked arrow shafts → headless arrows (Fletching xp) needs a cross-pod route (swarm-wood ↔ swarm).
- Nature runecrafting (Runecraft 44, Karamja altar) once enough nature talismans are banked (~6/day).
- Law runecrafting (Runecraft 54, Entrana: no weapons/armour; travel unequipped).
- Host metrics DB stale since 11-20 (agents can't read hp traces from the host; pods have their own).
- Triage per-bot counts for desk-fail clusters (the watchdog can't tell 1 bot × 13 from 13 bots × 1).
- Goblins-pen walk timeouts (229f9bb didn't remove all of them; low impact, 3 bots).

## Done
- 2026-11-26 Runelord's trade closes after an event: measured, no code change. swarm-rc-0 window 6.3 h (since the 10:51Z reload): 4677 trades, idle 251 of 37667 ticks = 0.67% (exit ≤ 3% met); holes > 30 ticks: 4 (43-56 ticks, 0.44%), all triffid-plant episodes in the altar (npc 411; Runelord's own plant: he waits beside it ~27 s and re-picks every 2 s, which closes ferries' trades, "PANIC trade failed 3x, benching"; or a danger flee, 692381). The instrument is live under another wording ("event plan closes the trade", 8 lines on 11-26, 0 on 11-25; "we closed it" 11 in window); the old text "closes an open trade" never matched. Residual if wanted: pick Runelord's plant only in the gap after a craft, not every 2 s.

3. **Steels at Prayer 43 go to the giants first** (farm.rs pen dealing). With Protect from Melee flicked they take 0 damage
   there (Ivo: 531 blocked, 0 drain), so they need no lobsters. Deal 43+ Steels to the giants ahead of lower ones, and
   free hobgoblin and goblins slots for the others.
   Exit: every Prayer-43 Steel at the giants; giants food demand falls.
   DONE 2026-11-26 (5e179c6): 3 of 3 Steels at Prayer 43+ (Wyn, Ned, Ivo) at the giants ~5 min after deploy; they skip the food fetch.

- 2026-11-26 a046084 loot runner reserves the asked slots at answer time (promised to answered Steels until trade or ASK_WAIT). 60-min exit (0 "enough inventory space" refusals) pending the watchdog.
- 2026-11-26 d5bab57 guild spend cap 1.5M → 3M (user).
