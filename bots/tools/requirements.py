#!/usr/bin/env python3
"""The Season 1 requirements tracker: one row for every toll aspect of every Work and one for every feature build, each
with its status, owner and next step. A feature unlocks when its toll is paid AND its build has shipped and been
approved (docs/factions/RELEASE.md), so both halves are listed.

  bots/tools/requirements.py              the table, then the summary line (UNOWNED rows counted)
  bots/tools/requirements.py --json       the document as JSON (what the site gets)
  bots/tools/requirements.py --md         write docs/factions/REQUIREMENTS.md and the build snapshot (host only)
  bots/tools/requirements.py --push       push the JSON to the site (live/requirements.json; site_push.py's key)
  bots/tools/requirements.py --ctx FILE   read a saved context instead of the cluster (tests, offline)

Inputs:
- the Works (repo infra/k8s/army/works.yaml for the aspects, the live Work status for delivered; a live spec that differs
  from the repo is flagged "not applied");
- the stewards' view (steward.py, planning from their LIVE last records off the ops-state PVC via liverec.py; a record over 30 min old warns: Bot status.bank, packs, the pantry, loot runners; the same attribution, so a pen's loot is
  the Iron Oath's) and their plan this moment (dry, nothing written), for the delivery path;
- infra/k8s/army/requirements.yaml: owners, blockers and next steps, hand-edited;
- builds: each feature's sub-repo branches (git -C server/<repo>), whether each is merged into `release`, and its test
  world (pods labelled app=testworld). The ops image has no server/ checkout, so in the cluster the git facts come from
  the snapshot bots/data/requirements-builds.json, which `--md` refreshes on the host.

Status, in order: done (delivered >= qty) | stock, delivery pending (path) (the house holds what's owed, allocated in build
order after its running stock) | blocked (by) | capability being built (owner) | not started. A row with no owner and no
blocker is UNOWNED. Always context rsarmy.
"""
import argparse, datetime, json, os, re, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import steward as stw   # noqa: E402
import liverec          # noqa: E402
import works as wk      # noqa: E402
import orders          # noqa: E402

OWNERS = os.path.join(ROOT, "infra/k8s/army/requirements.yaml")
DOC = os.path.join(ROOT, "docs/factions/REQUIREMENTS.md")
SNAPSHOT = os.path.join(ROOT, "bots/data/requirements-builds.json")
K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]
REPOS = ("content", "engine", "webclient")
# the sub-repos (a root worktree has none: RSARMY_SERVER=/home/mvb/rsarmy/server points at the main checkout)
SERVER = os.environ.get("RSARMY_SERVER") or os.path.join(ROOT, "server")
SHORT = {"falador-charter": "Charter", "greenwardens": "Wardens", "ninth-altar": "Altar", "iron-oath": "Oath", "unbanked": "Unbanked"}
WSHORT = {"blast-furnace": "blast", "farming": "farming", "slayer": "slayer", "abyss-essence-pouches": "abyss", "castle-wars": "cw"}


def load_owners(path=OWNERS):
    import yaml
    d = yaml.safe_load(open(path)) or {}
    return {"tolls": d.get("tolls") or {}, "builds": d.get("builds") or {}}


