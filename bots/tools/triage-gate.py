#!/usr/bin/env python3
"""triage-gate: decide, without a model, whether this triage cycle needs an agent at all.

Runs `triage.py --json` in every swarm pod (podrun), compares each incident cluster with the last 4 h of runs and prints
only what changed:

  NEW <pod> <class> <job> @ <place>: <bots> bots (<detail>)
  GROWING <pod> <class> <job> @ <place>: <prev> -> <bots> bots (<detail>)

then a last line `GATE: quiet` or `GATE: <n> changed`. The /loop prompt runs this first and spawns the watchdog only when
something changed (user, 2026-11-30: script-first triage, an agent only for new or growing clusters). Known clusters
that hold steady are backlog work, not a reason to wake a model every cycle.

One more line comes from idle.py (the whole-army census, not a cluster):

  GROWING idle: <prev> -> <n> bots unproductive (Fisher 6, BankFerry 5, ...)   total up by >= max(3, 10%)
  NEW idle: <n> bots unproductive >60 min since the last run: <name pod status min>, ...   (new offline/idle-online bots)

  NEW stalled desk <pod> <desk>: no trade for <n> min   (a desk with 20+ trades in the last day and none for 90 min)

Clusters on the KNOWN list (benign, with the evidence beside each) stay silent up to their bot ceiling.

State lives in ~/.local/state/rsarmy/triage-gate.json (a file, not a host service). --reset forgets it, so the next run
reports every cluster as NEW.

    bots/tools/triage-gate.py [--since 30] [--min-bots 3] [--reset]
"""
import argparse, importlib.util, json, os, pathlib, re, subprocess, sys, time

_spec = importlib.util.spec_from_file_location("idle", pathlib.Path(__file__).with_name("idle.py"))
idle = importlib.util.module_from_spec(_spec)  # loaded lazily-safe: idle.py only dispatches to pods with --census in argv
_spec.loader.exec_module(idle)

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


# Clusters judged benign by a debug agent or the user: (class, job regex, place regex, detail regex, ceiling, why).
# One stays silent while it has at most `ceiling` bots; above that it is reported like any other (a real blow-up
# still wakes the loop). Add a line only with the evidence in `why`; delete it when the cause is fixed.
KNOWN = [
    ("target-gone", r"BankFerry|Miner|Feeder", r"", r"npc #N: gone or timed out", 12,
     "strange-plant random event: non-owners fail one pick and walk on (debug, 2026-12-09)"),
    ("target-gone", r"Thief", r"thieve_lumbridge", r"", 80, "Lumbridge Thief contention (cap 60, 2026-12-01)"),
    ("reach", r"Thief", r"thieve_lumbridge", r"", 80,
     "Lumbridge Thief contention: one failed `take 995` per Thief on a shared coin pile (38 bots seen, none stuck, 2026-12-09)"),
    ("flee-short", r"Thief", r"thieve_lumbridge", r"", 15, "Lumbridge Thieves' short flees, listed as known 2026-12-01"),
    ("desk-fail", r"Feeder", r"crafter2", r"timed out", 15, "crafter2 desk turn timeouts are queue contention (2026-12-01)"),
    ("target-gone", r"Fisher", r"fish_guild", r"npc #N: gone or timed out", 15,
     "fishing spots move: a Fisher fails one op and picks the next spot (7 bots, 0 of 41 Fishers idle, 2026-12-09)"),
]


def known(c):
    n = len(c["bots"])
    for cls, job, place, detail, ceiling, _why in KNOWN:
        if (c["class"] == cls and re.search(job, c["job"]) and re.search(place, str(c.get("place") or ""))
                and re.search(detail, c.get("detail") or "") and n <= ceiling):
            return True
    return False


def changes(pods, prev, min_bots):
    """NEW: a cluster unseen for MEMORY_S with at least min_bots bots. GROWING: a known one up by at least min_bots and
    by half over its last seen size. prev maps key -> last seen bot count (already filtered to MEMORY_S)."""
    out = []
    for pod, clusters in pods.items():
        for c in clusters:
            if known(c): continue
            k, n = key(pod, c), len(c["bots"])
            label = f"{pod} {c['class']} {c['job']} @ {c.get('place') or '?'}"
            detail = (c.get("detail") or "")[:120]
            if k not in prev:
                if n >= min_bots: out.append(f"NEW {label}: {n} bots ({detail})")
            elif n >= prev[k] + min_bots and n >= 1.5 * prev[k]:
                out.append(f"GROWING {label}: {prev[k]} -> {n} bots ({detail})")
    return out


