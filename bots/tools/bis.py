#!/usr/bin/env python3
"""Best-in-slot tracker (docs/toolkit/10-group-combat.md "Best in slot"). Tools only: reads bots/data/gear.json, the live swarm
state and the hiscore table; changes nothing.

  bis.py --tables [--style S]   BIS per style x slot per level bracket (1/10/20/30/40/50/60/70), markdown
  bis.py --bracket ATT STR DEF  one bracket (melee-str/melee-tank), obtainable items with sources (Smiths assumed 72)
  bis.py --ranking STYLE SLOT   top items of one style+slot with sources
  bis.py --accounts [--json]    per fighting account: BIS wearable now, what it wears, the gap (slot, item, source, cost)
  bis.py --plan [--json]        acquisition totals over all accounts: smith bars, craft materials, shop coins, quest gates

Styles (score of an item from its bonuses):
  melee-str   3*strength + best(stab,slash,crush attack) + .25*mean melee defence
  melee-tank  mean melee defence + .5*strength + .3*best attack
  melee-acc   2*best melee attack + strength + .25*mean melee defence
  ranged      rangeattack + 3*rangebonus + .25*rangedefence
  magic       magicattack + .5*magicdefence + .1*mean melee defence
Melee weapons are scaled by 5/attack speed (halberd and 2h 7, battleaxe/warhammer 6, scimitar/dagger 4, default 5).
Only items with a source in this revision count (smith / craft / shop); items with none (drops, quest rewards, spawns) are
excluded. A quest-gated item (`req.quest`) is shown as [Q:name] and counts only for accounts that did the quest.
Shop price = obj cost * the shop npc's shop_sell_multiplier / 1000 (at default stock; haggling raises it as stock falls).
Live: SWARM=swarm scripts/swarm.sh state (worn gear, quests) + scripts/db.sh (hiscore levels).
"""
import argparse, collections, json, os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '../..'))
sys.path.insert(0, HERE)

SLOTS = [('hat', 'head'), ('back', 'cape'), ('front', 'neck'), ('quiver', 'ammo'), ('righthand', 'weapon'), ('torso', 'body'),
         ('lefthand', 'shield'), ('legs', 'legs'), ('hands', 'hands'), ('feet', 'feet'), ('ring', 'ring')]
SLOTNAME = dict(SLOTS)
STYLES = ['melee-str', 'melee-tank', 'melee-acc', 'ranged', 'magic']
BRACKETS = [1, 10, 20, 30, 40, 50, 60, 70]
BARS = {2349: 'bronze', 2351: 'iron', 2353: 'steel', 2355: 'silver', 2357: 'gold', 2359: 'mithril', 2361: 'adamant', 2363: 'rune'}
MINED = {'bronze', 'iron', 'steel', 'mithril', 'adamant'}   # the Diggers mine copper/tin, iron, coal, mithril and adamantite (doc 11 slices 2 and 4)
QUEST_ALIASES = {'dragon_slayer': ('dragon_slayer', 'dragon'), 'heroes': ('heroes', 'hero'), 'legends': ('legends',),
                 'zanaris': ('zanaris', 'lostcity'), 'regicide': ('regicide',), 'viking': ('viking', 'fremennik')}
HS = {'attack': 1, 'defence': 2, 'strength': 3, 'hp': 4, 'ranged': 5, 'prayer': 6, 'magic': 7, 'crafting': 13, 'smithing': 14, 'mining': 15}


def load_gear():
    g = json.load(open(os.path.join(ROOT, 'bots/data/gear.json')))
    return {int(k): dict(v, id=int(k)) for k, v in g.items()}


def mean(*a): return sum(a) / len(a)

# attack speed in ticks by weapon name (gear.json has none; rev-274 values from memory of the 2004 tables): dps ~ 1/speed
SPEEDS = [('halberd', 7), ('maul', 7), ('2h', 7), ('battleaxe', 6), ('warhammer', 6), ('scimitar', 4), ('dagger', 4), ('claws', 4),
          ('short sword', 4), ('shortsword', 4), ('sword', 5)]

def speed(it):
    n = it['name'].lower()
    return next((v for k, v in SPEEDS if k in n), 5)


def score(it, style):
    s = _score(it, style)
    if it['slot'] == 'righthand' and style.startswith('melee') and s > 0: s *= 5 / speed(it)   # normalised to a 5-tick weapon
    return s


