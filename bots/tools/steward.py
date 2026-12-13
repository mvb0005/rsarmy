#!/usr/bin/env python3
"""The house stewards: a deterministic planner that decides where each house's resources go while its tolls are open,
and the steward's in-character Muster Board posts (docs/factions/STEWARDS.md "The stewards", "How to run").

  bots/tools/steward.py plan [--house H] [--apply]   plan every house (print one house with --house); dry-run unless
                                                     --apply, which writes the control keys and the JSON records
  bots/tools/steward.py run [--apply]                every house, then write (the cron path: scripts/steward-run.sh,
                                                     the in-cluster CronJob steward)
  bots/tools/steward.py show [--house H]             the latest JSON record(s), in short
  bots/tools/steward.py post [--house H] [--apply]   the steward's posts for the events in its latest record; dry-run
                                                     unless --apply (then posted once each, in the Work's build thread)

Inputs: the Works (owed by house and kind, status.delivered), the Factions (spec.steward), the Bots (faction labels,
status.owner = the pod each account runs in, status.bank when it exists) and each swarm pod's state
(`scripts/swarm.sh state`: packs, the Smiths' bars, the pantry, the loot runners, levels).

The rules, in order (fixed; Claude changes priorities only through each Faction's spec.steward):
  1. keep the house running: `keep` (food, kit bars) is never reserved or moved;
  2. reserve what open Works still owe, so the house's own consumers can't spend it (control key "reserve", per pod);
  3. consolidate the reserved stock to the steward (control key "deliver" with "to": the steward);
  4. deliver from the steward to the Architect (control key "deliver"), capped per entry and per run, each with a
     unique tag, tracked until the Work's status shows it (in flight until then, so nothing is sent twice);
  5. the rest is surplus, back to progression;
  6. a stretch or keystone item no member holds becomes a request: training, a job change, or an ask to another house.
Each run writes ~/.local/state/rsarmy/steward-<house>.json (the record; Claude audits it, `post` reads it) and pushes it
to the site's Stewards page (bots/tools/site_push.py stewards).
Always context rsarmy.
"""
import argparse, datetime, json, math, os, re, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]
STATE = os.path.expanduser("~/.local/state/rsarmy")
PODS = ["swarm", "swarm-rc", "swarm-wood"]
ARCHITECT = "Architect"
TAG = "stw"
DELIVER_CAP = 50_000      # items per deliver entry (one note stack is one slot; the cap bounds a bad plan)
RUNES_CAP = 400_000       # runes and shafts stack in one slot, and their tolls are counted in hundreds of thousands
MAX_NEW = 3               # new entries per house per run (each is a trade)
SETTLE_S = 45 * 60        # an entry not seen in the tally by then is dropped (deliver.rs gives up after 30 min)
ORDERS_EVERY = 6 * 3600   # a house announces changed orders at most this often
CLOSED = ("Paid", "Built", "Unlocked")
# accounts whose pack is working stock, never a giver: the Crafter mid-craft, Smiths at the furnace, Steels in a fight,
# the desks (their packs are what they hand out)
PROTECTED_JOBS = {"Crafter", "Smith", "Duelist", "Quartermaster", "Treasurer", "Buyer", "Architect"}


def working_stock(account, job, loot_runners):
    """the account's holdings are working stock, never a consolidation giver. A Carrier's pack is in transit: the bar notes it
    ferries from the furnace Smiths to the anvils, the wares it delivers. Consolidating them parked the three armour Carriers at
    Edgeville in a hand-over to the steward that never traded (abandoned at 20 min, re-issued every run), and the anvils got no
    bars for 2 h (armour_flow ferried 4068, idle 127 min, 2026-11-29). A loot runner (fleet.loot_runners) is the exception: its
    banked loot is the house's toll, which the steward collects."""
    return job in PROTECTED_JOBS or (job == "Carrier" and account not in loot_runners)


def loot_runners_of(ctx):
    """every pod's loot runners (fleet.loot_runners[*].runner)"""
    return {lr.get("runner") for s in (ctx.get("states") or {}).values() if s
            for lr in ((s.get("fleet") or {}).get("loot_runners") or {}).values() if lr.get("runner")}


# Loot ownership (orchestrator's ruling, 2026-11-28): a loot runner's banked loot belongs to the house of the pen it serves,
# not to the runner's own label. The pens are the Steels' kills, so both are the Iron Oath's. works.py credits a delivery by
# the giver's label, so the loot must reach the pen house's steward (a consolidation) before it goes to the Architect.
PEN_HOUSE = {"giants": "iron-oath", "hobgoblins": "iron-oath", "caskets": "ninth-altar", "troll": "ninth-altar"}
# Former runners whose banks still hold a pen's loot (hand-edited; the planner also remembers every runner it has seen, in
# each record's lootHolders). Bo Chandl ran the giants pen until 2026-11-28 and banked 11,856 big bones, 20 chaos talismans
# and most of the drop runes; he fishes now.
FORMER_LOOT_RUNNERS = {"Bo Chandl": "giants"}
# what a pen drops, so a former runner's own banking (a Fisher's swordfish) stays with its house
LOOT_ITEMS = {"big_bones", "dragon_bones", "rune_scimitar", "chaos_talisman", "law_talisman", "cosmic_talisman",
              "airrune", "mindrune", "waterrune", "earthrune", "firerune", "bodyrune", "cosmicrune", "chaosrune", "naturerune", "lawrune"}


def loot_holders(ctx, prevs=()):
    """account -> pen, for every account whose bank holds a pen's loot: the current runners (fleet.loot_runners, keyed by
    pen), FORMER_LOOT_RUNNERS, and every runner an earlier record saw (`prevs`: records' lootHolders)"""
    out = dict(FORMER_LOOT_RUNNERS)
    for p in prevs: out.update(p or {})
    for s in (ctx.get("states") or {}).values():
        for pen, lr in (((s or {}).get("fleet") or {}).get("loot_runners") or {}).items():
            if lr.get("runner"): out[lr["runner"]] = pen
    # the casket Fishers (swarm casket.rs, iteration 14): a Charter Fisher whose bank holds a cosmic talisman got it from a Big Net casket, and the
    # talisman is the Altar's keystone (the Charter only fishes it): its holder is the `caskets` pen's, so the Altar's planner counts and moves it
    for b in ctx.get("bots") or []:
        st = b.get("status") or {}
        if st.get("job") == "Fisher" and any(k in ("cosmic_talisman", "1454") for k in (st.get("bank") or {})): out.setdefault(b["spec"]["account"], "caskets")
        # Dunstan's law talisman (Troll Stronghold's reward, swarm quest/troll.rs): the Steel that finished the quest banks it, and it is the
        # Altar's keystone, so that Steel is a `troll` holder like a casket Fisher is a `caskets` one
        if any(k in ("law_talisman", "1458") for k in (st.get("bank") or {})): out.setdefault(b["spec"]["account"], "troll")
    return {a: pen for a, pen in out.items() if pen in PEN_HOUSE}


def house_of(account, item, label, holders):
    """the house a holding belongs to: a pen's loot in a (current or former) loot runner's bank is the pen house's"""
    pen = holders.get(account)
    return PEN_HOUSE[pen] if pen and item in LOOT_ITEMS else label


# Direct givers: a house account whose bank is the house's store and that already stands at the Edgeville bank, beside the
# Architect's stand. It delivers to the Architect itself instead of consolidating to the steward. The Mule (Talc, 14.4M body
# runes) is the one: the Altar's steward, Ned Sunstone, mines essence, so every Talc -> Ned hand-over waited 20 min for a
# receiver in the essence mine ("not now: region Mine") and was abandoned, 16 times by 2026-11-29.
# The altar crafters (altar.rs, Bot status.job "Altar") are direct too: each banks its own runes at its site's bank, and
# deliver.rs withdraws them as one stack at the Edgeville booth (one bank per account) for the Architect beside it.
DIRECT_JOBS = {"Mule", "Altar"}
# The wood tolls (W2 wood & bows, 2026-11-28; swarm wood.rs): a Woodcutter's banked maple or magic logs and the Bowyer's strung
# keystone bows go direct too. The maples and magic trees bank at Seers', two boats from the east; a hand-over there needs the
# steward (Lena Reeve, a Woodcutter at Falador) on the same booth, and none had completed by 2026-11-29. A keystone is worth a
# trip at 1. Only a status.bank view counts (a pack is a load on its way to the bank).
DIRECT_ITEMS = {"maple_logs": "Woodcutter", "magic_logs": "Woodcutter", "yew_longbow": "Woodcutter", "magic_longbow": "Woodcutter"}
# The steel set-aside: a Smith's own bars over stock.rs XP_RESERVE plus a pack are house stock the steward may collect. The xp
# lead holds them (Zed Cooper, 8,588 steel); xp mode smiths only bars over XP_RESERVE + the toll reserve, so with the reserve
# in force they sit idle. Every other holder of steel is a working Smith or a Carrier. Only a status.bank view counts (a pack
# alone is the furnace load).
SMITH_FLOOR = {"steel_bar": 4000 + 28, "mithril_bar": 1000 + 28}
# The Quartermaster's toll pile (swarm tollpile.rs, W3 charter smithing 2026-11-28): the furnace Smiths hand their bars over the
# anvil ferry's floor into the Quartermaster's bank while the reserve is short, and the Quartermaster is the Charter's ore store
# (the Diggers' notes, the runite keystone). Its holdings of these items are house stock it delivers direct to the Architect (like
# the Mule): its bank is at Falador west, and a hand-over to the steward would park the desk at a booth. Its other holdings (the
# smelters' iron, coal and adamantite) stay working stock.
PILE_JOBS = {"Quartermaster": {"steel_bar", "mithril_bar", "mithril_ore", "runite_ore", "runite_bar"}}
# A bar row the ore reserve yields to (W3): the mithril bars still to smelt for the bar toll (keep + owed - held) are left out of the
# mithril ore reserve, so the smelters get that much ore while the rest stays unsmelted for the ore toll. Runite is not here: the
# first runite ore is the Castle Wars keystone, delivered as it lands (the bar's smelt waits on a decision: STEWARDS.md).
BAR_ORE = {"mithril_bar": "mithril_ore"}


def pile(account, item, job):
    """a holding of the Quartermaster's toll pile (PILE_JOBS)"""
    return item in PILE_JOBS.get(job.get(account), ())


# law_talisman is `tradeable=no` in the content (skill_runecraft/configs/runecraft.obj; the engine's trade.rs2 movetotrade refuses it):
# no trade can move it, so no hand-over or delivery is issued for it (Ivo Steel offered it ~1 h into a dead window, 2026-12-03).
# The Altar's law keystone needs a Season decision (docs/AUTONOMY.md iteration 14b).
UNTRADEABLE = {"law_talisman"}
HANDOVER_KEYSTONES = {"cosmic_talisman"}
EAST_BANKS = {"falador west", "falador east", "draynor", "edgeville", "varrock west", "varrock east"}


def giveable(h, job, runners):
    """how much of holding h may be consolidated (0: working stock)"""
    a = h["account"]
    if h["item"] in UNTRADEABLE: return 0
    j = job.get(a)
    if pile(a, h["item"], job): return h["n"]
    # a quest or casket keystone talisman in a bank is the house's to hand over, even from a Duelist (a Steel never uses one; the rune scimitar
    # in a Duelist's bank is its working stock and stays out)
    if h["item"] in HANDOVER_KEYSTONES and h["src"] == "bot-status bank": return h["n"]
    if j == "Smith" and h["item"] in SMITH_FLOOR and h["src"] == "bot-status bank":
        return max(0, h["n"] - SMITH_FLOOR[h["item"]])
    return 0 if working_stock(a, j, runners) else h["n"]


# The fed strong crafter (swarm fed.rs, Runecraft >= STRONG_RC) crafts ~10k runes an hour at the ruins' door; every delivery is a ~6 min round trip to the
# Architect while its Feeders wait, so it delivers in lumps (its rune stack banks at 5-6k): the first delivery, 1,575 runes after 3 min, cost 9 % of the run
ALTAR_LUMP = 5500
ALTAR_RUNES = {"firerune", "waterrune", "earthrune"}
STRONG_RC = 80
MIN_MOVE = {"bulk": 500, "stretch": 50, "keystone": 1}   # smaller pack holdings are not worth a trade
# house running stock, by item: never reserved or moved (pantry.rs reserve for swordfish; stock.rs XP_RESERVE-sized
# floor for the kit bars). A Faction's spec.steward.keep overrides.
KEEP = {"swordfish": 1000, "steel_bar": 4000, "mithril_bar": 500}
STACKS = {"bodyrune", "airrune", "mindrune", "waterrune", "earthrune", "firerune", "chaosrune", "cosmicrune", "naturerune",
          "lawrune", "arrow_shaft"}
BUILD_ORDER = ["blast-furnace", "farming", "slayer", "abyss-essence-pouches", "castle-wars"]
THREAD = {"blast-furnace": "build-blast", "farming": "build-farming", "slayer": "build-slayer",
          "abyss-essence-pouches": "build-abyss", "castle-wars": "build-castle-wars"}

