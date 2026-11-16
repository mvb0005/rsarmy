---
name: fleet
description: "Run, monitor, grow and debug the curriculum fleet (binary `fleet`, bots/crates/swarm/src/fleet.rs): the Quartermaster desk at Falador west bank, ore Gatherers at Rimmington, Doric's Quest questers, and the wide interim jobs (woodcut, mine, fish) dealt over many small sites. Use it whenever the user asks about the fleet, the curriculum bots, Doric's Quest bots, the Quartermaster or kits, \"grow the fleet\", \"how many bots are levelling\", or a fleet bot is stuck, lost or failing. Not for the RC army (that's rc-army)."
---

# Curriculum fleet

Plan and why: docs/CURRICULUM.md. Code: `bots/crates/swarm/src/fleet.rs` (roles, planners, desk trades),
`bots/crates/swarm/src/bin/fleet.rs` (sessions, control, status). Separate from rcarmy: own accounts ("<Given> <Trade>",
password `rsarmy-fleet`), roster `bots/data/fleet-roster.json` (runtime, gitignored), status `.tui/fleet.json`,
control `.tui/fleet-control.json`, log `.tui/fleet.log`. Never touch the RC army's files or process from here.

## Run it
```bash
scripts/fleet.sh start          # builds, runs detached; files in the MAIN checkout's .tui even from a worktree
scripts/fleet.sh status         # desk stock, kits, jobs, sites, per-bot state
scripts/fleet.sh size 20 3      # grow to 20 members, 3 of them gatherers (one login per 3 s)
scripts/fleet.sh stop           # SIGTERM: every bot logs out first
```
No hot reload yet: a code change means stop/start, and every bot relogs. That's fine for the fleet; it isn't spectated.
Watch: `tail -n 0 -F .tui/fleet.log | grep --line-buffered -E "FAIL|desk|DIED|PANIC|DESYNC|ended|lost|Doric|watchdog"`.

## Roles
- **Quartermaster** (first member): stands on (2946,3370) at the Falador west bank. Holds clay, copper and iron
  *notes*; trades one partner at a time from the desk queue.
- **Gatherer**: mines at Rimmington (clay ×2, copper ×5, iron ×6 rocks), banks at Falador west, withdraws as notes,
  trades them to the Quartermaster. The first gatherer mines copper until Mining 15 (iron needs 15); after that it
  mines whatever the stock is shortest of per kit share.
- **Quester**: tutorial, then the desk (kit: 6 clay, 4 copper, 2 iron notes), bank un-notes it, then Doric (2952,3451)
  talked to twice: start, then hand-over. "Doric hands you 180 coins" marks it done (the quest varp isn't sent to
  the client). Then `assign_interim` deals a Woodcutter/Miner/Fisher site, least loaded first, per-site cap.
- Sites: `bots/data/fleet-sites.json` from `python3 bots/tools/gen-fleet-sites.py`; routes from
  `scripts/gen-routes.sh fleet` (→ `bots/data/fleet-routes.json`). Check that every line says `ok`.

## Pitfalls hit (2026-11-16)
- **Never** run the route generator through a symlinked `server/` with relative paths: from a worktree,
  `../../bots/tools/gen-routes.mts` resolved into the main checkout and rewrote its routes.json. `scripts/gen-routes.sh` now uses `$ROOT`.
- Two `sh.lock()` in one expression deadlocks silently (empty log, process alive).
- "Accepted trade." arrives before the inventory update: book the trade when the stock moves (`done_at`).
- A bot must enqueue at the desk only with business (notes to give / no kit yet). Re-queueing while the window
  closed made the desk pick a partner that had already left.
- A route's first waypoint can be a whole 40-tile leg from its start: "on this route?" checks include `route.from`.
- Clay is the bottleneck: 2 rocks at Rimmington. Expect gatherers to queue on them.

## Verify
`scripts/fleet.sh status` shows `kits` and `doric_done` rising and bots moving to `sites`. The log has
`desk: kit → <name>` and `<name>: Doric's Quest done → Woodcutter at wc_…`.
Report numbers with the tick time (`scripts/ticks.sh 500`) once the fleet is in the hundreds.
