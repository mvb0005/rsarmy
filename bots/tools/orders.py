#!/usr/bin/env python3
"""Order coverage (docs/AUTONOMY.md, iteration 0): how much of what the stewards ORDER is actually being served.

  bots/tools/orders.py            the table, then the total coverage line
  bots/tools/orders.py --json     the same as JSON
  bots/tools/orders.py --ctx F    read a saved {records, bots, states} instead of the cluster (tests, offline)

For every open job and training order of every house (asks are not orders for bots, so they are left out):
  requested  the order's `bots`
  qualified  the house's bots at or above the order's skill level
  serving    a JOB order: the house's bots whose live job is the order's job AND whose site is one of its `site_key` (crew
             membership, the same count wood.rs uses: a crewed tier's crew is whoever the crews put there, qualified or not).
             A TRAINING order (iteration 2): one bot while the dealer's pin holds (steward.TRAINABLE): Mining, a house Digger
             on the highest ore band on main its level allows; Fletching/Crafting <= 10, a house bot on the yew crew (the Bowyer's).
  reason     for each bot not served, ONE of
               no-site <branch>   the order names no site on main; <branch> has it, if any (wood-bows, oath-hunts, ...)
               no-bot             nobody (else) qualified: a job order's pool is short
               no-capability <x>  a training order no behaviour on main trains (x names the missing one)
               trainable          a training order the dealer can pin (not pinned yet)
               other-system <x>   a job the fleet's dealer does not deal (RC Crafters, Smith roles)
               actionable         could be served now: a qualified bot, a site on main, a job the dealer deals
  coverage = serving / requested over all orders (and over job orders alone). An order that CLOSED because it was served
  (the steward's record keeps `closedOrders`, 3 days) counts as requested and served while the live bots still hold it
  (job: its bots on its sites; training: a house bot at the target level); one the bots do not hold vanished for another
  reason (a stock gap closed by delivery) and is listed apart, not counted.

Inputs, all live:
  - the steward records from the ops-state PVC (liverec.py: kubectl exec on the host, the mounted files in the cluster).
    Never ~/.local/state/rsarmy (stale since 2026-11-28). A record older than 30 min stops the run with an error.
  - Bot status (job, owner pod) and each pod's state (per-bot site and levels, duel levels, the Cutler band), the same
    sources steward.py read_ctx uses. A record from before the machine keys (job, site_key) is keyed from steward.GAPS.
"""
import argparse, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import steward as stw   # noqa: E402
import liverec          # noqa: E402

# the jobs fleet::best_site / assign_job deal by site (fleet.rs assign_job: wc -> Woodcutter, mine -> Digger, thieve, else Fisher)
DEALT = {"Woodcutter", "Digger", "Fisher", "Thief", "Duelist", "Crafter"}   # (Duelists: farm.rs deals the hunts by the same orders, hunts.rs cap)
OTHER = {"Crafter": "RC Crafters (the army, altar.rs): an order with no altar site",
         "Smith": "Smith roles (assign_smith_roles, set once)"}
# an altar line (swarm altar.rs): the Crafters of an order are the bots whose job reads "Altar" and whose pod status `altars` names the site
LINE_JOB = {"Crafter": "Altar"}
# the unmerged branch that holds the missing site or behaviour, by item (checked 2026-12-01 against `git diff main...<branch>`)
BRANCH = {"maple_logs": "wood-bows", "magic_logs": "wood-bows", "yew_longbow": "wood-bows", "magic_longbow": "wood-bows",
          "dragon_bones": "oath-hunts", "rune_scimitar": "oath-hunts",
          "firerune": "rune-line", "earthrune": "rune-line", "waterrune": "rune-line", "lawrune": "rune-line",
          "cosmicrune": "rune-line", "chaosrune": "rune-line",
          "runite_ore": "charter-smithing", "runite_bar": "charter-smithing"}
# training orders: where the skill would be trained, by skill (a hint for the reader, not a reason)
TRAIN_HINT = {"mine": "charter-smithing has the Mining 85 training sites", "fletch": "wood-bows has the Bowyer",
              "ranged": "ranger.rs (a Greenwardens Woodcutter at Fred's chickens: a shortbow, iron arrows picked back up)",
              "magic": "mage.rs (ninth-altar RC Miner at the Falador farm's chickens: wind strike, wind bolt)", "craft": "the Bowyer to 10; potter.rs (ninth-altar RC Miner at the wheel) past it"}
