#!/usr/bin/env python3
"""Season 1 works: what the Architect asks of each house to unlock each feature (docs/factions/WORKS.md; tolls v2 in
docs/factions/STEWARDS.md).

  bots/tools/works.py plan [--hours blast-furnace=36,slayer=48] [--dry-run]
        set buildHours (from the feature specs), size every bulk and stretch aspect as qty = rate x hours rounded up to
        2 significant figures (a keystone keeps its hand-set 1-5), write them into infra/k8s/army/works.yaml, and apply it
  bots/tools/works.py show                  the tolls per feature and house, and what each house owes across all works
  bots/tools/works.py sync [--dry-run] [--tally FILE] [--no-post] [--thread-override ID]
        read the Architect's tally (every trade it completed, bots/crates/swarm/src/architect.rs), allocate the items
        to each Work's aspects, and write status.delivered / paid / phase; post each 25/50/75/100% stage once in the
        Work's Muster Hall thread (architect.py). Idempotent. See "Syncing" below.

Tolls v2 (user, 2026-11-28: "a mix of high amounts of what we can produce a lot of but still low amounts of things that
are harder to get"; "progression could be locked behind one rune bar or one rune ore"). Each aspect has a `kind`:
- bulk: what the house banks today. The owner gives about 6 h of its banked rate, a fitting house 1-2 h (`hours`).
  Stock banked before the toll counts.
- stretch: common once a new capability exists, about 2 h of the expected rate once built.
- keystone: rare drops or high-level gear, 1-5 items, set by hand (plan never resizes one).
The owner still carries most of each Work. Rates are measured banked output per hour (xph.py and swarm state deltas);
each aspect's `note` gives its basis. Always context rsarmy.

Syncing (user, 2026-11-27: the toll is paid in real trades to the account `Architect`)
- Source of truth: the Architect's own client. After "Accepted trade." it books the per-item rise of its inventory, one
  JSON line per trade, in `.tui/architect-tally.jsonl` on its pod's volume; sync reads it with `kubectl exec` (or --tally).
  The trade partner's name is matched to a Bot account (case, spaces and underscores ignored) and its `rsarmy.dev/faction`
  label read the first time that trade is seen, then remembered in ~/.local/state/rsarmy/architect-stamps.json (a later
  relabel or shunning does not move a delivery already counted).
- Aspect key `house/item` (status.delivered), unique within a Work. A delivery of `item` by `house` fills, in this order: the Work the deliverer
  named (a PM `for <work>`; the line's "work"), then the other Works that ask that house for that item in build order
  (BUILD_ORDER: blast-furnace, farming, slayer, abyss-essence-pouches, castle-wars), each up to its qty. What is left is
  a gift (status.gifts, by item). Items from a house a Work does not ask, from a non-faction account, or not on any toll
  list are gifts too. Notes and unnoted items count alike.
- `paid` (v2): the keystones together weigh 40% and the bulk and stretch aspects the other 60%, each group as the mean of
  min(1, delivered / qty) over its aspects (a Work without one group is all the other). **The keystone gate:** paid stays
  at or under 60% until one keystone aspect is in full, and under 100% until every keystone is. An aspect with no qty
  (the Unbanked's waived Castle Wars share) is not counted. status.keystonesLanded lists the keystones in full.
- `phase`: Pending (no buildHours) -> Open -> Paid (paid reaches 100%, so every keystone is in). Sync never sets Built or
  Unlocked, and never moves a Work out of them.
- Stage posts: when paid first reaches 25 / 50 / 75 / 100% the Architect posts once in the Work's thread (stagesPosted in
  status records it; a failed post is rolled back so the next run retries). The post names the house whose delivery
  tipped it, found by replaying the tally in time order.
"""
import argparse, json, math, os, re, subprocess, sys, time

ROOT = __import__("os").path.abspath(__import__("os").path.join(__import__("os").path.dirname(__file__), "..", ".."))
PATH = f"{ROOT}/infra/k8s/army/works.yaml"
K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]


def load():
    txt = open(PATH).read()
    hdr = "".join(l + "\n" for l in txt.splitlines() if l.startswith("#"))
    body = "\n".join(l for l in txt.splitlines() if not l.startswith("#"))
    return hdr, [json.loads(d) for d in body.split("\n---\n") if d.strip()]


