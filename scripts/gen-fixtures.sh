#!/usr/bin/env bash
# Regenerate rs-proto golden fixtures from the engine's own Isaac/Packet/RSA code (the oracle).
set -euo pipefail
cd "$(dirname "$0")/.."
source ~/.nvm/nvm.sh >/dev/null && nvm use 24 >/dev/null
cd server/engine   # engine modules expect cwd = engine (they read data/config/*)
exec node_modules/.bin/tsx ../../bots/tools/gen-fixtures.mts
