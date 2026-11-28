# overseer/web: the army's site (its own pod)

`http://mvb-desktop:8899/`. It's served by a small Node server in Deployment `spectate-web`
(NodePort 30899 → host 8899), **not** by the engine. Site changes therefore ship with `scripts/spectate-web.sh`, which
builds this image, applies only `infra/k8s/base/spectate-web.yaml`, and never restarts world-0, login, friend, logger or
the DB. The script checks that world-0's pod uid is unchanged.

## Pages (one shell: `public/site/shell.css` + `shell.js`)
Every page has the same nav banner (Spectate, Map, Muster Board, Houses, Works, Bots, Incidents), the five-house colour
strip, a theme toggle (auto → light → dark, kept in localStorage) and a live status slot (`RS.status(html)`).
The house colours are the capes of `docs/factions/LORE.md` "Outfits" (`--h-ninth`, `--h-charter`, `--h-green`,
`--h-oath`, `--h-unbanked`, `--h-architect`). The Unbanked's black renders as ash in the dark theme. `RS.HOUSES` maps the
Faction CR ids (`falador-charter`) to the board's short keys (`charter`).

| path | file | what |
|---|---|---|
| `/` | `index.html` | the spectate dashboard: 4 game panes, account list, stats strip, detail. `?view=map` / `?view=triage`, `?sel=`, `?watch=`, `?group=`, `?engine=`, `?lowmem=` |
| `/?view=map` | `index.html` + `map.html` | every online bot on the game's world map. The banner's Spectate and Map tabs switch the page in place |
| `/board` | `board.html` | the Muster Board (`board.mjs`), the 2003-forum look inside the shell, light and dark |
| `/houses` | `houses.html` | each Faction: leader (online dot, board sig), creed, motto, seat, Wilderness house, cape; members online/total by job; its Season 1 Work and the fittings it owes the others |
| `/works` | `works.html` | each Work: paid with the 25/50/75/100 stage posts, keystones, aspects by kind (tolls v2) or one toll group (v1), each aspect's basis on click, gifts, the Architect's thread |
| `/bots` | `bots.html` | the roster: every Bot CR joined with the world's online list (combat, total, xp/h); filter by house, job, online, incident or error; sortable |
| `/incidents` | `incidents.html` | the triage clusters from the army feed (`bots/tools/triage.py`), with each bot one click from Spectate |

## Server
- `server.mjs`: static files from `public/` (and `/houses` etc. without `.html`), plus `/spectate/*` proxied to
  `world-0.world:8888` (JSON plus the army feed). No deps.
- `kube.mjs`: the army's CRs. With the pod's read-only ServiceAccount (`spectate-web`, Role get/list/watch on bots,
  factions and works), it lists all three every 15 s and serves trimmed JSON from memory:
  `GET /api/houses` (factions with live member counts, plus works), `/api/works`, `/api/bots` (account, faction, group,
  job, state, position, hp, incident, error). Each carries `ageS` and `error`. The last good lists are kept on a failure.
- `board.mjs`: the Muster Board API (unchanged; callers `bots/tools/board.py`, `architect.py`, `board-announce.py`,
  `board-poster.py`, `council.py`). SQLite at `$BOARD_DB` on the PVC.
- `/paths`: the bots' live web-walk trips (fed by `scripts/spectate-feed.py`).
- Game panes are iframes of `pane.html?spectate=…`: the engine's spectate page with **our** webclient build in
  `public/client/`. Its cache files (any GET that isn't a static file) and its websocket (upgrade) are proxied to world-0,
  so a client change ships without restarting the world. Picking another account while one is watched switches that pane
  in place (`postMessage({ rsarmySpectate })`, webclient `Client.ts`): only a new spectate login, with no page or cache
  reload. `?engine=http://host:8888` uses the engine's own client instead, which reloads on every switch. The watched
  pane takes mouse and keys. Grid panes keep a click shield.
- `public/map.html` hosts the game's world map (webclient `src/mapview/MapView.ts`, rsarmy bot overlay). The dashboard
  posts the dots as plain arrays (`['bots', names, xs, zs, rgbs, flags, selected]`, `['center', name]`) and gets
  `['pick', name]` back.
- Build artifacts copied in at image build (gitignored here): `server/webclient/out/{mapview,client,ondemandworker}.js`
  and `tinymidipcm.wasm` (`bun run build`), and `server/engine/data/pack/mapview/worldmap.jag`. The Dockerfile copies
  `public/` whole; its `.dockerignore` whitelist (`public/*.html`, `public/site`) keeps local copies of the artifacts out.

## Local dev
```
# from the repo root (in a worktree, server/ is the main checkout's: /home/mvb/rsarmy/server)
cp server/webclient/out/mapview.js overseer/web/public/ && mkdir -p overseer/web/public/client && \
  cp server/webclient/out/{client.js,ondemandworker.js,tinymidipcm.wasm} overseer/web/public/client/ && \
  cp server/engine/data/pack/mapview/worldmap.jag overseer/web/public/
kubectl --context rsarmy proxy --port 18001 &          # the CRs, for /api/*
PORT=18899 WORLD_URL=http://127.0.0.1:8888 KUBE_API=http://127.0.0.1:18001 \
  BOARD_DB=/tmp/board.db BOARD_TOKEN=localtest node overseer/web/server.mjs
```
Never point a test at the live board (:8899). Load a copy of it with `GET :8899/board/api/state` → `POST /board/api/import`,
and test callers with `BOARD_URL=http://127.0.0.1:18899`.

Changing the JSON itself (`engine/src/engine/Spectate.ts`) is still an engine change (`/rsarmy-deploy`), which restarts the world.
