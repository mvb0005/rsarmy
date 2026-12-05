---
name: rsarmy-deploy
description: Build the engine image and (re)deploy the rsarmy stack (MariaDB, login/friend/logger, world StatefulSet) into the `rsarmy` minikube profile with scripts/up.sh, then verify rollout and MBP access. Use this whenever engine/content/manifest/entrypoint changes need to reach the cluster, when the user says "deploy", "redeploy", "push it to the cluster", "bring it up", "restart the world", "apply the manifests", or after any edit under infra/, server/engine, or server/content that should be live. "Done" in this repo means it runs in the cluster, so reach for this at the end of most engine/content work.
---

# Deploy to the `rsarmy` cluster

`scripts/up.sh` is the single entrypoint. It is idempotent: it creates the cluster only if it's not running,
builds `rsarmy/engine:dev` inside the rsarmy node's docker, runs `kubectl apply -k infra/k8s/overlays/dev`,
re-runs the `db-migrate` Job, waits for every rollout, and runs `scripts/check-access.sh` on each bound IP.
Prefer it over hand-rolled kubectl so every deploy goes through the same checks.

## Which path

| What changed | Run | Why |
|---|---|---|
| `server/engine/**`, `server/content/**`, `infra/docker/**` | `scripts/up.sh` | The image bakes in the code **and the packed cache** (content is compiled at build time), so a rebuild is required. up.sh restarts workloads only when the image ID changed. |
| Only the spectate dashboard / map (`overseer/web/**`, `server/webclient/src/mapview/**`) | `scripts/spectate-web.sh` | Its own pod (8899). Builds and rolls **only** `spectate-web`; world-0 keeps running (the script checks its pod uid). No peer coordination needed. |
| Only `infra/k8s/**` (manifests, `engine.env`) | `SKIP_BUILD=1 scripts/up.sh` | Skips the ~65 s build. configMapGenerator hashes the name, so env changes roll pods automatically. |
| The bot army's code (`bots/**`) | `scripts/swarm.sh image && SWARM=<swarm\|swarm-rc> scripts/swarm.sh deploy` | Not this skill: the swarm pods (docs/BOTS.md, rc-army skill). No logouts; up.sh never touches them. |
| `infra/k8s/base/swarm.yaml`, `infra/k8s/base/swarm-rc.yaml`, `bot-crd.yaml`, `bot-rbac.yaml` | `scripts/swarm.sh recreate` (swarm pods); `kubectl --context rsarmy apply -f` for the CRD/RBAC | up.sh applies the CRD and RBAC too (kustomization), but not the swarm StatefulSets. |
| `--ports`, CPU/memory/disk of the cluster | Not this skill: use `/rsarmy-recreate` | Those flags only apply at cluster creation. |

Run it in the background with a log, since a cold build can take minutes:
```bash
S=<scratchpad>; { time scripts/up.sh ; } > $S/up.log 2>&1; echo "exit $?" >> $S/up.log
```
Wait for the literal line `^exit [0-9]`. Don't grep for "ready": the engine prints "please wait until you
see the world is ready" long before it is.

## Verify (don't skip; quote the results)
1. `exit 0` plus `web OK` / `game OK` for both 127.0.0.1 and 100.123.76.47 in the log.
2. `kubectl config current-context` prints `rsarmy` (the default since 2026-11-21; up.sh's EXIT trap restores whatever was current before). Every command still passes `--context rsarmy`.
3. **Bots relog after every world restart: check they actually get in.** Watch `curl -s localhost:8888/spectate/world`
   (`players`) for a minute. If it stays at 0 while the army's logs (`scripts/swarm.sh logs`, `SWARM=swarm-rc …`) fill
   with `login failed: 5 (already logged in)`,
   the stale `account_login` rows weren't cleared. The world sends `world_startup` only once, 2 s after boot
   (`World.ts` ~309), and `LoginClient.worldStartup()` drops it silently when the login server isn't reachable yet,
   which happens when up.sh rolls the login pod at the same moment (2026-11-17: all 487 bots stuck). Fix: confirm
   `players` is 0, then clear only pre-restart rows with `/rsarmy-db`:
   `scripts/db.sh -e "UPDATE account_login SET logged_in=0, login_time=NULL WHERE logged_in=10 AND login_time < '<restart UTC>'"`.
   The army is back ~4.5 min later (LOGIN_GATE ≈ 2 logins/s): the swarm pods relog on their own, and the crafter
   logs in last. Tell the bot sessions before and after a restart.
   **A world restart logs every bot out**, keeper or not: the keeper only covers army container restarts. So any
   change to `world.yaml`'s pod template (env, probes, image) costs the whole army a relog (~12 min). Batch them.
   **A content change changes the cache CRCs** (2026-12-04, the Farming + Slayer release): the armies fetch `/crc`
   once at process start, so after the restart every login fails with `login failed: 6 (revision/crc/rsa mismatch)`
   and `players` stays 0. Redeploy the armies (which the regenerated webwalk data needs anyway):
   `scripts/swarm.sh image && scripts/swarm.sh webwalk-deploy && for s in swarm swarm-wood swarm-rc; do SWARM=$s scripts/swarm.sh deploy; done`.
   `scripts/gen-webwalk.sh` reads the local pack: run `npm run clean && npm run build` in `server/engine` first.
4. On failure, use `/rsarmy-status` for logs. Typical causes:
   - `db-migrate` restarting 2–3× on a fresh cluster is normal (MariaDB is still initialising). More than ~10 means the DB is broken.
   - Engine pods stuck in `Init:0/1`: the `wait-db` init container is waiting for the DB **and** the migrated schema. Check `kubectl --context rsarmy -n rsarmy logs <pod> -c wait-db`.
   - A config value that seems ignored: the engine only reads `world.json`, which the entrypoint generates from env using the upstream legacy `.env` names (`infra/docker/entrypoint.sh`). Check the `[rsarmy] node … login … db …` line at the top of the pod log.

## Pitfall (2026-11-28): up.sh applies the whole overlay, spectate-web included
`kubectl apply -k infra/k8s/overlays/dev` also applies `spectate-web.yaml`. If a component's live manifest came from an
unmerged branch, up.sh from main reverts it. That day the Muster Board lost its `/data` volume, `BOARD_DB` and
`BOARD_TOKEN` (500 "unable to open database file") until `scripts/spectate-web.sh` re-ran from main; the PVC kept the
data. Every live component must be on main before an up.sh (memory deploy-from-main). After an up.sh, check
`curl -s -o /dev/null -w '%{http_code}' localhost:8899/board/api/state` returns 200.

## Facts (2026-11-19)
- The world Services (`world`, `world-0`) set `publishNotReadyAddresses: true`. There's one world pod, and when its
  readiness probe flapped on slow ticks, every *new* connection was reset: relogins, the reload preflight's `/crc`,
  spectate.
- The readiness probe is 5 s × 6 in `world.yaml`. It takes effect on the next world restart.

## Rules that keep the user's other cluster safe
- Every kubectl call uses `--context rsarmy`, and every minikube call uses `-p rsarmy`. In zsh, wrap kubectl in a
  function (`k(){ kubectl --context rsarmy -n rsarmy "$@"; }`). `K="kubectl --context rsarmy"; $K get` fails
  because zsh doesn't word-split.
- Jobs are immutable. If you change `migrate-job.yaml`, up.sh already deletes the old Job before apply. Keep it that way.
- New engine pods need `enableServiceLinks: false`, or k8s injects `LOGIN_PORT=tcp://…` and similar vars that clobber the engine's config.

Afterwards, run `/checkpoint` if this finished a unit of work.
