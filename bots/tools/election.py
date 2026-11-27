#!/usr/bin/env python3
"""Season 1's vote: every account scores every candidate feature of every faction, and each faction gets the feature
the whole world scored highest for it. Fair by construction: no house decides its own reward alone.

  bots/tools/election.py run [--limit N] [--jobs 8]   one Haiku agent per account (resumes: voters already in the
                                                      ballot file are skipped)
  bots/tools/election.py tally                       the results, by faction and by voting house
  bots/tools/election.py post                        the results thread on the Muster Board

The candidates are each Faction's spec.covets. Every agent gets the SAME system prompt (Season 1, the canon, the houses'
relations, the full ballot): Claude caches that prefix across all of them. Each adds only its own voter card (name,
house, job, live state, and persona if it has one on the board). An agent scores each feature 0-5 for how much it wants
that faction to get it, as a member of its own house, and gives one line of why.
Ballots: bots/data/elections/season1/ballots.jsonl (one JSON line per voter). Results: results.json beside it.
"""
import argparse, itertools, json, os, random, sys, threading
from concurrent.futures import ThreadPoolExecutor, as_completed
from datetime import datetime, timezone

sys.path.insert(0, os.path.dirname(__file__))
import board  # noqa: E402
import council  # noqa: E402

ELECTION = "season1-v2"   # season1 (the first vote) was voided by the user: its candidates weren't real RuneScape features
DIR = os.path.join(council.ROOT, "bots", "data", "elections", ELECTION)
BALLOTS = os.path.join(DIR, "ballots.jsonl")
RESULTS = os.path.join(DIR, "results.json")
FACTION_OF = {"ninth-altar": "ninth", "falador-charter": "charter", "greenwardens": "green", "iron-oath": "oath", "unbanked": "unbanked"}
# The candidates: real RuneScape features released after our rev-274 snapshot (2004) and absent from its content (checked:
# PlayerStat has no Slayer/Farming/Construction/Hunter, no essence pouches, no Abyss, Barrows, Fight Cave or exchange).
# Dates and mechanics from the OSRS wiki (2026-11-27); each is added faithfully to its real later implementation.
# Castle Wars (Dec 2004) is in (user, 2026-11-27): its arena and locs are already in our cache, only the minigame is missing,
# so it is likely the lowest lift of all.
CANDIDATES = {
    "ninth-altar": ["abyss", "astral-altar", "death-altar"],
    "falador-charter": ["grand-exchange", "construction", "clan-chat"],
    "greenwardens": ["farming", "hunter", "fairy-rings"],
    "iron-oath": ["slayer", "barrows", "fight-cave"],
    "unbanked": ["bounty-hunter", "clan-wars", "castle-wars"],
}
FEATURES = {
    "abyss": "The Abyss and essence pouches (June 2005, Enter the Abyss): the Mage of Zamorak in the Wilderness teleports you to the Abyss, whose inner ring has rifts to every runic altar; pouches carry extra essence and degrade with use.",
    "astral-altar": "The Astral altar (July 2006, Lunar Diplomacy): a runic altar on Lunar Isle; astral runes need 40 Runecraft and the quest, and the altar switches you to the Lunar spellbook.",
    "death-altar": "The Death altar (October 2005, Mourning's End Part II): a runic altar in the Temple of Light; death runes need 65 Runecraft and the quest.",
    "grand-exchange": "The Grand Exchange (2007): a trading post in Varrock where players place buy and sell offers in a few slots, and offers match without the two players meeting.",
    "construction": "Construction (May 2006): a skill; buy a player-owned house from an estate agent and build rooms and furniture from planks and materials with a hammer and saw.",
    "clan-chat": "Clan Chat (August 2007): a clan-only chat channel with ranks, heard by every member wherever they are.",
    "farming": "Farming (July 2005): a skill; plant seeds in farming patches, crops grow in real time even offline, and you harvest them for produce and XP, protecting them from disease.",
    "hunter": "Hunter (November 2006): a skill; catch creatures with traps, nets and snares, each creature needing a Hunter level.",
    "fairy-rings": "Fairy rings (July 2006, Fairytale Part II): a network of teleport rings reached by three-letter codes, with a dramen or lunar staff.",
    "slayer": "Slayer (January 2005): a skill; a Slayer Master assigns a task by combat level, kills on task give Slayer XP, and some monsters need a Slayer level or special gear.",
    "barrows": "Barrows (May 2005): crypts in Morytania (after Priest in Peril); fight the six brothers and loot the chest for Barrows equipment.",
    "fight-cave": "The TzHaar Fight Cave (October 2005): a minigame of 63 waves of TzHaar monsters ending with TzTok-Jad; tokkul per wave and the fire cape for killing Jad.",
    "bounty-hunter": "Bounty Hunter (December 2007): a PvP minigame in a Wilderness crater; you are given a target, earn points for killing it, and risk your items when you die.",
    "clan-wars": "Clan Wars (December 2007): clan-chat channels challenge each other to battles in arenas under set rules (kill counts, last team standing); a safe PvP activity.",
    "blast-furnace": "The Blast Furnace (August 2005, The Giant Dwarf started): a minigame in Keldagrim that smelts ore into bars in bulk with half the coal of a normal furnace; players keep it running together by pedalling the conveyor, pumping, stoking the stove and repairing it. Entry costs 2,500 coins per 10 minutes, free at Smithing 60.",
    "castle-wars": "Castle Wars (December 2004): two teams, Saradomin and Zamorak, try to steal the enemy flag and bring it back to their own castle in 20-minute games; dying loses no items. The arena already stands on our map; only the game is missing.",
}
lock = threading.Lock()