def save(hdr, docs):
    open(PATH, "w").write(hdr + "\n---\n".join(json.dumps(d, indent=1) for d in docs) + "\n")


def sig2(x):
    if x <= 0: return 0
    p = 10 ** max(0, int(math.floor(math.log10(x))) - 1)
    return int(math.ceil(x / p) * p)


KINDS = ("bulk", "stretch", "keystone")
KEYSTONE_WEIGHT = 0.4   # the keystones together are worth 40% of a Work (STEWARDS.md)
GATE = 60.0             # paid can't pass this until a keystone lands


def size(a):
    """an aspect's qty by its kind: bulk and stretch = rate x hours (2 significant figures, up); a keystone keeps its own.
    A stretch with `stock` (every house's holding of the item when it was sized) asks stock + rate x hours, so existing
    stock never covers it and it needs new production (2026-11-29: fire, water and earth runes and mithril ore were held
    already, mostly as drops in the loot runners' banks)."""
    if a.get("kind") == "keystone" or a.get("rate") is None or a.get("hours") is None: return a.get("qty")
    base = a.get("stock", 0) if a.get("kind") == "stretch" else 0
    return sig2(base + a["rate"] * a["hours"])


def plan(hours, dry):
    hdr, docs = load()
    for d in docs:
        sp = d["spec"]
        if sp["feature"] in hours: sp["buildHours"] = hours[sp["feature"]]
        for a in sp["aspects"]:
            q = size(a)
            if q is None: a.pop("qty", None)
            else: a["qty"] = q
    if not dry:
        save(hdr, docs)
        subprocess.run(K + ["apply", "-f", PATH], check=True)
        for d in docs:
            phase = "Open" if d["spec"].get("buildHours") else "Pending"
            subprocess.run(K + ["patch", "work", d["metadata"]["name"], "--subresource=status", "--type=merge", "-p",
                                json.dumps({"status": {"phase": phase, "paid": "0%"}})], check=True, stdout=subprocess.DEVNULL)
    show(docs)


def show(docs=None):
    if docs is None: docs = load()[1]
    owes = {}
    for d in docs:
        sp = d["spec"]
        print(f"{sp['title']} (owner {sp['owner']}, build {sp.get('buildHours') or 'not estimated'} h)")
        for a in sp["aspects"]:
            q = a.get("qty")
            print(f"  {a['house']:16} {a.get('kind', '?'):8} {a['aspect'][:46]:46} {('%d' % q) if q is not None else '-':>8} {a['item']}")
            if q: owes.setdefault(a["house"], {}).setdefault(a["item"], 0); owes[a["house"]][a["item"]] += q
    if owes:
        print("\nwhat each house owes across all works:")
        for h, items in owes.items(): print(f"  {h:16} " + ", ".join(f"{q} {i}" for i, q in items.items()))


# ---------------------------------------------------------------- sync (the Architect's tally -> Work status)
BUILD_ORDER = ["blast-furnace", "farming", "slayer", "abyss-essence-pouches", "castle-wars"]
THREAD = {"blast-furnace": "build-blast", "farming": "build-farming", "slayer": "build-slayer",
          "abyss-essence-pouches": "build-abyss", "castle-wars": "build-castle-wars"}
STAGES = [25, 50, 75, 100]
TALLY_PATH = "/app/.tui/architect-tally.jsonl"
STATE = os.path.expanduser("~/.local/state/rsarmy")
STAMPS = os.path.join(STATE, "architect-stamps.json")
NOT_REAL = ("Pending",)


def norm(name):
    return re.sub(r"[^a-z0-9]", "", name.lower())


def order_key(name):
    return (BUILD_ORDER.index(name), name) if name in BUILD_ORDER else (len(BUILD_ORDER), name)


def akey(a):
    return f"{a['house']}/{a['item']}"


def aspects(work):
    """the aspects a Work really asks for: those with a qty (a waived share has none). A house asks one item once."""
    out = [a for a in work["spec"]["aspects"] if a.get("qty")]
    keys = [akey(a) for a in out]
    dup = sorted({k for k in keys if keys.count(k) > 1})
    if dup: raise ValueError(f"work {work['metadata']['name']}: aspect {', '.join(dup)} is asked twice (merge them)")
    return out


def kinds_of(work):
    """aspect key -> kind (bulk when unset)"""
    return {akey(a): a.get("kind") or "bulk" for a in aspects(work)}


