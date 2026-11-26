#!/usr/bin/env python3
"""What a bot can eat: bots/data/edible.json = {obj id: hitpoints healed}, from content.

An obj is edible when an `[opheld1,X]` trigger covers it (X is the obj's name, or `_cat` for its `category=cat`) AND a
consume_table dbrow lists it with a `stat_heal,hitpoints,N,_`. A consume row alone is NOT enough: the banana has a row
(heal 2) and `iop1=Eat`, but no opheld1 trigger, so Eat does nothing ("No trigger for [opheld1,banana]").
Ids: server/content/pack/obj.pack. Run from the repo root: python3 bots/tools/gen-edible.py
"""
import json, os, re, subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
def content():
    p = os.path.join(ROOT, 'server/content')
    if os.path.isdir(p): return p
    common = subprocess.run(['git', '-C', HERE, 'rev-parse', '--git-common-dir'], capture_output=True, text=True).stdout.strip()
    return os.path.join(os.path.dirname(os.path.abspath(os.path.join(HERE, common))), 'server/content')
C = content()

def files(ext):
    for dp, _, fns in os.walk(os.path.join(C, 'scripts')):
        for fn in fns:
            if fn.endswith(ext): yield os.path.join(dp, fn)

ids = {}
for line in open(os.path.join(C, 'pack/obj.pack')):
    if '=' in line:
        i, n = line.strip().split('=', 1); ids[n] = int(i)

cat = {}  # obj name -> category
for f in files('.obj'):
    cur = None
    for line in open(f, errors='ignore'):
        line = line.split('//', 1)[0].strip()
        m = re.match(r'^\[(\w+)\]', line)
        if m: cur = m[1]; continue
        m = re.match(r'^category=(\w+)', line)
        if cur and m: cat[cur] = m[1]

trig = set()  # trigger subjects: obj names, or `_category`
for f in files('.rs2'):
    for line in open(f, errors='ignore'):
        m = re.match(r'^\[opheld1,(\w+)\]', line)
        if m: trig.add(m[1])

heal = {}  # obj name -> hitpoints healed
for f in files('.dbrow'):
    cur, objs, hp = None, [], None
    def flush():
        if cur and objs and hp is not None:
            for o in objs: heal[o] = hp
    for line in open(f, errors='ignore'):
        line = line.split('//', 1)[0].strip()
        if line.startswith('['): flush(); cur, objs, hp = line, [], None; continue
        m = re.match(r'^data=consumable,(\w+)', line)
        if m: objs.append(m[1])
        m = re.match(r'^data=stat_heal,hitpoints,(\d+)', line)
        if m: hp = int(m[1])
    flush()

out = {str(ids[n]): h for n, h in sorted(heal.items(), key=lambda kv: ids.get(kv[0], 1 << 30))
       if n in ids and (n in trig or ('_' + cat.get(n, '\0')) in trig)}
if __name__ == '__main__':
    with open(os.path.join(ROOT, 'bots/data/edible.json'), 'w') as f:
        json.dump(out, f, separators=(',', ':')); f.write('\n')
    print(f'edible.json: {len(out)} objs; banana in: {"1963" in out}')