# ---------------------------------------------------------------- tolls (pure)
def toll_rows(repo_works, live_works, ctx, plan, owners, items):
    """one row per aspect with a qty, in build order"""
    live = {w["metadata"]["name"]: w for w in live_works}
    lh = ctx.get("loot_holders") or stw.loot_holders(ctx)
    label = {b["spec"]["account"]: stw.faction_of(b) for b in ctx["bots"]}
    job = {b["spec"]["account"]: (b.get("status") or {}).get("job") or b["spec"].get("job") for b in ctx["bots"]}
    runners = stw.loot_runners_of(ctx)
    stewards = {h: (rec or {}).get("steward") for h, rec in plan.items()}
    stock, coll = {}, {}   # (house, item) -> total, and what the stewards may move (not working stock), by their attribution
    for h in stw.holdings(ctx, items):
        house = stw.house_of(h["account"], h["item"], label.get(h["account"]), lh) if h["account"] else "falador-charter"
        if not house: continue
        k = (house, h["item"])
        stock[k] = stock.get(k, 0) + h["n"]
        g = 0 if not h["account"] else (h["n"] if h["account"] == stewards.get(house) else stw.giveable(h, job, runners))
        coll[k] = coll.get(k, 0) + g
    for house, rec in plan.items():
        for item, n in ((rec or {}).get("book") or {}).items():
            coll[(house, item)] = coll.get((house, item), 0) + n
    keep = {}
    for f in ctx.get("factions") or []:
        keep[f["metadata"]["name"]] = {**stw.KEEP, **(((f.get("spec") or {}).get("steward") or {}).get("keep") or {})}
    left, cleft = {}, {}    # (house, item) -> stock (collectable) not yet allocated to an earlier row
    rows = []
    for w in sorted(repo_works, key=lambda d: wk.order_key(d["metadata"]["name"])):
        name = w["metadata"]["name"]
        lw = live.get(name) or {}
        st = lw.get("status") or {}
        live_aspects = (lw.get("spec") or {}).get("aspects") or []
        live_items = {(a["house"], a["item"], a.get("qty")) for a in live_aspects}
        for a in w["spec"]["aspects"]:
            if not a.get("qty"): continue
            house, item, qty = a["house"], a["item"], a["qty"]
            key = f"{name}/{house}/{item}"
            got = min(qty, (st.get("delivered") or {}).get(f"{house}/{item}", 0))
            owed = qty - got
            k = (house, item)
            if k not in left:
                left[k] = max(0, stock.get(k, 0) - keep.get(house, stw.KEEP).get(item, 0))
                cleft[k] = min(coll.get(k, 0), left[k])
            cover = min(left[k], owed); left[k] -= cover
            ccover = min(cleft[k], owed); cleft[k] -= ccover
            o = owners["tolls"].get(key) or {}
            path, step = path_of(plan.get(house) or {}, item)
            r = {"key": key, "work": name, "house": house, "item": item, "kind": a.get("kind", "bulk"), "qty": qty, "delivered": got,
                 "stock": stock.get(k, 0), "collectable": ccover, "owner": o.get("owner"), "blocker": o.get("blocker"), "next": o.get("next"),
                 "applied": (house, item, qty) in live_items, "phase": st.get("phase"), "paid": st.get("paid")}
            if owed <= 0:
                r["status"] = "done"
            elif ccover >= owed:
                r["status"] = f"stock, delivery pending ({path or 'no entry planned'})"
                if not r["owner"] and path: r["owner"] = f"steward planner ({(plan.get(house) or {}).get('steward')})"
            elif r["blocker"]:
                r["status"] = f"blocked ({r['blocker']})"
            elif cover >= owed:
                # the house holds it, but as working stock (Smiths' and Carriers' bars): the stewards can't collect it all
                r["status"] = f"blocked (working stock: {ccover:,} of {owed:,} collectable" + (f"; {path}" if path and ccover else "") + ")"
            elif r["owner"]:
                r["status"] = f"capability being built ({r['owner']})"
            else:
                r["status"] = "not started"
            r["unowned"] = r["status"] != "done" and not (r["owner"] or r["blocker"])
            if not r["next"]: r["next"] = step or next_step(plan.get(house) or {}, item, r)
            rows.append(r)
        # live aspects the repo no longer asks (superseded, until works.yaml is applied)
        repo_items = {(a["house"], a["item"]) for a in w["spec"]["aspects"]}
        for a in live_aspects:
            if not a.get("qty") or (a["house"], a["item"]) in repo_items: continue
            rows.append({"key": f"{name}/{a['house']}/{a['item']}", "work": name, "house": a["house"], "item": a["item"],
                         "kind": a.get("kind", "bulk"), "qty": a["qty"],
                         "delivered": min(a["qty"], (st.get("delivered") or {}).get(f"{a['house']}/{a['item']}", 0)),
                         "stock": stock.get((a["house"], a["item"]), 0), "collectable": 0, "owner": None, "blocker": None,
                         "superseded": True, "status": "superseded (live until works.yaml is applied)", "unowned": False, "applied": True,
                         "next": "apply works.yaml once architect.rs ITEMS books the new items", "phase": st.get("phase"), "paid": st.get("paid")})
    return rows


def path_of(rec, item):
    """the steward's entries for this item this run (planned or in flight) as a path, and a step"""
    es = [e for e in rec.get("issued") or [] if e["items"][0]["item"] == item]
    if not es: return None, None
    hops = []
    for e in es:
        to = e.get("to", stw.ARCHITECT)
        hops.append(f"{e['from']} -> {to}" + ("" if to == stw.ARCHITECT else f" -> {stw.ARCHITECT}"))
    n = sum(e["items"][0]["n"] for e in es)
    return "; ".join(dict.fromkeys(hops)), f"{n:,} in {len(es)} entr{'y' if len(es) == 1 else 'ies'} ({', '.join(e['tag'] for e in es)})"


