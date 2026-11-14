#!/usr/bin/env bash
# Tick time vs N bots on world-0 (ROADMAP phase 1). For each N: log in N rsbots (idle, clustered at the
# Tutorial Island arrival point), wait for steady state, sample the engine TickRing over a window, save raw JSON.
#   scripts/bench-tick.sh "0 100 500" [window_s=120] [prefix=bench]
# Writes docs/bench/raw/<date>-tick-N<N>.json. Bots only ever target our own cluster (127.0.0.1 = minikube --ports).
set -euo pipefail
cd "$(dirname "$0")/.."
NS="${1:-0 100}"; WINDOW="${2:-120}"; PREFIX="${3:-bench}"
STAGGER_MS="${STAGGER_MS:-300}"   # 100 ms overran the login server (sync bcrypt per registration → 10 s timeouts → stuck sessions)
BIN=bots/target/release/rsbot
cargo build --release -q --manifest-path bots/Cargo.toml -p swarm
day=$(date -u +%F)
for N in $NS; do
    out="docs/bench/raw/$day-tick-N$N.json"
    pid=""
    login_s=$(( N * STAGGER_MS / 1000 + 20 ))
    if [[ $N -gt 0 ]]; then
        $BIN --user "$PREFIX" --count "$N" --start 1 --stagger-ms $STAGGER_MS --secs $(( login_s + WINDOW + 30 )) \
            > "/tmp/rsarmy-bench-N$N.json" 2> "/tmp/rsarmy-bench-N$N.log" &
        pid=$!
    fi
    echo "[bench] N=$N: waiting ${login_s}s for logins + steady state"
    sleep "$login_s"
    sleep "$WINDOW"
    ticks=$(( WINDOW * 1000 / 600 ))
    scripts/ticks.sh "$ticks" > "$out"
    python3 -c "import json,sys; d=json.load(open('$out')); c=d['cycle_ms_precise']; print(f\"[bench] N=$N players(p50)={d['players']['p50']} cycle mean={c['mean']} p50={c['p50']} p95={c['p95']} p99={c['p99']} max={c['max']} over_budget={d['over_budget_ticks']}\")"
    [[ -n "$pid" ]] && wait "$pid" || true
done
