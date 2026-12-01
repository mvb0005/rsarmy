# Quest failure catalog

Sources: the 907 live STUCK reports in `.tui/quest-stuck.jsonl` (2026-11-18/19, 21 quests, 20 Steels), and the final
reports of the 50 quest subagents (new quests and fixes). Classes match `bots/tools/quest-stuck.py`. Each entry gives
the symptom, the real causes found so far, and the primitive or rule that already fixes it. **Check here before
debugging:** most new STUCKs are a known class at a new spot.

## 1. path: "webwalk: no path" / "no safe path" (473 of 907, 52%)
Usually not web walking's fault. Find which of these it is before touching the graph:
- **A transition the graph doesn't have:** manholes, digs, pipes, mud piles, custom quest doors, the Draynor
  bookcase and lever basement, closets left by using the key again, Hudon's island (8 tiles), cell doors that open
  only from inside. Fix: the spec walks it itself (`Do::OpLoc*`, `Link` chains, `Do::Locs`), plus an escape for a
  Steel left inside (`haunted::escape_actions`, `elena::escape_actions`, called first from `role.rs`). Tell the
  webwalk owner the list; don't wait for them.
- **Danger caps:** exposure over the cap (Waterfall crate→gate 375 against a 330 cap), "combat < 40 is fragile",
  a no-go box that contains the quest's own door (fortress), a bot that chased an imp into a no-go box. Fixes so far:
  carried food raises the budget (`survive::need`), a trip's goal box doesn't block that trip, and a bot can always
  walk *out* of a no-go box. Price the leg with the Steel's own profile before deciding:
  `bots/target/release/webwalk route L,X,Z L,X,Z --hp 38 --combat 33 --coins 300` (`--sturdy` drops the caps).
- **Coins:** boat fares (30 each way; 60 to go west). Fetch the fare first; count a no-path failure once, and don't
  count the retry after fetching coins. Without coins anywhere the bot sits on Travel: report it, don't wait.
  - **A failed trip that stayed current** hid the fare: exec kept a Travel whose render failed as the current action,
    so it re-failed "no path" 4×/s and the planner (the fare check) never ran until the 210 s wedge; its stale render
    wait then made the next lookup fail at once as "webwalk: no render after 120 s", an ordinary failure, so the STUCK
    read "no render" (Ora, Zed, Kit Steel to Trufitus 0,2809,3086 with 0 coins after a death). A failed Travel now ends
    like any failed action (exec.rs, 2026-11-21). Price it with `--coins 0` vs `--coins 300` first.
- **Off the surface:** relogged mid-voyage on a ship deck, upstairs, or in a dungeon. Recovery knows the gangplanks
  (`recovery::DECK_PLANKS`, 2026-11-19); add other ways down there, not in the quest.
