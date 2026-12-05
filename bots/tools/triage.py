#!/usr/bin/env python3
"""Unified triage for every rcarmy job: incidents grouped, ranked, and briefed for a debugger.

    bots/tools/triage.py [--since-reload | --since MIN] [--until MIN_AGO] [--job JOB] [--bot NAME] [--class CLASS]
                         [--top N] [--brief N] [--json]
    bots/tools/triage.py --deaths [--completes MIN]    # deaths since the reload; Steel quest COMPLETEs per quest

The window starts at the pod's last reload (its last "army up" / "hot reload: resumed" line) unless --since is given:
incidents from before a deploy are never shown, so nobody filters by epoch or log line by hand. Each pod prints
"since reload at <epoch> (<N> min ago)" and its clock; each cluster its newest epoch.

Reads what rcarmy already records (no new logging needed):
- the metrics events (`scripts/q`'s metrics.db, ingested here first): every event line, timestamped;
- the per-bot snapshots in the same db: each bot's job and site;
- `.tui/quest-stuck.jsonl`: the quester's STUCK reports (stage, step, last messages);
- `.tui/rcarmy-control.json`: paused bots (never reported).

Each failure line becomes an incident with a **class** (CLASSES below, severity-weighted). Incidents are grouped by
job × class × place (site / quest / desk) × the normalised detail, then ranked by severity × distinct bots, so ten
bots hitting one wall outrank one bot hitting it ten thousand times. Benign noise (a combat target that died first)
weighs almost nothing. `--brief N` prints the top N groups as debug briefs: the newest example plus that bot's last
events, which is the first evidence a debugger would otherwise pull by hand.

Suppressed: paused bots; the first 3 minutes after a hot reload or army start (relogs and logins); everything when
the status file is stale (the army is down: one line says so).

Replay a past window with --since/--until, e.g. `--since 1500 --until 1300`.
"""

# runs itself in every swarm pod on that pod's state, streaming this checkout's tools (podrun.py; $SWARM picks one pod)
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import podrun
podrun.dispatch(__file__)

import argparse, collections, importlib.util, json, re, sqlite3, sys, time
from pathlib import Path

ROOT = podrun.state_root()  # /app in a pod; the main checkout on the host
TUI = ROOT / ".tui"

