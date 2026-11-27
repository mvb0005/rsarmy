#!/usr/bin/env python3
"""Season 1 works: what the Architect asks of each house to unlock each feature (docs/factions/WORKS.md).

  bots/tools/works.py plan [--hours blast-furnace=36,slayer=48] [--dry-run]
        set buildHours (from the feature specs), compute every aspect's qty = ceil(rate x buildHours x share) rounded
        up to 2 significant figures, write them into infra/k8s/army/works.yaml, and apply it
  bots/tools/works.py show                  the tolls per feature and house, and what each house owes across all works
  bots/tools/works.py sync [--dry-run] [--tally FILE] [--no-post] [--thread-override ID]
        read the Architect's tally (every trade it completed, bots/crates/swarm/src/architect.rs), allocate the items
        to each Work's aspects, and write status.delivered / paid / phase; post each 25/50/75/100% stage once in the
        Work's Muster Hall thread (architect.py). Idempotent. See "Syncing" below.

A house's toll for a feature is a share of what it produces while the feature is being built: the house that benefits
gives 25% of its output over the build time (so it carries about three quarters of the work), and each other house 3%.
Castle Wars ignores factions, so the four houses with members give 6% each. A longer build asks for more, and every
toll stays deliverable alongside a house's normal work. Rates are the house's measured output per hour (xph.py), recorded in each aspect.
Always context rsarmy.

Syncing (user, 2026-11-27: the toll is paid in real trades to the account `Architect`)
- Source of truth: the Architect's own client. After "Accepted trade." it books the per-item rise of its inventory, one
  JSON line per trade, in `.tui/architect-tally.jsonl` on its pod's volume; sync reads it with `kubectl exec` (or --tally).
  The trade partner's name is matched to a Bot account (case, spaces and underscores ignored) and its `rsarmy.dev/faction`
  label read the first time that trade is seen, then remembered in ~/.local/state/rsarmy/architect-stamps.json (a later
  relabel or shunning does not move a delivery already counted).
- Aspect key `house/item` (status.delivered). A delivery of `item` by `house` fills, in this order: the Work the deliverer
  named (a PM `for <work>`; the line's "work"), then the other Works that ask that house for that item in build order
  (BUILD_ORDER: blast-furnace, farming, slayer, abyss-essence-pouches, castle-wars), each up to its qty. What is left is
  a gift (status.gifts, by item). Items from a house a Work does not ask, from a non-faction account, or not on any toll
  list are gifts too. Notes and unnoted items count alike.
- `paid` = the mean over the Work's aspects (those with a qty) of min(1, delivered / qty), as a percentage. An aspect with
  no qty (the Unbanked's waived Castle Wars share) is not counted.
- `phase`: Pending (no buildHours) -> Open -> Paid (paid reaches 100%). Sync never sets Built or Unlocked, and never moves
  a Work out of them.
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


def plan(hours, dry):
    hdr, docs = load()
    for d in docs:
        sp = d["spec"]
        if sp["feature"] in hours: sp["buildHours"] = hours[sp["feature"]]
        for a in sp["aspects"]:
            a["qty"] = sig2(a["rate"] * sp["buildHours"] * a["share"]) if sp.get("buildHours") else None
            if a["qty"] is None: a.pop("qty")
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
            print(f"  {a['house']:16} {a['aspect'][:46]:46} {('%d' % q) if q is not None else '-':>8} {a['item']}")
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
    """the aspects a Work really asks for: those with a qty (a waived share has none)"""
    return [a for a in work["spec"]["aspects"] if a.get("qty")]


def replay(works, rows, faction_of):
    """Allocate the tally to the Works' aspects, in time order.
    Returns (delivered {work: {aspect key: n}}, gifts {item: n}, history {work: [(at, partner, house, paid pct after)]})."""
    ws = sorted(works, key=lambda d: order_key(d["metadata"]["name"]))
    delivered = {d["metadata"]["name"]: {akey(a): 0 for a in aspects(d)} for d in ws}
    qty = {d["metadata"]["name"]: {akey(a): a["qty"] for a in aspects(d)} for d in ws}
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
                        history[wn].append((r.get("at", 0), r.get("partner", ""), house, paid_pct(qty[wn], delivered[wn])))
            if left > 0: gifts[it["item"]] = gifts.get(it["item"], 0) + left
    return delivered, gifts, history


def paid_pct(qty, delivered):
    """mean over aspects of min(1, delivered / qty), as a percentage"""
    if not qty: return 0.0
    return 100.0 * sum(min(1.0, delivered.get(k, 0) / q) for k, q in qty.items()) / len(qty)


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
        pct = paid_pct(qty, delivered[n])
        done = sorted(set(st.get("stagesPosted") or []))
        for s in STAGES:
            if pct >= s - 1e-9 and s not in done:
                tip = next(((h[1], h[2]) for h in history[n] if h[3] >= s - 1e-9), None)
                tipper = {"partner": tip[0], "house": tip[1]} if tip else None
                posts.append({"work": n, "stage": s, "thread": THREAD.get(n), "body": stage_text(d, s, tipper, titles)})
        out[n] = {"delivered": delivered[n], "paid": f"{int(pct)}%", "paidPercent": round(pct, 2), "phase": next_phase(d, pct),
                  "gifts": gifts, "stagesPosted": done, "ledgerRows": len(rows)}
    return out, posts


def read_tally(path, pod=None):
    if path:
        text = open(path).read()
    else:
        pod = pod or subprocess.run(K + ["get", "bot", "architect", "-o", "jsonpath={.status.owner}"], capture_output=True, text=True).stdout.strip()
        if not pod: sys.exit("works sync: the Architect Bot has no status.owner (is it running? pass --tally FILE)")
        r = subprocess.run(K + ["exec", pod, "-c", "rcarmy", "--", "sh", "-c", f"cat {TALLY_PATH} 2>/dev/null; true"], capture_output=True, text=True)
        if r.returncode: sys.exit(f"works sync: cannot read the tally in {pod}: {r.stderr.strip()[:200]}")
        text = r.stdout
    rows = []
    for l in text.splitlines():
        l = l.strip()
        if not l: continue
        try: rows.append(json.loads(l))
        except ValueError: print(f"works sync: skipped a bad tally line: {l[:80]}", file=sys.stderr)
    return rows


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


def sync(dry, tally, no_post, thread_override):
    works = kjson("works"); bots = kjson("bots")
    titles = {f["metadata"]["name"]: f["spec"]["title"] for f in kjson("factions")}
    rows = read_tally(tally)
    os.makedirs(STATE, exist_ok=True)
    try: stamps = json.load(open(STAMPS))
    except (OSError, ValueError): stamps = {}
    status, posts = compute(works, rows, make_faction_of(bots, stamps), titles, None)
    if not dry: json.dump(stamps, open(STAMPS, "w"))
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
