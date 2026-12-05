---
name: engine-change
description: The workflow for changing the LostCity server itself, meaning Engine-TS TypeScript (server/engine), RuneScript content/configs/maps (server/content), or the browser client (server/webclient). Covers branching inside the upstream sub-repos, verifying engine facts in source, testing, committing there, updating pins.lock, and shipping to the cluster. Use it whenever a task edits anything under server/, e.g. adding an admin hook, a metric, an in-engine bot agent, changing XP rates or spawns, or patching a packet handler, even if the user just says "make the server do X".
---

# Changing engine / content / webclient

`server/` holds **independent upstream git repos** (LostCityRS Engine-TS, Content, Client-TS @ branch `274`). The
root repo ignores `server/**`, so changes there are tracked only by those sub-repos.

## 1. Branches: `release` is live, `rsarmy` is integration, features have their own (user, 2026-11-28)
"I don't want all of our changes to go live just yet because the bots haven't earned them."

| branch | what | where it's checked out |
|---|---|---|
| `release` | **what world-0 runs**: fixes, plus features whose Work is Unlocked | the main checkouts `server/{engine,content,webclient}`. `scripts/up.sh` refuses any other branch, and `gen-webwalk.sh` reads it, so the bots' map is the live map |
| `rsarmy` | integration: everything finished, earned or not; test worlds build from it | `wt/<repo>-rsarmy` |
| `<feature>` (blast-furnace, farming, ...) | one Season feature | `wt/<repo>-<feature>` |

- **A fix** (anything every world should have): branch from `release`, commit, merge into `release`, then merge `release`
  into `rsarmy`, so `release` never holds what `rsarmy` lacks.
- **A feature** stays on its own branch and merges into `rsarmy` when it passes its test-world exit. It merges into
  `release` only when its Work is **Unlocked**: toll paid (works.py) and the user's OK. That merge plus `/rsarmy-deploy`
  is the unlock. Never merge `rsarmy` itself into `release`, because it would ship every unearned feature.
- **Commits made straight on `rsarmy`** before 2026-11-28 (teleport tablets, Tele Other, the later-cache proof imports)
  are unreleased. Promote them with `git cherry-pick` onto `release` when earned.
```bash
git -C server/engine branch --show-current                                  # release (main checkout)
git -C server/content worktree add ../../wt/content-<topic> -b <topic> release  # a fix
git -C server/content worktree add ../../wt/content-<f> -b <f> rsarmy          # a feature (off integration)
```
Never commit to the upstream `274` branch, and never `git pull` in these repos. Taking upstream changes is a deliberate
merge/cherry-pick (docs/DEVELOPMENT.md, "Consuming upstream").

## 2. Verify before relying on docs
Upstream moves fast, and our docs have been wrong before. CLAUDE.md once claimed env vars override world.json;
they don't. Before building on a path, function, or config key, `grep` for it in source and cite `file:line` in your
reasoning. If a doc is wrong, fix the doc in the same change.

Prefer the smallest level that works (docs/ARCHITECTURE.md §1): content (RuneScript) first, engine TS second.

## 3. Test locally, fast
- Content or engine logic: `/engine-local-boot`. For content with live reload on, edits re-pack automatically.
- Type check engine edits: `cd server/engine && npx tsc --noEmit` (Node 24 via nvm). Baseline on clean upstream
  5522cd0c (2026-11-14): **0 errors, ~5 s**, so any error is yours.
- Lint the touched files: `npx eslint --no-warn-ignored <files>` (clean on upstream; ~1.3 s per file; upstream's lint-staged runs it on commit too).
- Anything perf-related needs a number: tick ms at N players (see docs/DEVELOPMENT.md, "Measurement").

## 4. Commit in the sub-repo
```bash
git -C server/engine add <paths> && git -C server/engine commit -m "rsarmy: <what>"   # explicit paths: -p/-i are interactive and unsupported here
```
Include the attribution trailer the session specifies. Design for our needs only. Don't contort a change to
keep it upstreamable or merge-friendly; restructure upstream code freely when that's the better design.

## 5. Record the pin
`pins.lock` keeps the upstream SHAs we're based on (`engine=`, used by `PIN=1 scripts/bootstrap.sh`) **and** our
branch heads, as `<repo>_release=<sha>` (live) and `<repo>_rsarmy=<sha>` (integration) lines (bootstrap ignores unknown keys):
```bash
sha=$(git -C server/engine rev-parse HEAD)
grep -q '^engine_rsarmy=' pins.lock && sed -i "s/^engine_rsarmy=.*/engine_rsarmy=$sha/" pins.lock || echo "engine_rsarmy=$sha" >> pins.lock
```
Then commit `pins.lock` in the root repo, so root-repo history says which server code each infra state ran.

**Push to the private mirror** (plain private repo, not a GitHub fork). On first use, create it:
```bash
gh repo view mvb0005/rsarmy-engine >/dev/null 2>&1 || gh repo create mvb0005/rsarmy-engine --private --description "rsarmy divergent copy of LostCity Engine-TS"
git -C server/engine remote get-url mine >/dev/null 2>&1 || git -C server/engine remote add mine https://github.com/mvb0005/rsarmy-engine.git
git -C server/engine push -u mine rsarmy release
```
(same for `content`, `webclient`). `origin` stays the upstream LostCity repo for fetching only.

## 6. Ship it
The image bakes the code and the packed cache of the **`release`** checkout, so a change ships only once it is on
`release`: run `/rsarmy-deploy` (full build), then `/checkpoint`. Test a feature on its `tw-<feature>` world
(`scripts/testworld.sh image <f> wt/content-<f>`), never on world-0. After content reaches `release`, regenerate the
bots' map (`scripts/gen-webwalk.sh`, skill `webwalk`) in the same deploy window.
- **A world restart logs out the whole bot army** (~12 min to relog; the crafter logs in last). The keeper only
  covers the army's own container restarts. Batch engine changes, and say so before deploying.
- **Content that changes the map, locs, doors or transports** also needs the web-walking data regenerated
  (`scripts/gen-webwalk.sh`, webwalk skill). The swarm image bakes `bots/data/webwalk/`, so then rebuild and deploy
  the army too: `scripts/swarm.sh image && scripts/swarm.sh deploy` (and `SWARM=swarm-rc`).
