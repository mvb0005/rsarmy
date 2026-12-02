#!/usr/bin/env python3
"""idle: a census of how much of the army produced nothing, by job and pod (the watchdog's trend line).

    bots/tools/idle.py [--min 60] [--top 15] [--json] [--no-save]

triage.py shows clusters of one failure; this shows the whole army. Every roster bot of every swarm pod gets ONE status:
  producing    xp or inventory changed within --min minutes (or went offline only briefly)
  idle-online  online, not paused, no xp and no inventory change for --min minutes
  offline      not online (relog loop, dead login), for --min minutes or more
  paused       paused in this pod (another pod runs it; dropped by the dedupe below)
  standing     desk/station jobs (triage.STANDING: Crafter, Courier, Quartermaster, ...): exempt, but counted
  parked       paused in EVERY pod: no pod runs it at all (unproductive: nobody owns it)
Every pod lists the whole roster and pauses the bots another pod runs, so a bot is counted ONCE, in the pod that runs it
(dedupe), and a bot paused everywhere is "parked". Unproductive = idle-online + offline + parked. Minutes come from the
roster's `idle_s` (seconds since the last xp/inventory change; it keeps growing while a bot is offline) and, for an offline bot that never progressed, `for_s`.
The roster is read inside each pod (podrun streams this file, like triage.py), so no new Rust or kubectl code.

The last run's snapshot is kept in ~/.local/state/rsarmy/idle.json and the output says how the total moved. The gate
(triage-gate.py) keeps its own copy of the state, so a manual run never hides a change from the gate.
"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import podrun
if "--census" in _sys.argv: podrun.dispatch(__file__)   # host: run in every pod; in a pod this returns and runs below

import argparse, collections, json, pathlib, subprocess, sys, time

STATE = pathlib.Path(_os.path.expanduser("~/.local/state/rsarmy/idle.json"))
HERE = pathlib.Path(__file__).resolve().parent
UNPRODUCTIVE = ("idle-online", "offline", "parked")


def classify(r, standing, min_s):
    """(status, seconds without progress) for one roster record."""
    idle, fs = r.get("idle_s", 0), r.get("for_s", 0)
    if r.get("paused"): return "paused", idle
    if r["job"] in standing: return "standing", idle
    if not r.get("online"):
        s = max(idle, fs)
        return ("offline" if s >= min_s else "producing"), s
    return ("idle-online" if idle >= min_s else "producing"), idle


COW_HIDE = 1739


def waiting_why(r, st):
    """Why an idle-online bot has no work by design ("" = no such reason, so it is stuck until proven otherwise).
    Only a bot standing in "thinking" qualifies: any other state is a step that never ends."""
    if r.get("state") != "thinking": return ""
    sup = st.get("supply") or {}
    if r["job"] == "Buyer" and not [o for o in sup.get("orders") or [] if o.get("route") != "Smith"] and not sup.get("deliver"):
        return "no Steel order open"          # the same exemption as triage.py's stalled check
    if r["job"] == "HideRunner" and not any(i[0] == COW_HIDE for b in st.get("bots", []) for i in b.get("inv", [])):
        return "no cow hides carried by anyone"
    return ""


def census(pod, roster, standing, min_s, st=None):
    out = []
    for r in roster:
        status, s = classify(r, standing, min_s)
        why = waiting_why(r, st or {}) if status == "idle-online" else ""
        out.append({"name": r["name"], "job": r["job"], "pod": pod, "status": status, "min": s // 60,
                    "state": r.get("state") or "", "site": r.get("task") or r.get("site") or r.get("region") or "", "waiting": why})
    return out


def in_pod():
    """--census, inside a pod: print one JSON line with this pod's bots."""
    import triage   # inside a pod dispatch() returns, so this only loads the constants
    min_s = int(_sys.argv[_sys.argv.index("--min") + 1]) * 60 if "--min" in _sys.argv else 3600
    try:
        st = json.load(open(triage.TUI / "rcarmy.json")); age = time.time() - st.get("updated", 0)
    except Exception: st, age = {}, 1e9
    if age > 120: print(json.dumps({"down": True, "age": int(age)})); return
    print(json.dumps({"bots": census(_os.uname().nodename, st.get("roster", []), triage.STANDING, min_s, st)}))


def collect(min_min=60):
    """{pod: [bot, ...]} from every swarm pod (host side). Pods that are down are left out."""
    out = subprocess.run([sys.executable, str(HERE / "idle.py"), "--census", "--min", str(min_min)],
                         capture_output=True, text=True, timeout=600).stdout
    pods, pod = {}, "?"
    for line in out.splitlines():
        if line.startswith("===== "): pod = line[6:].split(":")[0].strip()
        elif line.startswith("{"):
            try: d = json.loads(line)
            except ValueError: continue
            if "bots" in d: pods[pod] = [dict(b, pod=pod) for b in d["bots"]]
    return dedupe(pods)


