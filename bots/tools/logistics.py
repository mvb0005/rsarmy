#!/usr/bin/env python3
"""Logistics SLO: hand-over and delivery outcomes per entry, from DURABLE sources (not the rotating pod logs).

  python3 bots/tools/logistics.py [--hours 24] [--json] [--pod swarm-0 ...]   # the report
  python3 bots/tools/logistics.py --legacy-logs                               # baseline from `kubectl logs --timestamps` (rotates; per deploy)

Sources:
  1. every pod's `.tui/handover-log.jsonl` (+ `.1`): one line per errand start/end, written by handover.rs `log_outcome` on the volume
     (ev: start | done | dropped_done | dropped_parked | cancelled | abandoned | refused | lost | retired; `why`; `secs`; `tag`).
  2. the steward ledger `handover-ledger.jsonl` on the ops-state PVC (steward.py `append_ledger`): `issued` (with `at`), `settled`, `expired`,
     `dropped` per entry tag. The record itself keeps only the last run's, so this is the only history of issue times.
  The issue time of an entry is its ledger `issued.at`, a talisman tag's embedded epoch (stw-tal-<kind>-<epoch>-n), else its first `start`.

Classes of one entry (tag): ok (a non-empty `done`, a settled ledger line, or a `dropped_done` with no empty giver) | refused (route safety:
correct, kept out of the SLO) | retired (the other side is retired: out of the SLO) | empty (the giver found nothing: "nothing to give"; NOT a
success) | abandoned (20 min without a trade) | lost (the load left without the receiver) | expired (the steward gave up) | cancelled (left the
control file) | stuck (no end yet and older than STUCK_S) | pending.
SLO: share of the entries not refused/retired that are ok within 15 min of issue.
"""
import argparse, json, re, subprocess, time
from collections import defaultdict
from datetime import datetime, timezone

K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]
PODS = ["swarm-0", "swarm-rc-0", "swarm-wood-0"]
STATE = "/home/ops/.local/state/rsarmy"
SLO_S = 15 * 60
STUCK_S = 15 * 60
EXCLUDED = ("refused", "retired")
TAL_EPOCH = re.compile(r"-tal-[a-z]+-(\d{9,10})-")


def read_pod_logs(pods):
    out = []
    for p in pods:
        r = subprocess.run(K + ["exec", p, "-c", "rcarmy", "--", "sh", "-c", "cat .tui/handover-log.jsonl.1 .tui/handover-log.jsonl 2>/dev/null"],
                           capture_output=True, text=True, timeout=60)
        for line in r.stdout.splitlines():
            try: x = json.loads(line)
            except ValueError: continue
            x["pod"] = p; out.append(x)
    return out


def read_ledger():
    r = subprocess.run(K + ["exec", "deploy/recorder", "--", "sh", "-c", f"cat {STATE}/handover-ledger.jsonl 2>/dev/null"], capture_output=True, text=True, timeout=60)
    out = []
    for line in r.stdout.splitlines():
        try: out.append(json.loads(line))
        except ValueError: pass
    return out


def tag_of(x):
    """the entry's tag: a hand-over key is `from>to:obj:n[:noted]#tag[:item]`; a ledger line has `tag`"""
    if x.get("tag"): return x["tag"].split(":")[0]
    k = x.get("key") or ""
    return k.split("#", 1)[1].split(":")[0] if "#" in k else k


def classify(events, ledger, now, slo_s=SLO_S, stuck_s=STUCK_S):
    """events: pod outcome lines of ONE entry; ledger: its steward lines -> {class, issued, ended, latency, within}"""
    issued = next((l["at"] for l in ledger if l.get("ev") == "issued" and l.get("at")), None)
    if issued is None:
        for e in events:
            m = TAL_EPOCH.search(e.get("tag") or "")
            if m: issued = int(m.group(1)); break
    starts = [e["t"] for e in events if e["ev"] == "start"]
    if issued is None and starts: issued = min(starts)
    real_done = [e for e in events if e["ev"] == "done" and not (e.get("why") or "").startswith("nothing to give")]
    empty = [e for e in events if e["ev"] == "done" and (e.get("why") or "").startswith("nothing to give")]
    dropped_ok = [e for e in events if e["ev"] == "dropped_done"]
    settled = [l for l in ledger if l.get("ev") == "settled"]
    ended, cls = None, None
    if real_done: cls, ended = "ok", min(e["t"] for e in real_done)
    elif settled: cls, ended = "ok", settled[0]["t"]
    elif empty: cls, ended = "empty", min(e["t"] for e in empty)
    elif dropped_ok: cls, ended = "ok", min(e["t"] for e in dropped_ok)
    else:
        for c, evn in (("refused", "refused"), ("retired", "retired"), ("lost", "lost"), ("abandoned", "abandoned"), ("cancelled", "cancelled"), ("cancelled", "dropped_parked")):
            hit = [e for e in events if e["ev"] == evn]
            if hit: cls, ended = c, max(e["t"] for e in hit); break
        gone = [l for l in ledger if l.get("ev") in ("expired", "dropped")]
        if cls is None and gone: cls, ended = "expired", max(l["t"] for l in gone)
    if cls is None:
        cls = "stuck" if issued is not None and now - issued > stuck_s else "pending"
    lat = (ended - issued) if (cls == "ok" and ended and issued) else None
    return {"class": cls, "issued": issued, "ended": ended, "latency": lat, "within": lat is not None and lat <= slo_s}


