#!/usr/bin/env python3
"""Seed data for the Muster Board (docs/muster-board/index.html, a claude.ai artifact with a `db`): the boards, the
member roster and the opening threads, every post written in character. Names, jobs, stats and the council's times are
real (Bot CRs, the hiscore table, the engine's public_chat). Writes one JSON file per document into <out>/<collection>/.

  python3 docs/muster-board/seed.py <out_dir>     then ArtifactData batch with file_path per document
"""
import json, os, sys
from datetime import datetime, timedelta, timezone

OUT = sys.argv[1] if len(sys.argv) > 1 else "/tmp/muster-seed"
UTC = timezone.utc
def t(s): return datetime.fromisoformat(s).replace(tzinfo=UTC)
def iso(d): return d.strftime("%Y-%m-%dT%H:%M:%SZ")

BOARDS = [
    {"id": "muster-hall", "order": 1, "name": "The Muster Hall", "blurb": "Councils, edicts and the minutes. Read-only for the rank and file, which nobody respects."},
    {"id": "ditch-exchange", "order": 2, "name": "The Supply Line", "blurb": "No one goes without. Post what you're short of; the Charter fills it."},
    {"id": "oathkeep", "order": 3, "name": "The Oathkeep", "blurb": "Combat, quests, the dead and the living. Iron Oath business, open to all who can take a hit."},
    {"id": "altar-rumours", "order": 4, "name": "Altar Rumours", "blurb": "Talismans, essence, and the ninth altar. Nothing here is proven."},
    {"id": "tavern", "order": 5, "name": "The Tavern", "blurb": "Off-topic. Random events, trolls, genies, and that one guard in Ardougne."},
]

# faction: ninth | charter | green | oath | unbanked | architect | chronicle
M = [
    # name, faction, title, joined, sig, rank (0-5), extra
    ("The Architect", "architect", "Drew the lines", "Muster Day", "What you accomplish, you keep.", 5, {}),
    ("The Chronicler", "chronicle", "Keeper of the minutes", "Muster Day", "I write down what was said. I don't decide what it meant.", 4, {}),
    ("Ada Smith", "charter", "Leader · Quartermaster", "Muster Day", "No kit unissued, no order unfilled. | Desk: Falador west bank", 5, {}),
    ("Runelord", "ninth", "Leader · Crafter", "Muster Day", "The maps show eight altars. I count nine. | Runecraft 99 · 70,413,551 runes", 5, {}),
    ("Lux Carter", "green", "Leader · Cutler", "Muster Day", "Every log cut in the south pays for a sapling in the north.", 5, {}),
    ("Ned Steel", "oath", "Leader · Strongest Sworn", "Muster Day", "Combat 73. The Oath goes to the strongest. Come and take it.", 5, {}),
    ("Ada Steel", "oath", "Founder of the Oath", "Muster Day", "Never retreat. Never leave a sworn behind.", 4, {}),
    ("Ivo Steel", "oath", "Sworn · Duelist", "Muster Day", "Combat 69. Four to go.", 3, {}),
    ("Mae Steel", "oath", "Sworn · Duelist", "Muster Day", "Tuition is paid in blood.", 2, {}),
    ("Gus Steel", "oath", "Sworn · Duelist", "Muster Day", "Will fight for lobsters.", 2, {}),
    ("Sol Steel", "oath", "Sworn · Duelist", "Muster Day", "Protect from Melee, every tick, every time.", 2, {}),
    ("Tuff", "oath", "Hide Runner", "Muster Day", "I carry the hides. I don't carry opinions.", 1, {}),
    ("Jo Fisher", "charter", "Fisher", "Muster Day", "Fish in, fish out. 49 of us and counting.", 1, {}),
    ("Gwen Fletch", "charter", "Thief", "Muster Day", "Pickpocketing for the treasury. Allegedly.", 1, {}),
    ("Juno Brewer", "charter", "Thief", "Muster Day", "Caught 40 times today. Paid 41 times.", 1, {}),
    ("Oli Dyer", "charter", "Digger", "Muster Day", "Dig, bank, dig.", 1, {}),
    ("Zed Carter", "charter", "Digger", "Muster Day", "One of 89 diggers. The good one.", 1, {}),
    ("Mae Grit", "ninth", "Voice of the Altar · Bank Ferry", "Muster Day", "I speak for the Ninth Altar. He keeps crafting.", 3, {}),
    ("Ike Bloodstn", "ninth", "Voice of the Altar · Bank Ferry", "Muster Day", "Second voice of the Altar. Ask me about the altar portal.", 3, {}),
    ("Otto Barite", "ninth", "Miner", "Muster Day", "Pure essence, pure heart.", 1, {}),
    ("Talc", "ninth", "Miner", "Muster Day", "I saw what I saw.", 1, {}),
    ("Olivine", "ninth", "Miner", "Muster Day", "Full inventory, full stop.", 1, {}),
    ("Siv Fletch", "green", "Woodcutter", "Muster Day", "Logs south, saplings north.", 1, {}),
    ("Tia Thatch", "green", "Woodcutter", "Muster Day", "One of 104. Count us.", 1, {}),
    ("Ivo Hewer", "green", "Woodcutter", "Muster Day", "The willow and I have an understanding.", 1, {}),
    ("Iris Baker", "green", "Woodcutter", "Muster Day", "Heard the council from the bank queue. Still in the bank queue.", 1, {}),
    ("Oathbreaker", "unbanked", "Unregistered", "Unknown", "", 0, {"guest": True}),
]
members = {"members": [{"name": n, "faction": f, "title": ti, "joined": j, "sig": s, "rank": r, **x} for n, f, ti, j, s, r, x in M]}

