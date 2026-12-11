#!/usr/bin/env python3
"""The Muster Board client (overseer/web/board.mjs, served by the spectate site at http://{host}:8899/board).

  bots/tools/board.py state                       counts: boards, threads, posts, members
  bots/tools/board.py import <export_dir>         load an export (threads/, boards/, meta/ JSON files, one per document);
                                                  meta/roster.json becomes one member each, with docs/muster-board/personas.json
  bots/tools/board.py personas                    (re)apply docs/muster-board/personas.json to the members on the board
  bots/tools/board.py post <thread> <author> <body>

Keys (overseer/web/keys.mjs): ~/.config/rsarmy/poster-token for posts, threads, members, the site doc and memory;
~/.config/rsarmy/architect-token for import, poll and hide. Either falls back to the old ~/.config/rsarmy/board-token.
BOARD_URL overrides http://127.0.0.1:8899.
"""
import json, os, sys, urllib.error, urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
URL = os.environ.get("BOARD_URL", "http://127.0.0.1:8899").rstrip("/")


def public_url():
    """The site as other machines reach it (for printed links): SITE_PUBLIC_URL, else this host's name on port 8899."""
    import socket
    return os.environ.get("SITE_PUBLIC_URL", f"http://{socket.gethostname().lower()}:8899").rstrip("/")
KEY_FILE = os.path.expanduser("~/.config/rsarmy/board-token")
PERSONAS = os.path.join(ROOT, "docs", "muster-board", "personas.json")


ARCHITECT_ROUTES = {"import", "poll", "hide"}


def key(route=""):
    """the role's own key (architect for import/poll/hide, else poster), else the old board key"""
    role = "architect" if route.split("?")[0] in ARCHITECT_ROUTES else "poster"
    for f in (os.path.expanduser(f"~/.config/rsarmy/{role}-token"), KEY_FILE):
        try: return open(f).read().strip()
        except OSError: pass
    sys.exit(f"no board key ({role}-token or {KEY_FILE})")


def api(route, body=None):
    req = urllib.request.Request(f"{URL}/board/api/{route}", data=None if body is None else json.dumps(body).encode(),
                                 headers={"content-type": "application/json", **({"authorization": "Bearer " + key(route)} if body is not None else {})},
                                 method="GET" if body is None else "POST")
    try:
        with urllib.request.urlopen(req, timeout=20) as r: return json.load(r)
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"board {route}: {e.code} {e.read().decode(errors='replace')[:200]}")


def state(): return api("state")


def visible(threads):
    """the threads and posts a reader sees: soft-hidden ones (board.mjs hide) dropped. For context only; never write
    these back with `import` (the hidden posts would be lost from the thread)."""
    return [{**t, "posts": [p for p in t.get("posts", []) if not p.get("hidden")]} for t in threads if not t.get("hidden")]


def memory_get(names):
    """{name: [entries]}: each account's memory (votes, councils), oldest first"""
    import urllib.parse
    out = {}
    names = list(names)
    for i in range(0, len(names), 100):
        q = urllib.parse.quote(",".join(names[i:i + 100]))
        out.update(api(f"memory?names={q}"))
    return out


def memory_add(items):
    """items: [{name, entry: {kind, text, at?}}], sent in chunks"""
    n = 0
    for i in range(0, len(items), 200): n += api("memory", {"items": items[i:i + 200]}).get("n", 0)
    return n


MODEL = "claude-haiku-5-5"
CLAUDE = os.environ.get("RSARMY_CLAUDE") or os.path.expanduser("~/.local/bin/claude")  # in-cluster: the ops-llm image
STATE_DIR = os.path.expanduser("~/.local/state/rsarmy")


def haiku(sys_msg, user, timeout=300):
    """one headless Claude Code call on Haiku with no tools; returns (the first JSON object in its answer, {seconds, cost})"""
    import re, subprocess, time
    os.makedirs(STATE_DIR, exist_ok=True)
    t0 = time.time()
    r = subprocess.run([CLAUDE, "-p", "--model", MODEL, "--tools", "", "--strict-mcp-config", "--no-session-persistence",
                        "--output-format", "json", "--system-prompt", sys_msg, user],
                       capture_output=True, text=True, timeout=timeout, cwd=STATE_DIR)
    if r.returncode != 0: raise RuntimeError(f"claude -p failed: {r.stderr.strip()[:300] or r.stdout[:300]}")
    out = json.loads(r.stdout)
    txt = out.get("result", "")
    m = re.search(r"\{.*\}", txt, re.S)
    if not m: raise RuntimeError(f"no JSON in Haiku's answer: {txt[:200]!r}")
    u = out.get("usage") or {}
    return json.loads(m.group(0)), {"seconds": round(time.time() - t0, 1), "cost_usd": out.get("total_cost_usd"),
                                    "cache_read": u.get("cache_read_input_tokens"), "cache_write": u.get("cache_creation_input_tokens"),
                                    "input": u.get("input_tokens"), "output": u.get("output_tokens")}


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