def dedupe(pods):
    """{pod: [bot]} with each bot once: in the pod that runs it (not paused there); a bot paused in every pod is kept once,
    in its first pod, as "parked". (Every pod's roster lists the whole army: 1517 rows for ~516 bots, 2026-12-01.)"""
    seen = {}
    for p in sorted(pods):
        for b in pods[p]:
            cur = seen.get(b["name"])
            if cur is None or (cur["status"] == "paused" and b["status"] != "paused"): seen[b["name"]] = b
    out = {p: [] for p in pods}
    for b in seen.values():
        out[b["pod"]].append(dict(b, status="parked") if b["status"] == "paused" else b)
    return out


def unproductive(pods):
    return [b for bs in pods.values() for b in bs if b["status"] in UNPRODUCTIVE]


def by_job(bots, n=6):
    c = collections.Counter(b["job"] for b in bots)
    return ", ".join(f"{j} {k}" for j, k in c.most_common(n))


def report(pods, top, prev):
    allb = [b for bs in pods.values() for b in bs]
    bad = unproductive(pods)
    pct = lambda n, d: f"{100 * n / d:.0f}%" if d else "-"
    print(f"idle census: {len(bad)} of {len(allb)} bots unproductive ({pct(len(bad), len(allb))}); "
          + ", ".join(f"{s} {sum(b['status'] == s for b in allb)}" for s in ("producing", "idle-online", "offline", "parked", "standing")))
    if prev is not None: print(f"last run: {prev['total']} unproductive ({time.strftime('%m-%d %H:%M', time.localtime(prev['t']))}) -> {len(bad)}")
    idle = [b for b in allb if b["status"] == "idle-online"]
    wait = [b for b in idle if b.get("waiting")]
    if idle: print(f"idle-online: {len(wait)} waiting for work by design, {len(idle) - len(wait)} stuck or unexplained")
    print(f"\n{'job':14}{'bots':>5}{'idle':>6}{'off':>5}{'parked':>7}{'stand':>6}{'unprod%':>8}")
    for j in sorted({b["job"] for b in allb}, key=lambda j: -sum(b["job"] == j for b in bad)):
        g = [b for b in allb if b["job"] == j]; u = [b for b in g if b["status"] in UNPRODUCTIVE]
        print(f"{j:14}{len(g):5}{sum(b['status'] == 'idle-online' for b in g):6}{sum(b['status'] == 'offline' for b in g):5}"
              f"{sum(b['status'] == 'parked' for b in g):7}{sum(b['status'] == 'standing' for b in g):6}{pct(len(u), len(g)):>8}")
    print(f"\n{'pod':16}{'bots':>5}{'unprod':>7}{'%':>6}")
    for p, bs in sorted(pods.items()):
        u = [b for b in bs if b["status"] in UNPRODUCTIVE]
        print(f"{p:16}{len(bs):5}{len(u):7}{pct(len(u), len(bs)):>6}")
    print(f"\nlongest unproductive (top {top}):")
    for b in sorted(bad, key=lambda b: -b["min"])[:top]:
        print(f"  {b['name']:18} {b['job']:12} {b['pod']:13} {b['status']:11} {b['min']:5} min  {b['state'][:40]} @ {b['site']}"
              + (f"  [waiting: {b['waiting']}]" if b.get("waiting") else ""))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--census", action="store_true", help="(internal) one pod's bots as JSON; runs in each pod")
    ap.add_argument("--min", type=int, default=60, help="minutes without xp/inventory change that count as unproductive")
    ap.add_argument("--top", type=int, default=15)
    ap.add_argument("--json", action="store_true"); ap.add_argument("--no-save", action="store_true")
    a = ap.parse_args()
    if a.census: return in_pod()
    pods = collect(a.min)
    if not pods: sys.exit("idle: no pod answered (army down?)")
    bad = unproductive(pods)
    try: prev = json.loads(STATE.read_text())
    except (OSError, ValueError): prev = None
    if a.json:
        print(json.dumps({"t": int(time.time()), "min": a.min, "total": len(bad), "bots": [b for bs in pods.values() for b in bs]}))
    else:
        report(pods, a.top, prev)
    if not a.no_save:
        STATE.parent.mkdir(parents=True, exist_ok=True)
        STATE.write_text(json.dumps({"t": int(time.time()), "total": len(bad), "bots": sorted(b["name"] for b in bad)}))


if __name__ == "__main__":
    main()