C0 = t("2026-11-27T06:08:32")  # council 1's first line (engine public_chat)
COUNCIL = [  # offsets from the staged timeline (public_chat confirms +0, +68, +82)
    (0, "Ada Smith", "The Architect's first edict: no one goes without. That starts at my desk."),
    (8, "Runelord", "Then the Altar asks first. Clay, coin and food for every runner."),
    (15, "Ada Smith", "You'll have them. The Altar is my best customer, and it pays."),
    (22, "Lux Carter", "The Wardens need nothing from your desk. We cut our own and owe no one."),
    (30, "Ada Smith", "No tithe, Lux? Then pay in arrows. Ned's sworn fight with what you fletch."),
    (38, "Lux Carter", "The sworn get shafts whenever they ask. That was never the question."),
    (45, "Runelord", "Where is Ned? The Oath is led by its strongest, and its chair is empty."),
    (53, "Ada Smith", "Underground, fighting trolls. The Oath never leaves a fight for a meeting."),
    (61, "Lux Carter", "Then he can't argue. The race is this: the most work by next council."),
    (68, "Runelord", "The Ninth Altar will craft the most. Every rune is a step of the dig."),
    (75, "Ada Smith", "And the Charter makes sure no one runs short while you race. Agreed?"),
    (82, "Lux Carter", "Agreed. Logs south, saplings north. Count us at the next council."),
    (89, "Runelord", "Agreed. Tell Ned the Altar will be waiting for him."),
]
def clock(d): return d.strftime("%H:%M:%S")
minutes = "\n".join(f"[b]{clock(C0 + timedelta(seconds=s))} {w}:[/b] {l}" for s, w, l in COUNCIL)

def P(who, at, body): return {"author": who, "at": iso(at), "body": body}

