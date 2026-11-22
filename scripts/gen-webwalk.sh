#!/usr/bin/env bash
# Web walking map data from the engine's own collision (bots/tools/gen-webwalk.mts):
#   bots/data/webwalk/{collision.bin,doors.json,meta.json}   (gitignored; stamped with the engine/content SHAs)
#   bots/crates/swarm/tests/data/webwalk-golden.json          (committed: golden tests for the Rust pathfinder port)
#   bots/data/danger-npcs.json                                (committed: npc threats, attack reach and walls, from content alone)
# Re-run after any content/map change (the bots warn at load when the stamp doesn't match server/content HEAD).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"   # absolute: in a git worktree server/ is a symlink
source ~/.nvm/nvm.sh >/dev/null && nvm use 24 >/dev/null
cd server/engine   # engine modules read data/pack relative to cwd
node_modules/.bin/tsx "$ROOT"/bots/tools/gen-webwalk.mts
# what each npc can do (level, max hit, too-strong skip, attack reach, wall): the danger layer and the gatherers' flee
cd "$ROOT" && python3 bots/tools/gen-danger-npcs.py
