#!/usr/bin/env python3
"""Inventory every account from login-server save files (data/players/main/*.sav, SAV v7 format,
see server/engine/src/engine/entity/PlayerLoading.ts). Saves are at most ~15 min stale (world autosave).

  scripts/inventory.sh                      # pull saves from the login pod, then report
  python3 bots/tools/inventory.py DIR [--json out.json] [--per-account]
"""
import json, os, struct, sys, zlib
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PACK = os.path.join(ROOT, 'server/content/pack')
INV_NAMES = {93: 'inv', 94: 'worn', 95: 'bank'}


def load_pack(name):
    out = {}
    with open(os.path.join(PACK, name)) as f:
        for line in f:
            k, _, v = line.strip().partition('=')
            if k.isdigit():
                out[int(k)] = v
    return out


def load_costs():
    """obj debugname -> cost (and certlink for notes), from content .obj configs."""
    cost, cert = {}, {}
    src = os.path.join(ROOT, 'server/content/scripts')
    for dp, _, fs in os.walk(src):
        for fn in fs:
            if not fn.endswith('.obj'):
                continue
            cur = None
            for line in open(os.path.join(dp, fn), errors='replace'):
                line = line.strip()
                if line.startswith('[') and line.endswith(']'):
                    cur = line[1:-1]
                elif cur and line.startswith('cost='):
                    try:
                        cost[cur] = int(line[5:])
                    except ValueError:
                        pass
                elif cur and line.startswith('certlink='):
                    cert[cur] = line[9:]
    return cost, cert


class R:
    def __init__(s, b): s.b, s.p = b, 0
    def g1(s): s.p += 1; return s.b[s.p - 1]
    def g2(s): s.p += 2; return struct.unpack_from('>H', s.b, s.p - 2)[0]
    def g4(s): s.p += 4; return struct.unpack_from('>i', s.b, s.p - 4)[0]
    def var(s):
        byte, res = s.g1(), 0
        while byte & 0x80:
            res = (res | (byte & 0x7f)) << 7
            byte = s.g1()
        return (res | byte) & 0xffffffff


def parse(b):
    r = R(b)
    if r.g2() != 0x2004:
        raise ValueError('magic')
    ver = r.g2()
    if struct.unpack_from('>i', b, len(b) - 4)[0] != struct.unpack('>i', struct.pack('>I', zlib.crc32(b[:-4])))[0]:
        raise ValueError('crc')
    x, z, lvl = r.g2(), r.g2(), r.g1()
    r.p += 7 + 5 + 1 + 2
    r.p += 4 if ver >= 2 else 2
    xp = []
    for _ in range(21):
        xp.append(r.g4()); r.g1()
    n = r.g2()
    for i in range(n):
        if ver >= 7:
            r.g2(); r.var()
        else:
            r.g4()
    invs = {}
    for _ in range(r.g1()):
        t = r.g2()
        size = r.g2() if ver >= 5 else None
        objs = []
        for slot in range(size):
            i = r.g2() - 1
            if i == -1:
                continue
            c = r.g1()
            if c == 255:
                c = r.g4()
            objs.append((i, c))
        invs[t] = objs
    return {'x': x, 'z': z, 'level': lvl, 'xp': xp, 'invs': invs}


def main():
    d = sys.argv[1]
    names = load_pack('obj.pack')
    cost, cert = load_costs()

    def value(name):
        if name in cost:
            return cost[name]
        if name.startswith('cert_'):  # a note is worth its unnoted item (cache generates cert_<name>)
            return cost.get(name[5:], 0)
        return 0

    totals = defaultdict(int)          # obj name -> count across all accounts
    holders = defaultdict(int)         # obj name -> number of accounts holding it
    accounts = []
    bad = []
    for fn in sorted(os.listdir(d)):
        if not fn.endswith('.sav'):
            continue
        try:
            s = parse(open(os.path.join(d, fn), 'rb').read())
        except Exception as e:
            bad.append((fn, str(e))); continue
        acct = {'name': fn[:-4], 'x': s['x'], 'z': s['z'], 'level': s['level'], 'items': {}, 'gp': 0, 'value': 0}
        for t, objs in s['invs'].items():
            where = INV_NAMES.get(t, f'inv{t}')
            for i, c in objs:
                nm = names.get(i, f'obj_{i}')
                acct['items'].setdefault(where, {}).setdefault(nm, 0)
                acct['items'][where][nm] += c
                if where == 'worn':
                    continue  # worn gear stays on the bot
                totals[nm] += c
                if nm == 'coins':
                    acct['gp'] += c
                acct['value'] += value(nm) * c
        for nm in {n for w, it in acct['items'].items() if w != 'worn' for n in it}:
            holders[nm] += 1
        accounts.append(acct)

    if '--json' in sys.argv:
        json.dump({'accounts': accounts, 'totals': totals}, open(sys.argv[sys.argv.index('--json') + 1], 'w'))

    tv = sum(value(n) * c for n, c in totals.items())
    print(f'{len(accounts)} accounts parsed, {len(bad)} unreadable; carried+banked (not worn) ≈ {tv:,} gp store value')
    for fn, e in bad[:10]:
        print('  unreadable', fn, e)
    print(f'\n{"item":34} {"count":>12} {"holders":>8} {"value":>14}')
    for nm, c in sorted(totals.items(), key=lambda kv: -value(kv[0]) * kv[1] or -kv[1])[:80]:
        print(f'{nm:34} {c:>12,} {holders[nm]:>8} {value(nm) * c:>14,}')
    print(f'\n{len(totals)} distinct items')
    print('\nRichest accounts (store value, excl. worn):')
    for a in sorted(accounts, key=lambda a: -a['value'])[:20]:
        print(f'  {a["name"]:14} {a["value"]:>12,}  gp {a["gp"]:>10,}  @ {a["x"]},{a["z"]} L{a["level"]}')
    if '--per-account' in sys.argv:
        for a in accounts:
            print(a['name'], json.dumps(a['items']))


if __name__ == '__main__':
    main()
