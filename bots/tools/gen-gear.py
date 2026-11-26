#!/usr/bin/env python3
"""Every wearable obj from the content configs → bots/data/gear.json (docs/toolkit/10-group-combat.md phase 1).

Per obj (those with a `wearpos`):
  slot      wearpos: hat torso legs lefthand righthand hands feet back front ring quiver (wearpos2 = the extra slots it fills:
            a body fills arms, a two-hander the left hand: `also`)
  req       {attack, defence, strength, ranged, magic: level} from the levelrequire tier scripts
            (levelrequire/scripts/tier*.rs2: `[opheld2,<obj>] @levelrequire_<kind>(<levels>, last_slot)`), and
            `quest` for the gated ones (dragon slayer, heroes, legends, zanaris, regicide, viking)
  bonus     the obj's param bonuses (stab/slash/crush/magic/range attack and defence, strengthbonus, rangebonus, prayerbonus)
  members   `members=yes`
  cost      obj cost (a shop's price is cost * its multiplier curve, shop.rs2 calc_shop_value)
  smith     {level, bars, bar, col, slot}: skill_smithing smithing.dbrow; col/slot = the anvil menu position (the
            smithing.inv `smithing_<metal><column>` inventory, stockN = slot N-1)
  craft     {level, leather, n}: skill_crafting leather.dbrow
  tool      {skill, level, tier}: the woodcutting (tier: 0 bronze … 6 rune, the speed order) axes and pickaxes (`param=levelrequire` on the obj; the Attack to wield is in `req`)
  shops     [{npc, at, slot, stock, restock}]: every shop inv with it, owned by an npc (`param=owned_shop`) that has a spawn
            on the ground floor; the Champions' Guild shops (QP_GATED, upstairs) add {price, level, qp}
Re-run after content changes: python3 bots/tools/gen-gear.py
"""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from content import Content, find_content

BONUS = ('stabattack', 'slashattack', 'crushattack', 'magicattack', 'rangeattack', 'stabdefence', 'slashdefence', 'crushdefence',
         'magicdefence', 'rangedefence', 'strengthbonus', 'rangebonus', 'prayerbonus')
STATS = {'attack': 'attack', 'defence': 'defence', 'strength': 'strength', 'ranged': 'ranged', 'magic': 'magic'}
QUESTS = ('dragon_slayer', 'heroes', 'legends', 'zanaris', 'regicide', 'viking')

def num(v, d=0):
    try: return int(v)
    except (TypeError, ValueError): return d

def requirements(c):
    """obj name -> {stat: level, quest: id} from the tier scripts"""
    req = {}
    pat = re.compile(r'^\[opheld2,(\w+)\]\s*@levelrequire_(\w+)\(([^)]*)\)')
    for f in c.files:
        if '/levelrequire/' not in f or not f.endswith('.rs2'): continue
        for line in open(f, errors='replace'):
            m = pat.match(line.strip())
            if not m: continue
            obj, kind, args = m[1], m[2], [a.strip() for a in m[3].split(',')]
            lv = [num(a, -1) for a in args if num(a, -1) >= 0 and a != 'last_slot']
            r = req.setdefault(obj, {})
            quest = next((q for q in QUESTS if kind.startswith(q + '_quest')), None)
            if quest: r['quest'] = quest; kind = kind[len(quest) + len('_quest'):]
            kind = kind.replace('_caps', '').replace('_lower', '').strip('_')
            if quest == 'viking' and kind == '_helm' or kind == 'helm': kind = 'defence'
            names = [n for n in re.split(r'_and_|_', kind) if n in STATS]
            for n, l in zip(names, lv): r[n] = max(r.get(n, 0), l)
            if not names and lv: r['unknown'] = lv[0]
    return req

def smith_recipes(c):
    """product -> {level, bars, bar, col, slot} (the anvil menu: smithing.inv smithing_<metal><column>)"""
    pos = {}
    for name, d in c.defs['inv'].items():
        m = re.match(r'smithing_(\w+?)(\d)$', name)
        if not m: continue
        for k, v in d.items():
            sm = re.match(r'stock(\d+)$', k)
            if sm: pos[v[0].split(',')[0]] = (int(m[2]), int(sm[1]) - 1)
    out = {}
    for d in c.defs['dbrow'].values():
        if d.get('table', [''])[0] != 'smithing': continue
        row = {}
        for v in d.get('data', []):
            k, _, x = v.partition(','); row.setdefault(k, x)
        p = row.get('product')
        if not p or row.get('product_amount', '1') != '1': continue
        out[p] = {'level': num(row.get('levelrequired')), 'bars': num(row.get('bar_amount')), 'bar': row.get('bar')}
        if p in pos: out[p]['col'], out[p]['slot'] = pos[p]
    return out

def craft_recipes(c):
    out = {}
    for d in c.defs['dbrow'].values():
        if d.get('table', [''])[0] != 'craft_leather_table': continue
        row = {}
        for v in d.get('data', []):
            k, _, x = v.partition(','); row.setdefault(k, x)
        lea = row.get('leather', '').split(',')
        if row.get('product'): out[row['product']] = {'level': num(row.get('levelrequired')), 'leather': lea[0], 'n': num(lea[1] if len(lea) > 1 else 1, 1)}
    return out