# (class, severity, regex on the message after the "Name: " prefix); first match wins. Severity: 5 = lost items, a
# death or a bot that can't recover; 3 = a bot stuck in a loop; 1 = slow; 0.1 = benign noise.
CLASSES = [
    # the pod-level login alarm (swarm::login_watch): every bot of the pod waits on a dead login path. Never quiet-
    # suppressed (the 2026-11-28 outage began right after a start: 504 bots, 13 min, no alarm; audit F9)
    ("login-down",     5,   r"^LOGIN DOWN: "),
    ("freeze",         5,   r"FREEZE:"),
    ("supply-lost",    5,   r"SUPPLY LOST"),
    ("death",          5,   r"^DIED near|^\"?Oh dear you are dead"),  # anchored: STUCK reports quote "Oh dear…" in their msgs
    ("recover-help",   5,   r"RECOVER HELP"),
    ("panic",          4,   r"PANIC \(.*\); restarting the bot"),   # rcarmy's spawn_bot supervisor; before any class its text may hit
    ("relog-loop",     4,   r"session ended: too many failures"),
    # the login path (gated_connect's 30 s cap; the server closing the socket): per bot quiet-suppressed after a
    # reload, but a pod-wide wave of them is never (main: LOGIN_WAVE_BOTS)
    ("login-timeout",  2,   r"login timed out after \d+ s|read login response: .*(unexpected end of file|early eof)"),
    ("wedged",         4,   r"FAIL wedged"),
    ("quest-stuck",    3,   r"QUEST \S+ STUCK"),
    # a Slayer Steel holding a task it can neither work nor hand to Turael, or one Turael refused (slayer.rs: none by
    # construction, so any is a bug); and a task's pen with no safe route (the bot then swaps it at Turael)
    ("slayer-stuck",   4,   r"^SLAYER (.* )?STUCK"),
    ("slayer-unsafe",  2,   r"^SLAYER UNSAFE"),
    ("livelock",       3,   r"livelock"),
    ("trade-watchdog", 3,   r"watchdog: trade window open"),
    ("ui-stuck",       2,   r"watchdog: interface"),
    ("desk-fail",      2,   r"closed without the load|timed out \(\d+ s\)"),
    ("path-unsafe",    2,   r"no safe path"),
    ("path",           2,   r"webwalk: no path|webwalk: leg|leg \d+ to .* timed out"),
    # the failure, not the plan: "QUEST <id> bank: [ops]", "FOOD from own bank: …", "FOOD bank: N notes in" and
    # "LOOT RUNNER bank: depositing" are info lines (Mae Steel's Death Plateau plan scored 6,063 bank hits, audit F11)
    ("bank",           2,   r"FAIL bank: |the bank has no"),
    ("shop",           1,   r"shop at npc"),
    ("dialogue",       2,   r"dialogue (timed out|options did not match)"),
    ("flee-short",     0.1, r"flee ended short"),
    ("reach",          1.5, r"op\d (loc|npc) \d+.*timed out|take \d+ at|use \d+ on|walk near .* timed out"),
    ("stranded",       2,   r"stranded"),
    ("wait",           0.5, r"FAIL wait timed out"),
    ("login",          0.5, r"login failed"),
    ("target-gone",    0.1, r"gone or timed out|taken or unreachable"),
    ("chat",           0.1, r"CHAT fallback"),
    ("fail-other",     1,   r"FAIL "),
]
# from the status roster, not the event stream: an online bot on one step far too long (no FAIL line at all: the
# supply trade sat at its confirm screen until a 20 s watchdog, the Buyer walked to Zeke's for 5 min, 2026-11-19)
CLASSES += [("stalled", 3, r"^$"), ("help-hold", 4, r"^$"), ("no-progress", 3, r"^$"), ("ping-pong", 3, r"^$")]
# ping-pong: a bot whose last PP_TRIPS TRAVEL trips within PP_WINDOW_S alternate A>B, B>A, ... (tiles match within PP_TOL):
# it walks forever and moves no xp/items (Lux Steel between two banana trees, Ivo Steel gate <-> sheep spawn, 2026-11-22)
PP_TRIPS, PP_WINDOW_S, PP_TOL = 6, 900, 3
TRAVEL_RE = re.compile(r"^\d+,(\d+),(\d+)>\d+,(\d+),(\d+)")
NO_PROGRESS_S = 1200  # online and busy, but no xp and no inventory change for 20 min
SEV = {k: s for k, s, _ in CLASSES}
# owners that stand by design (desks, the crafter): never "stalled"
STANDING = {"Crafter", "Courier", "Cutler", "Quartermaster", "Treasurer", "Mule", "Cook", "Architect"}
STALL_S = {"thinking": 300}      # idle planner; any other step: STALL_DEFAULT
STALL_DEFAULT = 900
CLASS_RE = [(k, s, re.compile(p)) for k, s, p in CLASSES]
SEV = {k: s for k, s, _ in CLASSES}
NAME = re.compile(r"^((?:TRAVEL |RATE )?[A-Z][\w']*(?: [A-Z][\w']*)?): ")
# a pod's own lines (no bot): NAME would read "LOGIN DOWN" as a bot's name
POD_LINE = re.compile(r"^LOGIN (DOWN|UP)\b")
POD = "(pod)"
def who_body(msg, bot=None):
    """(who, the message after its "Name: " prefix): a pod line is the pod's; TRAVEL/RATE lines are the bot's."""
    if POD_LINE.match(msg): return POD, msg
    m = NAME.match(msg)
    if m: return m.group(1).replace("TRAVEL ", "").replace("RATE ", ""), msg[m.end():]
    return bot, msg
DESK = re.compile(r"desk (\S+): (?:trade with )?([A-Z][\w']*(?: [A-Z][\w']*)?)")

def klass(msg):
    for k, s, r in CLASS_RE:
        if r.search(msg): return k
    return None