# a training order no behaviour on main trains (steward.TRAINABLE says which do): the missing capability, by skill
MISSING = {"ranged": "a Ranged trainer: nothing shoots for xp (ranger.rs)",
           "magic": "a Magic trainer: no bot casts for xp (a spell-casting role that gets the house's best bot to Magic 56 for the water orb)",
           "craft": "a Crafting trainer past 10: the Bowyer's spinning stops at 10 (wood.rs SPIN_FLAX_AT); glassblowing at the Falador furnace "
                    "(Crafting 46 for the unpowered orb) or another role above it",
           "fletch": "a Fletching trainer", "mine": "a Mining trainer", "smith": "a Smithing trainer"}
SITES_JSON = os.path.join(os.path.dirname(HERE), "data", "fleet-sites.json")


def mine_sites():
    """the fleet's mining sites on main: (name, min level)"""
    return [(s["name"], s["min"]) for s in json.load(open(SITES_JSON))["sites"] if s["kind"] == "mine"]


def pinned(r, mine, table_site_mins):
    """the house bots a trainable order's pin holds now. `mine`: account -> bot_table entry (the house's bots). Mining: Digger on the
    highest ore band its level allows (the best bot below the target is the pin); Fletching/Crafting: on the yew crew."""
    if r["skill"] == "ranged":   # the house's Ranged trainer (swarm ranger.rs): a Greenwardens Woodcutter at Fred's chickens
        return [a for a, b in mine.items() if b.get("ranger")]
    if r["skill"] == "magic":   # the house's Magic trainer (swarm mage.rs): an RC Miner at the Falador farm's chickens
        return [a for a, b in mine.items() if b.get("mage")]
    if r["skill"] in ("fletch", "craft"):
        crew = [a for a, b in mine.items() if b["site"] in stw.FLETCH_CREW and b["job"] == "Woodcutter"]
        return crew + [a for a, b in mine.items() if r["skill"] == "craft" and b.get("potter") and a not in crew]   # (+ the house's Crafting trainer)
    below = [(b["lv"].get("mine", 0), a) for a, b in mine.items() if b["lv"].get("mine", 0) < r["level"]]
    if not below: return []
    lvl, a = max(below, key=lambda x: (x[0], [-ord(c) for c in x[1]]))
    top = max((m for _, m in table_site_mins if m <= lvl), default=0)
    on = dict(table_site_mins).get(mine[a]["site"])
    return [a] if on is not None and on >= top and mine[a]["job"] == "Digger" else []


def keys(r):
    """(job, site_key, where): the order's machine keys; a record written before them is keyed from steward.GAPS"""
    g = stw.GAPS.get(r["item"]) or {}
    if "site_key" in r: return r.get("job") or g.get("job"), r["site_key"], "record"
    return r.get("job") or g.get("job"), g.get("site_key"), "GAPS"


# ---------------------------------------------------------------- bots (pure)
def bot_table(bots, states):
    """account -> {house, job, site, lv: {skill: level}}. job: Bot status.job; site, levels: the pod the bot is online in
    (the pods' fleet lists name every account; only the owner's entry is live)."""
    out = {}
    for b in bots:
        acct = b["spec"]["account"]
        out[acct] = {"house": stw.faction_of(b), "job": (b.get("status") or {}).get("job") or b["spec"].get("job"), "bank": (b.get("status") or {}).get("bank") or {},
                     "site": b["spec"].get("site"), "lv": {}, "online": False}
    for pod, s in sorted((states or {}).items()):
        if not s: continue
        for e in (s.get("fleet") or {}).get("bots") or []:
            t = out.get(e["name"])
            if t is None or (t["online"] and not e.get("online")): continue
            if e.get("online"): t["online"] = True; t["site"] = e.get("site") or t["site"]
            if e.get("anvil") is not None: t["anvil"] = e["anvil"]   # a Smith's role: True the Varrock anvils, False the Falador furnace (set once)
            if e.get("levels"):
                for i, sk in enumerate(stw.FLEET_SKILLS):
                    if i < len(e["levels"]) and (e.get("online") or not t["lv"].get(sk)): t["lv"][sk] = e["levels"][i]
        for e in (s.get("duel") or {}).get("bots") or []:
            t = out.get(e["name"])
            if t is not None:
                t["pen"] = None if e.get("quest") else e.get("pen") or t.get("pen")   # the hunt it is dealt (a Steel on a quest holds none)
                t["lv"]["attack"] = max(t["lv"].get("attack", 0), e.get("att") or 0)
                t["lv"]["prayer"] = max(t["lv"].get("prayer", 0), stw.level_of(e.get("pray", 0)) or 0)
        for a, v in (s.get("altars") or {}).items():
            if a in out: out[a]["altar"] = v.get("site"); out[a]["altar_talisman"] = bool(v.get("talisman"))
        for a, v in (s.get("potters") or {}).items():   # the Crafting trainer (swarm potter.rs): the potter's wheel
            if a in out: out[a]["potter"] = v; out[a]["lv"]["craft"] = max(out[a]["lv"].get("craft", 0), v.get("level") or 0)
        for a, v in (s.get("rangers") or {}).items():   # the Ranged trainer (swarm ranger.rs)
            if a in out: out[a]["ranger"] = v; out[a]["lv"]["ranged"] = max(out[a]["lv"].get("ranged", 0), v.get("level") or 0)
        for a, v in (s.get("mages") or {}).items():   # the Magic trainer (swarm mage.rs)
            if a in out: out[a]["mage"] = v; out[a]["lv"]["magic"] = max(out[a]["lv"].get("magic", 0), v.get("level") or 0)
        m = s.get("main") or {}
        if m.get("name") in out: out[m["name"]]["lv"]["rc"] = max(out[m["name"]]["lv"].get("rc", 0), m.get("level") or 0)
        fl = (s.get("fleet") or {}).get("fletching") or {}
        bands = [int(k) for k, v in (fl.get("levels_by_5") or {}).items() if v]
        if bands and fl.get("cutler") in out: out[fl["cutler"]]["lv"]["fletch"] = max(bands)   # the crew's best 5-level band
    return out