def _score(it, style):
    b = it.get('bonus', {}); g = lambda k: b.get(k, 0)
    att = max(g('stabattack'), g('slashattack'), g('crushattack'))
    mdef = mean(g('stabdefence'), g('slashdefence'), g('crushdefence'))
    s = g('strengthbonus')
    if style == 'melee-str': return 3 * s + att + .25 * mdef
    if style == 'melee-tank': return mdef + .5 * s + .3 * att
    if style == 'melee-acc': return 2 * att + s + .25 * mdef
    if style == 'ranged': return g('rangeattack') + 3 * g('rangebonus') + .25 * g('rangedefence')
    if style == 'magic': return g('magicattack') + .5 * g('magicdefence') + .1 * mdef
    raise ValueError(style)


def shops_of(it):
    """shop entries that really sell it: stock 0 means the shop only holds it after a player sells it there"""
    return [s for s in it.get('shops', []) if s['stock'] > 0]


def has_source(it): return bool(it.get('smith') or it.get('craft') or shops_of(it))

SMITH_MAX = None   # set for the live commands: then only items we can get now (shop, craft, smith from mined ore at our Smithing) count
def usable(it):
    if not has_source(it): return False
    if SMITH_MAX is None: return True
    return bool(shops_of(it) or it.get('craft') or feasible_smith(it, SMITH_MAX))

_names = None
def names():
    """npc id -> (name, shop sell multiplier, shop title); loaded from content once"""
    global _names
    if _names is None:
        from content import Content, find_content
        c = Content(find_content()); _names = {}
        for i, n in c.ids['npc'].items():
            d = c.defs['npc'].get(n, {}); mult = 1000; title = n
            for p in d.get('param') or []:
                p = str(p)
                if p.startswith('shop_sell_multiplier,'): mult = int(p.split(',')[1])
                if p.startswith('shop_title,'): title = p.split(',', 1)[1].rstrip('.')
            _names[i] = (n, mult, title)
    return _names


def shop_price(it):
    """cheapest (coins, shop title, stock cap, restock ticks) over the item's shops, or None"""
    best = None
    for s in shops_of(it):
        n = names().get(s['npc'], (str(s['npc']), 1000, str(s['npc'])))
        p = max(1, it['cost'] * n[1] // 1000)
        if best is None or p < best[0]: best = (p, n[2], s['stock'], s['restock'])
    return best


def feasible_smith(it, smith_max):
    sm = it.get('smith')
    return bool(sm) and sm['level'] <= smith_max and BARS.get(sm['bar'], '?') in MINED


def source(it, smith_max):
    """(type, text, coins): smith if our Smiths can make it from mined ore, else the cheapest shop, else craft, else a blocked smith"""
    sm, cr, sp = it.get('smith'), it.get('craft'), shop_price(it)
    bar = BARS.get(sm['bar'], sm['bar']) if sm else ''
    if feasible_smith(it, smith_max): return 'smith', f"smith L{sm['level']} {sm['bars']}x{bar}", 0
    if sp: return 'shop', f"shop {sp[0]}gp {sp[1]}", sp[0]
    if cr: return 'craft', f"craft L{cr['level']} {cr['n']}x leather", 0
    if sm: return 'smith*', f"smith L{sm['level']} {sm['bars']}x{bar} (blocked: " + (f"Smithing {smith_max}<{sm['level']}" if sm['level'] > smith_max else 'no ore') + ')', 0
    return 'none', '-', 0


GATED_SHOPS = {"Quatermaster's Stores": 'regicide'}   # Port Tyras (Tirannwn): behind Regicide, so its stock is quest-gated too


def shop_gate(it):
    """quest that opens the only way to buy it, if every source is a gated shop"""
    if it.get('smith') or it.get('craft') or not shops_of(it): return None
    gates = {GATED_SHOPS.get(names().get(s['npc'], ('', 0, ''))[2]) for s in shops_of(it)}
    return next(iter(gates)) if len(gates) == 1 and None not in gates else None


def wearable(it, lv, quests):
    g = shop_gate(it)
    if g and not any(quests.get(a) == 'done' for a in QUEST_ALIASES.get(g, (g,))): return False
    for k, v in it.get('req', {}).items():
        if k == 'quest':
            if not any(quests.get(a) == 'done' for a in QUEST_ALIASES.get(v, (v,))): return False
        elif lv.get(k, 1) < v: return False
    return True


def best_for(gear, style, lv, quests, slot):
    """best (score, item) for one slot among wearable items with a source; bows/two-handers compete via loadout()"""
    c = [(score(i, style), i) for i in gear.values() if i['slot'] == slot and usable(i) and wearable(i, lv, quests)
         and 'lefthand' not in i.get('also', [])]
    return max(c, key=lambda x: (x[0], x[1]['id']), default=(0, None))


def loadout(gear, style, lv, quests):
    """slot -> item for the best wearable set. Weapon: best 1h + best shield vs best two-hander/bow alone."""
    out = {}
    for slot, _ in SLOTS:
        if slot in ('righthand', 'lefthand'): continue
        s, it = best_for(gear, style, lv, quests, slot)
        if it and s > 0: out[slot] = it
    w1, sh = best_for(gear, style, lv, quests, 'righthand'), best_for(gear, style, lv, quests, 'lefthand')
    cand = [(w1[0] + max(sh[0], 0), w1[1], sh[1] if sh[0] > 0 else None)]
    for i in gear.values():
        if i['slot'] == 'righthand' and 'lefthand' in i.get('also', []) and usable(i) and wearable(i, lv, quests):
            cand.append((score(i, style), i, None))
    _, w, s = max(cand, key=lambda x: x[0])
    if w and score(w, style) > 0: out['righthand'] = w
    if s: out['lefthand'] = s
    return out


def tag(it):
    r = it.get('req', {})
    return f"{it['name']}" + (f"[Q:{r['quest']}]" if 'quest' in r else '')


# ---- live data ----
def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, cwd=ROOT, **kw)