def replay(works, rows, faction_of, alloc=None):
    """Allocate the tally to the Works' aspects, in time order.
    Returns (delivered {work: {aspect key: n}}, gifts {item: n}, history {work: [(at, partner, house, paid pct after)]}).
    `alloc`, when a list, gets one {at, partner, house, work, item, n, paid} per allocation (the site's delivery log)."""
    ws = sorted(works, key=lambda d: order_key(d["metadata"]["name"]))
    delivered = {d["metadata"]["name"]: {akey(a): 0 for a in aspects(d)} for d in ws}
    qty = {d["metadata"]["name"]: {akey(a): a["qty"] for a in aspects(d)} for d in ws}
    kinds = {d["metadata"]["name"]: kinds_of(d) for d in ws}
    gifts, history = {}, {d["metadata"]["name"]: [] for d in ws}
    for r in sorted(rows, key=lambda r: r.get("at", 0)):
        house = faction_of(r)
        claim = r.get("work")
        order = ([claim] if claim in delivered else []) + [n for n in delivered if n != claim]
        for it in r.get("items", []):
            left = int(it["n"])
            if it.get("toll") and house:
                k = f"{house}/{it['item']}"
                for wn in order:
                    if k not in qty[wn] or left <= 0: continue
                    room = qty[wn][k] - delivered[wn][k]
                    put = min(room, left)
                    if put > 0:
                        delivered[wn][k] += put; left -= put
                        history[wn].append((r.get("at", 0), r.get("partner", ""), house, paid_pct(qty[wn], delivered[wn], kinds[wn])))
                        if alloc is not None:
                            alloc.append({"at": r.get("at", 0), "partner": r.get("partner", ""), "house": house, "work": wn,
                                          "item": it["item"], "n": put, "paid": round(history[wn][-1][3], 2)})
            if left > 0: gifts[it["item"]] = gifts.get(it["item"], 0) + left
    return delivered, gifts, history


def landed(qty, delivered, kinds):
    """the keystone aspects delivered in full"""
    return sorted(k for k, q in qty.items() if kinds.get(k) == "keystone" and delivered.get(k, 0) >= q)


def paid_pct(qty, delivered, kinds=None):
    """v2: the keystones weigh KEYSTONE_WEIGHT and the bulk/stretch aspects the rest, each group the mean of min(1,
    delivered / qty); at most GATE until one keystone is in full, and under 100 until all are. A Work without one group
    is all the other (no kinds: all bulk, the v1 mean)."""
    if not qty: return 0.0
    kinds = kinds or {}
    frac = {k: min(1.0, delivered.get(k, 0) / q) for k, q in qty.items()}
    keys = [k for k in qty if kinds.get(k) == "keystone"]
    rest = [k for k in qty if kinds.get(k) != "keystone"]
    mean = lambda ks: sum(frac[k] for k in ks) / len(ks)
    pct = 100.0 * (KEYSTONE_WEIGHT * mean(keys) + (1 - KEYSTONE_WEIGHT) * mean(rest)) if keys and rest else 100.0 * mean(keys or rest)
    if keys:
        done = landed(qty, delivered, kinds)
        if not done: pct = min(pct, GATE)
        if len(done) < len(keys): pct = min(pct, 99.99)
    return pct


def next_phase(work, pct):
    cur = (work.get("status") or {}).get("phase")
    if cur in ("Built", "Unlocked"): return cur
    if not work["spec"].get("buildHours"): return "Pending"
    return "Paid" if pct >= 100 - 1e-9 else "Open"


def stage_text(work, stage, tipper, titles):
    """the Architect's post for a stage, as the construction of this feature, naming the house that tipped it"""
    sp = work["spec"]; title = sp["title"]
    house = titles.get(tipper["house"], tipper["house"]) if tipper else "the houses"
    asp = next((a for a in sp["aspects"] if tipper and a["house"] == tipper["house"] and qty_of(a)), None)
    part = (f"{house}'" if house.endswith("s") else f"{house}'s") + f" {asp['aspect']}" if asp else house
    body = {
        25: f"The foundations of {title} are laid. {part} tipped the first quarter of the toll into the ground. Keep the materials coming.",
        50: f"The frame of {title} is up. Half the toll is paid; {part} raised the last beam. The walls come next.",
        75: f"The fittings of {title} are going in, three parts of four paid. {part} brought the stretch that did it. One more push.",
        100: f"{title} is built: the last of the toll is in, {part} paid it. The site is closed to hauling; the opening waits on the builders.",
    }[stage]
    return body[:690]


