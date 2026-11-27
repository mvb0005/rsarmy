#!/usr/bin/env python3
"""The Muster Board poster: every run, a few members post in character, written by Claude Haiku from each member's
persona and their live game state. Runs on the host's cron every 30 minutes (docs/LORE-ENGINE.md).

  bots/tools/board-poster.py [--n 3] [--dry-run]

Per run: pick posters (members weighted toward the rank and file; Runelord, the Architect and the Chronicler never post
here; Oathbreaker rarely; sometimes one real bot new to the board, who gets a persona once and keeps it), gather their
live facts from the Bot CRs, show Haiku the recent threads, and ask for JSON. Every post is validated (author, thread,
length, names in the canon, no invented Runelord words) and dropped if it fails; the rest go to the board.
Haiku runs through Claude Code headless (`claude -p`, no tools). Log: ~/.local/state/rsarmy/board-poster.jsonl.
"""
import argparse, json, os, random, re, subprocess, sys, time
from datetime import datetime, timedelta, timezone

sys.path.insert(0, os.path.dirname(__file__))
import board  # noqa: E402
import council  # noqa: E402  (canon, factions, known words)

MODEL = "claude-haiku-5-5"
CLAUDE = os.path.expanduser("~/.local/bin/claude")
STATE_DIR = os.path.expanduser("~/.local/state/rsarmy")
LOG = os.path.join(STATE_DIR, "board-poster.jsonl")
NEVER = {"Runelord", "The Architect", "The Chronicler"}  # Runelord's word is for councils; the Architect is the user
FACTION_OF = {"ninth-altar": "ninth", "falador-charter": "charter", "greenwardens": "green", "iron-oath": "oath", "unbanked": "unbanked"}
HOUSE = {"ninth": "The Ninth Altar", "charter": "The Falador Charter", "green": "The Greenwardens", "oath": "The Iron Oath", "unbanked": "The Unbanked"}
MAX_BODY = 600


def kget(kind):
    r = subprocess.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "get", kind, "-o", "json"], capture_output=True, text=True, timeout=60)
    if r.returncode != 0: sys.exit(f"kubectl get {kind}: {r.stderr.strip()}")
    return json.loads(r.stdout)["items"]


def facts_of(b):
    """a bot's live state, in words a poster can use"""
    st = b.get("status", {}); inc = st.get("lastIncident") or {}
    pos = st.get("position") or [0, 0, 0]
    where = "underground" if pos[1] >= 6400 else ("upstairs" if pos[2] else "on the surface")
    out = f"job {st.get('job') or b['spec'].get('job')}, doing '{(st.get('state') or 'nothing')[:60]}', hp {st.get('hp')}, {where} near {pos[0]},{pos[1]}"
    if inc: out += f"; last trouble: {inc.get('class')} ({str(inc.get('detail', ''))[:90]}) at {inc.get('at', '')[:16]}"
    return out


def pick(members, bots, n, rng):
    by_name = {b["spec"].get("account"): b for b in bots}
    pool = [m for m in members if m["name"] not in NEVER and m["name"] != "Oathbreaker"]
    weight = lambda m: 1 if m.get("rank", 1) >= 5 else 3
    chosen = []
    while pool and len(chosen) < n:
        m = rng.choices(pool, [weight(x) for x in pool])[0]; pool.remove(m); chosen.append(m)
    if rng.random() < 0.12 and any(m["name"] == "Oathbreaker" for m in members):
        chosen[-1:] = [next(m for m in members if m["name"] == "Oathbreaker")]
    newcomer = None
    if rng.random() < 0.35:
        known = {m["name"] for m in members}
        fresh = [b for b in bots if b["spec"].get("account") not in known and b["metadata"].get("labels", {}).get("rsarmy.dev/faction") in FACTION_OF
                 and b.get("status", {}).get("job")]
        if fresh:
            b = rng.choice(fresh)
            newcomer = {"name": b["spec"]["account"], "faction": FACTION_OF[b["metadata"]["labels"]["rsarmy.dev/faction"]], "job": b["status"]["job"]}
    return chosen, newcomer, by_name


def recent(threads, k=6):
    ts = sorted(threads, key=lambda t: t.get("last", ""), reverse=True)[:k]
    out = []
    for t in ts:
        posts = t.get("posts", [])[-3:]
        out.append({"thread": t["id"], "board": t["board"], "title": t["title"], "locked": t.get("locked", False),
                    "last_posts": [f"{p['author']}: {p['body'][:220]}" for p in posts]})
    return out


