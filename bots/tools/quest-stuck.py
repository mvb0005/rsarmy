#!/usr/bin/env python3
"""Summarise the live quester's STUCK reports (.tui/quest-stuck.jsonl, one line per report from quest/role.rs).

    bots/tools/quest-stuck.py [--since MIN] [--quest ID] [--bot NAME] [--examples N]

Groups reports by quest and by normalised reason (numbers → N), newest example per group, each line cut to 300
characters, so a triage pass costs a screenful instead of a log grep. The reason classes are the quest skill's
failure catalog (.claude/skills/quest/failures.md).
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

import argparse, collections, json, re, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ap = argparse.ArgumentParser()
ap.add_argument("--since", type=float, default=120, help="minutes back (default 120; 0 = all)")
ap.add_argument("--quest"); ap.add_argument("--bot")
ap.add_argument("--examples", type=int, default=1)
ap.add_argument("--file", default=str(ROOT / ".tui/quest-stuck.jsonl"))
a = ap.parse_args()

# catalog class for a reason (first match wins); keep in step with failures.md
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

cut = time.time() - a.since * 60 if a.since else 0
rows = []
for line in open(a.file, errors="ignore"):
    try: e = json.loads(line)
    except ValueError: continue
    if e.get("t", 0) < cut: continue
    if a.quest and e.get("quest") != a.quest: continue
    if a.bot and a.bot.lower() not in str(e.get("bot", "")).lower(): continue
    rows.append(e)

print(f"{len(rows)} STUCK reports" + (f" in the last {a.since:g} min" if a.since else ""))
by_class = collections.Counter(klass(str(e.get("why", ""))) for e in rows)
print("by class:", ", ".join(f"{k} {v}" for k, v in by_class.most_common()))
print("by quest:", ", ".join(f"{k} {v}" for k, v in collections.Counter(e.get("quest") for e in rows).most_common()))
groups = collections.defaultdict(list)
for e in rows:
    why = str(e.get("why", ""))
    groups[(e.get("quest"), klass(why), re.sub(r"\d+", "N", why)[:90])].append(e)
print()
for (q, k, norm), es in sorted(groups.items(), key=lambda kv: -len(kv[1]))[:15]:
    bots = sorted({str(x.get("bot", "")).split()[0] for x in es})
    print(f"{len(es):4} {q:14} [{k}] {norm}  — {', '.join(bots[:6])}{'…' if len(bots) > 6 else ''}")
    for x in sorted(es, key=lambda x: -x.get("t", 0))[:a.examples]:
        ago = (time.time() - x.get("t", 0)) / 60
        print(f"       {ago:5.0f} min ago {x.get('bot')}: {str(x.get('why'))[:300]}")
        print(f"       seen: {str(x.get('seen'))[:300]}")