def text(r, job, site_key):
    """the order in a few words from its machine fields"""
    if r["type"] == "training": return f"train {r['skill']} {r.get('best', '?')} -> {r['level']} ({r['item']})"
    return f"{job} to {', '.join(site_key) if site_key else r.get('site')} ({r['skill']} {r['level']}; {r['item']})"


def coverage(records, bots, states):
    """one row per open job/training order of every house, and the totals"""
    table = bot_table(bots, states)
    rows = []
    for house in sorted(records):
        for r in records[house].get("requests") or []:
            if r["type"] not in ("job", "training"): continue
            job, site_key, kw = keys(r)
            mine = {a: b for a, b in table.items() if b["house"] == house}
            qual = [a for a, b in mine.items() if b["lv"].get(r["skill"], 0) >= r["level"]]
            requested = int(r.get("bots") or 1)
            if r["type"] == "job" and site_key:
                # crew membership counts, qualified or not (wood.rs: the yew crew is the best fletchers it has, not "Fletching 70")
                serving = [a for a, b in mine.items() if b["job"] == job and (b["site"] in site_key or (job == "Duelist" and b.get("pen") in site_key))]
                if job == "Smith":   # a Smith at the order's level on the furnace (fleet.rs assign_smith_roles: chosen once, never flipped)
                    serving = [a for a in qual if mine[a]["job"] == "Smith" and mine[a].get("anvil") is False]
                if job in LINE_JOB:   # the Crafters on the order's altar, whichever house's account the steward dealt (the line is the RC pod's)
                    serving = [a for a, b in table.items() if b["job"] == LINE_JOB[job] and b.get("altar") in site_key]
            elif r["type"] == "training" and stw.trainable(r["skill"], r["level"]):
                serving = pinned(r, mine, mine_sites())
                requested = 1
            else:
                serving = []
            unserved = max(0, requested - len(serving))
            reasons = {}
            if unserved:
                if r["type"] == "training":
                    reasons["trainable" if stw.trainable(r["skill"], r["level"]) else "no-capability"] = unserved
                elif job == "Smith":
                    # a qualified Smith is chosen for the furnace only while its role is unset; a set role is never flipped
                    reasons["no-bot"] = unserved
                    on_anvil = [a for a in qual if mine[a]["job"] == "Smith" and mine[a].get("anvil") is True]
                    detail_smith = ("blocker: " + ", ".join(on_anvil) + " (smith >= " + str(r["level"]) + ") work the anvils, a role set once (a flip is a 240-tile walk: STEWARDS.md 'Charter mining')"
                                    if on_anvil else "blocker: no Smith at smith " + str(r["level"]) + " yet; the next unassigned one that reaches it takes the furnace (fleet.rs assign_smith_roles)")
                elif job not in DEALT:
                    reasons["other-system"] = unserved
                elif not site_key:
                    reasons["no-site"] = unserved
                elif job in LINE_JOB:
                    # the line needs its talisman (held by any bot: Bot status.bank, or the crafter's own view); else it can't start
                    items = [stw.ALTAR_TALISMANS[k][0] for k in site_key if k in stw.ALTAR_TALISMANS]
                    have = any(b["bank"].get(i) for b in table.values() for i in items) or any(b.get("altar_talisman") for b in table.values() if b.get("altar") in site_key)
                    reasons["actionable" if have else "no-talisman"] = unserved
                else:
                    pool = len([a for a in qual if a not in serving])   # (qualified bots not already there)
                    if min(unserved, pool): reasons["actionable"] = min(unserved, pool)
                    if unserved > pool: reasons["no-bot"] = unserved - pool
            detail = []
            if job == "Smith" and "no-bot" in reasons: detail.append(detail_smith)
            if "other-system" in reasons: detail.append(OTHER.get(job, job))
            if (reasons.get("other-system") or reasons.get("no-site")) and not site_key and r["item"] in BRANCH:
                detail.append("site/behaviour on branch " + BRANCH[r["item"]])
            elif "no-site" in reasons: detail.append("no branch has it")
            if "no-talisman" in reasons: detail.append("blocker: no " + "/".join(site_key) + " talisman held by any bot (the wizards pen drops fire and water: farm.rs DARK_WIZARDS)")
            if "no-capability" in reasons: detail.append("missing: " + MISSING.get(r["skill"], "a " + r["skill"] + " trainer"))
            elif r["type"] == "training" and "trainable" in reasons: detail.append(stw.TRAINABLE[r["skill"]][1])
            rows.append({"house": house, "type": r["type"], "item": r["item"], "order": text(r, job, site_key), "job": job,
                         "skill": r["skill"], "level": r["level"], "site_key": site_key, "keys_from": kw,
                         "requested": requested, "qualified": len(qual), "serving": len(serving), "serving_bots": serving,
                         "reasons": reasons, "detail": detail})
    closed, vanished = closed_rows(records, table, rows)
    rows += closed
    req = sum(x["requested"] for x in rows)
    srv = sum(min(x["serving"], x["requested"]) for x in rows)
    jobs = [x for x in rows if x["type"] == "job"]
    jreq, jsrv = sum(x["requested"] for x in jobs), sum(min(x["serving"], x["requested"]) for x in jobs)
    by = {}
    for x in rows:
        for k, n in x["reasons"].items(): by[k] = by.get(k, 0) + n
    blind, pending = blind_rows(records)
    return {"orders": rows, "vanished": vanished, "blind": blind, "pending": pending, "totals": {"closed_served": sum(x["serving"] for x in closed), "requested": req, "serving": srv, "coverage": round(srv / req, 3) if req else None,
                                       "job_requested": jreq, "job_serving": jsrv, "job_coverage": round(jsrv / jreq, 3) if jreq else None,
                                       "by_reason": by}}


