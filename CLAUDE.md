# rsarmy — RuneScape private server + headless bot army

Goal: run a **self-hosted** RS2 private server (LostCity / 2004Scape engine) that we can fully
customize, plus a **hyper-efficient bot army** of thousands of bots, overseen from the user's
MacBook through an in-game client that Claude can also drive.

**Scope rule: bots only ever connect to our own local private server.** Never target Jagex servers
or anyone else's server.

## Everything runs in Kubernetes (minikube profile `rsarmy`)
**Hard rule:** every component (login/friend/logger, worlds, DB, bot swarm, overseer bridge) runs in
our **own** minikube cluster, profile **`rsarmy`**, kube context **`rsarmy`**. Details: `docs/K8S.md`.
- The **default `minikube` profile/context belongs to the user's MTG site.** Never start, stop,
  delete, or deploy to it. Always pass `-p rsarmy` to minikube and `--context rsarmy` to kubectl.
  Never run bare `minikube delete`, `minikube stop`, or `minikube profile <x>`.
- `minikube start -p rsarmy` switches kubectl's current-context. Afterwards, switch back with
  `kubectl config use-context minikube` so the user's MTG workflow isn't disturbed. Our scripts
  must always use an explicit `--context`.
- Local `npm start` / `cargo run` are fine for quick dev iteration, but "done" means it runs in the cluster.

## Read these first
- `docs/ARCHITECTURE.md`: the system design (server, bot tiers, overseer). **Start here.**
- `docs/ROADMAP.md`: phased plan with exit criteria. Pick up the first unchecked item.
- `docs/DECISIONS.md`: decisions already made and why (ADR log). Append to it; don't silently reverse entries.
- `docs/PROTOCOL.md`: where the rev-274 wire protocol lives in the engine source, and what a headless client must implement.
- `docs/K8S.md`: cluster layout, networking to the MBP, image builds, resource budget.
- `docs/OVERSEER.md`: how the MBP client and Claude observe and control the world.
- `docs/prior-art/`: an earlier in-engine `BotPlayer` experiment (rev 225, Nov 2025). Reference only.

## Layout
```
server/            LostCity meta repo (upstream clone, its own git), plus:
  engine/          Engine-TS @ branch 274   (TypeScript game server; Node >= 24)
  content/         Content    @ branch 274  (RuneScript scripts, maps, configs, packed into cache)
  webclient/       Client-TS  @ branch 274  (TS browser client; served by engine at /rs2.cgi)
bots/              Rust cargo workspace for the headless bot swarm (to be created, see bots/README.md)
overseer/          Overseer bridge + MCP server for Claude (to be created, see overseer/README.md)
infra/             Dockerfiles + k8s manifests (kustomize) for the `rsarmy` minikube cluster (see docs/K8S.md)
scripts/           bootstrap.sh (clone pinned upstream), check-access.sh (MBP reachability)
pins.lock          Upstream SHAs the workspace was built against
```
`server/**` holds independent upstream git repos and is ignored by the root repo. Do our engine and
content changes on a branch named `rsarmy` inside each sub-repo, and keep `pins.lock` updated.
**Upstream is a source, not a target:** take useful upstream changes (merge or cherry-pick), but never design for
upstream adoptability. Our `rsarmy` branches may diverge freely. This root repo pushes to the private GitHub repo
`mvb0005/rsarmy`; the sub-repos' `rsarmy` branches push to private mirrors `mvb0005/rsarmy-<repo>` (plain repos, not forks).

## Environment facts (verified 2026-11-14)
- The host is **WSL2 Ubuntu on Windows** ("MVB-Desktop"), 16 cores, 62 GB RAM. The user works from a
  **MacBook Pro over Tailscale**. WSL's eth0 carries the Tailscale IP `100.123.76.47`, which suggests
  mirrored networking (verify with `scripts/check-access.sh`).
- Other loads on this host: the MTG minikube (16 GB cap), an `atm10` Minecraft container (~12 GB),
  and immich. Keep the `rsarmy` cluster within the budget in `docs/K8S.md`.
- Installed: minikube 1.38 (docker driver), kubectl 1.34 (no helm/skaffold/tilt; kustomize is built
  into kubectl), Node 22.21 (**the engine needs Node >= 24**; use nvm, which is installed), bun 1.3, Java 17
  (the engine/content build may need it for the RuneScript compiler), Rust 1.96, Docker 29, Python 3.12, gh.
- The engine's default web port on Linux is **8888**, so it doesn't need root. The game TCP port is 43594.

## Engine facts that shape the design (verified in source, rev 274 branch)
- World config: `server/engine/data/config/world.json` is the **only** runtime config (schema:
  `src/util/WorldConfig.ts`). The engine does **not** read `process.env`. The env-style names (`NODE_ID`,
  `NODE_PORT`, `WEB_PORT`, `NODE_MAX_CONNECTED`, `NODE_CLIENT_ROUTEFINDER`, `WEBSITE_REGISTRATION`,
  `LOGIN_SERVER`, `NODE_PRODUCTION`, …) are used only when world.json is missing and a legacy `.env`
  exists (`migrateFromLegacyEnv`). Our container entrypoint relies on that (`infra/docker/entrypoint.sh`).
- **Player cap per world: 2047.** This is a hard protocol limit (11-bit player index,
  `World.PLAYERS`). The soft cap `maxConnected` defaults to 1000. More bots than that means **multiple
  worlds** (distinct `NODE_ID`/`NODE_PORT`) sharing one login/friend server and DB.
