#!/usr/bin/env python3
"""Per-desk trade performance from `.tui/desk-trades.jsonl` (one line per desk trade attempt, written by each swarm pod).

    bots/tools/desk-stats.py [--json] [--file PATH] [--now UNIX_S]

Runs itself in every swarm pod (podrun), so each pod reports its own desks. Per desk, over 1 h and 24 h windows:
trades/h, items/h, ok %, failures by outcome, median and p90 total ticks, the slowest phase by median
(answer/open/confirm/done), median queue; the current operator (the latest record's) and the same figures per operator.

Record: {"t": unix_s, "desk", "operator", "partner", "outcome": ok|timeout|watchdog|partner_gone|declined|other,
         "items": int, "ticks": {"answer","open","confirm","done","total": int|null}, "queue": int|null, "reason": str}
`--json` prints one document: {"pod", "now", "windows": {"1h": 3600, "24h": 86400}, "desks": {desk: {...}}}.
"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import podrun
podrun.dispatch(__file__)

import argparse, json, math, socket, time

FILE = podrun.state_root() / ".tui" / "desk-trades.jsonl"
WINDOWS = {"1h": 3600, "24h": 86400}
PHASES = ("answer", "open", "confirm", "done")


def median(xs):
    xs = sorted(xs)
    if not xs: return None
    n = len(xs); m = xs[n // 2] if n % 2 else (xs[n // 2 - 1] + xs[n // 2]) / 2
    return int(m) if m == int(m) else round(m, 1)


def p90(xs):
    xs = sorted(xs)
    return xs[max(0, math.ceil(0.9 * len(xs)) - 1)] if xs else None


def stats(recs, secs):
    """figures for the records inside one window of `secs` seconds"""
    n = len(recs); hours = secs / 3600
    ok = sum(1 for r in recs if r.get("outcome") == "ok")
    fails = {}
    for r in recs:
        if r.get("outcome") != "ok": fails[r.get("outcome") or "other"] = fails.get(r.get("outcome") or "other", 0) + 1
    tot = [r["ticks"]["total"] for r in recs if isinstance(r.get("ticks"), dict) and isinstance(r["ticks"].get("total"), (int, float))]
    med = {}
    for ph in PHASES:
        v = [r["ticks"][ph] for r in recs if isinstance(r.get("ticks"), dict) and isinstance(r["ticks"].get(ph), (int, float))]
        if v: med[ph] = median(v)
    q = [r["queue"] for r in recs if isinstance(r.get("queue"), (int, float))]
    return {"n": n, "trades_per_h": round(n / hours, 1), "items_per_h": round(sum(r.get("items") or 0 for r in recs) / hours, 1),
            "ok_pct": round(100 * ok / n, 1) if n else None, "failures": dict(sorted(fails.items(), key=lambda kv: -kv[1])),
            "total_median": median(tot), "total_p90": p90(tot), "phase_median": med,
            "slowest_phase": max(med, key=lambda k: med[k]) if med else None, "queue_median": median(q)}


def windows(recs, now):
    return {w: stats([r for r in recs if now - secs <= r["t"] <= now + 60], secs) for w, secs in WINDOWS.items()}


def compute(records, now):
    recs = [r for r in records if isinstance(r, dict) and isinstance(r.get("t"), (int, float)) and r.get("desk") and r["t"] >= now - 86400]
    by = {}
    for r in sorted(recs, key=lambda r: r["t"]): by.setdefault(r["desk"], []).append(r)
    out = {}
    for desk, rs in sorted(by.items()):
        ops = {}
        for r in rs: ops.setdefault(r.get("operator") or "?", []).append(r)
        out[desk] = {"operator": rs[-1].get("operator") or "?", "last_t": rs[-1]["t"], **windows(rs, now),
                     "operators": {o: {"last_t": x[-1]["t"], **windows(x, now)} for o, x in sorted(ops.items())}}
    return out


def load(path):
    out = []
    try:
        for line in open(path, errors="replace"):
            try: out.append(json.loads(line))
            except ValueError: pass
    except OSError: pass
    return out


def line(w):
    """one window as a human line: `212 trades · 99.1% ok · median 7t (confirm slowest) · queue 3`"""
    if not w or not w["n"]: return "no trades"
    s = f"{w['n']} trades · {w['ok_pct']:g}% ok"
    if w["total_median"] is not None: s += f" · median {w['total_median']:g}t p90 {w['total_p90']:g}t" + (f" ({w['slowest_phase']} slowest)" if w["slowest_phase"] else "")
    if w["queue_median"] is not None: s += f" · queue {w['queue_median']:g}"
    return s


def table(doc):
    rows = [f"pod {doc['pod']}"]
    for desk, d in doc["desks"].items():
        rows.append(f"  {desk}  operator {d['operator']}")
        for w in WINDOWS:
            x = d[w]
            rows.append(f"    {w:>3}: {line(x)} · {x['trades_per_h']:g}/h · {x['items_per_h']:g} items/h" + (f" · fails {x['failures']}" if x["failures"] else ""))
        for o, od in d["operators"].items():
            if len(d["operators"]) > 1: rows.append(f"      {o}: 1h {line(od['1h'])} | 24h {line(od['24h'])}")
    if not doc["desks"]: rows.append("  no desk trades in the last 24 h")
    return "\n".join(rows)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--json", action="store_true"); ap.add_argument("--file", default=str(FILE)); ap.add_argument("--now", type=float)
    a = ap.parse_args()
    now = a.now if a.now is not None else time.time()
    doc = {"pod": _os.environ.get("HOSTNAME") or socket.gethostname(), "now": int(now), "windows": WINDOWS, "desks": compute(load(a.file), now)}
    print(json.dumps(doc) if a.json else table(doc))


if __name__ == "__main__":
    main()
