#!/usr/bin/env python3
"""Cheap, read-only RC army health check: one line "OK ..." (exit 0) or "ALERT ..." lines (exit 1).

Meant for scheduled checks: the caller only digs in when this says ALERT. Thresholds are deliberately loose;
the aim is "something is stuck", not tuning.
"""
import collections, json, os, re, sys, time

# The army runs in the swarm pods (scripts/swarm.sh): on the host, run this script in each pod (only $SWARM's when set) on
# that pod's state, one section each. The host's .tui went stale when the army moved into pods (2026-11-19), so the
# host-side check reported "status stale / online 0 / Runelord no xp" for two days (found 2026-11-21).
import subprocess
if not os.environ.get("RSARMY_IN_POD"):
    pods = [p for p in subprocess.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "get", "pods", "-o",
            "jsonpath={range .items[?(@.status.phase=='Running')]}{.metadata.name}{'\\n'}{end}"], capture_output=True, text=True).stdout.split()
            if p.startswith("swarm-") and p.endswith("-0") and p == os.environ.get("SWARM", p[:-2]) + "-0"]
    if pods:
        worst = 0
        for p in pods:
            print(f"===== {p}", flush=True)
            # this script, streamed in (the image's copy may be older), run on the pod's state
            worst = max(worst, subprocess.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "exec", "-i", p, "-c", "rcarmy", "--",
                                               "env", "RSARMY_TUI=/app/.tui", "python3", "-"] + sys.argv[1:],
                                              stdin=open(os.path.abspath(__file__))).returncode)
        sys.exit(worst)
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
TUI = os.environ.get("RSARMY_TUI") or os.path.join(ROOT, ".tui")
now = time.time()
alerts = []

try:
    st = json.load(open(os.path.join(TUI, "rcarmy.json")))
except Exception as e:
    print(f"ALERT status file unreadable: {e}"); sys.exit(1)

if now - st.get("updated", 0) > 90:
    alerts.append(f"status stale {int(now - st.get('updated', 0))} s (army process down?)")

bots = st.get("bots", [])
# only the bots this process runs: every pod's status lists the whole roster, so filter by the control file's "groups"
# (job → group as in bots/tools/bots-import.py; the wood pod runs Woodcutters and the Cutler)
GROUP = {**{j: "rc" for j in ["Crafter", "Runner", "Miner", "BankFerry", "Courier", "Mule", "HideRunner"]},
         "Duelist": "steels", "Buyer": "supply", "Woodcutter": "wood", "Cutler": "wood"}
try: groups = set(json.load(open(os.path.join(TUI, "rcarmy-control.json"))).get("groups") or [])
except Exception: groups = set()
# fleet jobs are listed under fleet.bots, not bots (the wood pod's Woodcutters, the fleet pod's site workers)
names = {b.get("name") for b in bots}
bots = bots + [b for b in (st.get("fleet") or {}).get("bots", []) if b.get("name") not in names]
if groups:
    bots = [b for b in bots if GROUP.get(b.get("job"), "fleet") in groups]
# the RC checks (Runelord's xp, couriers, crafter trades) only where the crafter runs (the swarm-rc pod)
rc = any(b.get("job") == "Crafter" for b in bots)
# Runelord xp: last change in the 5 s sample log
quiet = 0
xpp = os.path.join(TUI, "rcarmy-xp.log")
if rc and os.path.exists(xpp):
    last_change, prev = None, None
    with open(xpp) as f:
        lines = f.readlines()[-2000:]
    for ln in lines:
        t, xp = ln.split()[:2]
        if xp != prev: last_change = int(t)
        prev = xp
    quiet = int(now - last_change) if last_change else 9999
    if quiet > 180: alerts.append(f"Runelord no xp for {quiet} s")

# paused bots are offline by design (Bot spec.paused), so they never count against the online check
bots = [b for b in bots if not b.get("paused")]
online = sum(1 for b in bots if b.get("online"))
if online < len(bots): alerts.append(f"online {online}/{len(bots)}: offline " + ",".join(b["name"] for b in bots if not b.get("online"))[:200])
couriers = [b for b in bots if b.get("job") == "Courier"]
if rc and len(couriers) < 2: alerts.append(f"couriers {len(couriers)}/2")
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
log = []
if os.path.exists(logp):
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
# the metrics events (every pod has them, unlike the log): the pod-level LOGIN DOWN alarm (swarm::login_watch, audit
# 2026-11-28 F9) while its newest LOGIN line is a DOWN from the last 3 min, and PANICs in the last 10 min
def recent_events(span):
    out = []
    for day in sorted({time.strftime("%Y%m%d", time.gmtime(now - d)) for d in (0, span)}):
        p = os.path.join(TUI, "metrics", f"events-{day}.jsonl")
        try:
            with open(p, "rb") as f:
                f.seek(0, 2); start = max(0, f.tell() - 4_000_000); f.seek(start)
                lines = f.read().splitlines()[1 if start else 0:]  # (a partial first line after a seek)
        except OSError: continue
        for l in lines:
            try: e = json.loads(l)
            except ValueError: continue
            if now - e.get("t", 0) <= span: out.append((e["t"], e.get("msg", "")))
    return sorted(out)
ev = recent_events(600)
login = [(t, m) for t, m in ev if m.startswith(("LOGIN DOWN", "LOGIN UP"))]
if login and login[-1][1].startswith("LOGIN DOWN") and now - login[-1][0] <= 180: alerts.append(login[-1][1][:200])
c["panic"] = max(c["panic"], sum(1 for _, m in ev if "PANIC (" in m))
if c["panic"] > 3: alerts.append(f"{c['panic']} PANIC lines")
if c["help"]: alerts.append(f"{c['help']} HELP calls")
if c["danger"] > 40: alerts.append(f"{c['danger']} flee lines (mass flee?)")
if c["loot"] > 40: alerts.append(f"{c['loot']} loot lines (loot loop?)")
if log and rc and window_min >= 3 and c["trades"] < 4 * window_min: alerts.append(f"only {c['trades']} crafter trades in {window_min:.0f} min")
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
