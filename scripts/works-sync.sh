#!/usr/bin/env bash
# Run `works.py sync` on a timer (flock so runs never overlap). It runs in the cluster as the CronJob works-sync
# (infra/k8s/ops/cronjobs.yaml, docs/K8S.md "Ops jobs"; one run now: scripts/ops.sh run works-sync). On the host it
# still works by hand for dev.
# Posts stage crossings to the live Muster Board; run `bots/tools/works.py sync --dry-run` first.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p "$HOME/.local/state/rsarmy"
echo "--- $(date -u +%FT%TZ)"
exec /usr/bin/flock -n "$HOME/.local/state/rsarmy/works-sync.lock" python3 bots/tools/works.py sync
