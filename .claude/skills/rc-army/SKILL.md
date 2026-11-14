---
name: rc-army
description: Run, monitor, tune and debug the runecrafting bot army (bots/crates/swarm, binary rcarmy). One Crafter (Runelord) crafts air runes in the Air Altar, and N Runners do Rune Mysteries, mine essence and trade it to him, with no cheats. Use it whenever the user asks about the RC army, the bot army, xp/h, Runelord, runners, essence, trades, "how is the army doing", "add more bots", "stop/start the bots", or when a runner is stuck, dead, failing trades or looping. Also use it before changing army code (army.rs, exec.rs, rcarmy.rs) or its routes.
---

# RC army

Design and rationale: docs/DECISIONS.md, "RC army design". Code: `bots/crates/swarm/src/{army,exec,world,net,routes}.rs`,
`bots/crates/swarm/src/bin/rcarmy.rs`. Map data: `bots/data/routes.json` (from `scripts/gen-routes.sh`).

## Run it (detached, auto-restart, graceful stop)
```bash
scripts/rcarmy.sh start 45     # builds if needed; supervisor pid in .tui/rcarmy.pid, log .tui/rcarmy.log
scripts/rcarmy.sh status       # main account RC level / xp / runes / xp/h, bots online
scripts/rcarmy.sh stop         # every bot clicks logout (control file "shutdown"), then the process exits
```
Prefer `stop`/`start` over killing the process. A hard kill leaves every account "already logged in" for ~60 s
(the server's timeout), and interrupts quest dialogues and trades. Batch code changes, then restart once.

## Watch it
- TUI: `scripts/tui`, press **r** for the RC Army view: xp/h (10 min / 60 min / total), runes, xp-per-minute sparkline,
  army table, trade desk, events. **j/k** select a bot, **p** pause/resume it, **+/-** change active runners. These
  write `.tui/rcarmy-control.json`, which the swarm polls every 2 s.
- Raw: `.tui/rcarmy.json` (status, rewritten every second), with per-bot `inv` (obj ids), `pid`, `stage`, `last_error`.
- Monitor (wakes you on what matters):
  `tail -n 0 -F .tui/rcarmy.log | grep --line-buffered -E "DESYNC|panicked|restarting|DIED|XPH"`
- Server cost: `scripts/ticks.sh 500` (46 active bots ≈ 31 ms mean tick).

## Measure xp/h honestly
Use `xph_60m` from a window with **no restarts**. Restarts dip the 10-minute rate for ~5 min. Quote it with the
runner count, trades/h (count `→ crafter` lines), declines, and tick ms. Baselines (2026-11-14): ~420 essence/h per
delivering runner (≈2.1k xp/h each at 5 xp/ess); a clean trade takes ≈2 s, so the crafter saturates around ~50 runners.
If the trade queue stays ≥ 3, the crafter (trade desk) is the bottleneck, so stop adding runners.

## Failure catalog (all hit live on 2026-11-14; read before touching the code)
| Symptom | Cause | Fix in code |
|---|---|---|
| "Other player declined trade." | a 2nd pending OPPLAYER4 walks the player after the window opened | one op per side; crafter answers a fresh request once |
| runner leaves mid-trade | offering moves essence out of the inventory → planner thinks "done" | hold while `in_trade()` |
| "X is busy at the moment" for minutes | level-up chat box open on the crafter | auto-dismiss stray chat when the bot has no plan |
| dialogues "timed out (chat None)" en masse | auto-dismiss closed a fresh NPC chat between actions | only dismiss when `!exec.busy()` |
| Aubury "timed out", package gone, no notes | Aubury gives notes on the *next* conversation | stage → sedridor-2 when the package disappears near Aubury |
| "op1 npc N timed out (visible npcs …)" | NPCs only visible within ~15 tiles | walk within 6 tiles first |
| "I can't reach that!" at stairs/ladders | wrong side of a forceapproach loc | engine-verified approach tiles (`_approach` in routes.json) |
| stuck at a wall next to a door after a restart | route resume skipped a door step | resume never skips a door within 8 tiles |
| bot holds 3 items (shortbow, sword, shield) | died: dark wizards (Varrock), highwaymen (by the air ruins) | avoid zones in gen-routes; Duke/Bob/bank recovery |
| `macro_pickaxehandle` in inventory | mining random event broke the pickaxe | Draynor bank coins → Bob's Axes pickaxe |
| login code 5 / 8 loops | old session still timing out / world reconnecting to login | transient: retry; avoid hard kills |
| hundreds of code-8 then stuck code-5 | burst of fresh registrations (sync bcrypt) | ≥1.5 s login stagger; clear stuck rows: `/rsarmy-db` |

## Changing things safely
- New place to walk: add a route to `bots/tools/gen-routes.mts` (`ROUTES`, and `APPROACH` for any loc you op), run
  `scripts/gen-routes.sh` and check every line says `ok`. Never hand-write coordinates for doors or approach tiles.
- New dangerous NPC: add a box to `AVOID` in gen-routes (spawn ± wanderrange + huntrange from `_unpack/225/all.npc`).
- New quest/NPC step: read the NPC's .rs2 first. Choices are matched by option text (`Dialog { choices }`).
  Multi-conversation steps need explicit stage transitions in `update_stage`.
- Test with a fresh `--runners 1` roster before scaling. The roster `bots/data/rcarmy-roster.json` is runtime state
  (gitignored); deleting it restarts everyone at the tutorial with new characters only if the names are new.