def qty_of(a):
    return a.get("qty") or 0


def compute(works, rows, faction_of, titles, now):
    """the status patch per Work and the stage posts due, without touching anything. Pure."""
    delivered, gifts, history = replay(works, rows, faction_of)
    out, posts = {}, []
    for d in works:
        n = d["metadata"]["name"]; st = d.get("status") or {}
        qty = {akey(a): a["qty"] for a in aspects(d)}
        kinds = kinds_of(d)
        pct = paid_pct(qty, delivered[n], kinds)
        done = sorted(set(st.get("stagesPosted") or []))
        for s in STAGES:
            if pct >= s - 1e-9 and s not in done:
                tip = next(((h[1], h[2]) for h in history[n] if h[3] >= s - 1e-9), None)
                tipper = {"partner": tip[0], "house": tip[1]} if tip else None
                posts.append({"work": n, "stage": s, "thread": THREAD.get(n), "body": stage_text(d, s, tipper, titles)})
        out[n] = {"delivered": delivered[n], "paid": f"{int(pct)}%", "paidPercent": round(pct, 2), "phase": next_phase(d, pct),
                  "gifts": gifts, "stagesPosted": done, "ledgerRows": len(rows), "keystonesLanded": landed(qty, delivered[n], kinds)}
    return out, posts


def read_tally(path, pod=None):
    """Every tally row, merged over every swarm pod's tally file (audit F6: the tally is pod-local, and moving the architect group
    to another pod hid the rows booked in the old one). `path`: a file, or a comma list of files (tests, --tally). A pod that
    can't be read is skipped with a warning; none readable exits. Rows are deduped by their whole content (no trade id: the
    same trade booked twice is the same JSON), so a copied file never counts twice."""
    texts = []
    if path:
        for p in (path if isinstance(path, (list, tuple)) else path.split(",")):
            texts.append(open(p).read())
    else:
        owner = pod or subprocess.run(K + ["get", "bot", "architect", "-o", "jsonpath={.status.owner}"], capture_output=True, text=True).stdout.strip()
        pods = subprocess.run(K + ["get", "pods", "-l", "app in (swarm,swarm-rc,swarm-wood)", "-o", "jsonpath={.items[*].metadata.name}"],
                              capture_output=True, text=True).stdout.split()
        if owner and owner not in pods: pods.append(owner)
        if not pods: sys.exit("works sync: no swarm pod and the Architect Bot has no status.owner (pass --tally FILE)")
        for p in pods:
            r = subprocess.run(K + ["exec", p, "-c", "rcarmy", "--", "sh", "-c", f"cat {TALLY_PATH} 2>/dev/null; true"], capture_output=True, text=True)
            if r.returncode: print(f"works sync: cannot read the tally in {p}: {r.stderr.strip()[:200]}", file=sys.stderr); continue
            texts.append(r.stdout)
        if not texts: sys.exit(f"works sync: no pod's tally could be read ({', '.join(pods)})")
    rows, seen = [], set()
    for text in texts:
        for l in text.splitlines():
            l = l.strip()
            if not l: continue
            try: r = json.loads(l)
            except ValueError: print(f"works sync: skipped a bad tally line: {l[:80]}", file=sys.stderr); continue
            key = json.dumps(r, sort_keys=True)
            if key in seen: continue
            seen.add(key); rows.append(r)
    return sorted(rows, key=lambda r: r.get("at", 0))


def make_faction_of(bots, stamps):
    """row -> house; the first sighting of a trade stamps the partner's current faction label"""
    by = {norm(b["spec"]["account"]): (b["metadata"].get("labels") or {}).get("rsarmy.dev/faction") for b in bots}
    def faction_of(r):
        key = f"{r.get('at')}|{r.get('partner')}"
        if key not in stamps: stamps[key] = by.get(norm(r.get("partner", "")))
        return stamps[key]
    return faction_of


def kjson(kind):
    return json.loads(subprocess.run(K + ["get", kind, "-o", "json"], capture_output=True, text=True, check=True).stdout)["items"]