# A scoped re-vote: one faction's feature again, with its own poll and thread (election.py --scope <name> <cmd>).
# charter (user, 2026-11-27): the Grand Exchange won, but "it rewards having coins a bit too much"; the Blast Furnace
# (wiki: Aug 2005, absent from rev 274) takes its place on the ballot.
SCOPES = {
    "charter": {"election": "season1-v2-charter", "poll": "season1-v2-charter", "thread": "the-vote-charter", "only": ["falador-charter"],
                "candidates": {"falador-charter": ["blast-furnace", "construction", "clan-chat"]},
                "thread_title": "The Vote: the Charter again", "poll_title": "Season 1: the Charter's feature (re-vote)", "label": "the Charter re-vote",
                "note": "The Architect has struck the Grand Exchange from the Charter's ballot: it rewards holding coins more than doing the work, "
                        "and this season is about work. The Blast Furnace takes its place. Only the Charter's feature is on this ballot."},
}
ONLY, NOTE = [], ""
THREAD_TITLE, POLL_TITLE, VOTE_LABEL = "The Vote: one real feature for each house", "Season 1: one real feature for each house", "the Season 1 vote"


def configure(scope):
    """switch every path and name to a scoped re-vote"""
    global ELECTION, DIR, BALLOTS, RESULTS, REMEMBERED, POLL, THREAD, ONLY, NOTE, THREAD_TITLE, POLL_TITLE, VOTE_LABEL
    s = SCOPES[scope]
    ELECTION = s["election"]; DIR = os.path.join(council.ROOT, "bots", "data", "elections", ELECTION)
    BALLOTS = os.path.join(DIR, "ballots.jsonl"); RESULTS = os.path.join(DIR, "results.json"); REMEMBERED = os.path.join(DIR, "remembered.json")
    POLL, THREAD, ONLY, NOTE = s["poll"], s["thread"], s["only"], s["note"]
    THREAD_TITLE, POLL_TITLE, VOTE_LABEL = s["thread_title"], s["poll_title"], s["label"]
    CANDIDATES.update(s["candidates"])


def factions_and_voters():
    facs = council.factions()
    bots = [b for b in board_kget("bots") if b["metadata"].get("labels", {}).get("rsarmy.dev/faction") in FACTION_OF]
    members = {m["name"]: m for m in board.state()["members"]}
    voters = []
    for b in bots:
        name = b["spec"].get("account"); st = b.get("status", {})
        voters.append({"name": name, "house": b["metadata"]["labels"]["rsarmy.dev/faction"], "job": st.get("job") or b["spec"].get("job"),
                       "doing": (st.get("state") or "")[:60], "hp": st.get("hp"), "persona": (members.get(name) or {}).get("persona")})
    return facs, sorted(voters, key=lambda v: v["name"])


