# The control plane: the toolkit as Kubernetes resources

Cross-cutting design (2026-11-21). The user: "agents are really good at dev-ops and know commands very well, we
should try to convert these problems into well established and solved problems." The default kube context is
`rsarmy` (ADR "The default kube context is rsarmy").

**Idea:** every coarse question about the army is asked and answered the Kubernetes way. What should run? Who owns
what? What happened? Is it healthy? Is this config valid? Agents already know `get`, `describe`, `scale`, `wait`,
`cordon`, `apply --dry-run`, `diff`, label selectors and jsonpath. Our controllers implement the semantics, so those
commands mean what they mean everywhere else.

## The boundary: control plane vs data plane
| control plane (Kubernetes objects) | data plane (in-process, never the apiserver) |
|---|---|
| desired counts, role definitions, site availability | steps, trades, frame hooks, tick timing |
| ownership of the few singleton roles (Leases) | tree and rock claims (4,996 trees, 120 s TTL, renewed every log) |
| health as conditions, history as events | positions, inventories, desk queues |
| validation of config (schema + CEL) | planner runs, webwalk renders |

**Rule:** anything that changes more than about once a minute per object, or exists in the thousands, stays in
process.

**Write budget** (minikube apiserver + etcd, shared node):

| writes | rate |
|---|---|
| Bot status (exists: ≤ 1 per 30 s per bot, only on change) | ≤ 16/s at 490 bots; ~3/s measured-typical *(verify with apiserver metrics)* |
| Events (aggregated as series, below) | ~2,200 incidents/h today ≈ 0.6/s before aggregation |
| Leases (~15 singleton roles, renewed every 10 s) | 1.5/s |
| RoleSet / Site status (~40 objects, ≤ 1 per 30 s) | ≤ 1.3/s |

Target: **< 25 writes/s total**, checked by `apiserver_request_total` before and after each step. *(Open: is the
metrics endpoint scrapeable without Prometheus? `kubectl get --raw /metrics` is.)*

## Resources
All live in group `rsarmy.dev`, namespace `rsarmy`. Each ships as a CRD in `infra/k8s/base/`, beside
`bot-crd.yaml`. Objects created by tools (Bots, Sites) stay out of kustomize, so a deploy never resets them.
Objects written by people or agents (Roles, RoleSets) live in git under `infra/k8s/army/` and go out with
`kubectl apply -k`.

### `Bot` (exists, extended)
- **spec:** `account`, `group`, `paused` (unchanged). `job` becomes `pin: {role, site}`, optional. A pinned bot is
  never re-staffed. Unpinned bots are placed by the staffing controller (`status.role`, `status.site`). This is the
  lesson in BOTS.md, "`spec.job` must be edge-triggered, the fleet re-jobs bots": the spec now only holds what a
  human pins.
- **status.conditions** (standard `metav1.Condition` shape: type, status, reason, message, lastTransitionTime,
  observedGeneration):

  | type | True when | reason examples |
  |---|---|---|
  | `Ready` | logged in, owned by this process, position known | `LoggedIn`; False: `LoginRetry`, `Paused`, `Parked` |
  | `Progressing` | the current goal's World check moved within its budget (slice 3), or a step finished (slice 4) | `Gathering`, `Errand`, `Trading`; False: `NoProgress` |
  | `Stuck` | the planner returned Stuck, the livelock ladder fired, or the quester gave up a quest | the planner's reason, e.g. `NoSource`, `Unreachable`, `LivelockRelog` |
  | `Degraded` | working, but over its failure budget or below its role's expected rate | `FailBudget`, `LowYield`, `Recovering` |
- **status.goal:** `{kind, target, eta, started, costSrc}`, and **status.step** (label, started, predicted). Both are
  throttled like the rest of status.
- Kept: `owner`, `sha`, `position`, `hp`, `lastIncident`. `phase` stays one release for the printer columns, then
  is derived from conditions.

Agents get, for example:
```bash
kubectl wait bot/ada-steel --for=condition=Stuck=False --timeout=10m
kubectl get bots -o jsonpath='{range .items[?(@.status.conditions[?(@.type=="Stuck")].status=="True")]}{.metadata.name}{"\t"}{.status.conditions[?(@.type=="Stuck")].reason}{"\n"}{end}'
```