def closed_rows(records, table, open_rows):
    """(rows, vanished): the orders that CLOSED since the last record (steward.closed_orders, kept 3 days) and that the live bots still
    hold (a row each, requested = served = the bots holding it) and those they don't (vanished: a delivery closed a stock gap, not us)"""
    held, gone = [], []
    for house in sorted(records):
        for c in records[house].get("closedOrders") or []:
            if any(x["house"] == house and x["item"] == c["item"] and x["type"] == c["type"] for x in open_rows): continue
            job, site_key, _ = keys(c)
            mine = {a: b for a, b in table.items() if b["house"] == house}
            if c["type"] == "job" and site_key:
                holding = [a for a, b in mine.items() if b["job"] == job and b["site"] in site_key]
                if job in LINE_JOB:   # an altar line is the "Altar" job on its site (its Bot status.job reads Altar, never Crafter): else every closed
                    holding = [a for a, b in table.items() if b["job"] == LINE_JOB[job] and b.get("altar") in site_key]   # Crafter order read "vanished"
            else:
                holding = [a for a, b in mine.items() if b["lv"].get(c["skill"], 0) >= c["level"]][:1]
            row = {"house": house, "type": "closed-" + c["type"], "item": c["item"], "order": text(c, job, site_key), "job": job, "skill": c["skill"],
                   "level": c["level"], "site_key": site_key, "requested": int(c.get("bots") or 1), "qualified": len(holding),
                   "serving": min(len(holding), int(c.get("bots") or 1)), "serving_bots": holding, "reasons": {}, "detail": ["closed: served"]}
            (held if holding else gone).append(row)
    return held, [{"house": g["house"], "order": g["order"]} for g in gone]