def build(pod_events, ledger, now, hours=24):
    """-> {tag: result}, over the entries issued or ended within `hours`"""
    ev, led = defaultdict(list), defaultdict(list)
    for e in pod_events:
        t = tag_of(e)
        if t: ev[t].append(e)
    for l in ledger:
        if l.get("tag"): led[l["tag"]].append(l)
    out = {}
    for t in set(ev) | set(led):
        r = classify(ev.get(t, []), led.get(t, []), now)
        ref = r["issued"] or r["ended"] or 0
        if now - ref > hours * 3600: continue
        first = (ev.get(t) or led.get(t))[0]
        r["entry"] = f'{first.get("from")} -> {first.get("to")} {first.get("obj", first.get("item"))} x{first.get("n")}'
        out[t] = r
    return out


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(len(v) * p))] if v else None


def summarize(res):
    by = defaultdict(int)
    for r in res.values(): by[r["class"]] += 1
    counted = [r for r in res.values() if r["class"] not in EXCLUDED and r["class"] != "pending"]
    ok = [r for r in counted if r["class"] == "ok"]
    lats = [r["latency"] for r in ok if r["latency"] is not None]
    return {"entries": len(res), "classes": dict(by), "counted": len(counted), "ok": len(ok),
            "success_rate": round(len(ok) / len(counted), 3) if counted else None,
            "within_15min": round(sum(1 for r in counted if r["within"]) / len(counted), 3) if counted else None,
            "latency_p50_s": pct(lats, 0.5), "latency_p90_s": pct(lats, 0.9)}


# ---------------------------------------------------------------- the baseline from the rotating pod logs (per deploy; --legacy-logs)
LINE = re.compile(r"^(\S+Z) \[rcarmy\] ([^:]+): (HANDOVER|DELIVER) (.*)$")
HO = re.compile(r"^(.+?) → (.+?) (\d+) x(\d+)(?: at [a-z ]+)?: (.*)$")


def parse_legacy(lines, pod):
    """log lines (--timestamps) -> outcome events shaped like the jsonl ones (no tags: the key is from>to:obj:n)"""
    out = []
    for ln in lines:
        m = LINE.match(ln)
        if not m or m.group(3) != "HANDOVER": continue
        ts = int(datetime.strptime(m.group(1)[:19], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc).timestamp())
        h = HO.match(m.group(4))
        if not h: continue
        frm, to, obj, n, rest = h.groups()
        ev = None
        if rest.endswith(" starts"): ev = "start"
        elif rest.startswith("done, "): ev = "done"
        elif rest.startswith("dropped (the other side finished"): ev = "dropped_done"
        elif rest.startswith("dropped (the other side parked"): ev = "dropped_parked"
        elif rest.startswith("abandoned"): ev = "abandoned"
        elif rest.startswith("REFUSED"): ev = "refused"
        elif rest.startswith("LOST"): ev = "lost"
        elif rest.startswith("cancelled"): ev = "cancelled"
        elif rest.startswith("skipped"): ev = "retired"
        if ev: out.append({"t": ts, "ev": ev, "who": m.group(2), "from": frm, "to": to, "obj": int(obj), "n": int(n), "why": rest[6:] if ev == "done" else "", "pod": pod})
    return out


def legacy_attempts(events):
    """group by (from,to,obj,n); a gap of > 25 min opens a new attempt -> pseudo-tag events"""
    by = defaultdict(list)
    for e in sorted(events, key=lambda e: e["t"]): by[(e["from"], e["to"], e["obj"], e["n"])].append(e)
    out, i = [], 0
    for es in by.values():
        cur, last = None, None
        for e in es:
            if cur is None or e["t"] - last > 25 * 60:
                i += 1; cur = f"L{i}"
            out.append({**e, "tag": cur}); last = e["t"]
    return out


def show(res, s, title):
    print(f"== {title}")
    print(f"  entries {s['entries']}, counted {s['counted']} (refused/retired/pending left out), ok {s['ok']}  success {s['success_rate']}  "
          f"within 15 min {s['within_15min']}  latency p50 {s['latency_p50_s']}s p90 {s['latency_p90_s']}s")
    print("  classes: " + ", ".join(f"{c} {n}" for c, n in sorted(s["classes"].items(), key=lambda x: -x[1])))
    bad = defaultdict(lambda: defaultdict(int))
    for r in res.values():
        if r["class"] not in ("ok", "pending", "refused", "retired"): bad[r["entry"]][r["class"]] += 1
    for ent, cs in sorted(bad.items(), key=lambda x: -sum(x[1].values()))[:12]:
        print(f"    {sum(cs.values()):3d}  {ent}  {dict(cs)}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--hours", type=float, default=24)
    ap.add_argument("--pod", action="append")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--legacy-logs", action="store_true", help="baseline from the pods' current logs (rotating; start..end per errand, no issue time)")
    a = ap.parse_args()
    pods = a.pod or PODS
    now = int(time.time())
    if a.legacy_logs:
        ev = []
        for p in pods:
            r = subprocess.run(K + ["logs", p, "-c", "rcarmy", "--timestamps"], capture_output=True, text=True, timeout=180)
            ev += parse_legacy([l for l in r.stdout.splitlines() if "HANDOVER" in l], p)
        res = build(legacy_attempts(ev), [], now, hours=10**6)
        s = summarize(res)
        if a.json: print(json.dumps(s))
        else: show(res, s, "legacy log baseline (errand start -> end, not issue -> done)")
        return
    ev, led = read_pod_logs(pods), read_ledger()
    res = build(ev, led, now, a.hours)
    s = summarize(res)
    if a.json: print(json.dumps({"summary": s, "entries": res}, indent=1)); return
    show(res, s, f"last {a.hours:g} h: {len(ev)} pod events, {len(led)} ledger lines")
    for t, r in [(t, r) for t, r in res.items() if r["class"] == "stuck"][:10]: print(f"    stuck: {r['entry']}  [{t}]")


if __name__ == "__main__":
    main()
