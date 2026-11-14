#!/usr/bin/env bash
# Regenerate the Rust opcode/size tables from the engine source (run after every upstream merge).
set -euo pipefail
cd "$(dirname "$0")/.."
source ~/.nvm/nvm.sh >/dev/null && nvm use 24 >/dev/null
exec server/engine/node_modules/.bin/tsx bots/tools/gen-protocol.mts