- **An auto quest's fallback candidate:** `quest::auto` skips a step planned `TRIES` times and takes the next
  transition, which may be a doomed one (Hazeel Cult's Alomone, "open" from every progress value, in the raft-only
  hideout). The count was fleet-wide until 2026-11-21 (20 Steels' first Ceril talks used it up); it is per bot now,
  and a target only an override can reach is filtered out of the graph's candidates in `auto::step`.
- **A relog before the budget:** rcarmy relogs after 6 executor failures in a row, the role gives up after
  `MAX_FAILS` = 6 counted one plan later: a questing "no path" no longer counts toward the relog (2026-11-21).
- **A pocket box that spills into the next cave:** an escape's box spanning two map squares catches a neighbouring
  cave, and every Steel there off that quest is sent to a door it can't reach. Waterfall's dungeon box (z from 9850)
  held the Dwarf Cannon crate (2571,9850, square 40_153): "no path from (0, 2570, 9850) to 0,2575,9862~3". Draw pocket
  boxes on map-square edges (x/64, z/64) and check them with `webwalk route` from the neighbour. An escape's
  "no path" now counts as a failure (`role::escaping`), since the fare check never sees it (2026-11-21).
- **A quest's garden left behind:** the Witch's House garden (x 2901..2933, z 3460..3467, a hedge maze behind the back
  door) is a 100-tile pocket; `ball::escape` now walks a Steel on another quest to the back door and the shed by its key
  (Mae Steel at 2920,3466 on Jungle Potion, 1326 fails, 2026-11-21).
- **A pocket trip outliving a teleport out:** a trip planned inside a pocket to a goal in it kept running after the
  Witch's catch teleported the Steel out (witch.rs2 p_teleport, by the boy): its walk leg re-clicked the back door tile
  2901,3465 from outside, the server walked it round to 2899,3465, and the re-plan failed "no path from (0, 2899, 3465)
  to 0,2901,3465~0" (Eli, Zed Steel, 2026-11-22). `role::pocket_trip_tick` now drops a trip whose start and goal share a
  quest box once the bot is out of that box.
- **A fight inside a pocket the graph can't leave:** the Witch's shed (24 tiles, x 2934..2937) is entered with the shed
  key, which also opens it from inside, but the graph had no edge out, so the survival flee, the gate's rest under attack
  and the no-path food trip all failed "no path from (0, 2934, 3463) (24 tiles searched)" while the shapeshifter killed
  Zed and Lux Steel at 0 food. Fix: a curated key transport out (gen-webwalk `ball:shed-out`, gen 11). Any pocket a
  quest fights in needs a graph exit, or flee goes nowhere (2026-11-22).
- **A building box wider than the building:** a pocket test drawn as a rectangle over a house took in the street
  beside it, so a Steel outside planned the house's door from inside: `elena::in_rehnisons` (x 2525..2535) held
  biohazard's rotten apples tile 2535,3333, "no path … to 0,2531,3329" (Bo, Kit, Ned, Tam Steel, 2026-11-22). Draw
  ground-floor boxes from the tiles reachable from inside and not from the street (`webwalk route` per tile).
  Same for islands: `role::on_karamja`'s box and its 40-tile Musa officer radius took in Mudskipper Point (mainland,
  x ≥ 2984 south of Port Sarim), so Tam Steel at 2987,3176 with 0 coins walked to Luthas's banana trees: "no path … to
  loc0,2930,3155" 63 times an hour (2026-11-22). Karamja ends at x ≈ 2972 (`role::KARAMJA_EAST_X`).
- **Every box goes through the registry and its test (2026-11-22, after the four above):** a quest's room or pocket box
  is an `Area` in its module's `BOXES` (`quest::boxes`), and its `in_*` fn is `AREA.at(w)`; an island's tile test goes in
  `boxes::ISLANDS`. `cargo test -p swarm quest::boxes` checks each against collision.bin: its seeds stand inside, its
  edge cuts no open floor, and a `Room` is one component with the doors closed (a `Region`, with its reason, one with
  every door open); islands have no tile reachable on foot from Lumbridge. `every_box_is_registered` fails on a new
  unregistered `in_*`/`on_*`/`at_*` helper. Debug a box with `BOX=<name> … quest::boxes::tests::draw -- --ignored
  --nocapture` (the map around it) and `…::fit` (rects for the area its seeds reach). The first run fixed 17 boxes and both Karamja tests (the mainland shore south of Rimmington).
- **A wall npc on the path:** npcs with blockwalk=all + moverestrict=nomove wall their tile on the server
  (World.ts changeBlockCollision) but not in the static map. The Brimhaven fly trap (npc 151, 2761,3155) ended a no-danger
  leg from 2876,3120 on its own tile: Ula Steel re-planned "walk 1 → 2761,3155" beside it (huntrange 1) for 5 min,
  died, and the trip wedged at 314 s (priestperil bank, then fishingcompo training, 2026-11-22). The renderer now never
  steps onto a `webwalk::graph::WALL_NPCS` spawn (151 fly trap, 152 Draynor Manor nasty tree; RENDER_VERSION 11). A
  walking blockwalk npc (fluffs' kitten crates) is still the spec's problem.
- **A quest that ends inside its own pocket:** `role::plan` checks the escapes with the current quest's own pocket
  skipped, and a Done (or STUCK) inside it went straight on to the next quest's first trip in the same plan: Pip and Rex
  Steel finished Priest in Peril by Drezel downstairs, "no path from (0, 3439, 9896) to 0,3092,3243~3 (41 tiles
  searched)", once per completion. `plan_bot` now runs the escapes after a quest ends, before picking the next (2026-11-22).
