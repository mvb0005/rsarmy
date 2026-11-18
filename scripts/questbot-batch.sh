#!/usr/bin/env bash
# Run one quest on many existing accounts in parallel and summarize outcomes.
# Usage:
#   scripts/questbot-batch.sh --quest vampire --users qernest1,qernest2 [--pass rsarmy-rc --port 43594 --web-port 8888 --jobs 2]
# Notes:
# - Uses existing accounts only; it does not create throwaway users.
# - Cheats/teleport are intentionally unsupported here so main-world runs stay realistic.
set -euo pipefail
cd "$(dirname "$0")/.."

QUEST=""
USERS=""
PORT=43594
WEB_PORT=8888
JOBS=2
PASS="rsarmy-rc"
STAGGER_MS=1200
RETRIES=2
TIMEOUT_SECS=1200
OUTDIR=".tui/questbot-batch"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --quest) QUEST="${2:-}"; shift 2 ;;
        --users) USERS="${2:-}"; shift 2 ;;
        --port) PORT="${2:-}"; shift 2 ;;
        --web-port) WEB_PORT="${2:-}"; shift 2 ;;
        --jobs) JOBS="${2:-}"; shift 2 ;;
        --pass) PASS="${2:-}"; shift 2 ;;
        --stagger-ms) STAGGER_MS="${2:-}"; shift 2 ;;
        --retries) RETRIES="${2:-}"; shift 2 ;;
        --timeout-secs) TIMEOUT_SECS="${2:-}"; shift 2 ;;
        --outdir) OUTDIR="${2:-}"; shift 2 ;;
        *)
            echo "unknown arg: $1" >&2
            exit 2
            ;;
    esac
done

if [[ -z "$QUEST" || -z "$USERS" ]]; then
    echo "usage: scripts/questbot-batch.sh --quest <id> --users <u1,u2,...> [--pass rsarmy-rc --port 43594 --web-port 8888 --jobs 2 --stagger-ms 1200 --retries 2 --timeout-secs 1200]" >&2
    exit 2
fi

mkdir -p "$OUTDIR"
RUN_ID="$(date +%Y%m%d-%H%M%S)-$QUEST"
RUN_DIR="$OUTDIR/$RUN_ID"
mkdir -p "$RUN_DIR"

BIN="bots/target/release/questbot"
cargo build --release -q --manifest-path bots/Cargo.toml -p swarm --bin questbot

IFS=',' read -r -a USER_ARR <<< "$USERS"
printf "%s\n" "${USER_ARR[@]}" | sed '/^$/d' > "$RUN_DIR/users.txt"

echo "run_id=$RUN_ID quest=$QUEST users=$(wc -l < "$RUN_DIR/users.txt") port=$PORT web_port=$WEB_PORT jobs=$JOBS"

worker() {
    local user="$1"
    local log="$RUN_DIR/$user.log"
    local started ended attempt out
    started="$(date -Is)"
    : >"$log"
    echo "[$started] START user=$user quest=$QUEST retries=$RETRIES" >>"$log"
    for attempt in $(seq 0 "$RETRIES"); do
        [[ $attempt -gt 0 ]] && echo "[$(date -Is)] RETRY user=$user attempt=$attempt" >>"$log"
        out="$(timeout --signal=INT "$TIMEOUT_SECS" "$BIN" --port "$PORT" --web-port "$WEB_PORT" --user "$user" --pass "$PASS" --quest "$QUEST" 2>&1 || true)"
        [[ -n "$out" ]] && printf "%s\n" "$out" >>"$log"
        if grep -Eq "Connection reset by peer|bad HTTP response|read seed" <<<"$out"; then
            if [[ $attempt -lt $RETRIES ]]; then sleep 3; continue; fi
        fi
        break
    done
    ended="$(date -Is)"
    echo "[$ended] EXIT user=$user rc=0" >>"$log"
}

export -f worker
export QUEST PORT WEB_PORT PASS RETRIES TIMEOUT_SECS BIN RUN_DIR

pids=()
while IFS= read -r user; do
    [[ -z "$user" ]] && continue
    while [[ ${#pids[@]} -ge $JOBS ]]; do
        wait -n || true
        next=()
        for p in "${pids[@]}"; do
            kill -0 "$p" 2>/dev/null && next+=("$p")
        done
        pids=("${next[@]}")
    done
    bash -lc 'worker "$@"' _ "$user" &
    pids+=("$!")
    sleep "$(python3 - <<PY
print(${STAGGER_MS}/1000)
PY
)"
done < "$RUN_DIR/users.txt"

for p in "${pids[@]}"; do wait "$p" || true; done

ok=0
stuck=0
fail=0
for u in "${USER_ARR[@]}"; do
    log="$RUN_DIR/$u.log"
    if [[ ! -f "$log" ]]; then
        fail=$((fail + 1))
        echo "$u: missing log"
        continue
    fi
    if grep -q " COMPLETE (" "$log"; then
        ok=$((ok + 1))
        line="$(grep " COMPLETE (" "$log" | tail -1)"
        echo "$u: complete | $line"
    elif grep -q " STUCK at stage " "$log"; then
        stuck=$((stuck + 1))
        line="$(grep " STUCK at stage " "$log" | tail -1)"
        echo "$u: stuck | $line"
    else
        fail=$((fail + 1))
        line="$(grep -E "Error:|action failed:|EXIT user=.* rc=" "$log" | tail -1 || true)"
        echo "$u: failed | ${line:-no terminal status found}"
    fi
done

echo "summary: complete=$ok stuck=$stuck failed=$fail run_dir=$RUN_DIR"
