# Development standards

How work gets done in rsarmy, by humans and by Claude. CLAUDE.md holds the hard rules and facts. This file
holds the conventions. Repeatable procedures live as skills in `.claude/skills/` (index in CLAUDE.md).

## The loop
1. Pick the first unchecked item in `docs/ROADMAP.md`. Read the docs it touches, and **verify any file path or
   engine fact in source** before building on it (upstream moves; our docs have been wrong).
2. Branch: root repo `phase<N>-<topic>` / `<topic>`; server sub-repos always `rsarmy` (skill `engine-change`).
3. Iterate locally where it's faster (`engine-local-boot`), then ship to the cluster (`rsarmy-deploy`).
   "Done" means running in the `rsarmy` cluster and verified, not "works on my machine".
4. Close out with `checkpoint`: verify, tick the roadmap, write the ADR, post the TUI card, check MTG, commit.

## Rule: a process done twice gets a skill
The second time you run a multi-step procedure, capture it as a skill (`make-skill`). If a skill turns out
wrong, fix it in the same session. Procedures that haven't run yet are written below as standards. They
become skills after their first real run, when the steps are known rather than guessed.

## Cluster safety (the user's MTG site shares this host)
- The `minikube` profile/context is the MTG site. Every command targets `-p rsarmy` / `--context rsarmy`.
- The project hook `.claude/hooks/guard-cluster.py` blocks minikube/kubectl/docker commands that could hit
  MTG. If it blocks something legitimate, fix the command (add the explicit target) rather than the hook. If
  the hook is genuinely wrong, update it **and** `.claude/hooks/test_guard_cluster.py` together.
- Anything outward-facing (Windows firewall, Tailscale settings, making a repo public) needs the user's OK
  first. Pushing to our private repos (`mvb0005/rsarmy`, `mvb0005/rsarmy-<repo>`) does not (see Commits).

## Shell scripts (`scripts/`)
- `#!/usr/bin/env bash` + `set -euo pipefail`; a usage comment at the top; `cd "$(dirname "$0")/.."`.
- **Idempotent:** safe to re-run; detect state instead of assuming it (see `up.sh`).
- **Never interactive** by default. Destructive modes require a flag and a confirmation, with `--yes` to skip it (`down.sh`).
- Anything that can switch kubectl's context restores it in an `EXIT` trap.
- Keep `kubectl`/`minikube` targets explicit inside scripts too (`k() { kubectl --context rsarmy -n rsarmy "$@"; }`).
- Check with `bash -n`, and run the script once before committing.

### Interactive shell pitfalls (the user's shell is zsh), all hit on 2026-11-14
- zsh doesn't word-split `$VAR`: `K="kubectl --context rsarmy"; $K get pods` fails. Use a function.
- Never pattern-kill (`pkill -f`, `kill $(pgrep -f …)`). It matches the shell running it, and other sessions' processes
  on this shared host. Run long processes as background tasks and stop them by task id, or by an exact recorded PID.
- When waiting on logs, match the exact success line *and* the failure signatures (`World ready|Error|EADDRINUSE`);
  loose words like `ready` match "please wait until … ready".
- Run long jobs (image builds, `up.sh`) in the background, log to the scratchpad, and print a final `exit $?` line to wait on.

## Config & containers
- The engine reads **only** `data/config/world.json`. Containers get config via env, and the entrypoint writes
  those env vars to a legacy `.env` file that the engine migrates into world.json. Add new knobs to
  `infra/k8s/base/engine.env` using the upstream names from `migrateFromLegacyEnv` (`src/util/WorldConfig.ts`).
- Engine pods: `enableServiceLinks: false`, the `wait-db` init container, and `imagePullPolicy: IfNotPresent` (no registry).
- Bake the packed cache into the image (never pack on pod start).
- Never expose the management port 8898 (`/setup` rewrites config) or the minikube API server/SSH beyond loopback.
- Secrets in `infra/` are dev-only and cluster-internal. Anything real goes in a secret that isn't committed.

## Measurement (every performance claim)
- **Quote server tick time at N players**: p50 / p95 / max ms over ≥ 5 min of steady state, from `World.cycleStats`,
  plus the per-phase breakdown when it's available. The tick budget is 600 ms.
- For bot work, quote **bot-process RSS and CPU as well as** server tick time. A cheap bot that slows the tick is not cheap.
- State the layout (spread vs clustered, e.g. "all in Lumbridge"), N, engine/content SHAs (`pins.lock`), cluster
  size, and date. Results go to `docs/bench/YYYY-MM-DD-<topic>.md` (with raw data alongside), plus a TUI card.
- Don't optimise or rewrite (incl. Rust ports) without a benchmark that shows where the time goes.

## Docs
- `DECISIONS.md` is append-only (date / decision / why / reverse). Surprises and wrong-doc findings count as entries.
- Fix wrong docs in place, surgically. The user edits CLAUDE.md too, so don't rewrite their sections.
- Numbers in docs and skills carry a date and are measured, never estimated without saying so.

## Commits
- Feature branch, imperative subject, a body that says why, and the attribution trailer the session provides.
- Commit at checkpoints, push the branch often (`git push -u origin <branch>`), and **merge into `main` as soon as it's
  ready**: tests pass and the feature has been sanity-checked for real (e.g. deployed and verified). Fast-forward when possible,
  push `main`, delete the merged branch. Never force-push `main`. Don't sweep the user's in-progress files into your
  commits without asking (check `git status`).
- Server sub-repo commits are prefixed `rsarmy:`, and their heads are recorded in `pins.lock` (`<repo>_rsarmy=<sha>`).

## Standards for procedures not yet run (turn into skills after the first real run)
### Consuming upstream (LostCity `274`)
Upstream is a **source of useful changes, not a target**. Never shape our code to be upstreamable, and don't
avoid renames or restructuring to keep merges easy. Pull upstream in when it's worth it:
1. Review: `git -C server/<repo> fetch origin 274 && git -C server/<repo> log --oneline rsarmy..origin/274`.
2. Take it all with `git merge origin/274` on `rsarmy`, or pick pieces with `git cherry-pick <sha>`. **Merge, don't
   rebase**: our branch diverges on purpose, and a merge resolves each conflict once and keeps pushed history intact.
3. Conflicts where we diverged deliberately: ours wins. Note significant upstream changes we skipped in DECISIONS.md.
4. Update `pins.lock` (`<repo>=` the upstream SHA merged up to; `<repo>_rsarmy=` our new head), run
   `engine-local-boot`, `rsarmy-deploy`, and push the mirror. Never use `server/start.sh`'s "Update Source".
### Adding a world
Raise `replicas` in `infra/k8s/overlays/dev`. The ordinal maps to `NODE_ID=10+N` (entrypoint). In-cluster bots need nothing
more (`world-N.world.rsarmy.svc`). For MBP reachability, add a per-world NodePort Service and a `PORT_MAP` entry in
`up.sh`, which means a cluster recreate (`rsarmy-recreate`). Check the per-world CPU budget in `docs/K8S.md` first.
### Tick benchmark (phase 1)
Follow "Measurement" above. The harness doesn't exist yet. When it does, its first run defines the `bench-tick` skill.
### Rust bots (phase 2+)
`bots/` cargo workspace. Golden-packet tests against recorded webclient sessions come before any live test. Shared
target dir per `~/.cargo/config.toml`. Bots only ever connect to our own cluster's worlds.
