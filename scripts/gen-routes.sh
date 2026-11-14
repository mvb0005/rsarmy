#!/usr/bin/env bash
# Precompute bot walking routes with the engine's collision map + PathFinder → bots/data/routes.json
#   scripts/gen-routes.sh        all routes (+ maze random-event solutions)
#   scripts/gen-routes.sh maze   only the maze solutions
set -euo pipefail
cd "$(dirname "$0")/.."
source ~/.nvm/nvm.sh >/dev/null && nvm use 24 >/dev/null
cd server/engine   # engine modules read data/pack relative to cwd
if [[ "${1:-}" == maze ]]; then exec node_modules/.bin/tsx ../../bots/tools/gen-maze.mts; fi
node_modules/.bin/tsx ../../bots/tools/gen-routes.mts
exec node_modules/.bin/tsx ../../bots/tools/gen-maze.mts   # gen-routes rewrites routes.json; re-add the maze routes
