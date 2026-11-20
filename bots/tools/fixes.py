#!/usr/bin/env python3
"""The fix ledger for every job: ship, record what should change, and let the watchdog check it live.

    bots/tools/fixes.py add --scope SCOPE --sha SHA --class CLASS --expect "TEXT" [--by NAME]
    bots/tools/fixes.py check [--grace MIN] [--all]
    bots/tools/fixes.py close SHA --verdict confirmed|regressed|superseded [--note TEXT]

SCOPE is `quest:<id>`, `job:<Job>` (e.g. job:Buyer, job:Fisher) or `bot:<Name>`. CLASS is a triage class
(bots/tools/triage.py CLASSES: path, reach, relog-loop, recover-help, trade-watchdog, …), or for a quest scope also a
quest-stuck class (path, stage-cap, loop, bank-missing, reach/op, …); `new` = a new feature or a diagnostic line.

A fix is assumed to work when it ships. `check` gives each open fix a verdict from what happened since it shipped
(plus `--grace`, default 10 min, for the reload):
  REGRESSED  an incident of that class in that scope since (a debug brief follows the line)
  CONFIRMED  quest scope: a "<quest> COMPLETE" since and no such incident; job/bot scope: ≥ 60 min of activity
             in scope since and no such incident
  PENDING    not enough evidence yet;  STALE  still PENDING after 24 h
  NOT-LIVE   no reload resumed (and no army start) since the fix: the running binary doesn't have it yet
Ledger: .tui/fixes.jsonl (append-only; `close` appends a verdict line).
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

import argparse, importlib.util, json, re, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("triage", HERE / "triage.py")
T = importlib.util.module_from_spec(spec); spec.loader.exec_module(T)
LEDGER = T.TUI / "fixes.jsonl"
STUCK = T.TUI / "quest-stuck.jsonl"

QCLASSES = [
    ("path", r"no path|no safe path|webwalk|leg \("),
    ("stage-cap", r"^stage Some\(\d+\) for \d+ min"),
    ("coins", r"coins|fare"),
    ("bank-missing", r"the bank has no"),
    ("reach/op", r"op\d (npc|loc)|take \d+|use \d+ on|walk to .* timed out"),
    ("loop", r"^loop:|livelock"),
    ("dialogue", r"dialogue|choice"),
    ("pack/shop", r"inventory space|out of stock"),
]
def qklass(why):
    for k, p in QCLASSES:
        if re.search(p, why): return k
    return "other"

def entries():
    fixes, closed = {}, {}
    if LEDGER.exists():
        for l in open(LEDGER):
            try: e = json.loads(l)
            except ValueError: continue
            (closed if "verdict" in e else fixes)[e["sha"]] = e
    return fixes, closed

def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("add")
    for f in ("--scope", "--sha", "--class", "--expect"): p.add_argument(f, required=True)
    p.add_argument("--by", default="")
    p.add_argument("--at", default="", help="X,Z[,R]: also REGRESSED by any severity ≥ 2 incident of a bot within R (16) "
                   "tiles of X,Z, whatever its job or class (pockets, doors, spots: the Waterfall chalice room fix was filed "
                   "as quest:waterfall recover-help while its regression showed as Duelist relog-loop and reach, 2026-11-19)")
    p = sub.add_parser("check"); p.add_argument("--grace", type=float, default=10); p.add_argument("--all", action="store_true")
    p = sub.add_parser("close"); p.add_argument("sha"); p.add_argument("--verdict", required=True, choices=["confirmed", "regressed", "superseded"]); p.add_argument("--note", default="")
    a = ap.parse_args()

    if a.cmd == "add":
        if not re.match(r"^(quest|job|bot):\S+", a.scope): sys.exit("--scope must be quest:<id>, job:<Job> or bot:<Name>")
        cls = getattr(a, "class")
        known = [k for k, _, _ in T.CLASSES] + [k for k, _ in QCLASSES] + ["new", "other"]
        if cls not in known: sys.exit(f"--class must be one of {sorted(set(known))}")
        e = {"t": int(time.time()), "scope": a.scope, "sha": a.sha, "class": cls, "expect": a.expect, "by": a.by}
        if a.at:
            xs = [int(v) for v in a.at.split(",")]
            e["at"] = [xs[0], xs[1], xs[2] if len(xs) > 2 else 16]
        with open(LEDGER, "a") as f: f.write(json.dumps(e) + "\n")
        print("recorded:", json.dumps(e)); return
    if a.cmd == "close":
        with open(LEDGER, "a") as f: f.write(json.dumps({"t": int(time.time()), "sha": a.sha, "verdict": a.verdict, "note": a.note}) + "\n")
        print("closed", a.sha, a.verdict); return

    fixes, closed = entries()
    todo = [e for s, e in fixes.items() if a.all or s not in closed]
    if not todo: print("no open fixes"); return
    stucks = []
    if STUCK.exists():
        for l in open(STUCK, errors="ignore"):
            try: stucks.append(json.loads(l))
            except ValueError: pass
    db = T.load_db(); now = time.time()
    jobs = {n: j for n, j in db.execute("SELECT name, job FROM snap GROUP BY name HAVING t = max(t)")}
    import subprocess
    def committed(sha, fallback):
        # the commit's own time: an entry added after the reload that shipped it still counts as live (548b1c2 read
        # NOT-LIVE though the reload before its ledger line carried it, 2026-11-19)
        try: return int(subprocess.run(["git", "-C", str(T.ROOT), "show", "-s", "--format=%ct", sha], capture_output=True, text=True, check=True).stdout.strip())
        except Exception: return fallback
    for e in sorted(todo, key=lambda e: e["t"]):
        kind, _, what = e["scope"].partition(":")
        c_t = min(committed(e["sha"], e["t"]), e["t"])
        # live from the first reload (or army start) after the commit; incidents count from then (+ grace)
        live = db.execute("SELECT min(t) FROM events WHERE t >= ? AND (msg GLOB '*hot reload: resumed*' OR msg GLOB '*army up*')", (c_t,)).fetchone()[0]
        since = (live or now) + a.grace * 60
        hits, done, active = [], 0, 0
        if kind == "quest":
            hits = [f"{s.get('bot')}: {str(s.get('why'))[:220]} | seen: {str(s.get('seen'))[:220]}" for s in stucks
                    if s.get("t", 0) >= since and s.get("quest") == what and (e["class"] in ("new", "other") or qklass(str(s.get("why", ""))) == e["class"])]
            done = db.execute("SELECT count(*) FROM events WHERE t >= ? AND msg GLOB ?", (since, f"*: QUEST {what} COMPLETE*")).fetchone()[0]
        else:
            bots = {n for n, j in jobs.items() if (j or "").lower() == what.lower()} if kind == "job" else {what}
            for t, bot, msg in db.execute("SELECT t, bot, msg FROM events WHERE t >= ?", (since,)):
                m = T.NAME.match(msg); who = m.group(1).replace("TRAVEL ", "").replace("RATE ", "") if m else bot
                d = T.DESK.search(msg)
                if d: who = d.group(2)
                if who not in bots: continue
                active = max(active, t)
                if e["class"] not in ("new", "other") and T.klass(msg[m.end():] if m else msg) == e["class"]: hits.append(msg[:300])
            done = 1 if active and active - since >= 3600 and not hits else 0
        if e.get("at"):
            ax, az, ar = e["at"]
            # each bot's latest position since the fix (snapshots, once a minute) near the spot
            near = {n for n, x, z in db.execute("SELECT name, x, y FROM snap WHERE t >= ? GROUP BY name HAVING t = max(t)", (since,))
                    if x is not None and abs(x - ax) <= ar and abs(z - az) <= ar}
            for t, bot, msg in db.execute("SELECT t, bot, msg FROM events WHERE t >= ?", (since,)):
                m = T.NAME.match(msg); who = m.group(1).replace("TRAVEL ", "").replace("RATE ", "") if m else bot
                if who in near:
                    k = T.klass(msg[m.end():] if m else msg)
                    if k and T.SEV.get(k, 0) >= 2: hits.append(f"[{k} near {ax},{az}] {msg[:260]}")
        age = (now - e["t"]) / 3600
        # (live: a refused reload kept the old binary running while three fixes counted as shipped, 2026-11-19)
        verdict = "NOT-LIVE" if not live else "REGRESSED" if hits else "CONFIRMED" if done else "STALE" if age > 24 else "PENDING"
        print(f"{verdict:9} {e['sha'][:8]} {e['scope']:18} [{e['class']}] {age:4.1f} h  incidents since: {len(hits)}  — expect: {e['expect'][:90]}")
        if hits:
            print(f"   debug brief: scope {e['scope']}, fix {e['sha'][:8]} ({e['class']}) did not hold: {len(hits)} since; newest: {hits[-1]}")

if __name__ == "__main__":
    main()