### `Role` (new; replaces `jobs.json`; slice 7's rule language)
- **spec:** exactly the slice-7 role shape: `family`, `keep`, `tool`, `limits`, `desks` (with `hooks`), `rules`
  (`when`/`do`/`else`), `metrics`. Places, objects and recipes are referenced by name.
- **Validation in the CRD** (`x-kubernetes-validations`, CEL, v1.35):
  - the last rule is an `else`, and only the last;
  - every `do` has exactly one verb key; every `when` entry has exactly one predicate key;
  - predicate and verb names are enums in the schema;
  - hook kinds are an enum (`on_receive | on_window | on_frame`), and hook actions are an enum
    (`op_loc | op_npc | close_modal | answer`);
  - `rune_batch` > 0 when set; `food_min` ≥ 1 when `limits.risk` > 0 (the rune-training-safety memory).
- **What CEL can't check** stays in `kubectl rsarmy check`: names resolve against `items.json` and `places`, no rule
  is shadowed, desk names exist.
- **status:** `observedGeneration`, the bots running it, and a `Valid` condition with the `check` result.
- **Live update:** controllers watch Roles. A new generation applies at each bot's next think boundary. Rollback is
  `git revert` + `kubectl apply -k` (or `kubectl apply -f` of the old YAML). `kubectl diff -k infra/k8s/army`
  previews it.

### `RoleSet` (new; desired counts, the Deployment analogue)
```yaml
apiVersion: rsarmy.dev/v1
kind: RoleSet
metadata: {name: woodcutter}
spec:
  role: woodcutter                 # Role name
  replicas: 103
  selector: {matchLabels: {rsarmy.dev/group: wood}}    # bots it may staff from
  priority: 100                    # preemption order when bots are drafted between RoleSets
  placement:                       # the scheduler framework, below
    filters: [level, tools, reachable, tolerations, notCordoned]
    scores: {load: 2, eta: 1, measuredRate: 3, stickiness: 5}
  autoscale: {metric: desk_queue/knife, target: 2, min: 0, max: 3}  # optional (HPA semantics, our controller)
  strategy: {maxReassignPerMinute: 10}                              # like maxUnavailable: re-staffing is gradual
status: {replicas: 103, readyReplicas: 101, perSite: {trees_normal: 43, trees_oak: 26, trees_willow: 34}, conditions: [...]}
```
- The **scale subresource** (`specReplicasPath: .spec.replicas`, `statusReplicasPath: .status.replicas`,
  `labelSelectorPath: .status.selector`) gives `kubectl scale roleset/runner --replicas=80`, and later a real HPA if
  Prometheus arrives.
- **Every staffing key in the control file becomes a RoleSet field:** `runners`, `size`/`gatherers`/`questers`
  (fleet), `carriers`, `cooks`/`cooks_max`, `cutlers`, `duelists`, `haulers`, `hide_runners`, `smiths`,
  `steel_quests`, `mule`, `buyer`, `talisman_collector`.
- **Global modes stay in the control file**, or move to one `ArmyConfig` object (open question): `duel_mode`,
  `fleet.mode`, `rune`, `body_talismans`, `webwalk`, `reload`, `shutdown`, `paused`.
- The rc-army rule "stop adding runners once the trade queue stays ≥ 3" becomes
  `autoscale: {metric: desk_queue/crafter, target: 3, …}` on the runner RoleSet.

### `Site` (new; sites as nodes)
- Generated by `gen-fleet-sites.py` and applied by it (not kustomize). One object per work site and tree tier.
- **spec:**
  - `kind`, `center (level, x, z)`, `capacity`;
  - `taints`, for example `{key: wilderness, effect: NoSchedule}`, `{key: aggressive-npcs, effect: PreferNoSchedule}`;
  - `unschedulable`.
- **Roles carry `tolerations`.** The Wilderness-is-OK memory becomes a toleration on the roles allowed there. It is
  not a ranking penalty.
