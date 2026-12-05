#!/usr/bin/env python3
"""Lock-order check for the swarm crate: flag code that locks `Shared` while a module static's guard is still alive.

    bots/tools/lock-order.py [files...]      (default: every .rs under bots/crates/swarm/src); exit 1 on findings

The rule (supply.rs, docs/DECISIONS.md 2026-11-19): **Shared before any module static, never the other way.** The status
writer holds `Shared` and calls into modules that lock their statics (supply::status → BOOK), so a module that holds
its static and then locks `Shared` deadlocks the whole army (all 4 tokio workers parked for 15 min, 2026-11-19).

Heuristic, line-based: a `let <g> = <STATIC>.lock()` binding stays alive until its block closes or `drop(<g>)`; any
`sh.lock()` / `.lock()` on a `Shared` handle inside that span is reported. Temporaries (`X.lock().foo()` in one
expression) end at the `;` and are not tracked. False positives are possible; silence one with a trailing
`// lock-order: ok (<why>)` on the Shared lock's line.

Second check (F20): **`Shared` locked twice in one statement.** `sh.lock().event(format!(.. sh.lock() ..))` keeps the
first guard alive to the end of the statement, so the second lock hangs every think thread (2026-11-22, rc-army skill).
A statement is the code between `;`, `{`, `}`, `=>` and a top-level `,` (match arms), with strings and comments removed. Two locks split by a `||` / `&&`
that ends the first lock's operand are fine: each operand of a lazy boolean drops its temporaries before the next one
runs (edition 2021, tested 2026-11-28). Silence a finding the same way, with `// lock-order: ok (<why>)` on its lines.

The locks are parking_lot mutexes (no poisoning, F18), so a lock is a bare `.lock()`; `.unwrap()` is still accepted.
"""
import re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "bots/crates/swarm/src"
STATIC = re.compile(r"^\s*(?:pub(?:\(crate\))?\s+)?static\s+([A-Z][A-Z0-9_]+)\s*:[^=]*Mutex", re.M)
# a binding that keeps the guard itself (not `X.lock().contains(..)`, which is a value)
# + a `lock_<static>()` helper (quest::role::lock_bots records the acquisition site for the freeze report): BOTS
BIND = re.compile(r"\blet\s+(?:mut\s+)?(\w+)\s*(?::[^=]+)?=\s*(?:(?:crate::[\w:]+::)?([A-Z][A-Z0-9_]+)\.lock\(\)(?:\.unwrap\(\)|\.expect\([^)]*\))?|lock_([a-z][a-z0-9_]*)\(\))\s*;")
SHARED = re.compile(r"\b(sh|shared|s_arc)\.lock\(\)|Arc<Mutex<Shared>>.*\.lock\(\)")
# Test-only serializers: a test holds one for its whole body and builds its own `Shared`, so a lock under it can't
# deadlock the army. They were never tracked before parking_lot (F18): `.lock().unwrap_or_else(..)` didn't match BIND.
TEST_SERIALIZERS = {"SERIAL", "SHOP_OUT_TEST"}
# string and char literals (their braces and semicolons are not code)
LITERAL = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\'')

def statics():
    names = set()
    for f in SRC.rglob("*.rs"):
        names |= set(STATIC.findall(f.read_text(errors="ignore")))
    return names - TEST_SERIALIZERS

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

def lazy_split(stmt, a, b):
    """True when a `||` / `&&` between offsets a and b ends the operand that holds the lock at a: the operator sits at
    the lock's bracket depth or shallower, nothing between them closes past the operator's depth, and no `,` at that
    depth separates them (`f(sh.lock().a, x || sh.lock().b)`: the first lock is an argument, not the operand)."""
    depth, commas = 0, []
    for i, ch in enumerate(stmt[:b]):
        if i == a: d_a = low = depth
        if ch in "([": depth += 1
        elif ch in ")]": depth -= 1
        if i > a:
            low = min(low, depth)
            if ch == ",": commas.append(depth)
            if stmt[i:i + 2] in ("||", "&&") and depth <= d_a and depth == low and depth not in commas: return True
    return False

def double_locks(path):
    out, stmt, start, depth = [], "", 1, 0
    for i, line in enumerate(path.read_text(errors="ignore").splitlines(), 1):
        code = "" if "lock-order: ok" in line else LITERAL.sub('""', line).split("//")[0]
        for j, ch in enumerate(code + "\n"):
            if ch in "([": depth += 1
            elif ch in ")]": depth -= 1
            # match arms (`=>`, and the `,` after an arm) are scopes of their own, like statements
            if ch in ";{}" or (ch == "," and depth <= 0) or code[j:j + 2] == "=>":
                depth = 0
                at = [m.start() for m in SHARED.finditer(stmt)]
                if len(at) > 1 and not all(lazy_split(stmt, x, y) for x, y in zip(at, at[1:])):
                    out.append(f"{path.relative_to(ROOT)}:{start}: Shared locked {len(at)} times in one statement (the first guard lives to its end: bind first, then lock)")
                stmt = ""
            else:
                if not stmt.strip(): start = i
                stmt += ch
    return out

def main():
    names = statics()
    files = [Path(f).resolve() for f in sys.argv[1:]] or sorted(SRC.rglob("*.rs"))
    found = [x for f in files for x in scan(f, names) + double_locks(f)]
    for x in found: print(x)
    print(f"lock-order: {len(found)} finding(s) over {len(files)} files, {len(names)} static mutexes")
    sys.exit(1 if found else 0)

if __name__ == "__main__":
    main()