# what it takes to make each stretch/keystone item (verified 2026-11-28 in server/content; docs/factions/WORKS.md v2)
# skill: the gate (fleet levels: wc fish mine cook thieve smith; fletch from the Cutler bands; rc; prayer; attack)
# site_key: the fleet site name(s) (bots/data/fleet-sites.json `sites[].name`) that serve the order on main; absent = none exists
# there (maples/yews/magic, the runite rocks, the Duelists' pens, the altars, the furnace are on unmerged branches or other
# systems). A machine key for the dealer (fleet.rs best_site) and bots/tools/orders.py; the prose `site` is for the board only.
GAPS = {
    "mithril_ore": {"skill": "mine", "level": 55, "job": "Digger", "bots": 10, "site": "the mithril rocks, the north ones too",
                    "site_key": ["mithril_falador_underground", "mithril_lumbridge_swamp"]},
    "runite_ore": {"skill": "mine", "level": 85, "job": "Digger", "bots": 1, "site": "the runite rocks past the ditch"},
    "runite_bar": {"skill": "smith", "level": 85, "job": "Smith", "bots": 1, "site": "the furnace", "site_key": ["furnace"], "needs": [("runite_ore", 1, None)]},
    "maple_logs": {"skill": "wc", "level": 45, "job": "Woodcutter", "bots": 6, "site": "the maples", "site_key": ["trees_maple"]},
    "magic_logs": {"skill": "wc", "level": 75, "job": "Woodcutter", "bots": 2, "site": "the magic trees", "site_key": ["trees_magic"]},
    # the Bowyer (swarm wood.rs, the yew crew's best fletcher) makes its own bowstrings: no ask to the Charter
    "magic_longbow": {"skill": "fletch", "level": 85, "job": "Woodcutter", "bots": 1, "site": "the yews (the Bowyer)", "site_key": ["trees_yew"],
                      "needs": [("magic_logs", 1, None), ("bow_string", 1, None), ("ranged_50", 1, None)]},
    # the Wardens' own wielders: the magic longbow wants Ranged 50 to wield (levelrequire/scripts/tier50.rs2). Delivering it needs only Fletching 85,
    # so this is the plan's chosen gate, not a production need. A training order only: once the house's best bot has it, nothing is asked
    "ranged_50": {"skill": "ranged", "level": 50, "job": "Woodcutter", "bots": 1, "site": "Fred's chickens", "train_only": True},
    "yew_longbow": {"skill": "fletch", "level": 70, "job": "Woodcutter", "bots": 1, "site": "the yews (the Bowyer)", "site_key": ["trees_yew"],
                    "needs": [("bow_string", 1, None)]},
    "bow_string": {"skill": "craft", "level": 10, "job": "Woodcutter", "bots": 1, "site": "the Taverley flax (the Bowyer)"},
    "dragon_bones": {"skill": "prayer", "level": 37, "job": "Duelist", "bots": 3, "site": "the green dragons in the north", "site_key": ["dragons"]},   # swarm hunts.rs DRAGONS (farm pen)
    "rune_scimitar": {"skill": "attack", "level": 60, "job": "Duelist", "bots": 3, "site": "the fire giants in the deep dungeon", "site_key": ["firegiants"]},   # swarm hunts.rs FIRE_GIANTS (farm pen)
    "firerune": {"skill": "rc", "level": 14, "job": "Crafter", "bots": 1, "site": "the fire altar", "site_key": ["fire"], "needs": [("fire_talisman", 1, "iron-oath")]},
    "earthrune": {"skill": "rc", "level": 9, "job": "Crafter", "bots": 1, "site": "the earth altar", "site_key": ["earth"], "needs": [("earth_talisman", 1, "iron-oath")]},
    "waterrune": {"skill": "rc", "level": 5, "job": "Crafter", "bots": 1, "site": "the water altar", "site_key": ["water"], "needs": [("water_talisman", 1, "iron-oath")]},
    "lawrune": {"skill": "rc", "level": 54, "job": "Crafter", "bots": 1, "site": "the law altar", "needs": [("law_talisman", 1, "iron-oath")]},
    "cosmicrune": {"skill": "rc", "level": 27, "job": "Crafter", "bots": 1, "site": "the cosmic altar", "needs": [("cosmic_talisman", 1, "iron-oath")]},
    "chaosrune": {"skill": "rc", "level": 35, "job": "Crafter", "bots": 1, "site": "the chaos altar in the north", "needs": [("chaos_talisman", 1, "iron-oath")]},
    # a drop below ground (the gem table): the Oath's dungeon giants. The Altar asks for it rather than fighting.
    "chaos_talisman": {"skill": "rc", "level": 1, "job": "Crafter", "bots": 0, "site": "", "needs": [("chaos_talisman", 1, "iron-oath")], "ask_only": True},
    # the keystones re-picked 2026-11-29 (WORKS.md): a Troll Stronghold reward (the Steels), a big-net casket (the Charter's
    # fishers), and the Altar's first Magic gate
    "law_talisman": {"skill": "rc", "level": 1, "job": "Crafter", "bots": 0, "site": "", "needs": [("law_talisman", 1, "iron-oath")], "ask_only": True},
    "cosmic_talisman": {"skill": "rc", "level": 1, "job": "Crafter", "bots": 0, "site": "", "needs": [("cosmic_talisman", 1, "falador-charter")], "ask_only": True},
    "water_orb": {"skill": "magic", "level": 56, "job": "Crafter", "bots": 1, "site": "the water obelisk",
                  "needs": [("stafforb", 1, None), ("cosmicrune", 3, "iron-oath")]},
    "stafforb": {"skill": "craft", "level": 46, "job": "Crafter", "bots": 1, "site": "the furnace"},
}
# The cosmic talisman (abyss/Altar keystone) is fished: the Charter's Fishers cast the Big Net at Catherby (swarm casket.rs, fleet site
# fish_casket_catherby), a casket holds one 1 time in 16, ~0.49 talismans/h a Fisher modelled
CASKET_ORDER = {"house": "falador-charter", "for": "ninth-altar", "item": "cosmic_talisman", "site_key": ["fish_casket_catherby"]}
CASKET_PER_TALISMAN = 4
CASKET_MAX_FISHERS = 8
FLEET_SKILLS = ["wc", "fish", "mine", "cook", "thieve", "smith"]
# training orders a fleet job on main can serve (fleet.rs pin_bot_with / wood::want), by skill: the highest target level it trains to, and
# what trains it. Anything else is a `no-capability` order (bots/tools/orders.py names the missing behaviour).
TRAINABLE = {"mine": (99, "Diggers: the highest ore band the level allows (fleet.rs pin_site_with)"),
             "fletch": (99, "the yew crew's best fletcher (wood.rs; fletches yews, strings the keystone bows)"),
             "magic": (99, "a ninth-altar RC Miner at the Falador farm's chickens (swarm mage.rs): wind strike to 17, wind bolt past it; "
                           "runes and food by hand-over from the army's stock (mage_moves)"),
             "ranged": (99, "a Greenwardens Woodcutter at Fred's chickens (swarm ranger.rs): a shortbow and iron arrows, the arrows picked back up; "
                            "kit and food by hand-over from the army's stock (ranger_moves)"),
             "craft": (99, "Crafting to 10: the Bowyer's bowstrings (wood.rs string_step); past it a ninth-altar RC Miner at the potter's wheel "
                           "(swarm potter.rs: clay from the Quartermaster by hand-over, bucket of water from the Edgeville well, bowls)")}
FLETCH_CREW = ["trees_yew"]   # the crew a fletch/craft training order keeps a bot on


def trainable(skill, level):
    """whether a fleet job on main trains `skill` up to `level` (TRAINABLE)"""
    t = TRAINABLE.get(skill)
    return bool(t and level <= t[0])


# ---------------------------------------------------------------- inputs
def items_table(path=os.path.join(ROOT, "bots/crates/swarm/src/architect.rs")):
    """name -> (obj, notable), from architect.rs ITEMS (the one table the desk books by)"""
    txt = open(path).read()
    body = txt[txt.index("pub const ITEMS"):]
    body = body[:body.index("];")]
    return {n: (int(o), b == "true") for n, o, b in re.findall(r'\("([a-z_]+)",\s*(\d+),\s*(true|false)\)', body)}


def banks_table(fleet=os.path.join(ROOT, "bots/crates/swarm/src/fleet.rs"), chat=os.path.join(ROOT, "bots/crates/swarm/src/chatmarket.rs")):
    """[(meeting bank name, (booth x, z))], in order: chatmarket.rs BANK_NAMES (the names a hand-over takes) with fleet.rs
    BANKS (their booths, the same order)"""
    with open(chat) as fh: t = fh.read()
    t = t[t.index("pub const BANK_NAMES"):]
    names = re.findall(r'"([a-z ]+)"', t[t.index("="):t.index("];")])
    names = [n for n in names if n != STATION_BANK]   # the last name is the guild booth, no fleet BANKS entry
    with open(fleet) as fh: f = fh.read()
    f = f[f.index("const BANKS"):]
    body = f[f.index("="):f.index("];")]
    booths = [(int(x), int(z)) for _, x, z in re.findall(r"\((\d+),\s*(\d+),\s*(\d+)\)", body)]
    if len(names) != len(booths): raise ValueError(f"BANK_NAMES has {len(names)} banks, fleet BANKS {len(booths)}")
    return list(zip(names, booths))


STATION_BANK = "fishing guild"   # chatmarket.rs BANK_NAMES' last name: the pantry owner's booth (GUILD_BOOTH)


def station_owners(ctx, prev=()):
    """accounts that run a station and never travel as a giver: the pantry owner (status fleet.pantry.owner; null while he is
    away, so every earlier record's `stationOwners` counts too). 2026-12-01: Ned Smith walked to Ardougne as the giver of a
    1,900 swordfish hand-over and the guild desk went silent. Their stock still counts; only the meeting moves."""
    out = set()
    for s in (ctx.get("states") or {}).values():
        o = ((s or {}).get("fleet") or {}).get("pantry", {}) or {}
        if o.get("owner"): out.add(o["owner"])
    for p in prev:
        out |= set(p or [])
    return out


def meeting_bank(pos, banks):
    """A hand-over's meeting bank: the bank nearest the giver (straight line; a dungeon tile maps 6400 south to the ground,
    chatmarket::nearest_bank_to's rule). "Bank to bank": the goods stay at their origin, the receiver comes to them
    (Ned Smith at the fishing guild → Ardougne, not Edgeville over White Wolf Mountain, 2026-11-28). None: no position."""
    if not pos: return None
    x, z = pos[0], pos[1] - 6400 if pos[1] >= 6400 else pos[1]
    return min(banks, key=lambda b: max(abs(b[1][0] - x), abs(b[1][1] - z)))[0]


GUILD_BOOTH_XZ = (2585, 3419)    # chatmarket.rs GUILD_BOOTH
GATES = {STATION_BANK: ("fish", 68)}   # a bank behind a level door: (FLEET_SKILLS key, level) the Fishing Guild's door asks
FARES = 2 * 30 + 10             # fleet.rs 2*BOAT_FARE+10: what a bot needs to cross White Wolf Mountain
COINS = 995


def west_side(x): return x < 2850   # fleet.rs west_side


def bot_facts(ctx):
    """account -> {pos, levels: {skill: lv}, coins} from every pod's fleet bots"""
    out = {}
    for s in (ctx.get("states") or {}).values():
        if not s: continue
        for b in (s.get("fleet") or {}).get("bots") or []:
            if not b.get("name"): continue
            lv = {sk: b["levels"][i] for i, sk in enumerate(FLEET_SKILLS) if b.get("levels") and i < len(b["levels"])}
            f = {"pos": b.get("pos"), "levels": lv, "coins": sum(n for o, n in b.get("inv") or [] if o == COINS), "on": bool(b.get("online")) or bool(b.get("pos"))}
            # every pod lists every fleet account: the pods it isn't running in carry zeroed, offline copies. The live one wins.
            if b["name"] not in out or (f["on"] and not out[b["name"]]["on"]): out[b["name"]] = f
    return out


def reaches(acct, bank, facts, booths):
    """None when `acct` can reach the meeting bank `bank`, else why not. A bank behind a level door needs the level (unknown
    reads as short); a bank west of White Wolf Mountain needs the boat fares from the mainland (unknown position: assumed
    able, as every bank before 2026-12-01 was)."""
    f = facts.get(acct) or {}
    if bank in GATES:
        sk, need = GATES[bank]
        have = (f.get("levels") or {}).get(sk)
        if have is None or have < need: return f"{sk} {have if have is not None else '?'} < {need} for the {bank}"
    bx = booths.get(bank, GUILD_BOOTH_XZ if bank == STATION_BANK else None)
    pos = f.get("pos")
    if bx and pos and pos[1] < 6400 and west_side(bx[0]) != west_side(pos[0]) and f.get("coins", 0) < FARES:
        return f"no boat fares ({f.get('coins', 0)} < {FARES} coins) from {pos[0]},{pos[1]} to the {bank}"
    return None


def pick_receiver(steward, giver, bank, house_accts, facts, booths):
    """-> (receiver, None) or (None, reason). The steward when it reaches the bank; else the house member that does and stands
    nearest the booth (a Fisher at the guild); a station owner never receives for its own hand-over."""
    why = reaches(steward, bank, facts, booths)
    if not why: return steward, None
    bx = booths.get(bank, GUILD_BOOTH_XZ if bank == STATION_BANK else (0, 0))
    ok = []
    for a in house_accts:
        if a in (steward, giver) or reaches(a, bank, facts, booths): continue
        p = (facts.get(a) or {}).get("pos")
        ok.append((max(abs(p[0] - bx[0]), abs(p[1] - bx[1])) if p else 10**6, a))
    if ok: return min(ok)[1], None
    return None, f"{steward} can't reach the {bank} ({why}) and no other house member can"


def positions(ctx):
    """account -> [x, z, level] from every pod's state"""
    out = {}
    for s in (ctx.get("states") or {}).values():
        if not s: continue
        for b in list(s.get("bots") or []) + list((s.get("fleet") or {}).get("bots") or []):
            if b.get("name") and b.get("pos"): out[b["name"]] = b["pos"]
    return out


def obj_names(items):
    """obj -> item name, for the base obj and its note"""
    m = {}
    for n, (o, notable) in items.items():
        m[o] = n
        if notable: m[o + 1] = n
    return m


def sts_of(owner):
    """a Bot's status.owner (swarm-0) -> the StatefulSet SWARM wants (swarm)"""
    if not owner: return None
    return owner[:-2] if owner.endswith("-0") else owner


def faction_of(bot):
    return (bot["metadata"].get("labels") or {}).get("rsarmy.dev/faction")


def holdings(ctx, items):
    """every visible holding: [{account, item, n, src}] (attributed) plus unattributed aggregates (account None).
    Per account and item the largest view wins (a pack count and a pack+bank count overlap)."""
    by_obj = obj_names(items)
    best = {}

    def put(account, item, n, src, pod):
        if not item or n <= 0: return
        k = (account, item)
        if k not in best or n > best[k]["n"]: best[k] = {"account": account, "item": item, "n": int(n), "src": src, "pod": pod}

    for b in ctx["bots"]:
        bank = (b.get("status") or {}).get("bank") or {}
        for k, n in bank.items():
            name = by_obj.get(int(k)) if str(k).isdigit() else (k if k in items else None)
            put(b["spec"]["account"], name, n, "bot-status bank", sts_of((b.get("status") or {}).get("owner")))
    for pod, s in ctx["states"].items():
        if not s: continue
        for b in list(s.get("bots") or []) + list((s.get("fleet") or {}).get("bots") or []):
            tot = {}
            for o, n in b.get("inv") or []:
                name = by_obj.get(o)
                if name: tot[name] = tot.get(name, 0) + n
            for name, n in tot.items(): put(b["name"], name, n, "pack", pod)
        f = s.get("fleet") or {}
        pan = f.get("pantry") or {}
        for kind, n in (pan.get("cooked") or {}).items():
            if pan.get("owner") and kind in items: put(pan["owner"], kind, n, "pantry (pack+bank)", pod)
        for lr in (f.get("loot_runners") or {}).values():
            for o, n in (lr.get("banked") or {}).items():
                name = by_obj.get(int(o))
                if lr.get("runner") and name: put(lr["runner"], name, n, "loot runner banked (since its start)", pod)
        bars = (f.get("qm") or {}).get("bars") or {}
        for metal, n in bars.items():
            name = f"{metal}_bar"
            # the aggregate is the Smiths' own banks summed: once status.bank names the holders it would count them twice
            # (46.8k steel read against ~25k real, 2026-11-29)
            if any(k[1] == name and v["src"] == "bot-status bank" for k, v in best.items()): continue
            if name in items and n: put(None, name, n, f"the Smiths' bars ({pod} fleet.qm.bars: holders not exported)", pod)
    return list(best.values())