def board_kget(kind):
    import subprocess
    r = subprocess.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "get", kind, "-o", "json"], capture_output=True, text=True, timeout=60)
    if r.returncode != 0: sys.exit(f"kubectl get {kind}: {r.stderr.strip()}")
    return json.loads(r.stdout)["items"]


def ballot_of(facs):
    if ONLY: facs = [f for f in facs if f["metadata"]["name"] in ONLY]
    return [{"faction": f["metadata"]["name"], "title": f["spec"]["title"], "leader": f["spec"].get("leader"),
             "members": f.get("status", {}).get("members", 0),
             "features": [{"id": c, "what": FEATURES[c]} for c in CANDIDATES.get(f["metadata"]["name"], [])]} for f in facs]


def system_prompt(lore, ballot):
    """identical for every voter, so it is cached once and read by all 490"""
    return (council.SEASON + ("\n\n" + NOTE if NOTE else "") + "\n\nThe Architect has called a vote. Every account in the world scores EVERY candidate feature for EVERY "
            "faction, so that no house decides its own reward alone. You are one voter. Score each feature 0-5: how much you "
            "want THAT faction to receive it, as a member of your own house with your own job, thinking of the houses' relations "
            "below (a feature for a rival can help or hurt you; a feature for an ally can help you too). Be honest and in "
            "character; do not give everything the same score.\n\nCANON\n" + lore + "\n\nTHE BALLOT\n" + json.dumps(ballot, indent=1) +
            '\n\nReply with ONLY this JSON: {"scores": {"<faction>": {"<feature id>": <0-5>, ...}, ...}, "why": "<one sentence, in your voice>"}')


def card(v):
    c = {"you": v["name"], "your_house": v["house"], "your_job": v["job"], "doing_now": v["doing"], "hp": v["hp"]}
    if v["persona"]: c["your_persona"] = v["persona"]
    if v.get("memory"): c["your_memory"] = [e["text"] for e in v["memory"][-5:]]
    return "Your voter card:\n" + json.dumps(c, indent=1) + "\nCast your ballot."


def valid(out, ballot):
    s = out.get("scores")
    if not isinstance(s, dict): return None
    clean = {}
    for f in ballot:
        row = s.get(f["faction"]);
        if not isinstance(row, dict): return None
        clean[f["faction"]] = {}
        for feat in f["features"]:
            x = row.get(feat["id"])
            if not isinstance(x, (int, float)) or not 0 <= x <= 5: return None
            clean[f["faction"]][feat["id"]] = int(round(x))
    return clean


def done_voters():
    if not os.path.exists(BALLOTS): return set()
    return {json.loads(l)["name"] for l in open(BALLOTS) if l.strip()}


def vote(v, sys_msg, ballot):
    for attempt in (1, 2):
        try:
            out, meta = board.haiku(sys_msg, card(v), timeout=240)
            scores = valid(out, ballot)
            if scores:
                return {"name": v["name"], "house": v["house"], "job": v["job"], "at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
                        "scores": scores, "why": str(out.get("why", ""))[:240],
                        "persona": bool(v["persona"]), "attempt": attempt, **meta}
        except Exception as e:
            meta = {"error": str(e)[:200]}
    return {"name": v["name"], "house": v["house"], "job": v["job"], "abstained": True, **meta}


