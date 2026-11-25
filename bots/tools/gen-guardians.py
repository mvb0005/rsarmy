#!/usr/bin/env python3
"""Random-event npcs that fight their target: bots/data/guardians.json (a sorted list of npc ids).

Rule: every macro_* npc config (content: macro events/configs/antimacro.npc) with an `op2=Attack` op, plus the angry
triffid (macro_triffidseed_angry). That is the six-level families macro_{dryhad,golem,rivertroll}guardian_N,
macro_shadeN, macro_watchmanN, macro_zombieN, plus macro_swarm / macro_dwarf when they carry the op (events.rs keeps
their own handling). Ents, whirlpools, geni, mage, bigfish have no attack op and stay out.
Ids: server/content/pack/npc.pack (line `id=name`). Run from the repo root: python3 bots/tools/gen-guardians.py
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

ids = {}
for line in open(os.path.join(C, 'pack/npc.pack')):
    if '=' in line:
        i, n = line.strip().split('=', 1); ids[n] = int(i)

attack, cur = set(), None
for dp, dns, fns in os.walk(os.path.join(C, 'scripts')):
    for fn in fns:
        if not fn.endswith('.npc'): continue
        for line in open(os.path.join(dp, fn), errors='ignore'):
            line = line.split('//', 1)[0].strip()
            m = re.match(r'^\[(\w+)\]', line)
            if m: cur = m[1]; continue
            if cur and cur.startswith('macro_') and line == 'op2=Attack': attack.add(cur)

out = sorted(ids[n] for n in attack | {'macro_triffidseed_angry'} if n in ids)
if __name__ == '__main__':
    with open(os.path.join(ROOT, 'bots/data/guardians.json'), 'w') as f:
        json.dump(out, f, separators=(',', ':')); f.write('\n')
    print(f'guardians.json: {len(out)} npc types: ' + ' '.join(f'{ids_n}' for ids_n in out))