def pingpong(trips):
    """trips: [(t, (sx,sz), (gx,gz), msg)] oldest first. The two tiles (A, B) if the newest PP_TRIPS alternate, else None."""
    near = lambda p, q: max(abs(p[0] - q[0]), abs(p[1] - q[1])) <= PP_TOL
    if len(trips) < PP_TRIPS: return None
    tr = trips[-PP_TRIPS:]
    if tr[-1][0] - tr[0][0] > PP_WINDOW_S: return None
    a, b = tr[0][1], tr[0][2]
    if max(abs(a[0] - b[0]), abs(a[1] - b[1])) < 2: return None     # a trip to where it already stands is not a lap
    for i, (_, s_, g_, _) in enumerate(tr):
        x, y = (a, b) if i % 2 == 0 else (b, a)
        if not (near(s_, x) and near(g_, y)): return None
    return a, b

def norm(s, n=80):
    s = re.sub(r"\d+", "N", s)
    s = re.sub(r"'[^']*'", "'S'", s)
    return s[:n]

def latest_snaps(db, t1):
    """(name, job, site, region, x, y) of each bot's newest snapshot at or before t1."""
    for (n,) in db.execute("SELECT DISTINCT name FROM snap").fetchall():
        r = db.execute("SELECT job, site, region, x, y FROM snap WHERE name = ? AND t <= ? ORDER BY t DESC LIMIT 1", (n, t1)).fetchone()
        if r: yield (n, *r)

def load_db():
    spec = importlib.util.spec_from_file_location("q", Path(__file__).resolve().parent / "q.py")
    q = importlib.util.module_from_spec(spec); spec.loader.exec_module(q)
    # the metrics live in the main checkout's .tui, wherever this copy of the tools runs from
    q.DIR = str(TUI / "metrics"); q.DB = str(TUI / "metrics" / "metrics.db")
    # the spectate feed's triage --json and every CLI run ingest into this one db at once: wait for the lock
    # (default 5 s was too short), WAL so readers never block, and BEGIN IMMEDIATE so a second ingester waits
    # for the first instead of failing on a stale read snapshot ("database is locked", 2026-11-23)
    db = sqlite3.connect(q.DB, timeout=120); db.execute("PRAGMA busy_timeout=120000")
    try: db.execute("PRAGMA journal_mode=WAL")
    except sqlite3.OperationalError: pass
    db.executescript(q.SCHEMA)
    db.execute("BEGIN IMMEDIATE"); q.ingest(db)
    try: db.execute("PRAGMA wal_checkpoint(PASSIVE)")  # keep the WAL from growing unbounded; never waits on readers
    except sqlite3.OperationalError: pass
    return db

# every army start / hot reload (a keeper deploy prints both lines in the same second; "army up" carries the sha)
RELOAD_SQL = "(msg GLOB '*hot reload: resumed*' OR msg GLOB 'army up: *')"
def reloads(db, t_from, t_to=None):
    """[(t, running sha or None)] for each restart in [t_from, t_to], oldest first, one per restart."""
    out = []
    for t, msg in db.execute(f"SELECT t, msg FROM events WHERE t BETWEEN ? AND ? AND {RELOAD_SQL} ORDER BY t", (t_from, t_to or 4e9)):
        m = re.search(r"\bsha ([0-9a-f]{7,})", msg)
        if out and t - out[-1][0] <= 5:
            if m and not out[-1][1]: out[-1] = (out[-1][0], m.group(1))
            continue
        out.append((t, m.group(1) if m else None))
    return out

def last_reload(db, now, before=None):
    """(t, sha) of the newest restart at or before `before` (default now) in the last 3 days, else (None, None)."""
    r = reloads(db, (before or now) - 3 * 86400, before or now)
    return r[-1] if r else (None, None)

QUIET_S = 180
# login timeouts from this many distinct bots inside one quiet period are an outage, not reload noise
LOGIN_WAVE_BOTS = 5
def ago(now, t): return f"{(now - t) / 60:.0f} min ago"

