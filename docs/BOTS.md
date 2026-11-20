# Bots as Kubernetes resources

Status: in progress (2026-11-19). ADR: docs/DECISIONS.md "2026-11-19: Bots are Kubernetes resources".

## Why
The bot army ran as one host process (`scripts/rcarmy.sh`, a bash supervisor loop), outside the cluster, with its
roster in a JSON file and its control in another. Every change shipped to every bot at once by hot reload. The user
wants software released through Kubernetes, and each routine in its own pod so groups update separately.

## Model
- **`Bot` (rsarmy.dev/v1, namespaced `rsarmy`)**, one per account. The spec holds the desired state; the status is a
  throttled summary written by whichever process runs it.
  - `metadata.name`: the account in lowercase DNS form (`ada-steel`); `spec.account`: the real name (`Ada Steel`).
  - labels: `rsarmy.dev/group` (rc | fleet | steels | supply | wood), `rsarmy.dev/job`.
  - `spec`: `account`, `job`, `group`, `site?`, `paused`.
  - `status` (subresource): `owner` (the process running it), `phase`, `task`, `state`, `since`, `idleSeconds`, `hp`,
    `position`, `fails`, `lastError`, `lastIncident`, `sha`.
- **Group processes are controllers.** Each lists and watches the `Bot`s carrying its group label: its roster is the
  CRD. A spec change (paused, job) applies live. Status is written only when phase, task or incident changes, and at
  most every 30 s per bot. Positions every tick, desk queues and trades stay in memory, never in the API server.
- **One owner per bot.** `status.owner` names the process running it. A process logs a bot in only if it owns it (or
  the owner is gone), and on handover the old owner logs out first and clears `owner`.
- **Bot objects are not in kustomize.** CRD, RBAC and workloads live in `infra/k8s`; the `Bot`s are created by
  `bots/tools/bots-import.py` and then edited with kubectl. A deploy never resets jobs.

## Safety
The Kubernetes client is built for context `rsarmy` explicitly (kubeconfig) or from the in-cluster config. It never
uses the current context, which is the user's MTG cluster (`minikube`); a unit test enforces it.

## Groups and the links between them
| group | jobs | links to other groups |
|---|---|---|
| rc | Crafter, Runner, Ferry, Miner, BankFerry, Courier, Mule, HideRunner | mostly internal (crafter, ferry, bank, courier, mule desks) |
| fleet | Quartermaster, Gatherer, Quester, Digger, Fisher, Thief, Cook, Smith, Treasurer, Carrier | owns coin_out / bar_out, used by steels and supply |
| wood | Woodcutter, Cutler (fletching) | none: knives from its own Cutler; a lost axe is bought from the bank or by pickpocketing (the Treasurer is in fleet) |
| steels | Duelist (combat and quests) | coins and bars from fleet; scimitars from supply; body talismans to the rc collector |
| supply | Buyer | coins from fleet; delivers to steels |
Cross-group links need a coordinator before the groups split (phase 4). To audit before the rc cutover: rescue/help
holds, random-event ownership, the talisman collector, and coin desks used by rc jobs.

## Phases
Progress (2026-11-19): phases 1–2 done. Today 490 Bots are live, all owned by `host`, and status is written by the
host process (`"kube": true` in the control file). The in-cluster path was checked: a throwaway pod as ServiceAccount
`swarm` listed the Bots and patched a status (`kube_bots::tests::live_list_and_status`, run with `--ignored`). RBAC
allows list, watch, patch and status patch on bots, and creating events; it does not allow create, delete or pods.
**Phase 3a done (2026-11-19 19:12):** the whole army runs as pod `swarm-0` (image `rsarmy/swarm:737f59f9adef`), with
the host army stopped and its state seeded. Logins took about 40 a minute. In the image, the baked `../../data` paths
need `/app/bots/crates/swarm` to exist: strace found it.
Lessons:
- rustls needs an explicit crypto provider: without one, the controller task panicked silently.
- `spec.job` must be edge-triggered. The fleet re-jobs bots by itself, so the spec isn't the truth.
- build.rs must watch the branch ref to bake the right sha.

1. **CRD, RBAC, import, kube client pinned to rsarmy.** `kubectl get bots` works.
2. **The host process is the first controller:** its roster comes from the `Bot`s (`--kube`), spec changes apply
   live, and status is written back. Hot reload still works for fast fixes.
3. **Image and the rc pod:** `RSARMY_ROOT` replaces the compile-time paths. Releases are built from a clean worktree
   at a commit, and the image is tagged with the sha. A `swarm-rc` StatefulSet runs `--group rc`, and a host collector
   pulls its status and events into `.tui/` so the triage tools and the spectator keep working. Ship-then-verify
   becomes group-aware: a fix is live for a group when the sha running there contains the commit.
3b. **Deploys without logouts (done 2026-11-19):** a keeper sidecar holds the sockets across an rcarmy container restart
   (src/keeper.rs, bin/keeper.rs). StatefulSet `OnDelete`; `scripts/swarm.sh deploy` patches the running pod's images.
3c. **The RC group in its own pod (done 2026-11-19):** StatefulSet `swarm-rc` (`--groups rc`, own keeper and state
   volume); `swarm` keeps fleet, steels and supply. `scripts/swarm.sh split-rc` did the cutover:
   - the HideRunners' Bots moved to `steels` (they serve the Steels' cow farm);
   - swarm-rc's volume was seeded from swarm-0;
   - swarm dropped rc live (`"groups"` in its control file: its 120 rc bots logged out in about 9 s);
   - then swarm-rc logged them in, crafter last.
   Result: 29 of 30 trades at "close 2t · cycle 8t", and the crafter at 150k xp/h. The other 364 bots stayed logged in
   throughout, through a keeper deploy.
   Open:
   - The cross-group links (Carrier coins from the Treasurer, the body-talisman collector) need the coordinator.
3d. **Web walking as a service (done 2026-11-19):** StatefulSet `webwalk` (`webwalkd`). One renderer, a shared cache
   kept across deploys, and every army's live trips merged for the spectate map; before this, the rc pod's trips were
   missing from the map. Map and renderer updates deploy that pod alone.
3e. **Spectate stats from every pod (done 2026-11-19):** rcarmy serves `GET /status` (:9300; Services `swarm-status`,
   `swarm-rc-status`). The feed in swarm-0 merges the control file's `feed_sources`, so the crafter's stats are back
   on the dashboard.
3f. **The woodcutters in their own pod (2026-11-20):** StatefulSet `swarm-wood` (`--groups wood`, control
   `fleet.mode: "wood"`); swarm runs `fleet.mode: "nowood"` (never deals a wc site). `scripts/swarm.sh split wood`
   is split-rc generalized: accounts by live job (Woodcutter, Cutler), seed the volume, relabel their Bots (swarm logs
   them out as foreign), wait, apply the pod. Every pod's roster file still lists every group's accounts, so FleetMode
   also keeps the wood process from drafting or re-jobbing accounts it doesn't own.
4. **Coordinator for the cross-group links, then fleet, steels and supply pods; retire the host process.**