def live_state():
    out = sh(['scripts/swarm.sh', 'state'], env=dict(os.environ, SWARM='swarm'))
    try: return json.loads(out.stdout)
    except ValueError: sys.exit('swarm state unreadable: ' + out.stderr[:200])


def hiscores(bot_names, types):
    users = {n: n.lower().replace(' ', '_') for n in bot_names}
    inl = ','.join(f"'{u}'" for u in users.values())
    q = f"select a.username,h.type,h.level from hiscore h join account a on a.id=h.account_id where a.username in ({inl}) and h.type in ({','.join(map(str, types))})"
    res = collections.defaultdict(dict)
    for line in sh(['scripts/db.sh', '-N', '-e', q]).stdout.splitlines():
        p = [x.strip() for x in line.strip('| ').split('|')]   # db.sh forces --table
        if len(p) == 3 and p[1].isdigit(): res[p[0]][int(p[1])] = int(p[2])
    return {n: res.get(u, {}) for n, u in users.items()}


def smiths_max(st):
    sm = [b['name'] for b in st['fleet']['bots'] if b['job'] == 'Smith']
    hs = hiscores(sm, [HS['smithing']])
    return max([h.get(HS['smithing'], 1) for h in hs.values()] or [1]), len(sm)


def accounts(st, gear, smith_max):
    steels = [b for b in st['bots'] if b['job'] == 'Duelist']
    hs = hiscores([b['name'] for b in steels], list(HS.values()))
    rows = []
    for b in sorted(steels, key=lambda b: b['name']):
        h = hs[b['name']]; lv = {k: h.get(t, 1) for k, t in HS.items()}
        style = 'melee-str'
        global SMITH_MAX
        SMITH_MAX = smith_max; qd = b.get('quests', {})
        best = loadout(gear, style, lv, qd)
        SMITH_MAX = None
        dream = loadout(gear, style, lv, qd)                       # any source, incl. smith we can't do yet
        SMITH_MAX = smith_max
        unlock = loadout(gear, style, lv, dict(qd, **{q: 'done' for q in sum(QUEST_ALIASES.values(), ())}))
        worn = {}
        for iid, _ in b['worn']:
            it = gear.get(iid)
            if it: worn.setdefault(it['slot'], it)
        gaps = []
        for slot, _ in SLOTS:
            bi, wi = best.get(slot), worn.get(slot)
            ws = score(wi, style) if wi else 0
            if bi and score(bi, style) > ws + 1e-9 and (not wi or wi['id'] != bi['id']):
                t, txt, coins = source(bi, smith_max)
                gaps.append({'slot': SLOTNAME[slot], 'item': bi['name'], 'id': bi['id'], 'type': t, 'source': txt, 'coins': coins,
                             'quest': bi.get('req', {}).get('quest'), 'has': wi['name'] if wi else None})
        later = []
        for slot, _ in SLOTS:
            for kind, d in (('smith', dream), ('quest', unlock)):
                di, bi = d.get(slot), best.get(slot)
                if di and (not bi or di['id'] != bi['id']) and score(di, style) > (score(bi, style) if bi else 0) + 1e-9:
                    t, txt, _ = source(di, smith_max)
                    later.append({'slot': SLOTNAME[slot], 'item': di['name'], 'id': di['id'], 'why': kind, 'source': txt,
                                  'quest': di.get('req', {}).get('quest') or shop_gate(di)})
        SMITH_MAX = None
        rows.append({'name': b['name'], 'style': style, 'lv': {k: lv[k] for k in ('attack', 'strength', 'defence', 'prayer')},
                     'worn': {SLOTNAME[s]: i['name'] for s, i in worn.items()}, 'best': {SLOTNAME[s]: i['name'] for s, i in best.items()},
                     'gaps': gaps, 'later': later})
    return rows