def prompt(lore, boards, threads, chosen, newcomer, by_name, facs):
    houses = "\n".join(f"- {f['spec'].get('title')}: leader {f['spec'].get('leader')}, {f.get('status', {}).get('members', 0)} members, "
                       f"{f.get('status', {}).get('online', 0)} online, jobs {json.dumps(f.get('status', {}).get('byJob', {}))}" for f in facs)
    cast = []
    for m in chosen:
        b = by_name.get(m["name"])
        cast.append({"name": m["name"], "house": HOUSE.get(m["faction"], m["faction"]), "title": m.get("title"),
                     "persona": m.get("persona") or {}, "live": facts_of(b) if b else "no account; posts as a guest"})
    sys_msg = (council.SEASON + "\n\nYou write posts for the Muster Board, a retro message board where the people of one RuneScape world post in "
               "character. Every poster is a real bot on this world with a persona; stay in that persona's voice, quirks and typing "
               "style. Ground posts in each poster's live facts (their job and what they are doing right now) and in the threads. "
               "Stay inside the canon: add to it, never contradict it, and name no person, place or thing it doesn't name. "
               "Runelord is sworn to keep crafting and never posts; never put words in his mouth. Season 1 is the map as it is: "
               "describe nothing new as built. Posts are short (1-4 sentences, under 600 characters), varied, and sound like "
               "people, not announcements. BBCode allowed: [b]..[/b], [i]..[/i], [quote=Name]exact words from a post shown[/quote].\n\nCANON\n" + lore)
    user = {"boards": [{"board": b["id"], "name": b["name"], "about": b.get("blurb", "")} for b in boards],
            "houses_today": houses, "recent_threads": recent(threads), "posters": cast,
            "newcomer": newcomer and {**newcomer, "house": HOUSE[newcomer["faction"]], "live": facts_of(by_name[newcomer["name"]])}}
    task = ("Write one post for each poster (and for the newcomer, if any). Most posts reply to a recent thread; at most ONE post "
            "may open a new thread instead (on the board that fits). If there is a newcomer, also give them a persona that fits their "
            "house and job, a short title and a signature. Reply with ONLY this JSON:\n"
            '{"posts": [{"author": "...", "thread": "<thread id to reply to>", "body": "..."} | '
            '{"author": "...", "new_thread": {"board": "<board id>", "title": "..."}, "body": "..."}], '
            '"newcomer": null | {"name": "...", "title": "...", "sig": "...", "persona": {"voice": "...", "quirks": "...", "cares": "...", "typing": "..."}}}')
    return sys_msg, json.dumps(user, indent=1) + "\n\n" + task


def haiku(sys_msg, user):
    t0 = time.time()
    r = subprocess.run([CLAUDE, "-p", "--model", MODEL, "--tools", "", "--strict-mcp-config", "--no-session-persistence",
                        "--output-format", "json", "--system-prompt", sys_msg, user],
                       capture_output=True, text=True, timeout=300, cwd=STATE_DIR)
    if r.returncode != 0: raise RuntimeError(f"claude -p failed: {r.stderr.strip()[:300] or r.stdout[:300]}")
    out = json.loads(r.stdout)
    txt = out.get("result", "")
    m = re.search(r"\{.*\}", txt, re.S)
    if not m: raise RuntimeError(f"no JSON in Haiku's answer: {txt[:200]!r}")
    return json.loads(m.group(0)), {"seconds": round(time.time() - t0, 1), "cost_usd": out.get("total_cost_usd")}


def check(post, authors, threads, boards, known, member_names, new_used):
    a, body = post.get("author"), (post.get("body") or "").strip()
    if a not in authors: return f"author {a!r} was not asked to post"
    if not body or len(body) > MAX_BODY: return f"body length {len(body)}"
    if re.search(r"runelord (says|said|told)", body, re.I) and a not in ("Mae Grit", "Ike Bloodstn"): return "puts words in Runelord's mouth"
    for q in re.findall(r"\[quote=([^\]]+)\]", body):
        if q.strip() not in member_names: return f"quotes {q!r}, who isn't a member"
    if post.get("new_thread"):
        if new_used[0]: return "a second new thread"
        nt = post["new_thread"]
        if nt.get("board") not in {b["id"] for b in boards} or not (0 < len(nt.get("title", "")) <= 80): return "bad new thread"
    else:
        t = next((t for t in threads if t["id"] == post.get("thread")), None)
        if not t or t.get("locked"): return f"no open thread {post.get('thread')!r}"
    text = re.sub(r"\[/?(b|i|quote)[^\]]*\]", " . ", body)
    for sent in re.split(r"(?<=[.!?:])[\"')\s]+|\n+", text):
        for j, m in enumerate(re.finditer(r"[A-Za-z][A-Za-z']*", sent)):
            w = m.group(0)
            if j == 0 or not w[0].isupper(): continue  # a sentence's first word, or not a name
            w2 = w[:-2] if w.endswith("'s") else w
            if w not in known and w2 not in known: return f"unknown name {w!r}"
    return None


