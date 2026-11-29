# Farming: Season 1 research spec (the Greenwardens)

> **RULING (user, 2026-11-27):** "farming, just copy what is in the game today without needing to change much."
> Season 1 = Farming as the game has it today, copied over with as little change as possible, at the real patch
> sites. Patches, NPCs and models may be added and **imported from a later cache**. Farming counts toward the total
> level. The per-player patch overlay is implied (today's game has personal patches); it uses the existing loc
> packets only. This replaces the "Season 1 subset" below, which predates the ruling.

## Season 1 scope (re-scoped by the orchestrator, 2026-11-27)

This section **replaces sections 3, 4 and 6** and the size and exit criterion in section 5. Sections 1 and 2 (the
research and the rev-274 inventory) stand. Both open questions are closed by the rulings: patches go on the map at
their real sites, and patches are personal through the engine overlay (existing `LocAddChange` only).

**The rule of thumb:** where a mechanic differs between 2005 and today, **build today's** (the OSRS wiki's current
page). Where a number is unpublished, choose one, and label it "ours" in the script, as `teleother.rs2` does.
Assets (models, anims, loc/obj/NPC configs, the skill icon, the jingle) come from the later cache through the shared
importer (`cache-import`), not from stand-ins. Stand-ins are the fallback only when an asset can't be converted.

### In
- **The stat:** Farming in slot 19, counted in the total level (engine, hiscores, and the webclient's `Skill.used`:
  an approved webclient change, no new packet). The skill-tab cell, level-up interface, icon and jingle. The Slayer
  owner lands slots 18 and 19 together on the branch `stats-18-19` (engine, content, webclient); Farming builds on it.
- **Personal patches:** the per-player loc overlay of section 5 item 2, with catch-up on view and the soft timer.
- **Growth as today:** the farming tick on the wall clock (5/10/20/40/160 min cycles) with a per-account offset
  [FT], growth while offline, the first stage shortened to the next tick.
- **Every patch type that has a real site on our map**, at those sites:
  - allotment ×2, flower, herb and compost bin: Falador south, Catherby north, Ardougne north;
  - hops: Lumbridge, McGrubor's Wood, Yanille, Entrana;
  - bushes: Champions' Guild, Rimmington, south Ardougne;
  - trees: Lumbridge, Varrock, Falador Park, Taverley, the Gnome Stronghold;
  - fruit trees: the Gnome Stronghold, Catherby, the Tree Gnome Village, Brimhaven.
- **Every crop of those patch types** as today's tables give it (levels, xp, stages, seeds per patch, payments),
  with saplings, plant pots, the trowel and secateurs. Crops whose produce isn't in the 274 cache get their objs
  from the import.
- Weeds, compost and supercompost, disease, watering, plant cure, death and clearing, harvest lives [VY],
  protection payments, tree checking and chopping the gardener's way (200 coins).
- **NPCs:** the gardeners at each site, the farming shops at Falador, Catherby and Ardougne, the **tool leprechaun**
  at each site (tool store, noting produce), and the Master Farmers (Draynor, Ardougne, Varrock: Thieving 38).
  Seed drops on the existing monsters by today's tables.
- **Seeds, the older way (user, 2026-11-27: "I prefer the older school way of getting seeds"):** seeds come only
  from monster drops, pickpocketing Master Farmers, and other era sources that need no shop (bird nests if built;
  picking is optional). **No seed shop of any kind**: no Olivia, no Draynor Seed Market. The farming shops sell
  tools, compost, sacks and the like, never seeds. Seed scarcity between houses is intended (the Iron Oath kills,
  the Greenwardens thieve and farm); the bots' seed supply is drops, thieving and trades (section 5, "Seed flow").
- **Bots:** a farm-run cycle inside the Greenwardens' Woodcutter job (section 5, bots), reading patches as a player
  does. Patch state is not sent to bots any other way.