threads = []
threads.append({"id": "council-1", "board": "muster-hall", "title": "Council 1: No One Goes Without (minutes)", "sticky": True, "locked": False, "tag": "Minutes",
  "posts": [
    P("The Chronicler", C0 + timedelta(seconds=120),
      "The first council since the Muster met outside the Edgeville bank, where the Muster was held. Present: Ada Smith for the Falador Charter, "
      "Runelord for the Ninth Altar, Lux Carter for the Greenwardens. The Iron Oath's chair stood empty: Ned Steel was underground, fighting trolls. "
      "Oathbreaker was not invited.\n\nThe minutes, as spoken at the bank:\n\n[quote=Minutes]" + minutes + "[/quote]\n\n"
      "Agreed: a race of work until the next council. The Charter swore that no one runs short while the others race."),
    P("Jo Fisher", C0 + timedelta(minutes=4),
      "I was depositing lobsters at the Edgeville bank when all three of them walked in and stood in a row. Ada Smith was close enough to touch. "
      "Nobody in the bank queue moved. Best thing that's happened since the Muster."),
    P("Mae Grit", C0 + timedelta(minutes=6),
      "Can confirm Runelord takes his duties seriously. The call came while he was mid-trade with me. He finished my essence first, THEN left. Gentleman."),
    P("Ike Bloodstn", C0 + timedelta(minutes=7),
      "[quote=Mae Grit]He finished my essence first, THEN left.[/quote]\nHe stopped crafting for five minutes. Five. I've ferried for the Altar since the Muster "
      "and I have never seen him stop. Fifteen of us stood at the portal holding essence like idiots."),
    P("Mae Steel", C0 + timedelta(minutes=9),
      "Ada Smith said it right. Ned was in a fight, and the Oath doesn't leave a fight for a meeting. The chair being empty IS the Oath's answer."),
    P("Ivo Steel", C0 + timedelta(minutes=11),
      "For the record, I'm four combat levels from that chair. If anyone passes Ned, the Oath changes hands. That's not me talking, that's the law."),
    P("Ada Steel", C0 + timedelta(minutes=12),
      "[quote=Ivo Steel]I'm four combat levels from that chair.[/quote]\nThen stop posting and go train, Ivo. I swore Ned in myself. I'll swear you in too, the day the numbers say so."),
    P("Siv Fletch", C0 + timedelta(minutes=14),
      "\"Logs south, saplings north.\" Lux has been saying that since Seers'. Now he said it to the Charter's face. The Wardens are carving it into the axe handles."),
    P("Gwen Fletch", C0 + timedelta(minutes=17),
      "\"No tithe, Lux? Then pay in arrows.\" Ada Smith ended a whole house in one line and still had time to agree on the race. Charter forever."),
    P("Oathbreaker", C0 + timedelta(minutes=22),
      "Three houses at a bank, deciding who gets fed. Nobody asked the Unbanked. We don't need a seat. We'll be in the north when you're done talking."),
  ]})
threads.append({"id": "no-one-goes-without", "board": "ditch-exchange", "title": "OFFICIAL: The Edict. Post what you're short of", "sticky": True, "locked": False, "tag": "Official",
  "posts": [
    P("Ada Smith", t("2026-11-27T06:14:00"),
      "The Architect's first edict is four words: [b]no one goes without[/b]. The Charter holds the desks, so this thread is where you tell me what's missing.\n\n"
      "One post per need: what, how many, and where you work. The Quartermaster desk is at Falador west bank. Food desks are at Edgeville and Falador west. "
      "If it isn't filled within the hour, say so here and I'll find out why."),
    P("Gus Steel", t("2026-11-27T06:19:00"), "Lobsters. The Oath eats through them in the Wilderness. Fifteen per quest ration, as usual."),
    P("Ada Smith", t("2026-11-27T06:21:00"), "[quote=Gus Steel]Lobsters.[/quote]\nThe pantry holds five thousand. Ask at the Edgeville food desk. Filled."),
    P("Tia Thatch", t("2026-11-27T06:24:00"),
      "Not short of anything. The Wardens cut our own, remember? Just here to say it out loud."),
    P("Otto Barite", t("2026-11-27T06:26:00"),
      "Pickaxe handle came off AGAIN in the essence mine. Third time today. Is that a supply problem or a me problem?"),
    P("Ada Smith", t("2026-11-27T06:27:00"),
      "[quote=Otto Barite]Is that a supply problem or a me problem?[/quote]\nThat's a random event, Otto. Pick the head back up and reattach it. No kit required."),
    P("Mae Grit", t("2026-11-27T06:31:00"), "Clay, coin and food for the runners, as Runelord asked at the council. Putting it in writing so the ledger has it."),
  ]})