# ---- output ----
def cmd_tables(gear, style_arg):
    allq = {q: 'done' for q in sum(QUEST_ALIASES.values(), ())}
    for style in ([style_arg] if style_arg else STYLES):
        print(f"\n### {style}\n\n| slot | " + ' | '.join(f'L{b}' for b in BRACKETS) + ' |\n|---|' + '---|' * len(BRACKETS))
        cols = []
        for b in BRACKETS:
            lv = {k: b for k in ('attack', 'defence', 'strength', 'ranged', 'magic')}
            cols.append((loadout(gear, style, lv, {}), loadout(gear, style, lv, allq)))
        for slot, nm in SLOTS:
            cells = []
            for plain, aq in cols:
                p, a = plain.get(slot), aq.get(slot)
                c = p['name'] if p else '-'
                if a and (not p or a['id'] != p['id']): c += f" (Q: {a['name']})"
                cells.append(c)
            if any(c != '-' for c in cells): print(f"| {nm} | " + ' | '.join(cells) + ' |')


def cmd_bracket(gear, a, st, d, smith_max):
    """one bracket (attack, strength, defence; ranged/magic 1), obtainable items only, with sources"""
    global SMITH_MAX
    SMITH_MAX = smith_max; lv = {'attack': a, 'strength': st, 'defence': d, 'ranged': 1, 'magic': 1}
    print(f"Attack {a}, Strength {st}, Defence {d}; no quests; Smiths max Smithing {smith_max}\n\n| slot | " + ' | '.join(STYLES[:2]) + ' |\n|---|---|---|')
    ls = {s_: loadout(gear, s_, lv, {}) for s_ in STYLES[:2]}
    for slot, nm in SLOTS:
        cells = [f"{ls[s_][slot]['name']} ({source(ls[s_][slot], smith_max)[1]})" if slot in ls[s_] else '-' for s_ in STYLES[:2]]
        if any(c != '-' for c in cells): print(f"| {nm} | " + ' | '.join(cells) + ' |')


def cmd_ranking(gear, style, slotname):
    slot = next(s for s, n in SLOTS if n == slotname)
    for i in sorted((i for i in gear.values() if i['slot'] == slot and has_source(i)), key=lambda i: -score(i, style))[:12]:
        print(f"{score(i, style):6.1f}  {tag(i):32} req {i.get('req', {})}  {source(i, 99)[1]}")


def cmd_accounts(rows, st, as_json, smith_max, nsm):
    jobs = collections.Counter(b['job'] for b in st['fleet']['bots']); jobs.update(b['job'] for b in st['bots'])
    other = {k: v for k, v in sorted(jobs.items()) if k != 'Duelist'}
    if as_json: print(json.dumps({'accounts': rows, 'other_jobs': other, 'smith_max': smith_max}, indent=1)); return
    print(f"# Steels (melee-str); our Smiths: {nsm}, max Smithing {smith_max}; mined ores: {sorted(MINED)}")
    for r in rows:
        l = r['lv']; later = ', '.join(f"{x['item']}" + (f"[{x['quest']}]" if x['quest'] else '') for x in r['later'])
        g = '; '.join(f"{x['slot']}: {x['item']}" + (f"[Q:{x['quest']}]" if x['quest'] else '') + f" <{x['source']}>"
                                  + (f" (has {x['has']})" if x['has'] else '') for x in r['gaps']) or 'none'
        g += f" | later: {later}" if later else ''
        print(f"{r['name']} A{l['attack']} S{l['strength']} D{l['defence']} P{l['prayer']} | wears {', '.join(r['worn'].values()) or '-'} | gap: {g}")
    print('# other accounts by job (not fighters; no style assumed): ' + ', '.join(f'{k} {v}' for k, v in other.items()))


