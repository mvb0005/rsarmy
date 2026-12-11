#!/usr/bin/env python3
"""NPC melee danger from the content configs → bots/data/npc_combat.json: {npc id: [max hit, attack rate in ticks]}.

Max hit is the engine's own formula (skill_combat/scripts/npc/npc_combat_melee.rs2 npc_melee_maxhit):
  effective strength = strength + 9 (no prayer, 'style bonus' 1); melee strength = eff * (strengthbonus + 64);
  max hit = (melee strength + 320) / 640.
Defaults (combat.param / npc config): strength 1, strengthbonus 0, attackrate 4. Only npcs with an Attack op are kept.
Used by swarm::quest::survive (tick eating). Re-run after content changes: python3 bots/tools/gen-npc-combat.py

Also bots/data/npc_attack.json: {npc id: [style, attack rate, [attack seq ids]]} for swarm::duel's flick controller (which
protect prayer, and which anims are attacks on us). The style is "melee" unless one of the npc's own ai scripts
([ai_opplayer2|ai_applayer2|ai_queue*,<name or _category>], plus the @labels / ~procs they call from the same file) fires a
ranged (npc_rangeattack, playerhit_n_ranged) or magic (npc_cast_spell*, npc_spell_cast, playerhit_n_magic) attack: an npc
with no script of its own runs [ai_opplayer2,_] npc_default_attack, melee (skill_combat/scripts/npc/npc_combat.rs2). One with
both melee (~npc_meleeattack / npc_default_attack) and another style is "mixed". Dragonfire (~dragon_fire, npc/scripts/
dragon.rs2: 1 attack in 4, max 30-50, 10 under Protect from Magic) makes a dragon "magic": its melee peaks at 8 (green
dragon), so Protect from Magic is the prayer that keeps a Steel alive (swarm farm.rs DRAGONS). Seqs: param attack_anim plus
every npc_anim(<seq>) in those scripts (Dad's troll_treetrunk_attack).
"""
import json, os, re, sys

def find_content():
    here = os.path.dirname(os.path.abspath(__file__))
    for c in (os.path.join(here, '../../server/content'), os.path.join(os.environ.get('RSARMY_HOME', os.path.expanduser('~/rsarmy')), 'server/content')):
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
    attack = attack_table(content, ids, npcs)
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
    apath = os.path.join(os.path.dirname(path), 'npc_attack.json')
    json.dump({str(k): v for k, v in sorted(attack.items())}, open(apath, 'w'))
    styles = {}
    for v in attack.values(): styles[v[0]] = styles.get(v[0], 0) + 1
    print(f'{len(attack)} npc attack styles {styles} -> {apath}')

RANGED = re.compile(r'npc_rangeattack|playerhit_n_ranged')
MAGIC = re.compile(r'npc_cast_spell|npc_spell_cast|playerhit_n_magic')
MELEE = re.compile(r'npc_meleeattack|npc_default_attack|playerhit_n_melee')
# the dragons' breath: its damage is capped by %prayer12 (Protect from Magic) at the attack, so the flick controller protects magic
DRAGONFIRE = re.compile(r'~dragon_fire\b')

def scripts(content):
    """every rs2 script block: (file, trigger, subject) → body; plus labels/procs by name per file"""
    blocks, named = {}, {}
    for root, _, files in os.walk(os.path.join(content, 'scripts')):
        for f in files:
            if not f.endswith('.rs2'): continue
            path = os.path.join(root, f)
            cur = None
            for line in open(path, errors='replace'):
                m = re.match(r'^\[(\w+),([\w]+)\]', line)
                if m:
                    # a one-line script keeps its body on the header line ([ai_opplayer2,young_dark_wizard] ~dark_wizard_water_attack;)
                    cur = (path, m[1], m[2]); blocks[cur] = [line[m.end():]]
                    if m[1] in ('label', 'proc'): named[(path, m[2])] = cur
                    continue
                if cur: blocks[cur].append(line)
    return {k: ''.join(v) for k, v in blocks.items()}, named

def body_closure(blocks, named, key):
    """a script body with the same file's @labels / ~procs it reaches (transitively)"""
    seen, todo, text = set(), [key], ''
    while todo:
        k = todo.pop()
        if k in seen or k not in blocks: continue
        seen.add(k); b = blocks[k]; text += b
        for ref in re.findall(r'[@~](\w+)', b):
            n = named.get((k[0], ref))
            if n: todo.append(n)
    return text

def attack_table(content, ids, npcs):
    seqs = {}
    for line in open(os.path.join(content, 'pack', 'seq.pack')):
        k, _, v = line.strip().partition('=')
        if k.isdigit(): seqs[v] = int(k)
    blocks, named = scripts(content)
    ai = {}
    for key in blocks:
        if key[1] in ('ai_opplayer2', 'ai_applayer2') or key[1].startswith('ai_queue'):
            ai.setdefault(key[2], []).append(key)
    out = {}
    for name, d in npcs.items():
        if name not in ids: continue
        if not any(d.get(f'op{i}', '').lower() == 'attack' for i in range(1, 6)): continue
        p = d.get('param', {})
        keys = ai.get(name, []) + (ai.get('_' + d['category'], []) if 'category' in d else [])
        text = ''.join(body_closure(blocks, named, k) for k in keys)
        own_attack = any(k[1] in ('ai_opplayer2', 'ai_applayer2') for k in keys)
        r, m = bool(RANGED.search(text)), bool(MAGIC.search(text))
        melee = bool(MELEE.search(text)) or not own_attack
        kinds = [s for s, on in (('melee', melee), ('ranged', r), ('magic', m)) if on]
        style = kinds[0] if len(kinds) == 1 else ('mixed' if kinds else 'melee')
        if DRAGONFIRE.search(text): style = 'magic'
        try: rate = int(p.get('attackrate', 4))
        except ValueError: rate = 4
        anims = [p.get('attack_anim')] + re.findall(r'npc_anim\((\w+)', text)
        sq = sorted({seqs[a] for a in anims if a in seqs})
        out[ids[name]] = [style, rate, sq]
    return out

if __name__ == '__main__':
    main()
