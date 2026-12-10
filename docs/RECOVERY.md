# Random-event teleport recovery

Bots answer random events (`bots/crates/swarm/src/events.rs`). When an answer fails, the Mysterious Old Man and the
Genie teleport the player away.

**Where they land.** One of 24 free or 23 members spots (36 distinct), from
`content/scripts/macro events/configs/macro_events_teleports.enum`. world-0 runs members, verified 2026-11-16. Many
of the spots are upstairs (up to level 3) or in cellars. Two other events move the player too:
- The maze and the mime stage return the player to the old tile, or to Lumbridge (3221,3218) when that tile is blocked.
- `Region::Maze` and `Region::MimeStage` are handled by events.rs.

## What is precomputed (`scripts/gen-routes.sh` → `bots/data/routes.json`)
The `random-event teleport recovery` block in `bots/tools/gen-routes.mts` uses the engine's own collision map and
PathFinder. For every spot it computes three things.

**1. Hops down, floor by floor.**
- Each hop is a door-aware route (`rec_<i>_h<k>`) to the approach tile of a stair or ladder, plus the op that goes
  down. That op is `Climb-down`, or `Climb-up` out of a cellar.
- Landing tiles come from `content/scripts/ladders+stairs/scripts/{stairs,ladders}.rs2`. Three kinds of landing are
  read: per-coord `case` landings, `case default` rules, and the unconditional fall-through climb.
- A loc whose landing can't be parsed is never used, because an unhandled stair doesn't move you.

**2. A ground route `rec_<i>`** from the bottom to the Wizards' Tower ladder room (3105,3162). Every job's
`to_tower` leads from there.
- The search window is 2048 tiles (±1024), not the 1024 used for the work routes. The Outpost (2434,3346) is 671
  tiles from the tower in x, so the smaller window reported "no path".

**3. Karamja**, the only island spot (the Brimhaven dock).
- Walk to the customs officer (route `rec_<i>_boat`) and pay the 30-coin fare.
- That lands on the Ardougne ship deck (level 1). Cross the gangplank, then walk.

Result: `_recovery` = 37/37 ok (2026-11-16). The generator exits non-zero if any spot fails.

## What the bots do (`bots/crates/swarm/src/recovery.rs`)
**When a bot counts as lost.** `Region::Elsewhere` is any floor above 0 except the Duke's (Lumbridge castle level 1),
or any cellar that isn't the Wizards' Tower basement, the mine, the altar, the maze or the mime stage. Two more cases
count: Karamja, and, for fighters, the Wizards' Tower basement or the Duke's floor.

**What happens when lost.**
- `recovery::plan` runs at the top of `army::plan`, ahead of every job.
- It takes the nearest precomputed hop on the bot's floor (within 40 tiles), walks it, and ops the loc until the bot
  has left that floor. It repeats this until level 0.
