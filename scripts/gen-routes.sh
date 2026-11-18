#!/usr/bin/env bash
# Precompute bot walking routes with the engine's collision map + PathFinder → bots/data/routes.json
#   scripts/gen-routes.sh        all routes (+ maze random-event solutions)
#   scripts/gen-routes.sh maze   only the maze solutions
#   scripts/gen-routes.sh queue  only the altar queue tiles (Air, then Body)
#   scripts/gen-routes.sh fleet  only the fleet routes (bots/data/fleet-routes-def.json → fleet-routes.json)
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"   # absolute: in a git worktree server/ is a symlink, and ../../bots from server/engine would resolve into the main checkout
source ~/.nvm/nvm.sh >/dev/null && nvm use 24 >/dev/null
cd server/engine   # engine modules read data/pack relative to cwd
if [[ "${1:-}" == maze ]]; then exec node_modules/.bin/tsx "$ROOT"/bots/tools/gen-maze.mts; fi
if [[ "${1:-}" == fleet ]]; then   # → bots/data/fleet-routes.json, then the desk lines + boats (_lines, _boats) into it
  # gen-routes exits 1 when any route FAILs (a few always do); under set -e that skipped gen-lines and shipped a
  # fleet-routes.json without _lines/_boats (2026-11-17). Run both, then report gen-routes' status.
  rc=0; ROUTE_SET=fleet node_modules/.bin/tsx "$ROOT"/bots/tools/gen-routes.mts || rc=$?
  node_modules/.bin/tsx "$ROOT"/bots/tools/gen-lines.mts
  exit $rc
fi
if [[ "${1:-}" == queue ]]; then node_modules/.bin/tsx "$ROOT"/bots/tools/gen-altar-queue.mts; ALTAR_SITE=body exec node_modules/.bin/tsx "$ROOT"/bots/tools/gen-altar-queue.mts; fi
node_modules/.bin/tsx "$ROOT"/bots/tools/gen-routes.mts
node_modules/.bin/tsx "$ROOT"/bots/tools/gen-maze.mts   # gen-routes rewrites routes.json; re-add the maze routes
node_modules/.bin/tsx "$ROOT"/bots/tools/gen-altar-queue.mts
ALTAR_SITE=body exec node_modules/.bin/tsx "$ROOT"/bots/tools/gen-altar-queue.mts   # docs/BODY.md