def plan(rows, gear):
    items = collections.Counter(); kind = {}
    for r in rows:
        for g in r['gaps']: items[g['id']] += 1; kind[g['id']] = g['type']
    smith = collections.defaultdict(lambda: [0, collections.Counter()]); craft = collections.Counter(); shop = {}; quest = collections.Counter()
    for iid, n in items.items():
        it = gear[iid]; q = it.get('req', {}).get('quest'); sm, cr = it.get('smith'), it.get('craft')
        t = kind[iid]
        if t in ('smith', 'smith*'):
            bar = BARS.get(sm['bar'], sm['bar'])
            smith[bar][0] += sm['bars'] * n; smith[bar][1][f"{it['name']} L{sm['level']}"] += n
        elif t == 'craft': craft[f"{it['name']} (L{cr['level']}, {cr['n']}x leather {cr['leather']})"] += n
        elif t == 'shop':
            sp = shop_price(it)
            d = shop.setdefault(sp[1], {'coins': 0, 'items': collections.Counter(), 'stock': {}})
            d['coins'] += sp[0] * n; d['items'][it['name']] += n; d['stock'][it['name']] = f"stock {sp[2]}, +1 per {sp[3]} ticks = {max(0, n - sp[2]) * sp[3] * 0.6 / 3600:.0f}h to fill"
    later = collections.defaultdict(collections.Counter)
    for r in rows:
        for l in r['later']: later[l['why']][(l['item'], l['slot'], l['quest'] or '', l['source'])] += 1
    lb = collections.defaultdict(lambda: [0, collections.Counter()])
    for (name, slot, q, src), n in later['smith'].items():
        it = next(i for i in gear.values() if i['name'] == name and i['slot'] in [x for x, _ in SLOTS] and i.get('smith'))
        bar = BARS.get(it['smith']['bar'], it['smith']['bar']); lb[bar][0] += it['smith']['bars'] * n; lb[bar][1][f"{name} L{it['smith']['level']}"] += n
    quest_next = {f"{n} ({slot}) needs {q}: {src}": c for (n, slot, q, src), c in later['quest'].items()}
    return {'later_smith': {b: {'bars': v[0], 'items': dict(v[1])} for b, v in lb.items()}, 'later_quest': quest_next,
            'items': {gear[i]['name']: n for i, n in items.items()}, 'smith': {b: {'bars': v[0], 'items': dict(v[1])} for b, v in smith.items()},
            'craft': dict(craft), 'shop': {k: {'coins': v['coins'], 'items': dict(v['items']), 'stock_cap': v['stock']} for k, v in shop.items()},
            }


def cmd_plan(rows, gear, as_json, smith_max):
    p = plan(rows, gear)
    if as_json: print(json.dumps(p, indent=1)); return
    print(f"# Acquisition plan for {len(rows)} Steels (BIS wearable now, missing); Smiths max Smithing {smith_max}")
    print(f"items: {sum(p['items'].values())} pieces, {len(p['items'])} kinds")
    for b, v in p['smith'].items():
        ok = 'mined today' if b in MINED else 'NO ORE: needs coal' + ('' if b == 'steel' else f' + {b} ore')
        print(f"smith {b}: {v['bars']} bars [{ok}]: " + ', '.join(f'{n} x{c}' for n, c in v['items'].items()))
    for k, c in p['craft'].items(): print(f"craft: {k} x{c}")
    tot = 0
    for s, v in p['shop'].items():
        tot += v['coins']; print(f"shop {s}: {v['coins']} gp: " + ', '.join(f"{n} x{c} ({v['stock_cap'][n]})" for n, c in v['items'].items()))
    print(f"shop total: {tot} gp")
    print('# next tier, not obtainable today (account count = how many Steels would swap to it now):')
    for b, v in p['later_smith'].items():
        print(f"smith {b} (blocked): {v['bars']} bars: " + ', '.join(f'{n} x{c}' for n, c in v['items'].items()))
    for k, c in p['later_quest'].items(): print(f"quest gate: {k} x{c}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--tables', action='store_true'); ap.add_argument('--accounts', action='store_true'); ap.add_argument('--plan', action='store_true')
    ap.add_argument('--bracket', nargs=3, type=int, metavar=('ATT', 'STR', 'DEF'))
    ap.add_argument('--ranking', nargs=2, metavar=('STYLE', 'SLOT')); ap.add_argument('--style'); ap.add_argument('--json', action='store_true')
    a = ap.parse_args(); gear = load_gear()
    if a.tables: cmd_tables(gear, a.style)
    if a.bracket: cmd_bracket(gear, *a.bracket, smith_max=72)
    if a.ranking: cmd_ranking(gear, *a.ranking)
    if a.accounts or a.plan:
        st = live_state(); smith_max, nsm = smiths_max(st); rows = accounts(st, gear, smith_max)
        if a.accounts: cmd_accounts(rows, st, a.json, smith_max, nsm)
        if a.plan: cmd_plan(rows, gear, a.json, smith_max)
    if not (a.tables or a.accounts or a.plan or a.ranking or a.bracket): ap.print_help()


if __name__ == '__main__': main()