- **Agents get the node verbs:**
  - `kubectl cordon site/willow-rimmington` sets `unschedulable`: no new bots are placed there;
  - `kubectl drain` becomes `kubectl rsarmy drain site/<x>`: move every bot off gradually, honouring
    `maxReassignPerMinute`. The built-in `kubectl drain` is node-only; the plugin implements it for Sites.

  Example: after the 2026-11-17 Catherby wolf deaths, "turn the site off" is one command instead of a generator
  change.
- **status:** assigned bots, live load, measured rate (CYCLE), and a `Hazard` condition when deaths there spike.

### `Lease` (built-in, `coordination.k8s.io/v1`)
These are the singleton roles whose ownership resets on every reload today:
- the owners of the crafter, mule, knife, coin_in/coin_out, bar_out, fish and QM desks;
- `courier-collector`, and the body `stage-owner` and `collector`;
- the cross-group staffing leader (below).

Mechanics:
- `holderIdentity` = the bot name (for a role) or the pod name (for the leader).
- `leaseDurationSeconds: 60`; the holding process renews every 15 s.
- A process restart keeps the holder, so a reload no longer causes a re-pick storm or the `COURIER_GOAL` round trip.

`kubectl get leases -n rsarmy -l rsarmy.dev/kind=role` answers "who is the Mule right now".

### Events (built-in, `events.k8s.io/v1`)
- Attached to the Bot (and the Site, for hazards).
- `type` is Warning or Normal. `reason` comes from a closed vocabulary: `Fail`, `Stuck`, `Died`, `RecoverStart`,
  `RecoverHelp`, `TradeDeclined`, `Drafted`, `Reassigned`, `Scaled`, `LeaseTaken`, `ErrandDone`.
