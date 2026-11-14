#!/usr/bin/env bash
# Per-tick timing summary from a world pod's management port (engine TickRing, GET /rsarmy/ticks).
#   scripts/ticks.sh [ticks=100] [pod=world-0] [raw]
# 8898 is cluster-internal on purpose (/setup there rewrites config), and the image has no curl, so this execs node.
set -euo pipefail
N="${1:-100}"; POD="${2:-world-0}"; RAW="${3:-}"
q="n=$N"; [[ "$RAW" == raw ]] && q="$q&raw=1"
kubectl --context rsarmy -n rsarmy exec "$POD" -c world -- node -e \
  "fetch('http://127.0.0.1:8898/rsarmy/ticks?$q').then(r => r.text()).then(t => process.stdout.write(t + '\n')).catch(e => { console.error(e.message); process.exit(1); })"
