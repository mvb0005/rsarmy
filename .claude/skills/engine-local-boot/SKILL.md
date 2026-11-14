---
name: engine-local-boot
description: Boot the LostCity Engine-TS world locally (outside k8s) for fast dev iteration. Covers Node 24 via nvm, writing data/config/world.json, the SQLite migration, background start, waiting for the real ready line, and a graceful stop. Use it whenever the user wants to "run the engine locally", "quick test", "smoke boot", test an engine/content change before building the image, reproduce a bug without the cluster, or check a fresh upstream checkout boots. Local runs are for iteration only; finished work still goes to the cluster via /rsarmy-deploy.
---

# Local engine boot (dev loop)

Why bother: a local boot gives feedback in ~15 s (cache pack ≈ 12 s) with live reload, versus a ~65 s image
build plus rollout. Use it to iterate, then deploy.

## Port clash check first
The cluster publishes **8888 and 43594 on 127.0.0.1 and the Tailscale IP**, the same ports the engine
uses. If the rsarmy cluster is up, a local boot on defaults fails with EADDRINUSE. Either stop the
stack (`scripts/down.sh --stop`, after asking the user, because it takes their MBP session down) or use other ports in world.json
(`"web": {"port": 18888}, "node": {"port": 53594}`, and also move `login`/`friend`/`logger` ports, since easyStartup binds them too).
```bash
ss -ltn | grep -E ':(8888|43594|8898|43500|43501|45099)\b' || echo free
```

## Boot
```bash
source ~/.nvm/nvm.sh && nvm use 24        # engine needs Node >= 24; system node is 22 (server/.nvmrc = 24)
cd server/engine
```
`data/config/world.json` is the only config the engine reads at runtime. Env vars like `NODE_ID` are
ignored unless world.json is missing and a legacy `.env` exists. Bot-friendly dev config (the schema is
`src/util/WorldConfig.ts`; unspecified keys take defaults):
```json
{
    "easyStartup": true,
    "website": { "registration": false },
    "web": { "port": 8888 },
    "node": { "id": 10, "port": 43594, "production": false, "clientRoutefinder": false, "maxConnected": 2000 },
    "login": { "enabled": true }, "friend": { "enabled": true }, "logger": { "enabled": true },
    "db": { "backend": "sqlite" }
}
```
Then:
```bash
npm install                      # ~40 s cold; npm 11 warns about prisma/esbuild install scripts: harmless here
npm run sqlite:migrate           # once per fresh db.sqlite
npx tsx src/app.ts > <scratchpad>/boot.log 2>&1     # run_in_background
```
Not `npm start` (it re-runs npm install every time), and **never `server/start.sh`** (interactive, and
its "update" runs `git pull` in every sub-repo, breaking pins and our `rsarmy` branches).

Wait for the real ready line, `World ready: Visit http://localhost:8888/rs2.cgi`. Match on
`World ready` exactly: the first log line says "please wait until you see the world is ready", and a loose
`ready` grep fires on it. Also catch failures:
`until grep -q -E "World ready|Error|EADDRINUSE" boot.log; do sleep 1; done`.
Then check with `scripts/check-access.sh 127.0.0.1`.

## Stop it (only YOUR engine)
Start the engine with `exec npx tsx src/app.ts` as a **background task**, and stop it with **TaskStop on that task id**.
That kills exactly your process. Never pattern-kill (`pkill -f`, `kill $(pgrep -f src/app.ts)`): other Claude sessions
may run engines on this machine (seen 2026-11-14), and pattern kills also match their processes. The auto-mode
classifier blocks them for that reason. (Earlier the same day, `pkill -f "tsx src/app.ts"` also killed its own shell.)
TaskStop is a hard stop. If you need a graceful save, send SIGINT to the exact PID you recorded when starting it.

## Notes
- The cache in `data/pack/` is reused; delete `data/pack/server/script.dat` (or run `npm run build`) to force a repack after content changes when live reload is off.
- `data/config/`, `data/pack/`, and `db.sqlite` are gitignored in the engine repo. The cluster image ignores them too (`infra/docker/engine.Dockerfile.dockerignore`), so local state never leaks into an image.
