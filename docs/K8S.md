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
| ops jobs | CronJob ×4 (`infra/k8s/ops/`) | works-sync, steward, site-chronicle, board-poster (suspended). Image `rsarmy/ops`. See "Ops jobs". |
| recorder | Deployment ×1 (`infra/k8s/ops/recorder.yaml`) | `record.py watch`, headless Chromium + ffmpeg. Image `rsarmy/recorder`. See "Ops jobs". |
| overseer bridge | Service (in the world pod or separate) | Exposed to the host for the MCP server and the MBP. |
| metrics | (later) Prometheus + Grafana | The engine already uses `prom-client`. |

## Ops jobs (`infra/k8s/ops/`, `scripts/ops.sh`; since 2026-11-28)
These were the host crontab and the recorder's systemd unit (ADR "The host jobs run in the cluster"). They're applied by
`scripts/ops.sh apply`, not `up.sh`.

| Name | Kind | Schedule | What |
|---|---|---|---|
| `works-sync` | CronJob | :02 past each ten | `scripts/works-sync.sh` (works.py sync: tally → Work status, stage posts; then requirements.py --push → the site's live/requirements.json) |
| `steward` | CronJob | :07 past each ten | `scripts/steward-run.sh`, a **dry run** (no `--apply`, as on the host) |
| `site-chronicle` | CronJob | :04 past each ten | `site_push.py chronicle` (merge-only, PVC copy) |
| `board-poster` | CronJob, **suspended** | :15, :45 | needs the Secret `ops-llm` (`claude setup-token`) and the `rsarmy/ops-llm` image |
| `recorder` | Deployment ×1, Recreate | (polls 20 s) | `record.py watch --world http://world-0.world.rsarmy.svc:8888` |

- **Images:** `rsarmy/ops` (65 MB build context; debian slim + python3 + kubectl + a `git archive` of the tools and
  docs), `rsarmy/recorder` (ops + Playwright 1.65.2 + chromium-headless-shell + ffmpeg), `rsarmy/ops-llm` (ops + the
  host's claude binary). `scripts/ops.sh image [ops|recorder|llm|all] [sha]` builds into the node's docker, like
  `swarm.sh image`. Commit first: the image is a commit.
- **Merging is not deploying.** The jobs read the repo files baked into the image (bots/tools, works.yaml and
  factions.yaml fallbacks, architect.rs's item table, LORE.md, personas.json), not the host's checkout. After a change
  to any of them lands on main: `scripts/ops.sh image all <sha> && scripts/ops.sh apply --restart` (CronJobs take the
  new `:dev` on their next run; `--restart` rolls the recorder). `scripts/ops.sh status` shows nothing about the sha;
  `docker image inspect rsarmy/ops:dev` (label `rsarmy.sha`) does.
- **In a pod:** uid 1000, `HOME=/home/ops`. The PVC `ops-state` (1 Gi) is `~/.local/state/rsarmy`, the Secret `ops-keys`
  (`scripts/ops.sh secrets`, from `~/.config/rsarmy/*`) is `~/.config/rsarmy`. `/etc/rsarmy/kubeconfig` names the
  in-cluster context `rsarmy`, so `kubectl --context rsarmy` works unchanged. Site/board: `spectate-web.rsarmy.svc:8899`.
- **RBAC** (ServiceAccount `ops`, Role `ops`, namespace only): bots get/list/watch/patch; works, factions read;
  works/status patch; pods get/list; pods/exec only on `swarm-0`, `swarm-rc-0`, `swarm-wood-0`.
- **Test a job:** `scripts/ops.sh run <cronjob> [args]` (a one-shot Job from the CronJob, waits, prints its log).
  `scripts/ops.sh status`, `scripts/ops.sh logs <cronjob|recorder>`.
- **Resources (measured 2026-11-28):**
  - CronJobs request 10–20m CPU / 32–64 Mi and are limited to 200–500m / 128–256 Mi. A run takes 5–7 s. A steward
    dry run peaks at 62 MB RSS (the largest child). board-poster: 50m / 256 Mi, limit 1 CPU / 768 Mi (unmeasured; the
    claude CLI).
  - The recorder requests 500m / 768 Mi and is limited to 2 CPU / 2 Gi. During a 25 s shoot on tw-slayer it peaked at
    **712 MB** (cgroup `memory.peak`, Chromium + ffmpeg) and used **~0.97 cores** while recording. Length doesn't
    raise it: MediaRecorder's 1 s chunks are written to the scratch webm as they arrive (record.py `Recorder`), so a
    5-minute scene adds ~300 MB of webm on scratch, not memory. Between shoots it
    idles at a few MB of python. `/dev/shm` is a 512 Mi memory emptyDir, and scratch is a 4 Gi emptyDir; videos are
    pruned after upload.
  - Total new requests are about 0.56 CPU / 0.9 Gi, well inside the 10 CPU / 24 GB budget. Node requests were 4.7 CPU / 7 GB before.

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
