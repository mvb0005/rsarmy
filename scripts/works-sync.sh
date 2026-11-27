#!/usr/bin/env bash
# Run `works.py sync` on a timer, the way the Muster Board poster runs (host crontab, flock so runs never overlap).
# Install (the orchestrator, once):
#   */10 * * * * cd /home/mvb/rsarmy && PATH=/usr/local/bin:/usr/bin:/bin:/home/mvb/.local/bin scripts/works-sync.sh >> /home/mvb/.local/state/rsarmy/works-sync.log 2>&1
# Posts stage crossings to the live Muster Board; run `bots/tools/works.py sync --dry-run` first.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p "$HOME/.local/state/rsarmy"
echo "--- $(date -u +%FT%TZ)"
exec /usr/bin/flock -n "$HOME/.local/state/rsarmy/works-sync.lock" python3 bots/tools/works.py sync