- **The essence mine, left on another quest:** Aubury's mine (`Region::Mine`, x 2870..2960, z 4790..4880) has no graph
  exit: its portals (loc 2492, `ids::MINE_PORTALS`) land where the wizard who teleported you stands
  (essence_mine.rs2 `%exit_essence_mine_coord`, per player), so no fixed curated transport fits. A reload resumed Ada
  Steel on ball at 28/28 essence mid Priest in Peril stage 9: "no path from (0, 2926, 4818) … (825 tiles searched)",
  the bank trip and the food trip failing alike. `role::mine_escape` (in `escape_plan`, every quest but priestperil,
  whose `Do::Essence` leaves itself) takes the nearest portal (2026-11-22). The STUCK text no longer says "fare and
  food" when the food fetch failed (`role::no_path_why`).
- **Stale generated data:** after a change to `gen-webwalk.mts` or the renderer (`RENDER_VERSION`, `GEN_VERSION`),
  run `scripts/gen-webwalk.sh` in the shared checkout before the reload, or live bots keep the old graph.

## 2. reach/op: "opN npc/loc … timed out", "take … timed out", "I can't reach that!" (164, 18%)
The engine's reach rules are stricter than "within 1 tile":
- **Objects:** take from the obj's own tile or the 4 orthogonal neighbours with no wall between (`quest::obj_reach`).
  "Within 1" picked the far side of the Ernest poison wall and the cook's coop wall.