def next_step(rec, item, r):
    """the steward's request for the item, in words"""
    for q in rec.get("requests") or []:
        if q.get("item") == item or item in (q.get("for") or []):
            if q["type"] == "training": return f"train {q['skill']} {q.get('best')} -> {q['level']} ({q.get('bots')} bot)"
            if q["type"] == "job": return f"{q['bots']} {q['job']} to {q['site']} ({q['skill']} {q['level']}, best {q.get('best')})"
            if q["type"] == "ask": return f"ask {SHORT.get(q['to'], q['to'])} for {q['n']} {q['item']}"
    notes = [n for n in rec.get("notes") or [] if n.startswith(item + ":")]
    if notes: return notes[0][len(item) + 2:][:160]
    return "" if r["status"] == "done" else "no steward request (steward.GAPS has no recipe)"


# ---------------------------------------------------------------- builds
def git(repo, *args):
    r = subprocess.run(["git", "-C", os.path.join(SERVER, repo), *args], capture_output=True, text=True)
    return r.stdout.strip() if r.returncode == 0 else None


def is_ancestor(repo, a, b):
    return subprocess.run(["git", "-C", os.path.join(SERVER, repo), "merge-base", "--is-ancestor", a, b], capture_output=True).returncode == 0


def git_facts(builds):
    """feature -> repo -> {branch, sha, date, release, rsarmy} (None when there is no checkout)"""
    if not os.path.isdir(os.path.join(SERVER, "content", ".git")) and not os.path.isfile(os.path.join(SERVER, "content", ".git")):
        return None
    out = {}
    for f, b in builds.items():
        out[f] = {}
        for repo, br in list((b.get("branches") or {}).items()) + [(r, d) for d in b.get("depends") or [] for r in REPOS]:
            line = git(repo, "log", "-1", "--format=%h %cs", br)
            if not line: continue
            sha, date = line.split()
            out[f].setdefault(br, {})[repo] = {"sha": sha, "date": date, "release": is_ancestor(repo, br, "release"),
                                               "rsarmy": is_ancestor(repo, br, "rsarmy"),
                                               "worktree": os.path.isdir(os.path.join(os.path.dirname(SERVER), "wt", f"{repo}-{br}"))}
    return out


def testworlds():
    """feature label -> pod phase and start (pods: the ops ServiceAccount may list them; deployments it may not)"""
    try:
        r = subprocess.run(K + ["get", "pods", "-l", "app=testworld", "-o", "json"], capture_output=True, text=True, timeout=60, check=True)
    except Exception:
        return None
    out = {}
    for p in json.loads(r.stdout)["items"]:
        f = (p["metadata"].get("labels") or {}).get("rsarmy.dev/feature")
        ready = all(c.get("ready") for c in (p.get("status") or {}).get("containerStatuses") or [])
        out[f] = {"phase": p["status"].get("phase"), "ready": ready, "since": p["status"].get("startTime")}
    return out


def build_rows(owners, facts, tws, live_works):
    live = {w["metadata"]["name"]: w for w in live_works}
    rows = []
    for f, b in owners["builds"].items():
        fx = (facts or {}).get(f) or {}
        branches = []
        for br, repos in fx.items():
            for repo, x in repos.items():
                branches.append({"branch": br, "repo": repo, **x, "dep": br not in (b.get("branches") or {}).values()})
        own = [x for x in branches if not x["dep"]]
        tw = (tws or {}).get(b.get("testworld"))
        st = (live.get(b.get("work")) or {}).get("status") or {}
        r = {"key": f, "title": b.get("title", f), "work": b.get("work"), "spec": b.get("spec"), "exit": b.get("exit"),
             "exitLine": exit_line(b.get("spec")), "branches": branches,
             "lastCommit": max((x["date"] for x in own), default=None),
             "testworld": (f"tw-{b['testworld']} " + ("up" if tw["ready"] else tw["phase"].lower())) if tw else (f"tw-{b.get('testworld')} none" if tws is not None else "unknown"),
             "release": (all(x["release"] for x in own) if own else False), "owner": b.get("owner"), "blocker": b.get("blocker"),
             "approved": b.get("approved"), "next": b.get("next"), "phase": st.get("phase"), "paid": st.get("paid")}
        if facts is None:
            r["status"] = "unknown (no server/ checkout here)"
        elif r["release"] and r["approved"]:
            r["status"] = "done"
        elif r["blocker"]:
            r["status"] = f"blocked ({r['blocker']})"
        elif r["owner"]:
            r["status"] = f"capability being built ({r['owner']})"
        elif own:
            r["status"] = "built in part on its branch (no owner)"
        else:
            r["status"] = "not started"
        r["unowned"] = r["status"] != "done" and not r["owner"] and not r["blocker"]
        if not r["next"]:
            r["next"] = ("merge into release after the toll is Paid and the user approves" if r["release"] is False and r["phase"] == "Paid"
                         else "meet the exit criterion on " + (r["testworld"].split()[0] if tw else "its test world") + ", quote tick time")
        rows.append(r)
    return rows


