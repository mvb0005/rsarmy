# 100k bots on one server: design study (not pursued)

**Status (2026-11-21, user): written down, will not be implemented.** This records what a single server for 100k bots
would take, so the reasoning doesn't have to be redone. Numbers marked *measured* come from world-0 on 2026-11-21;
everything else is a projection.

## The measured baseline (2026-11-21, world-0, 484 players, 7,323 NPCs)
- Tick: mean 146 ms, p50 139, p99 291, max 317 (*measured*: 3-minute V8 CPU profile through the inspector on the
  live pod, cut into 300 ticks at each `World.cycle` run; it matches the engine's TickRing to within 1 ms at p50/max).
- About **290 µs of one core per player per tick**. The engine main thread runs at about 25% of one core; Node gives
  it no way to use more.
- Where the median tick goes (*measured*):

| cost | ms/tick | note |
|---|---|---|
| socket writes (`writeBuffer`) | ~40 | about 4 `socket.write()` calls per player per tick, `setNoDelay(true)`, 15–20 µs each, for ~74 bytes per player per tick |
| server pathfinding (`findPath1`, `collisionFlag`) | ~26 | `NODE_CLIENT_ROUTEFINDER=false`: every move click is a 128×128 BFS in JS, though the bots already route with webwalk |
| per-observer re-scans (`getNearbyPlayersZones`, `getNearbyNpcs`, `updateZones`) | ~15–20 | every player rescans nearby zones every tick; nothing is incremental |
| game logic (RuneScript, NPCs, movement, encoding) | ~55 | the real work; `ScriptRunner.execute` self time is only ~2 ms |

- The p99 ticks (303 ms vs 139 median) double in every phase. Writes (40 → 74 ms) and pathfinding (26 → 65 ms) are
  about 45% of the gap. NPC work also doubles at a fixed NPC count (correlation with tick time +0.58 over 300 ticks),
  so part of the tail is the process running slower, not doing more. The pod has no CPU limit (0 throttled periods);
  host contention is the suspect, not measured.
- Bot side: 3 rcarmy pods + webwalkd ≈ 0.44 core for ~490 bots, about 0.09% of a core per bot (*measured*, `top` in
  the node).

## What 100k means
- 600 ms tick ÷ 100k bots = **6 µs of wall time per bot**.
- Over ~10 usable cores that is **~60 µs of CPU per bot per tick**, with every core busy.
- Today: ~290 µs per bot on one core. So roughly 5× cheaper bots **and** ~10× more parallelism, about 50× in all, on a
  host shared with MTG, atm10 and immich.

## The walls, in the order they'd be hit
1. **Protocol cap: 2,047 players per world** (11-bit player index, `World.PLAYERS`). We own the webclient and the bots,
   so it can change, but bots shouldn't use the player protocol at all (wall 4).
2. **One thread.** JS objects can't be shared between worker threads, so the world lives on one core. Even at 10 µs
   per bot, run one after another, a tick takes 1 s. Game logic itself has to run in parallel. This alone rules out
   Engine-TS for 100k.
3. **Pathfinding and rescans grow with N.** Server-side BFS per click and a per-observer rescan (each player sees up
   to 250 others, `BuildArea.PREFERRED_PLAYERS`) are millions of checks per tick at 100k. These need waypoint
   movement and incremental visibility ("what changed near me").
4. **The bots themselves.** ~0.09% of a core per bot is ~90 cores at 100k. Every bot also costs the server encoding,
   encryption and a socket write, and itself the decoding, only to rebuild a world the server already holds.
5. **Logins.** bcrypt-ts (pure JS) runs ~10–15 logins/s (DECISIONS 2026-11-16), so 100k logins take 2–3 hours. Bots
   would need token logins.
6. **The game world.** Content is built for ≤ ~2,000 players per world. 100k bots on one map means queues at every
   tree, rock and bank booth, and saturated 250-player views everywhere. Spawns, resources or instancing would have
   to scale (content changes; allowed, it's our server).

## The design it would take
```
 one Rust process (dedicated machine, 16–32+ cores)
 ├─ loads the same cache: maps, configs, RuneScript bytecode (the content stays as it is)
 ├─ world split into regions, each processed on its own core every tick
 │    cross-region effects (walking over a border, a trade across it) are exchanged
 │    at fixed points in the tick, in a fixed order, so results are identical every run
 ├─ bots run in-process as agents
 │    read the world state directly (no packets, no encoding, no client-side world model)
 │    act only through the same action path a real client's packets go through (no cheats)
 │    log in with tokens, no bcrypt
 ├─ the normal RS protocol only for real clients (the user, spectate, the MBP webclient), up to 250 visible
 └─ saves batched in binary, written in the background
```
- The two big wins are parallelism and dropping the network for bots. Together they remove the writes, the bots'
  packet decoding and the bot processes, about half of today's cost. What remains is game logic plus each bot's
  decision, which must fit in ~50 µs per bot (plausible in Rust, not measured).
- **Hardest part: an exact parallel tick.** RS rules depend on processing order (player index priority, who picks up
  an item first, when a trade closes). Running regions in parallel without changing those outcomes is the core
  problem. Reimplementing the RuneScript interpreter and its ~400 commands (`src/engine/script/handlers/*Ops.ts`) with
  identical timing is the other large piece. Engine-TS is ~42k lines; content is 1,416 `.rs2` files, ~127k lines,
  which would be reused unchanged.

## Conflicts with current rules
- In-process bots would replace rcarmy's protocol clients. That cuts against "one system, not parallel ones" unless
  rcarmy's brains move into the engine instead of a second bot system beside it. CLAUDE.md allows both headless
  clients and in-engine agents, but it would need its own ADR.
- "Measure before rewriting in Rust" (DECISIONS 2026-11-14): this is months of work.

## The staged path, if it's ever revisited
1. **In TS:** batch each player's writes into one per tick, accept the bots' webwalk paths instead of searching, then
   incremental scans. Projected median ~70–80 ms at today's load (not measured). This also gives a fair baseline.
2. **10k on one box** as the proving step: a Rust engine on the same cache, parallel regions, in-process agents. It is
   5× past the protocol cap, so it only works with the new design, and is small enough to check against Engine-TS
   tick by tick.
3. **100k**, which is then mostly hardware and content density.

## See also
- `docs/bench/2026-11-14-tick.md`: tick vs N for idle clustered bots.
- `docs/ROADMAP.md` phase 5: native speedups and a Rust world server, decided by measurements.
- Flame graph of the p99 ticks (claude.ai artifact, private): https://claude.ai/artifact/GyXGeGUwuNKZoWdtRwU4eq
