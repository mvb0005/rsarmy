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
  shell: a nav banner, light and dark themes, and the house cape colours. It installs as an app. It has these pages:
  **Now** (`/`: the next council's countdown, events, house trends, the newest scene), Spectate (`/spectate`; old `/?sel=`
  links redirect), Map (`/spectate?view=map`), the Muster Board (`/board`), **Houses** (`/houses`: leader, creed, motto, members online/total by job,
  Works and toll progress), **Works** (`/works`: paid, stage posts, keystones, aspects by kind, the Architect's thread),
  **Bots** (`/bots`: the roster with filters; `/bots/<name>`: one bot's profile), **Incidents** (`/incidents`: triage
  clusters), **Scenes** (`/scenes`: the recorded videos with their scripts), **Stewards** (`/stewards`: each house's
  orders) and **Chronicle** (`/chronicle`: chapters, the Architect's word and scenes on one timeline). The host pushes
  videos, steward records and the chronicle to the site (`bots/tools/site_push.py`, `overseer/web/media.mjs`). JSON from the CRs:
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

### d) Recording (scene videos for content)
`bots/tools/record.py` (spec: `docs/factions/STEWARDS.md` "Scenes and video"; skill `record`) records in-game scenes to
MP4 with the stock webclient in headless Chromium (Playwright). It needs no server change: only `/rs2.cgi`, the staff
commands `::tele`, `::setvis` and `::spectate`, and the login-free JSON at `/spectate/player` as its oracle (200 means
online, plus the position). It never reads pixels to find out where it is.
- **Camera account:** `Camera One`, on no roster. Its password is in `~/.config/rsarmy/camera.pass` (0600, created on
  first use; the login server auto-creates the account). On world-0 it needs **staff 3**, because a new account starts
  on Tutorial Island and the tutorial's chat panel covers the chatbox. The recorder skips the tutorial the way the bots
  do (`::setvar tutorial 1000`, staff 3), leaves the island and relogs once. After that, 2 would be enough for
  `::tele`, `::setvis` and `::spectate`. On tw-* worlds every login is staff 4. The one-time setup is
  `record.py prep`: run it once (this creates the account, then stops on the island), set staff 3 (`rsarmy-db`), and
  run it again. It skips the tutorial, parks the camera at the Edgeville council spot, and logs out.
- **Positioning:** `--at x,z[,level]` uses `::tele` (the level,mx,mz,lx,lz form) and then `::setvis 2` (production only),
  so others don't see the camera. The camera's own avatar is still in the middle of its view. `--follow NAME` uses
  `::spectate NAME`: the camera is hidden and the view is NAME's own client. With both flags it stands at the mark and
  switches to `::spectate` once NAME is within 10 tiles of it. If NAME logs out (`onTargetLost`), it re-follows when
  NAME comes back.
  - **A spectated player's own lines are missing.** The engine never sends a player its own public chat
    (`rsbuf/info.ts` drops the CHAT mask for the local player; the client echoes it locally), so they appear neither
    overhead nor in the chatbox. `watch` therefore follows only a cast member who has no lines. Otherwise it just
    stands at the mark.
- **Camera:** the client has no zoom. ArrowUp is held for `--pitch-ms` (default 450 ms, about pitch 290 of 128–383),
  which gives a high three-quarter view. The client can't hide its chrome.
  - The default `--crop scene` keeps the 3D view and the chatbox, and drops the sidebar and minimap.
  - Overhead text lasts about 3 s and is clipped at the viewport edge, so an 80-character line spoken off-centre is
    cut. The chatbox keeps every line for the whole scene, but it also cuts a line past about 470 px. With an
    8-character name, the last 11 characters of an 80-character line were lost. **For video, keep lines to about
    65 characters** (an estimate for a 12-character name; the scene validator allows 80).
  - `--crop viewport` gives the bare 3D view, and `--crop full` the whole client.
- **Capture:** `canvas.captureStream(30)` feeds MediaRecorder (VP9 at 8 Mbps, because Chrome's default bitrate blurs the
  chat font). It records the canvas's own 765×503 pixels, independent of the page's scaling, and streams 1 s chunks to
  disk. ffmpeg then does a lanczos scale and pads to `--size` (default 1280×720), as H.264 CRF 18, yuv420p, faststart.
  The sidecar `.json` records the browser's real frame rate (`source_fps`).
- **Output:** `~/rsarmy-videos/<date>-<id>.mp4` and `.json` (scene id, lines, cast, world, camera, times, ffprobe), plus
  `.log` for watched scenes. All of it is outside git. Each shoot then uploads the mp4 and sidecar to the site's
  **Scenes** page (`http://mvb-desktop:8899/scenes`, `bots/tools/site_push.py`; `--no-upload` skips it). A failed upload
  never fails the shoot; backfill with `bots/tools/site_push.py videos`.
- **watch:** every 20 s it reads each swarm pod's control file (`scripts/swarm.sh ctl` with no argument, which is
  read-only) and shoots every new `scene` once:
  - from `gather_at + 30 s` to `end_at + 15 s`;
  - at the centroid of the cast marks that aren't `remote`;
  - following the silent attending cast member nearest that centroid, if there is one.

  A scene that has already ended is marked `missed`. A failed shoot gets one retry while the scene is still running.
  State is kept in `~/.local/state/rsarmy/recorder.json`. **Remote voices** (scene `remote`, e.g. Runelord at the
  altar) speak where they stand, so their lines are not on camera at the council.
- **Where it runs:** in the cluster, as the Deployment `recorder` (`infra/k8s/ops/recorder.yaml`, image
  `rsarmy/recorder`; ADR "The host jobs run in the cluster", which reversed "Scene recorder runs on the host"). It
  films world-0 on its in-cluster web port, uploads each video to the site and deletes its scratch copy.

### f) HTTPS for the site with `tailscale serve` (proposed; not run: the user decides)
The site is plain http (`http://mvb-desktop:8899`). Browsers keep three features for https: the service worker
(offline, real install), the clipboard ("link at this moment" on Scenes), and installing the app. Tailscale can put
https in front of the site, inside the tailnet only, with no change to the cluster.

**Where it runs:** Tailscale runs on **Windows**, not in WSL (`C:\Program Files\Tailscale\tailscale.exe`; WSL has
no `tailscale`, and eth0 carries the Tailscale IP through mirrored networking). Run these in a Windows PowerShell:
```powershell
# once, in the Tailscale admin console (https://login.tailscale.com/admin/dns): MagicDNS on, "HTTPS Certificates" on
tailscale serve status                          # what is served now (expect: nothing)
tailscale serve --bg --https=443 http://127.0.0.1:8899
tailscale serve status                          # https://mvb-desktop.<tailnet>.ts.net/ -> http://127.0.0.1:8899
```
**What it changes:**
- tailscaled on the desktop answers `https://mvb-desktop.<tailnet>.ts.net/` (port 443 on the Tailscale interface) and
  proxies it, websockets included, to `127.0.0.1:8899`. Mirrored networking lets Windows reach WSL's localhost, where
  minikube publishes the NodePort.
- A Let's Encrypt certificate is issued for that name, so the name appears in public Certificate Transparency logs.
  The site itself stays reachable only from the tailnet.
- `tailscale serve` (not `funnel`) never exposes anything to the internet.
- Nothing else moves. `http://mvb-desktop:8899` keeps working, and the game panes switch to `wss://` by themselves
  (webclient `ClientStream`: wss when the page is https).
- On https, the service worker installs, the site installs as an app, and the clipboard works.

**Check from the MBP:** `curl -sI https://mvb-desktop.<tailnet>.ts.net/healthz` should answer 200. Then open `/spectate`;
a pane should load (wss through serve).

**Undo:** `tailscale serve --https=443 off` (or `tailscale serve reset`).

### e) Overseer UI extras (later)
A side panel (separate small web page) with a fleet table, a tick-time chart, a heatmap of bot
positions, and buttons that map to the bridge's `/cmd`.
