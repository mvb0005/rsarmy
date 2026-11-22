#!/usr/bin/env python3
"""Lock-order check for the swarm crate: flag code that locks `Shared` while a module static's guard is still alive.

    bots/tools/lock-order.py [files...]      (default: every .rs under bots/crates/swarm/src); exit 1 on findings

The rule (supply.rs, docs/DECISIONS.md 2026-11-19): **Shared before any module static, never the other way.** The status
writer holds `Shared` and calls into modules that lock their statics (supply::status → BOOK), so a module that holds
its static and then locks `Shared` deadlocks the whole army (all 4 tokio workers parked for 15 min, 2026-11-19).

Heuristic, line-based: a `let <g> = <STATIC>.lock()` binding stays alive until its block closes or `drop(<g>)`; any
`sh.lock()` / `.lock()` on a `Shared` handle inside that span is reported. Temporaries (`X.lock().unwrap().foo()` in
one expression) end at the `;` and are not tracked. False positives are possible; silence one with a trailing
`// lock-order: ok (<why>)` on the Shared lock's line.
"""
import re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "bots/crates/swarm/src"
STATIC = re.compile(r"^\s*(?:pub(?:\(crate\))?\s+)?static\s+([A-Z][A-Z0-9_]+)\s*:[^=]*Mutex", re.M)
# a binding that keeps the guard itself (not `X.lock().unwrap().contains(..)`, which is a value)
# + a `lock_<static>()` helper (quest::role::lock_bots records the acquisition site for the freeze report): BOTS
BIND = re.compile(r"\blet\s+(?:mut\s+)?(\w+)\s*(?::[^=]+)?=\s*(?:(?:crate::[\w:]+::)?([A-Z][A-Z0-9_]+)\.lock\(\)(?:\.unwrap\(\)|\.expect\([^)]*\))?|lock_([a-z][a-z0-9_]*)\(\))\s*;")
SHARED = re.compile(r"\b(sh|shared|s_arc)\.lock\(\)|Arc<Mutex<Shared>>.*\.lock\(\)")

def statics():
    names = set()
    for f in SRC.rglob("*.rs"):
        names |= set(STATIC.findall(f.read_text(errors="ignore")))
    return names

def scan(path, names):
    out = []
    live = []  # (guard, static, depth at binding, line)
    depth = 0
    for i, line in enumerate(path.read_text(errors="ignore").splitlines(), 1):
        code = line.split("//")[0]
        # events in line order: a binding at its offset (with the brace depth there), braces, and Shared locks
        evs = [(m.start(), "bind", m) for m in BIND.finditer(code)] + [(m.start(), "shared", m) for m in SHARED.finditer(code)]
        evs += [(j, ch, None) for j, ch in enumerate(code) if ch in "{}"]
        for _, kind, m in sorted(evs, key=lambda e: e[0]):
            if kind == "{": depth += 1
            elif kind == "}":
                depth -= 1
                live = [x for x in live if x[2] <= depth]
            elif kind == "bind" and (st := m.group(2) or m.group(3).upper()) in names: live.append((m.group(1), st, depth, i))
            elif kind == "shared" and live and "lock-order: ok" not in line:
                for g, st, d, ln in live:
                    out.append(f"{path.relative_to(ROOT)}:{i}: Shared locked while `{g}` ({st}, taken at line {ln}) is alive")
        for g, *_ in list(live):
            if re.search(rf"\bdrop\(\s*{g}\s*\)", code): live = [x for x in live if x[0] != g]
    return out

def main():
    names = statics()
    files = [Path(f).resolve() for f in sys.argv[1:]] or sorted(SRC.rglob("*.rs"))
    found = [x for f in files for x in scan(f, names)]
    for x in found: print(x)
    print(f"lock-order: {len(found)} finding(s) over {len(files)} files, {len(names)} static mutexes")
    sys.exit(1 if found else 0)

if __name__ == "__main__":
    main()