def run(a):
    os.makedirs(DIR, exist_ok=True)
    facs, voters = factions_and_voters()
    ballot = ballot_of(facs)
    sys_msg = system_prompt(council.lore_text(), ballot)
    json.dump({"election": ELECTION, "ballot": ballot, "system_prompt_chars": len(sys_msg)}, open(os.path.join(DIR, "ballot.json"), "w"), indent=1)
    todo = [v for v in voters if v["name"] not in done_voters()]
    if a.limit: todo = todo[:a.limit]
    mem = board.memory_get(v["name"] for v in todo)
    for v in todo: v["memory"] = mem.get(v["name"], [])
    print(f"{len(voters)} voters, {len(voters) - len(todo) if not a.limit else len(done_voters())} already voted, {len(todo)} to go, {a.jobs} at a time", flush=True)
    cost = 0.0; n = 0; reads = 0
    live = poll_open() is not None; buf = []
    if live: print(f"casting into the forum poll {POLL} as ballots land", flush=True)
    # the first agent alone writes the shared prefix into the cache; the rest then read it instead of each writing it
    warm = [ex_done for ex_done in [vote(todo[0], sys_msg, ballot)]] if todo else []
    with ThreadPoolExecutor(a.jobs) as ex:
        futs = [ex.submit(vote, v, sys_msg, ballot) for v in todo[1:]]
        # lazily, so each ballot is written the moment it lands (a list here waited for all of them)
        for fut in itertools.chain(warm, as_completed(futs)):
            r = fut if isinstance(fut, dict) else fut.result(); n += 1
            with lock:
                with open(BALLOTS, "a") as f: f.write(json.dumps(r) + "\n")
                if live:
                    buf.append(r)
                    if len(buf) >= 16: push(buf); buf = []
            cost += r.get("cost_usd") or 0; reads += r.get("cache_read") or 0
            if n % 25 == 0 or n == len(todo) or r.get("abstained"):
                print(f"  {n}/{len(todo)}  ${cost:.3f}  cache-read tokens {reads}  last: {r['name']} ({r['house']})"
                      + (f" ABSTAINED: {r.get('error', 'invalid ballot')}" if r.get("abstained") else f": {r.get('why', '')[:90]}"), flush=True)
    if live and buf: push(buf)
    print(f"done: {n} ballots, ${cost:.3f}")


SHORT = {"falador-charter": "the Charter", "ninth-altar": "the Ninth Altar", "greenwardens": "the Greenwardens", "iron-oath": "the Iron Oath", "unbanked": "the Unbanked"}
REMEMBERED = os.path.join(DIR, "remembered.json")


def blurb(r):
    """what an account remembers of its vote: its top pick for each faction, and its own reason"""
    picks = []
    for fac, row in r["scores"].items():
        best = max(row.values()); top = [k for k, x in row.items() if x == best]
        picks.append(f"for {SHORT.get(fac, fac)} {' or '.join(t.replace('-', ' ') for t in top)} ({best}/5)")
    return f"In {VOTE_LABEL} ({r.get('at', '')[:10] or 'Nov 27'}) I wanted " + "; ".join(picks) + f". Why: {r.get('why', '').strip()}"


def remember():
    """write each voter's blurb into its board memory, once per voter (remembered.json keeps who has one)"""
    seen = set(json.load(open(REMEMBERED))) if os.path.exists(REMEMBERED) else set()
    rows = {json.loads(l)["name"]: json.loads(l) for l in open(BALLOTS) if l.strip()}
    items = [{"name": n, "entry": {"kind": "vote", "text": blurb(r)[:600]}} for n, r in rows.items() if n not in seen and not r.get("abstained")]
    if not items: print("every voter already remembers its vote"); return
    n = board.memory_add(items)
    json.dump(sorted(seen | {i["name"] for i in items}), open(REMEMBERED, "w"))
    print(f"{n} accounts now remember their vote; e.g. {items[0]['name']}: {items[0]['entry']['text'][:220]}")


# the poll's labels, and the same names as they read inside a sentence
LABEL = {"abyss": "The Abyss & essence pouches", "astral-altar": "Astral altar", "death-altar": "Death altar",
         "grand-exchange": "Grand Exchange", "construction": "Construction", "clan-chat": "Clan Chat",
         "farming": "Farming", "hunter": "Hunter", "fairy-rings": "Fairy rings",
         "slayer": "Slayer", "barrows": "Barrows", "fight-cave": "TzHaar Fight Cave",
         "bounty-hunter": "Bounty Hunter", "clan-wars": "Clan Wars", "castle-wars": "Castle Wars", "blast-furnace": "Blast Furnace"}
NAMES = {k: ({"abyss": "the Abyss and essence pouches", "astral-altar": "the Astral altar", "death-altar": "the Death altar",
              "grand-exchange": "the Grand Exchange", "fight-cave": "the TzHaar Fight Cave", "blast-furnace": "the Blast Furnace"}).get(k, v) for k, v in LABEL.items()}