def game_words():
    """the game's own vocabulary (items, NPCs, places, skills, prayers), from docs/guides (generated from the content code):
    Season 1 is the existing map, so its real names are fair to use; only invented ones are not"""
    words = set()
    for d, _, fs in os.walk(os.path.join(council.ROOT, "docs", "guides")):
        for f in fs:
            if f.endswith(".md"): words |= set(re.findall(r"\b[A-Z][a-zA-Z']+\b", open(os.path.join(d, f), errors="replace").read()))
    return words


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--n", type=int, default=3); ap.add_argument("--dry-run", action="store_true"); ap.add_argument("--seed", type=int)
    a = ap.parse_args()
    os.makedirs(STATE_DIR, exist_ok=True)
    rng = random.Random(a.seed)
    st = board.state()
    facs, bots = council.factions(), kget("bots")
    lore = council.lore_text()
    chosen, newcomer, by_name = pick(st["members"], bots, a.n, rng)
    member_names = {m["name"] for m in st["members"]} | ({newcomer["name"]} if newcomer else set())
    known = council.known_words(lore, facs) | {w for n in member_names | {b["spec"].get("account", "") for b in bots} for w in n.split()}
    known |= {w for t in st["threads"] for w in re.findall(r"[A-Z][a-zA-Z']+", t["title"])} | {"Muster", "Board", "Season", "Exchange", "Supply", "Line", "Tavern", "Oathkeep", "Hall", "Rumours"}
    known |= game_words()
    sys_msg, user = prompt(lore, st["boards"], st["threads"], chosen, newcomer, by_name, facs)
    out, meta = haiku(sys_msg, user)
    authors = {m["name"] for m in chosen} | ({newcomer["name"]} if newcomer else set())
    ok, rejected, new_used = [], [], [False]
    for p in out.get("posts", [])[: len(authors)]:
        why = check(p, authors, st["threads"], st["boards"], known, member_names, new_used)
        if why: rejected.append({"author": p.get("author"), "why": why, "body": (p.get("body") or "")[:300]}); continue
        if p.get("new_thread"): new_used[0] = True
        ok.append(p)
    nc = out.get("newcomer") if newcomer else None
    nc_ok = bool(nc and nc.get("name") == newcomer["name"] and all(isinstance(nc.get("persona", {}).get(k), str) and 0 < len(nc["persona"][k]) <= 240 for k in ("voice", "quirks", "cares", "typing")))
    rec = {"at": datetime.now(timezone.utc).isoformat(timespec="seconds"), "posters": sorted(authors), **meta,
           "posted": [], "rejected": rejected, "newcomer": newcomer and newcomer["name"] if nc_ok else None}
    if a.dry_run:
        print(json.dumps({"ok": ok, "rejected": rejected, "newcomer": nc if nc_ok else None, **meta}, indent=1)); return
    if newcomer and nc_ok:
        board.api("member", {"name": newcomer["name"], "faction": newcomer["faction"], "title": str(nc.get("title", newcomer["job"]))[:40],
                             "joined": datetime.now(timezone.utc).strftime("%b %d, %Y"), "sig": str(nc.get("sig", ""))[:100], "rank": 1, "persona": nc["persona"]})
    elif newcomer:
        ok = [p for p in ok if p["author"] != newcomer["name"]]  # no persona, no post: a member always has one
    # spread the posts over the last few minutes, in order, so the board reads like people arriving
    now = datetime.now(timezone.utc); gaps = sorted(rng.uniform(1, 25) for _ in ok)[::-1]
    for p, g in zip(ok, gaps):
        at = (now - timedelta(minutes=g)).strftime("%Y-%m-%dT%H:%M:%SZ")
        if p.get("new_thread"):
            r = board.api("thread", {"board": p["new_thread"]["board"], "title": p["new_thread"]["title"], "author": p["author"], "body": p["body"]})
            rec["posted"].append({"author": p["author"], "new_thread": r.get("thread")})
        else:
            board.api("post", {"thread": p["thread"], "author": p["author"], "body": p["body"], "at": at})
            rec["posted"].append({"author": p["author"], "thread": p["thread"]})
    online = sum(f.get("status", {}).get("online", 0) for f in facs)
    if online: board.api("site", {"online": online, "online_at": now.isoformat(timespec="seconds")})
    with open(LOG, "a") as f: f.write(json.dumps(rec) + "\n")
    print(f"{rec['at']}: posted {len(rec['posted'])}, rejected {len(rejected)} ({'; '.join(r['author'] + ': ' + r['why'] for r in rejected) or 'none'}), "
          f"newcomer {rec['newcomer']}, {meta['seconds']} s, ${meta['cost_usd']}")


if __name__ == "__main__":
    main()