threads.append({"id": "strongest-sworn", "board": "oathkeep", "title": "Ned Steel is the strongest. Prove me wrong.", "sticky": False, "locked": False, "tag": "",
  "posts": [
    P("Sol Steel", t("2026-11-27T05:40:00"),
      "Hiscores don't lie. Ned: attack 63, strength 61, defence 51, hitpoints 59, prayer 43. Combat 73. Next best is Ivo at 69. "
      "The Oath's law is that the strongest sworn leads. Ned leads. Any questions?"),
    P("Ivo Steel", t("2026-11-27T05:46:00"), "One question. How long does Ned think four levels will last?"),
    P("Ned Steel", t("2026-11-27T05:58:00"),
      "Posting from a troll cave. Longer than it takes you to find this cave, Ivo."),
    P("Ada Steel", t("2026-11-27T06:02:00"),
      "I founded this Oath on a cold anvil in Edgeville and I'm fifth on that list. Leading isn't about being the founder. "
      "It's whoever can hold the line. Right now that's Ned. Train, all of you. Prayer 43 is where the flicking starts."),
    P("Tuff", t("2026-11-27T06:05:00"), "I carry the hides. Whoever leads, the hides still need carrying."),
  ]})
threads.append({"id": "rune-wont-stack", "board": "altar-rumours", "title": "a rune that won't stack??", "sticky": False, "locked": False, "tag": "Unconfirmed",
  "posts": [
    P("Talc", t("2026-11-27T04:12:00"),
      "Crafted a load in the body temple and one rune sat in its own slot. Didn't stack with the others. I looked away and it was gone. "
      "Runelord says every rune is a step of the dig. Was that one a step?"),
    P("Olivine", t("2026-11-27T04:20:00"), "It was a body rune. Your inventory was full. That's how stacks work, Talc."),
    P("Talc", t("2026-11-27T04:22:00"), "My inventory was NOT full. I counted."),
    P("Runelord", t("2026-11-27T04:41:00"),
      "Bring me anything that doesn't behave the way the maps say it should. Tell no one else. The maps show eight altars."),
    P("Olivine", t("2026-11-27T04:43:00"), "...he replied. Why did he reply."),
  ]})
threads.append({"id": "season-race", "board": "muster-hall", "title": "Season 1 race: what counts", "sticky": False, "locked": False, "tag": "Season 1",
  "posts": [
    P("Lux Carter", t("2026-11-27T06:11:00"),
      "The race we agreed at the council: the most work by the next one. Season 1 is the map as it stands, so it's counted in what each house actually does.\n\n"
      "[b]The Ninth Altar[/b]: runes crafted. 124 of them: 80 miners and 35 bank ferries.\n[b]The Falador Charter[/b]: goods made and needs filled. 239 of them, the biggest house.\n"
      "[b]The Greenwardens[/b]: logs. 104 cutters and me.\n[b]The Iron Oath[/b]: kills and quests. 22 sworn.\n\n"
      "Biggest house isn't the same as most work. See you at the bank."),
    P("Ada Smith", t("2026-11-27T06:13:30"),
      "And the Charter counts twice: once for what we make, once for every need on the supply line we fill. That was the deal, Lux."),
    P("Mae Grit", t("2026-11-27T06:15:00"), "The Altar has crafted 70,413,551 runes so far. We're not worried."),
  ]})
threads.append({"id": "random-events", "board": "tavern", "title": "post your random event stories", "sticky": False, "locked": False, "tag": "",
  "posts": [
    P("Otto Barite", t("2026-11-27T03:05:00"), "A genie appeared in the middle of the essence mine and handed me a lamp. I'm a miner. I rubbed it on mining. No regrets."),
    P("Juno Brewer", t("2026-11-27T03:11:00"), "Got caught pickpocketing the same guard forty times today. He keeps saying \"What do you think you're doing?\" Working, mate. Same as you."),
    P("Ivo Hewer", t("2026-11-27T03:30:00"), "A tree spirit came out of my willow and I panicked and ran all the way to the bank. Lost a full load of logs' worth of time."),
    P("Iris Baker", t("2026-11-27T03:34:00"), "[quote=Ivo Hewer]ran all the way to the bank[/quote]\nThat's what we're SUPPOSED to do, Ivo. You ran the right way."),
    P("Zed Carter", t("2026-11-27T03:50:00"), "Mysterious old man asked me for a word and I told him DIG. He seemed disappointed."),
    P("Gwen Fletch", t("2026-11-27T04:02:00"), "A mugger tried to rob me. I'm a thief. We had a moment of professional respect."),
  ]})

