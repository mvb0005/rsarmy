#!/usr/bin/env python3
"""rsarmy overseer daemon: an always-on agent for the bot army.

Built from the five primitives of "Building always-on agents" (claude.com, 2026-11-13):
  inbox      events table in .tui/overseer.db; written by the watcher, the scheduler and `scripts/overseer.sh send`
  timers     timers table: the 30-min health schedule + follow-ups the agent sets; the scheduler turns due ones into events
  memory     .tui/overseer/memory/ (instructions.md, index.md, reported.md loaded every run; notes/, progress/ on demand)
  permissions  headless `claude -p` in dontAsk mode with a tool allow-list; anything else goes through
             `scripts/overseer.sh ask` (an approval row); the user's answer is an event that resumes that session
  outbox     the agent posts to the TUI (scripts/show); the worker posts only its own failures

One process, three threads (watcher, scheduler, worker); exactly one worker, so runs never overlap. The inbox is the
source of truth: events stay pending until a run finishes, so a crash or restart retries them.
Usage: run via scripts/overseer.sh (start | stop | status | send | approve | deny | runs | events).
"""
import json, os, re, sqlite3, subprocess, sys, threading, time, uuid

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TUI = os.path.join(ROOT, ".tui")
DB = os.path.join(TUI, "overseer.db")
MEM = os.path.join(TUI, "overseer", "memory")
RUNLOG = os.path.join(TUI, "overseer", "runs.log")
LOG = os.path.join(TUI, "rcarmy.log")
STATUS = os.path.join(TUI, "rcarmy.json")
HERE = os.path.dirname(os.path.abspath(__file__))

HEALTH_EVERY_S = 1800
RUN_TIMEOUT_S = 15 * 60
MAX_TRIES = 2
# quota throttle: routine alarms are batched into at most one run per MIN_GAP_S; only these wake it at once
MIN_GAP_S = 30 * 60
URGENT = {"crafter_died", "recover_help", "crafter_teleported", "message", "approval"}

ALLOWED_TOOLS = [
    "Read", "Grep", "Glob",
    "Bash(scripts/rcarmy.sh reload)", "Bash(scripts/rcarmy.sh status)",
    "Bash(python3 overseer/agent/ctl.py *)",
    "Bash(scripts/show say *)", "Bash(scripts/show card *)",
    "Bash(scripts/overseer.sh followup *)", "Bash(scripts/overseer.sh ask *)",
    "Bash(jq *)", "Bash(tail *)", "Bash(ls *)", "Bash(grep *)", "Bash(head *)", "Bash(wc *)", "Bash(date *)", "Bash(date)",
    "Bash(git log *)", "Bash(git status)", "Bash(git diff *)",
    "Bash(kubectl --context rsarmy get *)", "Bash(kubectl --context rsarmy logs *)",
    "Edit(.tui/overseer/memory/**)", "Write(.tui/overseer/memory/**)",
]


def db():
    c = sqlite3.connect(DB, timeout=30, isolation_level=None)
    c.execute("PRAGMA journal_mode=WAL")
    return c


def init():
    os.makedirs(MEM, exist_ok=True)
    for sub in ("notes", "progress"):
        os.makedirs(os.path.join(MEM, sub), exist_ok=True)
    seed = os.path.join(HERE, "memory-seed")
    for f in os.listdir(seed):
        dst = os.path.join(MEM, f)
        if not os.path.exists(dst):
            with open(os.path.join(seed, f)) as a, open(dst, "w") as b:
                b.write(a.read())
    c = db()
    c.executescript("""
    CREATE TABLE IF NOT EXISTS events(id INTEGER PRIMARY KEY, created REAL, source TEXT, kind TEXT, dedupe TEXT UNIQUE,
        payload TEXT, status TEXT DEFAULT 'pending', tries INTEGER DEFAULT 0, run_id INTEGER, session TEXT);
    CREATE TABLE IF NOT EXISTS timers(id INTEGER PRIMARY KEY, due REAL, kind TEXT, every_s INTEGER, payload TEXT,
        done INTEGER DEFAULT 0);
    CREATE TABLE IF NOT EXISTS approvals(id INTEGER PRIMARY KEY, created REAL, run_id INTEGER, session TEXT,
        request TEXT, status TEXT DEFAULT 'pending', answer TEXT);
    CREATE TABLE IF NOT EXISTS runs(id INTEGER PRIMARY KEY, started REAL, ended REAL, session TEXT, events TEXT,
        ok INTEGER, result TEXT, cost REAL);
    """)
    if not c.execute("SELECT 1 FROM timers WHERE kind='schedule' AND payload='health' AND done=0").fetchone():
        c.execute("INSERT INTO timers(due, kind, every_s, payload) VALUES(?, 'schedule', ?, 'health')", (time.time() + 60, HEALTH_EVERY_S))
    return c


