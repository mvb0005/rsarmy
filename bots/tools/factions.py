#!/usr/bin/env python3
"""Faction membership and status (docs/FACTIONS.md).

    bots/tools/factions.py sync [--dry-run]   label unaffiliated Bots by group, then write every Faction's status
    bots/tools/factions.py show               members per faction and job, from the live Bots

A Bot belongs to a faction by the label rsarmy.dev/faction. `sync` only labels Bots that have no faction yet (from
the Faction whose spec.groups holds the Bot's group), so a relabel by hand (`kubectl label bot X
rsarmy.dev/faction=iron-oath --overwrite`) moves a bot for good. Always context rsarmy.
"""
import argparse, json, subprocess, sys
from collections import Counter, defaultdict
from datetime import datetime, timezone

K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]
LABEL = "rsarmy.dev/faction"


def kget(kind):
    out = subprocess.run(K + ["get", kind, "-o", "json"], capture_output=True, text=True, check=True).stdout
    return json.loads(out)["items"]


def group_map(factions):
    """group -> faction name; a group may belong to one faction only."""
    m = {}
    for f in factions:
        for g in f["spec"].get("groups", []):
            if g in m: sys.exit(f"group {g} is claimed by both {m[g]} and {f['metadata']['name']}")
            m[g] = f["metadata"]["name"]
    return m


def faction_of(bot, gmap):
    return bot["metadata"].get("labels", {}).get(LABEL) or gmap.get(bot["spec"].get("group"))


def online(bot):
    return (bot.get("status") or {}).get("phase") not in (None, "Offline", "Paused")


def tally(bots, gmap):
    t = defaultdict(lambda: {"members": 0, "online": 0, "byJob": Counter()})
    for b in bots:
        f = faction_of(b, gmap)
        if not f: continue
        s = t[f]; s["members"] += 1; s["online"] += online(b)
        s["byJob"][(b.get("status") or {}).get("job") or b["spec"]["job"]] += 1
    return t


def sync(dry):
    factions, bots = kget("factions"), kget("bots")
    gmap = group_map(factions)
    todo = [(b["metadata"]["name"], gmap[b["spec"]["group"]]) for b in bots
            if LABEL not in b["metadata"].get("labels", {}) and b["spec"].get("group") in gmap]
    print(f"{len(bots)} Bots, {len(todo)} to label:", dict(Counter(f for _, f in todo)))
    if not dry:
        by = defaultdict(list)
        for n, f in todo: by[f].append(n)
        for f, names in by.items():
            for i in range(0, len(names), 100):
                subprocess.run(K + ["label", "bots", *names[i:i + 100], f"{LABEL}={f}"], check=True,
                               stdout=subprocess.DEVNULL)
    t = tally(bots, gmap)
    now = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    for f in factions:
        n = f["metadata"]["name"]; s = t.get(n, {"members": 0, "online": 0, "byJob": Counter()})
        st = f.get("status") or {}
        patch = {"status": {"members": s["members"], "online": s["online"], "byJob": dict(s["byJob"]),
                            "recruitsAwarded": st.get("recruitsAwarded", 0), "unlocks": st.get("unlocks", ""),
                            "updated": now}}
        print(f"  {n:16} members {s['members']:4}  online {s['online']:4}")
        if not dry:
            subprocess.run(K + ["patch", "faction", n, "--subresource=status", "--type=merge", "-p", json.dumps(patch)],
                           check=True, stdout=subprocess.DEVNULL)


def show():
    factions, bots = kget("factions"), kget("bots")
    t = tally(bots, group_map(factions))
    for f in factions:
        n = f["metadata"]["name"]; s = t.get(n)
        if not s: print(f"{f['spec']['title']}: no members"); continue
        jobs = ", ".join(f"{j} {c}" for j, c in s["byJob"].most_common())
        print(f"{f['spec']['title']} ({n}): {s['members']} members, {s['online']} online\n    {jobs}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["sync", "show"])
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    sync(a.dry_run) if a.cmd == "sync" else show()


if __name__ == "__main__":
    main()