def idle_lines(pods, prev, min_min=60):
    """The idle.py census against the last run. prev = {"total": n, "bots": ["pod|name", ...]} or None (first run: the
    whole census is NEW once). Fires when the unproductive total rose by max(3, 10% of the last total), or when any
    offline / idle-online / parked bot is new since the last run."""
    bad = [b for bs in pods.values() for b in bs if b["status"] in idle.UNPRODUCTIVE]
    now = {f"{b['pod']}|{b['name']}": b for b in bad}
    lines, n = [], len(bad)
    if prev is None:
        if n: lines.append(f"NEW idle: {n} bots unproductive ({idle.by_job(bad)})")
        return lines, sorted(now)
    old = set(prev.get("bots", []))
    if n - prev["total"] >= max(3, 0.1 * prev["total"]):
        lines.append(f"GROWING idle: {prev['total']} -> {n} bots unproductive ({idle.by_job(bad)})")
    else:
        new = sorted((b for k, b in now.items() if k not in old and b["min"] >= min_min and not b.get("waiting")), key=lambda b: -b["min"])
        if new:
            lines.append(f"NEW idle: {len(new)} bots unproductive > {min_min} min since the last run: "
                         + ", ".join(f"{b['name']} ({b['job']}, {b['pod']}, {b['status']} {b['min']} min)" for b in new[:5])
                         + (f", +{len(new) - 5} more" if len(new) > 5 else ""))
    return lines, sorted(now)


DEMAND_DESKS = {"law_in", "lobster_out", "food_out", "bread_out", "ware_in", "trout_out", "cook_food"}
DEMAND_S = 8 * 3600
DESK_PODS = ["swarm-0", "swarm-rc-0", "swarm-wood-0"]
DESK_PY = r"""
import json, time, collections
now = time.time(); last = {}; day = collections.Counter()
try:
    for l in open('/app/.tui/desk-trades.jsonl'):
        try: r = json.loads(l)
        except ValueError: continue
        d, t = r.get('desk') or r.get('kind') or '?', r.get('t', 0)
        if now - t < 86400 + 5400: day[d] += 1
        last[d] = max(last.get(d, 0), t)
except OSError: pass
print(json.dumps({d: [int(now - last[d]), day[d]] for d in last}))
"""


def stalled_desks(quiet_s=5400, busy=20):
    """{"pod|desk": minutes} for every desk with at least `busy` trades in the last day and none for `quiet_s`
    (the pantry did nothing for 10 h on 2026-12-12 and no cluster grew). One-off desks (meet:, supply_out:) are skipped."""
    out = {}
    for pod in DESK_PODS:
        try:
            r = subprocess.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "exec", "-i", pod, "-c", "rcarmy", "--", "python3", "-"],
                               input=DESK_PY, capture_output=True, text=True, timeout=60).stdout
            desks = json.loads(r.strip().splitlines()[-1])
        except (ValueError, IndexError, subprocess.SubprocessError): continue
        for d, (age, n) in desks.items():
            # (a bursty desk is not stalled by one long gap: quiet for ten of its average gaps, at least quiet_s. law_in, 75
            # trades a day in bursts, flagged at 117 min on 2026-12-13 with nothing wrong)
            # (desks that wait for a customer to come: a Steel's food, bread or law runes, a ware order. Hours of quiet there were
            # demand each time, 2026-12-13: six false alarms in a day. They flag only after DEMAND_S)
            floor = DEMAND_S if d in DEMAND_DESKS else quiet_s
            if ":" not in d and n >= busy and max(floor, 10 * 86400 // n) <= age < 86400: out[f"{pod}|{d}"] = age // 60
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
    prev_idle = None
    if STATE.exists() and not a.reset:
        try: prev_idle = json.loads(STATE.read_text()).get("idle")
        except ValueError: pass
    seen = {k: v for k, v in seen.items() if now - v[0] < MEMORY_S}
    prev = {k: v[1] for k, v in seen.items()}
    pods = run_triage(a.since, a.top)
    if not pods:
        print("GATE: triage returned nothing (pods down?): wake the watchdog"); return
    lines = changes(pods, prev, a.min_bots)
    census, idle_state = idle.collect(60), prev_idle
    if census:
        il, names = idle_lines(census, prev_idle, 60)
        lines += il
        idle_state = {"total": len(names), "bots": names}
    prev_stalled = []
    if STATE.exists() and not a.reset:
        try: prev_stalled = json.loads(STATE.read_text()).get("stalled", [])
        except ValueError: pass
    stalled = stalled_desks()
    for k, m in sorted(stalled.items()):
        if k not in prev_stalled: lines.append(f"NEW stalled desk {k.replace('|', ' ')}: no trade for {m} min (20+ trades in the day before)")
    STATE.parent.mkdir(parents=True, exist_ok=True)
    for p, cs in pods.items():
        for c in cs: seen[key(p, c)] = [now, len(c["bots"])]
    STATE.write_text(json.dumps({"t": now, "seen": seen, "idle": idle_state, "stalled": sorted(stalled)}))
    for l in lines: print(l)
    print("GATE: quiet" if not lines else f"GATE: {len(lines)} changed")


if __name__ == "__main__":
    main()
