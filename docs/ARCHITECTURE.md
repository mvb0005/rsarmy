# Architecture

```
                         ┌──────── the desktop host (WSL2) · minikube -p rsarmy · ns rsarmy ─────────┐
 MacBook Pro             │                                                                       │
 (Tailscale)             │   login/friend/logger servers ── SQLite (→ MySQL/Postgres at scale)  │
 ┌────────────┐  http/ws │        ▲            ▲             ▲                                  │
 │ browser:   │──────────┼──► world 10 (Engine-TS, :43594, web :8888)   world 11 ... world N      │
 │ webclient  │          │        ▲   ▲                      ▲                                    │
 │ + overseer │◄─ws──────┼── overseer bridge (state/commands JSON) ◄── MCP server ◄── Claude Code │
 │   panel    │          │        ▲                                                              │
 └────────────┘          │        │ TCP rev-274 protocol (thousands of connections)              │
                         │   bot swarm (Rust, tokio, one process, N bots per core)                │
                         │        └─ brain: behaviour trees / scripted tasks / (optionally) LLM   │
                         └───────────────────────────────────────────────────────────────────────┘
```

## 1. Private server (customizable)
- **Engine-TS** (TypeScript, Node >= 24) runs world simulation, login, friends, logging, and web serving.
- **Content** holds RuneScript (`.rs2`) scripts, configs, and maps. These are packed into the cache by
  `npm run build` in the engine (`tools/pack/Build.ts`). Server-side customization comes in two levels:
  1. **Content level** (preferred): new or changed scripts, XP rates (`NODE_XPRATE`), spawns, items,
     shops, quests. The engine has live reload (`BUILD_LIVE_RELOAD`).
  2. **Engine level**: TS changes in `server/engine/src`, e.g. bot-facing admin hooks, metrics,
     an in-engine agent tier, and perf work.
- **Scale-out:** one world holds at most 2047 players (protocol limit), so many bots means many worlds.
  Each world is a separate engine process with its own `NODE_ID`/`NODE_PORT`, all pointing at one login
  server, one friend server, and one DB. `infra/` owns this layout. Node is single-threaded per world, so
  plan for roughly one core per busy world. Within the cluster budget (`docs/K8S.md`), expect ~6–8 worlds
  until benchmarks say otherwise. In k8s, worlds are a StatefulSet; the pod ordinal maps to NODE_ID and port.
- **Rust server (later, optional):** consider it only if phase 4 benchmarks show Engine-TS tick time is the
  ceiling. Prefer targeted native modules first (e.g. player-info encoding), then a full port.

## 2. Bot army: three tiers
| Tier | What | Cost per bot | Fidelity | Use for |
|---|---|---|---|---|
| **A. In-engine agent** | `Player` subclass with a null socket, ticked inside the world loop (see `docs/prior-art/`) | ~0 network, tiny RAM; adds to tick time | Bypasses protocol and anti-cheat surfaces | Load-testing the engine, "ambient population" |
| **B. Headless Rust client** (**primary**) | Implements login (RSA + ISAAC) and the rev-274 packets, decodes only what the brain needs | Target ≤ 50 KB RAM and ≤ 10 µs CPU per bot-tick | Real protocol, like a real player | The actual bot army |
| C. Rendered client | webclient in a browser | Huge | Full | **Only** the overseer, never bots |

### Tier B design (bots/)
- One process, **tokio** multi-threaded runtime, one task per bot, or better: sharded event loops of
  ~1k bots each, with batched writes.
- **Crates (planned):**
  - `rs-proto`: buffers, bit-packing, ISAAC, RSA login block, opcode tables, packet structs. Codegen or
    hand port from Engine-TS codecs (`docs/PROTOCOL.md`).
  - `rs-world`: minimal client-side world model: local player, nearby players/NPCs (from PLAYER_INFO /
    NPC_INFO), ground items and locs per zone (UPDATE_ZONE_*), inventory, stats, varps.
    **Decode lazily**: skip appearance and other masks we don't need, but we still have to parse
    their lengths to stay in sync.
  - `rs-cache` (maybe): reads the packed cache for map collision, loc/obj/npc names, and a transport graph.
    Not needed for short moves if `NODE_CLIENT_ROUTEFINDER=false`.
  - `rs-brain`: task/behaviour layer (gather → bank → repeat state machines), scheduler, and account manager.
  - `swarm`: binary. Spawns N bots, does staggered logins (bcrypt throttles them), exposes metrics and a
    control API (HTTP/JSON or gRPC) used by the overseer.
- **Efficiency levers:** no rendering, no audio, no sprites. Respond only to packets that affect
  decisions. Share immutable data (cache, maps) across bots via `Arc`. Use one timer wheel for all bots,
  not per-bot sleeps. Keep allocation off the hot path.
- **Brains are cheap by default.** Deterministic state machines run every bot. An LLM, if any,
  supervises at the fleet level (assigning goals, debugging stuck bots), never per tick.

## 3. Overseer (MBP + Claude)
See `docs/OVERSEER.md`. Summary: the user runs the **webclient in a browser on the MBP**, logged in as
a staff account. A **bridge** exposes structured world and bot state plus commands over WS/HTTP. A small
**MCP server** wraps the bridge so Claude Code can query and act. That includes driving the user's live
webclient session through an injected remote-control hook, so the user and Claude share one session.
