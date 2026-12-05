#!/usr/bin/env bash
# Run the house stewards on a timer, the way works-sync runs (flock so runs never overlap): plan every house, write the
# control keys (reserve, deliver, steward) and the records, then post the new events on the Muster Board.
# It runs in the cluster as the CronJob steward (infra/k8s/ops/cronjobs.yaml, :07 past each ten) as a DRY RUN; going
# live is `args: [--apply]` there, once toll-plumbing (the deliver "to" field, the reserve key) is deployed and
# `bots/tools/steward.py plan` reads right. One run now: scripts/ops.sh run steward [--apply].
# Without --apply it is a dry run (prints the plan, the control keys and the posts; writes nothing).
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p "$HOME/.local/state/rsarmy"
echo "--- $(date -u +%FT%TZ) $*"
exec /usr/bin/flock -n "$HOME/.local/state/rsarmy/steward.lock" sh -c 'python3 bots/tools/steward.py run "$@" && python3 bots/tools/steward.py post "$@"' steward "$@"