def add_event(c, source, kind, payload, dedupe=None, session=None):
    """Write to the inbox. A duplicate dedupe key is ignored (the source's own id or a time bucket)."""
    try:
        c.execute("INSERT INTO events(created, source, kind, dedupe, payload, session) VALUES(?,?,?,?,?,?)",
                  (time.time(), source, kind, dedupe, payload, session))
        WAKE.set()
        return True
    except sqlite3.IntegrityError:
        return False


WAKE = threading.Event()


def say(msg, lvl="info"):
    subprocess.run([os.path.join(ROOT, "scripts", "show"), "say", msg, lvl], cwd=ROOT)


def log(msg):
    os.makedirs(os.path.dirname(RUNLOG), exist_ok=True)
    with open(RUNLOG, "a") as f:
        f.write(time.strftime("%Y-%m-%d %H:%M:%S ") + msg + "\n")


# ---- watcher: the army's own alarms become inbox events --------------------------------------------------------

PATTERNS = [  # (regex on a log line, kind, dedupe key template, bucket seconds)
    (re.compile(r"\] (?P<who>[^:]+): HELP: (?P<what>.*)"), "help", "help:{who}", 600),
    (re.compile(r"\] PANIC: (?P<what>.*)"), "panic", "panic:{what40}", 600),
    (re.compile(r"\] (?P<who>[^:]+): supply watchdog: (?P<what>.*)"), "supply", "supply", 900),
    (re.compile(r"\] (?P<who>[^:]+): session ended: too many failures (?P<what>.*)"), "relog_loop", "relog:{who}", 900),
    (re.compile(r"\] (?P<who>Runelord)[^:]*: DIED (?P<what>.*)"), "crafter_died", "died:{who}", 600),
    (re.compile(r"\] (?P<who>[^:]+): GUARDS can't reach (?P<what>.*)"), "guards", "guards:{who}", 3600),
    # random-event teleport recovery (docs/RECOVERY.md): a bot that can't get back alone, or the crafter teleported
    (re.compile(r"\] (?P<who>[^:]+): RECOVER HELP: (?P<what>.*)"), "recover_help", "rechelp:{who}", 1800),
    (re.compile(r"\] (?P<who>Runelord): RECOVER start: (?P<what>.*)"), "crafter_teleported", "crafter_tele", 600),
]


def watch_log(c):
    pos = os.path.getsize(LOG) if os.path.exists(LOG) else 0  # alarms from now on, not history
    while True:
        try:
            size = os.path.getsize(LOG)
            if size < pos: pos = 0  # rotated
            if size > pos:
                with open(LOG, errors="replace") as f:
                    f.seek(pos); chunk = f.read(); pos = f.tell()
                for line in chunk.splitlines():
                    for rx, kind, key, bucket in PATTERNS:
                        m = rx.search(line)
                        if m:
                            g = m.groupdict(); g["what40"] = g.get("what", "")[:40]
                            dk = key.format(**g) + f"@{int(time.time() // bucket)}"
                            add_event(c, "log", kind, line.strip()[-400:], dk)
        except OSError:
            pass
        time.sleep(2)


def watch_status(c):
    peak_online = []  # (t, online)
    while True:
        try:
            with open(STATUS) as f:
                d = json.load(f)
            now = time.time()
            age = now - (d.get("updated") or 0)
            if age > 120:
                add_event(c, "status", "stale", f"rcarmy.json not updated for {int(age)} s (army process down or hung?)", f"stale@{int(now // 1800)}")
            up = now - (d.get("started") or now)
            m = d.get("main", {})
            if up > 1200 and (m.get("xph_10m") or 0) < 50000:
                add_event(c, "status", "xph_low", f"Runelord xp/h 10m = {m.get('xph_10m')} (healthy ~85-95k), level {m.get('level')}", f"xph@{int(now // 1800)}")
            bots = d.get("bots", [])
            online = sum(1 for b in bots if b.get("online"))
            peak_online.append((now, online)); peak_online[:] = [p for p in peak_online if now - p[0] < 3600]
            peak = max(p[1] for p in peak_online)
            if peak >= 20 and online < peak * 0.85:
                add_event(c, "status", "offline", f"{online} bots online, {peak} at peak in the last hour", f"offline@{int(now // 1800)}")
        except (OSError, ValueError):
            pass
        time.sleep(30)


# ---- scheduler: due timers → inbox ------------------------------------------------------------------------------

def scheduler(c):
    while True:
        now = time.time()
        for tid, kind, every, payload in c.execute("SELECT id, kind, every_s, payload FROM timers WHERE done=0 AND due<=?", (now,)).fetchall():
            if kind == "schedule":
                c.execute("UPDATE timers SET due=? WHERE id=?", (now + every, tid))
                add_event(c, "timer", payload, f"scheduled {payload} check", f"timer:{tid}@{int(now // max(every, 1))}")
            else:
                c.execute("UPDATE timers SET done=1 WHERE id=?", (tid,))
                add_event(c, "timer", "followup", payload, f"followup:{tid}")
        time.sleep(15)


