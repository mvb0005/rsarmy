#!/usr/bin/env python3
"""What each hostile npc in bots/data/danger.json can do to a bot: bots/data/danger-npcs.json.

  {npc_id: [name, vislevel, maxhit, nottoostrong, huntmode]}

The web walker (webwalk/graph.rs Threat) weighs a spawn by whether that npc attacks this bot at all and how many of its
max hits the bot's hitpoints last (user, 2026-11-18: "just the monsters there that could kill").
- nottoostrong 1: the hunt skips a player whose combat level is over 2x the npc's vislevel, outside the wilderness
  (engine Npc.ts: `checkNotTooStrong === OUTSIDE_WILDERNESS && !player.isInWilderness() && combatLevel > vislevel*2`).
  A hunt config without the key is OFF (HuntType.ts default): aggressive_melee and friends attack anyone.
- maxhit: the content's own formulas (skill_combat/scripts/npc): melee ((str+9)*(strengthbonus+64)+320)/640, ranged the
  same with ranged/rangebonus, magic the max hit of the spells its ai_applayer2/ai_opplayer2 handlers cast (one proc
  level deep; ~npc_cast_spell_with_forced_max_hit's own number). The max of the three, with floors where a custom
  attack hides the hit: dragons 50 (dragonfire, no shield), other custom handlers ≥ vislevel/4 + 1.
Run from the repo root: python3 bots/tools/gen-danger-npcs.py (reads server/content; no other output changes).
"""
import json, os, re

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
C = os.path.join(ROOT, 'server/content')
S = os.path.join(C, 'scripts')

ids = {}
for line in open(os.path.join(C, 'pack/npc.pack')):
    if '=' in line:
        i, n = line.strip().split('=', 1); ids[n] = int(i)

npc, hunt, cur, kind = {}, {}, None, None
rs2 = []
for dp, _, fns in os.walk(S):
    for fn in fns:
        p = os.path.join(dp, fn)
        if fn.endswith('.rs2'): rs2.append(p); continue
        if not (fn.endswith('.npc') or fn.endswith('.hunt')): continue
        table = npc if fn.endswith('.npc') else hunt
        for line in open(p, errors='ignore'):
            line = line.split('//', 1)[0].strip()
            m = re.match(r'^\[(\w+)\]', line)
            if m: cur = m[1]; table.setdefault(cur, {'param': {}}); continue
            if cur and '=' in line and cur in table:
                k, v = line.split('=', 1)
                if k == 'param':
                    pk, _, pv = v.partition(','); table[cur]['param'].setdefault(pk, pv)
                else:
                    table[cur].setdefault(k, v)

def num(v, d=0):
    return int(v) if str(v).lstrip('-').isdigit() else d

# spell max hits (the rev-274 standard spellbook + the god spells/iban; content's magic_spell_table)
SPELL = {'wind_strike': 2, 'water_strike': 4, 'earth_strike': 6, 'fire_strike': 8, 'wind_bolt': 9, 'water_bolt': 10,
         'earth_bolt': 11, 'fire_bolt': 12, 'wind_blast': 13, 'water_blast': 14, 'earth_blast': 15, 'fire_blast': 16,
         'wind_wave': 17, 'water_wave': 18, 'earth_wave': 19, 'fire_wave': 20, 'crumble_undead': 15, 'iban_blast': 25,
         'saradomin_strike': 20, 'claws_of_guthix': 20, 'flames_of_zamorak': 20, 'saradomin_strike_npc': 20}

# script bodies: trigger → text up to the next trigger
bodies = {}
for p in rs2:
    txt = open(p, errors='ignore').read()
    parts = re.split(r'^(\[[^\]\n]+\])', txt, flags=re.M)
    for i in range(1, len(parts) - 1, 2):
        bodies.setdefault(parts[i][1:-1], parts[i + 1])

def spells_in(text):
    # npc variants of player spells (flames_of_zamorak_npc) hit like the spell
    hits = [SPELL[s.removesuffix('_npc')] for s in re.findall(r'\^(\w+)', text) if s.removesuffix('_npc') in SPELL]
    hits += [int(n) for n in re.findall(r'forced_max_hit\([^,]+,\s*\d+,\s*(\d+)\)', text)]
    # a zap passes its own max hit (chaos monks: ~npc_zap_attack(8, ...))
    hits += [int(n) for n in re.findall(r'~npc_zap_attack\((\d+)', text)]
    return hits

def handler_text(name):
    """the npc's attack handlers plus what they call or jump to (~proc, @label), two levels deep; None: no handler"""
    seen, texts = set(), []
    todo = [b for b in (bodies.get(f'{t},{name}') for t in ('ai_applayer2', 'ai_opplayer2')) if b is not None]
    if not todo: return None
    for _ in range(3):
        nxt = []
        for b in todo:
            texts.append(b)
            for kind, ref in re.findall(r'([~@])(\w+)', b):
                # not into the shared combat library (npc_spell_cast, get_spell_data, ...): it names every spell
                if kind == '~' and re.match(r'(npc_|get_|combat_|check_|player_)', ref): continue
                key = ('proc,' if kind == '~' else 'label,') + ref
                if key not in seen and key in bodies: seen.add(key); nxt.append(bodies[key])
        todo = nxt
    return '\n'.join(texts)

def magic_max(name):
    return max(spells_in(handler_text(name) or ''), default=0)

def custom(name):
    """the npc attacks through a handler whose damage we can't price: no standard melee/ranged attack and no spell we
    know (a shadow spider's handler drains prayer but hits with ~npc_meleeattack: the melee formula holds)"""
    t = handler_text(name)
    if t is None: return False
    if spells_in(t): return False
    return not re.search(r'~npc_(meleeattack|default_attack|rangeattack)\b|~npc_(melee|ranged)_maxhit\b', t)

def maxhit(name, c):
    melee = ((num(c.get('strength'), 1) + 9) * (num(c['param'].get('strengthbonus')) + 64) + 320) // 640
    ranged = ((num(c.get('ranged'), 1) + 9) * (num(c['param'].get('rangebonus')) + 64) + 320) // 640
    m = max(melee, ranged, magic_max(name), 1)
    # conservative floors where the formulas can't see the hit (unknown = dangerous):
    # dragonfire is up to 50 without an anti-dragon shield; other custom attacks (god mages, chaos monk zaps) at least
    # a quarter of the npc's level
    if 'dragon' in name or any('fire' in pr and 'dragon' in pr for pr in re.findall(r'~(\w+)', bodies.get(f'ai_opplayer2,{name}', '') + bodies.get(f'ai_applayer2,{name}', ''))):
        return max(m, 50)
    if custom(name):
        m = max(m, num(c.get('vislevel'), 1) // 4 + 1)
    return m

danger = json.load(open(os.path.join(ROOT, 'bots/data/danger.json')))
id_name = {v: k for k, v in ids.items()}
out = {}
for i in sorted({e[3] for e in danger}):
    name = id_name.get(i)
    c = npc.get(name)
    if c is None: continue
    hm = c.get('huntmode', '')
    nts = 1 if hunt.get(hm, {}).get('check_nottoostrong', 'off') == 'outside_wilderness' else 0
    out[str(i)] = [name, num(c.get('vislevel'), 1), maxhit(name, c), nts, hm]
json.dump(out, open(os.path.join(ROOT, 'bots/data/danger-npcs.json'), 'w'), separators=(',', ':'))
print(f'danger-npcs.json: {len(out)} hostile npc types ({sum(1 for v in out.values() if not v[3])} attack any level)')
