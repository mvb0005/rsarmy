#!/usr/bin/env python3
"""Season 1 works: what the Architect asks of each house to unlock each feature (docs/factions/WORKS.md).

  bots/tools/works.py plan [--hours blast-furnace=36,slayer=48] [--dry-run]
        set buildHours (from the feature specs), compute every aspect's qty = ceil(rate x buildHours x share) rounded
        up to 2 significant figures, write them into infra/k8s/army/works.yaml, and apply it
  bots/tools/works.py show                  the tolls per feature and house, and what each house owes across all works

A house's toll for a feature is a share of what it produces while the feature is being built: the house that benefits
gives 25% of its output over the build time (so it carries about three quarters of the work), and each other house 3%.
Castle Wars ignores factions, so the four houses with members give 6% each. A longer build asks for more, and every
toll stays deliverable alongside a house's normal work. Rates are the house's measured output per hour (xph.py), recorded in each aspect.
Always context rsarmy.
"""
import argparse, json, math, subprocess, sys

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


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("plan"); p.add_argument("--hours", default=""); p.add_argument("--dry-run", action="store_true")
    sub.add_parser("show")
    a = ap.parse_args()
    if a.cmd == "plan":
        hours = {k: float(v) for k, v in (kv.split("=") for kv in a.hours.split(",") if kv)}
        plan(hours, a.dry_run)
    else:
        show()


if __name__ == "__main__":
    main()
