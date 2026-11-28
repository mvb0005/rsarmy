#!/usr/bin/env bash
# Run the house stewards on a timer, the way works-sync runs (host crontab, flock so runs never overlap): plan every
# house, write the control keys (reserve, deliver, steward) and the records, then post the new events on the Muster Board.
# NOT INSTALLED (the "suspended" state): the orchestrator installs it once toll-plumbing (the deliver "to" field, the
# reserve key) is deployed and `bots/tools/steward.py plan` reads right. Offset from works-sync by 5 minutes:
#   5-59/10 * * * * cd /home/mvb/rsarmy && PATH=/usr/local/bin:/usr/bin:/bin:/home/mvb/.local/bin scripts/steward-run.sh --apply >> /home/mvb/.local/state/rsarmy/steward.log 2>&1
# Without --apply it is a dry run (prints the plan, the control keys and the posts; writes nothing).
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p "$HOME/.local/state/rsarmy"
echo "--- $(date -u +%FT%TZ) $*"
exec /usr/bin/flock -n "$HOME/.local/state/rsarmy/steward.lock" sh -c 'python3 bots/tools/steward.py run "$@" && python3 bots/tools/steward.py post "$@"' steward "$@"