- **Npcs:** talk from a tile beside the npc with no wall between (Ned's wall). Wandering npcs walk through doors that
  then shut (the Lumbridge cook): talk straight away if reachable, else walk to their current tile.
- **Locs:** some locs accept only one side (Blue Moon chest: north only). Every loc step walks to a tile the server
  accepts (`fix-locreach`). Some need an exact stand tile (the Plague City pipe, the ladder's approach tile).
- **Wrong coordinates:** check the spawn in the map files (the ghost skull is at 3120,9567, not 9565).
- **A pocket box one tile short:** a teleport lands just outside the box that names the room, so the escape picks
  another room's door it can't reach (Waterfall raised room: the key lands on 2604,9901, the box began at 9902). Check
  every box against the script's `p_teleport` targets. Likewise the Waterfall ledge can't reach the tree (blocked row
  between): its exit is the barrel on the ledge (2026-11-20).
- **A room box too big:** a pocket box that spills into the next building makes the escape op a door the bot can't
  reach from there (Bravek's office box took in 2530,3311, the building south: "op1 loc 2528 … timed out", "I can't
  reach that!" ×6 → relog loop, biohazard). Fit every room box to its walkable tiles (`webwalk route` from inside,
  "0 doors" = same room) (2026-11-21).
- **An escape that drops its stand tile:** a box spanning two rooms (the Witch's House: porch + rooms, inner door 1530)
  turned the exit's `OpLocLand` into a bare `OpLoc`, so the porch op'd the front door through a shut door ("op1 loc
  2861 … timed out" ×19, two relogs, Zed Steel). Every `escape_actions` now converts its `Do` with the one
  `quest::escape_plan` (travel to `at` first, then the op; `check_escape_stands` sweeps each quest's pockets in its
  tests). Never hand-build escape actions from a `Do` (2026-11-22). `priestperil` still hand-builds bare ops.
- **Blocking:** the bot can block the npc it needs (Sir Vyvin beside the only cupboard search tile: wait on the
  room's west side). Shared spots need spreading (imp spots: `IMP_SPOTS`, rotated every ~3 min).
- **Crowding a one-yield loc:** a normal tree falls on every log, and OpLocAny (nearest, no claims) sent several
  Steels to one tree: one gets the log, the rest wait out 15 s on the stump, six in a row stop the training or relog
  ("FAIL op1 loc 1278 … timed out" from a tile beside the tree, 8 Steels, 2026-11-22). Training trees now go through
  `task::gather` with claims (`train::chop_actions`). The "I can't reach that!" lines next to them came from the
  combat filler after "training stopped", not from the trees.
- **A skilling roll counted as a failure:** with claims the chops still timed out from the adjacent tile, because a
  bronze axe at level 1 hits ~25% a roll (trees.dbrow 64,200) and gather's 15 s left ~5 rolls. Each counted toward the
  relog and `train_fails` (Fen Steel relogged, then stopped Firemaking, 2026-11-22). Training chops now get
  `train::CHOP_SECS` (30 s), and a training-tree timeout counts 1 in 5 (`role::chop_quiet`, as fleet.rs does).
  A skilling timeout is never a FAIL: match the fleet's quiet counting.
- **A fight radius met across a wall:** `Do::Kill` arrives within 6 tiles of `at`, and on the Troll Stronghold's top floor
  the entrance strip (x 2835+) is 4 tiles from the general's spawn 2831,10086 across a blocked strip (x 2833-2834); the
  generals' hall is reached only by door 3776 at 2838,10057. The server's path stopped on 2835,10086: "I can't reach that!"
  ×N into a 45-min stage cap (Ivo, Ned, Wyn Steel, troll stage 6, 2026-11-28). Fix: a `Room` box for the npc's room
  (`troll::HALL`, fit from the spawns) and a `Travel` into it before the Kill. Check every Kill/Talk `at` with
  `webwalk route <stand> <at>` from the side a bot arrives on: "no path" or a door count > 0 means a room box.
- **Loc state changed under us:** a picked banana tree is the next loc id (2074–2077), and another bot leaves the
  coffin open. The world model tracks loc changes: target the current id.

## 3. stage-cap: "stage N for 45 min" (104, 11%)
`MAX_STAGE` is 45 min. A long gather stage needs its own cap (Prince Ali and Imp Catcher get 120 min). Otherwise it's
a silent loop the repeat guard didn't catch: read the `seen` field for the step it was on.

## 4. loop / livelock (59, 7%)
The repeat guard gives up after a one-shot step is planned 12 times in a row. Known causes:
- **A sticky message:** a step that reads "the last X message" and only moves on it never makes a new message, so it
  reads the same one forever. Firemaking's "You can't light a fire here." sent 11 Steels walking fire tile to fire tile
  for 22+ min (triage no-progress; Zed Steel 3197,3245 ↔ 3198,3230, 2026-11-22): every move must end in the action
  that answers (`Do::Light` walks *and* lights in one plan, on a tile `train::fire_spot` checks for fires and locs).
  The triage line "now: walk to X for 1374 s" is the no-progress time, not the action's age: exec's deadlines held.
- **Full pack:** withdraw-all overfills, the full pack sends the food back to the bank, repeat. Withdraw exactly
  what's short (`Do::WithdrawN`), capped at free slots − 1. Make room before a key step (`Do::MakeRoom`), because a
  key dropped to the floor from a full pack may be given only once (Rovin).
- **The journal reads the wrong stage:** a one-word fragment ("ashes") or a line that an earlier stage also contains
  (Goblin Diplomacy). `stage_of` ignores both now. A test checks every stage of every quest reads as itself: extend
  it for a new quest.
- **A loc op that's already "done":** `OpLocChoose` finishes on `land`, and its OpLoc checks `until` before the first
  send, so `land == at` (a knock or a talk through a door that moves nobody) never sends the op. The Steel stands still
  re-reading the journal (`exec button <quest com>`) into a LIVELOCK. Priest in Peril's temple-door knock (Ada, Gus, Kit,
  Vic Steel at 3408,3489, 2026-11-22). Use `Do::OpLocTalk` (done when the chat closes) for an op that doesn't move you.
- **An npc that already holds the item refuses a second, in chat only:** Elena replaces every Biohazard vial we don't
  hold, also one an errand boy holds (server-only %bioerrand), and the boy's refusal is a chatnpc line, no message, so
  the Talk to him looped into a LIVELOCK (Ada Steel, stage 13 at 2932,3219, 2026-11-22). Read the refusal line from
  `w.texts` while fresh (`text_frame`), and act on it (drop the surplus vial).
  Match a chatnpc line by its **start**: `~chatnpc` wraps each line at 380 px (`split_init`) into one component per line,
  so a needle spanning the wrap never matches ("contemplating the|sublime.", the same LIVELOCK again, 2026-11-22).
- **An action's `until` already true before it is sent:** `UseOnNpcOnce` ended on "a slot filled" (`FreeAtMost(27 −
  used)`), which a 28/28 pack meets at once, so the herb was never handed over and the Steel stood re-reading the journal
  (watchdog "interface main Some(8134) … exec button 7365" alternating with "exec idle") into a LIVELOCK, then died there
  to the jungle spiders with no food: `survival_tick` skipped food-less Steels even under attack (Bo Steel, Jungle Potion
  progress 4 at 2801,3094, 2026-11-22). `auto::tests::jungle_every_progress_value_plans_an_act` plans every progress
  value × held herb × full pack and checks the last action isn't done before it starts: copy it for a quest's sweep.
- **False COMPLETE:** done only when the quest list is green or the game said "Quest complete".
- **Wrong sub-step for the place:** `dungeon()` called `pebble_and_tomb()` inside the tomb (23 climbs).
- **Re-buying:** a second rum after a reload, 4 bronze pickaxes. Check what's done before buying.
- **Another runtime undoes the step:** supply re-wields the best scimitar it carries. A guard keyed to "the last step
  is an Unwield" drops on the bank trip that follows, so Waterfall's Unwield and DepositAll alternated forever (Ula
  Steel, "bank: [DepositAll(1329)]" ×730; the alternation also beats the repeat guard). Key such guards to the state
  (`waterfall::gear_off`), not the last step.
- **Supply swaps a quest weapon back:** a weapon off the ladder (Silverlight, Sheep Herder's prod 278) reads as
  "unarmed", so supply re-wields the scimitar and the quest's `Wear` plans 13 times. Add the weapon to
  `supply::QUEST_WEAPONS` (Ned Steel, sheepherder stage 4, 2026-11-21).
- **Journal state outlives a temporary or shared npc:** Sheep Herder's penned sheep is `npc_add(.., 150)` (90 s) and
  any Steel's feed kills any penned sheep of its colour, but the varp keeps "herded". The Steel waited in the pen forever
  (Pip, Tam Steel at 2595,3362). Decide at the spot from what is visible (`sheepherder::lost`), on both sides of the gate.
  A decision made only at one spot ping-pongs when the other spot decides the opposite: at the spawn, a sheep of the colour in view outside the pen is herded whatever the journal says (`free_in_view`; Ivo Steel 2593,3362 <-> 2613,3348, 23 min, 2026-11-22).
  Likewise a prod that leaves the sheep in place means its target tile is taken (players and npcs block npcs): avoid it
  for 30 s instead of six identical prods into a STUCK (Lux, Wyn Steel, 2026-11-22).

## 5. bank-missing: "the bank has no N" (51, 6%)
Another quest's bank-first rule banked this quest's item (Prince Ali's key and disguise, Golrie's key), or it was
used. Every quest withdraws its own keep-list items back (`keep_items`); the stage must also re-get a lost item (buy
Leela's key, a new pebble from Golrie) rather than fail.

## 6. dialogue and interfaces (10 + part of "other")
- A message box must be clicked past before the next step: cupboard search, cellar gate, "You find a kitten!".
- A loc that prints nothing on op must end on something else (`Done::Level`, `Done::NpcGone`, an item).
- An interface left open blocks the next one: re-reading the journal blocked the reward; Wield/Unwield close
  interfaces first. Never close a trade window.
- The chat closing once isn't the end: Traiborn's bone loop needs `Do::TalkUntil`.
- A started quest that reads stage 0 (the npc shows its in-progress menu to the start choices): gen-guides files the
  journal's shared started-header under stage 0, and an inventory-dependent branch can hide every other line (Jungle
  Potion at progress 2 holding the unidentified snake weed). Infer the stage from the held item (2026-11-22).
- The reverse: a found stage that reads as the get stage. Jungle Potion's progress 4/6/8 without the identified herb
  repeats the "I need to pick" line, so the Steels searched the palm again and again, one unidentified herb each, to
  28/28 (watchdog "interface main Some(8134)" every 30 s: only the journal re-read, not the cause). Identify the held
  herb first (2026-11-22). The last herb (progress 10, the cave's Rogue's Purse) had been left out: outside the cave the
  graph's in-cave pick read as a "path" STUCK ("no path … to loc0,2850,9476"); check every get/found pair, not most.
- A transport edge whose op sometimes talks instead of moving: the Gnome Stronghold's south gate (gen-webwalk CURATED
  gnomegate-n) opens Femi's boxes chat on the first entry from the south (%femi_help = 0, she spawns at 2459,3382), so a
  web-walking trip through it waits out the transport. Now any trip answers it: a chat that opens while a travel loc op
  is pending is clicked through and its option picked from `sched::LOC_CHAT_CHOICES` ("OK then."), an unknown option
  left alone; add a transport's answer there. The gate still refuses entry at %grandtree = obtained_lumber_order and
  exit at released_prison (a guard's chat, then the transport fails and every bot avoids it for 10 min) (2026-11-22).
- Training targets taken in list order: every idle Steel took the first TRAIN_FOR quest with a step, so all 17 trained
  Firemaking for Sea Slug and none Agility (16 min after 2f62d5b). `role::train_for` rotates the list by draft offset.

## 7. survival and combat (deaths: White Wolf Mountain 34, Delrith 22, ice dungeon 7)
Tick-eat whenever carrying food; count attackers within 10 tiles (wizards cast from range); flee once, at half hp
with 2 food; no fight below 2× the target's max hit (`survive::gate`); give a dangerous stage enough food
(`survive::need`). Target contention: `exec::attack_target` (attacker first, then nearest unfought), and fight back
the attacker on "I'm already under attack!". A fresh 10-hp account isn't a Steel: test with Steel stats.
Poison kills after the fight, wherever the Steel stops next (Jungle Potion's vine tribesmen, severity 55: ~330 hp over
16 min; six deaths beside Trufitus, 2026-11-22): carry an antipoison and drink it on "You have been poisoned!".
Web walking counts a tile in reach of five aggressive npcs like one in reach of one, so a Travel (and a flee's Travel to
`survive::refuge`) can cross a pack: Trollheim's five thrower trolls (ranged 10 each, huntrange 8) killed Ivo Steel at
2901,3700 ("3 attacker(s), max 30", 2026-11-26). Walk such a stretch hop by hop in the spec and give the pocket a local
refuge (`troll::refuge`). A quest-fight flick (Protect from Melee, quest_target only) never covers a Travel.

## 8. random events
The mime, strange box and strange plant interrupt questbot runs (only rcarmy handles events). Don't read a questbot
stall during an event as a quest bug. A refused strange plant is remembered for 5 min.

## 9. role and scheduling (the "idle Steels")
- Frozen: every open quest's slots taken, yet the bot still counted as questing, so combat and recovery skipped it.
  It rests 5 min, not questing, then looks again.
- Retired early: "all done" must mean all completed; a stuck quest is retried after 30 min.
- Requirements: `quest::missing` skips a quest the bot can't do yet (skills, quest points, combat 40 for the
  fortress) without marking it stuck.
- Skill-blocked quests: `quest::train` (squire's own, else `quest/train.rs`: `REQS` per quest, one method per skill)
  trains them while nothing is open, for ORDER quests and the `TRAIN_FOR` list outside it. A quest whose short skill has
  no method (Agility, Herblore) isn't trained for at all (2026-11-21).
- Shared resources run out: Bob's 5 pickaxes (shop stops on "out of stock"), the coin desk's 3-tile radius (now 20),
  the bar desk keeper with no bars.

## 10. process (how the work itself went wrong)
- **Teleport passes, on foot fails.** `--teleport` tests quest logic only. A quest is done when the live Steels
  complete it (the ledger's CONFIRMED), not when a local run passes.
- **Unmerged fixes piled up** on 30+ branches, each waiting for its own live check. Now: merge, reload, ledger
  entry, move on. The watchdog finds the ones that didn't hold.
- **Live ≠ local.** Local runs lack the fleet (desks, treasury) and other bots (shared spawns, open coffins), which
  is another reason the live Steels are the test.
- **Idle watchers.** A subagent left waiting on a monitor wakes up only to say "that was the old watcher". Agents
  don't watch any more; the watchdog runs on the orchestrator's timer.
- **Expensive context.** 50 forked subagents started at a median 517k tokens of inherited context: 2.1 G tokens
  re-read (2026-11-18/19). Use the `quester` / `debug` agents (fresh, briefed) instead of forks.
- **Gnome log op'd from mid-log / contention:** `train::obstacle` fell back to LOG anywhere off the other boxes, so a Steel at
  2474,3433 (or a pipe exit) op'd the log from there and timed out (Rex Steel, 2026-11-22). LOG now only from x 2470..2478,
  z >= 3436; elsewhere the trip to the start tile (radius 0). Course obstacle timeouts are quiet like training chops
  (`train::course_loc`, `role::chop_quiet`: 1 in 5 counts).
