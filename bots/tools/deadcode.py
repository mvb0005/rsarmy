#!/usr/bin/env python3
"""Unreferenced Rust items in the bots workspace (memory: kill-dead-code). The swarm lib makes nearly everything `pub`,
so rustc's dead_code lint can't see what nothing calls. This counts, for every fn / const / static / struct / enum /
type, how often its name appears as a word anywhere in bots/crates (all targets: lib, bins, tests) outside its own
definition line.

    bots/tools/deadcode.py [--crate swarm] [--kinds fn,const,static,struct,enum,type] [--min-lines 0]

Prints `path:line kind name (N lines)` for items with zero other references, largest first. A hit is a candidate,
not proof: check for macro or string use (serde field names, `stringify!`), then delete in a small commit.
Names that are also common words (`new`, `default`, `tick`) are skipped, since their count would be meaningless.
"""
import argparse, collections, os, re, sys

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'crates'))
ITEM = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+|const\s+(?=fn)|unsafe\s+)*(fn|const|static|struct|enum|type)\s+([A-Za-z_][A-Za-z0-9_]*)')
SKIP = {'new', 'default', 'main', 'tick', 'plan', 'status', 'fmt', 'eq', 'from', 'deref', 'drop', 'run', 'get', 'set',
        'label', 'kind', 'clone', 'hash', 'into', 'next', 'test', 'tests', 'serialize', 'deserialize'}


def rust_files(root):
    for dp, dns, fns in os.walk(root):
        dns[:] = [d for d in dns if d != 'target']
        for f in fns:
            if f.endswith('.rs'): yield os.path.join(dp, f)


def item_len(lines, i):
    """lines in the item starting at line i: to its matching close brace, or 1 for a one-liner"""
    depth, seen = 0, False
    for j in range(i, min(len(lines), i + 3000)):
        depth += lines[j].count('{') - lines[j].count('}')
        seen |= '{' in lines[j]
        if (seen and depth <= 0) or (not seen and lines[j].rstrip().endswith(';')): return j - i + 1
    return 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--crate', help='only report items defined in this crate (dir under bots/crates)')
    ap.add_argument('--kinds', default='fn,const,static,struct,enum,type')
    ap.add_argument('--min-lines', type=int, default=0)
    a = ap.parse_args()
    kinds = set(a.kinds.split(','))
    files = {p: open(p, errors='replace').read() for p in rust_files(ROOT)}
    words = collections.Counter()
    for t in files.values(): words.update(re.findall(r'[A-Za-z_][A-Za-z0-9_]*', t))
    out = []
    for p, t in files.items():
        if a.crate and f'{os.sep}{a.crate}{os.sep}' not in p: continue
        if f'{os.sep}tests{os.sep}' in p or f'{os.sep}benches{os.sep}' in p: continue  # test/bench targets: run by the harness
        lines = t.split('\n')
        in_test = False
        for i, line in enumerate(lines):
            if '#[cfg(test)]' in line: in_test = True  # items after a test module start are test code: skipped
            m = ITEM.match(line)
            if not m or in_test: continue
            kind, name = m[1], m[2]
            prev = next((lines[k].strip() for k in range(i - 1, max(-1, i - 4), -1) if lines[k].strip()), '')
            if prev.startswith('#[test') or prev.startswith('#[tokio::test'): continue
            # derive-generated users (kube's CustomResource builds `Bot` from `BotSpec`)
            if any('CustomResource' in lines[k] for k in range(max(0, i - 3), i)): continue
            if kind not in kinds or name in SKIP or name.startswith('_'): continue
            # the definition itself counts once; any further use (call, path, import) counts as a reference
            if words[name] - len(re.findall(rf'\b{name}\b', line)) > 0: continue
            n = item_len(lines, i)
            if n >= a.min_lines: out.append((n, os.path.relpath(p, os.path.dirname(ROOT)), i + 1, kind, name))
    for n, p, ln, kind, name in sorted(out, reverse=True):
        print(f'{p}:{ln} {kind} {name} ({n} lines)')
    print(f'{len(out)} unreferenced items, {sum(o[0] for o in out)} lines', file=sys.stderr)


if __name__ == '__main__':
    main()
