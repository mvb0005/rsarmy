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
    ess = d.get("ess_flow") or {}
    return {
        "updated": d.get("updated"),
        "started": d.get("started"),
        "rc": {
            **pick(main, "name", "level", "runes", "xp", "xp_gained", "crafts", "ess_crafted", "craft_latency_ms",
                   "xph_5m", "xph_10m", "xph_60m", "xph_total", "xp_per_min_30"),
            "trade_avg": trades.get("avg50"),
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


def push_once(print_only=False):
    with open(STATUS) as f:
        payload = summarize(json.load(f))
    body = json.dumps(payload, separators=(",", ":")).encode()
    if print_only:
        print(json.dumps(payload, indent=1)[:4000])
        print(f"... {len(body)} bytes", file=sys.stderr)
        return
    req = urllib.request.Request(URL, data=body, method="POST", headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=5) as r:
        if r.status != 204:
            raise RuntimeError(f"HTTP {r.status}")


def run(interval):
    last_err = None
    while True:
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
