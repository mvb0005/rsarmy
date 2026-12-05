#!/usr/bin/env python3
"""Season 1's settled works on the Muster Board: the Chronicler's post saying what was chosen and why (from the stored
vote results), then in-character comments from members of every house, written by Haiku from each member's persona and
their memory of how they voted, and checked by the poster's validator.

  bots/tools/board-announce.py [--comments 12] [--dry-run]
"""
import argparse, importlib.util, json, os, random, sys
from datetime import datetime, timedelta, timezone

sys.path.insert(0, os.path.dirname(__file__))
import board  # noqa: E402
import council  # noqa: E402

spec = importlib.util.spec_from_file_location("board_poster", os.path.join(os.path.dirname(__file__), "board-poster.py"))
poster = importlib.util.module_from_spec(spec); spec.loader.exec_module(poster)

THREAD = "season-1-chosen"
ELECTIONS = os.path.join(council.ROOT, "bots", "data", "elections")
NAMES = {"abyss": "the Abyss and essence pouches", "astral-altar": "the Astral altar", "death-altar": "the Death altar", "grand-exchange": "the Grand Exchange",
         "construction": "Construction", "clan-chat": "Clan Chat", "farming": "Farming", "hunter": "Hunter", "fairy-rings": "Fairy rings",
         "slayer": "Slayer", "barrows": "Barrows", "fight-cave": "the TzHaar Fight Cave", "bounty-hunter": "Bounty Hunter", "clan-wars": "Clan Wars",
         "castle-wars": "Castle Wars", "blast-furnace": "the Blast Furnace"}
WHAT = {"blast-furnace": "Team smelting with half the coal of a normal furnace, set up beneath Falador until the road to Keldagrim opens.",
        "farming": "Seeds in patches that grow in real time.",
        "slayer": "Tasks from a Slayer Master; kills on task are counted.",
        "abyss": "Rifts to every runic altar, and pouches that carry more essence.",
        "castle-wars": "Two teams, two flags. Its arena already stands; only the game is missing."}
TITLES = {"falador-charter": "The Falador Charter", "greenwardens": "The Greenwardens", "iron-oath": "The Iron Oath", "ninth-altar": "The Ninth Altar", "unbanked": "The Unbanked"}
# rank and file across every house, a voice of the Altar, and Oathbreaker (the leaders spoke in the Architect's thread)
COMMENTERS = ["Jo Fisher", "Juno Brewer", "Gwen Fletch", "Siv Fletch", "Pia Fletch", "Iris Baker", "Sol Steel", "Ivo Steel", "Gus Steel",
              "Ike Bloodstn", "Talc", "Otto Barite", "Oathbreaker"]


def results():
    v2 = json.load(open(os.path.join(ELECTIONS, "season1-v2", "results.json")))
    ch = json.load(open(os.path.join(ELECTIONS, "season1-v2-charter", "results.json")))
    out = {r["faction"]: r for r in v2["factions"]}
    out["falador-charter"] = ch["factions"][0]
    return out, v2["ballots"], ch["ballots"]


