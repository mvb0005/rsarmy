#!/usr/bin/env python3
"""triage-gate: decide, without a model, whether this triage cycle needs an agent at all.

Runs `triage.py --json` in every swarm pod (podrun), compares each incident cluster with the last 4 h of runs and prints
only what changed:

  NEW <pod> <class> <job> @ <place>: <bots> bots (<detail>)
  GROWING <pod> <class> <job> @ <place>: <prev> -> <bots> bots (<detail>)

then a last line `GATE: quiet` or `GATE: <n> changed`. The /loop prompt runs this first and spawns the watchdog only when
something changed (user, 2026-11-30: script-first triage, an agent only for new or growing clusters). Known clusters
that hold steady are backlog work, not a reason to wake a model every cycle.

State lives in ~/.local/state/rsarmy/triage-gate.json (a file, not a host service). --reset forgets it, so the next run
reports every cluster as NEW.

    bots/tools/triage-gate.py [--since 30] [--min-bots 3] [--reset]
"""
import argparse, json, os, pathlib, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parents[2]
STATE = pathlib.Path(os.path.expanduser("~/.local/state/rsarmy/triage-gate.json"))


def run_triage(since, top):
    """{pod: [cluster, ...]} from triage.py --json across every swarm pod."""
    out = subprocess.run([sys.executable, str(ROOT / "bots/tools/triage.py"), "--json", "--since", str(since),
                          "--top", str(top)], capture_output=True, text=True, timeout=600, cwd=ROOT).stdout
    pods, pod = {}, "?"
    for line in out.splitlines():
        if line.startswith("===== "):
            pod = line[6:].split(":")[0].strip()
        elif line.startswith("{"):
            try: pods[pod] = json.loads(line).get("clusters", [])
            except ValueError: pass
    return pods


def key(pod, c):
    return "|".join([pod, c["class"], c["job"], str(c.get("place") or "?")])


MEMORY_S = 4 * 3600  # a cluster seen in the last 4 h is known: quiet windows don't make it NEW again


def changes(pods, prev, min_bots):
    """NEW: a cluster unseen for MEMORY_S with at least min_bots bots. GROWING: a known one up by at least min_bots and
    by half over its last seen size. prev maps key -> last seen bot count (already filtered to MEMORY_S)."""
    out = []
    for pod, clusters in pods.items():
        for c in clusters:
            k, n = key(pod, c), len(c["bots"])
            label = f"{pod} {c['class']} {c['job']} @ {c.get('place') or '?'}"
            detail = (c.get("detail") or "")[:120]
            if k not in prev:
                if n >= min_bots: out.append(f"NEW {label}: {n} bots ({detail})")
            elif n >= prev[k] + min_bots and n >= 1.5 * prev[k]:
                out.append(f"GROWING {label}: {prev[k]} -> {n} bots ({detail})")
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--since", type=int, default=30, help="triage window, minutes (default 30, one cycle)")
    ap.add_argument("--min-bots", type=int, default=3)
    ap.add_argument("--top", type=int, default=25)
    ap.add_argument("--reset", action="store_true")
    a = ap.parse_args()
    now, seen = int(time.time()), {}
    if STATE.exists() and not a.reset:
        try: seen = json.loads(STATE.read_text()).get("seen", {})  # key -> [last_seen_t, bots then]
        except ValueError: seen = {}
    seen = {k: v for k, v in seen.items() if now - v[0] < MEMORY_S}
    prev = {k: v[1] for k, v in seen.items()}
    pods = run_triage(a.since, a.top)
    if not pods:
        print("GATE: triage returned nothing (pods down?): wake the watchdog"); return
    lines = changes(pods, prev, a.min_bots)
    STATE.parent.mkdir(parents=True, exist_ok=True)
    for p, cs in pods.items():
        for c in cs: seen[key(p, c)] = [now, len(c["bots"])]
    STATE.write_text(json.dumps({"t": now, "seen": seen}))
    for l in lines: print(l)
    print("GATE: quiet" if not lines else f"GATE: {len(lines)} changed")


if __name__ == "__main__":
    main()
