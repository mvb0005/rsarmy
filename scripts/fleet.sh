#!/usr/bin/env bash
# The curriculum fleet (docs/CURRICULUM.md, bots/crates/swarm/src/fleet.rs). Our own rsarmy world only.
#   scripts/fleet.sh start        build if needed, run detached (pid .tui/fleet.pid, log .tui/fleet.log)
#   scripts/fleet.sh stop         graceful: every bot logs out (SIGTERM), then the process exits
#   scripts/fleet.sh status       desk stock, jobs, per-bot state
#   scripts/fleet.sh size N [G]   grow to N members (G gatherers); written to .tui/fleet-control.json
# Runtime files live in the MAIN checkout's .tui (shared with the TUI), even when run from a worktree.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
MAIN="$(cd "$(dirname "$(git rev-parse --git-common-dir)")" && pwd)"
TUI="$MAIN/.tui"; mkdir -p "$TUI"
PID="$TUI/fleet.pid"; LOG="$TUI/fleet.log"; CTL="$TUI/fleet-control.json"
running() { [[ -f "$PID" ]] && kill -0 "$(cat "$PID")" 2>/dev/null; }
case "${1:-status}" in
  start)
    running && { echo "already running (pid $(cat "$PID"))"; exit 0; }
    (cd bots && cargo build --release --bin fleet)
    [[ -f "$CTL" ]] || echo '{"size": 5, "gatherers": 2}' > "$CTL"
    RSARMY_TUI="$TUI" nohup "$ROOT/bots/target/release/fleet" >> "$LOG" 2>&1 &
    echo $! > "$PID"; echo "fleet started (pid $!), log $LOG" ;;
  stop)
    running || { echo "not running"; exit 0; }
    kill "$(cat "$PID")"
    for _ in $(seq 30); do running || break; sleep 1; done
    running && echo "still running after 30 s" || echo "stopped" ;;
  size)
    python3 - "$CTL" "${2:?size}" "${3:-}" <<'EOF'
import json, sys
p, n, g = sys.argv[1], int(sys.argv[2]), sys.argv[3]
try: c = json.load(open(p))
except Exception: c = {}
c['size'] = n
if g: c['gatherers'] = int(g)
json.dump(c, open(p, 'w'))
print(c)
EOF
    ;;
  status)
    running && echo "running (pid $(cat "$PID"))" || echo "not running"
    python3 - "$TUI/fleet.json" <<'EOF'
import json, sys
j = json.load(open(sys.argv[1]))
print(f"online {j['online']}/{j['members']}  doric_done {j['doric_done']}  kits {j['qm']['kits_given']}  stock {j['qm']['stock']}  queue {len(j['qm']['queue'])}")
print('jobs', j['jobs']); print('sites', j['sites'])
for b in j['bots']:
    print(f"  {b['name']:12} {b['job']:13} lv wc/fi/mi {b['levels']}  {b['state'][:44]:44} {b['last_error'][:60]}")
EOF
    ;;
  *) sed -n '2,7p' "$0"; exit 1 ;;
esac
