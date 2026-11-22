# Roadmap

Each phase has an exit criterion. Don't start phase N+1 until phase N's exit criterion has been demonstrated.

> **2026-11-14 (user):** phases 1 and 2 run **in parallel**; bots are the priority. Each still needs its own exit
> criterion before it counts as done. Phase 3 still waits for both, since the swarm needs Phase 1's tick numbers.

## Phase 0: server up in minikube `rsarmy` (local + MBP), FIRST BIG TASK
See `docs/K8S.md` for the target layout. Smoke-boot locally first so you know the engine works
before containerizing.
- [x] `nvm install 24 && nvm use 24` (engine `engines.node >= 24`). Add `.nvmrc` in `server/`.
- [x] Create branch `rsarmy` in engine/content/webclient.
- [x] First boot via `cd server/engine && npm start` (see CLAUDE.md "How to boot"; not start.sh). Note what it builds
      (cache pack, webclient bundle) and how long it takes. Record anything surprising in DECISIONS.md.
- [x] Config for a bot-friendly dev world: `WEBSITE_REGISTRATION=false`, `LOGIN_SERVER=true`,
      `FRIEND_SERVER=true`, `NODE_CLIENT_ROUTEFINDER=false`, `NODE_PRODUCTION=false`, `NODE_MAX_CONNECTED=2000`.
- [x] Make the user's account staff (DB `account.staffmodlevel`, or however 274 does it; check).
      Done 2026-11-14: `mvb` = staffmodlevel 4 (developer; levels in skill `rsarmy-db`). Redo after a cluster recreate.
- [x] `minikube start -p rsarmy` with the flags in K8S.md (incl. `--ports`), then restore the `minikube` context.
- [x] Our own engine image (`infra/docker/engine.Dockerfile`; the upstream one runs the interactive start.sh).
      Cache pack built at image build time, or an init Job, not on every pod start.
- [x] Manifests in `infra/k8s/` (kustomize): namespace `rsarmy`, DB, login+friend+logger, world StatefulSet,
      Service exposure. Plus `scripts/up.sh` / `scripts/down.sh` that only touch `--context rsarmy`.
- [x] Verify the MTG cluster is still healthy after everything (`minikube profile list`).
- **Exit:** from a clean `minikube delete -p rsarmy`, running `scripts/up.sh` brings up a world. The user logs in
  from the MBP browser via the Tailscale IP, `scripts/check-access.sh` passes, and the MTG profile is untouched.
- **Exit met 2026-11-14.** `minikube delete -p rsarmy` → `scripts/up.sh` → world up in 2m37s (re-run 15 s, idempotent).
  `mvb` logged in from the MBP browser via `mvb-desktop:8888`; from the MBP, web returned 200 and `nc mvb-desktop 43594`
  succeeded. MTG profile `minikube` OK throughout, context left on `minikube`.

## Phase 1: measurement harness
- [x] Expose `cycleStats` (per-phase tick ms) as Prometheus or JSON from the engine.
      Done 2026-11-14: engine 9d7bc35c TickRing → GET /rsarmy/ticks (8898); `scripts/ticks.sh`. Prometheus histograms also on (world-0 production).
- [ ] Re-port the in-engine Tier-A agent (`docs/prior-art/`) cleanly, without the `(this as any).client`
      hack. Make it a proper `isClientConnected`-aware path. Spawn via `::bots N` or the bridge.
- [x] Benchmark: tick ms vs N in {100, 500, 1000, 2000}, both spread out and clustered (e.g. all in
      Lumbridge). **This sets our real per-world ceiling.**
      Done for clustered idle N ∈ {100, 500, 1000}: `docs/bench/2026-11-14-tick.md` (load = real Rust bots, not the in-engine agent). Spread/active and N=2000 still open.
- **Exit:** a chart or table of tick time vs N, committed to `docs/bench/`.
- **Exit met 2026-11-14:** `docs/bench/2026-11-14-tick.md` (N=1000 clustered: 136 ms mean, 218 ms max; `client_out` ≈ 80%).

## Phase 2: headless Rust bot (single)
- [x] `bots/` cargo workspace: `rs-proto`, `rs-world`, `swarm`.
      Done: `rs-proto` + `swarm` (lib + `rsbot` + `rcarmy`); the world model lives in `swarm::world`.
- [x] Login, stay online, walk, chop a tree, and drop logs. Golden packet tests against a recorded webclient session.
      Done except the recorded-webclient replay: golden tests use engine-produced fixtures (ISAAC, RSA, tables).
