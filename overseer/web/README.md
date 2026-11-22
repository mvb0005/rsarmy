# overseer/web: the spectate dashboard (its own pod)

`http://mvb-desktop:8899/` (map: `?view=map`). It's served by a small Node server in Deployment `spectate-web`
(NodePort 30899 → host 8899), **not** by the engine. Dashboard and map changes therefore ship with
`scripts/spectate-web.sh`, which builds this image, applies only `infra/k8s/base/spectate-web.yaml`, and never
restarts world-0, login, friend, logger or the DB. The script checks that world-0's pod uid is unchanged.

- `server.mjs`: static files from `public/`, plus `/spectate/*` proxied to `world-0.world:8888` (JSON + the army feed). No deps.
- `public/index.html`: the dashboard. Game panes are iframes of `pane.html?spectate=…` served by this pod: the
  engine's spectate page with **our** webclient build in `public/client/`. Its cache files (any GET that isn't a static
  file) and its websocket (upgrade) are proxied to world-0, so a client change ships without restarting the world.
  Picking another account while one is watched switches that pane in place (`postMessage({ rsarmySpectate })`,
  webclient `Client.ts`): only a new spectate login, no page or cache reload (user, 2026-11-21). `?engine=http://host:8888`
  uses the engine's own client instead (it reloads per switch). Views: auto 4 / map / one selected account.
  The watched pane (single view, or a zoomed grid pane) takes mouse and keys: arrow keys turn the camera, tabs and menus
  work. Grid panes keep a click shield (select / zoom). Safe: the engine discards a spectate socket's input.
- `public/map.html`: hosts the game's world map (webclient `src/mapview/MapView.ts`, rsarmy bot overlay). The dashboard
  posts the dots as plain arrays (`['bots', names, xs, zs, rgbs, flags, selected]`, `['center', name]`) and gets
  `['pick', name]` back. The dots follow the account list's search and filter. Rune altars and other instances are
  outside the map's extent, so the legend counts them as off-map.
- Build artifacts copied in at image build (gitignored here): `server/webclient/out/{mapview,client,ondemandworker}.js`
  and `tinymidipcm.wasm` (`bun run build`), and
  `server/engine/data/pack/mapview/worldmap.jag` (packed by any engine boot).

Local dev: `PORT=28899 WORLD_URL=http://127.0.0.1:8888 node overseer/web/server.mjs` (after copying the two
artifacts into `public/`).

Changing the JSON itself (`engine/src/engine/Spectate.ts`) is still an engine change: `/rsarmy-deploy`, which restarts the world.