POLL = "season1-v2"          # the forum poll (board.mjs)
THREAD = "the-vote-2"        # its thread in the Muster Hall
VOID = ("season1-features", "the-vote")  # the first vote, voided


def poll_factions(ballot):
    return [{"faction": f["faction"], "title": f["title"],
             "features": [{"id": x["id"], "name": LABEL.get(x["id"], x["id"]),
                           "what": x["what"]} for x in f["features"]]} for f in ballot]


def poll_open():
    """the vote's thread and its poll on the forum; ballots land in it as agents cast them"""
    st = board.state()
    return next((p for p in st.get("polls", []) if p["id"] == POLL and p.get("status") == "open"), None)


def open_poll():
    os.makedirs(DIR, exist_ok=True)
    ballot = ballot_of(council.factions())
    json.dump({"election": ELECTION, "ballot": ballot}, open(os.path.join(DIR, "ballot.json"), "w"), indent=1)
    st = board.state()
    if not any(t["id"] == THREAD for t in st["threads"]):
        if NOTE:  # a scoped re-vote: say so in the vote it amends
            board.api("post", {"thread": "the-vote-2", "author": "The Chronicler",
                               "body": NOTE + f" Everyone votes on it again: [b]{THREAD_TITLE}[/b]. The other houses' features stand."})
        board.api("thread", {"id": THREAD, "board": "muster-hall", "title": THREAD_TITLE, "author": "The Chronicler", "sticky": True, "tag": "Poll",
                             "body": (NOTE + "\n\n" if NOTE else "") + "The Architect has called a vote. Every account in the world scores every candidate feature, 0 to 5, "
                                     "so that no house chooses its own reward alone. The candidates are real features from the years after our world's snapshot, "
                                     "each built the way it really was. "
                                     "The highest total wins; ties go to the most fives. The poll above fills as the ballots come in, "
                                     "and anyone can look up how any account voted, and why."})
    board.api("poll", {"id": POLL, "thread": THREAD, "title": POLL_TITLE, "status": "open", "factions": poll_factions(ballot),
                       "about": "Every account scores every feature for every house, 0-5. Highest total wins, then the most fives."})
    print(f"poll {POLL} open on thread {THREAD}: http://mvb-desktop:8899/board#t-{THREAD}")


def void():
    """the first vote: a Chronicler post saying why, the poll and thread marked void and unpinned, and the vote dropped
    from every account's memory (its ballots stay on file in bots/data/elections/season1/)"""
    vpoll, vthread = VOID
    st = board.state()
    t = next((t for t in st["threads"] if t["id"] == vthread), None)
    if t and not t["title"].startswith("[VOID]"):
        board.api("post", {"thread": vthread, "author": "The Chronicler",
                           "body": "The Architect has voided this vote. Its candidates were not things the world could really build. "
                                   "A new vote, on real features from the years after our snapshot, is open in the Muster Hall: "
                                   "[b]The Vote: one real feature for each house[/b]. Everyone votes again."})
        t = next(t for t in board.state()["threads"] if t["id"] == vthread)
        board.api("import", {"docs": [{"col": "threads", "id": vthread, "data": {**{k: v for k, v in t.items() if k != "id"}, "title": "[VOID] " + t["title"], "sticky": False, "locked": True}}]})
    p = next((p for p in st.get("polls", []) if p["id"] == vpoll), None)
    if p and "(void)" not in p["title"]:
        board.api("poll", {**{k: p[k] for k in ("id", "thread", "about", "factions")}, "title": p["title"] + " (void)", "status": "closed"})
    old = os.path.join(council.ROOT, "bots", "data", "elections", "season1", "ballots.jsonl")
    names = sorted({json.loads(l)["name"] for l in open(old) if l.strip()}) if os.path.exists(old) else []
    mem = board.memory_get(names)
    docs = []
    for n, entries in mem.items():
        keep = [e for e in entries if not (e.get("kind") == "vote" and e.get("text", "").startswith("In the Season 1 vote"))]
        if len(keep) != len(entries): docs.append({"col": "memory", "id": board.slug(n), "data": {"name": n, "entries": keep}})
    for i in range(0, len(docs), 200): board.api("import", {"docs": docs[i:i + 200]})
    print(f"voided {vpoll} on {vthread}; forgot the old vote for {len(docs)} accounts")