DIED = re.compile(r"^(?P<who>[A-Z][\w']*(?: [A-Z][\w']*)?): DIED near (?:Some\(\((?P<x>-?\d+), (?P<z>-?\d+), \d+\)\)|None) \((?P<rest>.*)\)$")
def deaths(db, t0, t1, job_f=None, bot_f=None):
    """Every DIED line in [t0, t1], one per bot within 10 s: (t, who, job, place, npc, doing, x, z, respawned)."""
    out, last = [], {}
    for t, msg in db.execute("SELECT t, msg FROM events WHERE t BETWEEN ? AND ? AND msg GLOB '*: DIED near *' ORDER BY t", (t0, t1)):
        m = DIED.match(msg)
        if not m: continue
        who, rest = m.group("who"), m.group("rest")
        if t - last.get(who, -99) <= 10: continue
        last[who] = t
        x, z = (int(m.group("x")), int(m.group("z"))) if m.group("x") else (None, None)
        # the fleet's line (fleet.rs): "(Digger at Some("iron_zoo"); nearest npc Some(47); doing …; last flee …; hp …)"
        fm = re.match(r'(\w+) at (?:Some\("([^"]*)"\)|None); nearest npc (?:Some\((\d+)\)|None); doing (.*?); last flee', rest)
        snap = db.execute("SELECT job, site, state, region, x, y FROM snap WHERE name = ? AND t <= ? ORDER BY t DESC LIMIT 1", (who, t)).fetchone()
        sjob, ssite, sstate, sregion, sx, sz = snap or (None, None, None, None, None, None)
        if x is None: x, z = sx, sz
        if fm: job, site, npc, doing = fm.group(1), fm.group(2), fm.group(3) or "none", fm.group(4)
        else:  # the session's line (rcarmy.rs: the Steels and every other job): no npc; job and step from the snapshot
            job, site, npc, doing = sjob or "?", ssite, "?", sstate or "?"
        if job_f and job.lower() != job_f.lower(): continue
        if bot_f and bot_f.lower() not in who.lower(): continue
        # a Steel's place is its quest (the last "QUEST <id> start" before the death)
        q = db.execute("SELECT msg FROM events WHERE t BETWEEN ? AND ? AND msg GLOB ? ORDER BY t DESC LIMIT 1",
                       (t - 3600, t, f"{who}: QUEST * start*")).fetchone()
        place = site or (("quest " + q[0].split()[3]) if q and job == "Duelist" else "") or (f"{sregion or '?'} ~{x // 16 * 16},{z // 16 * 16}" if x else "?")
        # proof it was a death and not a message that says "dead": the next snapshot is far away (the respawn)
        nxt = db.execute("SELECT x, y FROM snap WHERE name = ? AND t > ? ORDER BY t LIMIT 1", (who, t + 3)).fetchone()
        resp = "?" if not nxt or nxt[0] is None or x is None else "yes" if max(abs(nxt[0] - x), abs(nxt[1] - z)) > 30 else "NO"
        out.append((t, who, job, place, npc, doing, x, z, resp))
    return out

def completes(db, t0, t1):
    """{quest: [(t, bot)]}: every "<bot>: QUEST <id> COMPLETE" line in [t0, t1] (GLOB: LIKE is case-blind)."""
    out = collections.defaultdict(list)
    for t, msg in db.execute("SELECT t, msg FROM events WHERE t BETWEEN ? AND ? AND msg GLOB '*: QUEST * COMPLETE*' ORDER BY t", (t0, t1)):
        m = re.match(r"^(.+?): QUEST (\S+) COMPLETE\b", msg)
        if m: out[m.group(2)].append((t, m.group(1)))
    return out