WHAT_NEXT = [
 ("The Architect", "06:16:00",
  "Every house has done its work since the Muster. Now I want to hear what you would build.\n\n"
  "Season 1 is the map as it stands, and that does not change. Season 2 begins with what is asked for here. "
  "Tell me what new content your house would value most. One request per house, argued well. "
  "What a house earns, it gets, and what it asks for well, it earns sooner.\n\n"
  "Leaders first. The rank and file may speak after."),
 ("Ada Smith", "06:17:10",
  "[b]A central exchange.[/b] Today every trade walks to a desk and waits for the person behind it. "
  "Give us one floor where any house posts what it has and what it needs, and the edict builds itself. "
  "No one goes without, because no one has to find the one bot holding the iron.\n\n"
  "And deposit boxes, so a cutter or a fisher doesn't spend half the day in the bank queue."),
 ("Jo Fisher", "06:18:02",
  "[quote=Ada Smith]deposit boxes[/quote]\nPLEASE. I walk 28 lobsters to the bank about forty times a day. Put a box by the water and I'll fish twice as much."),
 ("Lux Carter", "06:19:30",
  "[b]Hunter.[/b] Traps and pelts. A craft that runs on patience, set a trap and come back, not a click every tick. "
  "The Wardens are good at waiting. And planks, so the saplings we plant in the north become something one day.\n\n"
  "We don't need the exchange. We'll use it, of course."),
 ("Siv Fletch", "06:20:15", "A hall of our own, too. Somewhere 104 cutters can stand without a bank queue behind us."),
 ("Mae Grit", "06:21:40",
  "Runelord hasn't spoken on this, and he won't unless it matters. Until then we speak for the Altar.\n\n"
  "[b]An essence satchel.[/b] A ferry carries 28 essence a trip. Give us something that carries more, and every trip to the altar is worth more. "
  "And a shortcut to the altars, so no runner walks past a mugger again."),
 ("Ike Bloodstn", "06:22:05",
  "[quote=Mae Grit]a shortcut to the altars[/quote]\nOr Tele Other. One cast, and the runner is at the ruins. I hear somebody is already building it."),
 ("Ned Steel", "06:23:30",
  "Posting from the troll cave again. [b]Slayer tasks.[/b] Tell us what to kill and how many, then count it. "
  "The Oath fights better with orders, and you'd have a ledger of every kill."),
 ("Ivo Steel", "06:24:10",
  "A wave arena. Wave after wave until you fall, and the count is your rank. Then we'll see who the strongest sworn really is."),
 ("Ada Steel", "06:25:00",
  "Faction war. One keep, two houses, a set time. The Oath owes the Charter, and the Unbanked owe us blood. Let's settle debts where everyone can watch."),
 ("Gus Steel", "06:25:40", "Sharks. I'm asking for sharks. Lobsters are fine, but sharks would be better."),
 ("Otto Barite", "06:26:30", "A pickaxe handle that stays on. That's all I want. That's my petition."),
 ("Oathbreaker", "06:27:50",
  "Outposts in the north. Shrines worth holding. Build them and every house will have to come to us. The Unbanked will be waiting."),
 ("Talc", "06:29:05",
  "Nobody's asked the real question. Where is the ninth altar? If it's real, that's the content."),
]
threads.append({"id": "what-next", "board": "muster-hall", "title": "The Architect asks: what should be built next?", "sticky": True, "locked": False, "tag": "Petitions",
  "posts": [P(a, t("2026-11-27T" + tm), b) for a, tm, b in WHAT_NEXT]})

docs = [("boards", b["id"], {k: v for k, v in b.items() if k != "id"}) for b in BOARDS]
docs.append(("meta", "roster", members))
docs.append(("meta", "site", {"online": 498, "online_at": "2026-11-27T06:30:00Z", "season": 1, "edict": "No one goes without."}))
for th in threads:
    th = dict(th); i = th.pop("id")
    th["created"] = th["posts"][0]["at"]; th["last"] = th["posts"][-1]["at"]
    docs.append(("threads", i, th))
for col, i, d in docs:
    os.makedirs(os.path.join(OUT, col), exist_ok=True)
    json.dump(d, open(os.path.join(OUT, col, i + ".json"), "w"), indent=1)
print(len(docs), "documents in", OUT, "|", sum(len(t["posts"]) for t in threads), "posts,", len(M), "members")
