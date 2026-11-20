#!/usr/bin/env bash
# Run the RC army detached from any terminal / Claude session, with auto-restart.
#   scripts/rcarmy.sh start [runners=45]   build if needed, start under nohup (restarts on exit unless stopped)
#   scripts/rcarmy.sh reload               hot reload: rebuild, then re-exec in place keeping every bot logged in
#   scripts/rcarmy.sh stop                 graceful: every bot clicks logout (control file), then the process exits
#   scripts/rcarmy.sh status               pid + the last summary line + main account numbers
#   scripts/rcarmy.sh log                  follow the log
# State: .tui/rcarmy.pid (supervisor pid), .tui/rcarmy.log, .tui/rcarmy.json (status), .tui/rcarmy-control.json.
# Only ever targets our own rsarmy world on 127.0.0.1 (minikube --ports).
set -euo pipefail
cd "$(dirname "$0")/.."
T=.tui; mkdir -p "$T"
PIDF=$T/rcarmy.pid; LOG=$T/rcarmy.log; CTL=$T/rcarmy-control.json
BIN=bots/target/release/rcarmy

alive() { [[ -f $PIDF ]] && kill -0 "$(cat "$PIDF")" 2>/dev/null; }

set_ctl() { # set_ctl key json-value
    python3 - "$CTL" "$1" "$2" <<'EOF'
import json, os, sys
p, k, v = sys.argv[1], sys.argv[2], json.loads(sys.argv[3])
d = {}
if os.path.exists(p):
    try: d = json.load(open(p))
    except Exception: d = {}
if v is None: d.pop(k, None)
else: d[k] = v
tmp = p + ".tmp"; json.dump(d, open(tmp, "w"), indent=2); os.replace(tmp, p)
EOF
}

case "${1:-status}" in
  start)
    if alive; then echo "already running (supervisor pid $(cat "$PIDF"))"; exit 0; fi
    # the army moved into the cluster (scripts/swarm.sh): a second army here would log every account in twice
    if [[ "$(kubectl --context rsarmy -n rsarmy get sts swarm -o jsonpath='{.spec.replicas}' 2>/dev/null)" =~ ^[1-9] ]]; then
      echo "the swarm pod runs the army (scripts/swarm.sh status); not starting a host army" >&2; exit 1
    fi
    cargo build --release -q --manifest-path bots/Cargo.toml -p swarm --bin rcarmy
    set_ctl shutdown null
    RUNNERS="${2:-45}"
    nohup bash -c '
        while true; do
            "$0" --runners "$1" >> "$2" 2>&1 || true
            python3 -c "import json,sys; sys.exit(0 if json.load(open(\"$3\")).get(\"shutdown\") else 1)" 2>/dev/null && break
            echo "[rcarmy.sh] army exited; restarting in 5 s" >> "$2"; sleep 5
        done' "$BIN" "$RUNNERS" "$LOG" "$CTL" > /dev/null 2>&1 &
    echo $! > "$PIDF"
    echo "started: supervisor pid $!, $RUNNERS runners, log $LOG"
    ;;
  reload)
    alive || { echo "not running (use start)"; exit 1; }
    cargo build --release -q --manifest-path bots/Cargo.toml -p swarm --bin rcarmy
    start=$(wc -l < "$LOG")
    set_ctl reload true
    # done when the new process logs that it resumed (sessions hand over at their next quiet moment, <= 15 s), or the
    # old one refused it. Only lines after our request count: an old REFUSED line was once read as this reload's result.
    verdict=""
    for _ in $(seq 1 170); do
      verdict=$(tail -n +"$((start + 1))" "$LOG" | grep -a -m1 -E "hot reload: resumed|hot reload REFUSED" || true)
      [[ -n "$verdict" ]] && break; sleep 1
    done
    if [[ "$verdict" == *resumed* ]]; then echo "$verdict"; exit 0; fi
    if [[ -n "$verdict" ]]; then echo "$verdict" | cut -c1-300; echo "RELOAD REFUSED: still running the old binary" >&2; exit 2; fi
    echo "RELOAD NOT CONFIRMED after 170 s (is the army frozen? scripts/rcarmy-health.py)" >&2; exit 3
    ;;
  stop)
    if ! alive; then echo "not running"; rm -f "$PIDF"; exit 0; fi
    set_ctl shutdown true
    pid=$(cat "$PIDF")
    for _ in $(seq 30); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
    if kill -0 "$pid" 2>/dev/null; then echo "supervisor $pid still running after 30 s; leaving it (check $LOG)"; exit 1; fi
    rm -f "$PIDF"; echo "stopped (all bots logged out)"
    ;;
  status)
    if alive; then echo "running: supervisor pid $(cat "$PIDF")"; else echo "not running"; fi
    grep "XPH" "$LOG" 2>/dev/null | tail -1 || true
    [[ -f $T/rcarmy.json ]] && python3 -c "
import json; d=json.load(open('$T/rcarmy.json')); m=d['main']
print(f\"main {m['name']}: RC {m['level']}, xp {m['xp']}, air runes {m['runes']}, xp/h 10m {m['xph_10m']:.0f} / 60m {m['xph_60m']:.0f}; online {sum(b['online'] for b in d['bots'])}/{len(d['bots'])}\")"
    ;;
  log) exec tail -F "$LOG" ;;
  *) sed -n '2,7p' "$0"; exit 2 ;;
esac
