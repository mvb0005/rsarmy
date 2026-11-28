# Overseer: watching and steering the army from the MBP (and letting Claude do the same)

## Requirements (from the user)
1. A client on the MacBook Pro to oversee the bot army **in game**.
2. That same session must be **fully interactable by Claude** (running in WSL on the desktop).

## Design
### a) In-game view on the MBP
- The engine serves the webclient at `http://<desktop-tailscale-ip>:8888/rs2.cgi`. Open it in a
  browser on the MBP and log in as a **staff account** (staffmodlevel ≥ 4 gives dev `::commands` when
  `production=false`).
- Requirements: the engine binds `0.0.0.0` (check web and game listeners), and Windows Firewall allows
  inbound 8888 and 43594 (WebSocket game traffic goes over the web port; check). Verify with
  `scripts/check-access.sh` from the MBP. Don't assume it works.
- **`http://mvb-desktop:8899/`** (no login, `overseer/web`, its own pod) is **the army's site**. Every page shares one
  shell: a nav banner, light and dark themes, and the house cape colours. It has these pages: Spectate (`/`), Map
  (`/?view=map`), the Muster Board (`/board`), **Houses** (`/houses`: leader, creed, motto, members online/total by job,
  Works and toll progress), **Works** (`/works`: paid, stage posts, keystones, aspects by kind, the Architect's thread),
  **Bots** (`/bots`: the roster with filters) and **Incidents** (`/incidents`: triage clusters). JSON from the CRs:
  `/api/houses`, `/api/works`, `/api/bots` (`overseer/web/kube.mjs`, a read-only ServiceAccount). Page list:
  `overseer/web/README.md`. The Spectate page is the dashboard, plus a **map view**
  (`?view=map`, `m`) that shows every online bot on the game's world map, coloured by job. The dots follow the
  list's search and filter. Click a dot for that bot's stats, or pick one in the list to centre on it. Deploy it with
  `scripts/spectate-web.sh`, which never restarts the world (see `overseer/web/README.md`). The same dashboard
  without the map is still baked into the engine at `:8888/spectate`; retire it at the next engine deploy.
- **`http://mvb-desktop:8888/spectate`** (no login): a dashboard around read-only stock webclient panes that
  mirror one player's stream.
  - **Viewer.** "auto 4" is a 2×2 grid of the four most interesting players (engine `src/engine/Spectate.ts`, panes
    ≥ 24 tiles apart; 1–4 / Esc zoom). Picking an account in the list watches it in one pane (`?sel=Name`, debounced:
    every pane is one spectate login and one resync of the bot it watches). Clicking a grid pane only selects its player.
  - **Account list** (left): online players joined with the bot roster from the army feed (job, site, state, errors;
    offline bots too). Search (`/`), filter (online / rc / fleet / not bots / errors), sort (name, xp/h, total, combat,
    job); ↑/↓ steps through it.
  - **Selected account** (right): hp, run, position, smoothed xp/h, all skills with xp, inventory, worn, largest bank
    stacks, plus the bot's job/state/last error.
  - **Stats strip** (top, like the TUI): world (players, tick ms avg/p95 over 100 ticks, npcs, spectators, uptime),
    RC (Runelord xp/h, runes, trade cycle, xp/min sparkline), mining, fleet jobs, combat/farm, RC army jobs, events.
  - `?watch=Runelord,,Ned Steel` pins grid panes (empty = auto). `?lowmem=1` is lighter.
  - JSON (Claude can read it too): `GET /spectate/state` (slots), `/spectate/players` (every online player, cached
    per tick), `/spectate/player?name=` (404 if offline), `/spectate/world`, `/spectate/army`.
  - **Army feed:** the engine can't read the host's `.tui/rcarmy.json`, so `scripts/spectate-feed.py start` (host)
    condenses it every 5 s (~95 KB) and POSTs it to `/spectate/army`. The page shows the feed's age, and with no feed
    it tells you to start it. `stop` / `status` / `once --print` also exist.
  - **Background tabs don't fast-forward:** after a frame gap of more than 750 ms (hidden or occluded tab), a pane
    applies its whole packet backlog in one cycle and snaps entities to their latest tile (webclient `onResume` /
    `spectateCatchUp`). `window.rsarmySpectate` in a pane shows `{resumes, gapMs, packets, bytes}`.

### b) Structured control plane (primary for Claude)
**Overseer bridge** = an engine-side module (TS, in our `rsarmy` engine branch) exposing JSON over
WS/HTTP on its own port (e.g. 8899, near the management port 8898):
- `GET /world`: tick time breakdown (`cycleStats`), player/NPC counts, per-world health.
- `GET /players?bot=1&near=x,z,r`: positions, activity, inventory summary, stuck flags.
- `POST /cmd`: teleport, spawn items, run a debugproc, broadcast, kick, set XP rate, or reload content.
- `WS /events`: a stream of level-ups, deaths, stuck bots, and errors.
- Plus the **swarm control API** (bots/): assign tasks, scale N up or down, and get per-bot state from the bot's own perspective.

An **MCP server** (`overseer/mcp`, TS or Rust) wraps both, so Claude gets tools like `world_status`,
`list_bots`, `bot_assign`, `server_cmd`, and `client_*` (below).

### c) Shared live session (Claude drives the user's webclient)
Patch Client-TS (our `rsarmy` branch) with an opt-in **remote-control hook** (`?overseer=ws://…`).
The webclient connects to the bridge and accepts:
- `screenshot` → `canvas.toDataURL()` (low-res JPEG), returned to Claude.
- `state` → client-side knowledge: local player position, open interface, chat, and minimap entities.
- `click(x,y,button)`, `key(text)`, `command("::tele …")`, and `camera`.

Because the browser runs on the MBP and the hook dials *out* to the bridge, the user watches exactly
what Claude does, and either can take over. A fallback if the hook is too invasive: Playwright-driven
Chromium on the desktop under Xvfb, viewed from the MBP via noVNC. That gives the same sharing but costs more.

### d) Overseer UI extras (later)
A side panel (separate small web page) with a fleet table, a tick-time chart, a heatmap of bot
positions, and buttons that map to the bridge's `/cmd`.