def levels(ctx):
    """house -> skill -> (best level, account)"""
    fac = {b["spec"]["account"]: faction_of(b) for b in ctx["bots"]}
    out = {}

    def up(h, sk, lv, who):
        if not h or not lv: return
        cur = out.setdefault(h, {}).get(sk)
        if not cur or lv > cur[0]: out[h][sk] = (lv, who)

    for pod, s in ctx["states"].items():
        if not s: continue
        for b in (s.get("fleet") or {}).get("bots") or []:
            for i, sk in enumerate(FLEET_SKILLS):
                if b.get("levels") and i < len(b["levels"]): up(fac.get(b["name"]), sk, b["levels"][i], b["name"])
        for b in (s.get("duel") or {}).get("bots") or []:
            up(fac.get(b["name"]), "prayer", level_of(b.get("pray", 0)), b["name"])
            up(fac.get(b["name"]), "attack", b.get("att"), b["name"])
        m = s.get("main") or {}
        if m.get("name"): up(fac.get(m["name"]), "rc", m.get("level"), m["name"])
        # (the trainers are ninth-altar Miners; one with no Bot CR (Ada Chert, Crafting 57 vs the order's 46, idled 67 min on a never-closing order, 2026-12-12) still counts for the house)
        for a, v in (s.get("potters") or {}).items(): up(fac.get(a) or "ninth-altar", "craft", v.get("level"), a)   # the Crafting trainer (swarm potter.rs)
        for a, v in (s.get("mages") or {}).items(): up(fac.get(a) or "ninth-altar", "magic", v.get("level"), a)   # the Magic trainer (swarm mage.rs)
        for a, v in (s.get("rangers") or {}).items(): up(fac.get(a), "ranged", v.get("level"), a)   # the Ranged trainer (swarm ranger.rs)
        fl = (s.get("fleet") or {}).get("fletching") or {}
        bands = [int(k) for k, v in (fl.get("levels_by_5") or {}).items() if v]
        if bands and fl.get("cutler"): up(fac.get(fl["cutler"]), "fletch", max(bands), "the Cutler's crew (5-level band)")
    return out


def level_of(xp):
    pts = 0
    for lv in range(1, 100):
        pts += math.floor(lv + 300 * 2 ** (lv / 7))
        if pts / 4 > xp: return lv
    return 99


# ---------------------------------------------------------------- the plan (pure)
def owed_by_house(works, house):
    """[(work, item, kind, qty, delivered, owed)] for the house's aspects on open Works, in build order"""
    rows = []
    for w in sorted(works, key=lambda d: (BUILD_ORDER.index(d["metadata"]["name"]) if d["metadata"]["name"] in BUILD_ORDER else 99)):
        st = w.get("status") or {}
        if st.get("phase") in CLOSED: continue
        for a in w["spec"]["aspects"]:
            if a["house"] != house or not a.get("qty"): continue
            d = (st.get("delivered") or {}).get(f"{house}/{a['item']}", 0)
            rows.append({"work": w["metadata"]["name"], "item": a["item"], "kind": a.get("kind", "bulk"), "qty": a["qty"],
                         "delivered": d, "owed": max(0, a["qty"] - d)})
    return rows


def delivered_total(works, house, item):
    return sum(((w.get("status") or {}).get("delivered") or {}).get(f"{house}/{item}", 0) for w in works)


def cap_of(item):
    return RUNES_CAP if item in STACKS else DELIVER_CAP


def settle(prev_issued, works, house, hold, now):
    """-> (still in flight, settled to the Architect [entries with the rise seen], expired). An Architect delivery
    settles when the house's delivered total of the item rises past its base; a consolidation when the giver's holding
    fell by n (or, unseen, by age)."""
    live, done, gone = [], [], []
    for e in prev_issued:
        it = e["items"][0]
        age = now - e["at"]
        if e.get("to", ARCHITECT) == ARCHITECT:
            rise = delivered_total(works, house, it["item"]) - e["base"]
            if rise > 0: done.append({**e, "rise": min(rise, it["n"])}); continue
        else:
            h = hold.get((e["from"], it["item"]))
            if h is not None and h <= e["base"] - it["n"]: done.append({**e, "rise": it["n"]}); continue
        (gone if age > SETTLE_S else live).append(e)
    return live, done, gone