def exit_line(spec):
    """the spec's last 'Exit criterion' heading, as path:line"""
    if not spec: return None
    try:
        lines = open(os.path.join(ROOT, spec)).read().splitlines()
    except OSError:
        return None
    hits = [i + 1 for i, l in enumerate(lines) if re.search(r"exit criterion", l, re.I) and (l.startswith("#") or l.startswith("**"))]
    return f"{spec}:{hits[0]}" if hits else spec


# ---------------------------------------------------------------- render
def doc(ctx=None):
    owners = load_owners()
    repo_works = wk.load()[1]
    # the last records are the stewards' LIVE ones (ops-state PVC, liverec.py), never this host's stale copies; a saved ctx
    # (--ctx, tests) carries its own under "records" (none: a fresh plan)
    prevs = ctx.get("records") or {} if ctx else liverec.read_live(strict=False)[0]
    ctx = ctx or stw.read_ctx()
    items = stw.items_table()
    plan = stw.plan_all(ctx, prevs)   # pure: reads the last records, writes nothing
    tolls = toll_rows(repo_works, ctx["works"], ctx, plan, owners, items)
    facts = git_facts(owners["builds"])
    src = "git"
    if facts is None:
        try:
            snap = json.load(open(SNAPSHOT)); facts = snap["facts"]; src = f"snapshot {snap.get('at')}"
        except (OSError, ValueError, KeyError):
            src = "none"
    builds = build_rows(owners, facts, testworlds(), ctx["works"])
    un = [r["key"] for r in tolls + builds if r["unowned"]]
    cur = [r for r in tolls if not r.get("superseded")]
    blind = orders.blind_rows(prevs)[0] if prevs else []   # owed rows with no open order and no producer (the steward's last records)
    return {"at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "tolls": tolls, "builds": builds, "blind": blind,
            "buildFacts": src, "facts": facts,
            "summary": {"tolls": len(cur), "done": sum(r["status"] == "done" for r in cur),
                        "stock": sum(r["status"].startswith("stock") for r in cur), "superseded": len(tolls) - len(cur), "builds": len(builds),
                        "released": sum(r["status"] == "done" for r in builds), "unowned": len(un), "unownedKeys": un}}


def fmt_n(n): return f"{n:,}"


def table(d):
    out = ["TOLLS (work/house item kind: delivered/qty | house stock | status | owner | next)"]
    for r in d["tolls"]:
        flag = "" if r["applied"] else " [not applied]"
        own = "**UNOWNED**" if r["unowned"] else (r["owner"] or "-")
        out.append(f"  {WSHORT.get(r['work'], r['work'])}/{SHORT.get(r['house'], r['house'])} {r['item']} {r['kind']}: "
                   f"{fmt_n(r['delivered'])}/{fmt_n(r['qty'])} | {fmt_n(r['stock'])} | {r['status']} | {own} | {r['next']}{flag}")
    out.append(f"BUILDS (feature: branches, last commit | test world | in release | Work | status | owner | next)  [git: {d['buildFacts']}]")
    for r in d["builds"]:
        br = ", ".join(f"{x['repo']}:{x['branch']}{' (dep)' if x['dep'] else ''}{' rel' if x['release'] else ''}" for x in r["branches"]) or "none"
        own = "**UNOWNED**" if r["unowned"] else (r["owner"] or "-")
        out.append(f"  {r['key']}: {br}, {r['lastCommit'] or '-'} | {r['testworld']} | {'yes' if r['release'] else 'no'} | "
                   f"{r['phase']} {r['paid']} | {r['status']} | {own} | {r['next']}")
    for b in d.get("blind") or []:
        out.append(f"BLIND: {SHORT.get(b['house'], b['house'])}/{WSHORT.get(b['work'], b['work'])} {b['item']} owed {fmt_n(b['owed'])}, held {fmt_n(b['held'])}: {b['why']}")
    s = d["summary"]
    out.append(f"SUMMARY: tolls {s['done']}/{s['tolls']} done, {s['stock']} payable from stock; builds {s['released']}/{s['builds']} released; "
               f"UNOWNED {s['unowned']}")
    return "\n".join(out)