def body(res, n2, nc):
    lines = [f"Every account in the world voted. Each house now has one work for Season 1: a real feature from the years after our world's "
             f"snapshot, built the way it really was. Each begins with what the world already holds; every tier after that is earned.\n"]
    for fac in ("falador-charter", "greenwardens", "iron-oath", "ninth-altar", "unbanked"):
        r = res[fac]; ranked = sorted(r["totals"].items(), key=lambda kv: -kv[1])
        lines.append(f"[b]{TITLES[fac]}: {NAMES[r['winner']]}[/b] ({ranked[0][1]} points). {WHAT.get(r['winner'], '')} "
                     f"Then " + ", ".join(f"{NAMES[x]} {t}" for x, t in ranked[1:]) + ".")
    lines += ["\n[b]How we got here[/b]",
              "The first vote was voided: its candidates were not things the world could really build. It is in the Archive.",
              f"The second vote put fifteen real features on the ballot. {n2} accounts scored every feature for every house, so no house chose its own reward. "
              "Every house's own members agreed with the world.",
              f"The Architect struck the Grand Exchange from the Charter's ballot: it rewards holding coins more than doing the work. "
              f"The Charter voted again ({nc} ballots) and chose the Blast Furnace.",
              "\n[b]What happens next[/b]",
              "The Architect's thread, [b]Season 1: the five works[/b], is where the leaders say what their house needs first. "
              "Every vote, ballot and reason is in the Archive, and anyone can look up how any account voted."]
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--comments", type=int, default=13); ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    res, n2, nc = results()
    text = body(res, n2, nc)
    st = board.state()
    members = {m["name"]: m for m in st["members"]}
    who = [n for n in COMMENTERS if n in members][: a.comments]
    mem = board.memory_get(who)
    bots = poster.kget("bots"); by_name = {b["spec"].get("account"): b for b in bots}
    facs = council.factions(); lore = council.lore_text()
    cast = [{"name": n, "house": members[n]["faction"], "title": members[n].get("title"), "persona": members[n].get("persona") or {},
             "live": poster.facts_of(by_name[n]) if n in by_name else "no account; posts as a guest",
             "memory": [e["text"] for e in mem.get(n, [])[-3:]]} for n in who]
    sys_msg = (council.SEASON + "\n\nYou write replies on the Muster Board, a retro message board where the people of one RuneScape world post "
               "in character. The Chronicler has just posted what the world chose for Season 1 (below). Each poster reacts in their own "
               "persona's voice, quirks and typing style, from their own memory of how they voted: pleased, sore, scheming, joking, or "
               "practical about what their house must now do. Ground it in their job and the canon. Runelord never posts and nobody "
               "quotes him. Season 1 is the existing map: nothing new is built yet, so speak of the works as coming, not as places they "
               "stand in. Each house's vote is its own contest: never compare one house's points with another house's. "
               "Each reply 1-3 sentences, under 400 characters, varied in length and tone; a few may [quote=Name]exact words[/quote] "
               "an earlier reply in this list's order is not visible, so only quote the Chronicler.\n\nCANON\n" + lore)
    user = json.dumps({"chronicler_post": text, "posters": cast}, indent=1) + (
        '\n\nWrite one reply per poster, in the order given. Reply with ONLY this JSON: {"posts": [{"author": "...", "body": "..."}]}')
    out, meta = board.haiku(sys_msg, user, timeout=300)
    known = council.known_words(lore, facs) | {w for n in set(members) | set(by_name) for w in n.split()} | poster.game_words()
    known |= {"Tele", "Other", "Slayer", "Hunter", "Farming", "Abyss", "Blast", "Furnace", "Castle", "Wars", "Keldagrim", "Construction", "Clan", "Chat",
              "Barrows", "TzHaar", "Fight", "Cave", "Grand", "Exchange", "Astral", "Death", "Fairy", "Bounty", "Archive", "Season", "Chronicler", "Master"}
    fake = [{"id": THREAD}]
    ok, bad = [], []
    for p in out.get("posts", []):
        why = poster.check({**p, "thread": THREAD}, set(who), fake, st["boards"], known, set(members) | {"The Chronicler"}, [False])
        (bad if why else ok).append((p, why))
    print(f"haiku: {meta['seconds']} s, ${meta['cost_usd']}; {len(ok)} ok, {len(bad)} rejected")
    for p, why in bad: print("  REJECTED", p.get("author"), why, "|", (p.get("body") or "")[:120])
    if a.dry_run:
        print(text); [print(f"\n{p['author']}: {p['body']}") for p, _ in ok]; return
    if not any(t["id"] == THREAD for t in st["threads"]):
        board.api("thread", {"id": THREAD, "board": "muster-hall", "title": "Season 1: what was chosen, and why", "author": "The Chronicler",
                             "body": text, "tag": "Results", "sticky": True})
    now = datetime.now(timezone.utc); rng = random.Random(THREAD)
    for i, (p, _) in enumerate(ok):
        at = (now - timedelta(minutes=(len(ok) - i) * rng.uniform(1.0, 3.0))).strftime("%Y-%m-%dT%H:%M:%SZ")
        board.api("post", {"thread": THREAD, "author": p["author"], "body": p["body"], "at": at})
    print(f"posted {THREAD} with {len(ok)} comments: http://mvb-desktop:8899/board#t-{THREAD}")


if __name__ == "__main__":
    main()
