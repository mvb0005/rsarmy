#!/usr/bin/env python3
"""Order coverage (docs/AUTONOMY.md, iteration 0): how much of what the stewards ORDER is actually being served.

  bots/tools/orders.py            the table, then the total coverage line
  bots/tools/orders.py --json     the same as JSON
  bots/tools/orders.py --ctx F    read a saved {records, bots, states} instead of the cluster (tests, offline)

For every open job and training order of every house (asks are not orders for bots, so they are left out):
  requested  the order's `bots`
  qualified  the house's bots at or above the order's skill level
  serving    the house's bots whose live job is the order's job AND whose site is one of its `site_key` (job orders only;
             a training order is served by nobody: it is a gap in what the house can do)
  reason     for each bot not served, ONE of
               no-site <branch>   the order names no site on main; <branch> has it, if any (wood-bows, oath-hunts, ...)
               no-bot             nobody (else) qualified: a training gap
               other-system <x>   a job the fleet's dealer does not deal (Duelists, RC Crafters, Smith roles)
               actionable         could be served now: a qualified bot, a site on main, a job the dealer deals
  coverage = serving / requested over all orders (and over job orders alone).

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
DEALT = {"Woodcutter", "Digger", "Fisher", "Thief"}
OTHER = {"Duelist": "Duelists (the Steels, hunts.rs / quester)", "Crafter": "RC Crafters (the army, altar.rs)",
         "Smith": "Smith roles (assign_smith_roles, set once)"}
# the unmerged branch that holds the missing site or behaviour, by item (checked 2026-12-01 against `git diff main...<branch>`)
BRANCH = {"maple_logs": "wood-bows", "magic_logs": "wood-bows", "yew_longbow": "wood-bows", "magic_longbow": "wood-bows",
          "dragon_bones": "oath-hunts", "rune_scimitar": "oath-hunts",
          "firerune": "rune-line", "earthrune": "rune-line", "waterrune": "rune-line", "lawrune": "rune-line",
          "cosmicrune": "rune-line", "chaosrune": "rune-line",
          "runite_ore": "charter-smithing", "runite_bar": "charter-smithing"}
# training orders: where the skill would be trained, by skill (a hint for the reader, not a reason)
TRAIN_HINT = {"mine": "charter-smithing has the Mining 85 training sites", "fletch": "wood-bows has the Bowyer",
              "magic": "no branch trains Magic (altar-keystones records the water-orb blockers)", "craft": "no branch trains Crafting 46"}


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
        out[acct] = {"house": stw.faction_of(b), "job": (b.get("status") or {}).get("job") or b["spec"].get("job"),
                     "site": b["spec"].get("site"), "lv": {}, "online": False}
    for pod, s in sorted((states or {}).items()):
        if not s: continue
        for e in (s.get("fleet") or {}).get("bots") or []:
            t = out.get(e["name"])
            if t is None or (t["online"] and not e.get("online")): continue
            if e.get("online"): t["online"] = True; t["site"] = e.get("site") or t["site"]
            if e.get("levels"):
                for i, sk in enumerate(stw.FLEET_SKILLS):
                    if i < len(e["levels"]) and (e.get("online") or not t["lv"].get(sk)): t["lv"][sk] = e["levels"][i]
        for e in (s.get("duel") or {}).get("bots") or []:
            t = out.get(e["name"])
            if t is not None:
                t["lv"]["attack"] = max(t["lv"].get("attack", 0), e.get("att") or 0)
                t["lv"]["prayer"] = max(t["lv"].get("prayer", 0), stw.level_of(e.get("pray", 0)) or 0)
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
                serving = [a for a in qual if mine[a]["job"] == job and mine[a]["site"] in site_key]
            else:
                serving = []
            unserved = max(0, requested - len(serving))
            reasons = {}
            if unserved:
                if r["type"] == "training":
                    reasons["no-bot"] = unserved
                elif job not in DEALT:
                    reasons["other-system"] = unserved
                elif not site_key:
                    reasons["no-site"] = unserved
                else:
                    pool = len([a for a in qual if a not in serving])
                    if min(unserved, pool): reasons["actionable"] = min(unserved, pool)
                    if unserved > pool: reasons["no-bot"] = unserved - pool
            detail = []
            if "other-system" in reasons: detail.append(OTHER.get(job, job))
            if (reasons.get("other-system") or reasons.get("no-site")) and not site_key and r["item"] in BRANCH:
                detail.append("site/behaviour on branch " + BRANCH[r["item"]])
            elif "no-site" in reasons: detail.append("no branch has it")
            if r["type"] == "training" and r["skill"] in TRAIN_HINT: detail.append(TRAIN_HINT[r["skill"]])
            rows.append({"house": house, "type": r["type"], "item": r["item"], "order": text(r, job, site_key), "job": job,
                         "skill": r["skill"], "level": r["level"], "site_key": site_key, "keys_from": kw,
                         "requested": requested, "qualified": len(qual), "serving": len(serving), "serving_bots": serving,
                         "reasons": reasons, "detail": detail})
    req = sum(x["requested"] for x in rows)
    srv = sum(min(x["serving"], x["requested"]) for x in rows)
    jobs = [x for x in rows if x["type"] == "job"]
    jreq, jsrv = sum(x["requested"] for x in jobs), sum(min(x["serving"], x["requested"]) for x in jobs)
    by = {}
    for x in rows:
        for k, n in x["reasons"].items(): by[k] = by.get(k, 0) + n
    return {"orders": rows, "totals": {"requested": req, "serving": srv, "coverage": round(srv / req, 3) if req else None,
                                       "job_requested": jreq, "job_serving": jsrv, "job_coverage": round(jsrv / jreq, 3) if jreq else None,
                                       "by_reason": by}}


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
