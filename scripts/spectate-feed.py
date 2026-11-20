#!/usr/bin/env python3
"""Push the bot-army summary to the engine's /spectate dashboard.

The engine runs in the cluster and can't read the host's .tui files, so this host-side loop condenses
.tui/rcarmy.json (written by rcarmy every few seconds) and POSTs it to the world's web port
(POST /spectate/army). The page reads it back with GET /spectate/army; when the feed stops, the page shows its age.

  scripts/spectate-feed.py start | stop | status     # background loop (pid in .tui/spectate-feed.pid)
  scripts/spectate-feed.py run [--interval 5]        # foreground loop
  scripts/spectate-feed.py once [--print]            # one push (or print the payload)

Env: SPECTATE_FEED_URL (default http://127.0.0.1:8888/spectate/army).
"""
import json
import os
import signal
import subprocess
import sys
import time
import urllib.request
from collections import Counter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TUI = os.path.join(ROOT, ".tui")
STATUS = os.path.join(TUI, "rcarmy.json")
PID = os.path.join(TUI, "spectate-feed.pid")
LOG = os.path.join(TUI, "spectate-feed.log")
URL = os.environ.get("SPECTATE_FEED_URL", "http://127.0.0.1:8888/spectate/army")
# the bots' live web-walk trips (swarm::travel::paint writes .tui/webwalk-paths-<pid>.json every 2 s per process):
# merged and POSTed to spectate-web's own /paths store, not the engine (painting never needs a world restart)
PATHS_URL = os.environ.get("SPECTATE_PATHS_URL", "http://127.0.0.1:8899/paths")

FLEET_SKILLS = ["wc", "fish", "mine", "cook", "thieve", "smith"]


def pick(d, *keys):
    return {k: d[k] for k in keys if isinstance(d, dict) and k in d}


def summarize(d):
    main = d.get("main") or {}
    fleet = d.get("fleet") or {}
    trades = main.get("trades") or {}
    bots = {}
    for b in d.get("bots") or []:
        bots[b["name"]] = {
            "group": "rc",
            "job": b.get("job"),
            "state": b.get("state"),
            "where": b.get("region"),
            "online": b.get("online"),
            "paused": b.get("paused"),
            "fails": b.get("fails"),
            "error": b.get("last_error") or "",
        }
    for b in fleet.get("bots") or []:
        bots[b["name"]] = {
            "group": "fleet",
            "job": b.get("job"),
            "state": b.get("state"),
            "where": b.get("site"),
            "online": b.get("online"),
            "fails": b.get("fails"),
            "error": b.get("last_error") or "",
            "skills": dict(zip(FLEET_SKILLS, b.get("levels") or [])),
        }
    # the unified status record (rcarmy.json roster, every job): what the bot is doing, for how long, and what it last saw
    for r in d.get("roster") or []:
        b = bots.setdefault(r["name"], {"group": "fleet" if r.get("site") else "rc", "job": r.get("job")})
        b.update({"task": r.get("task") or "", "site": r.get("site") or "", "state": r.get("state"),
                  "for_s": r.get("for_s"), "hp": r.get("hp"), "main_if": r.get("main_if"),
                  "msgs": r.get("last_msgs") or [], "online": r.get("online"), "fails": r.get("fails"),
                  "error": r.get("last_error") or b.get("error") or ""})
    # triage (bots/tools/triage.py, cached TRIAGE_EVERY s): the ranked incident clusters, and each bot's worst one
    tri = triage()
    for c in tri.get("clusters") or []:
        for n in c["bots"]:
            if n in bots and "incident" not in bots[n]:
                bots[n]["incident"] = {"rank": c["rank"], "class": c["class"], "sev": c["sev"]}
    ess = d.get("ess_flow") or {}
    return {
        "triage": tri,
        "updated": d.get("updated"),
        "started": d.get("started"),
        "rc": {
            **pick(main, "name", "level", "runes", "xp", "xp_gained", "crafts", "ess_crafted", "craft_latency_ms",
                   "xph_5m", "xph_10m", "xph_60m", "xph_total", "xp_per_min_30"),
            "trade_avg": trades.get("avg50"),
            "streak": trades.get("streak"), "best_streak": trades.get("best_streak"),
            "ideal_cycle": trades.get("ideal_cycle"),
            "queue": len((d.get("trade") or {}).get("queue") or []),
        },
        "ess": {"mined_total": ess.get("mined_total"), "used_total": ess.get("used_total")},
        "mining": pick(d.get("mining") or {}, "accounts", "total_xp", "gained", "xph_10m", "xph_60m"),
        "duel": pick(d.get("duel") or {}, "mode", "duels", "kills", "kills_10m", "talismans", "xph_fleet_10m",
                     "xp_per_min_30"),
        "farm": d.get("farm"),
        "body": pick(d.get("body") or {}, "phase", "collector", "staged", "collector_notes"),
        "fleet": {
            **pick(fleet, "members", "online", "jobs", "sites", "deaths", "gather_xp_total", "doric_done"),
            "fish_desk": pick(fleet.get("fish_desk") or {}, "cooks", "fish_in", "line", "loads_turned_away"),
            "qm_stock": (fleet.get("qm") or {}).get("stock"),
        },
        "rc_jobs": dict(Counter(b.get("job") for b in d.get("bots") or [])),
        "rand_events": len(d.get("rand_events") or []),
        "events": (d.get("events") or [])[-20:],
        "bots": bots,
    }


