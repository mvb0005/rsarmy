# Backlog: what triage sprints pull from

Each triage cycle is a **sprint** (user, 2026-11-26): after the watchdog's briefs get their debug agents, any free agent
slot (at most 3 agents at once in total) takes the **top `ready` item** here. One item = one agent, small enough to ship
and verify in one cycle. The agent marks the item `doing <date>` when it starts and moves it to **Done** with its sha and
the live numbers when it merges. New ideas, open follow-ups from agent reports, and parked triage items that keep
recurring go in **Ready** (ranked) or **Later**. Keep entries to 2-4 lines: goal, why, exit criterion.

Ranking: fleet progression first (user priority: gear tiers, combat levels, prayer), then throughput, then hygiene.

## Ready (ranked)

6. **Troll Stronghold quest for law talismans** (quest skill; use the `quester` agent). **doing 2026-11-26**. Law talismans have no drop
   source in rev 274; Dunstan gives one per account. Add the quest spec, run it for 2-3 Steels.
   Exit: 2+ Steels hold a law talisman (banked).
   Progress: Death Plateau (b745980, quest/death.rs) and Troll Stronghold (quest/troll.rs) shipped for death::PICKED (Ivo, Ned,
   Wyn Steel; the rest treat both as done). Not run live yet: the watchdog checks the ledger entries quest:death / quest:troll.
   Ivo and Wyn may first train Agility 15 (train REQS "troll"). Troll country is in web walking since gen 14 (a42dc02); the spec still hops it.
9. **Crafter 2's line to nature at Runecraft 44** (crafter2.rs, handover.rs; doc 12). **blocked 2026-11-27: the
   hauler → Ferry hand-off at the landing.** Food fixed the deaths (item 12: 0 in 78 min on nature) and Quartz got a nature
   talisman from Cy Steel. But only ~10 crafter2_nature trades in 78 min (Runecraft 51, +2.3k xp, ~1.7k xp/h): c2ferry0/1
   logged 353 "closed without the load" in 30 min, the hauler declining ("we closed it", exec idle). Likely cause: both Ferry
   desks share one tile and several haulers ask one Ferry at once; the Ferry answers a hauler that isn't its desk's current
   ("the open window is with X, not Y"), and that hauler closes it. Line **pinned to air** (`crafter2_line: "air"`) until
   fixed. Unpin with `"auto"`. Also: a third spider nest at 2844-2853,3054-3063 on the landing approach.

10. **Collect the Steels' nature talismans to crafter 2** (body-runes-plan pattern; swarm pod → swarm-rc). One collector
   takes them as notes from the Steels' banks (5 banked today: Cy, Eli, Fen, Gus x2), then hands them to crafter 2's
   Feeders. Needs a cross-pod hand-over (PM meet, chatmarket.rs). Exit: crafter 2 + 2 ferries hold a nature talisman.
11. **Law runes at Runecraft 54 via Entrana** (after Troll Stronghold gives law talismans). Entrana bans every weapon and
   armour (pickaxes too): crafter and ferries travel bare, bank-to-bank via Port Sarim. Exit: crafter 2 crafts laws.
13. **Troll food from the Falador west desk; one `west_side`** (quest/troll.rs supply, fleet.rs west_side). Burthorpe-side
   Steels plan troll food trips to Edgeville/Lumbridge across White Wolf Mountain, then the guard sends them to Yanille to
   earn a fare (b77ba91, 470b110 patched two of five `west_side` call sites one by one). Route the supply to the nearest
   stocked desk (Falador west), and give the mountain boundary one definition. Exit: no `mountain guard refused` for
   troll-quest Steels in 2 h.
14. **Shift food check on resume** (farm.rs, from 95b9ea2). A bot resuming a shift after a reload skips the
   "stocked food source" check. Exit: no shift death with food 0 in 24 h.

16. **Why bots stand on a tree's own tile** (fleet.rs gather, task/gather.rs). c735b6e8 steps them off and skips the tree, but
   Finn Forger walked back onto 3060,3311 seven times in 90 min, and four bots hit 2934,3438. Find what puts them there
   (the stump's tile is walkable while the tree is felled? a flee end? the click target?). Exit: no "is on our own tile"
   line for 2 h.
17. **Re-arm talisman-less Feeders; find the leak** (crafter2.rs, steward.py). cd50b870 turns a Feeder with no air talisman
   into a Miner for good; Ada Chert and Gwen Opalis lost theirs with no DIED line. Find how (death keep list? a trade?),
   and give a Miner that gets an air talisman its Feeder job back. Exit: crafter 2 has its 15 Feeders again.
18. **Quartz poisoned on the bank walk** (crafter2 route near 2933,3319, npc 708; "no cure or food held"). ff959d61 lets it
   craft a held load while hurt; the poison source is untouched. Exit: no "Quartz: poisoned" in 24 h, or it carries a cure.
19. **Boxed-in dash, exercised** (recovery.rs, rectest). The dash has unit tests and a CLI render but has never run live.
   Teleport a test account to 2832,3536 on the local engine and watch `RECOVER start: boxed in` to arrival or death.
   Exit: one recorded run, numbers in docs/RECOVERY.md.
20. **Ren Turner's tree at 2974,3528** (trees_normal for a Woodcutting 84 bot; op1 loc 1278 timing out from the next tile,
   57 xp/h on 2026-12-10). Why is a level-84 Woodcutter dealt normal trees at the Wilderness edge, and why does that
   tree time out? Exit: he is on a tier that fits his level at over 20k xp/h.
21. **`fixes.py check` is OOM-killed on swarm-0** (bots/tools/fixes.py). The watchdog cannot read the ledger's verdicts
   there. Stream the log instead of loading it. Exit: `fixes.py check` finishes on all three pods.
22. **Trade windows after the 15 s pick timeout** (fleet.rs cook_tick; 472f524c adopts them). Find what opens a Fisher's
   window after its pair was cleared; pick only a Fisher already in the room. Exit: no "adopted the open window" lines in 2 h.

25. **Bots earning nothing and not moving** (score, 2026-12-12, 5 min): 24 Diggers, 15 Fishers, 5 Smiths, 4 Cooks. Sort each
   into waiting on purpose or stuck; fix the stuck ones. Exit: under 10 across the fleet.
26. **The scoreboard as a tool** (bots/tools/score.py). xp gained per bot over a window by running job, goods moved for the
   jobs that earn no xp (BankFerry, Carrier, Courier), against docs/XPH.md's ceiling; one army-wide efficiency number,
   kept per day. Exit: the number on the army site, and the backlog ranked by lost xp/h.

27. **Armour nobody collects parks the anvil Smiths** (supply.rs handover, courier.rs ware couriers, stock.rs). 2026-12-12:
   about half of the Smiths' idle time is `SUPPLY handover blocked ... has room 0`: the three ware couriers' packs are
   full of wares the Steels have not collected, with 14,243 steel bars in stock. One of six anvil Smiths works steadily.
   A design choice, not a patch: bank finished wares against the order, or make only what a Steel is on its way for,
   or give the Smiths other work. Exit: anvil Smiths under 20% idle in score.py.
28. **One Quartermaster desk for six furnace Smiths, and 3 coal in stock** (fleet.rs qm desk; coal Diggers). A quarter of the
   Smiths' idle time is the queue. Exit: furnace Smiths under 20% idle, coal stock over 500.
29. **Idle Diggers and Fishers, by reason** (the IDLE line, 3bb30efb; score.py). Diggers 17%, Fishers 3.5% after 638056bb and
   04589634 (was 28% and 42%). Read a day of IDLE lines by reason and site (respawn wait at coal_falador_underground with 35
   bots on 35 rocks; desk queues; fish_guild 42%), then fix the largest. Exit: both under 20%.
30. **Why a pickpocket times out** (fleet.rs Thief plan, earn_fare; c2e5945e works around it). 236 `FAIL op3 npc` in 30 min on
   14 npcs. Exit: the cause named; Thieves under 10% idle.

31. **The Lumbridge goblin pen is over-subscribed** (farm.rs shifts, pens). 2026-12-12: shift fighters there get about 63
   kills/h and log `FARM no target ... claimed 7 barred 7`. Deal shifts across pens by free monsters. Exit: no shift
   fighter under 150 kills/h for want of a target.
33. **Steels walk 55-59% of the time** (farm.rs loot, courier.rs loot runners). Measured 2026-12-12, 20 Steels: fighting 32%,
   moving 55%. Bank round trips from the Wilderness hobgoblin pen (3088,3758; no loot runner): 280 s each, ~28% of Steel
   time; the pack fills with bones (banked for Demon Slayer and the Architect: user rule 2026-11-25) in a few kills. The
   giants hand-over: 37 tiles but 112-130 s a leg through door 1557, ~16%. Options: a loot runner at the hobgoblins, the
   giants runner inside the camp, bones noted or carried by a runner. Exit: Steels moving under 35%.
35. **Deal shift fighters by respawn yield: retry under load** (farm.rs `assign_shift`). Tried 2026-12-12 (8cbdf8a7,
   reverted 9fbb6413): with about 6 shift fighters on, the caps never bound; goblins 412 kills/h (430 before), warriors
   207 (227), likely noise. Respawn ticks from the live content: goblins 140 (11 spawns, 471 kills/h), warriors 50
   (9 spawns, 1080), cows 90 (10, 666), chickens 50 (9, 1080); the engine speeds them about 4% at this player count.
   Retry only when more than 10 shift fighters are on; measure with the `FARM kill in <pen>` lines. Exit: no pen holds
   more fighters than its respawns can feed at 100 kills/h each, and pen-hour kills do not fall.
