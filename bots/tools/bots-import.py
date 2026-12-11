#!/usr/bin/env python3
"""Create a `Bot` (rsarmy.dev/v1) for every active roster member that has none yet (docs/BOTS.md).

    bots/tools/bots-import.py [--dry-run] [--force]

The effective state comes from the live army: the job and paused flag from `.tui/rcarmy.json`'s roster (the roster
file saves the Buyer as "Miner", and runners beyond --runners count as paused), and site and stage from
bots/data/rcarmy-roster.json. Retired members are skipped. Existing Bots are left alone (kubectl edits win) unless
--force. Always context rsarmy (the current context is the user's MTG cluster).
"""
import argparse, json, os, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# runtime state (the roster file and .tui) lives in the main checkout, not in worktrees
for p in (ROOT, Path(os.environ.get("RSARMY_HOME", Path.home() / "rsarmy"))):
    if (p / ".tui/rcarmy.json").exists(): TUI, LIVE_ROOT = p / ".tui", p; break
K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]

GROUP = {
    **{j: "rc" for j in ["Crafter", "Runner", "Miner", "BankFerry", "Courier", "Mule", "HideRunner"]},
    **{j: "fleet" for j in ["Quartermaster", "Woodcutter", "Digger", "Fisher", "Thief", "Cook",
                            "Smith", "Treasurer", "Carrier"]},
    "Duelist": "steels", "Buyer": "supply", "Architect": "architect",
}

def dns(name):
    n = re.sub(r"[^a-z0-9-]", "", name.lower().replace(" ", "-").replace("_", "-")).strip("-")
    assert n and len(n) <= 63, name
    return n

def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--dry-run", action="store_true"); ap.add_argument("--force", action="store_true")
    a = ap.parse_args()
    roster = {m["name"]: m for m in json.load(open(LIVE_ROOT / "bots/data/rcarmy-roster.json")) if not m.get("retired")}
    live = {r["name"]: r for r in json.load(open(TUI / "rcarmy.json"))["roster"]}
    existing = set(subprocess.run(K + ["get", "bots", "-o", "jsonpath={.items[*].metadata.name}"], capture_output=True,
                                  text=True, check=True).stdout.split())
    # every new Bot joins the faction that holds its group (docs/FACTIONS.md; bots/tools/factions.py)
    facs = json.loads(subprocess.run(K + ["get", "factions", "-o", "json"], capture_output=True, text=True,
                                     check=True).stdout)["items"]
    fmap = {g: f["metadata"]["name"] for f in facs for g in f["spec"].get("groups", [])}
    bots, names = [], {}
    for name, m in roster.items():
        r = live.get(name, {})
        job = r.get("job") or m["job"]
        if job not in GROUP: sys.exit(f"{name}: job {job} has no group (add it to GROUP)")
        n = dns(name)
        if n in names: sys.exit(f"name collision: {name} and {names[n]} → {n}")
        names[n] = name
        if n in existing and not a.force: continue
        spec = {"account": name, "job": job, "group": GROUP[job], "paused": bool(r.get("paused")), "stage": m.get("stage", 0)}
        if m.get("site"): spec["site"] = m["site"]
        labels = {"rsarmy.dev/group": GROUP[job], "rsarmy.dev/job": job.lower()}
        if GROUP[job] in fmap: labels["rsarmy.dev/faction"] = fmap[GROUP[job]]
        bots.append({"apiVersion": "rsarmy.dev/v1", "kind": "Bot",
                     "metadata": {"name": n, "labels": labels},
                     "spec": spec})
    from collections import Counter
    print(f"{len(roster)} active members, {len(existing)} Bots exist, {len(bots)} to create:",
          dict(Counter(b["spec"]["group"] for b in bots)))
    if a.dry_run or not bots:
        if bots: print(json.dumps(bots[0], indent=1))
        return
    doc = {"apiVersion": "v1", "kind": "List", "items": bots}
    out = subprocess.run(K + ["apply", "--server-side", "--field-manager=bots-import", "-f", "-"], input=json.dumps(doc),
                         capture_output=True, text=True)
    print(out.stdout.strip().splitlines()[-1] if out.stdout.strip() else "", out.stderr.strip()[:500])
    sys.exit(out.returncode)

if __name__ == "__main__":
    main()