- On Karamja it boards the boat, then crosses the gangplank.
- **No precomputed hop on this floor** (a spot outside the 37, e.g. the Carnillean house upstairs): with webwalk map
  data it web-walks (`Action::Travel`) to its job's home (`recovery::home`): the Wizards' Tower ladder room for the RC
  family and the fighters, the hub / hide desk / ferry bank for the Buyer, HideRunner and Mule, and a fleet bot's own
  site (never the tower). If webwalk refuses that (no path, or over the bot's risk cap), it web-walks to the ground
  below (level 0 within 15 tiles) and the job's planner takes over. HELP only when both are refused, with webwalk's
  reasons. The precomputed hops stay first: they're tick-tuned and need no render service. (2026-11-21)

**Back on the mainland.** `to_tower` tries the job routes first. If none is within 25 tiles, it takes the `rec_*`
ground route that passes closest. Exec resumes from the nearest waypoint, so a relog or reload mid-walk is fine.

**Teleports mid-action.** The session loop (`bin/rcarmy.rs`) clears the running action when the bot becomes lost, or
when it jumps more than 40 tiles in one think onto a known ground-floor spot. Without that, a walk in progress would
keep clicking toward waypoints out of range.

**Log lines:**

| line | meaning |
|---|---|
| `RECOVER start: lost\|teleported at x,z level l (spot …)` | a bot became lost |
| `RECOVER ok: back from … in N s` | it is back on its job's routes |
| `RECOVER HELP: …` | it can't get back alone (Karamja with < 30 coins; no known way down *and* webwalk refused: `…; webwalk to <home>: <why>; webwalk to the ground below: <why>`), or it has been lost 25 min |

`RECOVER HELP` and "Runelord RECOVER start" wake the overseer agent (`overseer/agent/overseerd.py`).

## Dangers (deliberate)
Every Kandarin spot needs a land route east across White Wolf Mountain, and there is no other land route. This covers
Ardougne, Yanille, Seers', Camelot, the Outpost, Hazelmere and Port Khazard, plus Brimhaven via the Ardougne boat.
- White Wolf Mountain has wolves (levels 25–73, cowardly hunt, range 2) and ice warriors (level 57). They attack
  low-level players.
- A runner or fighter who dies respawns in Lumbridge, which is home. The existing death handling covers what it loses
  (talisman from the Duke, pickaxe from Bob). Per the user, deaths are fine for the fighters.
- Runelord walks too. The overseer is told so the user can decide; he carries his rune stack.

## Testing (local engine only; cheats)
`bots/crates/swarm/src/bin/rectest.rs` drives one fresh account on a **local** `production=false` engine.
- That engine grants staff to every login, so `::tele` works. rectest refuses port 43594, the cluster.
- For each spot it teleports there with `::tele`. The army planner (Duelist, guards off) must then bring the bot to
  the tower ladder room.

```bash
# local engine on 18888/53594 (skill engine-local-boot; server/engine/data/config/world.json already uses those ports)
cd bots && ./target/release/rectest --limit-secs 1500 [--only m18] [--user rectest3]
```
Baseline (2026-11-16): see the results table in the ADR (docs/DECISIONS.md) and the TUI card `recovery`.

## Boxed in on the ground (2026-12-10)
A different way to be lost: on the surface, with every exit over the bot's risk cap. No teleport is involved.
- **The case:** Nia Cooper (10 hitpoints) stood in the north pocket of White Wolf Mountain (2832,3536) for a day and
  a half. Every trip from there, to any goal, was refused "exposed 483 > 330 (danger weight 4x)". She most likely fled
  a random-event npc into the pocket. Waiting does not clear a pocket.
- **The hold (`fleet.rs`, `NO_SAFE_HOLD`):** a bot whose trip is refused over its risk cap, with no other site to take,
  waits 120 s and plans again. That is no failure toward a relog. Every job planned by `fleet::think`, since 2026-12-10
  (Woodcutter, Digger and Fisher only before).
- **Boxed in (`recovery::boxed_in`):** a fleet bot on the ground held like that for 10 minutes (`BOXED_AFTER`) gets one
  dash to the nearest safe hub (`recovery::hub`: a bank on its side of the mountain). `travel::grant_dash` lifts the
  risk cap for that one trip (`Caps::dash`); the danger costs stay, so it is still the least exposed way out. The log
  line is `RECOVER start: boxed in`. One dash per bot per hour.
- **Fleet jobs only.** The RC army (Runelord's line) is planned in `army.rs`, never comes through this code, and
  `boxed_in` refuses any job that is not `Job::is_fleet`.
- **Deaths are accepted** (user, 2026-12-10): a fragile bot that dies on the dash respawns in Lumbridge, the home side,
  and loses its pack beyond the three kept items.
- **Flee must not end somewhere worse (`events.rs` `flee_tile`, `nav::leavable`):** on the ground, a flee prefers an end
  tile outside every hostile reach on clear ground of at least 300 tiles. A pocket is taken only when no direction
  offers anything better.
- **A tree on the bot's own tile (`fleet.rs`):** a loc op that times out while the bot stands on the loc's tile cannot
  work from there. The bot steps off, skips the loc like a refused one (two bots: skipped fleet-wide), and the failure
  does not count toward the relog (Finn Forger, Ren Turner: three relogs an hour for days).
