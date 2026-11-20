---
name: rc-army
description: Run, monitor, tune and debug the runecrafting bot army (bots/crates/swarm, binary rcarmy). One Crafter (Runelord) crafts air runes in the Air Altar, and N Runners do Rune Mysteries, mine essence and trade it to him, with no cheats. Use it whenever the user asks about the RC army, the bot army, xp/h, Runelord, runners, essence, trades, "how is the army doing", "add more bots", "stop/start the bots", or when a runner is stuck, dead, failing trades or looping. Also use it before changing army code (army.rs, exec.rs, rcarmy.rs) or its routes.
---

# RC army

Design and rationale: docs/DECISIONS.md, "RC army design". Code: `bots/crates/swarm/src/{army,exec,world,net,routes}.rs`,
`bots/crates/swarm/src/bin/rcarmy.rs`. Map data: `bots/data/routes.json` (from `scripts/gen-routes.sh`).

## Run it: the swarm pod (since 2026-11-19)
**Two pods:** `swarm-rc` runs the RC group (crafter, runners, ferries, miners, bank ferries, couriers, mule); `swarm`
runs fleet, steels and supply. Act on the RC pod with `SWARM=swarm-rc scripts/swarm.sh …` (deploy, logs, exec,
status). The tools (triage, fixes, quest-stuck) run in every swarm pod, one section each.
The army runs in the cluster as StatefulSet `swarm` (pod `swarm-0`: containers `rcarmy` and the spectate `feed`
sidecar), from images tagged with the git sha (docs/BOTS.md). Its roster is the `Bot` CRDs: `kubectl --context rsarmy
-n rsarmy get bots`. State lives on the pod's volume (`/app/.tui`), not on the host.
```bash
scripts/swarm.sh status                  # pods + running image sha
scripts/swarm.sh logs 200                # the army log (kubectl logs swarm-0 -c rcarmy)
scripts/swarm.sh image && scripts/swarm.sh deploy   # release main WITHOUT logouts (keeper sidecar, below)
scripts/swarm.sh recreate                # template changes (keeper, volumes, args): deletes the pod, every bot relogs
scripts/swarm.sh exec python3 bots/tools/triage.py  # tools on the pod's state (they also proxy there by themselves)
kubectl --context rsarmy -n rsarmy patch bot <name> --type merge -p '{"spec":{"paused":true}}'   # pause one bot
```
**Deploys keep every bot logged in.** A `keeper` native sidecar holds the bots' sockets while only the `rcarmy` container
restarts on the new image (same pod, same network namespace). On SIGTERM rcarmy reads its pod: no deletionTimestamp
means a deploy, so it snapshots each session (the hot reload's code) and hands the sockets to the keeper (SCM_RIGHTS);
the new container takes them and resumes. A pod deletion logs everyone out. The keeper drops anything nobody collects
within 10 min. Verified 2026-11-19 with 3 test bots: handover, keeper, resume, still chopping; deletion = clean logout.
`scripts/rcarmy.sh start` refuses to run a host army while the pod runs (two processes would log every account in twice).

## Run it on the host (the old way: dev only, with the swarm scaled to 0)
```bash
scripts/rcarmy.sh start 45     # builds if needed; supervisor pid in .tui/rcarmy.pid, log .tui/rcarmy.log
scripts/rcarmy.sh status       # main account RC level / xp / runes / xp/h, bots online
scripts/rcarmy.sh reload       # ship a code change: rebuild, then hot-reload in place; every bot STAYS logged in
scripts/rcarmy.sh stop         # every bot clicks logout (control file "shutdown"), then the process exits
```
**To deploy a code change, use `reload`, not stop/start.** The user spectates bots, and a logout ends their spectate.
Reload (control `"reload": true`) makes each session snapshot at its next quiet moment (no trade window, max 15 s):
socket fd, both ISAAC states, unread frame bytes, and the whole `World` (NPC and zone updates are incremental, so a
fresh World on a live socket would desync). The process then re-execs the rebuilt binary with the fds left open and
`--resume .tui/rcarmy-resume.json`. Verified 2026-11-14: 81/81 sessions handed over, 0 logins on the server.
Bots still logging in at that moment get restarted fresh, as the log line `not ready (restarted fresh): [...]` shows.
Lost on reload: in-flight exec plans, trade queues, the bank desk owner (all rebuilt within seconds). The xp samples
(`.tui/rcarmy-xp.log`), mining xp (`.tui/rcarmy-mining.json`, `rcarmy-mining-gain.log`) and muled count (`.tui/rcarmy-muled.txt`) persist.
Use `stop`/`start` only for a changed `--runners` default or a binary too old to reload (the first reload needs the
reload code already running). A hard kill leaves every account "already logged in" for ~60 s.

## Watch it
- TUI: `scripts/tui`, press **r** for the RC Army view: xp/h (10 min / 60 min / total), runes, xp-per-minute sparkline,
  army mining panel (total mining xp, army mining xp/h, level spread), army table, trade desk, events. The TUI hot-reloads
  itself: edit `overseer/tui/src`, and a running TUI rebuilds in the background and execs the new binary in the same
  terminal, keeping its view (a TUI started before 2026-11-14 16:40 needs one manual restart to get this). **j/k** select a bot, **p** pause/resume it, **+/-** change active runners. These
  write `.tui/rcarmy-control.json`, which the swarm polls every 2 s.
- Raw: `.tui/rcarmy.json` (status, rewritten every second), with per-bot `inv` (obj ids), `pid`, `stage`, `last_error`.
- **Mule** (`swarm/src/mule.rs`): control `"mule": "<name>"` makes that roster member the mule (it's unretired if needed). It
  holds `Desk::Mule` at the site bank. A BankFerry there with no essence hands over its runes and coins, and empties banked
  stock of ≥ 1000 once. Trades log `<ferry> → mule: N runes/coins`. The first drain costs Runelord ~10% xp/h for ~10 min
  (measured 2026-11-17: 134.5k, then 145.5k). Inventory of every account: `python3 bots/tools/inventory.py <saves dir>`
  (copy `data/players/main` out of the login pod first).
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
| Runelord fled a triffid, lost the talisman, deadlocked (all ferries queued inside the altar) and walked to the Duke | strange plant (npc 407) ignored → turns hostile (408); rescue only looked on the surface | pick the plant's fruit (`events.rs`); crafter never fetches a talisman; help call after 60 s without xp pulls ferries out of the altar |
| ~60 bots "danger … leaving" at once | flee from any hostile within 3 tiles, but an event npc targets one player | flee only when its face-entity is our slot |
| bot holds 3 items (shortbow, sword, shield) | died: dark wizards (Varrock), highwaymen (by the air ruins) | avoid zones in gen-routes; Duke/Bob/bank recovery |
| `macro_pickaxehandle` in inventory | mining random event broke the pickaxe | Draynor bank coins → Bob's Axes pickaxe |
| Runelord stuck "walk … timed out" at (29xx,45xx) / (20xx,47xx) | random event: Old Man's maze / mime stage | `swarm::events`: maze routes (`scripts/gen-routes.sh maze`), mime copies the npc anim |
| bots "walk maze_N" for 30+ min, `maze_N: leg 0 … timed out` every 2 min (10 bots, 2026-11-17) | a hot reload (or any failed leg) mid-maze re-planned with the start nearest the bot; an exact route resumes only from a waypoint we stand on, so it walked at a first waypoint behind one-way doors | routes.json `_maze` (gen-maze.mts: 50 rooms, each with a route waypoint every tile can walk to): walk to our room's waypoint, the route resumes there (`events::maze_resume`) |
| bots stranded in Yanille/Ardougne/upstairs somewhere | ignored the Old Man/Genie 3× → random teleport (members list) | talk to event npcs that say *our* name (npc overhead text, NPC_INFO masks) |
| "use 1438: not in inventory" at the ruins | died after the quest: talisman gone for good (Duke only re-issues mid-quest) | runner becomes a **hauler**: trades essence to the **Ferry** at the exit-portal tile |
| ferry/crafter "doesn't have enough inventory space" | haulers carry 27 (no talisman slot) | Ferry keeps only its talisman; Runelord keeps only runes + essence (drops the talisman) |
| bot "broke … parking" | no pickaxe, coins, sellables or bank coins | parked (logged out) for this run; needs a coin source (not built) |
| login code 5 / 8 loops | old session still timing out / world reconnecting to login | transient: retry; avoid hard kills |
| hundreds of code-8 then stuck code-5 | burst of fresh registrations (sync bcrypt) | ≥1.5 s login stagger; clear stuck rows: `/rsarmy-db` |
| ~460 bots stuck on code 5 after a world restart (8 → 16 → 5) | every bot relogged at once; the login server's bcrypt (~10–15/s) fell behind, the world gave up after 10 s (code 8), then the late success marked `logged_in` for a dropped socket | `LOGIN_GATE` in rcarmy.rs (2 in flight, 500 ms apart, 30 s timeout, jitter, 2026-11-17); then clear stale rows for *offline* roster bots only (`/rsarmy-db`) |
| Runelord sees every `:tradereq:` but never answers; "trade with X timed out; requeueing" loop, no xp after a world restart | `main.f_xp` (frame of the last craft) survives the relog, but frames restart at 0 per session, so the "craft delay over" check (`frames >= f_xp + 4`) stays false | `delay_over` treats `frames < f_xp` as stale (2026-11-16). |
| farm: every cow fighter stands still, no kills | it keeps clicking a hide pile that never lands (stale obj / unreachable without a message) | `farm::tick` skips a loot tile after 10 s without the item arriving |
| hide trade reaches the confirm screen, then the giver "I can't reach that!" and it closes | the fight loop ran in the one frame between the two trade screens and sent an attack | no `duel::tick` within 3 s of a trade window in farm mode |
| "PANIC: Hides desk … failed 3x" although hides moved | `desk_tick` success = the owner's *essence* rising (`desk_trade_done` callers per item) | (legacy desk) a new army desk needs its own item check; the hide desk is now on `swarm::desk` (item delta + "Accepted trade.") |
| "Hides desk: trade with X timed out; requeueing" thousands of times (2,930 vs 91 trades), runner never logs `"X:tradereq:"` | the fighter asked from where it stood; the field is 47 tiles long and the server drops an op on a player outside the 15-tile view (`OpPlayerHandler`, `rsbuf.hasPlayer`) with no message | hide desk moved to `swarm::desk` (2026-11-17): the fighter waits next to the desk, and `partner_tick` walks to the owner (> 4 tiles) before asking. Any desk whose partners spread out needs that walk |

## Random events (all of rev 274's that can reach us; content dir "macro events" under server/content/scripts)
| Event | Handling |
|---|---|
| Old Man gift / Genie / Drunken dwarf | talk when it says our name; gift junk (kebab, spinach roll, casket, beer) dropped; genie lamp rubbed → Runecraft (Runelord) / Mining |
| Strange box, mime, maze | `cube_tick`, `mime_tick`, maze routes |
| Strange plant (triffid) | pick the fruit (only its target can: "It's not here for you" → ignore it); fruit dropped |
| Swarm, angry triffid, rock golem | flee when it targets us (portal out of the mine/altar) |
| Lost pickaxe | handle off, head picked up (≤12 tiles), head used on handle, re-wield |
Not reachable for us: fishing, woodcutting, thieving, prayer events, and mining gas (not on rune essence).
**Teleported anyway** (a failed Old Man / Genie, or a blocked maze/mime return): `recovery.rs` takes over. It goes
down floor by floor, walks a `rec_*` route to the tower, and takes the 30-coin boat off Karamja. Log lines are
`RECOVER start/ok/HELP`. All 37 spots are precomputed and tested with `bin/rectest` on a local engine: docs/RECOVERY.md.
If a new spot or landing fails, regenerate with `scripts/gen-routes.sh` (it exits non-zero if any spot has no way back).

## Roles
- **Crafter** (Runelord): lives on the altar's approach tile; crafts; answers each trade request once.
- **Runner**: quest → mine → walk → enter the ruins → trade the crafter.
- **Hauler** (runner without a talisman after the quest): mine → walk → stand on (2984,3288) → trade the Ferry.
- **Ferry** (auto-appointed talisman holder once ≥ 2 haulers exist): waits on (2983,3288), takes a hauler's 27,
  goes in, trades the crafter, exits. One ferry handled 13 loads in 8 min with 12 haulers queued (2026-11-14).

## Fleet-wide event ownership (2026-11-15)
Every random event belongs to one player, so `army::events_observe` keeps a shared registry (`Shared.rand_events`, nid →
owner; `rand_events` in the status json). Every bot reports the event npcs it sees each think. The owner is pinned by
whoever can tell first: the npc faces a player's slot (swarm/golem/triffid/genie), calls a bot's name (longest match:
"Ora Jet" contains "Jet"), or the owner claims it (talked / picked the fruit). `EventCtl::interrupt` never flees from or
picks another bot's event. Strange plants have no face or name, so they're tried one bot at a time, closest first and the
crafter last. A "not here for you" answer marks that bot fleet-wide, and after 20 s anyone may try. Log: `event owner: …`.
Before this, 108 bots fled one swarm, and 13 bots queued to pick one plant.

## Names and the family tree
Founders are the mineral names (`BASE_NAMES`). Every later bot is a founder's child, "<Given> <Founder>" (≤ 12 chars,
`family_names()` in army.rs). `scripts/rcarmy-family.py [Founder]` prints the tree with jobs. Renaming a live account goes through
the in-army queue (`plan_renames`/`rename_step`: park → logout → `scripts/rcarmy-rename.sh old new` renames `account.username`
plus the login server's `data/players/main/<safe>.sav` → relog). One bot at a time, ~15 s each, never the crafter. Everything
else in the DB is keyed by account id. The 62 GeodeNNN accounts were renamed this way (2026-11-15).

## Changing things safely
- New place to walk: add a route to `bots/tools/gen-routes.mts` (`ROUTES`, and `APPROACH` for any loc you op), run
  `scripts/gen-routes.sh` and check every line says `ok`. Never hand-write coordinates for doors or approach tiles.
- New dangerous NPC: add a box to `AVOID` in gen-routes (spawn ± wanderrange + huntrange from `_unpack/225/all.npc`).
- New quest/NPC step: read the NPC's .rs2 first. Choices are matched by option text (`Dialog { choices }`).
  Multi-conversation steps need explicit stage transitions in `update_stage`.
- Test with a fresh `--runners 1` roster before scaling. The roster `bots/data/rcarmy-roster.json` is runtime state
  (gitignored); deleting it restarts everyone at the tutorial with new characters only if the names are new.
