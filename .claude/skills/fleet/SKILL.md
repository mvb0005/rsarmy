---
name: fleet
description: "Run, monitor, grow and debug the curriculum fleet (inside rcarmy, bots/crates/swarm/src/fleet.rs): the Quartermaster desk at Falador west bank, ore Gatherers at Rimmington, Doric's Quest questers, and the wide interim jobs (woodcut, mine, fish) dealt over many small sites. Use it whenever the user asks about the fleet, the curriculum bots, Doric's Quest bots, the Quartermaster or kits, \"grow the fleet\", \"how many bots are levelling\", or a fleet bot is stuck, lost or failing. Not for the RC army (that's rc-army)."
---

# Curriculum fleet

Plan and why: docs/CURRICULUM.md. The fleet runs **inside rcarmy** (one process, roster, control file, status file and
hot reload; user, 2026-11-16: no parallel systems). Its jobs (`Job::is_fleet`: Quartermaster, Gatherer, Quester,
Woodcutter, Digger, Fisher) are planned by `bots/crates/swarm/src/fleet.rs`: `fleet::think` is called from rcarmy's
session before the RC planner. Accounts are "<Given> <Trade>" with password `rsarmy-fleet`. `Digger` (drop-mining) is
deliberately not `Miner`, so the RC army never recruits it as a ferry.

## Run it (through rcarmy; see the rc-army skill for start/stop/reload)
- Size: in `.tui/rcarmy-control.json`, `"fleet": {"size": 343, "gatherers": 6, "questers": 10}`. It grows one bot per 2 s
  poll, and new logins are capped at 2 per 2 s.
- Status: `.tui/rcarmy.json` → `"fleet"` (members, jobs, sites, Quartermaster stock, kits, doric_done, per-bot rows).
  Fleet bots are not rows in the RC army table.
- Code change: `scripts/rcarmy.sh reload` (every bot stays logged in).

## Roles
- **Quartermaster**: stands on (2946,3370) at the Falador west bank, holds clay/copper/iron notes, trades one partner
  at a time (`fleet::Desk`).
- **Gatherer**: mines at Rimmington, banks at Falador west, withdraws notes, trades them over. The first gatherer
  power-mines copper to Mining 15 (iron needs 15).
- **Quester**: kit (6 clay, 4 copper, 2 iron notes) → bank un-notes → Doric inside his house (route opens the west
  door) → talk twice. Done = 1,300 Mining xp on a quester (the quest varp isn't sent). Then `assign_job`.
- **Woodcutter / Digger / Fisher**: a site from `bots/data/fleet-sites.json`, least loaded per cap. While kits are in
  stock, `draft` pulls site workers without Doric back into the quester slots.
- Sites: `python3 bots/tools/gen-fleet-sites.py`; routes: `scripts/gen-routes.sh fleet` (→ `bots/data/fleet-routes.json`,
  incl. `f_tower_to_*` for bots recovery brings to the Wizards' Tower). Every line must say `ok`.

## Pitfalls hit (2026-11-16)
- Never run the route generator through a symlinked `server/` with relative paths: from a worktree it rewrote the main
  checkout's routes.json. `scripts/gen-routes.sh` now uses `$ROOT`.
- Two `sh.lock()` in one expression deadlocks silently.
- "Accepted trade." arrives before the inventory update: book the trade when the stock moves (`done_at`).
- Enqueue at the desk only with business; otherwise the desk picks a partner that already left.
- A route's first waypoint can be a whole 40-tile leg from its start: "on this route?" includes `route.from`.
- Doric's house: a target 3 tiles away was outside the wall ("I can't reach that!"). Arrival there is within 1 tile.
- Status levels read 0 until the server sends stats after login: don't judge a bot by them in its first seconds.
- Clay is the bottleneck: 2 rocks at Rimmington.
- Deaths: the server says "Oh dear you are dead!" (no comma). `"fleet" → "deaths"` in status counts them by "<site> / <nearest npc>".
  Most killers are ordinary aggressive monsters near a site (jail guards and young dark wizards in Draynor), not random
  events: `gen-fleet-sites.py` keeps work tiles 16 tiles from aggressive/ranged spawns (6 for cowardly). Escorts don't
  fix it, because those monsters respawn. A random-event monster ("It's not after you.") can only be fought by its
  target, so the counter is walking off (events.rs `NPC_GUARDIANS`: tree spirit, river troll, zombie; plus swarm,
  triffid, golem).
- When a site disappears from fleet-sites.json, its workers are reassigned on their next think.
- Fishing: one OpNpc per inventory, and no re-clicks while the server loop runs. A re-click mid-loop *ends* it
  (saltfish.rs2: op1 with `%action_delay` not now/now+3 falls through), so click again only when the spot moved, after
  a level-up or box, or after 60 s with no catch. Ceiling: shrimp 48/256 a roll every 5 ticks, about 2.2k xp/h at
  level 1 and about 4.4k at 23.
- Lost tools (a death keeps 3 items): `retool()` takes coins from the Draynor bank (the tutorial leaves 25) and buys a
  net at Gerrant's or an axe/pickaxe at Bob's. Bob stocks 10 axes and restocks slowly, so a big queue takes ~1 h.
- A message box blocks drops; World keeps `chat`/`main_if` until the caller clears them, so check once, not in a loop.
- Kit trades failed three ways after the merge (all fixed): drafted questers arrived full ("not enough inventory space";
  they bank junk first); a re-request in the one-frame gap between the trade and confirm screens closed the trade
  (no request/answer within 3 s of a window); a hot reload reset the desk's partner while a window was open (the
  Quartermaster now follows `trademain:otherplayer`, com 3417).

## Verify
`"fleet"` in `.tui/rcarmy.json` shows `kits_given` and `doric_done` rising; the log has `desk: kit → <name>` and
`<name>: Doric's Quest done → Woodcutter at wc_…`. Quote tick time with fleet numbers (`scripts/ticks.sh 100`).