def md(d):
    s = d["summary"]
    L = ["# Season 1 requirements", "",
         f"Generated by `bots/tools/requirements.py --md` at {d['at']} (in the cluster it refreshes every 10 min with works-sync and",
         "goes to the site as `live/requirements.json`). Owners, blockers and next steps: `infra/k8s/army/requirements.yaml`.",
         "A feature unlocks when its toll is paid **and** its build has shipped and been approved (RELEASE.md).", "",
         f"**Summary:** tolls {s['done']}/{s['tolls']} done, {s['stock']} payable from stock; builds {s['released']}/{s['builds']} "
         f"released; **UNOWNED {s['unowned']}**.", "",
         "Status: `done` · `stock, delivery pending (path)` · `blocked (by)` · `capability being built (owner)` · `not started`.",
         "House stock is the stewards' view (Bot status.bank, packs, the pantry), with a pen's loot counted for the Iron Oath.", "",
         "## Tolls", "", "| Work | house | item | kind | delivered / qty | house stock | status | owner | next step |", "|---|---|---|---|---|---|---|---|---|"]
    for r in d["tolls"]:
        own = "**UNOWNED**" if r["unowned"] else (r["owner"] or "")
        L.append(f"| {r['work']} | {SHORT.get(r['house'], r['house'])} | {r['item']}{'' if r['applied'] else ' (not applied)'} | {r['kind']} | "
                 f"{fmt_n(r['delivered'])} / {fmt_n(r['qty'])} | {fmt_n(r['stock'])} | {r['status']} | {own} | {r['next'].replace('|', '/')} |")
    L += ["", f"## Builds (git facts: {d['buildFacts']})", "",
          "| feature | exit criterion | branches (last commit) | test world | in `release` | Work | status | owner | next step |",
          "|---|---|---|---|---|---|---|---|---|"]
    for r in d["builds"]:
        br = "<br>".join(f"{x['repo']}:`{x['branch']}` {x['sha']} {x['date']}{' (dependency)' if x['dep'] else ''}{', in release' if x['release'] else ''}" for x in r["branches"]) or "none"
        own = "**UNOWNED**" if r["unowned"] else (r["owner"] or "")
        L.append(f"| {r['title']} | {r['exit']} ({r['exitLine']}) | {br} | {r['testworld']} | {'yes' if r['release'] else 'no'} | "
                 f"{r['phase']} {r['paid']} | {r['status']} | {own} | {r['next']} |")
    return "\n".join(L) + "\n"


def push(d):
    try:
        import site_push
        site_push.put_bytes("live/requirements.json", json.dumps(d).encode())
        print(f"site: requirements ({d['summary']['unowned']} unowned)")
    except BaseException as e:
        print(f"requirements: site push failed ({e})", file=sys.stderr)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--json", action="store_true"); ap.add_argument("--md", action="store_true")
    ap.add_argument("--push", action="store_true"); ap.add_argument("--ctx")
    a = ap.parse_args()
    ctx = None
    if a.ctx:
        ctx = json.load(open(a.ctx)); ctx.setdefault("now", int(datetime.datetime.now().timestamp()))
    d = doc(ctx)
    if a.json: print(json.dumps(d, indent=1))
    else: print(table(d))
    if a.md:
        open(DOC, "w").write(md(d))
        if d["buildFacts"] == "git":
            os.makedirs(os.path.dirname(SNAPSHOT), exist_ok=True)
            json.dump({"at": d["at"], "facts": d["facts"]}, open(SNAPSHOT, "w"), indent=1)
        print(f"wrote {os.path.relpath(DOC, ROOT)}" + (f" and {os.path.relpath(SNAPSHOT, ROOT)}" if d["buildFacts"] == "git" else ""), file=sys.stderr)
    if a.push: push(d)


if __name__ == "__main__":
    main()
