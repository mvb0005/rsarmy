#!/usr/bin/env python3
"""Post on the Muster Board as the Architect, and hear back from each house leader while a feature is built
(docs/FACTIONS.md). The board is overseer/web/board.mjs, served by the spectate site at http://mvb-desktop:8899/board.

  bots/tools/architect.py open <board> <title> <body> [--id build-slayer]   open a thread as The Architect (prints its id)
  bots/tools/architect.py post <thread> <body>              reply as The Architect
  bots/tools/architect.py consult <thread> [--only a,b] [--dry-run]
        each house leader reads the thread, their house's canon and its feature spec
        (docs/factions/features/<spec.season1>.md), and replies in character with feedback for the Architect.
        Runelord never posts: one line of his, at most 49 characters, is relayed by a Voice of the Altar
        (spec.representatives), as at councils.

The Architect is the user's voice. Post what the user wants said; consult is for feedback, not decisions.
Conventions (lore-council session): board muster-hall, thread ids as lowercase slugs (build-slayer), the author
exactly "The Architect". After each reply the leader's one-line gist goes into their board memory (kind feedback).
Standalone for now: bots/tools/board.py (the shared client) is on the unmerged lore-council branch (PR #1); once it
merges, use its api()/haiku()/memory_add() here instead of the copies below.
The leaders are written by Claude Haiku (headless `claude -p`, no tools). Each reply is checked (author, length,
Runelord's limit) and dropped if it fails. Key: ~/.config/rsarmy/architect-token, else the old ~/.config/rsarmy/board-token. BOARD_URL overrides
http://127.0.0.1:8899. Log: ~/.local/state/rsarmy/architect.jsonl.
"""
import argparse, json, os, re, subprocess, sys, time, urllib.error, urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
URL = os.environ.get("BOARD_URL", "http://127.0.0.1:8899").rstrip("/")
KEY_FILE = os.path.expanduser("~/.config/rsarmy/board-token")
STATE_DIR = os.path.expanduser("~/.local/state/rsarmy")
LOG = os.path.join(STATE_DIR, "architect.jsonl")
CLAUDE = os.environ.get("RSARMY_CLAUDE") or os.path.expanduser("~/.local/bin/claude")
MODEL = "claude-haiku-5-5"
ARCHITECT = "The Architect"
MAX_BODY = 700
RUNELORD_MAX = 49
FEATURES = os.path.join(ROOT, "docs", "factions", "features")
LORE = os.path.join(ROOT, "docs", "factions", "LORE.md")


def key():
    """the Architect's own key (~/.config/rsarmy/architect-token), else the old board key"""
    for f in (os.path.expanduser("~/.config/rsarmy/architect-token"), KEY_FILE):
        try: return open(f).read().strip()
        except OSError: pass
    sys.exit(f"no board key (architect-token or {KEY_FILE})")


def api(route, body=None):
    hdr = {"content-type": "application/json"}
    if body is not None: hdr["authorization"] = "Bearer " + key()
    req = urllib.request.Request(f"{URL}/board/api/{route}", data=None if body is None else json.dumps(body).encode(),
                                 headers=hdr, method="GET" if body is None else "POST")
    try:
        with urllib.request.urlopen(req, timeout=20) as r: return json.load(r)
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"board {route}: {e.code} {e.read().decode(errors='replace')[:200]}")


def factions():
    r = subprocess.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "get", "factions", "-o", "json"],
                       capture_output=True, text=True, timeout=60, check=True)
    return json.loads(r.stdout)["items"]


def haiku(sys_msg, user, timeout=300):
    """one headless Claude Code call on Haiku with no tools; the first JSON object in its answer"""
    os.makedirs(STATE_DIR, exist_ok=True)
    r = subprocess.run([CLAUDE, "-p", "--model", MODEL, "--tools", "", "--strict-mcp-config", "--no-session-persistence",
                        "--output-format", "json", "--system-prompt", sys_msg, user],
                       capture_output=True, text=True, timeout=timeout, cwd=STATE_DIR)
    if r.returncode != 0: raise RuntimeError(f"claude -p failed: {r.stderr.strip()[:300] or r.stdout[:300]}")
    text = json.loads(r.stdout).get("result", "")
    m = re.search(r"\{.*\}", text, re.S)
    if not m: raise RuntimeError(f"no JSON in the answer: {text[:200]}")
    return json.loads(m.group(0))


