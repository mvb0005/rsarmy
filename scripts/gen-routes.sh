#!/usr/bin/env bash
# Precompute bot walking routes with the engine's collision map + PathFinder → bots/data/routes.json
set -euo pipefail
cd "$(dirname "$0")/.."
source ~/.nvm/nvm.sh >/dev/null && nvm use 24 >/dev/null
cd server/engine   # engine modules read data/pack relative to cwd
exec node_modules/.bin/tsx ../../bots/tools/gen-routes.mts
