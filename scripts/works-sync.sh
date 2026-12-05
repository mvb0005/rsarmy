#!/usr/bin/env bash
# Run `works.py sync`, then `requirements.py --push`, on a timer (flock so runs never overlap). It runs in the cluster as the CronJob works-sync
# (infra/k8s/ops/cronjobs.yaml, docs/K8S.md "Ops jobs"; one run now: scripts/ops.sh run works-sync). On the host it
# still works by hand for dev.
# Posts stage crossings to the live Muster Board; run `bots/tools/works.py sync --dry-run` first.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p "$HOME/.local/state/rsarmy"
echo "--- $(date -u +%FT%TZ)"
rc=0
/usr/bin/flock -n "$HOME/.local/state/rsarmy/works-sync.lock" python3 bots/tools/works.py sync || rc=$?
# then the Season 1 requirements tracker (docs/factions/REQUIREMENTS.md): the JSON to the site (live/requirements.json),
# the summary line to the log. It never fails the sync. In the pod the build rows' git facts come from the committed
# snapshot (bots/data/requirements-builds.json; no server/ checkout there).
python3 bots/tools/requirements.py --push | tail -2 || echo "requirements: failed" >&2
exit "$rc"
