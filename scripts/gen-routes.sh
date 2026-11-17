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
if [[ "${1:-}" == fleet ]]; then   # → bots/data/fleet-routes.json, then the desk lines (_lines) into it
  ROUTE_SET=fleet node_modules/.bin/tsx "$ROOT"/bots/tools/gen-routes.mts
  exec node_modules/.bin/tsx "$ROOT"/bots/tools/gen-lines.mts
fi
if [[ "${1:-}" == queue ]]; then node_modules/.bin/tsx "$ROOT"/bots/tools/gen-altar-queue.mts; ALTAR_SITE=body exec node_modules/.bin/tsx "$ROOT"/bots/tools/gen-altar-queue.mts; fi
node_modules/.bin/tsx "$ROOT"/bots/tools/gen-routes.mts
node_modules/.bin/tsx "$ROOT"/bots/tools/gen-maze.mts   # gen-routes rewrites routes.json; re-add the maze routes
node_modules/.bin/tsx "$ROOT"/bots/tools/gen-altar-queue.mts
ALTAR_SITE=body exec node_modules/.bin/tsx "$ROOT"/bots/tools/gen-altar-queue.mts   # docs/BODY.md