38. **Bury ordinary bones at Prayer 43+?** (farm.rs keeps_loot; the user's rule of 2026-11-25 banks them). Asked 2026-12-12:
   Rex, Lux and Ora Steel bank 12-15k each, Demon Slayer needs 25. Waiting for the user's answer; then item 33.

40. **`within_walk` passes shut doors at short range** (webwalk/render.rs `arrival_area`; farm.rs `walk_near`). A fighter one
   tile from a warrior across the palace wall counts as within 5 walking steps. Check whether `at()` and Goal::near share
   the fault. Exit: a test with the palace door; `walk_near` false across it.

42. **What fills a desk owner's pack with gems and runes** (pantry owner Ned Smith: gems 1617-1623, runes, arrows, feathers).
   Probably random-event rewards. Check the other desk owners' packs for the same; bank or drop them as they arrive.

43. **Anvil Smiths have almost no ordered work** (supply.rs book, stock.rs xp mode). With kit orders an hour ahead the book
   holds 0-4 orders; three Smiths at 88 idle by design and only the xp lead smiths, on about 530 spare mithril bars, then
   steel. 11 anvil-side bots for one worker. Part of the economy overhaul: fewer Smiths, or real demand for their wares.

44. Done (2026-12-14/15): the lead keeps LEAD_BUF 120 ahead (faa2d00b), the level-88 Smiths hand banked bars back through
   ware_in (267f7080), and a full pack no longer queues at bar_anvil (30737346; the lead stood 106 min with 27 steel bars).
   Lead 18k -> 25-31k xp per 30 min. Open: why the lead had no making target with 27 steel bars (read `DIAG smith idle` next time).
45. **Ada Chert and Gwen Opalis have no Bot record** (504 records exist; the sync that makes them). And no clay is produced
   (Quartermaster clay 0): a new Crafting order would stall the potter again.
46. Done for coin_in (9fc918f0): the partner stood inside the Lumbridge church, its click-walk to the owner never got closer, so
   it never asked. Now it travels after 6 s without progress. Other desks keep the click-walk; extend if they show it.
47. Done (82be6514): the pantry owner skips a queued partner whose exec moved on. Effect unproven (no walk-offs in the hour
   before). Left: pantry_out timeouts with the partner 'at the desk' and no window (~3 per 30 min); read the timeout lines first.
48. **The Quartermaster intake (qm_in) is one desk with 20-25 gatherers queued** (2026-12-15: 73 trades per 30 min, so 8-10 min
   in line each; 7 declines per 30 min from crossed requests). Measure the gatherers' time in line against their gather time,
   then try a second intake owner or a bigger load per visit. Exit: median wait under 3 min at the same trades per hour.
49. **Thieves graduate to marks worth their level** (2026-12-15). 73 Thieves click ONE shared mark at Lumbridge (fleet.rs `thief_mark`,
   "one mark for the whole crew", user 2026-11-17) and only ~8 can stand next to it: live median ~2.07k Thieving xp/h per
   Thief against a 14.6k ideal. Slice 1 (a trial crew): site `thieve_farms` (gen-fleet-sites.py; centre 3230,3299, since moved (slice 1b); npc 7, pickpocket level 10, 14.5 xp, 9 coins, 1 damage per fail, web walk 54 ticks,
   risk 0): `squad` 10 Thieves (the highest Thieving first, `thieve_squad`, never dealt or rebalanced), `pickers` 8 per mark
   (two Farmers, two marks, `site_mark`), own bars per npc. A farm Thief holding THEFT_BATCH walks to the Treasurer at
   Lumbridge (`hand_in_trip`, Travel) and back; after a death the respawn walks back. `treasury_spot()`, the coin desks,
   earn_fare and the Unbanked fallback are now explicitly `thieve_lumbridge` (`lumbridge_site()`).
   Slice 1b (2026-12-16, b83b0c86 / f40e1e4a / 4af3992f / 480ddc4e): the farm crew's 4.4k xp/h (not 5.2k) was 25% of its time on the
   Farmer penned in the coop (#2913, shut door, 1.2k xp/h), 6% walked back to a centre that sat in a gated yard, 7% in failed
   clicks (29.7 FAIL op3 per bot-hour), plus ~130 `take 995` timeouts on death piles behind doors. Fixes: centre (3234,3306) in the
   open field; squad Thieves pick only marks within 22 tiles of the centre that they can walk to (`webwalk::pathfinder::entity_reachable`,
   doors as booted) and web walk to one behind a door (`farm_follow`); no crew-wide bar for a mark out of view (exec.rs no longer
   bars a merely-gone mark for ANY op3 job; fleet's handler still does outside squads); death piles only if walkable
   (`tile_reachable`). Result: farm median 4.4k -> 9.4-10k xp/h, FAIL op3 29.7 -> 6/bot-h, FAIL take 0. Step 3: squads
   `thieve_farms_2..4` of 8 (Farmer spawns (3262,3325), (3165,3324), (3154,3293); (3240,3345) has no path), Lumbridge floor 20:
   medians 8.1-8.7k, Lumbridge 40 Thieves ~2.4k. Not measured: deaths per bot-hour, Lumbridge before/after at equal hour.
   Slice 2: level-banded sites for every Thief (Farmer 10, Warrior/Al Kharid 25, Rogue/Master Farmer/Guard/Knight by level) with
   a damage rule: a site is dealt only while `dmg x fails/h <= 400` (hp 10, no food, the death is the heal), dealt by band like
   the other skills. Slice 3: coins flow back from far sites (hand-in trips cost xp time; a second coin_in desk or a Treasurer
   at the far site's bank, batch size by distance).
   Exit (slice 1): farm Thieves' median Thieving xp/h >= 1.5x the Lumbridge median, deaths under 2 per bot-hour, hand-ins
   >= 1,500 coins per bot-hour, Lumbridge xp/h and coin_in coins/h not below baseline.
   Open owner decisions: (a) break the one-mark rule at Lumbridge (several marks there would lift all 63); (b) Ardougne fares
   (marks of the western hub need the boat fares, 2 x 30 coins, and the Ardougne guards hit hard); (c) food for Thieves (a thief's
   death is its heal today; food would allow riskier marks but costs a bank trip and a supply).
50. **Digger rate: affordable pickaxes, Rimmington iron dropped, swamp bank pins** (2026-12-16, 09a451e7 / 5f3d6982 / 1afe100f, deployed
   as 1afe100f at 2026-12-16 03:07Z). A: `supply::tool_buy_within` + `fleet::want_tool` order a Digger the best pickaxe its purse pays
   (own coins + treasury coins above a 5,000 reserve; below ground the pack's coins only) rune -> adamant -> mithril, never the tier
   it holds; a holder of adamant+ asks for the next tier only at 2x the price (rune: 73.6k + reserve). A sold-out tier stays the
   order (shop stock sets the pace: ~2 adamant per 5 min). B: `iron_surplus_drops`: iron_rimmington drops its full pack instead of
   the bank trip while the Quartermaster holds > 30,000 iron notes (`IRON_SURPLUS`). C: coal/mithril_lumbridge_swamp bank at
   Draynor (3091,3242: 88 ticks; Al Kharid 347, Falador west 248; Draynor -> QM 113), notes reach the QM as 135 / 35 batches;
   fleet-sites.json / fleet-routes-def.json hand-patched by the PINNED rule (a full regeneration pulled in unrelated drift).
   Measured (60 min before vs 60 min from +10 min after the deploy): Rimmington median 5.07k -> 6.72k xp/h, travel 38% -> 10%,
   ore 656 -> 1,028/h. Swamp coal travel 34% -> 25%, ore 331 -> 323/h (flat), mithril swamp travel 46% -> 31%. Bronze holders 68 -> 57
   (adamant 6, rune 25 -> 29) after 70 min; treasury never under 5k (median 29k -> 34k), coin_out trades kept going. A's effect on
   iron xp/h is not visible yet (bronze 5.1k vs rune 6.2k, adamant 6.4k; small n). Not verified: coal delivered per hour at qm_in
   by ore type (desk-trades has no type; swamp coal mined/h flat, 8 swamp Diggers seen walking to the QM with 156-161 notes), a 24 h
   bronze count, Zoo/Arena (xp/h moved with noise, untouched).
   Finding: coal gates the Smiths (QM coal notes 30-98 against ~2.3k ore in the bank, Smiths ~45% idle): more coal beats more iron.
   Open owner decisions: (a) drop iron at Zoo and Fight Arena too (they feed the Ardougne hub); (b) stop ordering rune (36.8k for
   1 swing tick; rock-limited iron gains little); (c) the 14 free copper/tin rocks at the exam centre.

51. **Iron for Smithing xp while iron is in surplus** (2026-12-16, 90c505d6 + 147e5b5e, deployed 03:50Z, ADR 2026-12-16). Furnace Smiths
   smelt iron past `FURNACE_IRON_CAP` (400 -> 2,000 bars, loads of 56 ore) only after coal work and only while the Quartermaster holds
   > `IRON_SURPLUS` (30,000) iron notes; the xp lead smiths iron platebodies (`stock::pick_iron`) when no steel/mithril/adamant bar is
   workable (its own steel under `XP_RESERVE` counts as none), and `anvil_short` / `handback_bar` bring it iron last (`xp_bars_iron`).
   Pieces stay in the lead's bank like the steel xp pieces (no extra courier load; `wanted` knows no iron piece). Measured, 60 min
   before vs 60 min from +10 min after: Smithing xp/h for the 12: 44.5k -> 75.0k (+69%), the lead (Bo Smith) 19.2k -> 51.4k, idle
   67% -> 5%; the 6 furnace Smiths 25.2k -> 23.6k together (no gain: their idle share was not lower, so the furnace side is
   unproven); iron ore notes -1.1k/h (limit 3k/h), iron bars 14.5k -> 10.0k (about -2k/h net). Steel/mithril/adamant bars
   (fleet stock, net of the lead's use) +518 / -45 / +12 per hour against +1,050 / -30 / +18 before: not a clean "made" count, see not verified.
   Not verified: bars made per hour per type (no per-type made counter; the net also moves with the lead's spend), whether the furnace cap
   of 2,000 was ever reached by a Smith, and a 24 h run. Open owner decisions: (a) all-steel `BAR_MIX` (+24% xp per coal; stalls
   mithril and adamant gear); (b) the 12 scorpion-side Mining Guild rocks; (c) logging in more accounts to shorten rock respawn;
   (d) the lead is level 75 of 88: the four 88s sit idle (nothing more to gain), so more xp needs more anvil Smiths below 88.
   **Slice 2 (2026-12-16, 1d3fb207): a second iron Smith.** Hal Weaver (68) was 97% idle because only the xp lead gets an xp piece, and
   his 63 iron bars were over ANVIL_BUF (20), so no courier load either. `iron_second`: an online anvil Smith under the top level, not the
   lead, in a surplus, smiths iron platebodies; it keeps LEAD_BUF iron ahead and ANVIL_BUF of every other bar (`anvil_buf_for`: never handed
   steel/mithril/adamant); the lead keeps one BAR_GIVE load of the courier's iron while it holds under LEAD_BUF (`iron_share`); `anvil_short`
   adds iron for it last. Measured (60 min before the deploy vs 60 min from +10 min): total Smithing xp/h 76.8k -> 109.7k (+43%), Hal
   0 -> 33.7k, Bo (lead) 52.7k -> 48.0k, furnace six 23.6k -> 28.1k (noise-level; no furnace change shipped), iron ore notes -1.0k/h ->
   -1.7k/h. Desk capacity: bar_anvil ran 32 trades/h of about 22 ticks before (7 min of the hour), so two Smiths fit; the couriers held
   2,468 iron notes, bar runs were 6 in 70 min ("no anvil Smith is short"). **Furnace side (no change):** over the last hour a furnace Smith
   spends about 25% smelting, 28% walking (the bank (2947,3368) to the furnace (2975,3368) walk is 38 ticks a leg), 19% banking, 14% at the
   desk and 14% thinking; 37 of 40 qm_iron loads were coal packs (steel 9 bars a pack, mithril 5 ore + 20 coal), only 3 were iron-only
   (56 ore). So the limit is pack size and the bank-furnace walk plus coal arriving (47 coal notes in stock), not the iron cap: an iron-only
   pack (28 ore, 14 bars, 175 xp) pays the same as a steel pack (157 xp) per 75-tick round trip. A DIAG line `DIAG furnace iron bank N bars`
   (every 10 min per Smith, only at 400+ bars) now shows whether a Smith is at the 2,000 cap. Not verified: the cap (no DIAG line seen yet),
   steel net fell 1.3k/h in the after hour (not traced; Hal is not handed steel), 24 h run, bank slot growth of the iron pieces in two banks.

52. **Stranded Fishers and the Duelist deal** (2026-12-16, b55df533, deployed 2026-12-16). (a) A Fisher short of the two boat fares at
   Lumbridge now asks the treasury first (`fleet::fare_ask`: 130 coins = this shift's two fares + the two back; `fare_way`), and
   pickpockets (`earn_fare`) only when `want_coins` refuses (unpayable / COIN_RETRY); pantry Cooks keep asking for 70 and holding.
   Cause: a shift spends 60 of ~72 coins, the Fisher ends at Lumbridge with ~12, needs 70, and only Cooks went to the treasury (plan
   "IDLE plan empty ... coins 12" for hours). Measured, 60 min before vs 60 min from +10 min after: Fishers at Lumbridge with 0 Fishing xp
   9 -> 0; mean Fishing xp/h of the 43 8.3k -> 10.2k (+22%), median 10.4k -> 10.2k; Treasurer 28.9k -> 49.8k; coin_out 19 -> 25 trades/h.
   (b) Duelist deal: Steels on a Slayer task (`slayer::pen`) hold no slot in `farm::refresh`'s deal (`split_tasked`). Evidence: Ada and Bo
   (alphabetically first, old giants holders, rank 1) took 2 of the giants' 8 on paper while only 6 Steels stood there and Tam, Vic, Zed, Ula,
   Wyn worked goblins/warriors (all 20 Steels have hp 59+, so no gating). Not level/gear/quest gating, not a deliberate spread. After the
   deploy the `FARM deal:` line (new, logs pen counts on change) shows giants 8 with 2 tasked Steels excluded. Not verified: Steels' combat
   xp/h after the change, a Slayer Steel's return to the deal when its task ends beyond the unit test (it keeps its old pen meanwhile).
   **Open owner question: bury bones?** `farm::buries` is unchanged. Study: bone/loot trips are 33-70% of Duelist time; burying would lift
   giants Steels from ~9.8k toward 15-18k combat xp/h. Decision needed before any change.

53. **Coal rounds trial: NO-GO, reverted** (2026-12-16; code 2b3879a9 + 92928750, reverted 5ff806a8). One Digger owning 3 adjacent guild
   coal rocks (cap 35 -> 27, 4 rounds Diggers, 8 freed). Measured 60 min (+10 settle) vs the hour before: trial rocks 18.8 ore/rock-h vs
   control 66.7 (28%, bar 95%); rounds Diggers 56 ore/h (median 52) vs control 66.7 (x0.84, bar x2.5); guild coal 1,660 -> 1,758/h
   (control rocks rose from 47.5 to 66.7 as the guild's crowding fell), qm_in coal notes from guild Diggers 1,735 -> 1,647/h. 258
   "home rock timed out 3x" lines in 70 min (13 on one rounds Digger's rocks): the rounds Diggers' clicks mostly timed out. Cause not
   proven (not the walk: they were away from rocks 9% of snapshots vs 18% for control). Lessons: (a) the dealer sends Diggers over a site's
   cap to `fish_rimmington`/the Fishing Guild (7 of 8 became Fishers: 1.4k xp/h at Rimmington, 6-12k at the guild), not to
   mine_exam_centre; 92928750 fixed that for a rounds site but those 7 stay Fishers. (b) Before any retry, find why a click on an
   "up" rock of the set times out (set rocks 1-2 tiles apart; `home_dead` keeps one rock per bot).
   **Cap step-down result (2026-12-16, ed4bdcc2, hot-reloaded 10:49Z; measured 11:00-12:00Z after a 10 min settle): NO-GO at 27, cap stays 35.**
   The premise "the guild's coal is rock-limited, not Digger-limited" was wrong: the "27 Diggers, 1,727/h" hour ran the rounds code
   (4 Diggers working 3 rocks each, so 35 rocks were still worked). With plain home rocks (fleet.rs `home_rank` 1631/1848, gather.rs 141-150:
   the n-th Digger by name owns the n-th rock; rocks past the Digger count belong to nobody and are only a fallback when a home rock is
   dead) ore is Diggers x ~45/h. Table (guild coal, Mining xp/50; qm_in = coal notes from guild-site Diggers, desk-trades):
   | cap | Diggers | coal/h | ore/Digger-h | qm_in notes/h | QM coal stock | Smith xp/h |
   | 35 (07-08Z) | 35 | 1,670 (24 h of hours: 1,625-1,754) | 47.7 | 1,818 | 90 -> 37 | 101k |
   | 27 (11-12Z) | 27 | 1,175 (-31%; 5-min bins 984-1,500) | 43.5 | 1,264 | 62 -> 7 | 101k (steel 5.6k -> 5.1k, not yet down) |
   The 21 and 16 steps were not run (the rule stops at the first step under 1,650). The 8 Diggers cut were the 8 that had been refilled
   from iron/mithril when the revert deploy restarted the pod (10:42Z); each went back to mining, none to fishing: Oli Miller
   iron_rimmington 9.1k xp/h, Tam Cooper / Lux Delver iron_zoo 6.4k / 6.0k, Mae Delver mithril_lumbridge_swamp 1.4k, Juno Brewer / Pip Slater
   mithril_pirates_hideout 1.0k / 0.9k, and two Fishers: Max Forger fish_guild_harpoon 10.5k, Ned Delver fish_rimmington 4.6k. Cap back to 35
   (the 35 rocks). Not measured: cap 36+; the per-Digger loss is not crowding (43.5 at 27 vs 47.7 at 35, so there is no crowding to relieve).

   **Why the control Diggers made +40% (analysis 2026-12-16, snapshot rows; no code shipped, sha none).** Not a loop change: for a Digger
   outside the rounds the trial diff is the same single OpLoc (`timeout 30`, `resend 3`, no WalkNear since `avail.len() == 1`), and its
   time split is the plain hour's (mining 75.1% / walking 13.9% / thinking 6.8% / desk 1.7% control vs 74.8 / 12.0 / 7.5 / 1.4 at
   07-08Z). The site is rock-limited at ~48-50 ore per rock-h: 07-08Z 1,687 over 35 rocks (48.2), trial 1,740 over 35 rocks (49.7, +3%),
   so per Digger 48.2 -> 64.4 is 35 -> 27 Diggers sharing the same coal. The 12 rounds rocks stood mostly idle (the 4 rounds Diggers
   made 223 ore/h from them), and the controls worked them: 136 of 669 control mining snapshots (20%) were beside a set rock, which is
   no control Digger's home. So "18.8 ore/rock-h" above is the rounds Diggers' ore only and understates those rocks. The 27-Digger plain
   hour (1,175) lost because roaming Diggers (`home_dead`) are sent to the unowned rocks (8) and never to an owner's rock.
   One-rock ceiling (content: respawn `100*(4000-players)/4000` = 93 ticks at 274 online, ~88 at ~480; first roll `rate` ticks after
   the click, then every `rate+1`; p = stat_random(16,100) ~0.32 at level 78; click latency after respawn ~3.5 ticks = a resend every
   3 s (5 ticks, `still` 1.2 s) + 1 tick read): bronze (rate 7) 24 ticks to mine, cycle 113-121, ceiling 50-53/h; rune (rate 2) 8
   ticks, cycle 97-105, ceiling 57-62/h. Measured plain 07-08Z: bronze holders 48.7 (25 Diggers), rune 58.7 (7): 94-98% and ~100%
   of the ceiling. The control Diggers made 62.0 (bronze) and 70.2 (rune), 120% of it, which one rock cannot give: they mined other
   rocks too. Click latency is worth at most 2.5 ticks of ~115 (2%); a perfectly scheduled site is ~+7% (35 x ~52 = 1,820-1,860).
   Not a +15% lever by any change of the click/resend/walk loop; no baseline/after run was made. The one per-rock lever is the pickaxe:
   27 of the guild's 42 Diggers still carried bronze at 12Z (7 -> 14 rune holders since 07Z, orders in flight, ledger 09a451e7;
   Nurmof restocks 1 rune per 700 ticks), all-rune is ~58/rock-h (+12-20%). A before/after on any guild change must allow for that
   drift. Not verified: per-rock ore (snapshots every ~95 s cannot attribute ore to a rock; pair-wise only 17-39% of time shows a
   Digger on one rock at both ends), the `home rock timed out 3x` rate per window (logs gone), the world player count in each hour.
   Open finding, not touched: `OpLoc` timeout 30 s (50 ticks) against a 93-tick respawn makes every cycle 1-2 timeouts, and a bronze
   Digger with a long mining time (~8% of cycles over 90 s) trips `HOME_FAILS` and roams for 10 min.

   **Rock pooling (2026-12-16, 1877d8e0; coded in task/gather.rs `pool_pick`; kept at cap 35).** While a Digger's home rock is empty it mines the
   nearest live rock within 8 tiles that no other bot holds (owners claim their rock while working it; a pooler claims the rock it takes;
   ties by lowest key); the owner returns the step its rock stands. Windows are 60 min after a 10 min settle; guild coal = Mining xp/50.
   | window | cap/Diggers | guild coal/h | ore/Digger-h (bronze / rune) | mining / walking % | all coal sites/h | Smith xp/h | qm_in notes/h | QM coal stock |
   | baseline 12:05-13:05Z | 35 / 33.9 | 1,706 | 48.0 / 54.0 | 69.2 / 12.8 | 2,324 | 103.5k | 1,822 | 9 -> 40 |
   | A pooling 13:16-14:31Z minus 13:40-13:55 (a second hot reload, desk fix 3e5e4e53) | 35 / 33.0 | 1,728 (+1.3%) | 48.0 / 58.7 | 80.3 / 8.6 | 2,391 | 109.9k | 1,912 | 154 -> 237 |
   | B pooling + cap 27 (acdd32b6) 14:47-15:47Z | 27 / 26.4 | 1,789 | 54.9 / 83.8 | 71.6 / 14.2 | 2,482 (+6.8%) | 113.1k | 1,873 | 106 -> 5 |
   A passes (not lower, walking share down 4 points) but the gain is small, and the pickaxe mix drifts (bronze holders 23 -> 22 of ~37 in A, 15 of 29 in B), so bronze
   ore/Digger-h (48.0 -> 48.0 in A) says pooling alone added ~nothing per tier; rune 54.0 -> 58.7. B holds guild coal at 27 Diggers (1,789 >= 1,650, Smith xp up),
   but total coal across the coal sites rose 6.8% (< the 8% bar; the other coal sites have only 13 rocks, all taken, so the 8 freed Diggers cannot add coal: they went to iron_zoo/iron_rimmington/mithril, not fishing) -> cap restored to 35 by the rule. The 27-Digger result is the news: pooling makes the guild rock-limited, so the 8 Diggers are free for other ore at no coal cost; not tried: cap 30-ish, or a bar on guild coal + total ore.
   **Correction (2026-12-16, pool-fix): there was no 4x regression.** The "40 in 98 min, then 79 in 49 min" came from truncated pod stdout. The events log
   (`/app/.tui/metrics/events-*.jsonl`, complete: 8,131 distinct lines over 2 days) gives the guild's "home rock timed out 3x" per hour (rocks matched to
   `coal_falador_underground`'s locs): 102 (15th 06-12Z), 114, 124, 125 (16th 00-10Z), 111 (baseline 12:05-13:05), **70 (A, pooling, cap 35)**, **25 (B, cap 27)**.
   Pooling lowered it by a third; the rate is ~3.3/Digger-h before, 2.1 in A, 0.95 in B (fewer Diggers than rocks: a pool rock is always found). The
   suspected mechanism is false in code: `on_fail` returns early for any loc that is not the home rock, so a pool click's timeout never reaches `home_fails`,
   and `on_done` zeroes it after any finished action. What does feed the roam: at cap 35 `pool_pick` often finds nothing (every near rock held), the code falls
   through to the home click on the *empty* rock, whose 30 s timeout is shorter than the ~56 s respawn, so each wait counts. Fix (task/gather.rs): the home
   click records whether the rock was empty (`home_empty`); such a timeout counts toward `home_waits` (roam at WAIT_FAILS 6, a rock that never respawns)
   and not `home_fails` (3). POOL_TIMEOUT stays 12 s: it bounds how late the owner is back at a respawned rock and does not touch `home_fails`.
   **Result (13d97fd0, hot-reloaded 16:06Z; measured 16:16-17:16Z after a 10 min settle, cap 35, pooling on): kept.** Guild "home rock timed out 3x": **0/h**
   (111 baseline, 70 A; other sites 28/h, so the log is alive). Guild coal 1,887/h (A 1,728, baseline 1,706; +9%), all coal sites 2,631/h (A 2,391); mining 69.5% /
   walking 10.4% of Digger time. The gain is the pickaxe mix, not the change: per tier bronze 47.8 (A 48.0), rune 58.3 (A 58.7) ore/Digger-h, rune holders 12 -> 19 of 35
   (bronze 21 -> 14). Pickaxe tiers (guild Diggers at window end, bronze/rune/adamant): baseline 21/12/2, A 21/12/2, B 14/11/2, post 14/19/1; all Diggers (88-ish)
   43/34/11, 40/36/12, 35/39/11. Not verified: the roam's own effect on coal (ore per tier is flat, so it is ~0 at cap 35), POOL_TIMEOUT (pool timeouts are not logged).

54. **Step the other ore sites the same way?** The guild result says a site's ore tracks its Diggers while each owns a rock, so check, one
   at a time with a 70 min window per step (measure: Mining xp/50 per site from .tui/metrics/snap-*.jsonl, plus qm_in hand-ins): coal at
   the swamp (7), Barbarian Village (4), Dark Wizards' Tower (2) and the iron sites (iron_zoo 11, iron_fight_arena 9, iron_rimmington 5):
   iron is 133k in stock, so iron Diggers are the likely surplus (each earns ~1-9k Mining xp/h at an iron rock and could fish at 6-12k).
   **Where 8 spare Diggers would add most (2026-12-16, snapshot rows 12:05-17:16Z; design only).** Per site, ore/h (rocks / Diggers / ore per Digger-h):
   coal guild 1,741-1,887 (35/35/50-53), swamp 341-395 (7/7/48-56), Barbarian 214-238 (4/4/53-59), DWT 85-112 (2/2/42-55); mithril falador 72-79 (5/4-5/15-18),
   swamp 40-73 (5/4-5/10-18), pirates 28-55 (4/3-4/9-20); adamantite swamp 15-17 (2/2/7-8), pirates 4-7 (1/1); iron fight_arena 1,475-1,622 (9/8-9/160-180), zoo 1,447-1,762
   (13/10-11/143-160), rimmington 607-1,547 (6/4-6/150-257). All coal/mithril/adamantite rocks have an owner; the only unowned rocks are 2-3 iron ones. QM stock (15:50-17:16Z):
   iron ore 125k (surplus), coal 5-240, mithril ore 0-3, adamantite ore 1-3, bars steel 4.2-6.7k, mithril ~930-990, adamant ~290: the short ores are coal, mithril, adamantite, and their
   bar stocks are flat or rising, so the chain is anvil-bound, not ore-bound: Smith xp is ~113k/h, of which the lead 53k, Hal's iron plates 32k, six furnace Smiths ~27k, the four 88s 0. Extra
   ore therefore adds bars, little xp, unless BAR_MIX moves (owner decision, see 52). Candidates (rock-limited rate ~50 coal, ~15 mithril, ~8 adamantite per rock-h):
   | rank | option (8 Diggers) | ore/h gained | useful? | blocker |
   | 1 | scorpion-side Mining Guild rocks: 3 adamantite (3035,9764 / 3042,9772 / 3042,9774), 2 mithril (3035,9771 / 3037,9773), ~8 coal (3037-3052, 9753-9777) | +24 adamantite (x2.2 of 20), +30 mithril (+20%), +400 coal (+15%) | all three short ores | king scorpions 2-3 tiles from the 5 best rocks (risk 135-161): 10-hp Diggers flee/die; owner decision (b) |
   | 2 | 2 mithril rocks (2628,3147 / 2629,3147), no hostile spawn within 6, 3 tiles from iron_fight_arena (+2 singles at 2641,3152 / 2652,3170) | +28 mithril (+19%), 2-4 Diggers | mithril | not a site (generator clusters of < 4); bank route for the arena is the iron haul, not checked |
   | 3 | stay at iron / fish | +1,100-1,400 iron (surplus), or 6-12k fishing xp/h | none for ore | none |
   | 4 | Al Kharid / hobgoblin / Karamja mines (mithril 7, adamantite 2-6) | up to +100 mithril | yes | scorpions/24 hobgoblins/no bank in reach: rejected 2026-11-25 |
   Recommend option 2 (small, no new risk class: a 2-rock site plus one Digger each, ~+28 mithril/h, +2-4 Diggers), and option 1 only if the owner accepts Digger deaths. The other 4-6 Diggers
   have no ore use now. Go/no-go for a cap-27 retest (guild 35 -> 27, 60 min after a 10 min settle, same pickaxe-tier mix noted): total useful ore = guild coal + other coal sites + mithril + adamantite
   (iron excluded) per hour. GO to keep 27 if total useful ore >= 98% of the 35-cap hour just before it AND no QM coal-stock drain below 50 AND Smith xp/h >= 97%; the cap-27 hour 14:47 gave 1,789 guild
   / 2,482 all coal (+6.8%) and Smith xp 113k, so it passes on the guild alone; the 8 freed go to option 2 sites, never back to iron. NO-GO otherwise; rerun with pickaxe tiers matched (rune-holder count within 2).
   (Per-Digger ore moves with the Digger count while the site is rock-limited, and with the pickaxe mix: see 53's 2026-12-16 analysis. Read
   ore per rock, not per Digger.) Look at ore per Digger-h first: a site well under the guild's 45-48 (rocks respawning slower than the owner's clicks) has Diggers to spare.

55. **Idle top-level Smiths smelt iron: NO-GO, reverted** (2026-12-16, 82200e86; revert below; ADR 2026-12-16 "Idle 88s to the furnace"). Step 1 numbers (snapshot rows, 6 h to 17:20Z;
   Smithing xp/h by index 5): xp lead Bo Smith (78) 48.7k, Hal Weaver (73, `iron_second`) 32.0k, six furnace Smiths (78-82) 4.3-4.6k each = 27k, the four 88s
   (Cora Miller, Nia Fisher, Zed Cooper, Zed Sawyer) 0 (a stray 209): total ~108k/h, flat for 11 h (hourly totals 99-117k). Time shares: 88s 72-79% "thinking",
   9-12% bank (the hand-back), 6-13% walking; Bo 31% walk / 17% wait / 16% smith / 10% desk; Hal 31% / 12% / 13% / 14%; furnace Smiths 33% walk / 25-31% smelt /
   13-17% bank / 8-10% thinking / 3-5% desk. 88 = `stock::top_level()`, the level of the stock's top piece (adamant platebody): `xp_lead` and `iron_second` skip a Smith
   there as "nothing more to gain", which is true of stock pieces, not of xp (iron smithing pays 25 xp a bar at any level). Bars: bar_anvil carried 1,255 (Bo) and 1,278
   (Hal) bars/h at ~23 ticks a trade (10% of an hour at the desk); anvil work is 1 bar a tick (5 ticks a platebody), so an anvil Smith's ceiling is the walk, ~75 ticks a
   trip of ~22 bars (about 1,700 bars/h), not the anvil. No slot limit: 5 furnace Smiths and 2 anvil Smiths were seen smithing in the same snapshot row. The iron-bar
   STOCK is the short thing: fleet iron bars 14.5k (03:50Z) -> 17k -> 1.0k (13:30Z) -> 0.5k now, flat for 4 h while Hal burns 1,278/h, so Hal now eats what the six furnace
   Smiths smelt (about 1,150/h); steel is held at XP_RESERVE (4,000) so the lead eats what is made over it. Smelting iron costs 4 ticks a try with 50% failing
   (`smelting.rs2` `randominc(1)`), so 8 furnace ticks a bar (12.5 xp) against 4 ticks for a steel bar (17.5 xp, 2 coal): iron is the coal-free smelt but 2x the furnace time.
   Options, xp/h added and what limits it:
   | option | adds | limit |
   | a1. 88s smith iron at the anvil | 0 | iron bars (Hal already takes every bar made); no anvil limit |
   | a2. 88s smelt iron at the Falador furnace (no coal) | +380 bars/h each = 14k xp/h each (12.5 smelt + 25 anvil) while an anvil has room: Bo and Hal have ~860 bars/h of headroom, so 2 fit (+28k), a 3rd adds the smelt xp (+4.8k) and a buffer | furnace ticks (8 a bar, walk 38 ticks a leg, ~50% smelting duty), anvil headroom, iron ore (125k = ~25 h at +2.3k/h) |
   | b. a 2nd/3rd `iron_second` | 0 | same iron bars as a1 |
   | c. 88s to another job | 0 Smithing; coal, mithril, adamantite rocks are all owned (54), fishing 6-12k xp/h of a skill nobody is short of | rocks |
   Chosen: a2, 3 of the 4 88s (`flip_idle_tops`, `TOPS_TO_FURNACE` 3, one 88 stays at the anvils for the bar runs' level and the hand-backs). **Expected (written before
   shipping):** total Smithing xp/h 108k -> 125-145k (+15-35%), the three 88s ~10-14k each, Hal and Bo unchanged (+-5%), iron bar stock rising from 0.5k (the buffer that
   keeps Hal fed), coal use unchanged (they take coal packs first like the six; coal is all consumed already), qm_iron desk +50 trades/h of ~26 ticks (about 35% of an hour).
   GO at total >= +10% with the lead within 5%; else revert (set `TOPS_TO_FURNACE` 0 and redeploy; the three 88s stay at the furnace: a flip is not walked back).
   **Result (82200e86, deployed 17:29Z; 60 min before 16:29-17:29Z vs 60 min from +10 min, 17:39-18:39Z): NO-GO.** The three 88s did smelt (Cora 4.6k, Nia 4.0k, Zed
   Cooper 2.9k xp/h, 38-45% "use ore on furnace", qm_iron desk 1,668 -> 3,317 notes/h) but total Smithing xp/h fell 102.9k -> 100.9k (-2.0%): Hal Weaver 31.4k -> 14.6k
   (10-min buckets: 36.5k, then 11.3, 12.0, 5.7, 7.8, 15.6 from ~20 min after the flip), Bo Smith 43.0k -> 46.0k (+7%), six furnace Smiths 27.1k -> 28.1k. bar_anvil moved
   2,530 -> 1,807 bars/h; "bar run waits: no anvil Smith is short" 49 -> 1 (the anvils were short of bars after, not before). Iron bar stock (fleet count) 744 -> 538, then
   375 -> 273, steel 3.4k -> 4.4k then 4.6k -> 6.2k (rising: the lead is held at XP_RESERVE), mithril 944 -> 1,001, adamant 293 -> 288 (flat); QM coal avg 196 -> 122 (min 8 -> 0);
   QM iron ore 126.1k -> 124.9k, then 124.4k -> 122.6k (-1.2k -> -1.8k/h); bar_anvil timeouts 0 -> 4 and declines 0 -> 2 in the hour. Cause not proven; what the log shows:
   the new furnace Smiths became the iron (and steel) bar keepers (`bar_keeper_for` picks the furnace Smith holding the most; 253 "carry keeper" lines today, Cora, Nia and
   Zed carrying 99-179 bars an hour in runs of 15-16) and a keeper's carry is a walk to the courier's spot away from the furnace, so the bars the 88s smelted reached the
   anvils in small runs while 7 of 9 furnace Smiths showed `bar_dry`. Also confounded: the iron buffer (14.5k) was gone before the flip, so Hal's drop may be partly the end
   of the stock (before-hour bar flow: ~1,050 bars/h smelted + a few hundred stock, unproven); no control hour. Lesson: the limit on iron bars to the anvils may be the keeper's
   carry (bar_note, one keeper per bar type, 15-60 bars a run), not smelting; measure bars smelted per hour per Smith (no counter exists: add one) and the keeper's carry
   time before adding smelters. Reverted: `restore_flipped_tops` puts a furnace Smith at the top level back on the anvils (only the three were ever there).

56. **What limits bars reaching the anvils: steel crowds iron out of the furnace** (2026-12-16; counters f21a9526, steel cap below; ADR 2026-12-16 "Steel stops at 3,000 ahead").
   Counters first (`barflow.rs`, a `DIAG bar flow` line every 10 min: bars smelted per Smith and type, `bar_note`/`bar_anvil`/`bar_out` trades, bars and ticks per bar, bars held per side).
   **Task 0 (revert): Hal Weaver did NOT recover.** 10-min buckets after the revert deploy (18:44Z, hot reload): Hal 15.6k (18:30), 13.2k, 2.1k (18:50), 2.9k, 1.4k, 0.0k (19:20); total
   Smithing xp 100k -> 74-80k (Bo 48-53k, six furnace Smiths ~27k, 0 for the 88s). Pre-trial hour 16:29-17:29Z: total 102.9k, Hal 31.4k. The iron bar stock was not what ran out
   (it was 14.1k at 00:00 and ~0.3k from 13:00; the stepwise drops in `qm.bars.iron` are keeper stacks riding in the couriers' packs).
   **Counters, 19:00-19:30Z (3 windows of 10 min; per hour):** smelted iron 216 / 48 / 108, steel 672 / 1,308 / 1,344, mithril 222 / 84 / 30, adamant 72 / 24 / 0 (the six furnace Smiths each
   130-310 bars/h, 24-27k smelting xp). Hops, iron: smelted 48-216/h = `bar_note` 27-33 per 10 min (20 a run, 2.1 ticks/bar in the window) = `bar_anvil` 8-36 per 10 min; furnace side holds
   7-33 iron bars (keeper 4-14): **the transport is not the limit for iron, the smelting is** (nothing waits at the furnace; the keeper's runs are small because the bars are few).
   Steel: smelted 1,344/h, `bar_anvil` to Bo ~1,080-1,440/h (30 bars a trade, 0.5 ticks/bar), steel stock 6.3k (18:30) -> 8.1k (19:00), furnace side 3.8-4.8k, couriers carry 1.2-2.3k notes.
   Cost per bar of Smith time (6 Smiths x 6,000 ticks/h = 36k ticks over ~1,500 bars): about 24 ticks a steel bar (a 9-bar trip), 21 an iron bar (13.5-bar trip; 8 furnace ticks with 50% failing + the walk, 41 tiles each way).
   **Cause:** coal rose when the guild rocks were pooled (d030f3f3, 1,887 coal/h; QM coal 2-120 before 16:00, 120-500 after), so a steel pack is always full at the QM desk and `pick_recipe` takes steel before iron.
   Steel is made at 1,344/h, smithed at ~1,080/h (Bo), so steel piles up (+1.2k/h) while iron falls from ~1,100/h (13:00-17:00: Hal ate 1,270/h with the iron stock flat) to 50-200/h. A steel trip nobody
   smiths is 157 Smithing xp in ~215 ticks, an iron trip with Hal smithing it is 506 in ~290.
   Options (bars/h to the anvils, xp/h, limit):
   | option | iron bars/h | xp/h | limit |
   | (a) bigger/direct keeper hand-offs, pooled runs | +0 (nothing waits at the furnace: 7-33 bars; the first run is 20) | 0 | none now; it matters only once iron smelting is 600+/h (6 banks, one run at a time, cycle 430-590 s) |
   | (b) iron smelters at Al Kharid (furnace 3272,3185, bank 3270,3168: 25 tiles, 13 ticks; Falador 41 tiles, 21 ticks from full energy) | +19% per dedicated smelter (~410 vs ~490 bars/h) | +3-4k | ore and coal notes sit at Falador (QM), the keeper spot and the courier walk go 252 -> 358 tiles: re-plumbing, not worth it |
   | (c) more smelters (the 4 idle 88s: +67% smelter time) | +~600 once steel is capped | +20k | owner's "furnace or anvil" rule (the 82200e86 flip was in the steel crowd-out period; see ADR); do after the steel cap |
   | **(d) steel stops 3,000 ahead of the lead** (`STEEL_AHEAD`) | 50-200 -> ~1,000-1,400 while the 8.1k steel stock burns down (about 1-2 h), then ~300-500 | +20-30k now, +7-10k sustained | the furnace time; none for coal (unspent coal piles up in the QM) |
   **Chosen: (d).** It needs no owner decision (the mix, the reserve and the roles stay), no coal. **Expected (before shipping):** from the 19:00-19:30 state (total ~76-80k, Hal 0-3k), total Smithing xp/h 76-80k -> 100-110k in the
   hour after a 10 min settle, Hal 0-3k -> 20-32k, the lead 48-53k within 5%, steel smelted 1,344 -> ~0/h, iron smelted 100 -> 800-1,400/h, steel stock flat or falling (not +1.2k/h), QM coal rising (+1-2k/h),
   QM iron ore -2 to -3k/h (limit 3k/h), no bar stock falling faster. The pause ends when the stock is within 3,000 of the lead's reserve: then iron falls to ~300-500/h (see ADR).
   **First deploy (081354f4, 19:30Z) did nothing:** the cap read `bar_counts` (the Smiths' packs and banks) = ~6.2k while 2.2k more steel rode in the couriers' packs, so it was under keep+3,000 and steel stayed at 966-1,206/h
   (windows 19:40-19:50). Fix: `bar_counts_with_couriers` (bars and notes in the couriers' packs count). Measured from the second deploy.
   GO: total up >= 10% with the lead within 5% and no bar stock draining faster; else set `STEEL_AHEAD` to `u32::MAX` (counters stay).
   **Result (7a91d915, deployed 19:58:53Z; 60 min before 18:58-19:58 vs 60 min from +10 min 20:09-21:09; pre-trial 16:29-17:29 for reference): GO.** Smithing xp/h (index 5):
   | | before 18:58-19:58 | after 20:09-21:09 | pre-trial 16:29-17:29 |
   |---|---|---|---|
   | total | 74.4k | **93.3k (+25%)** | 102.8k |
   | lead Bo Smith | 42.5k | 49.7k (+17%) | 42.4k |
   | Hal Weaver | 3.2k | 23.8k | 31.7k |
   | six furnace Smiths | 25.8k | 18.7k (steel xp gone) | 27.3k |
   Counters (per hour, 10-min windows after the settle): iron smelted 590-1,270 (mean ~1,000; before 108-216), steel 0-54 (before 966-1,344), mithril 84-360, adamant 0-54; `bar_note` iron 40-299 per 10 min (mean ~150, runs of 17-21, 5-8 runs per 10 min), `bar_anvil` iron 40-227 per 10 min (mean ~150 = ~900/h; before ~0-34), steel to the lead 120-240 per 10 min
   (~1,100/h, from the couriers' packs: carry 1,833 -> 676); furnace side iron 20-293 (rising to 293 in the last window: one mithril run of 449 notes held the single bar-run slot and iron deliveries fell to 40 for 10 min).
   Desks, 60 min before -> after: bar_anvil 41 trades 1,656 bars (3 not ok) -> 62 trades 2,157 bars (3 not ok); bar_note 18 trades 1,827 notes (2 not ok) -> 40 trades 1,000 (0); qm_in 92 -> 105 trades (2 -> 0 not ok); qm_iron 14 trades 1,208 notes -> 26 trades 1,694 (0 -> 2 not ok);
   ticks a trade 20-30 throughout. Bar stocks (Smiths' packs and banks, 20:15 -> 21:00): iron 339 -> 453 (+), steel 6,722 -> 6,690 (flat; before 6,830 -> 6,670), mithril 970 -> 883 (before 999 -> 860), adamant 240 -> 252 (before 291 -> 243): none drains faster. QM coal 12 -> 2,316 (the unspent steel coal piles up),
   QM iron ore 120.2k -> 118.1k (-1.4k/h, limit 3k/h).
   **Read it as a transient plus a lower steady state.** The hour is the burn-down of the ~2k steel in the couriers' packs and the 8k stock: steel smelting is paused until the fleet's steel (with the couriers) is back under keep + 3,000; then the six smelters make steel at the lead's use
   (~1,100/h, ~24 ticks a bar) and iron falls to ~300-500/h (Hal ~10-14k, total ~85-90k). The 16:29-17:29 hour (102.8k) is out of reach with coal this plentiful: smelter time, not coal, is what limits (6 Smiths x 6,000 ticks = ~1,500 bars/h at 21-24 ticks a bar).
   Not verified: the steady state (needs a window after steel resumes; ask for the DIAG lines from ~23:00Z), a 24 h run, whether a 2nd bar-run slot is needed once iron is 1,000+/h (the mithril-run dip above), the stack share of Hal's cap (his bar_anvil trades are 60 bars; ceiling ~1,500/h).
   **Next lever (owner/agent, not done):** more smelter time (the four idle 88s flip, ADR 2026-12-16 "Idle 88s to the furnace" + this ADR), now that extra smelters would go to iron, not excess steel; and a second concurrent bar-run slot.

**55/56 retest: the idle 88s smelt again, with steel capped (2026-12-16/17; bffdd596 flip, deployed 21:29:23Z; reverted b4a7c944 at 23:56Z): NO-GO under the rule set before shipping.**
Baseline (60 min before the deploy, 20:29-21:29Z; steel was capped: steel smelted 22/h): total Smithing xp/h 89.6k (Bo Smith 49.2k, Hal Weaver 21.1k, six furnace Smiths 18.7k, the four 88s 0.6k). Bars smelted per hour 1,217 (iron 1,012, steel 22, mithril 170, adamant 13); to the anvils
1,969/h (iron 751, steel 864, mithril 354); QM bars iron 339 -> 403, steel 6,722 -> 6,680, mithril 970 -> 764, adamant 240 -> 252; QM coal 960 -> 2,699 (rising); iron ore 119.9k -> 117.9k (-2.0k/h).
**Expected, written by the brief (not recorded here before shipping):** +3 smelters = +750 bars/h, total +15-20k, Hal ~30k, lead within 5%. Corrected from the counters before deploying (6 smelters made ~200 bars/h each, not 250): about +550 bars/h, total +10-19k.
| per hour | baseline 20:29-21:29 | after 1: 21:49-22:49 | after 2: 22:50-23:50 |
|---|---|---|---|
| total Smithing xp/h | 89.6k | 101.6k (+13%) | 104.2k (+16%) |
| lead Bo Smith | 49.2k | 44.2k (-10%; one 27.5k bucket at 21:49-21:59, the steel run, then 43-55k) | 49.4k (+0.4%) |
| Hal Weaver | 21.1k | 20.6k | 19.0k (buckets 2-32k) |
| six furnace Smiths | 18.7k | 24.0k | 21.4k |
| the three flipped 88s | 0.5k | 12.2k (4.1k each) | 11.2k |
| bars smelted/h (iron / steel / mithril / adamant) | 1,217 (1,012 / 22 / 170 / 13) | 2,215 (977 / 1,078 / 139 / 21) | 2,060 (1,169 / 695 / 184 / 12) |
| bars to the anvils/h (`bar_anvil`) | 1,969 | 2,089 (iron 825, steel 1,264) | 1,893 (iron 724, steel 715, mithril 365, adamant 89) |
| QM coal (stock) | 960 -> 2,699, min 960 | 2,066 -> 791, min 258 | 490 -> 20, **min 6** |
| QM bars iron / steel / mithril / adamant, start -> end | 339>403 / 6.7k>6.7k / 970>764 / 240>252 | 384>406 / 6.2k>6.3k / 846>953 / 253>264 | 432>917 / 6.3k>6.9k / 972>1,003 / 248>**181** |
| iron ore | -2.0k/h | -2.7k/h | -3.0k/h |
What happened: the smelters did what was asked (9 smelters, 4,000-4,400 xp/h each, the three 88s smelted from the first window) and the six-smelter limit moved: smelted bars 1,217 -> 2,060-2,215/h (the nine smelters are full: ~2,200 bars x ~24 ticks = 53k of 54k ticks). But the cap released at about 21:39 (steel fell back under keep + 3,000 as the lead
burned it), so the extra smelter time went to steel (22 -> 1,078/h, then ~700 as coal ran out), not to iron: iron smelted stayed ~1,000-1,170/h and iron to the anvils stayed 724-825/h (baseline 751). **All of the gain is smelting xp** (+17k from smelters at the furnace); the anvil Smiths' xp (Bo + Hal) went 70.3k -> 64.8k and 68.5k. Hal did not come back (19-21k vs 31k before the flip trial) and
**that is not an iron-supply limit now**: iron bars piled up (QM iron 432 -> 917 in hour 2, 1,920 iron/h smelted in the 23:29 window with 12 bars delivered), Hal smithed exactly what was delivered while holding ~250 iron on the anvil side, and his log is "SUPPLY handover blocked: 1 wares held, owner ... has room 0" / "waited 315 s at the desk with 1 wares, no trade". Likely suspect (not proven): his hand-over of wares to the couriers, not bars or smelter time. Coal is the second limit: with steel on, QM coal drained to ~0 (steel needs 2 coal a bar), and the Smiths fell back to iron.
Counters for the two questions in the brief (full log from 21:29Z, 107 "carry keeper" lines): keeper duty is spread: Zed Cooper 19, Cora Miller 15, Una Wright 13, Vera Hewer 12, Nia Fisher 12, Cy Chandl 11, Rhea Mason 9, Una Tanner 8, Tia Glazer 8 (the three 88s 43%, 33% by share); per-Smith smelted/h of the three (114-312) equals the six (144-324): keeper duty cost no visible smelt time, and there is no case for preferring the original six.
The single bar-run slot: 46 "bar run waits: another courier is on a bar run" in 2.5 h (13 "no anvil Smith is short"); the iron delivered matched the iron smelted until the 23:29 window (12 bars delivered, 1,920/h smelted, one mithril/adamant run in the slot), so the slot costs bursts, not the average; not built (a second slot needs a second bar_note desk).
Go/no-go (set before shipping: total >= +10%, lead within 5%, bars to the anvils not lower, no mithril/adamant stock draining faster, QM coal not at 0): hour 1 fails the lead (-10%, a steel hand-off transient but still outside 5%); hour 2 (an extra read I added, so not a clean test) passes total and lead but fails bars to the anvils (-4%), adamant (248 -> 181, baseline +12) and coal (6). Neither hour passes: reverted. Not decided by me: whether smelting xp alone is a win (see ADR).
**Revert check (b4a7c944 deployed 23:56Z; 00:00-00:18Z, 18 min, short):** total Smithing xp/h 102.9k, Bo Smith 50.6k, Hal Weaver 23.9k (21.1k baseline), six furnace Smiths 4.1-5.6k each; the four 88s at the anvils with 0 xp. QM coal stayed 0-64 (min 0) after the revert, so coal ~0 is the steel-on state with six smelters too, not only the flip; steel stock 6.9k -> 5.2k, iron ore 110.4k. Not a steady state (steel is still burning down).

## Later

- Shilo Village bank for nature (user idea, 2026-11-26): ~60 s from the ruins, no fare. The gate needs Shilo Village
  complete (Jungle Potion first, Agility 32 for the crack, Nazastarool 68-93, chisel Crafting 9); every hauler banks there,
  so a Steel crew would haul, not the level-3 Feeders. Gus Steel already has Jungle Potion; check the Steels' Agility.
- Nature runes walk the jungle in crafter 2's pack (up to 2,000, RUNE_BANK_AT_NATURE): against rune-training-safety once the
  line runs. A rune relay (crafter 2 → Ferry → hauler) or a lower cap.
- A `crafter2_line` control override (park the line on air while haulers can't survive); today it falls back only when the
  talisman is gone.

- Fish balance (from d877925): the pantry's raw stock sits near 0 while its cooked stock is ~71k. The guild is Fisher-bound,
  not Cook-bound. Add guild Fishers only if cooked demand (giants, shifts, quests) ever outpaces the 71k stock; otherwise
  move surplus guild Cooks back to fishing.

- Nature runecrafting (Runecraft 44, Karamja altar) once enough nature talismans are banked (~6/day).
- Law runecrafting (Runecraft 54, Entrana: no weapons/armour; travel unequipped).
- Host metrics DB stale since 11-20 (agents can't read hp traces from the host; pods have their own).
- Triage per-bot counts for desk-fail clusters (the watchdog can't tell 1 bot × 13 from 13 bots × 1).
- Goblins-pen walk timeouts (229f9bb didn't remove all of them; low impact, 3 bots).
- chronicler StatefulSet at 0/0 (2026-12-09): intended, or left scaled down?
- About 40 mis-scoped fix-ledger entries (2026-12-09): re-scope or close them so the watchdog's verdicts mean something.
- The first sail attempt on the Karamja and Brimhaven boats (3b0c2ea1 widened the budget): rule out several bots on one officer and a leftover dialog.

## Done
- **Pantry blocked 100 min by one Cook** (2026-12-13; 85293263). A timed-out partner went straight back in line with no limit
  (pantry_out is Requeue::Always) and pantry_out is tried before pantry_in on the owner's one turn: Oli Forger timed out 280
  times and 21 Fishers waited. Three timeouts in a row now bench a partner 180 s on every desk (`note_timeout`). After:
  23 in / 23 out per 30 min. Not found: why Oli's window never opened (the timeout line now logs the partner's side).
- **Bars to Smiths that do not want them** (2026-12-13; dc0e2cd9). `anvil_bar_load` gave a queued Smith the courier's biggest
  stack whether it wanted that bar or not: three level-88 Smiths banked about 7,000 steel and 1,000 mithril while the xp
  lead held none. The load is now only bars the Smith wants. The lead: +14,950 xp in 30 min (about 2k per 20 min before).
- **Coin desk: a far Thief's walk** (2026-12-13; dfbdfdce). The turn timeout adds 450 ms a tile beyond 4. Two hours after:
  0 timeouts (70 before), Thieves' xp +3%, coins handed in 160k against 208k (not explained; the packs were not checked).
- **Trainer with no Bot record** (2026-12-13; 2b6f7c6c, steward.py). A closed-loop wait: Ada Chert potted for a Crafting 46
  order at 57 with no clay anywhere, because her level was never counted. Trainers without a record count for ninth-altar.
- **Slayer pens get the door trip** (2026-12-12; 0933fabb, 60 s gap). Bo Steel stood an hour outside the Dark Warriors' Fortress.
- **Smith chain stopped 2.5 h** (2026-12-12; 8d5250f6, fb708a91, 97674d97; found by the stalled-desk alarm). Three stacked causes.
  (1) Six pilots with shift windows 161-834 min off held all 17 kit orders; their wares filled the three couriers (room 0)
  and every anvil Smith stood "handover blocked": a pilot now orders only within an hour of its window (`KIT_AHEAD`).
  (2) The xp lead held 7 adamant bars under XP_RESERVE: nothing to smith, yet "has bars" kept it off the bar desk.
  (3) A level-88 Smith with a full pack wanted adamant, so the adamant courier owned the bar desk and the mithril/steel
  courier never served the lead. After all three: the lead +19,175 xp in 30 min (150 before). `DIAG smith idle` stays.
- **41 stalled-desk alarm** (2026-12-12; triage-gate.py `stalled_desks`). The gate prints `NEW stalled desk <pod> <desk>` once
  when a desk with 20+ trades in the last day has none for 90 min. It cannot tell a demand lull from a stall (first run
  flagged bread_out and food_out, both waiting for Steels to ask). The fish_guild chat-fallback KNOWN entry is removed:
  it had hidden the pantry's unanswered asks since 2026-12-09.
- **Pantry stalled 10 h; 39 chat asks after a reload** (2026-12-12; cf609fe8, 277353e8). The pantry owner's pack was full
  (17 junk slots: gems, runes, arrows), so `load_for` refused every partner while chat still answered "trade me"; it banked
  only when it held fish. Now clutter (under 6 free slots and a non-fish item) forces the notes bank visit. cf609fe8: the
  owner had ignored every off-shift Fisher's `wts raw` (pantry.rs `unserved`), so those asks always ran the full 120 s; a
  reload only lined the waits up. After both: 13 pantry_in and 4 pantry_out in 30 min, 0 `CHAT fallback` lines.
- **37 coin desk timeouts** (2026-12-12; diagnostic 17c5bc81 `desk coin_in: GIVER ... at the timeout`). Cause: the 12 s runs
  from the pick and includes the giver's walk; givers are picked up to 31 tiles out (radius 25, fleet.rs:2190) and ask
  only within 4 tiles (first ask 9-12 s after the pick). Steady state already meets the exit: 22-25 hand-ins and 1-5
  timeouts per 40 min; the bursts were hot reloads (item 39) and e440ce50. Tried cce213d5 (Thieves in line walk to the
  Treasurer): 0 timeouts but 13 hand-ins in 36 min, reverted 95c124d5. If it matters again: start the 12 s at the
  giver's first ask, and measure hand-ins, not timeouts. Unproven: an old `:tradereq:` may shadow the current giver's.
- **36 Warriors pen "I can't reach that!"** (2026-12-12; farm.rs door trip, 4c00a14c + 772dfe5a). The palace's inner room has
  shut double doors (1506/1508); a refused fighter stood 1-3 tiles from a warrior across the wall and barred it 10 min. Now
  a refusal Travels onto the npc's tile once per 20 s (webwalk opens the door) and lifts the bars. Measured 40 min:
  warriors 421 kills/h (205 before), goblins 590 (about 430; its hut door 1530 too). e16554cb (pick a walkable npc first)
  measured flat: `within_walk` passes those doors at short range, so `walk_near` does not separate the two sides.

- 2026-12-12 **Ada and Bo Steel's 4 s trips** (BACKLOG 34; efc3fcca). Not a retreat loop: the tick chased an ice warrior north,
  the planner pulled the fighter back whenever it stood over 4 tiles from the camp. The camp Travel now follows only a
  real no-target hand-back (at most one per 5 min). 0 short trips in 15 min (was ~50). Their xp/h is still to read.
- 2026-12-12 **Runelord's long cycles** (BACKLOG 23, partly; 41bd40f8). 6 h, 4,976 trades, 13 cycles of 20+ ticks, ~67 ticks/h:
  maze ~20, a partner in an event while the desk waited 12 s ~18 (fixed: the giver drops its spot, the desk drops a
  partner that left), no cause logged ~11, event + declined trade + reset ~9, own plant ~8. Rate 167.7k after.
- 2026-12-12 **Two reverts.** 0fbc3d59 (unreachable bar keyed to the npc's tile: warriors 227 -> ~143 kills/h; reverted
  f8cf4f58) and e440ce50 (ToOwner desk picks the near giver first: coin_in 4 hand-ins against 64 timeouts, one near Thief
  re-picked 27 times; reverted aebec02c). Both came from small samples: log the cause first.
- 2026-12-12 **Combat xp in the snapshot rows** (BACKLOG 32; d600710c): `xp_total`, `xp_combat` on every row; score.py rates
  Steels and shifts. swarm-rc still needs the deploy.
- 2026-12-12 **Death Plateau banked its own pickaxe** (2895baf1): `death::KEEP` lacked 1265; Mae Steel looped at Edgeville for
  45+ min, then went on to the supply steps.
- 2026-12-12 **Steels bank loot at a full pack, or at 2 free with food low** (26f49db5). Bank trips 3.65 -> 2.63 per
  Steel-hour in 31 min, move share 55% -> 59%: not enough, see item 33.
- 2026-12-12 **Frozen after a shift** (BACKLOG 25/29; 638056bb, found with the STALL line of 04cd8985/2465f773). About 20
  Fishers and Diggers stood in their shift pens for 8+ h, silent: `Unwield { until: Has(obj) }` was done at once when the
  pack held a second copy of the worn piece. Unwield now ends only when the piece is off. Five sampled bots had the kit
  off and were working within minutes. Digger idle 28% -> 17%.
- 2026-12-12 **Shift fighters read as idle** (04589634). The snapshot's xp has no combat skills, so a shift looked like
  "thinking, no xp"; the state is now "combat shift". Fisher idle 27% -> 3.5%, mostly relabelling: earlier idle figures
  for Fishers and Diggers were overstated by the bots on shift.
- 2026-12-12 **Thieves** (BACKLOG 24; c2e5945e). One timed-out pick barred the shared mark for every Thief for 10 min; with
  all marks barred the plan walked to where the bot stood. Now the mark barred longest ago is taken. Snapshot rows, 15
  min: pickpocketing 19% -> 73%, no action 64% -> 8%, median Thieving 897 -> 2,819 xp/h, 66k -> 206k for 73 bots.
- 2026-12-12 **A full pack earning a fare** (a523e276; the fleet side of 489dbd18). Cora Thatch, Bram Thatch and Cy Potter
  picked pockets at Lumbridge with full packs and 0 coins; they held 3-21 coins minutes after the reload.
- 2026-12-12 **Scoreboard, first cut** (BACKLOG 26; 121eff30 and later: bots/tools/score.py). 2026-12-11: fleet pod 32% work /
  41% idle, wood pod 82% / 6%, RC pod 53% / 4% with 39% moving. Still open under 26: goods moved for the jobs with no
  xp, the docs/XPH.md ceiling, one army number per day on the site.
- 2026-12-12 **Woodcutters' shafts -> headless arrows** (BACKLOG 12; 2f0e5b0c). Measured live: Eli Steel gave Sam Forger 5,000
  feathers at Edgeville; 5,000 headless arrows and 5,000 Fletching xp in 1,066 s = **16.9k xp/h** (15 arrows about every 5.6
  ticks, not "no delay"). That is below a Woodcutter's own 18.6k xp/h median, so it is an arrow supply, not an xp gain.
  The giver never started while fighting in a dungeon pen; 2f0e5b0c stops new fights while an entry waits and lets a
  dungeon pen count as ground. Route: fleet skill, references/gathering-fletching.md.
- 2026-12-12 **Runelord's strange plant** (BACKLOG 8; e81e5ce4). Already met by 64e020a2/008b0047: in 4 h his own plant cost
  1 tick. The leak left was someone else's plant (17-tick cycle); a bot told "isn't ready" now claims it. Longer holes in
  that window (47, 80, 132 ticks) are not plants: see item 23.
- 2026-12-12 **BankFerry stuck at Yanille** (BACKLOG 15; 489dbd18, be50815f). A fare-earning ferry with a full pack drops
  its loose essence first, and four callers no longer append a cross-map plain walk to the fare plan. Wyn Shale, Lux
  Dolomite and Beryl hold 42-72 coins and log no walk timeouts. Open: how they get west of the mountain (no log line).

- 2026-11-27 **A food source for the RC group** (BACKLOG 12; f7d9f11, 9f1e637, 81a8540, 6c74aab): noted hand-overs (handover.rs
  `"noted": true`; the fleet's food couriers give from `fleet::think`) moved 100 lobster notes each from Ada Chandl's Falador west
  desk to Quartz + 12 Feeders (13/13 done in ~3 min, 17.8k → 16.5k). The nature line carries 2 a leg (crafter 2: 4, eaten down
  to 2 in the temple; load 23), tick-eats (Eater + eat at base−6 on Karamja), waits at the bank without food; the 30-min
  waiver is gone; control `crafter2_line`. Live 00:03-01:21 on nature: **0 deaths** (was 9 in 100 min), 11 eats (Quartz at hp
  2-5 three times), Runelord xph60 146.2k, cycle 8.02, 0 LOGOUTs on 4 swarm-rc + 2 swarm deploys. New Feeders need their
  own entry (`split.food_short`: Ora Grit, Wyn Marble, Jo Jasper, Tia Onyx, offline).
- **Adamant smithing levels: xp mode for the lead Smith** (2026-11-26, 3739c56 + 810d19c + af795bb + 58490e7). All 4 anvil Smiths (73-76) sat idle with every stock piece at its raised target (Smith xp/h mean 1,489, 8 of 12 zero, over 4 min before). Now `stock::xp_piece` / `fleet::xp_lead`: the anvil Smith with the most xp smiths the dearest-xp bar's biggest piece (platebody), from bars over `XP_RESERVE` (adamant 300, mithril 1000, steel 4000); three bugs it exposed are fixed (a held claim's "Make 1" click beat the stock's "Make 10"; an open adamant order held the lead's bar run back; a full pack of bars queued at the bar desk for another kind). Live 17:21-17:48: Zed Cooper 1,370,589 → 1,415,151 xp = 99k xp/h (was ~0), 0 LOGOUTs on deploy. ETA at the stock's pace (31.8k steel + 2.1k mithril over reserve = ~1.3M xp; bars made ~600/h = ~25k xp/h after): Smithing 77 in ~35 min, 82 in ~13 h, 86 ~2 days, 88 ~3.5 days (bar-supply-bound: steel needs coal, so more coal Diggers speed it). Ledger job:Smith.

- **Webwalk counts overlapping aggressive npcs** (2026-11-26, efeb8e8, render v14): sturdy bots already summed per-spawn weights (risk 188 hp 60 over the plateau, refused at hp 30-38); the gap was fragile bots (hp<25), whose spawns all weighed 1 (plateau risk 94 < cap 330, jungle nests 90). Now a fragile bot weighs each spawn 16*maxhit/hp (min 1): plateau refused at hp 10 (1504) and 20 (752 > 330); hand boxes kept. ETA hp10 before>after: Lumb>Varrock 127>127, Varrock>Falador 128>128, Edgeville>Lumb 191>191, Falador>Edgeville 111>111, Varrock>air altar 29>29, Falador>Lumb 250>260 (risk 8>0), Ardougne>Karamja nature 199>227 (+14%, risk 90>184, still resolves); hp30 all unchanged. Deployed webwalk + swarm (0 LOGOUTs); swarm-rc needs the new image for its own certification graph (renders come from the service already).
- 2026-11-26 Digger shift uptake (e49208a): guild Diggers start at work underground (`start_place`), shift food asks the food desks via `questsupply::trip` (cooks' desk only after its fall back; `steel_tick` + `meet_tick` for shift fighters), postpone 20 -> 5 min, bones buried on shift (Prayer boosts), `farm.shifts` gains `open_non_hub` / `fighting_non_hub` / `idle[{name, why}]`. Measured before: 5 of 6 open non-hub windows fighting (83%, one instant snapshot; the 40% in the old note counted hub windows and earlier no-food postpones); after the deploy: 7 of 7, idle []. Digger shift xp/h: 2.3-4.4k per fighter in the first 3 min (noisy; not yet a settled >= 2.5k mean). Ledger job:Digger.
- 2026-11-26 Troll country in the webwalk graph (a42dc02, gen 14): 53 curated transports (Tenzing's doors, the stile, Harold's door out, troll rocks, ledges, arena, pass, stronghold stairs, prison doors) gated by Agility 15, worn boots (Req.worn) and %death_map/%troll_quest learned from the journal (quest::troll::learn). Routes from Burthorpe resolve to Dunstan 23t, Tenzing 59t, Saba 27t, Dad 148t; the stronghold/prison resolve per leg (a whole trip at t=20-30 is over a Steel's risk cap, 584 > 542). Live: Ned walked out of Harold's room (16 fails before), Ivo learned death_map 5; ledger quest:troll.
- 2026-11-26 Shift Fisher never unnoted its lobsters (f4d7f37): the first supply visit found no food and set `banked`; the pantry trade then paid notes, the bank step was skipped and the Fisher walked to the pen with notes. Now notes in the pack reopen one bank visit (deposit unnotes, withdraw food; log "SHIFT food: unnoted N"), plus a legacy banked-note path. Unit-tested (supply_ops); verify live by that log line.
- 2026-11-26 Runelord's trade closes after an event: measured, no code change. swarm-rc-0 window 6.3 h (since the 10:51Z reload): 4677 trades, idle 251 of 37667 ticks = 0.67% (exit ≤ 3% met); holes > 30 ticks: 4 (43-56 ticks, 0.44%), all triffid-plant episodes in the altar (npc 411; Runelord's own plant: he waits beside it ~27 s and re-picks every 2 s, which closes ferries' trades, "PANIC trade failed 3x, benching"; or a danger flee, 692381). The instrument is live under another wording ("event plan closes the trade", 8 lines on 11-26, 0 on 11-25; "we closed it" 11 in window); the old text "closes an open trade" never matched. Residual if wanted: pick Runelord's plant only in the gap after a craft, not every 2 s.

3. **Steels at Prayer 43 go to the giants first** (farm.rs pen dealing). With Protect from Melee flicked they take 0 damage
   there (Ivo: 531 blocked, 0 drain), so they need no lobsters. Deal 43+ Steels to the giants ahead of lower ones, and
   free hobgoblin and goblins slots for the others.
   Exit: every Prayer-43 Steel at the giants; giants food demand falls.
   DONE 2026-11-26 (5e179c6): 3 of 3 Steels at Prayer 43+ (Wyn, Ned, Ivo) at the giants ~5 min after deploy; they skip the food fetch.

- 2026-11-26 a046084 loot runner reserves the asked slots at answer time (promised to answered Steels until trade or ASK_WAIT). 60-min exit (0 "enough inventory space" refusals) pending the watchdog.
- 2026-11-26 d5bab57 guild spend cap 1.5M → 3M (user).

- More Cooks for the guild (2026-11-26, d877925): measured 9 guild Cooks (needs Cooking 45 + Fishing 68), 0 guild Fishers with Cooking 45+, pantry raw stock 0 (starved, not piling; cooked 71k). Cheapest lever: `train_cooks`, up to 3 Rimmington Cooks (Cooking 91, Fishing 13-49) fish to 68, then `tier_cooks` drafts them. Live: guild Cooks still 9 (training takes hours); exit (10+) pending.
- **6b Quest supplies beyond trout** (4b8fdff, 2026-11-26): a bread Baker (`bread_run`, a drafted Rimmington Cook; Ardougne baker, Treasurer coins) serves Death Plateau's bread at `bread_out` beside the trout desk (questsupply.rs); `produces(BREAD)`. Audit: no other quest spec fishes or cooks (the rest are single shop buys), so death is the only need declarer. Live: Ren Fisher drafted, 0 `supply: ... itself` lines since deploy, first bread served not yet seen (Baker walking to Ardougne); watchdog checks ledger quest:death.

57. **The next limit after the 88s' flip: the bar-run slot, not Hal's hand-over** (2026-12-17; evidence from the 55/56 retest hours; counters and a second run slot below; ADR 2026-12-17 "A second bar run").
   The 55/56 retest entry above ends "the 88s' flip was reverted (b4a7c944)"; the coordinator re-applied it (e132a68a, 00:24:37Z) and it FAILED its guard (00:44-01:31Z total 53.6k, Bo 17.9k, Hal 1.5k) and was reverted at 01:31:08Z (0a929916): the nine smelters made 1,300-1,980 iron/h, 930 iron bars sat at the furnace side with 42 at the anvils, and the 6-smelter state recovered in 5 min (01:36-01:42Z: total 104k, Bo 59.7k, Hal 23.9k). That is the slot below, seen at its worst.
   **Hypothesis tested and refuted: Hal's finished wares do not limit him.** Hal Weaver (`iron_second`) smiths iron platebodies and BANKS them (`DepositAll(1115)` at the booth, ADR 2026-12-16 "Iron for Smithing xp": `STOCK` has no iron piece, so `wanted` is false and no courier ever
   carries them; nothing to drop or sell, and nothing about loot or gear changes). What he holds at the desk are book wares (iron axe 1349, 1309, iron full helm 1153, one mithril platebody 1121 for 58 min on 20:46-21:44Z): "handover blocked ... room 0" appears
   ~30 times a day and is real (the three couriers' packs hold 19-23 slots of runes, food, coins and bar notes and COURIER_RESERVE is 7, so `courier_room` is 0 for hours) but a blocked hand-over returns None and the plan goes on smithing; the "resting" branch (150 s wait, 300 s rest) logged 5 times in 24 h
   (~12 min of 24 h). Hal's xp is **25 xp x the bars delivered to him**: 20:29-21:29Z `bar_anvil` 35 trades 846 bars -> 21.1k xp/h (measured 21.1k); flip hour 2 (22:50-23:50) 724 bars -> 18.1k (measured 19.0k); his `thinking`/flat-xp rows (21:14-21:18) hold 0 iron bars.
   Per-trip state shares (snapshot rows, ~38 a hour): Hal baseline 32% "at the desk" (the bar desk, waiting for bars: his pack holds 0-1 bar), 21% travel (anvil <-> booth, 14 tiles, 27 bars = 5 platebodies a trip), 18% thinking, 18% bank, 5% smith; flip hour 2: 50% thinking, 13% wait. Bo Smith (lead): 49.2k / 44-49k in all hours.
   **Do iron bars wait for a bar run? Yes.** Furnace-side iron 20-150 in the baseline, 250-730 in the flip hours (569-732 at 23:20-23:40Z while 1,920 iron/h were smelted and 12 bars reached Hal in that 10-minute window); the QM bars figure (432 -> 917) is the same pile.
   The bar run is one slot: `carry_plan` lets one courier register at a time ("another courier is on a bar run"), each run carries ONE keeper's stack (12-108 notes; the keeper banks its pack, withdraws one bar type as notes), registration -> notes in hand ~135-200 s (the 245-tile walk, then the keeper's turn).
   | hour | runs started | mean gap | iron notes delivered | other runs | Hal xp/h |
   |---|---|---|---|---|---|
   | baseline 20:29-21:29 (6 smelters) | 36 (34 iron, 2 mithril) | 98 s | 950 | 449 mithril notes | 21.1k |
   | flip 2 22:50-23:50 (9 smelters) | 18 (11 iron, 6 adamant, 1 mithril) | 201 s | 668 | 132 adamant, 30 mithril (of 194 held) | 19.0k |
   | 23:10-23:50 | 11 (5 iron, 5 adamant, 1 mithril) | 212 s | 321 | | |
   With nine smelters the furnace makes ~1,000-1,900 iron/h but the slot moves 670/h: a run of 4-30 adamant or mithril notes costs the same ~3 min slot as a run of 100 iron, and the lead's bars are listed first. The extra smelter time is piling up at the furnace (iron 100 -> 730) instead of reaching Hal.
   **Adamant drain (248 -> 181):** adamant smelted is 0-54/h (mean ~25, coal-limited: 6 coal a bar, QM coal near 0 and the flipped smelters take the coal), the lead smiths it as fast as it arrives (anvil side 233 -> 154-181); a coal limit, not a flow limit. No change.
   **Change (smallest that removes the block):** a second concurrent bar run (`courier::BAR_RUNS` 2): while a run is out, another courier may register for a bar the furnace side can fill now (at least BAR_MIN at its keeper) that is not out, or the same bar when two keepers hold BAR_MIN of it; never a third, never with
   fewer than 3 couriers online (one stays at the anvils for wares and hand-outs); never a thin second run. The first run is unchanged. New DIAG part "bar runs": per bar runs started / left the spot with notes / mean seconds, timeouts, slot waits, most runs out at once.
   **Before hour measured at the state it is tested in (6 smelters, flip off, 01:42-02:42Z):** total Smithing 87.2k, Bo Smith 38.4k, **Hal Weaver 27.5k** (steel was capped, so iron smelted 570-1,370/h, mean ~1,090; Hal's 27.5k = ~1,100 bars/h). Slot counters, 10-min windows: runs started 3-5 per window (~30/h), 60-80 s from registering to leaving the spot (153 s in the last), slot waits 0-3 a window, 0-543 s a window
   (about 18 min of 60, mostly the last window); furnace-side iron 128-254, nothing piling. So at six smelters the slot is not the limit, and Hal is already within ~15% of his ceiling (~32k).
   **Expected (written before shipping):** a second slot can only add bars that exist, so at this state: runs started ~30 -> 30-36/h, slot-wait seconds -> ~0, "most runs out at once" 2, Hal 27.5k -> 27-30k (+0-9%), the lead and total unchanged within noise (+-5%). **By the go rule (Hal +25% = 34k, above his ceiling) this is expected NO-GO**; it is shipped to measure that it does no harm and
   as the prerequisite of a flip that works (the failed nine-smelter hour: 930 iron bars at the furnace, 42 at the anvils, runs of 16-47 notes; with the slot fixed expected Hal 1.5k -> 20-28k, Bo 18k -> 45-50k, total 53k -> 100-110k; not tested here: the coordinator's call). **Go:** Hal up >= 25%, the lead within 5%, total Smithing not lower; else revert (`BAR_RUNS` 1; the counters stay).
   **Not verified (before shipping):** two couriers at the bar spot at once with the `bar_note` desk (one trade at a time, radius 4, `carry_for` serves the first registered by name), and whether a second run leaves the anvils without a stationed courier (Bo's steel notes ride in the couriers' packs).
   **Result (d209af94, deployed 02:45:23Z; 60 min before 01:42-02:42Z vs 60 min from +10 min, 02:55-03:55Z): NO-GO by the rule, reverted (`BAR_RUNS` 1).** Total Smithing 87.2k -> 84.4k, Bo Smith 38.4k -> 49.2k (+28%), **Hal Weaver 27.5k -> 7.2k (-74%)**. The second slot ran (most runs out at once 2 in 6 of 7 windows; slot waits 0-2 a window, 0-161 s; no timeouts; runs 60-200 s) and did no harm to the lead, but it could not help:
   the before hour was the steel-capped transient (iron smelted 570-1,370/h, mean ~1,090), and from ~02:50Z steel smelting resumed (960-1,410/h, the STEEL_AHEAD cap released as the stock burned down: the ADR 2026-12-16 "steady state") and iron smelted fell to 60-480/h, furnace-side iron 7-62 (nothing waited for any run). Hal's xp is again 25 x the bars that exist. So at six smelters the limit is furnace time shared with steel, not the slot nor the hand-over.
   | per hour | before 01:42-02:42 | after 02:55-03:55 | failed flip 00:44-01:31 |
   |---|---|---|---|
   | total Smithing | 87.2k | 84.4k | 53.6k |
   | Bo Smith | 38.4k | 49.2k | 17.9k |
   | Hal Weaver | 27.5k | 7.2k | 1.5k |
   | iron smelted /h (DIAG) | 570-1,370 | 60-480 | 1,300-1,980 |
   **The two states together:** six smelters with steel running = iron starved at the furnace (Hal ~7k); nine smelters (the flip) = plenty of iron but the one-slot transport moved 16-47 notes a run and Bo and Hal both starved (53k). Only the combination (flip + second slot, or iron kept ahead of steel at six) is untested. Not verified: the flip with `BAR_RUNS` 2 (expected total 100-110k, see above), a 24 h steady state.
58. **The combined trial: `TOPS_TO_FURNACE` 3 with `BAR_RUNS` 2** (2026-12-17; the combination BACKLOG 57 ends on; ADR 2026-12-17 "Flip plus second run"). Two constants, `fleet::TOPS_TO_FURNACE` 0 -> 3 (Cora Miller, Nia Fisher, Zed Cooper to the furnace by `flip_idle_tops`, Zed Sawyer stays) and `courier::BAR_RUNS` 1 -> 2.
   **Expected (written before shipping, same prior as BACKLOG 57):** nine smelters make 1,300-1,980 iron/h, two runs out at once move them (runs of the failed flip hour were 16-47 notes at ~3 min a slot, 670 iron/h with one slot, ~1,300/h with two), furnace-side iron does not pile (stays under ~300, the failed flip hour peaked 930):
   total Smithing 100-110k xp/h, Hal Weaver 20-28k, Bo Smith 45-50k, the three 88s ~3-5k each (smelting xp only), "most runs out at once" 2, no bar-run timeouts. Hal is capped at ~25 x the iron bars delivered to him (ceiling ~32k).
   **Baseline:** the 3 hours before the deploy (not before 07:00Z: the 03:57Z revert is out of the window), per hour and mean, filled in below.
   **Early guard:** 20 min after the deploy and every 20 min for the first hour, the last 20 min: Bo Smith under 35k xp/h, or furnace-side iron over 600 and rising -> revert both constants at once.
   **Go (3 h from +20 min vs the 3 h baseline mean):** total Smithing up >= 10%, Bo within 5% of his baseline mean, Hal not lower than his baseline mean, bar-run timeouts not rising, furnace-side iron not piling. Otherwise revert both and confirm recovery over 30 min.
   **Not verified (before shipping):** steady state over more than 3 h; the transient of steel switching around `STEEL_AHEAD` (any single hour is one: Hal 7-27k at six smelters), which is why the gate is a 3 h mean.
