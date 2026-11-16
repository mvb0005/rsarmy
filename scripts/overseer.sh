#!/usr/bin/env bash
# The always-on overseer agent for the bot army (overseer/agent/overseerd.py).
#   scripts/overseer.sh start | stop | status       run the daemon in the background (log: .tui/overseer/daemon.log)
#   scripts/overseer.sh send "<message>"            message the agent (wakes it)
#   scripts/overseer.sh approvals                   pending approval requests
#   scripts/overseer.sh approve <id> ["note"]       approve a request (resumes the agent's session)
#   scripts/overseer.sh deny <id> ["reason"]        deny it (the agent is told)
#   scripts/overseer.sh runs [n] | events [n]       recent runs / inbox events
#   scripts/overseer.sh tail                        follow the run log
# Used by the agent itself during a run:
#   scripts/overseer.sh followup <minutes> "<what>" wake me later
#   scripts/overseer.sh ask "<action and why>"      request approval, then end the run
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$ROOT/.tui/overseer"; DB="$ROOT/.tui/overseer.db"; PIDF="$DIR/daemon.pid"
mkdir -p "$DIR"
py() { python3 - "$DB" "$@"; }
running() { [[ -f "$PIDF" ]] && kill -0 "$(cat "$PIDF")" 2>/dev/null; }
cmd="${1:-status}"; shift || true
case "$cmd" in
  start)
    if running; then echo "already running (pid $(cat "$PIDF"))"; exit 0; fi
    nohup python3 "$ROOT/overseer/agent/overseerd.py" >>"$DIR/daemon.log" 2>&1 &
    echo $! >"$PIDF"; sleep 1; running && echo "overseer started (pid $(cat "$PIDF"))" ;;
  stop)
    if running; then kill "$(cat "$PIDF")"; rm -f "$PIDF"; echo "overseer stopped"; else echo "not running"; fi ;;
  status)
    if running; then echo "running (pid $(cat "$PIDF"))"; else echo "not running"; fi
    [[ -f "$DB" ]] && py <<'EOF'
import sqlite3, sys, time
c = sqlite3.connect(sys.argv[1])
p = c.execute("SELECT count(*) FROM events WHERE status='pending'").fetchone()[0]
a = c.execute("SELECT count(*) FROM approvals WHERE status='pending'").fetchone()[0]
r = c.execute("SELECT id, ended, ok, cost FROM runs ORDER BY id DESC LIMIT 1").fetchone()
t = c.execute("SELECT min(due) FROM timers WHERE done=0").fetchone()[0]
print(f"pending events {p} · pending approvals {a} · last run {r[0] if r else '-'}"
      f"{(' ok' if r[2] else ' FAILED') if r and r[1] else (' running' if r else '')} · next timer in {int((t or time.time()) - time.time())} s")
EOF
    ;;
  send)
    msg="${1:?message}"; py "$msg" <<'EOF'
import sqlite3, sys, time, uuid
c = sqlite3.connect(sys.argv[1]); c.execute("INSERT INTO events(created, source, kind, dedupe, payload) VALUES(?, 'user', 'message', ?, ?)", (time.time(), str(uuid.uuid4()), sys.argv[2])); c.commit(); print("sent")
EOF
    ;;
  followup)
    mins="${1:?minutes}"; what="${2:?what}"; py "$mins" "$what" <<'EOF'
import sqlite3, sys, time
c = sqlite3.connect(sys.argv[1]); due = time.time() + float(sys.argv[2]) * 60
c.execute("INSERT INTO timers(due, kind, payload) VALUES(?, 'followup', ?)", (due, sys.argv[3])); c.commit()
print(f"follow-up set for {time.strftime('%H:%M', time.localtime(due))}")
EOF
    ;;
  ask)
    req="${1:?request}"; py "$req" "${OVERSEER_RUN_ID:-}" <<'EOF'
import sqlite3, sys, time
c = sqlite3.connect(sys.argv[1])
i = c.execute("INSERT INTO approvals(created, run_id, request) VALUES(?, ?, ?)", (time.time(), int(sys.argv[3]) if sys.argv[3] else None, sys.argv[2])).lastrowid; c.commit()
print(f"approval request #{i} filed; end this run now. The answer arrives as a new event in this session.")
EOF
    "$ROOT/scripts/show" say "overseer asks (#approval): ${req} → scripts/overseer.sh approve|deny <id>" warn
    "$ROOT/scripts/overseer.sh" approvals | "$ROOT/scripts/show" card overseer-approvals >/dev/null ;;
  approvals)
    py <<'EOF'
import sqlite3, sys, time
c = sqlite3.connect(sys.argv[1])
rows = c.execute("SELECT id, created, request FROM approvals WHERE status='pending' ORDER BY id").fetchall()
print("# Overseer: pending approvals\n")
print("\n".join(f"- **#{i}** ({time.strftime('%H:%M', time.localtime(t))}) {r}" for i, t, r in rows) or "none")
print("\n`scripts/overseer.sh approve <id>` or `scripts/overseer.sh deny <id> \"reason\"`")
EOF
    ;;
  approve|deny)
    id="${1:?id}"; note="${2:-}"; py "$cmd" "$id" "$note" <<'EOF'
import sqlite3, sys, time
c = sqlite3.connect(sys.argv[1]); verb, i, note = sys.argv[2], int(sys.argv[3]), sys.argv[4]
row = c.execute("SELECT request, session, status FROM approvals WHERE id=?", (i,)).fetchone()
if not row: sys.exit(f"no approval #{i}")
if row[2] != "pending": sys.exit(f"#{i} is already {row[2]}")
st = "approved" if verb == "approve" else "denied"
c.execute("UPDATE approvals SET status=?, answer=? WHERE id=?", (st, note, i))
c.execute("INSERT INTO events(created, source, kind, dedupe, payload, session) VALUES(?, 'user', 'approval', ?, ?, ?)",
          (time.time(), f"approval:{i}", f"request #{i} {st}" + (f" ({note})" if note else "") + f": {row[0]}", row[1]))
c.commit(); print(f"#{i} {st}")
EOF
    "$ROOT/scripts/overseer.sh" approvals | "$ROOT/scripts/show" card overseer-approvals >/dev/null ;;
  runs)
    n="${1:-10}"; py "$n" <<'EOF'
import sqlite3, sys, time
c = sqlite3.connect(sys.argv[1])
for i, s, e, ok, cost, res in c.execute("SELECT id, started, ended, ok, cost, result FROM runs ORDER BY id DESC LIMIT ?", (int(sys.argv[2]),)):
    st = "running" if not e else ("ok" if ok else "FAILED")
    print(f"#{i} {time.strftime('%m-%d %H:%M', time.localtime(s))} {st} {int((e or time.time()) - s)}s ${cost or 0:.2f}: {(res or '').strip()[:160]}")
EOF
    ;;
  events)
    n="${1:-20}"; py "$n" <<'EOF'
import sqlite3, sys, time
c = sqlite3.connect(sys.argv[1])
for i, t, src, k, st, p in c.execute("SELECT id, created, source, kind, status, payload FROM events ORDER BY id DESC LIMIT ?", (int(sys.argv[2]),)):
    print(f"#{i} {time.strftime('%H:%M:%S', time.localtime(t))} {st:7} {src}/{k}: {p[:140]}")
EOF
    ;;
  tail) exec tail -F "$DIR/runs.log" ;;
  *) sed -n '2,15p' "$0"; exit 2 ;;
esac