TRIAGE_EVERY = 60
_triage = {"at": 0, "data": {}}
def triage():
    """triage.py --json, at most every TRIAGE_EVERY s (it reads the metrics db: a few seconds)."""
    if time.time() - _triage["at"] < TRIAGE_EVERY:
        return _triage["data"]
    _triage["at"] = time.time()
    try:
        out = subprocess.run([sys.executable, os.path.join(ROOT, "bots", "tools", "triage.py"), "--json", "--since", "30", "--top", "10"],
                             capture_output=True, text=True, timeout=60).stdout
        _triage["data"] = json.loads(out) if out.startswith("{") else {"down": out.strip()[:200]}
        tui_card(_triage["data"])
        # for the Bot controller (bots/crates/swarm/src/kube_bots.rs): each bot's incident goes into its status
        tmp = os.path.join(TUI, "triage.json.tmp")
        with open(tmp, "w") as f: json.dump(_triage["data"], f)
        os.replace(tmp, os.path.join(TUI, "triage.json"))
    except Exception as e:
        _triage["data"] = {"error": str(e)[:200]}
    return _triage["data"]


def tui_card(t):
    """The status TUI's live triage card (scripts/show card triage-live), refreshed with each triage run."""
    if t.get("down") or t.get("error"):
        md = f"## Triage (live)\n**{t.get('down') or t.get('error')}**\n"
    else:
        rows = [f"{c['rank']}. **[{c['class']}]** {c['job']} @ {c['place'] or '-'}: {len(c['bots'])} bots"
                + (f" (+{', '.join(c['also'])})" if c['also'] else "") + f"\n   {c['detail'][:90]}" for c in (t.get("clusters") or [])[:6]]
        md = f"## Triage (live, last {t.get('since_min')} min)\n" + ("\n".join(rows) or "no incidents") + \
             f"\n\n_{time.strftime('%H:%M:%S')} · bots/tools/triage.py --brief 3 for details_\n"
    try:
        subprocess.run([os.path.join(ROOT, "scripts", "show"), "card", "triage-live"], input=md, text=True, timeout=10,
                       capture_output=True)
    except Exception:
        pass


def merged_status():
    """This pod's status, merged with the other army pods' (the control file's "feed_sources": URLs of their
    GET /status, e.g. http://swarm-rc-status:9300/status). Bot lists are combined; the crafter's sections (main, trade,
    mining, ess_flow, body) come from the pod that runs the crafter."""
    with open(STATUS) as f:
        d = json.load(f)
    try:
        sources = json.load(open(os.path.join(TUI, "rcarmy-control.json"))).get("feed_sources") or []
    except (OSError, ValueError):
        sources = []
    for url in sources:
        try:
            with urllib.request.urlopen(url, timeout=3) as r:
                o = json.load(r)
        except Exception:
            continue
        for k in ("bots", "roster", "events", "rand_events"):
            d[k] = (d.get(k) or []) + (o.get(k) or [])
        crafter_here = any(b.get("job") == "Crafter" and b.get("online") for b in d.get("bots") or [] if b not in (o.get("bots") or []))
        crafter_there = any(b.get("job") == "Crafter" and b.get("online") for b in o.get("bots") or [])
        if crafter_there and not crafter_here:
            for k in ("main", "trade", "mining", "ess_flow", "body"):
                if o.get(k) is not None: d[k] = o[k]
        d["updated"] = min(d.get("updated") or 0, o.get("updated") or 0) or d.get("updated")
    return d


