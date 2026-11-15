#!/usr/bin/env python3
"""Print the army's pseudo family tree: the mineral-named founders and their children ("<Given> <Founder>").

    scripts/rcarmy-family.py           # whole tree, with each bot's job
    scripts/rcarmy-family.py Flint     # one family
"""
import json, os, sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
roster = json.load(open(os.path.join(root, "bots/data/rcarmy-roster.json")))
try: live = {b["name"]: b for b in json.load(open(os.path.join(root, ".tui/rcarmy.json")))["bots"]}
except Exception: live = {}
members = [m for m in roster if not m.get("retired")]
names = {m["name"] for m in members}
job = lambda n: (live.get(n) or next((m for m in members if m["name"] == n), {})).get("job", "?")
kids = {}
for m in members:
    if " " in m["name"]: kids.setdefault(m["name"].split(" ", 1)[1], []).append(m["name"])
want = sys.argv[1] if len(sys.argv) > 1 else None
founders = [m["name"] for m in members if " " not in m["name"]]
for f in founders + sorted(set(kids) - set(founders)):
    if want and f.lower() != want.lower(): continue
    mark = "" if f in names else "  (founder not in the army)"
    print(f"{f} [{job(f)}]{mark}")
    ch = sorted(kids.get(f, []))
    for i, c in enumerate(ch): print(f"  {'└─' if i == len(ch) - 1 else '├─'} {c} [{job(c)}]")
others = [m["name"] for m in members if m["name"].startswith("Geode")]
if others and not want: print(f"\nnot yet renamed: {len(others)} ({', '.join(others[:6])}{'…' if len(others) > 6 else ''})")