- **Accounts:** with `website.registration=false` (`WEBSITE_REGISTRATION=false`), the login server
  auto-creates an account on first login (`src/server/login/LoginServer.ts`). The default is
  `true`, so set it to false. Note that bcrypt (cost 10) runs on every login, which throttles mass logins.
- **Login rate limits** (`rateLimitAddressLogin=30`, `rateLimitDeviceLogin=5`) apply only when
  `production=true`. Keep production off for bot worlds, or raise the limits. All bots share one IP.
- **Pathing:** with `NODE_CLIENT_ROUTEFINDER=false`, the server pathfinds to the *last* waypoint of a
  MOVE_GAMECLICK. Headless bots can then send a destination without a local pathfinder. The start
  point must be within 104 tiles; long-distance travel still needs a waypoint/transport graph.
- **Tick = 600 ms.** Per-tick cost is measured in `World.cycleStats` / `WorldStat`. **The server tick,
  not bot CPU, is the expected bottleneck.** Player-info updates in dense areas grow
  superlinearly. Every efficiency claim must quote tick time at N bots.
- RSA keys: `server/engine/data/config/{private,public}.pem`. ISAAC: `src/io/Isaac.ts`.

## How to boot locally for dev (verified on 274, 2026-11-14; full steps: skill `engine-local-boot`)
```
source ~/.nvm/nvm.sh && nvm use 24                        # Node 24 installed; server/.nvmrc = 24
cd server/engine
# write data/config/world.json directly (schema: src/util/WorldConfig.ts); env vars are ignored.
# `npm run setup` (src/setup.ts) instead serves a *web* setup UI that writes world.json.
npm install && npm run sqlite:migrate && npx tsx src/app.ts   # cache pack ≈12 s on first boot
```
The cluster's published ports (8888/43594) clash with a local boot. See the skill.
- **Don't use `server/start.sh` / `start.js`.** Its menu is interactive (Claude can't answer it), it
  unconditionally clones `javaclient/`, and its "Update Source" option runs `git pull` in every
  sub-repo, which would break the pins and our `rsarmy` branches. If the user wants it, they run `! server/start.sh`.
- The engine already uses `prom-client` (`src/server/Metrics.ts`). Check what's exported before building the phase-1 metrics.

## Working rules
- **Measure before you optimize or rewrite.** Rust rewrites of the server (or more of the client)
  are explicitly on the table, but only after benchmarks (`docs/ROADMAP.md` phase 1, acted on in phase 5) show where the time goes.
- **Never run the Java client for bots.** That's a hard constraint. Bots are headless protocol clients
  (Rust) or in-engine agents. `javaclient/` is intentionally not cloned.
- Keep oversight **structured-first**: Claude reads and acts through JSON state and commands (the overseer
  bridge). Screenshots are only for "what does it look like".
- Upstream moves fast. Before relying on a file path from these docs, check that it still exists.
- **Git flow (user policy, 2026-11-14):** commit at checkpoints; merge a branch into `main` as soon as it has passed
  tests **and** a sanity check of the feature itself; push to GitHub often without asking. Still ask before force-pushing
  `main` or making anything public.
- Conventions (scripts, config, measurement, commits, docs): `docs/DEVELOPMENT.md`.

## Skills and guardrails (`.claude/`)
**House rule: a process done more than once gets a skill** (`/make-skill`). If a skill is wrong, fix it in the same
session. Procedures not yet run live in `docs/DEVELOPMENT.md` until their first real run.

| Skill | Use for |
|---|---|
| `rsarmy-deploy` | build image + `scripts/up.sh`: get any infra/engine/content change into the cluster |
| `rsarmy-status` | read-only health: pods, logs, ports, context, MTG profile |
| `rsarmy-recreate` | (user-only, destructive) delete and recreate the cluster when `--ports`/size change |
| `rsarmy-db` | SQL via `scripts/db.sh`: staff levels, stuck logins, migration tests |
| `engine-local-boot` | run Engine-TS locally for fast iteration |
| `engine-change` | edit server/{engine,content,webclient} on `rsarmy` branches, update `pins.lock`, ship |
| `mbp-access-test` | prove MBP reachability over Tailscale before choosing exposure |
| `checkpoint` | close out work: verify, roadmap, ADR, TUI card, MTG check, commit |
| `make-skill` | create or update skills to repo conventions; validate with `scripts/check-skills.sh` |
| `rc-army` | run / monitor / tune / debug the runecrafting bot army (`scripts/rcarmy.sh`, TUI `r` view, failure catalog) |
| `tick-perfect` | minimize the server ticks of any bot interaction: engine tick order, delays, dropped ops, login order, frame-counted timing, TT traces + RATE lines |

**Guard hook:** `.claude/hooks/guard-cluster.py` (PreToolUse Bash, in `.claude/settings.json`) blocks minikube, kubectl
and docker commands that could reach the MTG profile. Add the explicit target; don't work around the hook. Tests:
`python3 .claude/hooks/test_guard_cluster.py`. Update them together with the hook.

## Status TUI (show the user what you built)
The user may have `scripts/tui` open next to this session (see `overseer/tui/README.md`). When you
finish something worth seeing (a benchmark, a new pod, or a working bot), post it there:
`scripts/show card <slug> <<'EOF' … EOF` (markdown, with ```` ```bar ````/```` ```spark ```` charts) and
`scripts/show say "msg" ok`. Keep cards factual: real numbers only.