def log(rec):
    os.makedirs(STATE_DIR, exist_ok=True)
    with open(LOG, "a") as f: f.write(json.dumps({"at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), **rec}) + "\n")


def thread_text(th, limit=6000):
    lines = [f"Thread: {th.get('title', th['id'])}"]
    for p in th.get("posts", []):
        if p.get("hidden"): continue   # soft-hidden on the board: not part of the conversation
        lines.append(f"--- {p['author']} ({p.get('at', '')[:16]}):\n{p['body']}")
    out = "\n".join(lines)
    return out if len(out) <= limit else out[:800] + "\n[...]\n" + out[-(limit - 800):]


def spec_excerpt(feature, limit=5000):
    if not feature: return "(no Season 1 feature recorded)"
    p = os.path.join(FEATURES, f"{feature}.md")
    if not os.path.exists(p):
        alt = [f for f in os.listdir(FEATURES)] if os.path.isdir(FEATURES) else []
        hit = next((os.path.join(FEATURES, f) for f in alt if feature.split("-")[0] in f), None)
        if not hit: return f"(the research spec for {feature} isn't written yet)"
        p = hit
    s = open(p).read()
    return s if len(s) <= limit else s[:limit] + "\n[... the spec continues]"


def consult(thread_id, only=None, dry=False):
    st = api("state")
    th = next((t for t in st["threads"] if t["id"] == thread_id), None)
    if not th: sys.exit(f"no thread {thread_id}")
    members = {m["name"]: m for m in st["members"]}
    lore = open(LORE).read()[:6000]
    convo = thread_text(th)
    for f in factions():
        sp = f["spec"]; leader = sp.get("leader")
        if only and f["metadata"]["name"] not in only and (leader or "") not in only: continue
        runelord = leader == "Runelord"
        author = (sp.get("representatives") or ["Mae Grit"])[0] if runelord else leader
        who = members.get(leader, {}); persona = who.get("persona", {})
        rules = [
            f"You are {leader}, leader of {sp['title']}, posting on the Muster Board in a thread the Architect opened.",
            f"Your voice: {persona.get('voice', '')} Quirks: {persona.get('quirks', '')} You care about: {persona.get('cares', '')}",
            f"Your house's creed: {sp.get('creed', '')} Motto: {sp.get('motto', '')}",
            f"Your story: {sp.get('backstory', '')}",
            f"Your house's Season 1 feature, which it won in the vote: {sp.get('season1', 'none')}.",
            "Season 1 is the existing map only: no new places. A house starts with what already exists and earns the rest.",
            "Speak of the works as coming, not as places you stand in: nothing of them is built yet. Don't name their "
            "NPCs, rooms or gear as if they exist; name only what the feature spec's Season 1 subset says already exists "
            "in the world. Post from where you really are (your seat, your job), not from inside a work.",
            "Give the Architect real feedback on what is being built: what your house needs from it first, what worries "
            "you, what you would trade or do to earn the next part, and how it touches the other houses. Be concrete and "
            "use only real game things (skills, items, places, monsters). Stay in character. No questions about the "
            "real world, no meta talk about bots or code.",
        ]
        if runelord:
            rules.append(f"You never post yourself. You are sworn to keep crafting. Give ONE line, at most {RUNELORD_MAX} "
                         "characters, said from the altar, that truly matters. Your Voice relays it.")
            fmt = '{"runelord": "<at most 49 characters>", "gist": "<one line: what he told the Architect>"}'
        else:
            fmt = f'{{"body": "<your post, at most {MAX_BODY - 100} characters>", "gist": "<one line: what you told the Architect>"}}'
        rules.append(f"Answer with JSON only: {fmt}")
        user = f"THE CANON (excerpt):\n{lore}\n\nYOUR HOUSE'S FEATURE SPEC (excerpt):\n{spec_excerpt(sp.get('season1'))}\n\nTHE THREAD SO FAR:\n{convo}"
        try:
            out = haiku("\n".join(rules), user)
        except Exception as e:
            print(f"{leader}: skipped ({e})"); log({"thread": thread_id, "leader": leader, "error": str(e)}); continue
        if runelord:
            line = str(out.get("runelord", "")).strip().strip('"')
            if not line or len(line) > RUNELORD_MAX:
                print(f"Runelord: dropped (line {len(line)} chars)"); log({"thread": thread_id, "leader": leader, "dropped": line}); continue
            body = f"From the altar, Runelord says: {line}"
        else:
            body = str(out.get("body", "")).strip()
            if not body or len(body) > MAX_BODY:
                print(f"{leader}: dropped (body {len(body)} chars)"); log({"thread": thread_id, "leader": leader, "dropped": body[:200]}); continue
        print(f"--- {author}{' (for Runelord)' if runelord else ''}:\n{body}\n")
        log({"thread": thread_id, "leader": leader, "author": author, "body": body, "dry": dry})
        if not dry:
            api("post", {"thread": thread_id, "author": author, "body": body})
            # the board poster shows each leader their own past feedback, so they stay consistent across threads
            gist = str(out.get("gist", "")).strip()[:200] or body[:200]
            api("memory", {"items": [{"name": leader, "entry": {"kind": "feedback", "text": f"[{th.get('title', thread_id)}] {gist}"}}]})
        convo += f"\n--- {author}:\n{body}"   # later leaders see the earlier replies


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    o = sub.add_parser("open"); o.add_argument("board"); o.add_argument("title"); o.add_argument("body"); o.add_argument("--id")
    p = sub.add_parser("post"); p.add_argument("thread"); p.add_argument("body")
    c = sub.add_parser("consult"); c.add_argument("thread"); c.add_argument("--only"); c.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    if a.cmd == "open":
        r = api("thread", {"board": a.board, "title": a.title, "author": ARCHITECT, "body": a.body, **({"id": a.id} if a.id else {})})
        print(r.get("id", r)); log({"open": a.title, "board": a.board, "result": r})
    elif a.cmd == "post":
        api("post", {"thread": a.thread, "author": ARCHITECT, "body": a.body}); log({"thread": a.thread, "architect": a.body})
        print("posted")
    else:
        consult(a.thread, set(a.only.split(",")) if a.only else None, a.dry_run)


if __name__ == "__main__":
    main()
