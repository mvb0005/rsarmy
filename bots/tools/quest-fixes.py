#!/usr/bin/env python3
"""The quest fix ledger: questers ship and record what their fix should change; the watchdog checks it live.

    bots/tools/quest-fixes.py add --quest ID --sha SHA --class CLASS --expect "TEXT" [--by NAME]
    bots/tools/quest-fixes.py check [--grace MIN] [--all]
    bots/tools/quest-fixes.py close SHA --verdict confirmed|regressed|superseded [--note TEXT]

A fix is assumed to work when it ships (no live validation in the quester). `check` gives each open fix a verdict
from what the Steels did since it shipped (plus `--grace` minutes, default 10, for the reload):
  REGRESSED  a STUCK of the same quest and class (.tui/quest-stuck.jsonl) since: a debug brief is printed
  CONFIRMED  at least one "<quest> COMPLETE" (rcarmy events, via scripts/q's metrics.db) since, and no same-class STUCK
  PENDING    neither yet (no Steel has reached it); after 24 h it reads STALE
Ledger: .tui/quest-fixes.jsonl (append-only; `close` appends a verdict line).
"""
import argparse, importlib.util, json, re, sqlite3, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LEDGER = ROOT / ".tui/quest-fixes.jsonl"
STUCK = ROOT / ".tui/quest-stuck.jsonl"

def load_q():
    spec = importlib.util.spec_from_file_location("q", ROOT / "bots/tools/q.py")
    q = importlib.util.module_from_spec(spec); spec.loader.exec_module(q)
    return q

# the same classes as quest-stuck.py (keep in step)
CLASSES = [
    ("path", r"no path|no safe path|webwalk|leg \("),
    ("stage-cap", r"^stage Some\(\d+\) for \d+ min"),
    ("coins", r"coins|fare"),
    ("bank-missing", r"the bank has no"),
    ("reach/op", r"op\d (npc|loc)|take \d+|use \d+ on|walk to .* timed out"),
    ("loop", r"^loop:|livelock"),
    ("dialogue", r"dialogue|choice"),
    ("pack/shop", r"inventory space|out of stock"),
]
def klass(why):
    for k, p in CLASSES:
        if re.search(p, why): return k
    return "other"

def entries():
    fixes, closed = {}, {}
    if LEDGER.exists():
        for l in open(LEDGER):
            try: e = json.loads(l)
            except ValueError: continue
            if "verdict" in e: closed[e["sha"]] = e
            else: fixes[e["sha"]] = e
    return fixes, closed

ap = argparse.ArgumentParser()
sub = ap.add_subparsers(dest="cmd", required=True)
a_add = sub.add_parser("add")
for f in ("--quest", "--sha", "--class", "--expect"): a_add.add_argument(f, required=True)
a_add.add_argument("--by", default="")
a_chk = sub.add_parser("check"); a_chk.add_argument("--grace", type=float, default=10); a_chk.add_argument("--all", action="store_true")
a_cls = sub.add_parser("close"); a_cls.add_argument("sha"); a_cls.add_argument("--verdict", required=True, choices=["confirmed", "regressed", "superseded"]); a_cls.add_argument("--note", default="")
a = ap.parse_args()

if a.cmd == "add":
    names = [k for k, _ in CLASSES] + ["other", "new"]
    if getattr(a, "class") not in names: sys.exit(f"--class must be one of {names}")
    e = {"t": int(time.time()), "quest": a.quest, "sha": a.sha, "class": getattr(a, "class"), "expect": a.expect, "by": a.by}
    with open(LEDGER, "a") as f: f.write(json.dumps(e) + "\n")
    print("recorded:", json.dumps(e))
    sys.exit(0)

if a.cmd == "close":
    with open(LEDGER, "a") as f: f.write(json.dumps({"t": int(time.time()), "sha": a.sha, "verdict": a.verdict, "note": a.note}) + "\n")
    print("closed", a.sha, a.verdict); sys.exit(0)

# check
fixes, closed = entries()
open_ = [e for s, e in fixes.items() if a.all or s not in closed]
if not open_: print("no open fixes"); sys.exit(0)
stucks = []
if STUCK.exists():
    for l in open(STUCK, errors="ignore"):
        try: stucks.append(json.loads(l))
        except ValueError: pass
q = load_q()
db = sqlite3.connect(q.DB); db.executescript(q.SCHEMA); q.ingest(db)
now = time.time()
for e in sorted(open_, key=lambda e: e["t"]):
    since = e["t"] + a.grace * 60
    same = [s for s in stucks if s.get("t", 0) >= since and s.get("quest") == e["quest"] and (e["class"] in ("new", "other") or klass(str(s.get("why", ""))) == e["class"])]
    done = db.execute("SELECT count(*) FROM events WHERE t >= ? AND msg GLOB ?", (since, f"*Steel: QUEST {e['quest']} COMPLETE*")).fetchone()[0]
    age = (now - e["t"]) / 3600
    verdict = "REGRESSED" if same else "CONFIRMED" if done else "STALE" if age > 24 else "PENDING"
    print(f"{verdict:9} {e['sha'][:8]} {e['quest']:13} [{e['class']}] {age:4.1f} h  COMPLETE since: {done}  same-class STUCK since: {len(same)}  — expect: {e['expect'][:100]}")
    if same:
        s = max(same, key=lambda s: s.get("t", 0))
        print(f"   debug brief: quest {e['quest']}, fix {e['sha'][:8]} ({e['class']}) did not hold. {len(same)} STUCK since; newest, "
              f"{s.get('bot')}: {str(s.get('why'))[:220]} | seen: {str(s.get('seen'))[:220]}")
