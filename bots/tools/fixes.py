#!/usr/bin/env python3
"""The fix ledger for every job: ship, record what should change, and let the watchdog check it live.

    bots/tools/fixes.py add --scope SCOPE --sha SHA --class CLASS --expect "TEXT" [--by NAME] [--at X,Z[,R]] [--match REGEX]
    bots/tools/fixes.py check [--grace MIN] [--all]
    bots/tools/fixes.py close SHA --verdict confirmed|regressed|superseded [--note TEXT]

SCOPE is `quest:<id>`, `job:<Job>` (e.g. job:Buyer, job:Fisher) or `bot:<Name>`. CLASS is a triage class
(bots/tools/triage.py CLASSES: path, reach, relog-loop, recover-help, trade-watchdog, …), or for a quest scope also a
quest-stuck class (path, stage-cap, loop, bank-missing, reach/op, …); `new` = a new feature or a diagnostic line.
`--match REGEX` narrows it further: only an incident whose line (or STUCK report) matches counts against the fix, so a
desk fix isn't REGRESSED by another desk's failure of the same class (439f957 / 769d1b4 by qm_iron, audit 2026-11-28 F11).

A fix is assumed to work when it ships. `check` gives each open fix a verdict from what happened since it shipped
(plus `--grace`, default 10 min, for the reload):
  REGRESSED  an incident of that class in that scope after the later of (live + grace) and the pod's last reload
             (+ 3 min): `regressed-since-reload: N`; the debug brief follows the line. `lifetime N` counts every
             incident since live, for information only: those before the reload came from an older binary.
  CONFIRMED  quest scope: a "<quest> COMPLETE", job/bot scope: ≥ 60 min of activity in scope, in a clean window
             (since live when nothing ever hit, else since the reload)
  PENDING    not enough evidence yet;  STALE  still PENDING after 24 h
  NOT-LIVE   no restart ("army up … sha X") whose sha contains the commit (ancestry from the git graph podrun streams
             in), or the latest restart runs a sha without it
Ledger: .tui/fixes.jsonl (append-only; `close` appends a verdict line).
"""

# runs itself in every swarm pod on that pod's state, streaming this checkout's tools (podrun.py; $SWARM picks one pod)
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import podrun
podrun.dispatch(__file__)

import argparse, os, importlib.util, json, re, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("triage", HERE / "triage.py")
T = importlib.util.module_from_spec(spec); spec.loader.exec_module(T)
LEDGER = T.TUI / "fixes.jsonl"
STUCK = T.TUI / "quest-stuck.jsonl"

QCLASSES = [
    ("path", r"no path|no safe path|webwalk|leg \("),
    ("stage-cap", r"^stage Some\(\d+\) for \d+ min"),
    ("coins", r"coins|fare"),
    ("bank-missing", r"the bank has no"),
    ("reach/op", r"op\d (npc|loc)|take \d+|use \d+ on|walk to .* timed out"),
    ("loop", r"^loop:|livelock"),
    ("dialogue", r"dialogue|choice"),
    ("pack/shop", r"inventory space|out of stock"),
]
def qklass(why):
    for k, p in QCLASSES:
        if re.search(p, why): return k
    return "other"

def matches(e, text):
    """Does an incident's text count against fix `e`? Always, unless the fix has a `match` regex the text misses."""
    rx = e.get("match")
    return not rx or re.search(rx, text or "") is not None

def entries():
    fixes, closed = {}, {}
    if LEDGER.exists():
        for l in open(LEDGER):
            try: e = json.loads(l)
            except ValueError: continue
            (closed if "verdict" in e else fixes)[e["sha"]] = e
    return fixes, closed

