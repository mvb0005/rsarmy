#!/usr/bin/env python3
"""score: how each job spent its bot-hours on one day, and what it earned (BACKLOG 26; the scoreboard's first cut).

    bots/tools/score.py [YYYYMMDD]        every swarm pod, default: yesterday (UTC)
    bots/tools/score.py --in-pod FILE     (run inside a pod on one snapshot file)

Reads the per-bot snapshot rows each pod already writes (.tui/metrics/snap-YYYYMMDD.jsonl: job, state, xp) and prints,
per job: bots, bot-hours, xp per bot-hour, and the share of rows by state class:
  work    an action of the job itself, or xp gained with none queued (a combat shift)
  idle    "thinking": no action queued and no xp since the last row (desk queues and respawn waits are in here)
  move    travel / walk                         supply  bank, desk, trade, shop
  wait    wait / hold / rest
triage.py ranks failures; this ranks lost time. First baseline (2026-12-11): fleet pod 32% work / 41% idle, wood pod
82% / 6%, RC pod 53% / 4% with 39% moving. Rows carry xp_total (all skills) since 2026-12-11; older rows fall back to sum(xp) of six skills.
"""
import subprocess, datetime, sys
if "--in-pod" not in sys.argv:
    day = next((a for a in sys.argv[1:] if a.isdigit()), (datetime.datetime.now(datetime.UTC) - datetime.timedelta(days=1)).strftime("%Y%m%d"))
    src = open(__file__).read()
    for pod in ("swarm-0", "swarm-wood-0", "swarm-rc-0"):
        print(f"== {pod} {day}", flush=True)
        subprocess.run(["kubectl", "--context", "rsarmy", "-n", "rsarmy", "exec", "-i", pod, "-c", "rcarmy", "--", "python3", "-", "--in-pod", f".tui/metrics/snap-{day}.jsonl"], input=src, text=True)
    sys.exit(0)
import json,collections
f=sys.argv[sys.argv.index("--in-pod")+1]
def cls(s):
    s=s or "?"
    if s.startswith("thinking"): return "idle"
    if s.startswith(("travel","walk")): return "move"
    if s.startswith(("bank","at the desk","trade","shop","withdraw","deposit")) or "desk" in s: return "supply"
    if s.startswith(("wait","hold","rest")): return "wait"
    return "work"
rows=collections.defaultdict(collections.Counter); first={}; last={}; prev={}
for l in open(f):
    if '"job"' not in l: continue
    try: d=json.loads(l)
    except Exception: continue
    if not d.get("online",True) or not d.get("job"): continue
    j=d["job"]; n=d["name"]; c=cls(d.get("state"))
    x=d.get("xp"); v=d["xp_total"] if isinstance(d.get("xp_total"),int) else (sum(x) if isinstance(x,list) else None)
    # no action queued but xp rose since the bot's last row: a combat shift (farm::shift_tick drives it, not the plan) is work
    # (a bot's rows from before the deploy carry the six-skill sum: don't compare it with xp_total, restart the series)
    tot=isinstance(d.get("xp_total"),int)
    if prev.get(n) is not None and prev[n][1]!=tot: first.pop((n,j),None); prev[n]=None
    if c=="idle" and v is not None and prev.get(n) is not None and v>prev[n][0]: c="work"
    if v is not None: prev[n]=(v,tot)
    rows[j][c]+=1
    if v is not None: first.setdefault((n,j),(d["t"],v)); last[(n,j)]=(d["t"],v)
per=collections.defaultdict(list)
for k in first:
    dt=last[k][0]-first[k][0]
    if dt>600: per[k[1]].append(((last[k][1]-first[k][1]),dt))
print(f"{'job':14}{'bots':>5}{'bot-h':>7}{'xp/bot-h':>10}{'work%':>7}{'idle%':>7}{'move%':>7}{'supply%':>8}{'wait%':>7}")
T=collections.Counter()
for j,c in sorted(rows.items(),key=lambda kv:-sum(kv[1].values())):
    n=sum(c.values()); T.update(c); xp=sum(a for a,_ in per[j]); h=sum(b for _,b in per[j])/3600
    print(f"{j:14}{len(per[j]):>5}{h:>7.0f}{(xp/h if h else 0):>10,.0f}"+"".join(f"{100*c[k]/n:>{w}.0f}" for k,w in (("work",7),("idle",7),("move",7),("supply",8),("wait",7))))
n=sum(T.values()); print("ALL".ljust(14)," ".join(f"{k} {100*T[k]/n:.0f}%" for k in ("work","idle","move","supply","wait")))
