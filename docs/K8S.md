# Kubernetes layout: minikube profile `rsarmy`

**Isolation:** the `minikube` profile/context = the user's MTG site. Don't touch it. Every command uses
`-p rsarmy` / `--context rsarmy`. The default context is `rsarmy` (user, 2026-11-21); the explicit flag stays
because starting MTG flips the default back to `minikube`.

## Cluster
Start command: **`scripts/up.sh` owns it** (see the ADR "MBP access = minikube `--ports` bound to 127.0.0.1 + the
Tailscale IP"). As of 2026-11-14 it runs:
```
minikube start -p rsarmy --driver=docker --container-runtime=docker --cpus=10 --memory=24g --disk-size=60g \
  --ports=127.0.0.1:8888:30888,127.0.0.1:43594:30594,127.0.0.1:8899:30899,100.123.76.47:8888:30888,...
kubectl config use-context rsarmy                   # the default (2026-11-21); up.sh restores the previous context in an EXIT trap
```
- **Resource budget:** the host has 16 cores / 62 GB, shared with MTG minikube (16 GB cap), the `atm10`
  Minecraft container (~12 GB), and immich. 10 CPU / 24 GB is the starting point. Revisit it after phase-1 benchmarks.
- **`--ports` only works at cluster creation** (docker driver publishes them on the host). Plan the
  port list up front: world web/game ports for each world you'll want reachable from the MBP, the overseer
  bridge, and metrics. Changing it means `minikube delete -p rsarmy` and recreating, so keep state on PVs and recreation cheap.
  Alternatives if this is too rigid: `kubectl --context rsarmy port-forward --address 0.0.0.0 ...`
  (long-running) or an ingress/`minikube tunnel -p rsarmy`. Pick one, record it in DECISIONS.md.
- **MBP path:** MBP → Tailscale (100.123.76.47) → WSL host port → minikube container → NodePort.
  The docker driver binds published ports on 127.0.0.1 by default (the MTG cluster's bindings are all 127.0.0.1),
  so up.sh prefixes each port with the bind IP instead. Verified reachable from the MBP on 2026-11-14 with no
  firewall change. `--listen-address=0.0.0.0` was rejected because it would also expose the API server/SSH.
- Only bots and the overseer need the game port in-cluster. Swarm pods talk to world Services by DNS.

## Workloads (namespace `rsarmy`)
| Component | Kind | Notes |
|---|---|---|
| db | StatefulSet + PVC | Start with MySQL/MariaDB (engine has `prisma/multiworld`). SQLite only works single-pod. Check `DB_BACKEND` options in `src/db`. |
| login, friend, logger | Deployment(s) | Engine entrypoints `src/login.ts`, `src/friend.ts`, `src/logger.ts` (verify). One replica each. |
| world | StatefulSet `world-N` | Ordinal → `NODE_ID=10+N`, `NODE_PORT`, `WEB_PORT`. Env from a ConfigMap (bot-friendly settings in ROADMAP phase 0). |
| cache build | init Job or image build step | `npm run build` packs `content/` into the cache. Don't run it on every pod start. |
| swarm | Deployment | Rust bot swarm (phase 3). Scale via replicas × bots-per-pod. |
| test worlds `tw-<feature>` | Deployment ×5 (`infra/k8s/testworlds/`) | One minimal standalone world per Season 1 feature (2026-11-27): no login/friend/logger and no DB, cheats on, saves in an emptyDir, 100m/512Mi requested. ClusterIP only. `scripts/testworld.sh up / image <f> <content-dir> / forward <f> / down`. Not in the main kustomization, so `up.sh` never touches them. |
| overseer bridge | Service (in the world pod or separate) | Exposed to the host for the MCP server and the MBP. |
| metrics | (later) Prometheus + Grafana | The engine already uses `prom-client`. |

## Images
- No registry. Build straight into the cluster: `minikube -p rsarmy image build -t rsarmy/engine:dev -f infra/docker/engine.Dockerfile server/`
  (or `eval $(minikube -p rsarmy docker-env)` then `docker build`). Use `imagePullPolicy: Never`/`IfNotPresent`.
- **Don't reuse `server/Dockerfile`.** Its ENTRYPOINT is the interactive `start.sh`, and its `node:lts` base may not
  satisfy `node >= 24` pinning. Write our own: Node 24, plus Java if the content build needs the RuneScript compiler (check).
- Content dev loop: rebuild image + `rollout restart`, or `minikube mount` the content dir for live reload in dev. Decide later.

## Files (to create)
```
infra/docker/engine.Dockerfile
infra/docker/swarm.Dockerfile          (phase 3)
infra/k8s/base/                        kustomization, namespace, db, login, world, services, configmaps
infra/k8s/overlays/dev/                small budgets, 1 world
scripts/up.sh  scripts/down.sh         idempotent; always --context rsarmy; down never deletes PVs unless asked
```