# ---- worker: one run at a time ----------------------------------------------------------------------------------

def run_claude(prompt, run_id, resume=None):
    cmd = ["claude", "-p", prompt, "--output-format", "json", "--permission-mode", "dontAsk",
           "--allowedTools", *ALLOWED_TOOLS, "--append-system-prompt-file", os.path.join(HERE, "SYSTEM.md"),
           "--max-turns", "40"]
    if resume: cmd += ["--resume", resume]
    env = dict(os.environ, OVERSEER_RUN_ID=str(run_id))
    p = subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True, timeout=RUN_TIMEOUT_S)
    try:
        out = json.loads(p.stdout)
    except ValueError:
        out = {"is_error": True, "result": (p.stdout + p.stderr)[-2000:]}
    return p.returncode == 0 and not out.get("is_error"), out


def worker(c):
    while True:
        WAKE.wait(10); WAKE.clear()
        rows = c.execute("SELECT id, source, kind, payload, created, session FROM events WHERE status='pending' ORDER BY id LIMIT 50").fetchall()
        if not rows: continue
        time.sleep(3)  # batch a burst of related alarms into one run
        rows = c.execute("SELECT id, source, kind, payload, created, session FROM events WHERE status='pending' ORDER BY id LIMIT 50").fetchall()
        # an approval answer resumes its own session, alone; everything else is one fresh run
        resume = next((r for r in rows if r[2] == "approval" and r[5]), None)
        batch = [resume] if resume else [r for r in rows if not (r[2] == "approval" and r[5])]
        if not batch: continue
        last = c.execute("SELECT max(started) FROM runs").fetchone()[0] or 0
        if not any(r[2] in URGENT for r in batch) and time.time() - last < MIN_GAP_S:
            continue  # routine only: wait for the gap; they ride along with the next run
        ids = [r[0] for r in batch]
        run_id = c.execute("INSERT INTO runs(started, events) VALUES(?, ?)", (time.time(), json.dumps(ids))).lastrowid
        lines = "\n".join(f"- #{r[0]} [{r[1]}/{r[2]}] {time.strftime('%H:%M:%S', time.localtime(r[4]))}: {r[3]}" for r in batch)
        if resume:
            prompt = f"Run {run_id}. The user answered your approval request:\n{lines}\nContinue from where you stopped."
        else:
            prompt = (f"Run {run_id} at {time.strftime('%Y-%m-%d %H:%M:%S')}. You were woken by these inbox events:\n{lines}\n\n"
                      "Follow the run procedure in your system prompt (memory first, then look, act, update memory, end).")
        log(f"run {run_id} start: events {ids}" + (f" (resume {resume[5]})" if resume else ""))
        try:
            ok, out = run_claude(prompt, run_id, resume[5] if resume else None)
        except subprocess.TimeoutExpired:
            ok, out = False, {"result": "timed out"}
        sess = out.get("session_id")
        c.execute("UPDATE runs SET ended=?, session=?, ok=?, result=?, cost=? WHERE id=?",
                  (time.time(), sess, int(ok), (out.get("result") or "")[:4000], out.get("total_cost_usd"), run_id))
        c.execute("UPDATE approvals SET session=? WHERE run_id=? AND session IS NULL", (sess, run_id))
        if ok:
            c.executemany("UPDATE events SET status='done', run_id=? WHERE id=?", [(run_id, i) for i in ids])
        else:
            for i in ids:
                c.execute("UPDATE events SET tries=tries+1, status=CASE WHEN tries+1>=? THEN 'failed' ELSE 'pending' END WHERE id=?", (MAX_TRIES, i))
            say(f"overseer run {run_id} failed: {(out.get('result') or '')[:120]}", "err")
            time.sleep(60)  # slow, guarded retry
        log(f"run {run_id} {'ok' if ok else 'FAILED'} session {sess} cost {out.get('total_cost_usd')}: {(out.get('result') or '').strip()[:300]}")


def main():
    c = init()
    c.execute("UPDATE events SET status='pending' WHERE status='running'")
    # each thread opens its own connection (sqlite objects are per-thread), and a crash restarts the loop instead of
    # silently killing it: passing main's connections made all three die on their first query (2026-11-15/16, ~9 h deaf)
    def supervised(fn):
        while True:
            try: fn(db())
            except Exception as e:
                log(f"{fn.__name__} crashed: {e!r}; restarting in 10 s"); time.sleep(10)
    for fn in (watch_log, watch_status, scheduler):
        threading.Thread(target=supervised, args=(fn,), daemon=True, name=fn.__name__).start()
    log("overseer daemon started")
    worker(c)


if __name__ == "__main__":
    main()