ARMOUR_LINKS = ["smelted", "ferried", "made", "handed", "delivered", "equipped"]
ARMOUR_IDLE_S = 1200
def armour_flow_line(st):
    """fleet.armour_flow (armour_flow.rs): the armour chain's links, flagged when one has had no progress for 20 min (the first is the break)."""
    af = (st.get("fleet") or {}).get("armour_flow") or {}
    if not af: return "ARMOUR FLOW: no armour_flow in the status (old binary?)"
    cells = [f"{k} {af.get(k, {}).get('n', 0)} ({af.get(k, {}).get('idle_s', 0) // 60} min)" for k in ARMOUR_LINKS]
    stalled = [k for k in ARMOUR_LINKS if af.get(k, {}).get("idle_s", 0) > ARMOUR_IDLE_S]
    head = f"ARMOUR FLOW STALLED at {stalled[0]} (no progress {af[stalled[0]]['idle_s'] // 60} min; also {', '.join(stalled[1:]) or 'none'}): " if stalled else "ARMOUR FLOW ok: "
    return head + " -> ".join(cells)

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--since", type=float, default=None, help="window start, minutes ago (default: the pod's last reload)")
    ap.add_argument("--since-reload", action="store_true", help="window starts at the pod's last reload (the default)")
    ap.add_argument("--deaths", action="store_true", help="only list deaths in the window (default: since the reload)")
    ap.add_argument("--completes", type=float, metavar="MIN", help="only list quest COMPLETEs per quest over the last MIN minutes")
    ap.add_argument("--until", type=float, default=0, help="window end, minutes ago (default now)")
    ap.add_argument("--job"); ap.add_argument("--bot"); ap.add_argument("--class", dest="cls")
    ap.add_argument("--top", type=int, default=12); ap.add_argument("--brief", type=int, default=0)
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    if a.since_reload and a.since is not None: ap.error("--since-reload and --since are exclusive")
    now = time.time(); t1 = now - a.until * 60
    t0 = now - (a.since if a.since is not None else 60) * 60   # until the db says when the reload was

    # the army itself
    try:
        st = json.load(open(TUI / "rcarmy.json")); age = now - st.get("updated", 0)
    except Exception: st, age = {}, 1e9
    # freeze reports (bin/rcarmy.rs → locks.rs) go to the log, not the events: read them from the log's tail
    freezes = []
    try:
        with open(TUI / "rcarmy.log", "rb") as f:
            f.seek(0, 2); f.seek(max(0, f.tell() - 8_000_000))
            freezes = [l.decode(errors="ignore").strip() for l in f if b"FREEZE" in l][-6:]
    except OSError: pass
    try:  # the swarm pod: the freeze watcher's own file (its log is stdout)
        freezes += [l.strip() for l in open(TUI / "freeze.log", errors="ignore") if float(l.split()[0]) >= t0][-6:]
    except (OSError, ValueError, IndexError): pass
    if a.until == 0 and age > 120:
        print(f"ARMY DOWN: status file {int(age)} s old; nothing else is meaningful")
        for l in freezes: print("  " + l[:300])
        return
    try: paused = set(json.load(open(TUI / "rcarmy-control.json")).get("paused") or [])
    except Exception: paused = set()

    db = load_db()
    rl_t, rl_sha = last_reload(db, now, t1)
    if a.since is None:
        if rl_t: t0 = rl_t; window = f"since reload at {rl_t} ({ago(now, rl_t)}{', sha ' + rl_sha[:12] if rl_sha else ''})"
        else: window = "no reload in 3 days: last 60 min"
    else: window = f"{a.since:g}–{a.until:g} min ago" if a.until else f"last {a.since:g} min"
    window += f"; pod clock {int(now)}"
    if a.deaths or a.completes is not None:
        if a.deaths:
            ds = deaths(db, t0, t1, a.job, a.bot)
            print(f"deaths, {window}: {len(ds)}")
            by = collections.defaultdict(collections.Counter)
            for d in ds: by[(d[2], d[3])][d[4]] += 1
            for (j, p), npcs in sorted(by.items(), key=lambda kv: -sum(kv[1].values())):
                print(f"  {sum(npcs.values()):3}× {j} @ {p}: nearest npc " + ", ".join(f"{n} ×{c}" for n, c in npcs.most_common()))
            for t, who, j, p, n, doing, x, z, resp in ds:
                print(f"  {int(t)} ({ago(now, t)}) {who} [{j}] @ {p} ({x},{z}), npc {n}, doing {doing[:60]}, respawned {resp}")
        if a.completes is not None:
            c0 = now - a.completes * 60
            cs = completes(db, c0, now)
            steel = {q: [(t, b) for t, b in v if b.endswith(" Steel")] for q, v in cs.items()}
            steel = {q: v for q, v in steel.items() if v}
            print(f"Steel quest COMPLETEs, last {a.completes:g} min (since {int(c0)}; pod clock {int(now)}): "
                  f"{sum(len(v) for v in steel.values())} in {len(steel)} quests"
                  + (f"; reload at {rl_t} ({ago(now, rl_t)})" if rl_t else ""))
            for q, v in sorted(steel.items(), key=lambda kv: -len(kv[1])):
                print(f"  {len(v):3}  {q:16} newest {int(v[-1][0])} ({ago(now, v[-1][0])})  {', '.join(sorted({b for _, b in v}))}")
            other = sum(len(v) for v in cs.values()) - sum(len(v) for v in steel.values())
            if other: print(f"  (+{other} COMPLETEs by other bots, not Steels)")
        return
    # job and site per bot (latest snapshot in the window, else latest ever)
    jobs = {}
    # one snap_n index seek per name: GROUP BY name HAVING t = max(t) walked all of the 1.7 GB table (minutes)
    for name, job, site, region, x, z in latest_snaps(db, t1):
        # no site: the region plus a coarse 16-tile square, so "Elsewhere" says where (one pocket, one cluster)
        where = site or (f"{region or '?'} ~{x // 16 * 16},{z // 16 * 16}" if x and z else region or "")
        jobs[name] = (job or "?", where)
    # quiet periods: 3 min after a reload / start
    quiet = [t for t, _ in reloads(db, t0 - QUIET_S, t1)]
    in_quiet = lambda t: any(0 <= t - q < QUIET_S for q in quiet)

    groups = collections.defaultdict(lambda: {"n": 0, "bots": set(), "newest": (0, "", "")})
    travels = collections.defaultdict(list)
    def add(t, who, k, place, body, msg):
        job, site = jobs.get(who, ("pod" if who == POD else "?", ""))
        if a.job and job.lower() != a.job.lower(): return
        if a.bot and a.bot.lower() not in who.lower(): return
        if a.cls and k != a.cls: return
        qm = re.search(r"QUEST (\S+) STUCK", body)
        if qm: place = "quest " + qm.group(1)
        if not place: place = site
        detail = norm(re.sub(r"^.*?FAIL ", "", body))
        if k == "quest-stuck": detail = norm(body.split("Why:", 1)[-1].strip())
        g = groups[(job, k, place, detail)]
        g["n"] += 1; g["bots"].add(who)
        if t >= g["newest"][0]: g["newest"] = (t, who, msg)
    # login timeouts inside a quiet period, held back per quiet period: a few bots are reload noise, a pod-wide wave is
    # an outage and is reported (the 2026-11-28 outage began inside one: audit F9)
    held = collections.defaultdict(list)
    for t, bot, msg in db.execute("SELECT t, bot, msg FROM events WHERE t BETWEEN ? AND ?", (t0, t1)):
        who, body = who_body(msg, bot)
        tm = TRAVEL_RE.match(body) if msg.startswith("TRAVEL ") and NAME.match(msg) else None
        if tm and who not in paused:
            sx, sz, gx, gz = map(int, tm.groups())
            travels[who].append((t, (sx, sz), (gx, gz), msg))
        k = klass(body)
        if not k: continue
        place = ""
        d = DESK.search(msg)
        if d: place = "desk " + d.group(1); who = d.group(2)
        if not who: continue
        if who in paused: continue
        # a hot reload resets the desks' partners mid-trade: their windows sit until a watchdog closes them (fish desk,
        # 10 bots in one burst, 2026-11-19), so those count as reload noise like the relogs
        if k == "login-timeout" and in_quiet(t):
            held[max(q for q in quiet if 0 <= t - q < QUIET_S)].append((t, who, k, place, body, msg)); continue
        if k in ("relog-loop", "login", "wait", "wedged", "trade-watchdog", "ui-stuck", "desk-fail") and in_quiet(t): continue
        add(t, who, k, place, body, msg)
    for rows in held.values():
        if len({r[1] for r in rows}) >= LOGIN_WAVE_BOTS:
            for r in rows: add(*r)

    # ping-pong: from each bot's TRAVEL trips (a no-progress bot that matches is reported as this, below)
    pp = {}
    for who, trips in travels.items():
        ab = pingpong(trips)
        if not ab: continue
        job, site = jobs.get(who, ("?", ""))
        if a.job and job.lower() != a.job.lower(): continue
        if a.bot and a.bot.lower() not in who.lower(): continue
        pp[who] = ab
        if a.cls and a.cls != "ping-pong": continue
        g = groups[(job, "ping-pong", site, f"{ab[0][0]},{ab[0][1]} <-> {ab[1][0]},{ab[1][1]} ({PP_TRIPS}+ trips in {(trips[-1][0] - trips[-PP_TRIPS][0]) // 60 + 1} min)")]
        g["n"] += 1; g["bots"].add(who); g["newest"] = max(g["newest"], (trips[-1][0], who, trips[-1][3]))

    # quester STUCK reports carry the rich "seen" blob: attach the newest per (quest, bot)
    seen = {}
    try:
        for l in open(TUI / "quest-stuck.jsonl", errors="ignore"):
            try: e = json.loads(l)
            except ValueError: continue
            if t0 <= e.get("t", 0) <= t1: seen[(e.get("quest"), e.get("bot"))] = e
    except FileNotFoundError: pass

    # stalls from the live roster (only for a window that ends now)
    roster = {r["name"]: r for r in st.get("roster", [])}
    if a.until == 0:
        for r in roster.values():
            if not r.get("online") or r.get("paused") or r["job"] in STANDING: continue
            if a.job and r["job"].lower() != a.job.lower(): continue
            if a.bot and a.bot.lower() not in r["name"].lower(): continue
            # the Buyer stands at its desk "thinking" while no Steel has an order open: by design (Flint, 20 min, 2026-11-22)
            if r["job"] == "Buyer" and r.get("state") == "thinking" and not [o for o in (st.get("supply") or {}).get("orders") or [] if o.get("route") != "Smith"] and not (st.get("supply") or {}).get("deliver"): continue  # Smith-route orders are the Smiths' (buyer_plan: need empty -> stand at HUB); Flint 51 min, 2026-11-23
            state, fs = r.get("state", ""), r.get("for_s", 0)
            idle = r.get("idle_s", 0)
            # a farm fighter in its pen is "thinking" for hours by design (exec idle, fighting): stalled only without xp/items too
            working = state == "thinking" and idle < STALL_S["thinking"]
            k = ("help-hold" if state.startswith("HELP") else "stalled" if fs > STALL_S.get(state, STALL_DEFAULT) and not working
                 else "no-progress" if idle > NO_PROGRESS_S else None)
            # keep the current step's own age in the text: printing the idle time as "<step> for N s" read as a 23-min walk (2026-11-22)
            if k == "no-progress" and r["name"] in pp: continue   # already a ping-pong group: the real class
            if k == "no-progress": state, fs = f"no xp or items for {idle // 60} min, now: {state} (this step {fs} s)", idle
            if not k or (a.cls and k != a.cls): continue
            place = ("quest " + r["task"]) if r.get("task") else (r.get("site") or r.get("region") or "")
            g = groups[(r["job"], k, place, norm(f"{state} for {fs // 60} min"))]
            g["n"] += 1; g["bots"].add(r["name"])
            g["newest"] = max(g["newest"], (now, r["name"], f"{r['name']}: {state} for {fs} s at {r.get('pos')}, hp {r.get('hp')}, main_if {r.get('main_if')}, msgs {r.get('last_msgs')}"))

    ranked = sorted(groups.items(), key=lambda kv: -(SEV[kv[0][1]] * len(kv[1]["bots"]) + 0.01 * kv[1]["n"]))
    # one root often shows as several classes on the same bots (no path → too many failures → relog → login
    # failed): cluster groups of one job whose bot sets overlap (Jaccard ≥ 0.6); the cluster ranks by its worst group
    clusters = []
    for key, g in ranked:
        for c in clusters:
            head = c["groups"][0][0]
            # same job and mostly the same bots (one root, many symptoms), or the same class at the same place across
            # jobs (both sides of one desk: Fisher and Cook trade-watchdogs at the fish desk)
            same_bots = c["job"] == key[0] and len(c["bots"] & g["bots"]) / len(c["bots"] | g["bots"]) >= 0.6
            same_spot = head[1] == key[1] and head[2] and head[2] == key[2]
            if same_bots or same_spot:
                if c["job"] != key[0] and key[0] not in c["job"].split("+"): c["job"] += "+" + key[0]
                c["groups"].append((key, g)); c["bots"] |= g["bots"]; break
        else:
            clusters.append({"job": key[0], "bots": set(g["bots"]), "groups": [(key, g)]})
    score = lambda c: max(SEV[k[1]] * len(g["bots"]) for k, g in c["groups"])
    clusters.sort(key=lambda c: -score(c))
    if a.json:
        out = []
        for i, c in enumerate(clusters[:a.top]):
            (j, k, p, d), g = c["groups"][0]
            out.append({"rank": i + 1, "class": k, "sev": SEV[k], "job": j, "place": p, "detail": d,
                        "also": sorted({k2 for (_, k2, _, _), _ in c["groups"][1:]}), "bots": sorted(c["bots"]),
                        "n": sum(g2["n"] for _, g2 in c["groups"]), "score": round(score(c), 1),
                        "newest": g["newest"][2][:240], "newest_bot": g["newest"][1], "newest_t": int(g["newest"][0]),
                        "age_min": int((now - max(g2["newest"][0] for _, g2 in c["groups"])) / 60)})
        print(json.dumps({"t": int(now), "since_min": round((now - t0) / 60, 1), "window_t0": int(t0), "reload_t": rl_t,
                          "reload_sha": rl_sha, "quiet_until": int(rl_t + QUIET_S) if rl_t and now - rl_t < QUIET_S else None,
                          "clusters": out})); return

    span = window
    tot = collections.Counter()
    for (j, k, p, d), g in groups.items(): tot[k] += len(g["bots"])
    print(f"triage, {span}: {sum(g['n'] for g in groups.values())} incidents in {len(groups)} groups"
          + (f"; {len(paused)} paused bots skipped" if paused else "") + (f"; {len(quiet)} reload quiet periods" if quiet else ""))
    print("bots affected by class:", ", ".join(f"{k} {v}" for k, v in tot.most_common()))
    for l in freezes: print("FREEZE (log): " + l[:300])
    print(armour_flow_line(st))
    if rl_t and a.until == 0 and now - rl_t < QUIET_S:
        print(f"QUIET: the reload was {int(now - rl_t)} s ago; relogs, logins, waits and desk windows are suppressed until "
              f"{int(rl_t + QUIET_S)}. An empty list now is NOT healthy: run again after that.")
    print()
    for i, c in enumerate(clusters[:a.top]):
        (j, k, p, d), g = c["groups"][0]
        bots = sorted(c["bots"])
        newest = max(g2["newest"][0] for _, g2 in c["groups"])
        print(f"{i+1:2}. [{k}] {c['job']} @ {p or '-'}: {len(bots)} bots, newest {int(newest)} / now {int(now)} ({int((now - newest) / 60)} min ago)  {d}")
        for (j2, k2, p2, d2), g2 in c["groups"][1:4]:
            print(f"      + [{k2}] {len(g2['bots'])} bots, {g2['n']}×  {d2[:70]}")
        if len(c["groups"]) > 4: print(f"      + {len(c['groups']) - 4} more groups")
        print(f"      {', '.join(bots[:8])}{' …' if len(bots) > 8 else ''}")
    for i, c in enumerate(clusters[:a.brief]):
        (j, k, p, d), g = c["groups"][0]
        t, who, msg = g["newest"]
        print(f"\nBRIEF {i+1}: job {j} | class {k} | place {p or '-'} | {len(c['bots'])} bots, {g['n']} incidents | also: {', '.join(sorted({k2 for (_, k2, _, _), _ in c['groups'][1:]})) or '-'} | newest {int((now - t) / 60)} min ago, {who}")
        print(f"  newest: {msg[:300]}")
        qm = re.match(r"quest (\S+)", p)
        if qm and (qm.group(1), who) in seen:
            e = seen[(qm.group(1), who)]
            print(f"  seen: {str(e.get('seen'))[:400]}")
        r = roster.get(who)
        if r:
            print(f"  now: {r.get('state')} for {r.get('for_s')} s, online {r.get('online')}, at {r.get('pos')} ({r.get('region')}), hp {r.get('hp')}, main_if {r.get('main_if')}, fails {r.get('fails')}, task {r.get('task') or '-'}, site {r.get('site') or '-'}")
            print(f"  last msgs: {r.get('last_msgs')}")
        print(f"  {who}'s last events before it:")
        for (tt, mm) in reversed(db.execute("SELECT t, msg FROM events WHERE t <= ? AND (bot = ? OR msg GLOB ?) ORDER BY t DESC LIMIT 8",
                                           (t, who, f"*{who}*")).fetchall()):
            print(f"    -{int((t - tt))}s {mm[:200]}")

if __name__ == "__main__":
    main()