def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("add")
    for f in ("--scope", "--sha", "--class", "--expect"): p.add_argument(f, required=True)
    p.add_argument("--by", default="")
    p.add_argument("--at", default="", help="X,Z[,R]: also REGRESSED by any severity ≥ 2 incident of a bot within R (16) "
                   "tiles of X,Z, whatever its job or class (pockets, doors, spots: the Waterfall chalice room fix was filed "
                   "as quest:waterfall recover-help while its regression showed as Duelist relog-loop and reach, 2026-11-19)")
    p.add_argument("--match", default="", help="REGEX (Python re, searched): only an incident whose line (or STUCK report) "
                   "matches counts against this fix; the scope x class (x --at) filter still applies")
    p = sub.add_parser("check"); p.add_argument("--time", action="store_true", help="per-stage timings on stderr"); p.add_argument("--grace", type=float, default=10); p.add_argument("--all", action="store_true")
    p = sub.add_parser("close"); p.add_argument("sha"); p.add_argument("--verdict", required=True, choices=["confirmed", "regressed", "superseded"]); p.add_argument("--note", default="")
    a = ap.parse_args()

    if a.cmd == "add":
        if not re.match(r"^(quest|job|bot):\S+", a.scope): sys.exit("--scope must be quest:<id>, job:<Job> or bot:<Name>")
        cls = getattr(a, "class")
        known = [k for k, _, _ in T.CLASSES] + [k for k, _ in QCLASSES] + ["new", "other"]
        if cls not in known: sys.exit(f"--class must be one of {sorted(set(known))}")
        e = {"t": int(time.time()), "scope": a.scope, "sha": a.sha, "class": cls, "expect": a.expect, "by": a.by}
        if a.match:
            try: re.compile(a.match)
            except re.error as x: sys.exit(f"--match is not a valid regex: {x}")
            e["match"] = a.match
        if a.at:
            xs = [int(v) for v in a.at.split(",")]
            e["at"] = [xs[0], xs[1], xs[2] if len(xs) > 2 else 16]
        with open(LEDGER, "a") as f: f.write(json.dumps(e) + "\n")
        print("recorded:", json.dumps(e)); return
    if a.cmd == "close":
        with open(LEDGER, "a") as f: f.write(json.dumps({"t": int(time.time()), "sha": a.sha, "verdict": a.verdict, "note": a.note}) + "\n")
        print("closed", a.sha, a.verdict); return

    fixes, closed = entries()
    todo = [e for s, e in fixes.items() if a.all or s not in closed]
    if not todo: print("no open fixes"); return
    stucks = []
    if STUCK.exists():
        for l in open(STUCK, errors="ignore"):
            try: stucks.append(json.loads(l))
            except ValueError: pass
    _t0 = time.time()
    def tm(label):
        if a.time: print(f"  [time] {label}: {time.time() - _t0:.1f} s", file=sys.stderr, flush=True)
    db = T.load_db(); now = time.time(); tm("load_db")
    def latest(db, cols, t0=0):
        # each bot's newest snapshot at/after t0: one snap_n index seek per name (GROUP BY name HAVING t = max(t) walked
        # every row of the 1.7 GB table, minutes per call)
        for (n,) in db.execute("SELECT DISTINCT name FROM snap").fetchall():
            r = db.execute(f"SELECT {cols} FROM snap WHERE name = ? AND t >= ? ORDER BY t DESC LIMIT 1", (n, t0)).fetchone()
            if r: yield (n, *r)
    # every fix re-scanned and re-regexed the same events (100 fixes x days of events: over 240 s on swarm-0): parse each
    # message once, index the events by the bot they belong to (t-sorted), and let each fix bisect only its own bots'
    # lists from its window start. The index is rebuilt (rarely) when a fix's window starts before it.
    import bisect, functools
    def who_of(msg, bot):
        who = T.who_body(msg, bot)[0]
        d = T.DESK.search(msg)
        return d.group(2) if d else who
    @functools.lru_cache(maxsize=None)
    def klass_of(msg):  # lazy: only the rows a fix's own bots show up in are classified
        return T.klass(T.who_body(msg)[1])
    _idx = {"floor": None, "by": {}, "k": {}}
    def by_who(t0):
        if _idx["floor"] is None or t0 < _idx["floor"]:
            floor = min(now - 4 * 86400, t0 - 86400) if _idx["floor"] is not None else min(now - 4 * 86400, t0)
            by = {}
            for t, bot, msg in db.execute("SELECT t, bot, msg FROM events WHERE t >= ? ORDER BY t", (floor,)):
                ts, rows = by.setdefault(who_of(msg, bot), ([], []))
                ts.append(t); rows.append(msg)
            _idx["floor"], _idx["by"], _idx["k"] = floor, by, {}
        return _idx["by"]
    def by_class(w):
        """{class: ([t], [msg])} of one bot's events (classified once, on first use)."""
        kk = _idx["k"].get(w)
        if kk is None:
            kk = _idx["k"][w] = {}
            ts, rows = _idx["by"][w]
            for t, msg in zip(ts, rows):
                k = klass_of(msg)
                if k:
                    e = kk.get(k)
                    if e is None: e = kk[k] = ([], [])
                    e[0].append(t); e[1].append(msg)
        return kk
    def hits_of(whos, t0, want, e=None):
        """[(t, class, msg300)] at/after t0 of the bots in `whos`, for the classes `want(k)` accepts (and, given a fix,
        only the lines its `match` regex finds)."""
        by = by_who(t0); out = []
        for w in whos:
            if w in by:
                for k, (ts, ms) in by_class(w).items():
                    if want(k):
                        i = bisect.bisect_left(ts, t0)
                        out.extend((ts[j], k, ms[j][:300]) for j in range(i, len(ts)) if e is None or matches(e, ms[j]))
        return out
    def last_event(whos, t0):
        by = by_who(t0)
        return max((by[w][0][-1] for w in whos if w in by), default=0)
    _done, _rl = {}, {}
    def quest_done(what, t0):
        if "rows" not in _done:
            _done["rows"] = db.execute("SELECT t, msg FROM events WHERE msg GLOB '*: QUEST * COMPLETE*'").fetchall()
        needle = f": QUEST {what} COMPLETE"
        return [t for t, m in _done["rows"] if t >= t0 and needle in m]
    jobs = dict(latest(db, "job")); tm("jobs")
    rl_t, rl_sha = T.last_reload(db, now); tm("last_reload")
    print(f"pod clock {int(now)}; last reload at {rl_t} ({T.ago(now, rl_t)}, sha {(rl_sha or '?')[:12]})" if rl_t
          else f"pod clock {int(now)}; no reload in 3 days")
    def commit_time(sha, fallback):
        # the commit's own time, from the commit graph podrun streams in (the pods have no git: every entry filed
        # after the deploy that shipped it fell back to its ledger time and read NOT-LIVE until the next deploy,
        # eb1b073 / c7527e4, 2026-11-22)
        full = podrun.resolve(sha)
        return podrun.commits()[full][0] if full else fallback
    for e in sorted(todo, key=lambda e: e["t"]):
        kind, _, what = e["scope"].partition(":")
        c_t = min(commit_time(e["sha"], e["t"]), e["t"])
        # live from the first restart whose binary contains the commit ("army up … sha <running>", ancestry from the
        # graph); a restart of an unknown sha counts when it came after the commit time
        live, missing = None, None
        if "all" not in _rl: _rl["all"] = T.reloads(db, 0)
        for t, sha in (r for r in _rl["all"] if r[0] >= c_t - 60):
            has = podrun.contains(sha, e["sha"]) if sha else None
            if has or (has is None and t >= c_t): live = t; break
        # the pod runs a sha without it now (a deploy from another branch): not live, whatever came before
        if rl_sha and podrun.contains(rl_sha, e["sha"]) is False: live, missing = None, rl_sha
        since = (live or now) + a.grace * 60
        # incidents before the pod's last reload were made by an older binary: they count in the lifetime total
        # only; the verdict and the brief use those after it (the watchdog briefed 5 stale incidents, 2026-11-22)
        recent0 = max(since, (rl_t or 0) + T.QUIET_S)
        hits, done, active, first_active = [], 0, 0, None
        if kind == "quest":
            hits = [(s.get("t", 0), f"{s.get('bot')}: {str(s.get('why'))[:220]} | seen: {str(s.get('seen'))[:220]}") for s in stucks
                    if s.get("t", 0) >= since and s.get("quest") == what and (e["class"] in ("new", "other") or qklass(str(s.get("why", ""))) == e["class"])
                    and matches(e, f"{s.get('bot')}: {s.get('why')} | seen: {s.get('seen')}")]
            done_t = quest_done(what, since)
        else:
            bots = {n for n, j in jobs.items() if (j or "").lower() == what.lower()} if kind == "job" else {what}
            last_t = last_event(bots, since)
            if e["class"] not in ("new", "other"):
                hits = [(t, m300) for t, k, m300 in hits_of(bots, since, lambda k, c=e["class"]: k == c, e)]
        if e.get("at"):
            ax, az, ar = e["at"]
            # each bot's latest position since the fix (snapshots, once a minute) near the spot
            near = {n for n, x, z in latest(db, "x, y", since)
                    if x is not None and abs(x - ax) <= ar and abs(z - az) <= ar}
            for t, k, m300 in hits_of(near, since, lambda k: T.SEV.get(k, 0) >= 2, e):
                if True: hits.append((t, f"[{k} near {ax},{az}] {m300[:260]}"))
        hits.sort(); tm(f"fix {e['sha'][:8]} {e['scope']}")
        recent = [h for h in hits if h[0] >= recent0]
        # confirmation needs a clean window: since live when nothing ever hit, else since the reload
        c0 = since if not hits else recent0
        if kind == "quest": done = any(t >= c0 for t in done_t)
        else:
            done = last_t >= c0 and last_t - c0 >= 3600
        age = (now - e["t"]) / 3600
        # (live: a refused reload kept the old binary running while three fixes counted as shipped, 2026-11-19)
        verdict = ("NOT-LIVE" if not live else "REGRESSED" if recent else "CONFIRMED" if done else "STALE" if age > 24 else "PENDING")
        lv = (f"live {live}" if live else f"not in running sha {missing[:12]}" if missing else "no restart since the commit")
        print(f"{verdict:9} {e['sha'][:8]} {e['scope']:18} [{e['class']}{' ~/' + e['match'] + '/' if e.get('match') else ''}] {age:4.1f} h  {lv}  regressed-since-reload: {len(recent)}"
              f"  (lifetime {len(hits)})  — expect: {e['expect'][:90]}")
        if recent:
            t, h = recent[-1]
            print(f"   debug brief: scope {e['scope']}, fix {e['sha'][:8]} ({e['class']}) did not hold: {len(recent)} since the "
                  f"reload at {rl_t}; newest {int(t)} ({T.ago(now, t)}): {h}")

if __name__ == "__main__":
    main()