- `note` is the existing log text (byte-identical, so triage's patterns still apply).
- **Series aggregation:** the same (bot, reason, normalized note) within 10 min bumps `series.count` instead of
  creating a new Event. The default 1 h event TTL matches triage's 60-minute window.
- `kubectl describe bot ada-steel` then ends with the bot's recent history.
- `bots/tools/triage.py` gains `--source events`, which reads `kubectl --context rsarmy get events` instead of
  scraping pod logs. Logs stay the source of truth for one release, until both agree.

## Controllers (in process; level-triggered reconcile)
Every controller follows the textbook contract: read desired state + observed state, compute the diff, act
idempotently, requeue. It has no hidden memory a restart can lose. That is the design's "re-derive from World +
Shared" rule, under its standard name.

| controller | runs in | reconciles |
|---|---|---|
| Bot controller (exists: `kube_bots.rs`) | each group pod | login/ownership by `status.owner`, conditions, status writes, events |
| Role watcher | each group pod | new Role generations, applied to its bots at their think boundary |
| Staffing controller (the scheduler) | one pod, leader-elected by Lease `staffing-leader` | RoleSet replicas → bot placement (`status.role/site`); Site cordon/drain; autoscale |
| Lease keeper | each group pod | renews the Leases its bots hold; takes over expired ones by the Role's pick rule |

Today's `kube_bots.rs` lists Bots periodically (kube 5.1, no `runtime` feature). It moves to watches, the `kube`
`runtime` feature's `watcher`/`reflector`, so `kubectl scale` and `cordon` take effect within seconds.

## Staffing as a scheduler (Filter → Score → Bind, with preemption)
Today's `rebalance`, `assign_job`, `best_site`, `draft`, `scale_cooks` and `fletch_swaps` become plugins of one
framework, shaped like kube-scheduler's. We don't run kube-scheduler itself.
- **Filter** (hard):
  - level gate (the site's `min`);
  - tool and coin feasibility (the planner can produce a plan);
  - reachable at the role's risk;
  - taints tolerated;
  - not cordoned;
  - capacity left.
- **Score** (weighted, from `placement.scores`):
  - load (least-loaded);
  - travel ETA;
  - measured rate (CYCLE/xph);
  - stickiness (stay where you are: consistency wins ties).
- **Preempt:** when a higher-priority RoleSet is short, lower-priority bots matching its selector are drafted. That
  is today's "draft a Woodcutter as a Hauler", written as `priority`.
- **Bind:** write `status.role` and `status.site`, emit a `Reassigned` event, and rate-limit by
  `strategy.maxReassignPerMinute`.
- **Pick rules** for singleton roles (`max held:knife`, `first by name`) are a Score plugin restricted to one bind.

Each plugin is a pure function with unit tests. Golden tests replay a saved roster + Site set and assert the
placements.

## `kubectl rsarmy`: one plugin, pinned to the cluster
A single executable `kubectl-rsarmy` (Python, in `bots/tools/`, symlinked into `~/.local/bin` by
`scripts/install-plugins.sh`):

| subcommand | does |
|---|---|
| `why <bot>` | conditions, goal, step, the rule that matched (`jobs explain`), last events |
| `plan --goal … --from …` | the planner's plan with costs and rejected alternatives (`errand plan`) |
| `check [-k dir]` | Role name resolution and shadowed rules (what CEL can't do) |
| `sim <roleset> --replicas N` | throughput estimate (`errand sim`) |
| `drain site/<x>` | gradual re-staffing off a Site |
| `top [roles\|sites]` | xp/h and items/h per RoleSet or Site, from status (xph.py's numbers, live) |

**Safety:**
- The plugin **always** talks to context `rsarmy`. It passes `--context rsarmy` to every kubectl call it makes
  itself, and exits with an error if the user passes another `--context`.
- The guard hook gets a test that allows `kubectl rsarmy …` without `--context`, because the plugin pins it, and
  still blocks every other bare kubectl.
- With the default context now `rsarmy`, built-in verbs (`get`, `describe`, `scale`, `cordon`, `wait`) also land
  on the right cluster. Scripts still pass `--context rsarmy`.

## Where each piece lands in the slices
| piece | slice | why there |
|---|---|---|
| Bot conditions (`Ready`, `Stuck`, `Progressing`) + Events with series + `kubectl rsarmy why` | **3 (planner)** | the planner is the first thing with a typed Stuck reason and a goal to show |
| `Progressing`/`Degraded` from STEP outcomes; `triage --source events` | 4 (step contract) | step outcomes make them exact |
| Leases for desk owners and singleton roles | 5 (trade) | desks get owners there |
| Site CRs (cordon/taints) | 6 or 7 | when the staffing controller exists; the generator can apply them earlier, read-only |
| Role CRs (the rule language), RoleSets with scale and autoscale, the staffing scheduler, leader Lease, watches | **7 (supervisor)** | the roles-as-data slice |

## Tests
- CRD schemas: `kubectl apply --dry-run=server` of every manifest in CI (`infra/k8s` tests), plus a fixture of
  invalid Roles that each fail with their CEL message (no `else`; a hook kind that doesn't exist; risk without food).
- Controllers: unit tests over fake API objects (the kube crate's `mock` service). The staffing plugins as pure
  functions.
- Write budget: a test harness that counts API writes per minute for a simulated 500-bot roster stays under 25/s.

## Live acceptance
- `kubectl get bots`, `describe`, `wait --for=condition` and `scale roleset/...` work as documented. Each is
  demonstrated in the slice that adds it.
- Apiserver writes < 25/s at full roster (`kubectl get --raw /metrics | grep apiserver_request_total`, diffed over a
  minute). The world tick time is unchanged (`scripts/ticks.sh`); the API server must never cost the game.
- A deploy keeps every Lease holder. Count `LeaseTaken` events in the 60 s after a deploy: 0 expected.

## Risks and rollback
- **etcd and apiserver load on a shared minikube node.** The budget above, measured; the fallback is longer
  throttles.
- **Two controllers placing the same bot:** a single leader Lease for staffing, and bind is a conditional status
  patch (resourceVersion).
- **Rollback:** each CRD is additive. Controllers can ignore a CRD (feature flag in the control file) and fall back
  to the Rust path until it's deleted in its slice.

## Open questions (unverified)
- Measured Bot status write rate today (the throttle allows 16/s; actual is likely far lower).
- `ArmyConfig` CR versus keeping global modes in the control file.
- The kube crate 5.1 `runtime` feature compile cost in the 16 s image build.
