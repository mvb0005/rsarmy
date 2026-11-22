#!/usr/bin/env python3
"""Unified triage for every rcarmy job: incidents grouped, ranked, and briefed for a debugger.

    bots/tools/triage.py [--since MIN] [--until MIN_AGO] [--job JOB] [--bot NAME] [--class CLASS] [--top N]
                         [--brief N] [--json]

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

# the army runs in swarm pods (scripts/swarm.sh: swarm-0, swarm-rc-0): run this tool in each (or only $SWARM's, e.g.
# SWARM=swarm-rc), on its state, unless we are a pod; each pod's output under a header
import os as _os, subprocess as _sp, sys as _sys
if not _os.environ.get("RSARMY_IN_POD"):
    _pods = [p for p in _sp.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "get", "pods", "-o",
             "jsonpath={range .items[?(@.status.phase=='Running')]}{.metadata.name}{'\\n'}{end}"], capture_output=True, text=True).stdout.split()
             if p.startswith("swarm-") and p.endswith("-0") and p == _os.environ.get("SWARM", p[:-2]) + "-0"]
    if _pods:
        for _p in _pods:
            print(f"===== {_p}", flush=True)
            _sp.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "exec", _p, "-c", "rcarmy", "--", "python3",
                     "/app/bots/tools/" + _os.path.basename(__file__)] + _sys.argv[1:])
        _sys.exit(0)

import argparse, collections, importlib.util, json, re, sqlite3, sys, time
from pathlib import Path

import subprocess
def main_checkout():
    # .tui lives in the main checkout only (gitignored): resolve it from a worktree too
    here = Path(__file__).resolve().parents[2]
    if not (here / ".git").exists() and not (here / "bots").exists(): here = Path("/home/mvb/rsarmy")
    try:
        common = subprocess.run(["git", "-C", str(here), "rev-parse", "--path-format=absolute", "--git-common-dir"],
                                capture_output=True, text=True, check=True).stdout.strip()
        return Path(common).parent
    except Exception:
        return here
ROOT = main_checkout()
TUI = ROOT / ".tui"

# (class, severity, regex on the message after the "Name: " prefix); first match wins. Severity: 5 = lost items, a
# death or a bot that can't recover; 3 = a bot stuck in a loop; 1 = slow; 0.1 = benign noise.
CLASSES = [
    ("freeze",         5,   r"FREEZE:"),
    ("supply-lost",    5,   r"SUPPLY LOST"),
    ("death",          5,   r"DIED|Oh dear you are dead"),
    ("recover-help",   5,   r"RECOVER HELP"),
    ("relog-loop",     4,   r"session ended: too many failures"),
    ("wedged",         4,   r"FAIL wedged"),
    ("quest-stuck",    3,   r"QUEST \S+ STUCK"),
    ("livelock",       3,   r"livelock"),
    ("trade-watchdog", 3,   r"watchdog: trade window open"),
    ("ui-stuck",       2,   r"watchdog: interface"),
    ("desk-fail",      2,   r"closed without the load|timed out \(\d+ s\)"),
    ("path-unsafe",    2,   r"no safe path"),
    ("path",           2,   r"webwalk: no path|webwalk: leg|leg \d+ to .* timed out"),
    ("bank",           2,   r"bank: |the bank has no"),
    ("shop",           1,   r"shop at npc"),
    ("dialogue",       2,   r"dialogue (timed out|options did not match)"),
    ("flee-short",     0.1, r"flee ended short"),
    ("reach",          1.5, r"op\d (loc|npc) \d+.*timed out|take \d+ at|use \d+ on|walk near .* timed out"),
    ("stranded",       2,   r"stranded"),
    ("wait",           0.5, r"FAIL wait timed out"),
    ("login",          0.5, r"login failed"),
    ("target-gone",    0.1, r"gone or timed out|taken or unreachable"),
    ("fail-other",     1,   r"FAIL "),
]
# from the status roster, not the event stream: an online bot on one step far too long (no FAIL line at all: the
# supply trade sat at its confirm screen until a 20 s watchdog, the Buyer walked to Zeke's for 5 min, 2026-11-19)
CLASSES += [("stalled", 3, r"^$"), ("help-hold", 4, r"^$"), ("no-progress", 3, r"^$")]
NO_PROGRESS_S = 1200  # online and busy, but no xp and no inventory change for 20 min
SEV = {k: s for k, s, _ in CLASSES}
# owners that stand by design (desks, the crafter): never "stalled"
STANDING = {"Crafter", "Courier", "Cutler", "Quartermaster", "Treasurer", "Mule", "Cook"}
STALL_S = {"thinking": 300}      # idle planner; any other step: STALL_DEFAULT
STALL_DEFAULT = 900
CLASS_RE = [(k, s, re.compile(p)) for k, s, p in CLASSES]
SEV = {k: s for k, s, _ in CLASSES}
NAME = re.compile(r"^((?:TRAVEL |RATE )?[A-Z][\w']*(?: [A-Z][\w']*)?): ")
DESK = re.compile(r"desk (\S+): (?:trade with )?([A-Z][\w']*(?: [A-Z][\w']*)?)")

def klass(msg):
    for k, s, r in CLASS_RE:
        if r.search(msg): return k
    return None

def norm(s, n=80):
    s = re.sub(r"\d+", "N", s)
    s = re.sub(r"'[^']*'", "'S'", s)
    return s[:n]

def load_db():
    spec = importlib.util.spec_from_file_location("q", Path(__file__).resolve().parent / "q.py")
    q = importlib.util.module_from_spec(spec); spec.loader.exec_module(q)
    # the metrics live in the main checkout's .tui, wherever this copy of the tools runs from
    q.DIR = str(TUI / "metrics"); q.DB = str(TUI / "metrics" / "metrics.db")
    db = sqlite3.connect(q.DB); db.executescript(q.SCHEMA); q.ingest(db)
    return db

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--since", type=float, default=60, help="window start, minutes ago (default 60)")
    ap.add_argument("--until", type=float, default=0, help="window end, minutes ago (default now)")
    ap.add_argument("--job"); ap.add_argument("--bot"); ap.add_argument("--class", dest="cls")
    ap.add_argument("--top", type=int, default=12); ap.add_argument("--brief", type=int, default=0)
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    now = time.time(); t0 = now - a.since * 60; t1 = now - a.until * 60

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
        freezes += [l.strip() for l in open(TUI / "freeze.log", errors="ignore") if now - float(l.split()[0]) < a.since * 60][-6:]
    except (OSError, ValueError, IndexError): pass
    if a.until == 0 and age > 120:
        print(f"ARMY DOWN: status file {int(age)} s old; nothing else is meaningful")
        for l in freezes: print("  " + l[:300])
        return
    try: paused = set(json.load(open(TUI / "rcarmy-control.json")).get("paused") or [])
    except Exception: paused = set()

    db = load_db()
    # job and site per bot (latest snapshot in the window, else latest ever)
    jobs = {}
    for name, job, site, region, x, z in db.execute(
            "SELECT name, job, site, region, x, y FROM snap WHERE t <= ? GROUP BY name HAVING t = max(t)", (t1,)):
        # no site: the region plus a coarse 16-tile square, so "Elsewhere" says where (one pocket, one cluster)
        where = site or (f"{region or '?'} ~{x // 16 * 16},{z // 16 * 16}" if x and z else region or "")
        jobs[name] = (job or "?", where)
    # quiet periods: 3 min after a reload / start
    quiet = [t for (t,) in db.execute("SELECT t FROM events WHERE t BETWEEN ? AND ? AND (msg GLOB '*hot reload: resumed*' OR msg GLOB '*army up*')", (t0 - 180, t1))]
    in_quiet = lambda t: any(0 <= t - q < 180 for q in quiet)

    groups = collections.defaultdict(lambda: {"n": 0, "bots": set(), "newest": (0, "", "")})
    for t, bot, msg in db.execute("SELECT t, bot, msg FROM events WHERE t BETWEEN ? AND ?", (t0, t1)):
        body = msg
        m = NAME.match(msg)
        who = bot
        if m: who = m.group(1).replace("TRAVEL ", "").replace("RATE ", ""); body = msg[m.end():]
        k = klass(body)
        if not k: continue
        place = ""
        d = DESK.search(msg)
        if d: place = "desk " + d.group(1); who = d.group(2)
        if not who: continue
        if who in paused: continue
        # a hot reload resets the desks' partners mid-trade: their windows sit until a watchdog closes them (fish desk,
        # 10 bots in one burst, 2026-11-19), so those count as reload noise like the relogs
        if k in ("relog-loop", "login", "wait", "wedged", "trade-watchdog", "ui-stuck", "desk-fail") and in_quiet(t): continue
        job, site = jobs.get(who, ("?", ""))
        if a.job and job.lower() != a.job.lower(): continue
        if a.bot and a.bot.lower() not in who.lower(): continue
        if a.cls and k != a.cls: continue
        qm = re.search(r"QUEST (\S+) STUCK", body)
        if qm: place = "quest " + qm.group(1)
        if not place: place = site
        detail = norm(re.sub(r"^.*?FAIL ", "", body))
        if k == "quest-stuck": detail = norm(body.split("Why:", 1)[-1].strip())
        g = groups[(job, k, place, detail)]
        g["n"] += 1; g["bots"].add(who)
        if t >= g["newest"][0]: g["newest"] = (t, who, msg)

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
            state, fs = r.get("state", ""), r.get("for_s", 0)
            idle = r.get("idle_s", 0)
            # a farm fighter in its pen is "thinking" for hours by design (exec idle, fighting): stalled only without xp/items too
            working = state == "thinking" and idle < STALL_S["thinking"]
            k = ("help-hold" if state.startswith("HELP") else "stalled" if fs > STALL_S.get(state, STALL_DEFAULT) and not working
                 else "no-progress" if idle > NO_PROGRESS_S else None)
            if k == "no-progress": state, fs = f"no xp or items for {idle // 60} min, now: {state}", idle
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
        print(json.dumps({"t": int(now), "since_min": a.since, "clusters": out})); return

    span = f"{a.since:g}–{a.until:g} min ago" if a.until else f"last {a.since:g} min"
    tot = collections.Counter()
    for (j, k, p, d), g in groups.items(): tot[k] += len(g["bots"])
    print(f"triage, {span}: {sum(g['n'] for g in groups.values())} incidents in {len(groups)} groups"
          + (f"; {len(paused)} paused bots skipped" if paused else "") + (f"; {len(quiet)} reload quiet periods" if quiet else ""))
    print("bots affected by class:", ", ".join(f"{k} {v}" for k, v in tot.most_common()))
    for l in freezes: print("FREEZE (log): " + l[:300])
    print()
    for i, c in enumerate(clusters[:a.top]):
        (j, k, p, d), g = c["groups"][0]
        bots = sorted(c["bots"])
        newest = max(g2["newest"][0] for _, g2 in c["groups"])
        print(f"{i+1:2}. [{k}] {c['job']} @ {p or '-'}: {len(bots)} bots, newest {int((now - newest) / 60)} min ago  {d}")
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