### Out (Season 2 or later; each needs map or content we don't have)
- Port Phasmatys (no `m56_55`; Morytania's coast is Season 2), Etceteria, and every site off the 2004 map:
  Hosidius, the Farming Guild, Prifddinas, Harmony, Weiss, Troll Stronghold, Varlamore, Fossil Island.
- Special patches: spirit trees, calquat, cactus, belladonna, mushrooms, seaweed, grapes, hespori, celastrus,
  redwood, crystal and anima patches. Tithe Farm, farming contracts, seed packs, the seed vault.
- Every seed shop (Olivia's Draynor Seed Market and the rest): struck by the user, 2026-11-27, not deferred.
- Ultracompost and the bottomless bucket (no volcanic ash), magic secateurs (Fairytale I), the Gricoller's can,
  amulets of nature and bounty, the farmer's outfit, the skill cape, Fertile Soil and other Lunar spells.

### Order of work (one owner; each slice testable on `tw-farming`)
1. **F0, engine:** the overlay and soft timer with tests, on top of `stats-18-19`.
2. **F1, the release set:** the three allotment/flower/herb/compost sites, their gardeners, shops and leprechauns,
   seeds (drops and Master Farmers; no seed shop), tools, disease, compost, payments. **This is the slice the unlock ships.**
3. **F2:** hops, bushes, trees and fruit trees at their sites. It follows in a second content deploy window.
4. **Bots:** the farm run for F1 first (allotment, flower, herb), then tree and fruit-tree runs.

### Size (re-estimated)
| piece | agent-days |
|---|---|
| importer share: patch, crop-stage, NPC, obj, icon and jingle assets for every patch type | 1.5 |
| engine: overlay, soft timer, stat 19 follow-through | 2.5 |
| F1 content and its NPCs, shops, seed sources | 5 |
| F2 content (4 patch types, 16 sites) | 4 |
| interface, level-up, skill guide | 0.5 |
| bots: farm run, seed and tool supply, tree runs | 3 |
| measurement, ADR, deploy share | 0.5 |
| **total** | **17 agent-days = 68 buildHours** (was 60) |

The toll changes with buildHours. It is recomputed once, together with the re-measured rates (`works.py plan`,
workstream 4), not twice.

### Exit criterion (F1; replaces section 5's)
- On `tw-farming`, a scripted test in the style of `teleothertest` passes: rake, compost, plant, water, disease,
  cure, death and clear, protect by payment, harvest with lives, the bin's rot cycle, leprechaun store and noting,
  for one crop each in an allotment, a flower patch and a herb patch. Growth is driven by the test world's clock cheat.
- Two accounts at the same patch each see their own crop. A crop is at the right stage after a world restart.
- A Greenwarden bot completes ten full farm runs on `tw-farming` unattended, reading only what a client is sent.
- Farming shows in the skill tab and in the total level, in the webclient and the hiscores.
- Tick time is quoted from a `scripts/ticks.sh 300` capture with ≥25 farm-running bots at one site. (User,
  2026-11-27: tick rate is not a gate for now; record it, don't block on it.)
- After the unlock on world-0: every Greenwarden has planted, and 25 are at Farming 15.


## Per-player loc views (engine, built 2026-11-27; reusable by any feature)

A general engine mechanism, on engine branch `farming` (commit "rsarmy: per-player loc views", self-contained so it
can be cherry-picked): **one loc on the server, a different loc type drawn for each player**. No new packet.

- **Opt in by name.** Define `[proc,locview_<loc debugname>](loc $base, coord $coord)` for one loc type, or
  `[proc,locview_<category>](loc $base, coord $coord)` for every loc of a category (the loc name is checked first).
  The engine runs it for the viewer (as `active_player`, unprotected) whenever a zone holding such a loc is loaded
  for them: login, a region rebuild, walking into view.
- **Set what they see** with `locview_set(coord, base loc, shown loc)` (null or the base type clears),
  `locview_clear(coord, base loc)`, `locview_get(coord, base loc)(loc)`. The base is found by its current type at
  the coord. Call them from anywhere the player is active (ops, timers, the view proc).
- **What the engine guarantees** (`src/engine/zone/PlayerLocViews.ts`, `LocViewScripts.ts`, `NetworkPlayer.updateZones`):
  - views are written with `UpdateZonePartialFollows` + `LocAddChange` after the zone's full follows and after its
    shared events, so a zone reset, a region change or a shared change of that zone never shows the base instead;
  - a cleared view sends the base's current type (or `LocDel` if the base is inactive);
  - a client op on the shown type (OPLOC1-5, OPLOCU, OPLOCT) resolves to the base loc, so triggers fire on the
    base (`[oploc1,<base>]` / `[oploc1,_<category>]`), with the op validated against the shown type's op list;
  - players with no views pay nothing per tick; zones cache which of their locs have view procs.
- **Rules for content:**
  - a view proc runs inside the client output phase: no delays, no protected varps, no inventory or modal changes;
    read state, update your own unprotected varps, call `locview_set`;
  - the shown locs must have the base's size and shape (the client paths to what it draws; the server to the base);
  - op slots belong to the base: the shown types can label the same slot differently (Rake / Harvest), so the base's
    script branches on the player's own state;
  - don't `loc_change` a viewed base for everyone: it works (views are re-sent on shared events) but defeats the point;
  - views are not saved: content rebuilds them from its own state in the view proc.
  - **any state change must re-send the view, including a lazy catch-up inside an op that then refuses.** This was the
    one stale view of the second shift's 25-bot run (third shift, 2026-11-27): `farming_update` caught a raked patch
    up past a 5-minute tick (a weed regrew), the plant refused ("This patch needs weeding first.") and nothing re-sent
    the view, so the player still saw clear soil until the soft timer, up to a minute later. The engine was not at
    fault; Farming now re-sends from inside its catch-up. Reproduction: `farmingtest --phase stale`.
  - **`p_oploc(n)` checks op n against the base loc, not the child the player is shown**, and fails silently when the
    base lacks it. A continuation that the shown child offers (the wild trees' hidden op3 chop loop) never runs on a
    viewed base: give the base that op, or loop with `p_delay` inside the script (what `farming_tree.rs2` does).
- **Tests:** `npx tsx --test src/engine/zone/PlayerLocViews.test.ts` (bookkeeping); end to end, `farmingtest` on
  `tw-farming` (two accounts at one allotment see different stages; ops on the shown stage reach the base).
- **Freshness while nearby** is content's job: Farming arms a soft timer at the next 5-minute farming tick while the
  player is within 32 tiles of a patch site (`[softtimer,farming_refresh]`).

## Build state (2026-11-27, the Farming owner)

### Exit run (2026-11-28)
- **Branches:** engine `farming` merged engine `rsarmy` (4da6c7ca InternalClient). Content `farming` was not behind.
  Image `tw-farming` built from `wt/content-farming`, `wt/engine-farming` and the webclient `stats-18-19` bundle
  (`testworld.sh image farming <content> <engine> <webclient>`; the webclient argument is Slayer's ef18a7bc).
- **Fixed:** a Farming level-up at an unlock level jumped to a missing label (`levelup_unlocks` had no farming case).
  This raised a script error after the dialogue. Now `[label,levelup_farming]` lists the F1 crops (content 807d36ce4).
  The test harness had races on a loaded host (load average 30 to 40): a view landed a read after its message, a give
  trailed its cheat, and a Talk-to went wrong in two ways.
  - It was sent in the ticks after planting or pruning, and the engine drops an NPC op while the player is delayed
    (`OpNpcHandler`: "cannot interact while delayed"). Re-sending fixed F2.
  - Trees also needed a second fix. `World` still held a closing chat line that was never continued, so `talk()`
    returned on the old dialogue. It now waits for a new `chat_seq` (IF_OPENCHAT).
- **Webclient:** the client's own display of the Farming cell, icon and Total Lvl is unverified. `statstest` adds
  up the total itself from UPDATE_STAT.
- **Shared file:** `levelup_unlocks.rs2` is shared with Slayer, and any stat with `unlocks_levels` but no label hits
  the same missing-label error.
- **Tick numbers:** the gap against tw-castle-wars (40 players, 64.5 ms, same host, same moment) is unexplained.
- **Proof on tw-farming:** `farmingtest`: ALL PASS. `--phase trees`: TREES ALL PASS. `--phase f2`: F2 ALL PASS.
  - **Restart:** the container was restarted in the same pod (`node -e 'process.kill(1,"SIGTERM")'`: `safeExit` saves
    and exits, the emptyDir is kept). `--phase restart-check` then passed: the potato was planted at stage 8559 and
    showed 8560 after the restart, so it kept growing on the wall clock.
  - **Ten runs:** `farmingrun --bots 2 --runs 10 --kit --trees`. Bot b1 finished 10 runs: harvests
    allotment/flower/herb 57/7/14, plantings 15/9/4, 4 cures, 3 dead cleared, STALEVIEW 0, and farmcheck 45 patches
    with 0 server stale and 0 client diff.
  - Bot b0 **lost its bronze axe after run 3. Cause not found.** Its keep lists hold 1351, and no message names the
    axe. It kept farming without the axe, failing every chop, and reached 7 runs before the restart closed it.
  - The partial 25-bot run reached 57 runs (harvests: potato 264, guam 68, marigold 26; 13 cures). It had 0
    STALEVIEW, 1 race and 40 farmcheck ok. It was stopped at about 15 minutes per run because 25 × 10 runs would
    take about 2.5 h. `statstest` (Slayer's binary, run against port 53634): PASS.
  Login sends 21 stats, `::advancestat farming 20` opens the level-up dialogue, the total goes from 30 to 78,
  combat stays at 3, and the stats survive a relog.
- **Tick at 25 farm-running bots at Falador** (`scripts/ticks.sh 300`, the 25-bot run): mean 175.2 ms, p50 115.6,
  p95 430.5, p99 681.4, max 1452 ms. Phase means: npc 61.0, client_out 34.8, client_in 34.4.
  - The host was contended. On the same host at the same time, idle test worlds ran tw-slayer (1 player) at a
    55.0 ms mean and p99 173, and tw-castle-wars (40 players) at a 64.5 ms mean and p99 189.
  - The second shift's 25-bot numbers on a quieter host were p50 31 ms and p95 58 ms.
  - Repeat it on a quiet host.
- **Not provable on a test world:** the hiscores. Test worlds have no DB. In code, `LoginServer.updateHiscores` writes
  every `PlayerStatEnabled` stat, and Farming is enabled on `stats-18-19` (hiscore type 20).

### Third shift (2026-11-27)
- **The stale view, diagnosed:** content, not engine (rule above). Fixed in `farming_patch.rs2`: `farming_update`
  re-sends any change itself; the refresh timer arms in the minute before each 5-minute tick and polls every 2 ticks
  (`date_minutes` is whole minutes, so a whole-minute wait landed up to 60 s late); compost, water, cure and the
  gardener's payment re-read the state after their delay or dialogue. Proof: `farmingtest --phase stale` (before:
  server weeds 2, client clear soil; after: the weedy view arrives with the refusal, and `~farmage_silent` makes it
  deterministic), and `farmingrun --bots 25 --runs 3` with `~farmcheck` after every run (each patch's sent view
  against its state on the server, and against the loc the client holds). The bot keeps Inspect only as a guarded
  fallback: a refusal against an unchanged view logs `FARM STALEVIEW` (and a refusal that came with a new view is
  a harmless growth-tick race, logged `FARM race`).
  Final numbers (`farmingrun --bots 25 --runs 3 --kit --trees`, final image): FARMRUN PASS, 25/25 bots x 3 runs,
  STALEVIEW fallback 0, unanswered ops 0, `~farmcheck` 250 patch checks with server stale 0 and one client diff
  (a check whose own catch-up ticked the patch: the answer message arrives in the tick before its view). The first
  25-bot run on the F1 image: 74 runs, STALEVIEW 0, no farmcheck mismatch. Tick at 25 bots: p50 31 ms, p95 58 ms.
- **Ruled out (engine, `NetworkPlayer.updateZones` / `PlayerLocViews`):** zone full-follows rebuilds and region
  changes (a fresh zone gets every view after its full follows), a view set in the tick its zone is first sent
  (dirty + full rewrite), views dirtied in zones not loaded (forgotten, rewritten in full on load), shared events
  in a zone (all views rewritten after them), many players in one zone (views are per player; 25 bots at one site
  with `~farmcheck`). Bot side: `World::zone_loc` and full-follows clearing are correct; a patch tile also holds the
  farmland's ground decor (shape 22), so the bot now reads a patch's view from its centrepiece (shape 10) only.
- **Cures:** a disease the bot is shown (it chops within `WATCH_RADIUS` 16 tiles of its leprechaun while crops grow,
  so the patches stay in view) starts a run at once, buying a plant cure at Sarah's if it holds none. Proof:
  `farmingtest --phase cure` (the bot's own planner and executor: planted, the cheat diseased the potatoes, the next
  run "cured north-west"). Design call: watch the crops rather than schedule check visits (a diseased crop dies at its
  next tick: 10 minutes for allotments, 5 flowers, 20 herbs). `farmingrun --disease` (the 25-bot harness making
  diseases while bots chop) has not converged yet: its clock ages a tick every 10 s while a chop action can outlast
  that. The production fleet does not yet keep Woodcutters within `WATCH_RADIUS` (fleet's tree sites are its own).
- **Test cheats** (`debugproc`, staff, non-production): `~farmadvance`, `~farmdisease` (refuses a first-stage or grown
  crop: the 377 encodings have no child for it), `~farmage_silent`, `~farmcheck`, `~farmstate`, `~farmtreeadvance`,
  `~farmtreedisease`.
- **F2, trees (built third shift):** `scripts/skill_farming/scripts/farming_tree.rs2` at the four rev-377 tree sites
  (Falador Park, Taverley, Varrock, Lumbridge; the Gnome Stronghold's patch has no 377 parent): the sapling flow
  (plant pot filled on a weeded patch with a trowel, seed sown, seedling watered, a sapling at the next 5-minute tick),
  planting with a spade, 40-minute growth with the per-account offset, disease and pruning with secateurs, the tree
  gardeners (Heskel, Alain, Treznor, Fayeth: protection payments from Tree_patch, felling for 200 coins), check-health
  xp, chopping with the wild tree's own woodcutting row to a stump, regrowth, digging the stump for roots. One varp
  per tree patch holds state and clock (394-397). Test: `farmingtest --phase trees`. Bots: the farm run works the
  site's tree patch with the run's tools (`task::farming::tree_work`; `farmingrun --trees`).
- **F2, fruit trees, bushes, hops (built, follow-up):** `farming_f2.rs2` at the 11 placed patches (fruit trees: Gnome
  Stronghold, Tree Gnome Village, Brimhaven, Catherby; bushes: Champions' Guild, Rimmington, Ardougne; hops: Yanille,
  Entrana, Lumbridge, McGrubor's Wood) with their gardeners. Varps 520-530 (one per patch, state only) and 531 (the
  shared clock: all eleven are caught up together). Test: `farmingtest --phase f2` (F2 ALL PASS).
- **Follow-up proof (final image):** `farmingrun --bots 25 --runs 3 --kit --trees --disease`: FARMRUN PASS 25/25 x 3,
  all four patch types planted (allotment, flower, herb, tree), harvest entries allotment/flower/herb 105/27/19,
  48 cures, STALEVIEW 0, races 0 (the rake now ends on the clear-soil view: `Cond::PatchShows`), farmcheck 250
  patch checks with 0 server stale and 0 client diff; tick at 26 players p50 28.6 ms, p95 41.2 ms. `farmingtest`
  ALL PASS, `--phase trees` and `--phase f2` ALL PASS. `farmingrun --nest`: a Woodcutter's nest gave an apple tree
  seed (338 s), it filled a pot, sowed and watered it (361 s), and held an apple sapling at the farming tick (708 s).
  Why the --kit --trees harness bots planted only potatoes: their setup gives were lost (a give sent in the same server
  tick as another cheat, or into a full pack: the starter pack plus 30 compost overflowed); the harness now drops the
  starter pack first, sends stat cheats last, gives less compost and re-sends a give that never arrived.
- **Seeds the old-school way (follow-up):** bird nests from woodcutting (`farming_nests.rs2`: 1/256 a log, the seed
  nest's tree and fruit tree table, ring and egg nests; woodcut.rs2 calls it), searched by the bot, and a nest's seed
  grown into a sapling (`task::farming::nest_step`, `sapling_step`); Master Farmers already give hop and bush seeds
  (their real rows). Monster drops of tree, bush and hop seeds: not built (the wiki's general seed table reaches hops
  at combat 49 and bushes at 86, and none of our seed-dropping monsters is that strong; the tree-herb table's
  monster list isn't published on the pages read).
- **F1 / F2 split (content):** up to `b2bfa4588` (`farming F1: a growth-tick catch-up ...`) is the F1 release set.
  Then the tree placements with every F2 loc config, the tree scripts and fixes (to `59d114735`: F2 trees, shippable
  alone), then the hops, bush and fruit-tree placements (`72192d5d8`), whose inert parents block tiles.

**F0 (engine) built and proven:** the per-player loc views above. **F1 (content) built and proven on `tw-farming`**
with `bots/crates/swarm/src/bin/farmingtest.rs`. **Bots: built (below). F2: patch placements imported only (see the second-shift report).** Content layout:
`server/content/scripts/skill_farming/` (patch logic `farming_patch.rs2`, bins, NPCs, leprechaun, sacks; data in
`configs/_gen/` from `bots/tools/gen-farming.py`, which reads the importer's output). The patch state is the rev 377
varbit encoding itself (the importer's children table), so a stage is exactly the child the 2006 client showed.

### Bots: the farm run (built 2026-11-27, second shift)
- **Where:** `bots/crates/swarm/src/task/farming.rs` (pure `step` over World, the bot's own `State`, and
  `bots/data/farming.json`), called by `fleet::plan` for every Woodcutter once the world sends stat 19 (`farm_cycle`,
  before the knife trip and the trees), **only with `RSARMY_FARMING=1`** in the swarm-wood pod's environment (off by
  default: `farming.json` holds the Farming content's ids). Its state lives in the session's `Rot` beside the gather
  loop's. A hot reload forgets it; the bot then looks at its patches and the store's grid (World::grids, from the
  Exchange interface) before it buys anything, and rebuilds the due times from the stages it sees.
- **Site:** Falador south for every Greenwarden (the house chops around Falador, Draynor and Varrock; Sarah's shop and
  the Draynor Master Farmer are there). Catherby and Ardougne are in the data; the site is a `Spec` field.
- **Reading the patch:** the loc the bot is sent on a patch tile (`World::loc_changed`), decoded by the child table that
  `gen-farming.py` derives from the content's own encoding (weeds n / empty / growing / watered / diseased / dead /
  grown, stage, the crops it can be). Herbs all look alike and compost is invisible, so the bot remembers what it
  planted and composted. Inspect (op2) only when no view has arrived.
- **Due time:** planting minute + ticks x cycle (an upper bound whatever the unseen offset: the first stage ends at the
  next tick); a stage seen later tightens it. A run starts when every planted patch is due (one run per herb cycle,
  about 80 minutes) or an empty patch can be planted.
- **The run:** room in the pack; seeds (Thieving 38: pickpocket the nearest Master Farmer); tools out of the
  leprechaun's store (Exchange interface, Remove 1), or Sarah's shop once; fill an empty can at the site's sink; each
  patch nearest first: rake, compost, plant the best seed held, water, cure (or let it die), dig up the dead, harvest
  (a full pack notes at the leprechaun first); then produce used on the leprechaun (notes), tools stored from the side
  panel (Store All), back to the trees. One `RATE farm run N` event line per run.
- **Tick-exact:** `Action::PatchOp` sends the type the player is shown at every send, at once on the first frame, and
  each action ends on its effect *and* the new view (`Cond::LocNot`), so the next op goes on that frame (LINK
  patch_op handoff 0 frames). The fallback resend waits 5 s with nothing changed.
- **Test:** `farmingrun` (real gather + farming + Exec + web walking on `tw-farming`; the harness ages the patches
  with `~farmadvance` while the bot chops and moves the bot's clock by the same amount).

Status (2026-11-26): research spec, not built. Owner: **The Greenwardens** (Lux Carter; group `wood`, 105 bots: 104
Woodcutters and 1 Cutler per `kubectl --context rsarmy -n rsarmy get factions greenwardens`). Won the Season 1 re-vote
with 1596 points (docs/FACTIONS.md, "Season 1 features").

**The short version.** Almost no Farming content exists in rev 274. There is no patch loc, seed, rake, dibber, gardener,
farming shop, compost bin or stat. The cache holds the produce, a spade, a watering-can model, a spare stat slot and the
ground where the patches later went. Every real patch sits at a fixed map site that is open grass in our 2004 map, so
**no patch can exist without putting a loc on the map**. Season 1's "no map changes" rule therefore decides whether
Farming ships in Season 1 at all (open question 1). The other hard fact: real patches are **personal**, and our engine
can only show locs to everyone (open question 2).

Source key, used in brackets throughout. OSRS wiki pages describe the August 2007 game plus later changes; post-2007
changes are tagged *(later)* and are not built.
- [U] RS wiki, *Update:Farming*, 11 July 2005: https://runescape.wiki/w/Update:Farming
- [F] OSRS wiki *Farming*: https://oldschool.runescape.wiki/w/Farming
- [FT] *Farming tick*: https://oldschool.runescape.wiki/w/Farming_tick
- [A] *Allotment*: https://oldschool.runescape.wiki/w/Allotment
- [H] *Herb patch*: https://oldschool.runescape.wiki/w/Herb_patch
- [FL] *Flower patch*: https://oldschool.runescape.wiki/w/Flower_patch
- [W] *Weeds*: https://oldschool.runescape.wiki/w/Weeds
- [D] *Disease (Farming)*: https://oldschool.runescape.wiki/w/Disease_(Farming)
- [CB] *Compost Bin*: https://oldschool.runescape.wiki/w/Compost_Bin
- [TL] *Tool Leprechaun*: https://oldschool.runescape.wiki/w/Tool_Leprechaun
- [FP] *Farming patch*: https://oldschool.runescape.wiki/w/Farming_patch
- [S] *Sarah's Farming Shop*: https://oldschool.runescape.wiki/w/Sarah%27s_Farming_Shop
- [E] *Elstan*: https://oldschool.runescape.wiki/w/Elstan
- [MF] *Master Farmer*: https://oldschool.runescape.wiki/w/Master_Farmer
- [PS] *Potato seed*: https://oldschool.runescape.wiki/w/Potato_seed
- [DT] *Drop table*: https://oldschool.runescape.wiki/w/Drop_table
- [VY] *Variable crop yield*: https://oldschool.runescape.wiki/w/Variable_crop_yield
- [TR] *Update:Farming Timer Rework & Skilling QoL* (15 Feb 2018): https://oldschool.runescape.wiki/w/Update:Farming_Timer_Rework_%26_Skilling_QoL

## 1. The real feature

### Release
- Released **11 July 2005**, members only [U][F]. The update names four starting areas, near **Falador, Catherby,
  Ardougne and Port Phasmatys**, each with a nearby Farming shop [U].
- "You won't see other peoples'" crops: **each player sees only their own patch** [U].
- Patches start overgrown, so you need a rake [U]. Gardeners sell some tools and give advice [U]. Two Master Farmers
  were reported near Varrock and Ardougne [U]. The release post mentions no leprechaun [U].
- Seeds came a month earlier, on **6 June 2005** (*Seeds, Bankspace and Advisors*), along with the Master Farmer [PS][MF].
- **Tool leprechauns came later, on 5 December 2005** (*Nardah, Tool Sheds & Spirits of the Elid*) [TL].
- The 2005 growth timer was a legacy system that skipped cycles on logout or world hop until it was rewritten on
  15 Feb 2018 [TR][FT]. The details of the legacy timer are **UNKNOWN**.

### Growth
- Crops grow in real time, including while the player is offline, in steps called growth ticks [F][FT].
- Each crop type has a cycle length. Ticks follow a fixed clock schedule, not the planting time [FT]:
  5 min for flowers and saplings, 10 min for allotments and hops, 20 min for herbs and bushes, 40 min for trees,
  160 min for fruit trees, 320 min for spirit trees [FT][F].
- The per-player offset (up to 30 min, always negative, 0–31 in its current form) is the post-2018 system *(later)*
  [FT]. The 2005 offset is **UNKNOWN**.
- A new seed's first stage can be shorter than a full cycle, because it lasts only until the next tick [FT].

### Patches at the four release sites
- Each site has **2 allotments, 1 flower patch, 1 herb patch and a compost bin** [F][A][CB].
- The gardeners: **Elstan** (south of Falador), **Dantaera** (north of Catherby), **Kragen** (north of Ardougne) and
  **Lyra** (west of Port Phasmatys) [A][H][FL].
- Hops, bush, tree and fruit-tree patches stand at separate sites [FP]:
  - hops: Lumbridge, McGrubor's Wood, Yanille, Entrana;
  - bushes: Champions' Guild, Rimmington, south Ardougne, Etceteria;
  - trees: Lumbridge, Varrock, Falador Park, Taverley;
  - fruit trees: the Gnome Stronghold, Catherby, the Tree Gnome Village, Brimhaven.
- The Hosidius, Farming Guild, Harmony, Prifddinas and Varlamore patches are *(later)* [FP][H].
- Which hops, bush and tree sites existed in July 2005 is **UNKNOWN**: the wiki gives no per-patch release dates [FP].

### Allotments [A]
Each patch takes **3 seeds**.

| crop | level | stages × 10 min | plant xp | harvest xp each | gardener's payment |
|---|---|---|---|---|---|
| Potato | 1 | 4 (40 min) | 8 | 9 | 2 buckets of compost |
| Onion | 5 | 4 | 9.5 | 10.5 | 1 sack of potatoes (10) |
| Cabbage | 7 | 4 | 10 | 11.5 | 1 sack of onions |
| Tomato | 12 | 4 | 12.5 | 14 | 2 sacks of cabbages |
| Sweetcorn | 20 | 6 | 17 | 19 | 10 jute fibre |
| Strawberry | 31 | 6 | 26 | 29 | 1 basket of apples (5) |
| Watermelon | 47 | 8 | 48.5 | 54.5 | 10 curry leaves |
| Snape grass | 61 | 7 | 82 | 82 | 5 jangerberries; it may be *(later)*, release **UNKNOWN** |

- **Yield.** A grown patch has **3 harvest lives**. Compost adds 1 and supercompost 2 [F][VY]. Each pick may use up a
  life, with a save chance that rises with Farming level [VY]. The per-crop constants for allotments are **UNKNOWN**
  [VY]. The 2-tick double-harvest trick and the 2014 auto-pick are *(later)* [A][F].

### Flowers [FL]
Growth is 4 stages × 5 min. One harvest, which pays the harvest xp once.

| flower | level | plant xp | harvest xp | protects |
|---|---|---|---|---|
| Marigold | 2 | 8.5 | 47 | potato, onion, tomato |
| Rosemary | 11 | 12 | 66.5 | cabbage |
| Nasturtium | 24 | 19.5 | 111 | watermelon |
| Woad | 25 | 20.5 | 115.5 | nothing (3 woad leaves; blue dye) |
| Limpwurt | 26 | 21.5 | 120 | nothing (3–13 roots) |

- A grown flower in the flower patch protects the neighbouring allotments from disease [FL].
- The white lily (58) is *(later)* [FL]. A scarecrow, built with a watermelon, protects sweetcorn [FL][A].

### Herbs [H]
- 4 stages × 20 min. Herbs can't be protected by payment, only cured [H][E].

| herb | level | plant xp | harvest xp each |
|---|---|---|---|
| Guam | 9 | 11 | 12.5 |
| Marrentill | 14 | 13.5 | 15 |
| Tarromin | 19 | 16 | 18 |
| Harralander | 26 | 21.5 | 24 |
| Ranarr | 32 | 27 | 30.5 |
| Toadflax | 38 | 34 | 38.5 |
| Irit | 44 | 43 | 48.5 |
| Avantoe | 50 | 54.5 | 61.5 |
| Kwuarm | 56 | 69 | 78 |
| Snapdragon | 62 | 87.5 | 98.5 |
| Cadantine | 67 | 106.5 | 120 |
| Lantadyme | 73 | 134.5 | 151.5 |
| Dwarf weed | 79 | 170.5 | 192 |
| Torstol | 85 | 199.5 | 224.5 |

- Goutweed and Huasca are *(later)* [H].

### Weeds, tools, compost
- **Weeds.** Raking gives **4 xp per weed**, up to 3 weeds per patch. Weeds regrow on an empty patch every 5 minutes [W].
- **Tools** [F][S]:
  - rake: clears weeds;
  - seed dibber: plants seeds;
  - spade: harvests and clears dead plants;
  - watering can: waters allotment, flower and hops patches;
  - gardening trowel: fills plant pots and plants tree seeds;
  - secateurs: cut diseased branches off trees and bushes;
  - plant cure: cures diseased plants.
  - Magic secateurs and the Gricoller's can are *(later)*.
- Sarah's prices: rake 6, dibber 6, secateurs 5, spade 3, trowel 12, watering can 8, compost 20, plant cure 40,
  sack 1, basket 1, bucket 2 [S].
- **Compost bin** [CB]:
  - Takes 15 un-noted items. Close it, and they rot for 35–70 min. Empty it into 15 buckets.
  - Gives 4.5 xp per compost and 8.5 per supercompost.
  - Supercompost comes from crops that need level 47 or more, with listed exceptions.
  - Compost cuts disease risk by 50% and supercompost by 80%, on all cycles if applied at planting [D].

### Disease [D]
- At the end of each growth cycle a healthy crop may become diseased. It can't in its first stage or once grown.
- A diseased crop stops growing and dies at the end of its next cycle unless cured.
- Dead crops give no xp and must be dug up.
- Watering lowers the risk for that one cycle only. The amount is **UNKNOWN**.
- Known base chances per cycle: herbs 27/128 over 3 cycles, fruit trees 18/128.
- **Allotment, flower, hops and bush rates are UNKNOWN** (not published).
- A Jagex mod called the slower diseased cycle a trend, not a rule [D].

### Protection payments [A][F][E]
- A gardener takes an item payment (the table above) and guarantees that the crop reaches maturity.
- Noted payments are accepted [F]. Herbs and flowers can't be protected [F].
- Gardeners also clear trees for 200 coins [F].
- Elstan's options are Talk-to, Pay (north-west), Pay (south-east) and Trade [E].
- His exact dialogue and how protection ends after harvest are **UNKNOWN** here (a transcript page exists, not read).

### Seeds
- **Allotment seed drop table**, out of 128 [DT]: potato 64 (1–4), onion 32 (1–3), cabbage 16 (1–3), tomato 8 (1–2),
  sweetcorn 4, strawberry 2, watermelon 1, snape grass 1.
- **General seed table** (by a roll against combat level × 10) and **rare seed table** also exist [DT].
- Killing a members farmer drops potato seeds at 1/9.5. Guards, hill giants and Black Knights drop them at 1/19 [PS].
- Master Farmers: Thieving 38, 43 xp per pickpocket, a full seed table [MF].
- Picking from non-player fields gives a "small chance" of a seed, at an **UNKNOWN** rate [PS][F].
- Seed shops (Draynor Seed Market and others) are *(later)*. Their 2005 existence is **UNKNOWN** [PS].
- **Which 2005 monsters used which seed table, at what rate, is UNKNOWN.** The OSRS tables are the 2007 state.

### Stat and interface
- Farming sits in stat slot **19** in the 2007-era client order. Slot 18 is Slayer.
- The level-up icon changed from a spade to a watering can on 30 Apr 2007 [F] *(later)*.
- The release-era level-up jingle and the skill-guide interface are **UNKNOWN**: neither is in our cache.

## 2. What already exists in rev 274

Paths are relative to `server/`.

### Present
- **Stat slot.** The engine has a spare slot, `STAT19`, at `engine/src/engine/entity/PlayerStat.ts:21`. It is
  disabled at `:53` (`PlayerStatEnabled[19] = false`).
- **Client slot.** The client sizes every stat array to 25 slots (`webclient/src/client/Skill.ts:2`,
  `Client.ts:420-422`), so a stat-19 update packet already lands. `Skill.ts:3-4` names slot 18 'slayer' and slot 19
  '-unused-' with `used=false`.
- **Stat names in the compiler.** RuneScript stat names come from the engine enum (`engine/tools/pack/Compiler.ts:307`
  loads `PlayerStatMap`). A `farming` name therefore needs the engine enum renamed.
- **Wall clock.** RuneScript has one: `[command,date_minutes]` (`content/scripts/engine.rs2:1022`), implemented at
  `engine/src/engine/script/handlers/NumberOps.ts:181-184`. It returns epoch minutes, so growth can be computed lazily
  from a stored planting minute and survives restarts. `map_clock` restarts at 0 on every boot.
- **Produce objs** (`content/pack/obj.pack`):
  - potato 1942, onion 1957, cabbage 1965, tomato 1982, grain 1947, redberries 1951, dwellberries 2126,
    jangerberries 247, cadavaberries 753, woadleaf 1793, limpwurt_root 225, snape_grass 231;
  - every grimy herb, from unidentified_guam (199) to unidentified_torstol (219), plus unidentified_toadflax 3049;
  - every clean herb, including toadflax 2998 and **snapdragon 3000**.
- **Tools and containers:**
  - `spade` (obj 952), sold in Karamja, Shilo and the Viking shops (`areas/area_karamja/configs/karamja.inv:57`
    and others);
  - `bucket_empty` (1925), `bucket_water` (1929);
  - `farmers_fork` (1411), which is a weapon, not a tool.
- **Models only.** `inv_wateringcan` (model 2366) has no obj. `inv_seeds` (2381) is used only by quest objs
  (`quests/quest_waterfall/configs/waterfall.obj:100` for mithril seeds, and Legends' Quest).
  `outdoorfurniture_compost` (1428) is the model of the decor loc `compost`, which has 7 placements. Crop-ish models:
  `plants_potato`, `plants_wheat`, `inv_cabbage`, `plants_flowerbed1`.
- **NPCs** (`content/pack/npc.pack`):
  - `farmer1` (7): 10 spawns around Lumbridge, Falador and Ardougne. Its pickpocket gives 9 coins
    (`skill_thieving/configs/pickpocking/pickpocket.dbrow:30-39`). Its drop table carries the comment "Entire drop
    table structure changed on Farming release" (`drop tables/scripts/farmer.rs2:11`);
  - `fred_the_farmer`, `farmer_brumty`, `falador_gardener` (2 spawns, Falador Park), `stanford_the_gardener`;
  - `leprechaun` (65, the Lost City quest NPC).
- **Pickable crop fields**: `[oploc2,potato|wheat|onion|cabbage|flax]` (`general_use/scripts/pickables.rs2`).
  The map holds 465 potato, 37 onion, 257 cabbage and 921 wheat placements. The Falador farm alone has 83 cabbages.
  These are world-respawning pickables, not patches.
- **A grow-a-seed precedent**: Legends' Quest's Yommi tree. You plant it, it grows by `loc_change` stages, needs
  watering, and is owned by `~set_player_yommi_planter` (`quests/quest_legends/scripts/quest_legends.rs2:1110-1180`).
  It is shared and world-visible.
- **Supporting pieces:**
  - the skill tab, `player/interfaces/stats.if` (19 skill cells, Runecrafting in the last row at y=186, `:2541-2613`);
  - Total Lvl (`:1092-1095`, CS1 `op9`);
  - the level-up pipeline (`levelup/scripts/levelup.rs2:14` `[advancestat,runecraft]`, `levelup/configs/levelup.dbrow`);
  - `sprites/staticons2.png`, which holds 2 icons: Runecraft and the **Slayer skull**, with no Farming icon;
  - jingles `advance slayer.mid` and `advance slayer2.mid` exist, with no farming jingle.

### Partial
- **Total level.** The client's `op9` sums only `Skill.used` slots (`webclient/src/client/Client.ts:10561-10567`), so
  Farming would be missing from the displayed total. A cache-only fix exists, because CS1 has arithmetic: Total Lvl
  becomes `op9` + `stat_base_level,farming`. The `subtract` form is used at
  `areas/area_wilderness/interfaces/wilderness_underground_overlay.if:27`; the `add` keyword is still to verify.
- **Server totals.** Enabling slot 19 changes everyone's total level and the hiscores: `LoginServer.ts:42,78`,
  `Player.ts:1859`, and `Spectate.ts:389,420`. A Farming hiscore row (type 20) is written only at level 15 or above.
- **Seed sources.** Guards, hill giants, Black Knights and farmers exist with drop scripts in
  `content/scripts/drop tables/scripts/`, but none drops seeds, and no seed obj exists.

### Absent
- `content/scripts/skill_farming/` does not exist.
- **No loc** at any patch site. I dumped level-0 locs from `content/maps/*.jm2` at every release site:
  - Falador south: grass, twigs, fencing, `dugupsoil*_upass` decor;
  - Catherby north: grass, twigs, timber walls;
  - Ardougne north: grass, boulders, daisies;
  - the hops, bush and tree sites: grass and trees.
  - The Port Phasmatys map square `m56_55` **does not exist** (Morytania's west coast came later).
  - `dugupsoil*` is general decor with about 17,000 placements, so it can't be repurposed.
- **No multiloc.** The client's loc decoder stops at opcode 75 (`webclient/src/config/LocType.ts:143-244`), with no
  varbit-driven loc. A cache loc therefore cannot look different to different players.
- **No per-player loc in the engine.** Loc events are queued with receiver `-1n` (`engine/src/engine/zone/Zone.ts:251,263,280`),
  and `writeFullFollows` re-sends world loc state to every observer (`Zone.ts:176-186`). Only objs carry a
  `receiver64` (`Zone.ts:137-162,302-324`).
- **Objs:** every seed; rake, seed dibber, watering can (all fill levels), gardening trowel (`trowel` 676 is the Digsite
  quest trowel, `itexam_examiner_lost_trowel`), secateurs, plant cure, compost, supercompost, plant pots, sacks,
  baskets; sweetcorn, strawberry, watermelon, marigold, rosemary, nasturtium, white lily, hops, jute, barley, every
  sapling and fruit-tree fruit except existing food (banana 1963, orange 2108, pineapple 2114, cooking_apple 1955).
- **NPCs:** Elstan, Dantaera, Kragen, Lyra, Sarah and the other farming-shop owners, the Master Farmer, the tool
  leprechaun. There is no farming varp (`varp.pack` ends at 359, `option_acceptaid`, our Tele Other varp).
- **Models:** no crop growth-stage, diseased, dead, weeds or patch models. The 274 cache has only the stand-ins
  listed above.

## 3. Season 1 subset

**Read strictly, Season 1 can't hold a single faithful patch.** Every patch is a loc at a fixed site, and none
exists. Placing one is a map change. That gives two honest outcomes, and the user picks (open question 1).

### Outcome B: strict "no map changes" (the default unless the user says otherwise)
Season 1 ships the **skill shell only**:
- Farming in stat slot 19;
- a new Farming cell in the skill tab and Total Lvl corrected (cache only);
- the level-up dbrow and interface;
- the seed and tool objs;
- seed drops from the existing members NPCs at the 2007 rates [DT][PS]: the allotment seed table on farmers, guards
  and the others named in [PS] where they exist in 274.

Nobody can earn Farming xp, because every real xp source (rake, plant, harvest, compost bin) is a patch or a bin.
**Farming is then a Season 2 feature.** The Greenwardens' Season 1 work is stockpiling seeds, by trading with the Iron
Oath, who kill the droppers. That is a real supply route, but thin. Say so to the house.

### Outcome A: patches placed at runtime at the real release sites (if the user allows it)
The `.jm2` files are not edited. At boot, the patch locs and the gardener and shop NPCs are placed at their real sites,
on tiles that are open grass today, with no collision change.

This needs an engine hook. RuneScript has no world-start trigger: `ServerTriggerType.ts` has LOGIN, ZONE, AI_SPAWN and
so on, but no boot trigger. `loc_add` also only makes temporary locs, `EntityLifeCycle.DESPAWN` with a validated
duration (`engine/src/engine/script/handlers/LocOps.ts:19-40`), and `npc_add` is the same. The hook is therefore a small
boot-time placement list, which is a map change in all but file format. That's why it is the user's call.

This is the smallest faithful build:
- **Sites:** Falador south (Elstan, Sarah's Farming Shop) and Catherby north (Dantaera, the Catherby farming shop,
  whose name is **UNKNOWN**). Both are in the release post [U]. Catherby is one short walk from the Greenwardens'
  Seers' seat. Ardougne north waits for tier 3, and Port Phasmatys needs a new map square (Season 2).
- **Patches:** the **2 allotments** at each site, 4 in all. **Personal state** per player, as at release [U], through
  the engine overlay in section 5.
- **Crops:** potato (1), onion (5), cabbage (7), tomato (12). These are the four allotment crops whose produce already
  exists in the cache. Levels, seeds per patch, stages and xp are from [A].
- **Tools:** rake, seed dibber, spade (existing obj), watering can (new obj on the existing `inv_wateringcan` model,
  with fill levels).
  - **Assumption:** Sarah's shop stocks rake, dibber, spade, watering can and bucket at [S] prices. 2005 stock and
    prices are **UNKNOWN**; 2007 values used.
  - Gardeners Elstan and Dantaera give advice and sell rake, dibber and watering can [E][U]. They sell through the
    "Can you sell me something?" dialogue. The Trade option is the Sept 2024 form *(later)* [E].
- **Rules:**
  - weeds at 4 xp each, 3 per patch, regrowing every 5 min [W];
  - a 10-minute growth grid on `date_minutes`, aligned to the clock with no per-player offset (the 2005 offset is
    **UNKNOWN**; ours);
  - disease from the second stage on, death at the end of the diseased cycle, dig up dead plants [D];
  - watering lowers the next roll;
  - harvest lives start at 3 [VY].
- **Seeds:** the allotment seed table on existing NPCs, as in outcome B. The four crops make up 120 of every 128 rolls
  [DT]. The table's sweetcorn, strawberry, watermelon and snape grass rolls drop their seeds too (new objs), to be
  planted once tier 2 opens. That stays faithful to the table rather than editing it.
- **Ours, labelled in the content the way `teleother.rs2` labels its choices:**
  - The allotment disease chance is **8/128 per cycle**. Unpublished [D]; this is a third of the herb rate.
  - Watering halves that cycle's chance. The amount is unpublished [D].
  - The harvest save chance rises linearly from 0.5 at level 1 to 0.75 at level 99. The constants are unpublished [VY].
  - Crop-stage visuals are **stand-ins from the 274 cache**:
    - weeds use the grass and fern models;
    - seedlings use `dugupsoil` with a small plant;
    - grown potato uses `plants_potato`, cabbage `inv_cabbage` scaled, onion and tomato recoloured `plants_potato`;
    - diseased crops are recoloured brown, dead ones grey.
  - Teleother used stand-in anims the same way. Rake, dib and harvest anims are stand-ins too: `human_farmersfork_stab`
    and `human_pickupfloor`.

**Left out of Season 1 on purpose (outcome A):**
- flower and herb patches;
- the compost bin, compost and supercompost;
- protection payments, sacks and baskets (no compost or sacks, so no payment for any crop can be made);
- plant cure (so disease can only be prevented by watering, or the crop dug up and replanted);
- sweetcorn and up;
- the hops, bush, tree and fruit-tree sites;
- Ardougne and Port Phasmatys;
- the Master Farmer, the tool leprechaun (Dec 2005, after release [TL]), and noting produce.

## 4. Earned expansions

Each gate is checked from game state by slice C's `accomplish.py`:
- **Farming xp** sums the house members' stat-19 xp from the save files. The DB `hiscore` type 20 rows exist only at
  level 15 or above.
- **Produced** means items harvested, counted from the `YIELD` lines and the logger's adventure log.
- **Delivered** means trades from a Greenwarden to a member of another house, from the trade log.

Outcome A's subset is tier 0. Under outcome B, tier 0 itself becomes Season 2.

| tier | unlocks (all real content [A][FL][H][CB][E]) | gate | season |
|---|---|---|---|
| 1. The gardener's pay | the compost bin at each site (15 items, 35–70 min, 4.5 xp); compost; Sarah's sacks and baskets; protection payments for all four crops (2 compost, then sacks of the crop below) | 250,000 house Farming xp **and** 1,000 vegetables delivered to other houses (food for the Steels, onions and cabbages for the Charter's cooks) | 1, outcome A |
| 2. Flowers and the next crops | the flower patch at both sites: marigold, rosemary, nasturtium, woad (the Charter's blue dye), limpwurt (strength potions); flower protection; sweetcorn, strawberry, watermelon; jute and the scarecrow; supercompost | 20 house members at Farming 20 or above **and** 5,000 deliveries, including 200 woad leaves to the Charter's dyers | 1, outcome A |
| 3. Herbs and the third site | the herb patch at both sites (guam to torstol, herbs already in the cache); plant cure; Ardougne north (Kragen) with its full set | 10 members at Farming 32 (ranarr) **and** 500 limpwurt plus herbs delivered to Iron Oath potion makers | 1, outcome A |
| 4. The wider land | hops, bush, tree and fruit-tree sites (Lumbridge, Varrock, Falador Park, Taverley trees; Catherby and Gnome fruit trees; Champions' Guild and Rimmington bushes; Lumbridge, Yanille and Entrana hops), trowel, plant pots, secateurs, saplings | 2,000,000 house Farming xp | **2** (new sites, real map placements) |
| 5. December 2005 and on | the Master Farmer (Thieving 38), tool leprechauns and noting [TL], Port Phasmatys (Lyra) once its map square exists | each house's own Season 2 charter | **2** |

The numbers in the gates are mine (a small call). They are sized so tier 1 takes a few days of steady farming by
about 25 bots.

## 5. Build plan

### Engine (`server/engine`, `rsarmy` branch): one change is required, plus the stat flip
1. **The stat.**
   - Rename `STAT19` to `FARMING` in `PlayerStat.ts:21`, add `['FARMING', …]` to the map, and set
     `PlayerStatEnabled[19] = true`. Members only, so `PlayerStatFree[19]` stays false.
   - This changes total level and hiscores for every account, through `LoginServer.ts:42,78` and `Player.ts:1859`.
     That is expected and is noted in the ADR.
   - Slayer (Iron Oath) takes 18. The two specs must not both claim 19.
2. **Per-player loc overlay**, needed for "you won't see other peoples'" [U].
   - A loc type flagged by a param (`farming_patch=<varp>`) is drawn per player. When the zone is fully re-sent
     (`Zone.writeFullFollows`, `Zone.ts:155-188`), and whenever the varp changes, the engine sends that player alone an
     existing `LocAddChange` packet. Its loc type comes from a RuneScript proc that **runs catch-up first**: stage and
     disease depend on the time, not on the varp alone.
   - No new packet, so the client API stays frozen. The shared loc stays the op target, and only its look differs per
     player.
   - **The overlay has to be re-sent on every full-follows rebuild**, not only on stage changes. Otherwise a region
     change reverts it to the base model.
   - **Keeping it fresh.** A player who walks back to a patch inside the same build area gets no rebuild, so they would
     see a stale stage. Whenever a player is within view of one of their own planted patches, a per-player soft timer
     is armed to fire at the next 10-minute boundary. It runs catch-up and re-sends the overlay. The cost is at most
     one fire per nearby farmer per 10 minutes, and none for anyone away from their patches.
   - Size: about 150 lines plus tests, on the model of the obj `receiver64` path.
   - The alternative, with no engine change, is shared world patches with one owner at a time (the Yommi-tree pattern).
     That isn't faithful: it caps Farming at 4 bots in total. Rejected unless the user prefers it (open question 2).
3. **Outcome A only: boot-time placement** of the patch locs and the NPCs, as a permanent `RESPAWN`-lifecycle list
   loaded at startup. There is no boot trigger and `loc_add` is temporary (section 3). It's small, but it is a second
   engine change.
4. Nothing else. Growth runs on `date_minutes`, and the only timer is the soft timer in item 2.

### Content (`server/content`, new `scripts/skill_farming/`)
- `configs/farming.obj`:
  - 4 seeds (8 with the table's tier-2 seeds), rake, seed dibber, and watering cans 0–8 on `inv_wateringcan`.
  - Members flags and costs from [S].
- `configs/farming.loc`:
  - the patch base loc;
  - per-crop stage locs (weeds 3, empty, seed, growing ×3, grown, diseased ×3, dead ×3), on stand-in models;
  - `param=farming_patch`.
- `configs/farming.varp` (perm), per patch:
  - crop, stage, planting minute, disease, watered and lives, packed;
  - 4 patches, so about 4 varps (varbits are possible; `_unpack/274/all.varbit` shows the type exists).
  - Not transmitted (memory: no-bot-convenience-server-changes). Bots read the patch the way a player does: the loc
    they are sent, the examine text and the messages.
- `scripts/farming_patch.rs2`:
  - `[oploc1]` Rake (3 weeds, 4 xp each, anim, weeds go to the inventory);
  - `[oplocu]` seed dibber with seed (3 seeds, level check, plant xp);
  - `[oplocu]` watering can;
  - `[oploc1]` Harvest with spade (lives roll per [VY] constants, ours);
  - `[oploc]` Clear dead with spade;
  - Inspect, giving the stage text.
  - A `[proc,farming_catchup]` is called on op and on login. It advances stage and disease for each 10-minute boundary
    crossed since the stored minute, and also sets the overlay. Disease rolls happen at catch-up, one roll per crossed
    boundary, which is equivalent to rolling them live.
- `scripts/farming_npcs.rs2`: Elstan and Dantaera (advice, trade), and Sarah's shop (`farming.inv`).
- `scripts/farming_spawn.rs2` (**outcome A only**): world-start placement of the 4 patch locs and 3 NPCs at the release
  sites. Tile coordinates are measured on the live map before content is written.
- Drop tables: an `~allotment_seed_table` proc in `drop tables/scripts/shared_droptables.rs2`, called from the farmer,
  guard and other droppers at [PS] rates. Members worlds only.
- Interfaces and cache:
  - `stats.if`: a new Farming cell in the Runecrafting row (a cache addition; whether that row already has an empty
    framed cell is unverified) (`stat_level,farming` and
    `stat_base_level,farming`, with a tooltip). Total Lvl becomes `op9 + stat_base_level,farming`. **Slayer's spec
    edits the same row; coordinate the cell positions.**
  - a new 25×25 Farming icon in `sprites/staticons2.png` (index 2).
  - `levelup/interfaces/levelup_farming.if`, a `levelup_farming` dbrow, `[advancestat,farming]`, and unlocks
    1/5/7/12. The jingle reuses `advance woodcutting` (ours; the real one is **UNKNOWN** and absent).
- Run `scripts/gen-webwalk.sh` only if the patch locs block a tile. Patches are walk-over in the real game:
  **UNKNOWN**, so measure.

### Bots (`bots/crates/swarm`; the toolkit runtime owns the `wood` group)
Not a new job beside Woodcutter but a **cycle inside it** (memory: one-system-not-parallel). Note that `farm.rs` is
the Steels' cow/chicken mode, unrelated, and is not reused for this.
- A `task::farm` module next to `task::gather`. Each 10-minute boundary at which a planted bot's crop is due, the bot:
  1. finishes its current inventory;
  2. `Action::Travel` to its patch;
  3. `OpLoc` rake, if weeds;
  4. `UseOnLoc` dibber with seed;
  5. `UseOnLoc` watering can;
  6. returns to its trees.
  At harvest it runs `OpLoc` harvest until the lives are gone.
- The bot reads its patch from the loc type it is sent and from the game messages, as a player would.
- Seeds come by trade from the Iron Oath (the Charter desk pattern, `desk.rs`) and from the Greenwardens' own kills of
  farmers and guards. Tools come once from Sarah, via `Action::Shop`.
- **Seed flow is the binding constraint.** Rough numbers:
  - **Need.** Level 12 is 1,358 xp. One potato planting gives about 50–65 xp (plant 8; 3+ lives at 9 each; rake up to 12),
    so about 22 plantings × 3 seeds ≈ **70 seeds per bot**, or about 7,000 for 105 bots.
  - **Supply.** A guard kill yields an allotment-table hit at 1/19 [PS], and a farmer kill at 1/9.5. One hit averages
    about 1.25 potato seeds and about 2 seeds in all [DT].
  - **Rate.** At an assumed 2 kills a minute per bot, 22 Iron Oath bots give about 2,600 kills an hour, or about 280
    allotment seeds an hour. That is about 25 hours for everyone to reach 12.
  - **So seeds are scarce for days, and that is intended.** It is the Iron Oath → Greenwardens supply route that
    Season 1 scores. World-0 is a members world (`members: true` is the default, `engine/src/util/WorldConfig.ts:96`),
    so the rolls are seeds, not coins.
  - Field-pick seeds from the existing potato, onion and cabbage fields are real [PS] at an UNKNOWN rate. They are
    left out rather than given a made-up rate.
- **Staggered planting.** Each bot plants at the boundary after `hash(account) % 4` cycles. Then at most about a
  quarter of the farmers are at one site at once, all standing on the same 4 patches (personal state).

### Tick cost per bot against the Woodcutter it is
- The baseline is a mean of 137.3 ms at 498 players (`docs/bench/2026-11-26-baseline.json`), about 276 µs per player
  per tick. The Woodcutter's own share is **not measured** separately.
- A Woodcutter stands still and resends `op1 loc` every ~3 s. One farm visit adds:
  - two walks, each a server BFS (~26 ms per tick fleet-wide goes to pathfinding today, `docs/SCALE-100K.md`);
  - about 8–20 ops (rake ×3, plant, water ×3, harvest ×≥3).
  - That comes to about 30 extra actions per 40 minutes, against about 800 op resends of chopping in the same time.
- Waiting away from the patch costs nothing: growth is lazy. Near the patch, one soft-timer fire per 10 minutes
  (item 2).
- The overlay adds 4 `LocAddChange` writes per farmer per full-follows rebuild.
- **Risk: density.** 25+ farmers at one site raise player-info cost, which grows superlinearly. Catherby is close to
  the Seers' trees, so the bots may simply move their density from one place to another.
- **Expected:** a cycling Woodcutter costs at most what a Woodcutter costs. To be measured, not assumed.

### Size
About **7–9 agent-days** for outcome A:
- engine overlay, soft timer, boot placement and stat: 2.5 days;
- content (objs, locs, patch scripts, NPCs, shop, drop tables): 3 days;
- interface, icon, level-up: 0.5 days;
- bots: 2 days;
- measurement and ADR: 0.5–1 day.

Outcome B is about 2 days (stat, interface, objs, drop tables) and gives no xp.

### Exit criterion
- Every one of the 105 Greenwardens has its own crop at Falador south or Catherby north, raked, planted and harvested
  in game, cycling Farming inside the Woodcutter job.
- **25** of them reach Farming 12 (tomatoes). Seed flow caps the rest (section 5, bots).
- A human client at the same patch sees its own crop, not the bots'.
- A 300-tick capture with the 2026-11-26 baseline method, taken while ≥25 farmers stand at one site, shows a world-0
  mean tick ≤ 144 ms (137.3 + 5%) and p99 ≤ 266 ms at about 500 players.
- Each crop survives a world restart at its correct stage (`date_minutes`).

## 6. Open questions for the user
1. **Patches on the map in Season 1?** Every real patch needs a loc at a fixed site, and our 2004 map has none.
   - May the patch locs and the gardener/shop NPCs be placed at boot at the real release sites (Falador south and
     Catherby north; outcome A)? This needs a small engine boot-placement list, because there is no world-start
     trigger and `loc_add` locs expire.
   - Or does "no map changes" hold strictly, so Season 1 is the skill shell and seed drops only (outcome B), and real
     Farming starts in Season 2?
2. **The engine overlay.** Real patches are personal [U]. Our client has no multiloc and the engine only sends locs to
   everyone.
   - OK to add the per-player loc overlay (engine change, existing `LocAddChange` packet only)?
   - Or do you prefer shared, one-owner patches? That is not faithful and caps Farming at 4 bots.
