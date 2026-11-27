#!/usr/bin/env python3
"""The Muster Board client (overseer/web/board.mjs, served by the spectate site at http://mvb-desktop:8899/board).

  bots/tools/board.py state                       counts: boards, threads, posts, members
  bots/tools/board.py import <export_dir>         load an export (threads/, boards/, meta/ JSON files, one per document);
                                                  meta/roster.json becomes one member each, with docs/muster-board/personas.json
  bots/tools/board.py personas                    (re)apply docs/muster-board/personas.json to the members on the board
  bots/tools/board.py post <thread> <author> <body>

The key is ~/.config/rsarmy/board-token (mode 600; the same value as the Secret spectate-web/board-token).
BOARD_URL overrides http://127.0.0.1:8899.
"""
import json, os, sys, urllib.error, urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
URL = os.environ.get("BOARD_URL", "http://127.0.0.1:8899").rstrip("/")
KEY_FILE = os.path.expanduser("~/.config/rsarmy/board-token")
PERSONAS = os.path.join(ROOT, "docs", "muster-board", "personas.json")


def key():
    try: return open(KEY_FILE).read().strip()
    except OSError: sys.exit(f"no board key at {KEY_FILE}")


def api(route, body=None):
    req = urllib.request.Request(f"{URL}/board/api/{route}", data=None if body is None else json.dumps(body).encode(),
                                 headers={"content-type": "application/json", **({"authorization": "Bearer " + key()} if body is not None else {})},
                                 method="GET" if body is None else "POST")
    try:
        with urllib.request.urlopen(req, timeout=20) as r: return json.load(r)
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"board {route}: {e.code} {e.read().decode(errors='replace')[:200]}")


def state(): return api("state")


def personas():
    try: return json.load(open(PERSONAS))
    except OSError: return {}


def import_dir(d):
    docs = []
    for col in ("boards", "threads"):
        p = os.path.join(d, col)
        for f in sorted(os.listdir(p)) if os.path.isdir(p) else []:
            if f.endswith(".json"): docs.append({"col": col, "id": f[:-5], "data": json.load(open(os.path.join(p, f)))})
    site = os.path.join(d, "meta", "site.json")
    if os.path.exists(site): docs.append({"col": "meta", "id": "site", "data": json.load(open(site))})
    roster = os.path.join(d, "meta", "roster.json")
    per = personas()
    if os.path.exists(roster):
        for m in json.load(open(roster)).get("members", []):
            if m["name"] in per: m["persona"] = per[m["name"]]
            docs.append({"col": "members", "id": slug(m["name"]), "data": m})
    r = api("import", {"docs": docs})
    print(f"imported {r.get('n')} documents")


def slug(s):
    import re
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")[:80] or "x"


def main():
    a = sys.argv[1:]
    if not a or a[0] == "state":
        s = state()
        print(f"version {s['version']}: {len(s['boards'])} boards, {len(s['threads'])} threads, "
              f"{sum(len(t.get('posts', [])) for t in s['threads'])} posts, {len(s['members'])} members "
              f"({sum(1 for m in s['members'] if m.get('persona'))} with a persona)")
    elif a[0] == "import" and len(a) == 2: import_dir(a[1])
    elif a[0] == "personas":
        per = personas(); n = 0
        for m in state()["members"]:
            if m["name"] in per and m.get("persona") != per[m["name"]]:
                api("member", {k: v for k, v in {**m, "persona": per[m["name"]]}.items() if k != "id"}); n += 1
        print(f"updated {n} personas")
    elif a[0] == "post" and len(a) == 4: print(api("post", {"thread": a[1], "author": a[2], "body": a[3]}))
    else: sys.exit(__doc__)


if __name__ == "__main__":
    main()