def plan_house(house, ctx, prev, items, lv=None):
    """one house's record for this run. prev = its last record (or {}). Pure: reads ctx, writes nothing."""
    now = ctx["now"]
    fac = next((f for f in ctx["factions"] if f["metadata"]["name"] == house), {"spec": {}})
    rules = (fac["spec"].get("steward") or {})
    steward = rules.get("account")
    keep = {**KEEP, **(rules.get("keep") or {})}
    lv = lv if lv is not None else levels(ctx)
    owner_pod = {b["spec"]["account"]: sts_of((b.get("status") or {}).get("owner")) for b in ctx["bots"]}
    job = {b["spec"]["account"]: (b.get("status") or {}).get("job") or b["spec"].get("job") for b in ctx["bots"]}
    label = {b["spec"]["account"]: faction_of(b) for b in ctx["bots"]}
    runners = loot_runners_of(ctx)
    lh = ctx.get("loot_holders")
    if lh is None: lh = loot_holders(ctx, [prev.get("lootHolders")])
    def held_as_stock(a): return bool(a) and working_stock(a, job.get(a), runners)
    rows = owed_by_house(ctx["works"], house)
    allh = holdings(ctx, items)
    # a holding is the house's by its holder's label, except a pen's loot (loot_holders); unattributed aggregates belong to
    # the house whose group the pod's fleet is (the Charter's Smiths)
    mine = [h for h in allh if (h["account"] is not None and house_of(h["account"], h["item"], label.get(h["account"]), lh) == house)
            or (h["account"] is None and house == "falador-charter")]
    hold = {(h["account"], h["item"]): h["n"] for h in mine}
    owed = {}
    for r in rows: owed[r["item"]] = owed.get(r["item"], 0) + r["owed"]
    # item -> the direct giver's holding (the largest), when it is worth a trip
    def set_aside(a, it): return job.get(a) == "Smith" and it in SMITH_FLOOR
    # A set-aside Smith delivers direct too: credit follows the giver's label, and a trade with the Architect's desk is one-
    # sided and proven, where a hand-over to the steward needs both at the booth and none had completed by 2026-11-29 (a
    # Smith waiting there is the bar-ferry harm moved onto the xp lead).
    def wood(h): return DIRECT_ITEMS.get(h["item"]) == job.get(h["account"]) and h["src"] == "bot-status bank"
    cand = [{**h, "n": h["n"] if job.get(h["account"]) in DIRECT_JOBS or wood(h) else giveable(h, job, runners)} for h in mine
            if h["account"] and (job.get(h["account"]) in DIRECT_JOBS or wood(h) or pile(h["account"], h["item"], job) or (set_aside(h["account"], h["item"]) and h["src"] == "bot-status bank"))]
    def least(it): return MIN_MOVE["keystone"] if any(r["item"] == it and r.get("kind") == "keystone" for r in rows) else MIN_MOVE["bulk"]
    strong = {a for a, (_, v) in altar_crafters(ctx).items() if (v.get("level") or 0) >= STRONG_RC}
    def lump(h): return ALTAR_LUMP if h["account"] in strong and job.get(h["account"]) == "Altar" and h["item"] in ALTAR_RUNES else 0
    # a strong crafter's holding under its lump waits (it is neither a direct delivery nor a pile to consolidate to the steward: a 1,650-rune
    # hand-over to Seers sent it 600 tiles from its line, 2026-12-03)
    cand = [h for h in cand if not (lump(h) and h["n"] < min(owed.get(h["item"], 0), lump(h)))]
    direct = {h["item"]: h for h in sorted(cand, key=lambda h: h["n"])
              if owed.get(h["item"]) and h["n"] >= min(owed[h["item"]], max(least(h["item"]), lump(h)))}
    banks = banks_table(); booths = dict(banks); facts = bot_facts(ctx)
    house_accts = sorted(a for a, l in label.items() if l == house)
    live, settled, expired = settle(prev.get("issued") or [], ctx["works"], house, hold, now)
    # a consolidation still in flight from a giver that is working stock now (issued before it was, or before it took the job),
    # or of an item a direct giver now delivers itself: dropped, so the hand-over is cancelled on this run (it would hold the
    # bot up to SETTLE_S otherwise). Likewise the steward's own Architect entry for that item: a direct giver takes the slot.
    def keep_live(e):
        it = e["items"][0]["item"]
        if e.get("to", ARCHITECT) != ARCHITECT and e["from"] in strong and job.get(e["from"]) == "Altar" and it in ALTAR_RUNES: return False   # the fed line's own
        if e.get("to", ARCHITECT) == ARCHITECT:
            return not (it in direct and e["from"] == steward and direct[it]["account"] != steward)
        if e.get("to", ARCHITECT) != ARCHITECT and e.get("bank") and reaches(e["to"], e["bank"], facts, booths): return False   # would be REFUSED: replan
        if it in HANDOVER_KEYSTONES and e.get("to", ARCHITECT) != ARCHITECT and e.get("bank") and e["bank"] not in EAST_BANKS: return False   # met at Seers, REFUSED: replan east
        return (not held_as_stock(e["from"]) or set_aside(e["from"], it) or pile(e["from"], it, job) or it in HANDOVER_KEYSTONES) and it not in direct
    dropped = [e for e in live if not keep_live(e)]
    live = [e for e in live if keep_live(e)]
    # every consolidation meets at the giver's nearest bank (an entry issued before the field had none: it read as Edgeville)
    pos = positions(ctx)
    owners = station_owners(ctx, [prev.get("stationOwners")])
    def meet(e):
        # a station owner stays at its booth and the receiver walks there
        b = STATION_BANK if e["from"] in owners else meeting_bank(pos.get(e["from"]), banks)
        if b: e["bank"] = b
    for e in live:
        if e.get("to", ARCHITECT) != ARCHITECT and (not e.get("bank") or (e["from"] in owners and e["bank"] != STATION_BANK)): meet(e)
    seq = prev.get("nextSeq", 1)
    rec = {"at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now)), "now": now, "house": house, "steward": steward,
           "works": rows, "keep": {}, "stock": {}, "reserve": {}, "reservePods": {}, "consolidate": [], "deliver": [],
           "surplus": {}, "requests": [], "notes": [], "settled": settled, "expired": expired, "dropped": dropped,
           "lootHolders": lh, "stationOwners": sorted(owners)}
    if not steward:
        rec["notes"].append("no steward (spec.steward.account unset): nothing reserved or moved")
    flight_arch, flight_cons = {}, {}   # item -> n still in flight, to the Architect / to the steward
    for e in live:
        it = e["items"][0]
        f = flight_arch if e.get("to", ARCHITECT) == ARCHITECT else flight_cons
        f[it["item"]] = f.get(it["item"], 0) + it["n"]
    # the steward's book: what it received and hasn't passed on. It banks what it receives, and its bank isn't visible,
    # so its pack alone would read 0 and the next run would send the same stock again.
    book = dict(prev.get("book") or {})
    # the same for a house member that received in the steward's place (a Fisher at the guild): account -> item -> n
    rbook = {a: dict(v) for a, v in (prev.get("rbook") or {}).items()}
    # Only the steward's own entries move the book: a direct giver's delivery never passed through it.
    for e in settled:
        it = e["items"][0]
        if e.get("to", ARCHITECT) != ARCHITECT:
            tgt = book if e["to"] == steward else rbook.setdefault(e["to"], {})
            tgt[it["item"]] = tgt.get(it["item"], 0) + e["rise"]
        elif e["rise"] < it["n"] and e["from"] == steward: book[it["item"]] = 0          # it gave short: it had no more
        elif e["rise"] < it["n"] and e["from"] in rbook: rbook[e["from"]][it["item"]] = 0
    for e in expired + dropped:
        it = e["items"][0]
        # never given: the steward still holds it, as far as its own bank view shows. An EXPIRED delivery is restored only up to that view
        # (Tuff's "nothing to give" expired at 45 min, the 300 came back into `book`, and it was re-issued from stock the bank no longer had)
        if e.get("to", ARCHITECT) == ARCHITECT and e["from"] == steward:
            back = it["n"] if e in dropped else min(it["n"], hold.get((steward, it["item"]), 0))
            book[it["item"]] = book.get(it["item"], 0) + back
        elif e.get("to", ARCHITECT) == ARCHITECT and e["from"] in rbook: rbook[e["from"]][it["item"]] = rbook[e["from"]].get(it["item"], 0) + it["n"]
    cons_live = {(e["from"], e["items"][0]["item"]) for e in live if e.get("to", ARCHITECT) != ARCHITECT}
    issued = list(live); new = 0
    # the ore a bar row still needs smelted (BAR_ORE): out of that ore's reserve and its deliveries
    yields = {}
    for bar, ore in BAR_ORE.items():
        if owed.get(bar) and owed.get(ore):
            short = keep.get(bar, 0) + owed[bar] - sum(h["n"] for h in mine if h["item"] == bar)
            if short > 0:
                yields[ore] = short
                rec["notes"].append(f"{ore}: {short:,} left out of the reserve for the smelters ({bar}: {owed[bar]:,} owed over the {keep.get(bar, 0):,} kept)")
    for item, need in owed.items():
        hs = [h for h in mine if h["item"] == item]
        total = sum(h["n"] for h in hs)
        k = keep.get(item, 0)
        avail = max(0, total - k)
        res = max(0, min(avail, need) - yields.get(item, 0))
        rec["stock"][item] = {"total": total, "holders": sorted(([h["account"] or "(unattributed)", h["n"], h["src"]] for h in hs), key=lambda x: -x[1])[:8]}
        if k: rec["keep"][item] = k
        if res: rec["reserve"][item] = res
        if avail > res: rec["surplus"][item] = avail - res
        # the reserve sits in the pods that hold it, largest first
        left = res
        for h in sorted(hs, key=lambda h: -h["n"]):
            if left <= 0: break
            pod = h["pod"] if h["account"] is None else (owner_pod.get(h["account"]) or h["pod"])
            put = min(left, h["n"]); left -= put
            if pod: rec["reservePods"].setdefault(pod, {}).setdefault(item, 0); rec["reservePods"][pod][item] += put
        # capability gaps: a stretch/keystone item the house doesn't hold
        kinds = {r["kind"] for r in rows if r["item"] == item and r["owed"] > 0}
        # A production order stays open while the house holds LESS than it still owes, not only while it holds none: a stretch row
        # (the Altar's runes) that banked its first few (191 of 17,973 fire, 2026-12-01) used to drop its Crafter order here, and with
        # it the line (altar.rs dwell), while 17,782 were still owed. Held >= owed is delivery-pending (hand-over/direct giver), no order.
        # A keystone held only as WORKING STOCK (Ada Steel's rune scimitar, a Duelist's own) is not one the steward can collect or hand
        # over, so it doesn't close the production order: the fire giants pen stayed undealt behind that one scimitar (2026-12-02).
        # Only what a giver may give (or the steward/Architect already holds) counts against a keystone.
        have = total
        if "stretch" in kinds and "keystone" not in kinds and item in ALTAR_RUNES:
            # a Duelist's runes (drops) are working stock, no giver: they cannot pay the row, so they don't close its production order either
            # (fire: 3,796 held read as covered while 1,159 sat with the Steels and 2,544 were collectable of 3,537 owed, 2026-12-03)
            have = sum(h["n"] for h in hs if h["account"] in (None, steward) or giveable(h, job, runners) > 0 or (h["account"] in strong and job.get(h["account"]) == "Altar"))
        if "keystone" in kinds and "stretch" not in kinds:
            have = sum(h["n"] for h in hs if h["account"] in (None, steward) or item in direct or giveable(h, job, runners) > 0)
            have += book.get(item, 0) + sum(v.get(item, 0) for v in rbook.values())
        if have < need and kinds & {"stretch", "keystone"}:
            rec["requests"] += gap_requests(house, item, need - have, lv, mine, ctx)
        if not steward or need <= 0: continue
        r = next((r for r in rows if r["item"] == item and r["owed"] > 0), None)
        if item in direct:
            # a direct giver (the Mule) delivers to the Architect itself: no consolidation, and the steward's entry steps aside
            d = direct[item]
            # (never past the reserve: the keep and an ore a bar row needs smelted stay; 0 waits for the next run)
            n = min(d["n"], need, r["owed"] if r else 0, cap_of(item), res)
            if not flight_arch.get(item) and new < MAX_NEW and r and n > 0:
                e = entry(house, seq, d["account"], ARCHITECT, item, n, r["work"], now, delivered_total(ctx["works"], house, item),
                          owner_pod.get(d["account"]) or d["pod"]); seq += 1; new += 1
                rec["deliver"].append(e); issued.append(e)
            continue
        # consolidation: bring the reserve (less what's in flight to the Architect) to the steward
        at_steward = max(hold.get((steward, item), 0), book.get(item, 0))
        at_relay = {a: max(hold.get((a, item), 0), v.get(item, 0)) for a, v in rbook.items() if max(hold.get((a, item), 0), v.get(item, 0)) > 0}
        want = min(res, need - flight_arch.get(item, 0)) - at_steward - sum(at_relay.values()) - flight_cons.get(item, 0)
        kind = "keystone" if "keystone" in kinds else ("stretch" if "stretch" in kinds else "bulk")
        # a move must be worth a trip: at least MIN_MOVE, and for bulk a twentieth of what is owed (a woodcutter's 3,000
        # shafts in its pack against 550,000 owed waits for its bank to be visible)
        least = max(MIN_MOVE[kind], need // 20 if kind == "bulk" else 0)
        small = 0
        # a keystone talisman meets on the altar crafters' side of the mountain (EAST_BANKS: a crafter's trip to Seers was REFUSED, exposed 1619 > 330),
        # at the east bank nearest the giver, and the giver already nearest one goes first (Ned Steel at Falador, not Ivo Steel at Burthorpe)
        kbanks = [b for b in banks if b[0] in EAST_BANKS] if item in HANDOVER_KEYSTONES else banks
        def far(h):
            p = pos.get(h["account"]) if h["account"] else None
            return min((max(abs(b[1][0] - p[0]), abs(b[1][1] - p[1])) for b in kbanks), default=10**6) if p else 10**6
        order = (lambda h: (far(h), -giveable(h, job, runners))) if item in HANDOVER_KEYSTONES else (lambda h: -giveable(h, job, runners) if h["account"] else 0)
        for h in sorted(hs, key=order):
            if want <= 0 or new >= MAX_NEW: break
            if h["account"] in (None, steward) or (h["account"], item) in cons_live: continue
            if h["account"] in strong and job.get(h["account"]) == "Altar" and item in ALTAR_RUNES: continue   # the fed line delivers its own lump
            g = giveable(h, job, runners)
            if g <= 0: continue
            n = min(g, want, cap_of(item))
            if n < min(least, want): small += 1; continue
            bank = STATION_BANK if h["account"] in owners else meeting_bank(pos.get(h["account"]), kbanks)
            # the receiver must reach that bank (a Thief at Lumbridge can't enter the Fishing Guild): else a house member that can
            recv, why = (steward, None) if not bank else pick_receiver(steward, h["account"], bank, house_accts, facts, booths)
            # a keystone talisman goes to an altar crafter (a DIRECT_JOBS job that delivers to the Architect itself, credited to the Altar), not
            # to a steward who mines essence ("not now: region Mine": 16 Talc > Ned hand-overs abandoned): the nearest one that reaches the bank
            if bank and item in HANDOVER_KEYSTONES:
                bx = booths.get(bank, (0, 0))
                # (the crafters are the RC pod's `bots`, not its fleet bots: their position comes from every pod's list, `pos`)
                crafters = [(max(abs(p[0] - bx[0]), abs(p[1] - bx[1])), a) for a in house_accts
                            if a != h["account"] and job.get(a) == "Altar" and not reaches(a, bank, facts, booths) and (p := (facts.get(a) or {}).get("pos") or pos.get(a))]
                if crafters: recv, why = min(crafters)[1], None
            if not recv:
                rec["notes"].append(f"{item}: {h['account']} meets at the {bank}: {why}; no hand-over planned")
                continue
            e = entry(house, seq, h["account"], recv, item, n, None, now, h["n"], owner_pod.get(h["account"]) or h["pod"]); seq += 1; new += 1
            # a consolidation is a hand-over (deliver.rs to_handovers): the receiver's pod runs the receiving side, so it gets the entry too
            if owner_pod.get(recv): e["rpod"] = owner_pod[recv]
            meet(e)
            rec["consolidate"].append(e); issued.append(e); want -= n
        if want > 0 and small:
            rec["notes"].append(f"{item}: {small} holders each under the {least:,} a move is worth (packs only; needs Bot status.bank)")
        if want > 0 and any(h["account"] is None for h in hs):
            rec["notes"].append(f"{item}: {sum(h['n'] for h in hs if h['account'] is None)} held by accounts the pods don't name "
                                "(needs Bot status.bank): not consolidated")
        stuck = [h for h in hs if h["account"] and held_as_stock(h["account"]) and h["n"] >= MIN_MOVE[kind] and giveable(h, job, runners) < MIN_MOVE[kind]]
        if want > 0 and stuck:
            rec["notes"].append(f"{item}: " + ", ".join(f"{h['account']} ({job[h['account']]}) holds {h['n']}" for h in stuck)
                                + " as working stock: not a giver (it reaches a bank through its own job)"
                                + (f"; a Smith's bank over {SMITH_FLOOR[item]:,} is set aside for the steward" if item in SMITH_FLOOR else ""))
        # delivery: what the steward holds, to the first Work in build order that still asks. One entry per item in
        # flight at a time: each settles on its own rise of the tally, so none is mistaken for another and re-sent.
        if flight_arch.get(item): continue
        n = min(at_steward, need, r["owed"] if r else 0, cap_of(item))
        if n > 0 and new < MAX_NEW:
            e = entry(house, seq, steward, ARCHITECT, item, n, r["work"], now, delivered_total(ctx["works"], house, item), owner_pod.get(steward)); seq += 1; new += 1
            rec["deliver"].append(e); issued.append(e)
            book[item] = max(0, book.get(item, 0) - n)
        elif at_relay and new < MAX_NEW and r:
            # a receiver that stood in for the steward carries the goods on to the Architect itself
            a, held = max(at_relay.items(), key=lambda kv: kv[1])
            n = min(held, need, r["owed"], cap_of(item))
            if n > 0:
                e = entry(house, seq, a, ARCHITECT, item, n, r["work"], now, delivered_total(ctx["works"], house, item), owner_pod.get(a)); seq += 1; new += 1
                rec["deliver"].append(e); issued.append(e)
                if a in rbook: rbook[a][item] = max(0, rbook[a].get(item, 0) - n)
    # The Altar's cosmic talisman is the Charter's Fishers' catch (swarm casket.rs: a crew at Catherby's Big Net spots): the Charter's own record
    # carries the job order, sized to the talismans still missing (CASKET_PER_TALISMAN Fishers each), until one exists in a bank
    if house == CASKET_ORDER["house"]:
        missing = sum(r["owed"] for r in owed_by_house(ctx["works"], CASKET_ORDER["for"]) if r["item"] == CASKET_ORDER["item"]) \
            - sum(h["n"] for h in allh if h["item"] == CASKET_ORDER["item"])
        if missing > 0:
            rec["requests"].append({"type": "job", "item": CASKET_ORDER["item"], "job": "Fisher", "bots": min(CASKET_MAX_FISHERS, CASKET_PER_TALISMAN * missing),
                                    "site": "Catherby's Big Net spots (caskets, 1 in 16 a cosmic talisman)", "n": missing, "skill": "fish",
                                    "level": 16, "best": 99, "site_key": list(CASKET_ORDER["site_key"]), "for": CASKET_ORDER["for"]})
    rec["book"] = {k: v for k, v in book.items() if v}
    rec["rbook"] = {a: {k: n for k, n in v.items() if n} for a, v in rbook.items() if any(v.values())}
    if house == CHARTER and (cr := clay_request(ctx)): rec["requests"].append(cr)   # (the potter's clay: the Charter's Diggers mine it)
    rec["requests"] = merge_requests(rec["requests"])
    rec["issued"] = issued
    rec["nextSeq"] = seq
    rec["landed"] = sorted({k for w in ctx["works"] for k in ((w.get("status") or {}).get("keystonesLanded") or []) if k.startswith(house + "/")})
    rec["events"] = events(prev, rec)
    rec["closedOrders"] = closed_orders(prev, rec)
    return rec


CLOSED_KEEP = 3 * 86400   # a closed order is remembered this long (orders.py tells served from vanished)


def closed_orders(prev, rec):
    """the job/training orders that were open in the last record and are gone from this one, plus the older ones still within
    CLOSED_KEEP (and not open again). A closed order is either served (its gap reached 0) or vanished (a stock gap closed by delivery,
    a keystone landed); only the live bots can tell (bots/tools/orders.py does: the bots still hold the site/level)."""
    mine = lambda r: r.get("type") in ("job", "training")
    open_now = {(r["type"], r["item"]) for r in rec["requests"] if mine(r)}
    keys = ("type", "item", "skill", "level", "bots", "job", "site_key")
    out = [c for c in prev.get("closedOrders") or [] if rec["now"] - c.get("at", 0) < CLOSED_KEEP and (c["type"], c["item"]) not in open_now]
    seen = {(c["type"], c["item"]) for c in out}
    for r in prev.get("requests") or []:
        if mine(r) and (r["type"], r["item"]) not in open_now and (r["type"], r["item"]) not in seen:
            out.append({**{k: r.get(k) for k in keys}, "at": rec["now"]})
    return out


# ---------------------------------------------------------------- the altar talismans (altar.rs; REQUIREMENTS.md W1)
# One talisman a crafter, never used up. An altar crafter reports in its pod's status `altars` {account: {site, talisman,
# want, ...}}; one that wants its site's talisman ("a fire talisman") gets it by a raw hand-over (handover.rs) from whoever
# banks most of it (Bot status.bank: toll.rs VIEW_EXTRA), at the giver's nearest bank. Cross-house is fine: the Steels' loot
# is the Oath's, and the Altar asks for it (GAPS "needs"). A Steel gives between fights (rcarmy's safe point).
ALTAR_TALISMANS = {"fire": ("fire_talisman", 1442), "earth": ("earth_talisman", 1440), "water": ("water_talisman", 1444)}
TAL_TAG = f"{TAG}-tal-"
TAL_SETTLE_S = 30 * 60   # handover.rs MAX_TIME is 20 min: an entry not settled by then is re-issued under a new tag


def altar_crafters(ctx):
    """account -> (pod, view) for every altar crafter a pod reports"""
    out = {}
    owner = {b["spec"]["account"]: sts_of((b.get("status") or {}).get("owner")) for b in ctx["bots"]}
    for pod, s in (ctx.get("states") or {}).items():
        for a, v in ((s or {}).get("altars") or {}).items():
            # every pod lists every assigned line (altar.rs status), a default view for the accounts it does not run: the owner pod's view
            # wins (Quartz read level 0 from swarm-wood, so a "never consolidated" strong crafter's 225 runes were sent to Edgeville, 2026-12-03)
            if a in out and owner.get(a) not in (None, pod): continue
            out[a] = (pod, v)
    return out


# a giver that can't trade now: handover.rs skips an entry whose side is retired (re-tried every 10 min), so an offline
# holder of the biggest bank would be picked again at every re-issue
TAL_AWAY = {"Offline", "Paused"}


def altar_ready(ctx):
    """site -> True when its talisman exists to hand over: a bank view shows one, or a crafter of the site already reports it. An
    ordered altar line (swarm altar.rs `line_cap`) starts only then: without a talisman a crafter would only train air."""
    held = {site for b in ctx["bots"] for k in ((b.get("status") or {}).get("bank") or {}) for site, (item, _) in ALTAR_TALISMANS.items() if k == item}
    held |= {v.get("site") for _, v in altar_crafters(ctx).values() if v.get("talisman")}
    return {site: site in held for site in ALTAR_TALISMANS}


def talisman_moves(ctx, prev, now):
    """-> (live + new raw handover entries, notes). An entry settles when its crafter reports the talisman, expires after
    TAL_SETTLE_S. Each giver gives at most what it banks, across every live entry."""
    crafters = altar_crafters(ctx)
    owner_pod = {b["spec"]["account"]: sts_of((b.get("status") or {}).get("owner")) for b in ctx["bots"]}
    banks, pos = banks_table(), positions(ctx)
    def wants(a, site):
        c = crafters.get(a)
        return bool(c) and c[1].get("site") == site and not c[1].get("talisman") and str(c[1].get("want") or "").endswith(f"{site} talisman")
    live = [e for e in prev or [] if now - e["at"] < TAL_SETTLE_S and wants(e["to"], e["site"])]
    out, notes = list(live), []
    used = {}
    for e in live: used[(e["from"], e["obj"])] = used.get((e["from"], e["obj"]), 0) + e["n"]
    for a, (pod, v) in sorted(crafters.items()):
        site = v.get("site")
        if site not in ALTAR_TALISMANS or not wants(a, site) or any(e["to"] == a for e in live): continue
        item, obj = ALTAR_TALISMANS[site]
        held = sorted(((n - used.get((b["spec"]["account"], obj), 0), b["spec"]["account"]) for b in ctx["bots"]
                       for k, n in ((b.get("status") or {}).get("bank") or {}).items() if k == item and b["spec"]["account"] != a
                       and (b.get("status") or {}).get("phase") not in TAL_AWAY), reverse=True)
        held = [h for h in held if h[0] > 0]
        if not held:
            notes.append(f"{a} wants a {site} talisman: no bank shows one ({item} has no holder in Bot status.bank)"); continue
        n, giver = held[0]
        e = {"from": giver, "to": a, "obj": obj, "n": 1, "noted": False, "tag": f"{TAL_TAG}{now}-{len(out)}", "at": now, "site": site,
             "pod": owner_pod.get(giver), "rpod": pod}
        b = meeting_bank(pos.get(giver), banks)
        if b: e["bank"] = b
        used[(giver, obj)] = used.get((giver, obj), 0) + 1
        out.append(e)
    return out, notes


SPARE_TAG = f"{TAL_TAG}spare-"
SPARE_ORDER = ("water", "earth")   # the stretch order after fire (rcarmy.rs strong_site): the next line's talisman rides in the owner's pack


def spare_moves(ctx, prev, now):
    """-> (live + new raw handover entries of the NEXT altar's talisman, giver -> the fed owner, notes). The fed owner (fed.rs) keeps one
    other altar talisman in its pack while its line needs no food (fire, earth), so the switch has no hand-over gap. Settles when the
    owner reports `spare`; expires after TAL_SETTLE_S; one entry per owner."""
    crafters = altar_crafters(ctx)
    owner_pod = {b["spec"]["account"]: sts_of((b.get("status") or {}).get("owner")) for b in ctx["bots"]}
    banks, pos = banks_table(), positions(ctx)
    def open_(e):
        c = crafters.get(e["to"])
        return bool(c) and c[1].get("fed") and not c[1].get("spare") and now - e["at"] < TAL_SETTLE_S
    live = [e for e in prev or [] if str(e.get("tag", "")).startswith(SPARE_TAG) and open_(e)]
    out, notes, used = list(live), [], {}
    for e in live: used[(e["from"], e["obj"])] = used.get((e["from"], e["obj"]), 0) + e["n"]
    for a, (pod, v) in sorted(crafters.items()):
        if not (v.get("fed") and v.get("spare_ok")) or v.get("spare") or any(e["to"] == a for e in live): continue
        nxt = next((x for x in SPARE_ORDER if x != v.get("site")), None)
        if not nxt: continue
        item, obj = ALTAR_TALISMANS[nxt]
        held = sorted(((n - used.get((b["spec"]["account"], obj), 0), b["spec"]["account"]) for b in ctx["bots"]
                       for k, n in ((b.get("status") or {}).get("bank") or {}).items() if k == item and b["spec"]["account"] != a
                       and (b.get("status") or {}).get("phase") not in TAL_AWAY), reverse=True)
        held = [h for h in held if h[0] > 0]
        if not held:
            notes.append(f"{a}: no {nxt} talisman to carry ahead (no bank shows one)"); continue
        n, giver = held[0]
        e = {"from": giver, "to": a, "obj": obj, "n": 1, "noted": False, "tag": f"{SPARE_TAG}{now}-{len(out)}", "at": now, "site": nxt,
             "pod": owner_pod.get(giver), "rpod": pod}
        b = meeting_bank(pos.get(giver), banks)
        if b: e["bank"] = b
        out.append(e)
    return out, notes


# ---------------------------------------------------------------- the Crafting trainer's clay (swarm potter.rs)
# The ninth altar's `train craft` order is served by one RC Miner at the Barbarian Village potter's wheel. It needs clay (the Diggers'
# clay: the Quartermaster holds thousands of notes, nothing else uses them) in its own bank: a raw hand-over of notes from the QM
# (handover.rs, `noted`: the trainer's bank deposit un-notes them). The trainer reports `bank_clay` in its pod's status `potters`.
CLAY_TAG = f"{TAL_TAG}clay-"
CLAY_OBJ = 434
CLAY_LOW = 300      # hand more over under this many in the trainer's bank (and pack)
CLAY_CHUNK = 1500   # notes per hand-over (a bowl is 33 xp with the oven, 18 without: Crafting 46 is ~3,800 clay)
CLAY_KEEP = 200     # the Quartermaster keeps these
QM_BANK = "falador west"   # where the Quartermaster stands (fleet qm_spot)


def potters(ctx):
    """account -> (pod, view) for every Crafting trainer a pod reports"""
    out = {}
    for pod, s in (ctx.get("states") or {}).items():
        for a, v in ((s or {}).get("potters") or {}).items(): out[a] = (pod, v)
    return out


def potter_moves(ctx, prev, now):
    """-> (live + new raw handover entries of clay notes Quartermaster -> trainer, notes)"""
    pots = potters(ctx)
    live = [e for e in prev or [] if e.get("site") == "clay" and now - e["at"] < TAL_SETTLE_S and e["to"] in pots]
    out, notes = list(live), []
    qm = next((b for b in ctx["bots"] if b["spec"].get("job") == "Quartermaster"), None)
    stock = max(((s or {}).get("fleet") or {}).get("qm", {}).get("stock", {}).get("clay", 0) for s in (ctx.get("states") or {}).values()) if ctx.get("states") else 0
    # (the pack's notes, plus the bank view: the Quartermaster banks each hand-in at once, so the pack alone read 0 with 2.7k in the bank)
    if qm: stock = max(stock, ((qm.get("status") or {}).get("bank") or {}).get("clay", 0))
    owner_pod = {b["spec"]["account"]: sts_of((b.get("status") or {}).get("owner")) for b in ctx["bots"]}
    pos = positions(ctx)
    for a, (pod, v) in sorted(pots.items()):
        have = v.get("bank_clay")
        if have is None or have >= CLAY_LOW or any(e["to"] == a for e in live): continue
        if not qm or stock <= CLAY_KEEP:
            notes.append(f"{a} wants clay: the Quartermaster holds {stock} clay notes"); continue
        giver = qm["spec"]["account"]
        n = min(CLAY_CHUNK, stock - CLAY_KEEP)
        e = {"from": giver, "to": a, "obj": CLAY_OBJ, "n": n, "noted": True, "tag": f"{CLAY_TAG}{now}-{len(out)}", "at": now, "site": "clay",
             "pod": owner_pod.get(giver), "rpod": pod}
        # the Quartermaster stays at its desk (Falador west bank, single-station roles): the trainer walks there. Its position is not always in the
        # pod state, and an entry with no bank meets at Edgeville (the first one walked Ada Smith 150 tiles, 2026-12-01)
        e["bank"] = meeting_bank(pos.get(giver), banks_table()) or QM_BANK
        out.append(e)
    return out, notes


# The Charter's Diggers mine the clay (iteration 12): the Quartermaster's clay stock is 0 (the Doric Gatherers that fed it were killed
# 2026-11-21, and no Digger site mined clay until the generated `clay_*` fleet sites), so the trainer's hand-overs above stall. The
# Charter's record carries an open Digger order (its own `house`, like the mithril order) while the potter still needs clay that
# neither the Quartermaster's notes nor the trainer's bank hold: the dealer (fleet.rs order_gaps) then sends that many Diggers to the
# clay sites, ahead of every ore band. Diggers bank clay and carry notes to the Quartermaster (`ore_in clay`), and the hand-overs go on.
CHARTER = "falador-charter"
CLAY_XP_46 = 67983     # Crafting 46 (the trainer's goal, the stafforb order)
CLAY_XP = 18           # a bowl (potter.rs: the oven's 15 more are left out)
# the fleet sites that mine clay (bots/data/fleet-sites.json, gen-fleet-sites.py ore_sites('clay'); a test pins the names) and the Diggers
# asked for: one a rock (the sites' caps; Rimmington's pair, the only clay a 10 hp bot reaches and works safely)
CLAY_SITES = ["clay_rimmington"]
CLAY_DIGGERS = 2


def clay_stock(ctx):
    return max([((s or {}).get("fleet") or {}).get("qm", {}).get("stock", {}).get("clay", 0) for s in (ctx.get("states") or {}).values()] or [0])


def clay_request(ctx, sites=CLAY_SITES):
    """-> the Charter's Digger order for clay (a `job` request: item clay, its own house in the control key), or None when the potter
    needs none (no trainer reports, its Crafting goal is reached, or the Quartermaster's notes and the trainer's bank cover what is left)"""
    pots = potters(ctx)
    if not pots or not sites: return None
    # clay still to mine: what the trainers' xp to 46 asks (18 xp a bowl), less the trainers' banks and the Quartermaster's notes
    left, banked = 0, 0
    for a, (pod, v) in pots.items():
        xp, lvl = v.get("xp"), v.get("level") or 0
        if lvl >= 46: continue
        left += (CLAY_XP_46 - xp) // CLAY_XP + 1 if xp is not None else 3800   # (xp unseen: the whole climb, potter.rs ~3,800)
        banked += v.get("bank_clay") or 0
    need = left - banked - max(0, clay_stock(ctx) - CLAY_KEEP)
    if need <= 0: return None
    return {"type": "job", "item": "clay", "job": "Digger", "bots": CLAY_DIGGERS, "site": "the clay rocks at Rimmington", "n": need,
            "skill": "mine", "level": 1, "best": 1, "site_key": list(sites)}


# ---------------------------------------------------------------- the Magic trainer's runes and food (swarm mage.rs)
# The ninth altar's `train magic` order is served by one RC Miner casting wind strike (to 17) and wind bolt at the Falador farm's chickens.
# Magic 56 is ~13,500 bolts: chaos 1 and air 2 each. Air is the army's (millions banked); chaos is scattered over the Steels' and the
# fishers' banks (no producer: the chaos altar). Each run tops the trainer's bank up from the biggest bank that is not working stock, by a
# raw hand-over (bank to bank, noted: false). The trainer reports its bank in its pod's status `mages`.
MAGE_TAG = f"{TAL_TAG}mage-"
MAGE_ITEMS = {  # status key: (obj, item, low (bank under it -> ask), chunk, least worth a hand-over)
    "bank_chaos": (562, "chaosrune", 600, 1500, 100),
    "bank_air": (556, "airrune", 4000, 30000, 2000),
    "bank_mind": (558, "mindrune", 150, 400, 100),
    "bank_food": (373, "swordfish", 8, 25, 8),
}
MAGE_BUSY = {"Crafter2", "Mule", "Feeder", "BankFerry", "Courier", "Runner", "Cook"}   # the RC army's air and the food desk are working stock
# the Steels bank thousands of chaos and mind runes (drops) they never cast; a Steel gives between fights (see the talismans)
MAGE_STEEL_RUNES = {"chaosrune", "mindrune"}
MAGE_REACH = 250   # tiles from the trainer's bank to a giver's meeting bank (Ardougne and Yanille are exposed walks: webwalk risk 1619)
MAGE_BANK = (3011, 3354)   # the trainer's bank (swarm mage.rs BANK)
MAGE_STRIKE_LEVEL = 17   # wind strike (mind) below it, wind bolt (chaos) from it
MAGE_PARALLEL = {"chaosrune": 2}   # live hand-overs of one item per trainer: one 170-rune giver stalled the cast loop (Finn Scoria, 1.4k xp/h, 2026-12-02)
MAGE_BIG = 1500   # a holder is worth at most this many runes (n/2 tiles each) when ranking the givers: big banks first
MAGE_FRESH_S = 15 * 60   # a giver whose status is older than this is not answering (offline, a stale CR): not picked
# The water orb (cw/Altar keystone): Charge Water Orb needs 3 cosmic runes at Magic 56; the Magic trainer is the caster, so its bank is topped up
# with a few cosmic runes from the biggest holder (the Oath's ask, answered by a hand-over instead of a post)
MAGE_COSMIC = (564, "cosmicrune", 3, 6)   # obj, status key, low (bank under it -> ask), chunk


def mages(ctx):
    """account -> (pod, view) for every Magic trainer a pod reports"""
    out = {}
    for pod, s in (ctx.get("states") or {}).items():
        for a, v in ((s or {}).get("mages") or {}).items(): out[a] = (pod, v)
    return out


def fresh(b, now):
    """the bot's status was written lately (`updated`, RFC 3339): an offline or silent account is not a giver. No stamp: believed."""
    u = (b.get("status") or {}).get("updated")
    if not u: return True
    try: return now - datetime.datetime.fromisoformat(u.replace("Z", "+00:00")).timestamp() < MAGE_FRESH_S
    except Exception: return True


def mage_moves(ctx, prev, now):
    """-> (live + new raw handover entries of runes and food, giver -> trainer, notes). One live entry per trainer and item."""
    ms = mages(ctx)
    live = [e for e in prev or [] if str(e.get("site", "")).startswith("mage-") and now - e["at"] < TAL_SETTLE_S and e["to"] in ms]
    job = {b["spec"]["account"]: (b.get("status") or {}).get("job") or b["spec"].get("job") for b in ctx["bots"]}
    banks = banks_table()
    reach = lambda name: name is None or math.dist(MAGE_BANK, dict(banks).get(name, (0, 9999))) <= MAGE_REACH
    live = [e for e in live if job.get(e["from"]) not in MAGE_BUSY and reach(e.get("bank"))]   # (the army's own stock, or a far meeting bank: dropped)
    out, notes = list(live), []
    owner_pod = {b["spec"]["account"]: sts_of((b.get("status") or {}).get("owner")) for b in ctx["bots"]}
    runners, pos, banks = loot_runners_of(ctx), positions(ctx), banks_table()
    used = {}
    for e in live: used[(e["from"], e["obj"])] = used.get((e["from"], e["obj"]), 0) + e["n"]
    for a, (pod, v) in sorted(ms.items()):
        for key, (obj, item, low, chunk, least) in MAGE_ITEMS.items():
            have = v.get(key)
            lvl = v.get("level") or 1
            if have is None or have >= low or sum(1 for e in live if e["to"] == a and e["obj"] == obj) >= MAGE_PARALLEL.get(item, 1): continue
            if (item == "mindrune" and lvl >= MAGE_STRIKE_LEVEL) or (item == "chaosrune" and lvl < MAGE_STRIKE_LEVEL): continue
            held = [(n - used.get((b["spec"]["account"], obj), 0), b["spec"]["account"]) for b in ctx["bots"]
                    for k, n in ((b.get("status") or {}).get("bank") or {}).items() if k == item and b["spec"]["account"] != a
                    and (b.get("status") or {}).get("phase") not in TAL_AWAY
                    and fresh(b, now)
                    and job.get(b["spec"]["account"]) not in MAGE_BUSY
                    and (not working_stock(b["spec"]["account"], job.get(b["spec"]["account"]), runners)
                         or (job.get(b["spec"]["account"]) == "Duelist" and item in MAGE_STEEL_RUNES))]
            held = [h for h in held if h[0] >= least and reach(meeting_bank(pos.get(h[1]), banks))]
            # the trainer walks to the giver's bank: big holders first (a holder's n is worth n/2 tiles up to MAGE_BIG; was n/10, which picked a
            # 170-rune giver next door over a 900 one in the reach and left the trainer waiting on it), the nearest of equals
            held.sort(key=lambda h: (math.dist(MAGE_BANK, (pos.get(h[1]) or (0, 9999))[:2]) - min(h[0], MAGE_BIG) / 2, h[1]))
            if not held:
                notes.append(f"{a} wants {item}: no bank that is not working stock shows {least}+"); continue
            n, giver = held[0]
            n = min(chunk, n)
            e = {"from": giver, "to": a, "obj": obj, "n": n, "noted": False, "tag": f"{MAGE_TAG}{now}-{len(out)}", "at": now, "site": f"mage-{item}",
                 "pod": owner_pod.get(giver), "rpod": pod}
            b = meeting_bank(pos.get(giver), banks)
            if b: e["bank"] = b
            used[(giver, obj)] = used.get((giver, obj), 0) + n
            out.append(e)
        # the water orb's 3 cosmic runes: the trainer is the caster, its bank holds them from now (nothing else spends them)
        cobj, citem, clow, cchunk = MAGE_COSMIC
        mine = next((b for b in ctx["bots"] if b["spec"]["account"] == a), None)
        cbank = ((mine or {}).get("status") or {}).get("bank") or {}
        if mine and v.get("bank_air") is not None and cbank.get(citem, 0) < clow and not any(e["to"] == a and e["obj"] == cobj for e in out):
            held = sorted(((n - used.get((b["spec"]["account"], cobj), 0), b["spec"]["account"]) for b in ctx["bots"]
                           for k, n in ((b.get("status") or {}).get("bank") or {}).items() if k == citem and b["spec"]["account"] != a
                           and (b.get("status") or {}).get("phase") not in TAL_AWAY and fresh(b, now)
                           and job.get(b["spec"]["account"]) not in MAGE_BUSY
                           and (not working_stock(b["spec"]["account"], job.get(b["spec"]["account"]), runners) or job.get(b["spec"]["account"]) == "Duelist")),
                          key=lambda h: (math.dist(MAGE_BANK, (pos.get(h[1]) or (0, 9999))[:2]) - min(h[0], 200), h[1]))
            held = [h for h in held if h[0] >= cchunk and reach(meeting_bank(pos.get(h[1]), banks))]
            if held:
                giver = held[0][1]
                e = {"from": giver, "to": a, "obj": cobj, "n": cchunk, "noted": False, "tag": f"{MAGE_TAG}{now}-{len(out)}", "at": now, "site": f"mage-{citem}",
                     "pod": owner_pod.get(giver), "rpod": pod}
                b = meeting_bank(pos.get(giver), banks)
                if b: e["bank"] = b
                used[(giver, cobj)] = used.get((giver, cobj), 0) + cchunk
                out.append(e)
            else: notes.append(f"{a} (the orb caster) wants {citem}: no reachable bank shows {cchunk}+")
    return out, notes


# ---------------------------------------------------------------- the Ranged trainer's kit and food (swarm ranger.rs)
# The Greenwardens' `train ranged` order is served by one east-side Woodcutter shooting Fred's chickens. A level-1 shortbow fires only bronze and
# iron arrows (a bow refuses ammo above its own level). Stock 2026-12-02 (player saves): iron arrows 38k banked (+17k in Steels' packs), bronze 2k,
# shortbows 135 banked, steel 13k (unusable until an oak shortbow). Each run tops the trainer's bank up by a raw hand-over (bank to bank, noted:
# false) from the nearest big holder that is not working stock; the trainer reports its bank in its pod's status `rangers`. The givers' banks show
# in Bot status.bank through toll.rs VIEW_EXTRA (shortbow, iron_arrow, bronze_arrow), as each bot next opens its bank.
RANGER_TAG = f"{TAL_TAG}ranger-"
RANGER_ITEMS = {  # status key: (obj, item, low (bank under it -> ask), chunk, least worth a hand-over)
    "bank_bow": (841, "shortbow", 1, 1, 1),
    "bank_arrows": (884, "iron_arrow", 300, 1500, 300),
    "bank_food": (373, "swordfish", 8, 25, 8),
}
RANGER_BANK = (3011, 3354)   # the trainer's bank (swarm ranger.rs BANK)


def rangers(ctx):
    """account -> (pod, view) for every Ranged trainer a pod reports"""
    out = {}
    for pod, s in (ctx.get("states") or {}).items():
        for a, v in ((s or {}).get("rangers") or {}).items(): out[a] = (pod, v)
    return out


def ranger_moves(ctx, prev, now):
    """-> (live + new raw handover entries of a bow, arrows and food, giver -> trainer, notes). One live entry per trainer and item."""
    rs = rangers(ctx)
    live = [e for e in prev or [] if str(e.get("site", "")).startswith("ranger-") and now - e["at"] < TAL_SETTLE_S and e["to"] in rs]
    job = {b["spec"]["account"]: (b.get("status") or {}).get("job") or b["spec"].get("job") for b in ctx["bots"]}
    banks = banks_table()
    reach = lambda name: name is None or math.dist(RANGER_BANK, dict(banks).get(name, (0, 9999))) <= MAGE_REACH
    live = [e for e in live if job.get(e["from"]) not in MAGE_BUSY and reach(e.get("bank"))]
    out, notes = list(live), []
    owner_pod = {b["spec"]["account"]: sts_of((b.get("status") or {}).get("owner")) for b in ctx["bots"]}
    runners, pos = loot_runners_of(ctx), positions(ctx)
    used = {}
    for e in live: used[(e["from"], e["obj"])] = used.get((e["from"], e["obj"]), 0) + e["n"]
    for a, (pod, v) in sorted(rs.items()):
        for key, (obj, item, low, chunk, least) in RANGER_ITEMS.items():
            have = v.get(key)
            if have is None or have >= low or any(e["to"] == a and e["obj"] == obj for e in live): continue
            held = [(n - used.get((b["spec"]["account"], obj), 0), b["spec"]["account"]) for b in ctx["bots"]
                    for k, n in ((b.get("status") or {}).get("bank") or {}).items() if k == item and b["spec"]["account"] != a
                    and (b.get("status") or {}).get("phase") not in TAL_AWAY
                    and job.get(b["spec"]["account"]) not in MAGE_BUSY
                    and (not working_stock(b["spec"]["account"], job.get(b["spec"]["account"]), runners) or job.get(b["spec"]["account"]) == "Duelist")]
            held = [h for h in held if h[0] >= least and reach(meeting_bank(pos.get(h[1]), banks))]
            # the trainer walks to the giver's bank: the nearest big holder first (a holder's n is worth n/10 tiles)
            held.sort(key=lambda h: (math.dist(RANGER_BANK, (pos.get(h[1]) or (0, 9999))[:2]) - min(h[0], 2000) / 10, h[1]))
            if not held:
                notes.append(f"{a} wants {item}: no bank that is not working stock shows {least}+"); continue
            n, giver = held[0]
            n = min(chunk, n)
            e = {"from": giver, "to": a, "obj": obj, "n": n, "noted": False, "tag": f"{RANGER_TAG}{now}-{len(out)}", "at": now, "site": f"ranger-{item}",
                 "pod": owner_pod.get(giver), "rpod": pod}
            b = meeting_bank(pos.get(giver), banks)
            if b: e["bank"] = b
            used[(giver, obj)] = used.get((giver, obj), 0) + n
            out.append(e)
    return out, notes


# ---------------------------------------------------------------- the fletching funnel (swarm wood.rs funnel_step)
# The Bowyer climbs Fletching 83 -> 85 (magic longbow) standing at Seers' bank: it fletches a full pack of logs, banks the bows and takes the
# next load, nonstop (2 ticks a log). The logs come to its bank as one noted hand-over each (a stack of notes is one trade slot), from the banks
# that hold them: the magic crew's (83.3 xp a log: the magic shortbow at 80) first, then the maples (58.3). A hand-over a ~2k-log chunk is ~45 min
# of fletching, so the Bowyer is never starved and each giver trades once. Bank to bank: the giver comes to Seers' (the crews bank there).
FLETCH_TAG = f"{TAL_TAG}fletch-"
FLETCH_BANK = "seers"
FLETCH_BANK_XZ = (2724, 3494)
FLETCH_LOGS = (  # (item, status key of the fletcher's bank, obj, the Fletching it needs, chunk, least worth a hand-over, kept at the giver)
    ("magic_logs", "bank_magic", 1513, 80, 2000, 100, 0),
    ("maple_logs", "bank_maple", 1517, 55, 3000, 500, 0),
)
FLETCH_LOW = 1200      # the fletcher's bank under it -> a hand-over (the last chunk is ~half spent, 2k logs a ~45 min)
FLETCH_REACH = 200     # tiles from Seers' booth to a giver (the crews' own side of the mountain)
FLETCH_TO = 85         # the magic longbow's Fletching: the funnel ends there


def fletchers(ctx):
    """account -> (pod, view) for every Bowyer a pod reports (fleet.wood.funnel)"""
    out = {}
    for pod, s in (ctx.get("states") or {}).items():
        f = (((s or {}).get("fleet") or {}).get("wood") or {}).get("funnel")
        if f and f.get("who"): out[f["who"]] = (pod, f)
    return out


def fletch_moves(ctx, prev, now):
    """-> (live + new raw handover entries of noted logs, giver -> the Bowyer, notes). One live entry per Bowyer and log."""
    fs = fletchers(ctx)
    live = [e for e in prev or [] if str(e.get("site", "")).startswith("fletch-") and now - e["at"] < TAL_SETTLE_S and e["to"] in fs]
    job = {b["spec"]["account"]: (b.get("status") or {}).get("job") or b["spec"].get("job") for b in ctx["bots"]}
    banks = banks_table()
    out, notes = list(live), []
    owner_pod = {b["spec"]["account"]: sts_of((b.get("status") or {}).get("owner")) for b in ctx["bots"]}
    runners, pos = loot_runners_of(ctx), positions(ctx)
    used = {}
    for e in live: used[(e["from"], e["obj"])] = used.get((e["from"], e["obj"]), 0) + e["n"]
    for a, (pod, v) in sorted(fs.items()):
        lvl = v.get("fletch") or 0
        if lvl >= FLETCH_TO or any(e["to"] == a for e in live): continue   # one entry in flight per Bowyer
        for item, key, obj, need, chunk, least, keep in FLETCH_LOGS:
            have = v.get(key)
            if lvl < need: continue
            if have is None or have >= FLETCH_LOW: break    # stocked (or unseen): the better kind is being fletched, the next waits
            held = [(n - keep - used.get((b["spec"]["account"], obj), 0), b["spec"]["account"]) for b in ctx["bots"]
                    for k, n in ((b.get("status") or {}).get("bank") or {}).items() if k == item and b["spec"]["account"] != a
                    and (b.get("status") or {}).get("phase") not in TAL_AWAY
                    and not working_stock(b["spec"]["account"], job.get(b["spec"]["account"]), runners)
                    and pos.get(b["spec"]["account"]) and math.dist(FLETCH_BANK_XZ, pos[b["spec"]["account"]][:2]) <= FLETCH_REACH]
            held = [h for h in held if h[0] >= least]
            if not held:
                notes.append(f"{a} wants {item} for the funnel: no bank near Seers' shows {least}+"); continue
            n, giver = max(held)
            n = min(chunk, n)
            e = {"from": giver, "to": a, "obj": obj, "n": n, "noted": True, "tag": f"{FLETCH_TAG}{now}-{len(out)}", "at": now, "site": f"fletch-{item}",
                 "pod": owner_pod.get(giver), "rpod": pod, "bank": FLETCH_BANK}
            used[(giver, obj)] = used.get((giver, obj), 0) + n
            out.append(e)
            break    # one log kind at a time: the better one's chunk first
    return out, notes


def entry(house, seq, frm, to, item, n, work, now, base, pod):
    """one deliver entry. `base`: the house's delivered total (to the Architect) or the giver's holding (to the steward)
    when issued, to see it land; `pod`: the giver's pod (its control file runs it)"""
    e = {"from": frm, "items": [{"item": item, "n": int(n)}], "tag": f"{TAG}-{house}-{seq:05d}", "at": now, "base": int(base), "pod": pod}
    if to != ARCHITECT: e["to"] = to
    if work: e["work"] = work
    return e


def gap_requests(house, item, need, lv, mine, ctx):
    g = GAPS.get(item)
    if not g: return [{"type": "unknown", "item": item, "n": need, "why": "no recipe in steward.GAPS"}]
    best = (lv.get(house) or {}).get(g["skill"])
    best_lv = best[0] if best else 0
    out = []
    if g.get("ask_only"):
        return [{"type": "ask", "item": sub, "n": n * need, "to": frm, "for": item} for sub, n, frm in g["needs"] if frm != house]
    if g.get("train_only") and best_lv >= g["level"]: return []
    if best_lv < g["level"]:
        out.append({"type": "training", "item": item, "skill": g["skill"], "level": g["level"], "best": best_lv,
                    "who": best[1] if best else None, "bots": g["bots"], "n": need,
                    "job": g["job"], "site_key": g.get("site_key")})
    else:
        # (the machine fields: job = the Rust Job name, site_key = fleet site name(s) or None; the prose ones feed the board)
        out.append({"type": "job", "item": item, "job": g["job"], "bots": g["bots"], "site": g["site"], "n": need,
                    "skill": g["skill"], "level": g["level"], "best": best_lv, "site_key": g.get("site_key")})
    held = {h["item"] for h in mine}
    # an altar talisman that exists in a bank is handed over by talisman_moves (a tool, never asked for): no ask to the Oath
    if ctx.get("bots"): held |= {item for site, (item, _) in ALTAR_TALISMANS.items() if altar_ready(ctx).get(site)}
    for sub, n, frm in g.get("needs", []):
        if sub in held: continue
        if frm and frm != house:
            out.append({"type": "ask", "item": sub, "n": n, "to": frm, "for": item})
        else:
            out += [r for r in gap_requests(house, sub, n, lv, mine, ctx) if r not in out]
    return out


def merge_requests(reqs):
    """one request per (type, item, skill/job); one ask per (item, house asked), its n summed and `for` listed"""
    out, asks = [], {}
    for r in reqs:
        if r["type"] == "ask":
            a = asks.setdefault((r["item"], r["to"]), {"type": "ask", "item": r["item"], "n": 0, "to": r["to"], "for": []})
            a["n"] += r["n"]
            if r["for"] not in a["for"]: a["for"].append(r["for"])
        elif not any(o["type"] == r["type"] and o["item"] == r["item"] for o in out):
            out.append(r)
    return out + list(asks.values())


def events(prev, rec):
    """what changed since the last record, for the posts: orders, deliveries, keystones landed, asks"""
    ev = []
    def order_key(r): return json.dumps({k: r.get(k) for k in ("type", "item", "skill", "job", "to")}, sort_keys=True)
    # orders: when the standing orders (not the reserve, which moves every run) differ from the last ones announced,
    # and at most every ORDERS_EVERY, so packs filling and emptying don't post every ten minutes
    new_orders = sorted({order_key(r) for r in rec["requests"] if r["type"] != "ask"})
    rec["ordersPosted"], rec["ordersAt"] = prev.get("ordersPosted"), prev.get("ordersAt", 0)
    if new_orders != rec["ordersPosted"] and rec["now"] - rec["ordersAt"] >= ORDERS_EVERY:
        rec["ordersPosted"], rec["ordersAt"] = new_orders, rec["now"]
        ev.append({"id": f"orders-{rec['now']}", "type": "orders", "requests": [r for r in rec["requests"] if r["type"] != "ask"],
                   "reserve": rec["reserve"]})
    for e in rec["settled"]:
        if e.get("to", ARCHITECT) == ARCHITECT:
            ev.append({"id": f"delivery-{e['tag']}", "type": "delivery", "item": e["items"][0]["item"], "n": e["rise"], "work": e.get("work")})
    for k in rec["landed"]:
        if k not in (prev.get("landed") or []):
            item = k.split("/", 1)[1]
            row = next((r for r in rec["works"] if r["item"] == item and r["kind"] == "keystone"), {})
            ev.append({"id": f"keystone-{k}", "type": "keystone", "item": item, "n": row.get("qty", 1), "work": row.get("work")})
    # asks: one event per house asked, listing the inputs that are new since the last record
    old_asks = {order_key(r) for r in prev.get("requests") or [] if r["type"] == "ask"}
    by_to = {}
    for r in rec["requests"]:
        if r["type"] == "ask" and order_key(r) not in old_asks: by_to.setdefault(r["to"], []).append(r)
    for to, rs in sorted(by_to.items()):
        fors = [f for r in rs for f in r["for"]]
        wks = list(dict.fromkeys(x["work"] for x in rec["works"] if x["item"] in fors))
        ev.append({"id": f"ask-{rec['house']}-{to}-{'.'.join(sorted(r['item'] for r in rs))}", "type": "ask", "to": to,
                   "items": [[r["item"], r["n"]] for r in rs], "for": fors, "works": wks, "work": wks[0] if wks else None})
    return ev


# ---------------------------------------------------------------- control keys (per pod, all houses merged)
def open_orders(rec):
    """the house's open orders the dealer can serve (fleet.rs `set_orders`): job orders that name a fleet site (house, job, site_key,
    bots, level; one without a site_key has no site on main), and the training orders `trainable` on main (train, skill, level)."""
    out = [{"house": rec["house"], "job": r["job"], "site_key": list(r["site_key"]), "bots": r["bots"], "level": r["level"], "item": r["item"]}
           for r in rec.get("requests") or []
           if r.get("type") == "job" and r.get("site_key") and r.get("job") and r.get("bots", 0) > 0]
    # an altar line (Crafter orders, swarm altar.rs): ready only while its talisman exists (`altarReady`, from the bank views)
    ready = rec.get("altarReady") or {}
    for o in out:
        if o["job"] == "Crafter": o["ready"] = any(ready.get(k) for k in o["site_key"])
    # training orders a fleet job on main can serve: the dealer PINS the house's best bot below `level` (fleet.rs pin_bot_with, wood::want);
    # `skill`/`level`/`train` are the key, `site_key` only names the crew a fletch/craft pin keeps. The rest are `no-capability`.
    for r in rec.get("requests") or []:
        if r.get("type") == "training" and trainable(r["skill"], r["level"]):
            out.append({"house": rec["house"], "job": "", "train": True, "skill": r["skill"], "level": r["level"], "bots": 1,
                        "site_key": list(FLETCH_CREW) if r["skill"] == "fletch" or (r["skill"] == "craft" and r["level"] <= 10) else [], "item": r["item"]})
    return out


def control_patches(recs, current, stewards, houses):
    """pod -> the JSON to merge into its control file. `recs`: every house's record this run (only `houses` are being
    written; the others' entries already in the control files are kept as they are). `current`: pod -> control file."""
    out = {}
    pods = set(current) | {p for r in recs.values() for p in r["reservePods"]} | {p for r in recs.values() for e in r.get("issued") or [] for p in (e.get("pod"), e.get("rpod")) if p} \
        | {p for h in houses for e in (recs.get(h) or {}).get("talismans") or [] for p in (e.get("pod"), e.get("rpod")) if p}
    mine_pfx = tuple(f"{TAG}-{h}-" for h in houses)
    for pod in sorted(pods):
        cur = current.get(pod) or {}
        keep = [e for e in (cur.get("deliver") or []) if not str(e.get("tag", "")).startswith(mine_pfx)]
        ours = []
        for h in houses:
            r = recs.get(h)
            if not r: continue
            for e in r["issued"]:
                if pod in (e.get("pod"), e.get("rpod")):
                    ours.append({k: e[k] for k in ("from", "to", "items", "work", "tag", "bank") if k in e})
        # reserves: our houses' items set (0 releases one), the others' left alone
        res = {}
        for h in houses:
            r = recs.get(h)
            if not r: continue
            for item in {x["item"] for x in r["works"]} | set((r.get("prevReserveItems") or {}).get(pod, [])):
                res[item] = res.get(item, 0) + r["reservePods"].get(pod, {}).get(item, 0)
        # orders: our houses' open job orders replace theirs; the other houses' stay (a list replaces, so [] releases)
        orders = [o for o in (cur.get("orders") or []) if o.get("house") not in houses]
        for h in houses:
            if recs.get(h): orders += open_orders(recs[h])
        out[pod] = {"deliver": keep + ours, "reserve": res, "steward": stewards, "orders": orders}
        # the altar talisman hand-overs (talisman_moves): ours replaced, every other entry (hand-written ones) kept
        tal = [e for h in houses for e in (recs.get(h) or {}).get("talismans") or [] if pod in (e.get("pod"), e.get("rpod"))]
        cur_h = cur.get("handover") or []
        if tal or any(str(e.get("tag", "")).startswith(TAL_TAG) for e in cur_h):
            out[pod]["handover"] = [e for e in cur_h if not str(e.get("tag", "")).startswith(TAL_TAG)] + \
                [{k: e[k] for k in ("from", "to", "obj", "n", "noted", "bank", "tag") if k in e} for e in tal]
    return out


# ---------------------------------------------------------------- the posts (templates + per-house voice; no LLM)
NAMES = {"steel_bar": ("steel bar", "steel bars"), "mithril_ore": ("mithril ore", "mithril ore"), "mithril_bar": ("mithril bar", "mithril bars"),
         "runite_bar": ("runite bar", "runite bars"), "runite_ore": ("runite ore", "runite ore"), "swordfish": ("swordfish", "swordfish"),
         "arrow_shaft": ("arrow shaft", "arrow shafts"), "maple_logs": ("maple log", "maple logs"), "magic_logs": ("magic log", "magic logs"),
         "magic_longbow": ("magic longbow", "magic longbows"), "clay": ("clay", "clay"), "yew_longbow": ("yew longbow", "yew longbows"),
         "big_bones": ("big bone", "big bones"), "dragon_bones": ("dragon bone", "dragon bones"), "rune_scimitar": ("rune scimitar", "rune scimitars"),
         "bodyrune": ("body rune", "body runes"), "firerune": ("fire rune", "fire runes"), "earthrune": ("earth rune", "earth runes"),
         "waterrune": ("water rune", "water runes"), "lawrune": ("law rune", "law runes"), "cosmicrune": ("cosmic rune", "cosmic runes"),
         "chaosrune": ("chaos rune", "chaos runes"), "bow_string": ("bowstring", "bowstrings"), "law_talisman": ("law talisman", "law talismans"),
         "cosmic_talisman": ("cosmic talisman", "cosmic talismans"), "chaos_talisman": ("chaos talisman", "chaos talismans"),
         "fire_talisman": ("fire talisman", "fire talismans"), "earth_talisman": ("earth talisman", "earth talismans"),
         "water_talisman": ("water talisman", "water talismans"), "water_orb": ("water orb", "water orbs"),
         "stafforb": ("unpowered orb", "unpowered orbs"), "ranged_50": ("magic longbow wielder", "magic longbow wielders")}
SKILL = {"wc": "Woodcutting", "mine": "Mining", "smith": "Smithing", "fletch": "Fletching", "rc": "Runecraft", "prayer": "Prayer",
         "attack": "Attack", "fish": "Fishing", "cook": "Cooking", "magic": "Magic", "craft": "Crafting", "ranged": "Ranged"}
WORDS = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"]


def name(item, n=2):
    s, p = NAMES.get(item, (item.replace("_", " "), item.replace("_", " ")))
    return s if n == 1 else p


def count(n, item):
    w = WORDS[n] if n < len(WORDS) else f"{n:,}"
    return f"{w} {name(item, n)}"


def mid(title):
    """a title inside a sentence: 'The Iron Oath' -> 'the Iron Oath'"""
    return "the " + title[4:] if title.startswith("The ") else title


def sentence(s):
    """capitalise each sentence's first letter (a slot can open one)"""
    return re.sub(r"(^|[.!?]\s+)([a-z])", lambda m: m.group(1) + m.group(2).upper(), s)


def listing(xs):
    return xs[0] if len(xs) == 1 else ", ".join(xs[:-1]) + " and " + xs[-1]


def hands(n):
    return (WORDS[n] if n < len(WORDS) else str(n)).capitalize() + (" hand" if n == 1 else " hands")


# Each house's voice (LORE.md and the Faction specs): an opening, how it says an order, and a closing line.
VOICE = {
    "falador-charter": {"open": "From the Charter's ledger.", "close": "No kit unissued, no order unfilled.",
                        "delivery": "Entered and paid: {what} to the Architect for {work}. The ledger balances.",
                        "keystone": "Mark it in ink, not chalk: {what} is in the Architect's hands for {work}. The Charter made it.",
                        "ask": "The Charter asks {to} for {what}, for {for_}. Name your price at the Exchange."},
    "greenwardens": {"open": "The Wardens' steward speaks.", "close": "The forest keeps its own bank.",
                     "delivery": "{what} went to the Architect for {work}. The forest gave it; we owe no one.",
                     "keystone": "{what} for {work}: cut and carried by Warden hands. The grove is a little greener.",
                     "ask": "The Wardens ask little. We ask {to} for {what}, for {for_}, and we will pay in kind."},
    "ninth-altar": {"open": "Read at the altar, by the steward of the Ninth Altar.", "close": "Every trip shortened is a prayer answered.",
                    "delivery": "{what} given to the Architect for {work}. Essence in, scripture out.",
                    "keystone": "{what} for {work}: a rune the Altar never bound before. Runelord keeps crafting.",
                    "ask": "The Altar asks {to} for {what}, for {for_}. The altar remembers who answers."},
    "iron-oath": {"open": "Sworn report from the Oath's steward.", "close": "Never retreat, never leave a sworn behind.",
                  "delivery": "{what} carried to the Architect for {work}. Counted at the Oathkeep wall.",
                  "keystone": "{what} for {work}, taken in the north and sworn over. The Oath keeps its word.",
                  "ask": "The Oath asks {to} for {what}, for {for_}. We pay in escorts, as always."},
}


def order_line(r):
    n = r.get("n", 2)
    what = count(n, r["item"]) if n < len(WORDS) else name(r["item"])
    if r["type"] == "training":
        return f"{hands(r['bots'])} to train {SKILL.get(r['skill'], r['skill'])} to {r['level']} for {what}; our best stands at {r['best']}."
    if r["type"] == "job":
        return f"{hands(r['bots'])} to {r['site']} for {what}."
    return ""


def post_text(rec, ev, titles, work_titles):
    v = VOICE.get(rec["house"])
    if not v: return None
    wt = lambda w: work_titles.get(w, w or "the works")
    if ev["type"] == "orders":
        lines = [order_line(r) for r in ev["requests"]][:4]
        held = [f"{count(n, i) if n < 13 else f'{n:,} ' + name(i)}" for i, n in sorted(ev["reserve"].items(), key=lambda x: -x[1])][:3]
        body = [v["open"], "Orders for the house."]
        if held: body.append("Held for the Architect, not to be spent: " + ", ".join(held) + ".")
        body += [l for l in lines if l]
        asked = rec.get("asked") or []
        if asked:
            body.append("Asked of us: " + listing([f"{count(a['n'], a['item'])} for {mid(titles.get(a['by'], a['by']))}" for a in asked[:3]]) + ".")
        body.append(v["close"])
    elif ev["type"] == "delivery":
        what = count(ev["n"], ev["item"]) if ev["n"] < 13 else f"{ev['n']:,} {name(ev['item'])}"
        body = [v["open"], sentence(v["delivery"].format(what=what, work=wt(ev["work"]))), v["close"]]
    elif ev["type"] == "keystone":
        body = [v["open"], sentence(v["keystone"].format(what="the " + (name(ev["item"], 1) if ev.get("n", 1) == 1 else count(ev["n"], ev["item"])), work=wt(ev["work"]))), v["close"]]
    elif ev["type"] == "ask":
        what = listing([count(n, i) for i, n in ev["items"]])
        fors = listing([mid(wt(w)) for w in ev.get("works") or []] or [name(f, 1) for f in dict.fromkeys(ev["for"])])
        body = [v["open"], v["ask"].format(to=mid(titles.get(ev["to"], ev["to"])), what=what, for_=fors), v["close"]]
    else:
        return None
    return " ".join(body)[:690]


def check_canon(text, known):
    """the council validator's proper-noun rule: a capitalised word not opening a sentence must be in the canon"""
    bad = []
    for m in re.finditer(r"(?<![.!?:]\s)(?<!^)\b([A-Z][a-zA-Z']+)", text):
        if m.start() == 0: continue
        w = m.group(1)[:-2] if m.group(1).endswith("'s") else m.group(1)
        if w not in known and m.group(1) not in known: bad.append(m.group(1))
    return bad


# ---------------------------------------------------------------- I/O
def kjson(kind):
    return json.loads(subprocess.run(K + ["get", kind, "-o", "json"], capture_output=True, text=True, check=True, timeout=120).stdout)["items"]


def swarm(pod, *args):
    r = subprocess.run([os.path.join(ROOT, "scripts/swarm.sh"), *args], env={**os.environ, "SWARM": pod}, capture_output=True, text=True, timeout=120)
    if r.returncode: raise RuntimeError(f"swarm.sh {' '.join(args)} on {pod}: {r.stderr.strip()[-200:]}")
    return r.stdout


def read_ctx():
    states, ctl, fallbacks = {}, {}, []
    for p in PODS:
        try: states[p] = json.loads(swarm(p, "state"))
        except Exception as e: print(f"steward: no state from {p} ({e})", file=sys.stderr); states[p] = None
        try: ctl[p] = json.loads(swarm(p, "ctl"))
        except Exception as e: print(f"steward: no control file from {p} ({e})", file=sys.stderr); ctl[p] = None
    facs = kjson("factions")
    # until infra/k8s/army/factions.yaml (spec.steward) is applied, the repo's stewards stand in
    try:
        import yaml
        repo = {d["metadata"]["name"]: d["spec"] for d in yaml.safe_load_all(open(os.path.join(ROOT, "infra/k8s/army/factions.yaml"))) if d}
        for f in facs:
            if not f["spec"].get("steward") and (repo.get(f["metadata"]["name"]) or {}).get("steward"):
                f["spec"]["steward"] = repo[f["metadata"]["name"]]["steward"]; fallbacks.append(f"faction {f['metadata']['name']}")
                print(f"steward: {f['metadata']['name']}: spec.steward from the repo (not applied yet)", file=sys.stderr)
    except (ImportError, OSError) as e:
        print(f"steward: no repo factions.yaml fallback ({e})", file=sys.stderr)
    works = kjson("works")
    # likewise the v2 tolls (infra/k8s/army/works.yaml): a live Work whose aspects have no kind is still v1
    sys.path.insert(0, HERE)
    import works as worksmod
    repo_w = {d["metadata"]["name"]: d["spec"] for d in worksmod.load()[1]}
    for w in works:
        if any("kind" not in a for a in w["spec"]["aspects"]) and w["metadata"]["name"] in repo_w:
            w["spec"] = repo_w[w["metadata"]["name"]]
            print(f"steward: {w['metadata']['name']}: v2 spec from the repo (not applied yet)", file=sys.stderr)
            fallbacks.append(f"work {w['metadata']['name']}")
    return {"works": works, "factions": facs, "bots": kjson("bots"), "states": states, "control": ctl, "now": int(time.time()),
            "fallbacks": fallbacks}


def rec_path(house):
    return os.path.join(STATE, f"steward-{house}.json")


def load_rec(house):
    try: return json.load(open(rec_path(house)))
    except (OSError, ValueError): return {}


def stewarded(ctx):
    return [f["metadata"]["name"] for f in ctx["factions"] if (f["spec"].get("steward") or {}).get("account")]


def plan_all(ctx, prevs=None):
    """`prevs`: house -> the last record, for a caller that read them somewhere else (requirements.py: the live ones off the
    ops-state PVC). The default is this machine's copy, which is the real one only inside the cluster."""
    items = items_table()
    lv = levels(ctx)
    recs = {}
    prevs = {h: (prevs.get(h) or {}) if prevs is not None else load_rec(h) for h in stewarded(ctx)}
    ctx["loot_holders"] = loot_holders(ctx, [p.get("lootHolders") for p in prevs.values()])
    for h in stewarded(ctx):
        prev = prevs[h]
        recs[h] = plan_house(h, ctx, prev, items, lv)
        recs[h]["prevReserveItems"] = {p: list(v) for p, v in (prev.get("reservePods") or {}).items()}
        recs[h]["posted"] = prev.get("posted", [])
    # the altar talismans ride on the Altar's record (its pods' control keys, its notes)
    if "ninth-altar" in recs:
        r = recs["ninth-altar"]
        r["talismans"], tn = talisman_moves(ctx, prevs["ninth-altar"].get("talismans"), ctx["now"])
        r["altarReady"] = altar_ready(ctx)
        r["notes"] += tn
        clay, cn = potter_moves(ctx, prevs["ninth-altar"].get("talismans"), ctx["now"])
        r["talismans"] += clay
        sp, spn = spare_moves(ctx, prevs["ninth-altar"].get("talismans"), ctx["now"])
        r["talismans"] += sp
        r["notes"] += spn
        r["notes"] += cn
        mm, mn = mage_moves(ctx, prevs["ninth-altar"].get("talismans"), ctx["now"])
        r["talismans"] += mm
        r["notes"] += mn
    # the Ranged trainer's kit rides on the Greenwardens' record (the same hand-over keys)
    if "greenwardens" in recs:
        r = recs["greenwardens"]
        rm, rn = ranger_moves(ctx, prevs["greenwardens"].get("talismans"), ctx["now"])
        r["talismans"] = (r.get("talismans") or []) + rm
        r["notes"] += rn
        fm, fn = fletch_moves(ctx, prevs["greenwardens"].get("talismans"), ctx["now"])
        r["talismans"] += fm
        r["notes"] += fn
    # an ask is a demand row on the house asked (STEWARDS.md "Inter-house asks"): it sees it in its own record
    for h, r in recs.items():
        r["asked"] = [{"by": o, **{k: q[k] for k in ("item", "n", "for")}} for o, ro in recs.items() if o != h
                      for q in ro["requests"] if q["type"] == "ask" and q["to"] == h]
    return recs


def summary(r):
    out = [f"{r['house']}: steward {r['steward']}"]
    for w in r["works"]:
        if w["owed"]: out.append(f"  owes {w['owed']:>8,} {w['item']:14} {w['kind']:8} {w['work']}")
    for i, s in r["stock"].items():
        out.append(f"  stock {i:14} {s['total']:>9,}  reserve {r['reserve'].get(i, 0):>8,}  keep {r['keep'].get(i, 0):>5,}  surplus {r['surplus'].get(i, 0):>9,}  top {s['holders'][:2]}")
    for e in r["consolidate"]: out.append(f"  consolidate {e['items'][0]['n']:>8,} {e['items'][0]['item']} {e['from']} -> {e['to']} at {e.get('bank', 'edgeville')} [{e['tag']}]")
    for e in r["deliver"]: out.append(f"  deliver     {e['items'][0]['n']:>8,} {e['items'][0]['item']} {e['from']} -> Architect for {e['work']} [{e['tag']}]")
    for e in r.get("talismans") or []: out.append(f"  talisman    {e['site']:>8} {e['from']} -> {e['to']} at {e.get('bank', 'edgeville')} [{e['tag']}]")
    for e in r.get("dropped") or []: out.append(f"  cancelled   {e['items'][0]['n']:>8,} {e['items'][0]['item']} {e['from']} -> {e.get('to', ARCHITECT)} [{e['tag']}]")
    for q in r["requests"]: out.append(f"  request {json.dumps(q)}")
    for q in r.get("asked") or []: out.append(f"  asked of us {json.dumps(q)}")
    for n in r["notes"]: out.append(f"  note: {n}")
    for e in r["events"]: out.append(f"  event {e['type']}: {e['id']}")
    return "\n".join(out)


LEDGER = "handover-ledger.jsonl"


def ledger_events(rec):
    """one house record -> the hand-over/delivery events of THIS run, for the durable ledger (logistics.py reads it): `issued` for the
    entries first issued this run (at == now), `settled` / `expired` / `dropped` as the record names them. The record keeps only the
    last run's, so this append is the only history."""
    now = rec["now"]
    out = []
    def row(ev, e, **x):
        it = e["items"][0]
        out.append({"t": now, "ev": ev, "house": rec["house"], "tag": e["tag"], "from": e["from"], "to": e.get("to", ARCHITECT), "item": it["item"],
                    "n": it["n"], "at": e.get("at"), "pod": e.get("pod"), **x})
    for e in rec.get("issued") or []:
        if e.get("at") == now: row("issued", e)
    for e in rec.get("settled") or []: row("settled", e, rise=e.get("rise"))
    for e in rec.get("expired") or []: row("expired", e)
    for e in rec.get("dropped") or []: row("dropped", e)
    for e in rec.get("talismans") or []:
        if e.get("at") == now: out.append({"t": now, "ev": "issued", "house": rec["house"], "tag": e["tag"], "from": e["from"], "to": e["to"], "item": e.get("obj"), "n": e.get("n"),
                                         "at": e.get("at"), "pod": e.get("pod"), "kind": "handover"})
    return out


def append_ledger(recs, houses):
    """a failure to write never stops the steward"""
    try:
        evs = [x for h in houses if h in recs for x in ledger_events(recs[h])]
        if evs:
            with open(os.path.join(STATE, LEDGER), "a") as f:
                for x in evs: f.write(json.dumps(x, sort_keys=True) + "\n")
    except OSError as e:
        print(f"steward: ledger write failed ({e})", file=sys.stderr)


def apply(recs, ctx, houses):
    stewards = {h: recs[h]["steward"] for h in recs}
    patches = control_patches(recs, {p: c for p, c in ctx["control"].items() if c is not None}, stewards, houses)
    os.makedirs(STATE, exist_ok=True)
    for pod, patch in patches.items():
        if ctx["control"].get(pod) is None: print(f"steward: skipped {pod} (no control file read)"); continue
        swarm(pod, "ctl", json.dumps(patch))
        print(f"  wrote {pod}: {len(patch['deliver'])} deliver entries, reserve {patch['reserve']}")
    for h in houses:
        if h not in recs: continue
        st = recs[h]["steward"]
        subprocess.run(K + ["label", "bot", re.sub(r"[^a-z0-9]+", "-", st.lower()).strip("-"), "rsarmy.dev/role=steward", "--overwrite"],
                       capture_output=True, text=True)
        json.dump(recs[h], open(rec_path(h), "w"), indent=1)
    append_ledger(recs, houses)
    push_site([h for h in houses if h in recs])


def push_site(houses):
    """the site's Stewards page (overseer/web/media.mjs): each written record; a failure never stops the steward"""
    try:
        sys.path.insert(0, HERE)
        import site_push
        site_push.push_stewards(houses)
    except BaseException as e:
        print(f"steward: site push failed ({e}); retry: bots/tools/site_push.py stewards", file=sys.stderr)


def cmd_plan(house, do_apply):
    ctx = read_ctx()
    recs = plan_all(ctx)
    houses = [house] if house else list(recs)
    for h in houses:
        if h not in recs: sys.exit(f"steward: no steward for {h} (Faction spec.steward.account)")
        print(summary(recs[h]))
    stewards = {h: recs[h]["steward"] for h in recs}
    if not do_apply:
        print("\n(dry run) control keys that --apply would merge:")
        for pod, p in control_patches(recs, {k: v for k, v in ctx["control"].items() if v}, stewards, houses).items():
            print(f"  {pod}: {json.dumps(p)[:1200]}")
        return
    if ctx["fallbacks"]:
        sys.exit("steward: refusing --apply: the live cluster lacks " + ", ".join(ctx["fallbacks"]) + " (apply the CRDs, works.yaml and factions.yaml first; works sync would book v2 items against v1 specs)")
    apply(recs, ctx, houses)


def cmd_show(house):
    for f in sorted(os.listdir(STATE)) if os.path.isdir(STATE) else []:
        if f.startswith("steward-") and f.endswith(".json") and (not house or f == f"steward-{house}.json"):
            print(summary(json.load(open(os.path.join(STATE, f)))), f"\n  (record {json.load(open(os.path.join(STATE, f)))['at']})")


def cmd_post(house, do_apply, fresh=False):
    sys.path.insert(0, HERE)
    import architect, council
    facs = kjson("factions")
    titles = {f["metadata"]["name"]: f["spec"]["title"] for f in facs}
    work_titles = {w["metadata"]["name"]: w["spec"]["title"] for w in kjson("works")}
    known = council.known_words(council.lore_text(), facs) | {"Architect", "Oathkeep", "Exchange"} | set(SKILL.values()) | {w for t in work_titles.values() for w in re.findall(r"[A-Z][a-z]+", t)}
    recs = plan_all(read_ctx()) if fresh else {}   # --fresh: this moment's plan, never written (a preview)
    do_apply = do_apply and not fresh
    for h in [house] if house else [f["metadata"]["name"] for f in facs]:
        rec = recs.get(h) if fresh else load_rec(h)
        if not rec: continue
        posted = set(rec.get("posted") or [])
        for ev in rec.get("events") or []:
            if ev["id"] in posted: continue
            body = post_text(rec, ev, titles, work_titles)
            if not body: continue
            thread = THREAD.get(ev.get("work") or next((f["spec"].get("season1") for f in facs if f["metadata"]["name"] == h), ""))
            bad = check_canon(body, known)
            tag = "REJECTED (not in the canon: " + ", ".join(bad) + ")" if bad else ("posted" if do_apply else "dry run")
            print(f"--- {rec['steward']} -> {thread} [{ev['type']}] {tag}\n{body}\n")
            if bad or not do_apply or not thread: continue
            try:
                architect.api("post", {"thread": thread, "author": rec["steward"], "body": body})
            except Exception as e:
                print(f"    post failed ({e}); it is retried on the next run", file=sys.stderr); continue
            architect.log({"thread": thread, "steward": rec["steward"], "event": ev["id"], "body": body})
            # recorded after each post, so a later failure can't post this one twice
            posted.add(ev["id"]); rec["posted"] = sorted(posted)
            json.dump(rec, open(rec_path(h), "w"), indent=1)
            push_site([h])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for c in ("plan", "show", "post", "run"):
        p = sub.add_parser(c)
        if c != "run": p.add_argument("--house")
        if c != "show":
            p.add_argument("--apply", action="store_true", help="write (the default is a dry run)")
            p.add_argument("--dry-run", action="store_true", help="the default; kept for symmetry with works.py")
        if c == "post": p.add_argument("--fresh", action="store_true", help="plan now and preview its posts (never writes)")
    a = ap.parse_args()
    if a.cmd == "plan": cmd_plan(a.house, a.apply and not a.dry_run)
    elif a.cmd == "run": cmd_plan(None, a.apply and not a.dry_run)
    elif a.cmd == "show": cmd_show(a.house)
    else: cmd_post(a.house, a.apply and not a.dry_run, a.fresh)


if __name__ == "__main__":
    main()
