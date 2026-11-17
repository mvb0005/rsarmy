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
- **`http://mvb-desktop:8888/spectate`** (no login): a 2×2 grid, each pane a read-only stock webclient
  mirroring one player's stream. The engine picks the four most interesting players (engine `src/engine/Spectate.ts`)
  and keeps the panes ≥ 24 tiles apart. Click a pane or press 1–4 to focus it, Esc to go back.
  `?watch=Runelord,,Ned Steel` pins panes (empty = auto). `?lowmem=1` is lighter. Labels come from
  `GET /spectate/state` (JSON: slot → player, score, reason, seconds watched), which Claude can read too.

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
