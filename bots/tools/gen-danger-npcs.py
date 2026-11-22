#!/usr/bin/env python3
"""What each npc that can attack, or walls its own tile, can do to a bot: bots/data/danger-npcs.json.

  {npc_id: [name, vislevel, maxhit, nottoostrong, huntmode, reach, size, wall]}

The key set comes from the npc configs and scripts alone (any hunt mode, an attack handler, or a wall), not from
danger.json: the file used to take danger.json's ids, so every gen-fleet-sites.py run that changed them (84767a4's
vislevel=hide hunters) left it stale and gen-webwalk.sh showed a one-line diff that agents reverted. Every npc
gen-fleet-sites.py counts hostile is in it (`HOSTILE`, the same rule).

The web walker (webwalk/graph.rs Threat) weighs a spawn by whether that npc attacks this bot at all and how many of its
max hits the bot's hitpoints last (user, 2026-11-18: "just the monsters there that could kill").
- nottoostrong 1: the hunt skips a player whose combat level is over 2x the npc's vislevel, outside the wilderness
  (engine Npc.ts: `checkNotTooStrong === OUTSIDE_WILDERNESS && !player.isInWilderness() && combatLevel > vislevel*2`).
  A hunt config without the key is OFF (HuntType.ts default): aggressive_melee and friends attack anyone.
- maxhit: the content's own formulas (skill_combat/scripts/npc): melee ((str+9)*(strengthbonus+64)+320)/640, ranged the
  same with ranged/rangebonus, magic the max hit of the spells its ai_applayer2/ai_opplayer2 handlers cast (one proc
  level deep; ~npc_cast_spell_with_forced_max_hit's own number). The max of the three, with floors where a custom
  attack hides the hit: dragons 50 (dragonfire, no shield), other custom handlers ≥ vislevel/4 + 1.
- reach: how far its attack lands, Chebyshev tiles from the npc's own footprint. An npc with an ai_applayer2 handler
  (its name or `_<category>`) hits from `attackrange` (engine Npc.ts tryInteract: inApproachDistance(attackrange), line
  of sight); one that only has ai_opplayer2 hits adjacent (1). Dark wizards: attackrange 5 (npc_cast_spell's second
  argument is the attack speed, not a range).
- size: its footprint (npc config size, default 1); a bot measuring from the npc's SW tile adds size - 1.
- wall: 1 for blockwalk=all + moverestrict=nomove (World.ts addNpc: changeBlockCollision on a tile it never leaves),
  which the static collision map can't see (webwalk graph.rs Danger::wall).
Also importable (gen-fleet-sites.py): `info(name)` → the same fields for any npc, `HOSTILE(name)`, `spawn_reach(name)`.
Run from the repo root: python3 bots/tools/gen-danger-npcs.py (reads server/content; no other output changes).
"""
import json, os, re, subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
def content():
    """server/content, or the main checkout's from a git worktree without the server symlink"""
    p = os.path.join(ROOT, 'server/content')
    if os.path.isdir(p): return p
    common = subprocess.run(['git', '-C', HERE, 'rev-parse', '--git-common-dir'], capture_output=True, text=True).stdout.strip()
    return os.path.join(os.path.dirname(os.path.abspath(os.path.join(HERE, common))), 'server/content')
C = content()
S = os.path.join(C, 'scripts')

ids = {}
for line in open(os.path.join(C, 'pack/npc.pack')):
    if '=' in line:
        i, n = line.strip().split('=', 1); ids[n] = int(i)

npc, hunt, cur, kind = {}, {}, None, None
rs2 = []
# sorted: a config defined twice keeps its first value (setdefault), so the walk order must not depend on the filesystem
for dp, dns, fns in os.walk(S):
    dns.sort()
    for fn in sorted(fns):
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

def trigger_keys(name):
    """what a trigger can be keyed on: the npc, then its category (engine ScriptProvider.getByTrigger)"""
    cat = npc.get(name, {}).get('category')
    return [name] + ([f'_{cat}'] if cat else [])

def handler(trigger, name):
    return next((bodies[f'{trigger},{k}'] for k in trigger_keys(name) if f'{trigger},{k}' in bodies), None)

def handler_text(name):
    """the npc's attack handlers plus what they call or jump to (~proc, @label), two levels deep; None: no handler"""
    seen, texts = set(), []
    todo = [b for b in (bodies.get(f'{t},{k}') for t in ('ai_applayer2', 'ai_opplayer2') for k in trigger_keys(name)) if b is not None]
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
    if 'dragon' in name or any('fire' in pr and 'dragon' in pr for pr in re.findall(r'~(\w+)', (handler('ai_opplayer2', name) or '') + (handler('ai_applayer2', name) or ''))):
        return max(m, 50)
    if custom(name):
        m = max(m, num(c.get('vislevel'), 1) // 4 + 1)
    return m

def HOSTILE(name):
    """attacks a level-3 bot on sight: any hunt mode (gen-fleet-sites.py danger.json uses this)"""
    return npc.get(name, {}).get('huntmode', 'none') not in ('none', 'null', '')

def reach(name):
    """Chebyshev tiles from the npc's footprint its attack lands from: attackrange with an approach (ai_applayer2)
    handler, else adjacent. An ap handler with attackrange 0 still has to be next to its target."""
    if handler('ai_applayer2', name) is not None:
        return max(1, num(npc[name].get('attackrange'), 0))
    return 1

def wall(name):
    c = npc.get(name, {})
    return c.get('blockwalk') == 'all' and c.get('moverestrict') == 'nomove'

def spawn_reach(name):
    """how far from its spawn tile this npc hits without chasing anyone: anywhere it wanders (wanderrange, default 5; 0
    for a nomove npc), plus its attack reach, plus size - 1 (the spawn tile is its SW corner). A hunter also chases a
    target it saw, up to maxrange (engine Npc.ts targetWithinMaxRange); danger.json's huntrange + wanderrange models
    that, and this adds what a caster reaches past it (a young dark wizard: wander 3 + attackrange 5 = 8 > hunt 3 + 3)."""
    c = npc[name]
    wander = 0 if c.get('moverestrict') == 'nomove' else num(c.get('wanderrange'), 5)
    return wander + reach(name) + max(1, num(c.get('size'), 1)) - 1

def info(name):
    c = npc[name]
    hm = c.get('huntmode', '')
    nts = 1 if hunt.get(hm, {}).get('check_nottoostrong', 'off') == 'outside_wilderness' else 0
    return [name, num(c.get('vislevel'), 1), maxhit(name, c), nts, hm, reach(name), max(1, num(c.get('size'), 1)), int(wall(name))]

def attacks(name):
    return HOSTILE(name) or handler('ai_applayer2', name) is not None or handler('ai_opplayer2', name) is not None

if __name__ == '__main__':
    out = {str(i): info(n) for i, n in sorted((i, n) for n, i in ids.items()) if n in npc and (attacks(n) or wall(n))}
    with open(os.path.join(ROOT, 'bots/data/danger-npcs.json'), 'w') as f:
        json.dump(out, f, separators=(',', ':'))
        f.write('\n')
    far = [f'{k} {v[0]} {v[5]}' for k, v in out.items() if v[5] > 2]
    print(f'danger-npcs.json: {len(out)} npc types ({sum(1 for v in out.values() if HOSTILE(v[0]))} hunt, '
          f'{sum(1 for v in out.values() if not v[3])} attack any level, {len(far)} reach > 2, '
          f'walls {[k for k, v in out.items() if v[7]]})')