def push(rows):
    items = [{"name": r["name"], "house": r["house"], "scores": r["scores"], "why": r.get("why", ""), "at": r.get("at") or datetime.now(timezone.utc).isoformat(timespec="seconds")}
             for r in rows if not r.get("abstained")]
    for i in range(0, len(items), 100): board.api("ballot", {"poll": POLL, "items": items[i:i + 100]})
    return len(items)


def upload():
    rows = list({json.loads(l)["name"]: json.loads(l) for l in open(BALLOTS) if l.strip()}.values())
    print(f"cast {push(rows)} ballots into the poll")


def close():
    """the forum's tally, the Chronicler's results post, members' own reasons, then the poll closes and every voter remembers"""
    st = board.state()
    p = next(p for p in st["polls"] if p["id"] == POLL)
    T = p["tally"]; titles = {f["faction"]: f["title"] for f in p["factions"]}
    json.dump({"poll": POLL, "at": datetime.now(timezone.utc).isoformat(timespec="seconds"), **T}, open(RESULTS, "w"), indent=1)
    lines = [f"The vote is counted: {T['ballots']} ballots, every house scored by every account. Highest total wins.\n"]
    for r in T["factions"]:
        ranked = sorted(r["totals"].items(), key=lambda kv: -kv[1])
        lines.append(f"[b]{titles[r['faction']]}: {NAMES.get(r['winner'], r['winner'])}[/b] ({ranked[0][1]} points, {r['fives'][r['winner']]} gave it 5). "
                     + "Then " + ", ".join(f"{NAMES.get(x, x)} {t}" for x, t in ranked[1:]) + "."
                     + (f" Its own members alone would have chosen {NAMES.get(r['own_house_pick'], r['own_house_pick'])}." if r.get("own_house_pick") and r["own_house_pick"] != r["winner"] else ""))
        print(f"{titles[r['faction']]}: {r['winner']}  totals {r['totals']}  own pick {r.get('own_house_pick')}")
    lines.append("\nThese are the houses' petitions to the Architect. The Architect decides what is built, and when.")
    board.api("post", {"thread": THREAD, "author": "The Chronicler", "body": "\n".join(lines)})
    # members' own reasons, two per house, in their words (Runelord's ballot stays secret)
    rows = {json.loads(l)["name"]: json.loads(l) for l in open(BALLOTS) if l.strip()}
    members = {m["name"] for m in st["members"]}
    voices = [r for n, r in rows.items() if n in members and n != "Runelord" and not r.get("abstained") and r.get("why")]
    random.Random(ELECTION).shuffle(voices)
    by_house = {}
    for r in voices:
        if len(by_house.setdefault(r["house"], [])) < 2: by_house[r["house"]].append(r)
    n = 0
    for rs in by_house.values():
        for r in rs: board.api("post", {"thread": THREAD, "author": r["name"], "body": r["why"]}); n += 1
    ub = next((r for r in T["factions"] if r["faction"] == "unbanked"), None)
    if ub and ub["winner"]:
        board.api("post", {"thread": THREAD, "author": "Oathbreaker",
                           "body": f"{T['ballots']} of you voted on what the Unbanked get, and not one of you is Unbanked. "
                                   f"{NAMES.get(ub['winner'], ub['winner'])[0].upper() + NAMES.get(ub['winner'], ub['winner'])[1:]}, then. We'll take it. You'll wish you had picked something else."})
        n += 1
    board.api("poll", {**{k: p[k] for k in ("id", "thread", "title", "about", "factions")}, "status": "closed"})
    print(f"results posted with {n} replies; poll closed")
    remember()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["void", "open", "run", "upload", "close", "remember"]); ap.add_argument("--limit", type=int, default=0); ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--scope", choices=sorted(SCOPES), help="a scoped re-vote (one faction's feature again)")
    a = ap.parse_args()
    if a.scope: configure(a.scope)
    {"void": void, "run": lambda: run(a), "open": open_poll, "upload": upload, "close": close, "remember": remember}[a.cmd]()


if __name__ == "__main__":
    main()