def blind_rows(records):
    """The blind spot (2026-12-02: three owed Altar rune rows had no order while coverage read 90%): every owed stretch/keystone row
    that the house does not hold enough of and that no open order produces. -> [{house, work, item, owed, held, why, closed}]
    "No open order" = the record's `requests` has no job, training, ask or unknown entry for the item (an ask `for` it counts too).
    A row the house already holds >= owed is delivery-pending (listed under `pending`, iteration 11's), not blind."""
    blind, pending = [], []
    for house in sorted(records):
        rec = records[house]
        reqs = rec.get("requests") or []
        closed = {c["item"] for c in rec.get("closedOrders") or []}
        seen = set()
        for w in rec.get("works") or []:
            item = w["item"]
            if w.get("owed", 0) <= 0 or w.get("kind") not in ("stretch", "keystone") or (item, w["work"]) in seen: continue
            seen.add((item, w["work"]))
            held = ((rec.get("stock") or {}).get(item) or {}).get("total", 0)
            row = {"house": house, "work": w["work"], "item": item, "owed": w["owed"], "held": held, "closed": item in closed}
            if held >= w["owed"]: pending.append(row); continue
            if any(q.get("item") == item or item in (q.get("for") or []) for q in reqs): continue
            blind.append({**row, "why": "owed, held under owed, no open order" + (" (its order closed: " + ", ".join(sorted(closed)) + ")" if item in closed else "")
                          + ("; GAPS has no recipe" if item not in stw.GAPS else "")})
    return blind, pending


def render(doc):
    out = [f"{'house':16} {'order':62} {'req':>3} {'qual':>4} {'serv':>4}  reason"]
    for x in doc["orders"]:
        rs = ", ".join(f"{k} x{n}" for k, n in x["reasons"].items()) or "served"
        out.append(f"{x['house']:16} {x['order'][:62]:62} {x['requested']:>3} {x['qualified']:>4} {x['serving']:>4}  {rs}"
                   + (f"  [{'; '.join(x['detail'])}]" if x["detail"] else ""))
    t = doc["totals"]
    pct = lambda v: "n/a" if v is None else f"{v:.0%}"
    out.append(f"\ncoverage: {t['serving']}/{t['requested']} = {pct(t['coverage'])} of bots ordered (job orders {t['job_serving']}/{t['job_requested']} = {pct(t['job_coverage'])}); "
               "unserved by reason: " + (", ".join(f"{k} {n}" for k, n in sorted(t["by_reason"].items(), key=lambda kv: -kv[1])) or "none"))
    if t.get("closed_served"): out.append(f"  (includes {t['closed_served']} bots of orders that closed because they were served)")
    if doc.get("vanished"): out.append("vanished (closed, not held by the bots: a delivery or a landing): " + "; ".join(f"{v['house']} {v['order']}" for v in doc["vanished"]))
    for b in doc.get("blind") or []:
        out.append(f"BLIND: {b['house']}/{b['work']} {b['item']} owed {b['owed']:,}, held {b['held']:,}: {b['why']}")
    if doc.get("pending"): out.append("delivery pending (held >= owed): " + "; ".join(f"{p['house']} {p['item']} {p['held']:,}/{p['owed']:,}" for p in doc["pending"]))
    out.append(f"records {doc['records']}")
    return "\n".join(out)


# ---------------------------------------------------------------- I/O
def read_live():
    recs, ref = liverec.read_live()                       # raises StaleRecords / LiveRecordError: never a silent fallback
    bots = stw.kjson("bots")
    states = {}
    for p in stw.PODS:
        try: states[p] = json.loads(stw.swarm(p, "state"))
        except Exception as e: print(f"orders: no state from {p} ({e}); its bots have no site or levels", file=sys.stderr); states[p] = None
    return recs, ref, bots, states


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--json", action="store_true"); ap.add_argument("--ctx", help="a saved {records, bots, states, now} (offline)")
    a = ap.parse_args()
    try:
        if a.ctx:
            c = json.load(open(a.ctx)); recs, ref, bots, states = c["records"], c.get("now"), c["bots"], c["states"]
        else:
            recs, ref, bots, states = read_live()
    except liverec.LiveRecordError as e:
        sys.exit(f"orders: {e}")
    doc = coverage(recs, bots, states)
    doc["records"] = {h: {"now": r.get("now"), "at": r.get("at"), "age_s": (ref - r["now"]) if ref and r.get("now") else None} for h, r in recs.items()}
    if a.json: print(json.dumps(doc, indent=1))
    else: print(render({**doc, "records": ", ".join(f"{h} {v['at']} ({(v['age_s'] or 0) // 60} min old)" for h, v in sorted(doc["records"].items()))}))


if __name__ == "__main__":
    main()
