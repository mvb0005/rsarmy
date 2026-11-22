#!/usr/bin/env python3
"""Per-bot xp/h of the fleet's jobs, by job and site, from two status samples of the live swarm pods.

    bots/tools/xph.py [--pods swarm,swarm-wood] [--secs 120] [--jobs Woodcutter,Digger,Fisher] [--save DIR]

Samples each pod's status (`scripts/swarm.sh state`, the fleet's `bots[].xp`: woodcutting, fishing, mining, ...), waits
`--secs`, samples again, and prints for every (job, site): bots online at both ends, median and mean xp/h per bot, and how
many gained nothing. Bots that relogged or changed site in the window are skipped. Use it for any before/after claim
on a gather job (docs/TOOLKIT.md: every slice quotes xp/h at its live bot count). `--save` keeps the raw samples.
"""
import argparse, json, os, statistics, subprocess, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def sample(pod):
    out = subprocess.run([os.path.join(ROOT, "scripts/swarm.sh"), "state"], env={**os.environ, "SWARM": pod},
                         capture_output=True, text=True, timeout=60).stdout
    return json.loads(out)


def bots(state):
    return {b["name"]: b for b in state.get("fleet", {}).get("bots", []) if b.get("online")}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pods", default="swarm,swarm-wood")
    ap.add_argument("--secs", type=int, default=120)
    ap.add_argument("--jobs", default="Woodcutter,Digger,Fisher")
    ap.add_argument("--save")
    a = ap.parse_args()
    pods, jobs = a.pods.split(","), set(a.jobs.split(","))
    t0, s0 = time.time(), {p: sample(p) for p in pods}
    time.sleep(a.secs)
    t1, s1 = time.time(), {p: sample(p) for p in pods}
    if a.save:
        os.makedirs(a.save, exist_ok=True)
        for p in pods:
            json.dump(s0[p], open(f"{a.save}/{p}-0.json", "w")); json.dump(s1[p], open(f"{a.save}/{p}-1.json", "w"))
    hours = (t1 - t0) / 3600
    groups = {}
    for p in pods:
        b0, b1 = bots(s0[p]), bots(s1[p])
        for n, x in b1.items():
            y = b0.get(n)
            if not y or x["job"] not in jobs or x.get("site") != y.get("site"): continue
            d = sum(x["xp"]) - sum(y["xp"])
            if d < 0: continue
            groups.setdefault((x["job"], x.get("site") or "-"), []).append(d / hours)
    print(f"window {t1 - t0:.0f} s, pods {','.join(pods)}")
    print(f"{'job':<11} {'site':<26} {'bots':>4} {'median':>8} {'mean':>8} {'zero':>4}")
    tot = {}
    for (job, site), v in sorted(groups.items()):
        tot.setdefault(job, []).extend(v)
        print(f"{job:<11} {site:<26} {len(v):>4} {statistics.median(v):>8.0f} {statistics.mean(v):>8.0f} {sum(1 for r in v if r == 0):>4}")
    for job, v in sorted(tot.items()):
        print(f"{job:<11} {'ALL':<26} {len(v):>4} {statistics.median(v):>8.0f} {statistics.mean(v):>8.0f} {sum(1 for r in v if r == 0):>4}")


if __name__ == "__main__":
    sys.exit(main())
