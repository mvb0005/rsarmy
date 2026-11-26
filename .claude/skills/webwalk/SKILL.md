---
name: webwalk
description: >-
  Web walking for the bots. Use it to regenerate the map data after a content change (scripts/gen-webwalk.sh), render or inspect a trip and its tick ETA (the webwalk CLI), test a trip live on the local world (travelbot), make a bot go somewhere with Action::Travel(Goal), or debug a bot that travels wrong, is stuck at a door, can't board a boat, or logs "webwalk: no safe path". Also use it before adding transports (stairs, ladders, shortcuts, spells, jewelry) or changing travel costs. Triggers on "go to", "walk to", "travel", "web walk", "route", "path", "ETA", "how long to get there", "stuck at a door".
---

# Web walking (`swarm::webwalk`, `swarm::sched`, `Action::Travel`)

Design and numbers: `docs/DECISIONS.md` (2026-11-17, web walking). Code: `bots/crates/swarm/src/webwalk/`
(map, pathfinder = the server's BFS port, graph, render, eta, service), `src/sched.rs` (tick timeline), `src/travel.rs`.

## 1. Data (once per checkout or worktree, and after any content/map change)
```bash
scripts/gen-webwalk.sh        # 5 s: bots/data/webwalk/{collision.bin,doors.json,transports.json,meta.json}
```
It's gitignored and stamped with the engine and content SHAs. It also rewrites the committed golden fixtures
(`bots/crates/swarm/tests/data/webwalk-golden.json`). The file is unchanged unless the commits changed; commit it if they did.
Check with `cd bots && cargo test --release -p swarm --test webwalk_golden --test webwalk_routes -- --include-ignored` (the route tests are ignored by default: slow in debug).
Both must pass. "SKIPPED: no … collision.bin" means you didn't generate the data.
**The live bots render through the webwalk service pod** (StatefulSet `webwalk`, `webwalkd`,
`src/webwalk/remote.rs`, since 2026-11-19).
- **One renderer and one shared cache**, on its volume (`/cache/cache.jsonl`, kept across deploys). It also holds the
  ETA history and every army's live trips, and pushes the merged trips to the spectate map.
- **The armies keep a graph to execute trips with,** and ask the service: a memo plus worker threads, so a think never
  waits. They're switched on by `"webwalk": "webwalk:7070"` in their control file. If the service is unreachable they
  render locally for 30 s, so a walker rollout never stops a bot.
- **Map data or renderer change:** regenerate in the shared checkout (`/home/mvb/rsarmy`; the image copies
  `bots/data/webwalk/` from there), then `scripts/swarm.sh image && scripts/swarm.sh webwalk-deploy`, which deploys
  that pod alone. The armies' own graphs, which they use only to execute steps, take the new data on their next deploy.
- **Inspect it:** `scripts/swarm.sh webwalk-info` (cached, renders, hits, joins, paints per pod).
- **Seed the cache from the host:** `scripts/swarm.sh webwalk-seed` (renders of another graph version drop at load).
- **Measured 2026-11-19:** the pod uses 58 MiB, the cache was seeded with 9,364 renders, and the first minute served 53
  hits and 354 joins against 8 renders.

## 2. Render a trip (no bot, no server)
```bash
bots/target/release/webwalk route 0,3222,3222 0,3093,3243,2               # level,x,z → level,x,z,radius
bots/target/release/webwalk route 0,2946,3370 0,2595,3234,3 --coins 100   # fares unlock the boats
```
It prints each step with its ticks, then tiles, doors, risk, coins and the ETA from full energy. Default caps are a fragile
bot with nothing on it. `--hp N --combat N` renders as a bot with those base levels (the danger layer it would see);
`--sturdy` drops the danger layer; `--item OBJ:N`, `--level magic:25` and `--varp ID:V` add abilities.

**Danger layer** (graph.rs `Danger::view`). Under `FRAGILE_HP` (25) base hitpoints a bot is fragile: every hostile spawn in
`bots/data/danger.json` costs `DANGER_MT` per tile in reach, every `AVOID` box blocks (the wilderness too) and the trip's
risk is capped at `MAX_RISK`. At 25+ hp it's level-relative: a spawn weighs ⌊16·maxhit/hp⌋ on the tiles where it would
attack (outside the wilderness the engine skips players over 2× the npc's level for most hunt modes), weights add up,
and a box holds only while a spawn in it weighs `BOX_WEIGHT` (2) and attacks. No wilderness box for sturdy bots.
Npc threats come from `bots/tools/gen-danger-npcs.py` → `bots/data/danger-npcs.json` (run by `scripts/gen-webwalk.sh`;
`[name, vislevel, maxhit, nottoostrong, huntmode, reach, size, wall]` for every npc that hunts, has an attack handler or
walls its tile, from the content alone); an npc missing there counts as deadly. `reach` (config attackrange with an
ai_applayer2 handler, else 1) feeds the gatherers' flee (events.rs `attack_reach`) and danger.json's spawn reach
(gen-fleet-sites.py `spawn_r`); `wall` (blockwalk=all + nomove) walls a hostile spawn's tile (graph.rs `Danger::wall`). A sturdy bot's risk cap is `MAX_RISK × (hp + food heal) / hp` (`Caps::risk_budget`,
food from its inventory via `quest::survive::FOOD`): supply food *before* the trip is planned. Render a profile matrix
with `--hp/--combat [--food HEAL]` after changing any of it.
`WEBWALK_NOCAP=1` shows the over-risk path instead of refusing it (debug only).

## 3. Test live, LOCAL WORLD ONLY (it uses cheats)
The shared local dev world listens on 53594/18888 (`engine-local-boot` skill). Use your own account:
```bash
bots/target/release/travelbot --port 53594 --web-port 18888 --user wwtest1 --tele 1,3211,3220 --to 0,3222,3222,2
bots/target/release/travelbot --port 53594 --web-port 18888 --user wwtest2 --tele 0,3029,3217 --cheats "give coins 100" --to 0,2956,3145,2
TRAVEL_TRACE=1 bots/target/release/travelbot …     # one [trace] line per frame: event, schedule, position
```
Success signal: `TRAVEL <bot>: <from>><goal> predicted Nt actual Mt (+d) · 0 replans · <event due/sent …>`.
For walking, doors and stairs, d = 0 is the baseline (2026-11-17); boats run about +2. travelbot refuses cheats against 43594.

## 4. Use it in a role
`Action::Travel(Goal::near(level, x, z, r))`, or `Goal::Loc{…}` for "stand where this loc can be operated".
- It's Done when the bot is in the goal. `Failed("webwalk: …")` means no safe path, can't pay the fares, or stuck after 2
  re-plans. Hold and call HELP (`nav::help`); never wander off.
- Renders are cached by start, goal, usable transports, fares and the avoid layer. A bot near a cached trip to the
  same goal joins it. The cache is `bots/data/webwalk/cache.jsonl` and also stores measured trips.
- A Travel thinks on every frame (rcarmy `exec.traveling()`). Don't dismiss chat boxes while one runs: boats and
  jewelry read their own dialog (rcarmy only dismisses chat when exec is idle).

## 5. Debugging
- **Stuck at a door:** the timeline skips through when a walk to a door stalls next to it (someone opened it). If it
  keeps failing, check the door's handler kind in `bots/data/webwalk/doors.json` (`door`/`special`) and its
  open-state bits.
- **"no safe path … exposed N > 330":** the trip crosses hostile reach (White Wolf Mountain) and there's no affordable
  boat. Give coins or accept it. `DANGER_MT` and `MAX_RISK` are in `webwalk/render.rs`.
- **A transport isn't used:** look in `bots/data/webwalk/transports-skipped.json`, which lists conditions the parser
  couldn't read. Add the pattern to `parseReqs`/`parseLanding` in bots/tools/gen-webwalk.mts, or curate it like
  BOATS. Bump `GEN_VERSION` when the output changes for the same commits.
- Transports that fail 3× are avoided by every bot for 10 min (`travel.rs` FAILED).

## Pitfalls (2026-11-17)
- Diagonal doors (the Wizards' Tower ladder room) put their open variant on a neighbour tile. The renderer never waits
  there, and legs just past a door get 2 steps of slack.
- The Musa Point sailor tile has a one-sided wall: boats board from any tile within 2.
- A test harness that resumes every chat box makes boats fail at "talk".
- (2026-11-21) A door whose open variant walls off the only way on (Mourner HQ door 1530 at 2546,3325 → a one-tile
  vestibule): renders now close it behind them (`door 1531 at 2547,3325`, doors.json [10] = the open variant, gen 9).
  A leg the certification refuses is banned and re-searched (up to 3) before "the server can't take that step".
- (2026-11-26) Random chance fails (agility climbs, logs, stones: "You fall and hurt yourself", "You lose your footing", "You slip"; `CHANCE_MSGS` in travel.rs) never count toward the 3-fail/10-min transport ban or the re-plan cap: the line `TRAVEL <bot>: chance fail on <transport>; retry` and a fresh render from where the fall left us. Under 30% hp it eats carried food, else fails the action so the job's survive rules run (12 tries max). The ban is for deterministic stalls only.
- (2026-11-22) "The server walked the bot somewhere else" is usually a script teleport plus moveNear, not a collision bug:
  the export *is* the engine's collision (`changeLocCollision` after `gameMap.init()`), so check the engine's own
  `findPath` first. Witch's House: Nora T. Hagg (witch.rs2) teleports anyone she sees in the garden to 2929,3456; the
  still-pending click on 2901,3465 then ends at 2899,3465 (the nearest tile from outside). The garden's exits are
  DOOR_RULES (gen 10): back door garden → porch, front door inside → out.
- (2026-11-26) The landing parser drops some handlers **silently** (no transports-skipped.json entry): an if/else on
  `loc_angle`, `movecoord(loc_coord, …)`, a `@label` jump, calc() chains, forcemove climbs. Before saying "the graph has it",
  list the transports in the area (`transports.json` by `loc` x/z) against the content's oploc handlers. Troll country
  (gen 14) is curated in the `troll country` block; worn items gate with `req.worn` (Caps.worn, never `items`), and
  untransmitted quest varps are fed by the quester (`quest::troll::learn` → swarm::known): test with `--worn OBJ` and
  `--varp ID:V`, which the CLI takes on trust. A whole trip Burthorpe → stronghold is over a Steel's risk cap (trolls);
  the legs aren't.
