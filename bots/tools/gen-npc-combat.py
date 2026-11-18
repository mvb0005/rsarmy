#!/usr/bin/env python3
"""NPC melee danger from the content configs → bots/data/npc_combat.json: {npc id: [max hit, attack rate in ticks]}.

Max hit is the engine's own formula (skill_combat/scripts/npc/npc_combat_melee.rs2 npc_melee_maxhit):
  effective strength = strength + 9 (no prayer, 'style bonus' 1); melee strength = eff * (strengthbonus + 64);
  max hit = (melee strength + 320) / 640.
Defaults (combat.param / npc config): strength 1, strengthbonus 0, attackrate 4. Only npcs with an Attack op are kept.
Used by swarm::quest::survive (tick eating). Re-run after content changes: python3 bots/tools/gen-npc-combat.py
"""
import json, os, re, sys

def find_content():
    here = os.path.dirname(os.path.abspath(__file__))
    for c in (os.path.join(here, '../../server/content'), '/home/mvb/rsarmy/server/content'):
        if os.path.isdir(os.path.join(c, 'scripts')): return os.path.normpath(c)
    sys.exit('no server/content')

def main():
    content = sys.argv[1] if len(sys.argv) > 1 else find_content()
    ids = {}
    for line in open(os.path.join(content, 'pack', 'npc.pack')):
        k, _, v = line.strip().partition('=')
        if k.isdigit(): ids[v] = int(k)
    npcs = {}
    for root, _, files in os.walk(os.path.join(content, 'scripts')):
        for f in files:
            if not f.endswith('.npc'): continue
            cur = None
            for line in open(os.path.join(root, f), errors='replace'):
                line = line.strip()
                m = re.match(r'^\[(\w+)\]$', line)
                if m:
                    cur = npcs.setdefault(m[1], {}); continue
                if cur is None or '=' not in line: continue
                k, _, v = line.partition('=')
                if k == 'param':
                    pk, _, pv = v.partition(',')
                    cur.setdefault('param', {})[pk] = pv
                elif k not in cur or not root.endswith('_unpack/225'):  # a real config wins over the old unpack dump
                    cur[k] = v
    out = {}
    for name, d in npcs.items():
        if name not in ids: continue
        if not any(d.get(f'op{i}', '').lower() == 'attack' for i in range(1, 6)): continue
        p = d.get('param', {})
        try:
            strength = int(d.get('strength', 1)); bonus = int(p.get('strengthbonus', 0)); rate = int(p.get('attackrate', 4))
        except ValueError:
            continue
        maxhit = ((strength + 9) * (bonus + 64) + 320) // 640
        out[ids[name]] = [maxhit, rate]
    path = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../data/npc_combat.json'))
    json.dump({str(k): v for k, v in sorted(out.items())}, open(path, 'w'))
    print(f'{len(out)} attackable npcs -> {path}')

if __name__ == '__main__':
    main()