def push_once(print_only=False):
    payload = summarize(merged_status())
    body = json.dumps(payload, separators=(",", ":")).encode()
    if print_only:
        print(json.dumps(payload, indent=1)[:4000])
        print(f"... {len(body)} bytes", file=sys.stderr)
        return
    req = urllib.request.Request(URL, data=body, method="POST", headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=5) as r:
        if r.status != 204:
            raise RuntimeError(f"HTTP {r.status}")


def push_paths(print_only=False):
    # the webwalk service pushes every army's trips itself once the army uses it ("webwalk" in the control file):
    # pushing ours too would overwrite the merged map with one pod's trips
    try:
        if not print_only and json.load(open(os.path.join(TUI, "rcarmy-control.json"))).get("webwalk"):
            return
    except (OSError, ValueError):
        pass
    import glob
    paths, bots, now = {}, [], time.time()
    for fn in glob.glob(os.path.join(TUI, "webwalk-paths-*.json")):
        try:
            if now - os.path.getmtime(fn) > 15:
                continue  # a process that stopped
            d = json.load(open(fn))
        except (OSError, ValueError):
            continue
        paths.update(d.get("paths") or {})
        bots += d.get("bots") or []
    body = json.dumps({"updated": int(now * 1000), "paths": paths, "bots": bots}, separators=(",", ":")).encode()
    if print_only:
        print(f"paths: {len(bots)} bots on {len(paths)} trips, {len(body)} bytes")
        return
    req = urllib.request.Request(PATHS_URL, data=body, method="POST", headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=5) as r:
        if r.status != 204:
            raise RuntimeError(f"HTTP {r.status}")


def run(interval):
    # PID 1 in a container has no default SIGTERM action: without this the kubelet waited the full 60 s grace and
    # SIGKILLed the feed, which held up the rcarmy restart past the server's no-response logout (2026-11-19)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    last_err = None
    last_paths_err = None
    while True:
        try:
            push_paths()
            last_paths_err = None
        except Exception as e:  # spectate-web rolling: keep going, say it once
            msg = f"paths: {type(e).__name__}: {e}"
            if msg != last_paths_err:
                print(f"{time.strftime('%H:%M:%S')} push failed: {msg}", flush=True)
            last_paths_err = msg
        try:
            push_once()
            if last_err:
                print(f"{time.strftime('%H:%M:%S')} recovered", flush=True)
            last_err = None
        except Exception as e:  # world restarting, rcarmy mid-write: keep going
            msg = f"{type(e).__name__}: {e}"
            if msg != last_err:
                print(f"{time.strftime('%H:%M:%S')} push failed: {msg}", flush=True)
            last_err = msg
        time.sleep(interval)


def running_pid():
    try:
        pid = int(open(PID).read())
        os.kill(pid, 0)
        return pid
    except (OSError, ValueError):
        return None


def main():
    args = sys.argv[1:] or ["status"]
    cmd = args[0]
    interval = float(args[args.index("--interval") + 1]) if "--interval" in args else 5.0
    if cmd == "once":
        push_once(print_only="--print" in args)
        push_paths(print_only="--print" in args)
    elif cmd == "run":
        run(interval)
    elif cmd == "start":
        if running_pid():
            print(f"already running (pid {running_pid()})")
            return
        with open(LOG, "a") as log:
            p = subprocess.Popen([sys.executable, os.path.abspath(__file__), "run", "--interval", str(interval)],
                                 stdout=log, stderr=log, start_new_session=True)
        open(PID, "w").write(str(p.pid))
        print(f"started (pid {p.pid}) -> {URL}, log {LOG}")
    elif cmd == "stop":
        pid = running_pid()
        if pid:
            os.kill(pid, signal.SIGTERM)
            print(f"stopped {pid}")
        else:
            print("not running")
    elif cmd == "status":
        pid = running_pid()
        print(f"running (pid {pid})" if pid else "not running")
    else:
        print(__doc__)
        sys.exit(2)


if __name__ == "__main__":
    main()