# shops behind a quest-point door: the Champions' Guild (area_varrock/scripts/champions_guild.rs2 [oploc1,championdoor]:
# `if (%qp < 32)`, both ways), Scavvo's rune store and Valaine's, both upstairs
QP_GATED = {'scavvo': 32, 'valaine': 32}

def shops(c):
    """obj name -> [{npc, at, slot, stock, restock, price[, level][, qp]}] over the shop invs an npc owns (the first spawn).
    price: what the shop charges at full stock (shop.rs2 calc_shop_value with diff 0: cost * shop_sell_multiplier / 1000).
    level: the spawn's floor when not the ground; qp: the quest points its door wants (QP_GATED)."""
    owner, sell = {}, {}
    for n, d in c.defs['npc'].items():
        for p in d.get('param', []):
            k, _, v = p.partition(',')
            if k == 'owned_shop': owner.setdefault(v, n)
            if k == 'shop_sell_multiplier': sell[n] = num(v, 100)
    obj_cost = {n: num((d.get('cost') or ['0'])[0]) for n, d in c.defs['obj'].items()}
    out = {}
    for inv, npc in owner.items():
        d = c.defs['inv'].get(inv)
        sp = c.spawns['NPC'].get(npc)
        npc_id = c.id_of('npc', npc) if hasattr(c, 'id_of') else None
        if not d or not sp or npc_id is None: continue
        lvl, x, z = sp[0]
        if lvl != 0 and npc not in QP_GATED: continue
        for k, v in d.items():
            m = re.match(r'stock(\d+)$', k)
            if not m: continue
            f = v[0].split(',')
            e = {'npc': npc_id, 'at': [x, z], 'slot': int(m[1]) - 1, 'stock': num(f[1] if len(f) > 1 else 1, 1), 'restock': num(f[2] if len(f) > 2 else 0)}
            if npc in QP_GATED:
                e.update({'price': max(1, max(100, sell.get(npc, 100)) * obj_cost.get(f[0], 0) // 1000), 'level': lvl, 'qp': QP_GATED[npc]})
            out.setdefault(f[0], []).append(e)
    return out

TOOLS = {'axe': 'woodcutting', 'pickaxe': 'mining'}

def tool_of(name, d):
    """{skill, level} for a tier axe or pickaxe (bronze_axe, rune_pickaxe, ...): its `levelrequire` param is the skill level it needs"""
    m = re.fullmatch(r'(?:bronze|iron|steel|black|mithril|adamant|rune)_(axe|pickaxe)', name)
    if not m: return None
    lv = next((num(p.partition(',')[2]) for p in d.get('param', []) if p.startswith('levelrequire,')), None)
    tier = ('bronze', 'iron', 'steel', 'black', 'mithril', 'adamant', 'rune').index(name.split('_')[0])
    return None if lv is None else {'skill': TOOLS[m[1]], 'level': lv, 'tier': tier}

def main():
    c = Content(sys.argv[1] if len(sys.argv) > 1 else find_content())
    obj_id = {n: i for i, n in c.ids['obj'].items()}
    req, sm, cr, sh = requirements(c), smith_recipes(c), craft_recipes(c), shops(c)
    gear = {}
    for name, d in c.defs['obj'].items():
        wp = d.get('wearpos')
        if not wp or name not in obj_id: continue
        params = {}
        for p in d.get('param', []):
            k, _, v = p.partition(',')
            if k in BONUS: params[k] = num(v)
        e = {'name': d['name'][0] if d.get('name') else name, 'slot': wp[0], 'members': d.get('members', [''])[0] == 'yes', 'cost': num((d.get('cost') or ['0'])[0])}
        also = [d[k][0] for k in ('wearpos2', 'wearpos3') if d.get(k)]
        if also: e['also'] = also
        if params: e['bonus'] = params
        r = req.get(name)
        if r: e['req'] = r
        if name in sm: e['smith'] = {**sm[name], 'bar': obj_id.get(sm[name]['bar'])}
        if name in cr: e['craft'] = {**cr[name], 'leather': obj_id.get(cr[name]['leather'])}
        t = tool_of(name, d)
        if t: e['tool'] = t
        if name in sh: e['shops'] = sh[name]
        gear[obj_id[name]] = {'key': name, **e}
    path = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../data/gear.json'))
    json.dump({str(k): v for k, v in sorted(gear.items())}, open(path, 'w'), separators=(',', ':'))
    print(f'{len(gear)} wearables ({sum(1 for g in gear.values() if "smith" in g)} smithable, {sum(1 for g in gear.values() if "shops" in g)} in shops, '
          f'{sum(1 for g in gear.values() if "craft" in g)} craftable, {sum(1 for g in gear.values() if "tool" in g)} tools, {sum(1 for g in gear.values() if "req" in g)} with requirements) -> {path}')

if __name__ == '__main__':
    main()