- **Exit:** one Rust bot stays online for 1 h doing a loop, with zero desyncs.
- **Exit met 2026-11-14:** bot5, cheat-free woodcut loop, 3,660 s online, 1 session, 15,792 frames, 0 desyncs, 38 logs chopped and dropped.

## Phase 3: swarm
- [ ] N bots per process, staggered logins, reconnects, per-bot metrics.
- [ ] Task library: woodcut/mine/fish + bank, plus a generic "walk to" over a waypoint graph.
      "Walk to" done 2026-11-17: `Action::Travel(Goal)` (webwalk: whole-map renders incl. doors, stairs, boats, teleports; tick timeline; DECISIONS 2026-11-17).
- [ ] Multi-world layout: scale the world StatefulSet to N replicas (ordinal → NODE_ID/port). Swarm runs as a Deployment in-cluster.
- **Exit:** 1,000 Rust bots on one world. Report the bot-process RSS and CPU and the server tick time.

## Phase 4: overseer + Claude
- [ ] Engine overseer bridge + swarm control API (in-cluster Services), MCP server on the host reaching them via exposed ports. Registered in `.mcp.json`.
- [ ] Webclient remote-control hook. Claude can screenshot, click, and command in the user's MBP session.
- **Exit:** Claude, via MCP only, finds a stuck bot, looks at it in the user's live client, and fixes it.

## Phase 5: scale and native speedups (measurement-driven)
- [ ] Profile Engine-TS at the per-world ceiling. Move hot paths (player-info encoding, zone updates)
      to native (Rust via napi-rs) or WASM.
- [ ] Evaluate a Rust world server if TS stays the limit. Decide in DECISIONS.md with numbers.
- **Exit:** a stated target (e.g. 10k concurrent bots across worlds on this box) met, or a documented reason why not.

## Track: bot toolkit (overview `docs/TOOLKIT.md`; one design doc per slice in `docs/toolkit/`)
- [x] Slice 1: `task::gather` (Woodcutter/Digger/Fisher/Gatherer/Smith), typed `exec::Fail`, YIELD lines, `xph.py` (2026-11-21). Leftovers listed in `toolkit/01-gather.md`.
- [ ] Slice 2: knowledge (`content.py` loader, `items.json`, `swarm::known` live layer, levels in every key). Exit: every planner obj has a source; facts survive reloads.
- [ ] Slice 3: item planner (`swarm::errand`, `errand plan|why|sim`, static costs, progress judged from World, ERRAND lines). Exit: 9 fetch functions deleted; fleet_retool states pass via the planner; ERRAND ratio p50 0.67–1.5.
- [ ] Slice 4: step contract (step ids, STEP/CYCLE lines, per-step fallback ladder, first send ungated; planner switches to measured costs). Exit: LINK gate ≤ 0.3f; YIELD fish ≈ desk trades; ERRAND ratio p50 0.8–1.25.
- [ ] Slice 5: one trade engine (every army/fleet desk on desk.rs; Crafter last, RATE ≤ 8.2t).
- [ ] Slice 6: recipes + pipelines (`task::process`; QM/iron hub/smiths/cooks as goals).
- [ ] Slice 7: one supervisor (ordered guards) + everything as data (`jobs.json` rules, hooks, staffing); ownership statics into Shared.
- [ ] Slice 8: quests on the planner (`Do::Need`), adopted by the quester's owner.
- Control plane (`docs/toolkit/control-plane.md`): Bot conditions + Events (slice 3), Leases (5), Role/RoleSet/Site CRs + staffing scheduler + `kubectl rsarmy` (7).
- **Exit:** a new gather/craft/delivery job is a `Role` + `RoleSet` applied with kubectl, not a file; every step logs predicted vs actual ticks.

## Track: fleet curriculum (parallel to phase 3; plan in `docs/CURRICULUM.md`)
- [x] Skill and quest guides generated from content: `bots/tools/gen-guides.py` → `docs/guides/` (15 skills, 64 quest dirs incl. the bar-crawl miniquest, monsters).
- [x] Run-energy analysis (`bots/tools/energy-sim.py`): Agility 50 makes loops ~7% faster, so no fleet-wide Agility focus.
- [ ] Gatherer jobs (woodcut, fish, essence as the Mining track) with banking; xp/h and tick time at 100 and 500 bots.
- [ ] Quartermaster kit desk + Doric's Quest bot; then The Knight's Sword (+ Smelter).
- [ ] Restless Ghost, Knight's Sword at combat ~20; Waterfall (13,750 Attack + 13,750 Strength per bot) once fighters reach the 40s.
- **Exit:** 1,000 bots on curriculum jobs, with the tick time at that count reported.