def site_doc(works, rows, faction_of):
    """the site's delivery log (overseer/web/public/work.html): every tally row with its giver's house, and how each was
    allocated to the Works (the same replay as the status)"""
    alloc = []
    replay(works, rows, faction_of, alloc)
    return {"rows": [{**{k: r.get(k) for k in ("at", "partner", "work", "ticks")}, "house": faction_of(r),
                      "items": [{k: it.get(k) for k in ("item", "n", "toll", "noted")} for it in r.get("items", [])]} for r in rows],
            "alloc": alloc}


def push_site(doc):
    """to the site's live docs (bots/tools/site_push.py); a failure never stops the sync"""
    try:
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import site_push
        site_push.put_bytes("live/deliveries.json", json.dumps(doc).encode())
        print(f"site: {len(doc['rows'])} tally rows, {len(doc['alloc'])} allocations")
    except BaseException as e:
        print(f"works sync: site push failed ({e})", file=sys.stderr)


def sync(dry, tally, no_post, thread_override):
    works = kjson("works"); bots = kjson("bots")
    titles = {f["metadata"]["name"]: f["spec"]["title"] for f in kjson("factions")}
    rows = read_tally(tally)
    os.makedirs(STATE, exist_ok=True)
    try: stamps = json.load(open(STAMPS))
    except (OSError, ValueError): stamps = {}
    faction_of = make_faction_of(bots, stamps)
    status, posts = compute(works, rows, faction_of, titles, None)
    if not dry:
        json.dump(stamps, open(STAMPS, "w"))
        push_site(site_doc(works, rows, faction_of))
    now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    print(f"{len(rows)} tally rows; {len(works)} Works")
    for d in sorted(works, key=lambda d: order_key(d["metadata"]["name"])):
        n = d["metadata"]["name"]; new = status[n]
        old = {k: (d.get("status") or {}).get(k) for k in new}
        mine = [p for p in posts if p["work"] == n]
        if old == new and not mine:
            print(f"  {n:22} unchanged ({new['paid']}, {new['phase']})"); continue
        print(f"  {n:22} {new['paid']:>5} {new['phase']:6} delivered {json.dumps(new['delivered'])}")
        patch = {"status": {**new, "updated": now}}
        if dry: print(f"    patch: {json.dumps(patch)}")
        for p in mine:
            thread = thread_override or p["thread"]
            print(f"    POST {p['stage']}% -> thread {thread}: {p['body']}")
            if dry or no_post or not thread: continue
            # record first, post second, roll back if the post fails: a stage posts exactly once
            new["stagesPosted"] = sorted(set(new["stagesPosted"]) | {p["stage"]})
            patch = {"status": {**new, "updated": now}}
            subprocess.run(K + ["patch", "work", n, "--subresource=status", "--type=merge", "-p", json.dumps(patch)], check=True, stdout=subprocess.DEVNULL)
            r = subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "architect.py"), "post", thread, p["body"]], capture_output=True, text=True)
            if r.returncode:
                new["stagesPosted"] = sorted(set(new["stagesPosted"]) - {p["stage"]})
                subprocess.run(K + ["patch", "work", n, "--subresource=status", "--type=merge", "-p", json.dumps({"status": {**new, "updated": now}})], check=True, stdout=subprocess.DEVNULL)
                print(f"    post failed ({r.stderr.strip()[-150:]}); stage {p['stage']} will be retried", file=sys.stderr)
        if not dry:
            subprocess.run(K + ["patch", "work", n, "--subresource=status", "--type=merge", "-p", json.dumps({"status": {**new, "updated": now}})], check=True, stdout=subprocess.DEVNULL)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("plan"); p.add_argument("--hours", default=""); p.add_argument("--dry-run", action="store_true")
    sub.add_parser("show")
    s = sub.add_parser("sync"); s.add_argument("--dry-run", action="store_true"); s.add_argument("--tally"); s.add_argument("--no-post", action="store_true")
    s.add_argument("--thread-override", help="post every stage here instead (a test thread)")
    a = ap.parse_args()
    if a.cmd == "plan":
        hours = {k: float(v) for k, v in (kv.split("=") for kv in a.hours.split(",") if kv)}
        plan(hours, a.dry_run)
    elif a.cmd == "sync":
        sync(a.dry_run, a.tally, a.no_post, a.thread_override)
    else:
        show()


if __name__ == "__main__":
    main()
