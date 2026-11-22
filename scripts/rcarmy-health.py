#!/usr/bin/env python3
"""Cheap, read-only RC army health check: one line "OK ..." (exit 0) or "ALERT ..." lines (exit 1).

Meant for scheduled checks: the caller only digs in when this says ALERT. Thresholds are deliberately loose;
the aim is "something is stuck", not tuning.
"""
import collections, json, os, re, sys, time

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
TUI = os.path.join(ROOT, ".tui")
now = time.time()
alerts = []

try:
    st = json.load(open(os.path.join(TUI, "rcarmy.json")))
except Exception as e:
    print(f"ALERT status file unreadable: {e}"); sys.exit(1)

if now - st.get("updated", 0) > 90:
    alerts.append(f"status stale {int(now - st.get('updated', 0))} s (army process down?)")

# Runelord xp: last change in the 5 s sample log
last_change, prev = None, None
with open(os.path.join(TUI, "rcarmy-xp.log")) as f:
    lines = f.readlines()[-2000:]
for ln in lines:
    t, xp = ln.split()[:2]
    if xp != prev: last_change = int(t)
    prev = xp
quiet = int(now - last_change) if last_change else 9999
if quiet > 180: alerts.append(f"Runelord no xp for {quiet} s")

bots = st.get("bots", [])
online = sum(1 for b in bots if b.get("online"))
if online < len(bots): alerts.append(f"online {online}/{len(bots)}: offline " + ",".join(b["name"] for b in bots if not b.get("online"))[:200])
couriers = [b for b in bots if b.get("job") == "Courier"]
if len(couriers) < 2: alerts.append(f"couriers {len(couriers)}/2")
notes = lambda b: sum(n for o, n in b.get("inv", []) if o == 1437)

# recent log: ~last 10 minutes at current volume
# the log has no timestamps: remember (time, size) samples and read what was appended in the last ~10 min
logp = os.path.join(TUI, "rcarmy.log")
statep = os.path.join(TUI, "rcarmy-health.state")
# (in the swarm pod the army logs to stdout, not to a file: skip the log-based checks there)
size = os.path.getsize(logp) if os.path.exists(logp) else 0
try: samples = [s for s in json.load(open(statep)) if now - s[0] < 1200 and s[1] <= size]
except Exception: samples = []
old = [s for s in samples if now - s[0] >= 600]
start = old[-1][1] if old else (samples[0][1] if samples else max(0, size - 400_000))
samples.append([now, size])
try: json.dump(samples, open(statep, "w"))
except Exception: pass
with open(logp, errors="replace") as f:
    f.seek(start); log = f.read().splitlines()[1:] if start else f.read().splitlines()
window_min = (now - (old[-1][0] if old else (samples[0][0] if len(samples) > 1 else now - 600))) / 60
c = collections.Counter()
fails = collections.Counter()
for ln in log:
    if "PANIC" in ln: c["panic"] += 1
    if "HELP:" in ln: c["help"] += 1
    if "danger (" in ln: c["danger"] += 1
    if "loot:" in ln: c["loot"] += 1
    if "→ crafter" in ln: c["trades"] += 1
    if "offer-X" in ln: c["offerx"] += 1
    m = re.match(r"\[rcarmy\] (\w+): FAIL", ln)
    if m: fails[m.group(1)] += 1
if c["panic"] > 3: alerts.append(f"{c['panic']} PANIC lines")
if c["help"]: alerts.append(f"{c['help']} HELP calls")
if c["danger"] > 40: alerts.append(f"{c['danger']} flee lines (mass flee?)")
if c["loot"] > 40: alerts.append(f"{c['loot']} loot lines (loot loop?)")
if window_min >= 3 and c["trades"] < 4 * window_min: alerts.append(f"only {c['trades']} crafter trades in {window_min:.0f} min")
# Shale's sedridor dialogue is a known long-standing case: reported, not alerted
known = {"Shale"}
stuck = [f"{n}×{k}" for n, k in fails.most_common() if k >= 8 and n not in known]
if stuck: alerts.append("repeated FAILs: " + " ".join(stuck[:6]))

m = st.get("main", {})
summary = (f"xph10={m.get('xph_10m', 0):.0f} xph60={m.get('xph_60m', 0):.0f} lvl={m.get('level')} online={online}/{len(bots)} "
           f"trades={c['trades']}/{window_min:.0f}min xp_quiet={quiet}s couriers=" + ",".join(f"{b['name']}:{notes(b)}" for b in couriers)
           + f" offerX={c['offerx']}")
if alerts:
    print("ALERT " + summary)
    for a in alerts: print("ALERT " + a)
    sys.exit(1)
print("OK " + summary)
