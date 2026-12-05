#!/usr/bin/env python3
"""Best-XP/h table: the theoretical best method for every skill at every level band, and the best one our fleet can run.

    bots/tools/xph-table.py                    # every skill, bands 1,10,20..90,99
    bots/tools/xph-table.py --skill mining     # one skill (name or prefix)
    bots/tools/xph-table.py --level 70         # one level instead of the bands (any skill filter still applies)
    bots/tools/xph-table.py --json             # machine-readable (all methods' rates per band too)
    bots/tools/xph-table.py --methods mining   # every method of a skill with its rate at each band
    bots/tools/xph-table.py --assumptions      # the hand-entered constants and which rows are assumed
    bots/tools/xph-table.py --live             # also run xph.py (live cluster) and print theoretical-vs-live for gather jobs

Model (all per player, per hour = 6000 ticks of 600 ms; the engine tick is `World` cycle = 600 ms):
    xp/h = 6000 / (ticks per item) * xp per item
    ticks per item = attempt period / P(success) + node-change overhead + drop-or-bank overhead (the better of the two)
Where the formula comes from content it is data-driven: `stat_random(stat, low, high)` is the engine's
`floor(low*(99-L)/98) + floor(high*(L-1)/98) + 1 > random(256)` (PlayerOps.ts STAT_RANDOM), and every
level / xp / success pair / respawn comes from the .dbrow / .obj / .struct files through bots/tools/content.py. xp in
scripts is tenths of an xp point; this tool prints real xp. "src" on each method says `content` (numbers read from the
scripts), `model` (a formula over content numbers), or `assumed` (hand-entered: delays the scripts don't pin down, trip
lengths, locations). The assumptions live in A (constants) and in the `# ASSUMED` comments.

"Theoretical best" = the best method the level allows with unlimited supply and the best tool the level allows, even if it
is supply-limited (bars, logs, bones, herbs). The bottleneck column names the limit. "Fleet" = the best method the fleet
can run today (status run/can; tools = the bronze axe every Woodcutter holds and the Diggers' measured pickaxe mix, FLEET_PICK_PERIOD), marked
`run` (a job does it now), `can` (the toolkit could, needs a site/desk entry or supply), never `no` (blocked, not picked).
"""
import argparse, collections, json, math, os, re, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from content import Content, find_content

TICKS_H = 6000                      # 3600 s / 0.6 s
BANDS = [1, 10, 20, 30, 40, 50, 60, 70, 80, 90, 99]

# ---- hand-entered constants (ASSUMED unless noted) --------------------------------------------------------------
A = dict(
    RETARGET=2.0,       # ticks to click the next tree/rock after one is gone (adjacent node)                    ASSUMED
    DROP_T=0.5,         # ticks per item to drop a full pack (ops are batched by the client; fleet gather drops)   ASSUMED
    BANK_RT=8.0,        # ticks to open a bank and deposit/withdraw a pack when the bank is beside the work          ASSUMED
    WALK_TPT=1.5,       # tiles per tick when running a trip                                                          ASSUMED (docs/CURRICULUM.md: 1.26 at agility 99 incl. energy)
    INV=28,             # pack size (27 when a tool rides in it)
    PP_T=2.0,           # ticks per pickpocket attempt, standing adjacent (op + p_delay(0))                          ASSUMED from thieving.rs2
    COOK_T=3.0,         # ticks per raw item cooked (p_delay(1)=2 + re-trigger)                                       ASSUMED from cooking.rs2
    FLETCH_T=2.0,       # ticks per cut / string (cut_logs.rs2 %action_delay = +2)                                    content
    GEM_T=3.0,          # ticks per gem cut                                                                           ASSUMED
    LEATHER_T=2.0,      # ticks per leather item (leather.rs2 weakqueue +2)                                           content
    SMELT_T=4.0,        # ticks per bar at the furnace (smelting.rs2 weakqueue 4 after the first)                    content
    ANVIL_T=5.0,        # ticks per anvil item (smithing_anvil p_delay(1)+p_delay(2) = 2+3)                           content
    SUPERHEAT_T=3.0,    # superheat: p_delay(1)=2 + 1                                                                 ASSUMED (unverified spell cooldown)
    SPELL_T=5.0,        # other spells, ticks per cast                                                                ASSUMED (2004 spell speed)
    ALCH_T=6.0,         # alchemy: p_delay(3) + p_delay(1) in alchemy.rs2 = 4 + 2                                    content
    BURY_T=2.0,         # ticks per bone buried (bury_bone.rs2 p_delay(0)=1, plus the click)                          ASSUMED
    BONES_H=60,         # bones a fleet combatant drops per hour (a kill a minute: combat-model.py kill 30-60 s)       ASSUMED
    BREW_T=2.0,         # ticks per herblore mix (no delay in herblore.rs2: one click per mix)                       ASSUMED
    RC_CYCLE=7.0,       # ticks per trade-fed craft: land + craft in one tick, then p_delay(3), request, accept, confirm (army::IDEAL_CYCLE; MEASURED 2026-12-01)
    RC_LOAD=27,         # essence per load: the rune stack takes the 28th slot (every RATE line says 27)                content
    FIRE_T=4.0,         # ticks per tinderbox attempt (firemaking.rs2 %action_delay + 4)                              content
    ATK_T=4.0,          # melee/ranged attack speed in ticks                                                           ASSUMED (scimitar / shortbow)
    HIT_P=0.8,          # chance to hit a weak-defence monster                                                         ASSUMED (combat-model.py CAL 0.8)
    UPTIME=0.8,         # share of time fighting (combat-model.py: duel/respawn/food gaps)                             MEASURED docs/COMBAT.md
)

def chance(level, low, high):
    """The engine's stat_random: P(success)."""
    l = min(level, 99)
    v = (low * (99 - l)) // 98 + (high * (l - 1)) // 98 + 1
    return min(v, 256) / 256.0

def trip_ticks(tiles):
    return 2 * tiles / A['WALK_TPT'] + A['BANK_RT']

# ---- content ----------------------------------------------------------------------------------------------------
C = None
def content():
    global C
    if C is None: C = Content(find_content())
    return C

def dbrows(table):
    out = []
    for name, d in content().defs['dbrow'].items():
        if d.get('table', [''])[0] == table:
            row = collections.defaultdict(list); row['_row'] = name
            for v in d.get('data', []):
                k, _, rest = v.partition(','); row[k].append(rest)
            out.append(row)
    return out

def one(row, k, default=None):
    v = row.get(k)
    return v[0] if v else default

def ints(s): return [int(x) for x in s.split(',')]

def struct_params(path_glob_dir, name):
    d = {}
    for dp, _, fns in os.walk(os.path.join(content().scripts, path_glob_dir)):
        for fn in fns:
            if not fn.endswith('.struct'): continue
            cur = None
            for line in open(os.path.join(dp, fn), errors='replace'):
                m = re.match(r'^\[([^\]]+)\]', line)
                if m: cur = m[1]; continue
                if cur == name and line.startswith('param='):
                    k, _, v = line.strip()[6:].partition(','); d[k] = v
    return d

# ---- the Method record ------------------------------------------------------------------------------------------
class Method:
    def __init__(self, skill, name, lvl, loc, req, rate, fleet, bottleneck, src, supply=None, fleet_rate=None, note=''):
        self.skill, self.name, self.lvl, self.loc, self.req = skill, name, lvl, loc, req
        self.rate, self.fleet, self.bottleneck, self.src, self.supply = rate, fleet, bottleneck, src, supply
        self.fleet_rate, self.note = fleet_rate, note   # fleet_rate(L) overrides rate(L) for the fleet column (bronze tools, ...)
    def xph(self, L, fleet=False):
        f = self.fleet_rate if (fleet and self.fleet_rate) else self.rate
        return f(L)
    def supply_text(self, L):
        return self.supply(L) if callable(self.supply) else (self.supply or '')

METHODS = []
def add(*a, **k): METHODS.append(Method(*a, **k))

# ---- gather skills (woodcutting, mining, fishing) --------------------------------------------------------------
def gather_xph(per_attempt_period, p, xp_item, deplete, respawn, nodes, bank_tiles=None, drop=True, extra=0.0, load=A['INV']):
    """xp/h for a gather loop. deplete = P(node gone after an item); respawn in ticks; nodes = nodes in reach."""
    if p <= 0: return 0.0
    t_item = per_attempt_period / p + deplete * A['RETARGET'] + extra
    over_drop = A['DROP_T']
    over_bank = (trip_ticks(bank_tiles) / load) if bank_tiles is not None else 1e9
    t = t_item + (min(over_drop, over_bank) if drop else over_bank)
    rate = TICKS_H / t * xp_item
    if nodes and respawn and deplete > 0:        # a node lasts 1/deplete items, then respawn ticks
        life = (1 / deplete)
        cap_items = nodes * life * TICKS_H / (life * per_attempt_period / p + respawn)
        rate = min(rate, cap_items * xp_item)
    return rate

def build_woodcutting():
    axes = {}
    for r in dbrows('woodcutting_trees'):
        for s in r.get('successchance', []):
            a, lo, hi = s.split(','); axes.setdefault(one(r, 'tree'), {})[a] = (int(lo), int(hi))
    # no Woodcutting level gate on axes in this content (woodcut.rs2 comments: 2004 had none): the rune axe works at 1.
    info = {   # row -> (display, location, bank tiles, fleet status, fleet note)
        'normal_tree_table': ('Normal tree', 'any (Lumbridge / Draynor / Varrock west)', 12, 'run', 'trees_normal'),
        'oak_tree_table': ('Oak', 'Lumbridge west / Draynor / Varrock', 15, 'run', 'trees_oak'),
        'willow_tree_table': ('Willow', 'Draynor Village (bank 20 tiles) / Catherby / Port Sarim', 20, 'run', 'trees_willow'),
        'maple_tree_table': ("Maple", "Seers' Village (bank 25 tiles) / Catherby; members", 25, 'can', 'needs a wc site entry; Seers is on webwalk'),
        'yew_tree_table': ("Yew", "Seers' Village / Catherby / Edgeville / Varrock Palace; members", 18, 'can', 'needs a wc site entry'),
        'magic_tree_table': ("Magic tree", "Sorcerers' Tower / Seers' Village; members", 30, 'can', 'needs a wc site entry'),
    }
    for r in dbrows('woodcutting_trees'):
        key = r['_row']
        if key not in info: continue
        disp, loc, bt, fl, fnote = info[key]
        lvl = int(one(r, 'levelrequired')); xp = int(one(r, 'productexp')) / 10.0
        respawn = int(one(r, 'respawnrate')); depl = 1.0 if respawn == 0 else 1 / 8
        if respawn == 0: respawn = 160                       # normal trees: 120 + random(80), woodcut.rs2
        tree = one(r, 'tree'); ax = axes[tree]
        def mk(tool, ax=ax, xp=xp, depl=depl, respawn=respawn, bt=bt, lvl=lvl):
            lo, hi = ax[tool]
            return lambda L: gather_xph(4, chance(L, lo, hi), xp, depl, respawn, 8, bt)
        add('woodcutting', f'{disp} (power-chop, drop)', lvl, loc, 'axe' + ('; members' if lvl >= 45 else ''), mk('rune_axe'), fl,
            f'success roll (1 log per {4/ max(chance(99,*ax["rune_axe"]),1e-9):.0f}t at 99)' if lvl >= 60 else ('tree respawn / one-log trees' if depl == 1 else 'success roll'),
            'content', fleet_rate=mk('bronze_axe'), note=fnote)

# Fleet tools measured with `swarm.sh state` (inv + worn of online bots, 2026-11-22): Woodcutters 104/104 bronze axe;
# Diggers 17 bronze, 2 steel, 12 mithril, 14 adamant pickaxe (1 none). Period = mining_rate + 1 (bronze 8, steel 6, mithril 5,
# adamant 4): mean 5.9, so the fleet mining model uses 6. Woodcutting keeps the bronze axe.
FLEET_PICK_PERIOD = 6

def build_mining():
    picks = []
    for name, d in content().defs['obj'].items():
        ps = {p.split(',')[0]: p.split(',')[1] for p in d.get('param', []) if ',' in p}
        if 'mining_rate' in ps: picks.append((int(ps.get('levelrequire', 0)), int(ps['mining_rate']) + 1, name))
    picks.sort()
    def period(L, fleet):
        if fleet: return FLEET_PICK_PERIOD         # the Diggers' pickaxe mix measured live (see FLEET_PICK_PERIOD)
        return min(per for lv, per, _ in picks if lv <= L)       # the best pickaxe the level allows
    info = {
        'copper_rock_table': ('Copper', 'Lumbridge swamp / Rimmington / Varrock SE', 'run', 12, 5),
        'tin_rock_table': ('Tin', 'Lumbridge swamp / Rimmington / Varrock SE', 'run', 12, 5),
        'clay_rock_table': ('Clay', 'Rimmington / Barbarian Village', 'can', 15, 5),
        'iron_rock_table': ('Iron', 'Rimmington / Al Kharid / Mining Guild (60) / Varrock SE', 'run', 15, 6),
        'silver_rock_table': ('Silver', 'Al Kharid / Shilo / Rellekka', 'can', 25, 3),
        'coal_rock_table': ('Coal', 'Barbarian Village / Lumbridge swamp / Mining Guild (Mining 60)', 'run', 20, 8),
        'gold_rock_table': ('Gold', 'Rimmington / Crafting Guild (Crafting 40) / Karamja', 'can', 25, 3),
        'mithril_rock_table': ('Mithril', 'Lumbridge swamp / Mining Guild (60) / Dwarven mine; members', 'run', 20, 4),
        'adamantite_rock_table': ('Adamantite', 'Lumbridge swamp / Mining Guild (60) / Dwarven mine; members', 'can', 20, 3),
        'runite_rock_table': ('Runite', "Wilderness (Lava Maze, runite crag), Heroes' Guild; members", 'can', 25, 2),
    }
    for r in dbrows('mining_table'):
        key = r['_row']
        if key not in info: continue
        disp, loc, fl, bt, nodes = info[key]
        lvl = int(one(r, 'rock_level')); xp = int(one(r, 'rock_exp')) / 10.0
        lo, hi = ints(one(r, 'rock_successchance')); respawn = int(one(r, 'rock_respawnrate') or 0)
        def mk(fleet, lo=lo, hi=hi, xp=xp, respawn=respawn, bt=bt, nodes=nodes):
            return lambda L: gather_xph(period(L, fleet), chance(L, lo, hi), xp, 1.0, respawn, nodes, bt, extra=1.0)  # +1t: p_delay(0) on a success
        mining_guild = 'Mining Guild (Mining 60)' in loc
        bn = f'rock respawn: {respawn}t, ~{nodes} rocks in reach' if respawn >= 100 else 'success roll + rock respawn'
        add('mining', f'{disp} (power-mine, drop)', lvl, loc, 'pickaxe' + ('; members' if key in ('mithril_rock_table', 'adamantite_rock_table', 'runite_rock_table', 'gold_rock_table') else ''),
            mk(False), fl, bn, 'content', fleet_rate=mk(True),
            note={'run': 'fleet Digger site', 'can': 'needs a mine site entry'}[fl])

FISH_LV = {'shrimps': 1, 'anchovies': 15, 'sardine': 5, 'herring': 10, 'trout': 20, 'salmon': 30, 'pike': 25, 'tuna': 35,
           'lobster': 40, 'swordfish': 50, 'shark': 76}
def build_fishing():
    def fs(n):
        p = struct_params('skill_fishing', f'fishing_struct_{n}')
        return int(p['productexp']) / 10.0, int(p['success_low']), int(p['success_high']), FISH_LV[n]
    spots = [  # name, fish rolled in order (first success wins), loc, req, fleet, note, bank tiles
        ('Net: shrimps/anchovies', ['anchovies', 'shrimps'], 'Rimmington / Draynor / Al Kharid', 'small fishing net', 'run', 'fleet Fisher site fish_rimmington', 8),
        ('Bait: herring/sardine', ['herring', 'sardine'], 'Barbarian Village / Lumbridge swamp / Draynor', 'rod + fishing bait', 'can', 'rod + bait supply, no Fisher variant', 15),
        ('Fly: salmon/trout', ['salmon', 'trout'], 'Barbarian Village (bank 30 tiles) / Shilo / Seers', 'fly rod + feathers', 'can', 'rod + feather supply; spot is on webwalk', 30),
        ('Bait: pike', ['pike'], 'Barbarian Village / Lumbridge swamp', 'rod + fishing bait', 'can', 'rod + bait supply', 15),
        ('Harpoon: swordfish/tuna', ['swordfish', 'tuna'], 'Catherby (bank 6 tiles) / Fishing Guild (68); members', 'harpoon; members', 'can', 'needs a fish site entry + harpoon', 6),
        ('Cage: lobster', ['lobster'], 'Catherby / Karamja / Fishing Guild; members', 'lobster pot; members', 'can', 'needs a site entry + pot', 6),
        ('Harpoon: shark', ['shark'], 'Fishing Guild (Fishing 68); members', 'harpoon; Fishing Guild entry (68)', 'can', 'needs a site entry', 6),
    ]
    PERIOD = 5   # fishing.rs2: %action_delay = map_clock+4 then a roll every attempt => one roll per 5 ticks (freshfish.rs2 matches 1:1 to a video)
    for name, fish, loc, req, fl, fnote, bt in spots:
        data = [fs(f) for f in fish]
        lvl = min(d[3] for d in data)
        def rate(L, data=data, bt=bt):
            xp_att = 0.0; p_none = 1.0; p_any = 0.0
            for xp, lo, hi, lv in data:
                if L < lv: continue
                p = chance(L, lo, hi); xp_att += p_none * p * xp; p_any += p_none * p; p_none *= (1 - p)
            if p_any == 0: return 0.0
            return gather_xph(PERIOD, p_any, xp_att / p_any, 0.0, 0, 0, bt)
        eat = 'consumes 1 feather per catch' if 'feather' in req else ('consumes 1 bait per catch' if 'bait' in req else '')
        add('fishing', name + ' (power-fish, drop)', lvl, loc, req, rate, fl,
            'success roll (one roll per 5t)' + ('; ' + eat if eat else ''), 'content', note=fnote)

# ---- thieving ---------------------------------------------------------------------------------------------------
def build_thieving():
    place = {
        'pickpocket_man': ('Man/Woman', 'Lumbridge / Varrock / Draynor', 'run'),
        'pickpocket_farmer': ('Farmer', 'Draynor / Lumbridge farms', 'can'),
        'pickpocket_warrior': ('Al-Kharid warrior', 'Al Kharid', 'can'),
        'pickpocket_rogue': ('Rogue', "Rogues' Castle (Wilderness)", 'can'),
        'pickpocket_guard': ('Guard', 'Falador / Varrock / Ardougne', 'can'),
        'pickpocket_viking': ('Fremennik citizen', 'Rellekka (Viking market)', 'can'),
        'pickpocket_knight_of_ardougne': ('Knight of Ardougne', 'East Ardougne (Plague City for entry)', 'can'),
        'pickpocket_watchman': ('Watchman', 'Yanille', 'can'),
        'pickpocket_paladin': ('Paladin', 'East Ardougne castle', 'can'),
        'pickpocket_gnome': ('Gnome', 'Gnome Stronghold', 'can'),
        'pickpocket_hero': ('Hero', "Heroes' Guild (Heroes' Quest)", 'no'),
    }
    for r in dbrows('pickpocket'):
        key = r['_row']
        if key not in place: continue
        disp, loc, fl = place[key]
        lvl = int(one(r, 'level')); xp = int(one(r, 'experience')) / 10.0
        lo, hi = ints(one(r, 'success_chance')); stun = int(one(r, 'stun_ticks')); dmg = int(one(r, 'stun_damage'))
        def rate(L, lo=lo, hi=hi, xp=xp, stun=stun):
            p = chance(L, lo, hi)
            return TICKS_H * p * xp / (A['PP_T'] + (1 - p) * stun)
        add('thieving', f'Pickpocket {disp}', lvl, loc, 'food' if dmg > 1 else 'none', rate, fl,
            (lambda L, lo=lo, hi=hi, dmg=dmg, stun=stun: f'success roll + {stun}t stun; FOOD: {TICKS_H/(A["PP_T"]+(1-chance(L,lo,hi))*stun)*(1-chance(L,lo,hi))*dmg:.0f} hp/h lost ({dmg} hp a fail; Lumbridge death-heal does not exist elsewhere)'), 'content',
            note=('fleet Thief job (men/women only)' if fl == 'run' else 'Thief job targets Lumbridge men; needs a site entry + food' if fl == 'can' else 'quest-gated'))

# ---- cooking ----------------------------------------------------------------------------------------------------
def build_cooking():
    fleet_run = {'raw_shrimp', 'raw_anchovies'}    # what the Rimmington net Fishers catch: the only raw food any fleet job produces
    for r in dbrows('cooking_generic'):
        unc = one(r, 'uncooked') or ''
        if not unc.startswith('raw_') or unc in ('raw_oomlie', 'raw_lava_eel', 'raw_giant_carp'): continue
        lvl = int(one(r, 'levelrequired') or 1); xp = int(one(r, 'experience') or 0) / 10.0
        if xp <= 0: continue
        lo, hi = ints(one(r, 'successchance'))
        rng = one(r, 'successchance_range'); lo2, hi2 = ints(rng) if rng else (lo, hi)
        def rate(L, lo=lo, hi=hi, lo2=lo2, hi2=hi2, xp=xp):
            p = max(chance(L, lo, hi), chance(L, lo2, hi2))      # range when it is better (fire otherwise)
            t = A['COOK_T'] + A['BANK_RT'] / A['INV']
            return TICKS_H / t * p * xp
        nm = (one(r, 'cooked') or unc).replace('_', ' ')
        fl = 'run' if unc in fleet_run else 'no'
        add('cooking', f'Cook {nm}', lvl, 'range: Lumbridge castle / Rimmington / Al Kharid; Cooking Guild (32)', 'raw food' , rate, fl,
            'raw-food supply (1 fisher feeds ~1/5 of a cook)', 'content+assumed', supply=lambda L: f'{TICKS_H/(A["COOK_T"]+0.3):.0f} raw/h',
            note='fleet Cook job at Rimmington' if fl == 'run' else 'no input: no fleet job produces this raw food')

# ---- firemaking -------------------------------------------------------------------------------------------------
def build_firemaking():
    for name in ('logs', 'oak_logs', 'willow_logs', 'maple_logs', 'yew_logs', 'magic_logs'):
        ps = {p.split(',')[0]: p.split(',')[1] for p in content().defs['obj'][name].get('param', []) if ',' in p}
        lvl = int(ps['levelrequire']); xp = int(ps['productexp']) / 10.0
        def rate(L, xp=xp):
            p = chance(L, 64, 512)
            return TICKS_H / (A['FIRE_T'] / p + A['BANK_RT'] / A['INV']) * xp
        fl = 'run' if name == 'logs' else ('can' if name in ('oak_logs', 'willow_logs') else 'no')    # inputs: normal/oak/willow logs only
        add('firemaking', f'Burn {name.replace("_", " ")} in a line', lvl, 'a long clear row beside a bank (Varrock east / Draynor / Seers)', 'tinderbox', rate, fl,
            'log supply (a woodcutter ~600 logs/h feeds <1/2 of a burner)', 'content', supply=lambda L: '~1,300 logs/h',
            note='quest trainer burns normal logs' if fl == 'run' else 'needs the woodcutters\' logs delivered' if fl == 'can' else 'no input: nobody chops these logs')

# ---- fletching --------------------------------------------------------------------------------------------------
def build_fletching():
    for r in dbrows('fletch_bow_table'):
        log = (one(r, 'log') or '').replace('_', ' ')
        for fld, kind in (('shortbow', 'shortbow'), ('longbow', 'longbow')):
            v = one(r, fld)
            if not v: continue
            nm, lv, ex = v.split(','); lvl = int(lv); xp = int(ex) / 10.0
            def rate(L, xp=xp):
                return TICKS_H / (A['FLETCH_T'] + A['BANK_RT'] / A['INV']) * xp
            fl = 'run' if log == 'logs' else ('can' if log in ('oak logs', 'willow logs') else 'no')
            add('fletching', f'Cut {nm.replace("_", " ")} (u)', lvl, 'beside a bank / the Varrock knife desk', 'knife', rate, fl,
                f'{log} supply (~1,500 cuts/h per fletcher)', 'content',
                supply=lambda L: f'{TICKS_H/(A["FLETCH_T"]+0.3):.0f} logs/h', note='Cutler desk exists (knives, shafts)' if fl == 'run' else 'needs the woodcutters\' logs' if fl == 'can' else 'no input: nobody chops these logs')
    for r in dbrows('fletching_table'):
        k = r['_row']
        if not k.startswith('stringing_'): continue
        lvl = int(one(r, 'level')); xp = float(one(r, 'experience')) / 10.0
        it = (one(r, 'item') or k).replace('_', ' ')
        def rate(L, xp=xp):
            return TICKS_H / (A['FLETCH_T'] + A['BANK_RT'] / (A['INV'] / 2)) * xp      # 14 bows + 14 strings per pack
        add('fletching', f'String {it}', lvl, 'beside a bank', 'bowstrings (flax: spinning)', rate, 'no',
            'bowstring supply (no flax/spinning pipeline)', 'content', supply=lambda L: f'{TICKS_H/(A["FLETCH_T"]+0.6):.0f} strings/h', note='no bowstring source')

# ---- crafting ---------------------------------------------------------------------------------------------------
def build_crafting():
    for r in dbrows('gem_cutting_table'):
        lvl = int(one(r, 'level')); xp = float(one(r, 'experience')) / 10.0
        lo_hi = one(r, 'success_rate'); lo, hi = ints(lo_hi) if lo_hi else (256, 256)
        nm = (one(r, 'cut_gem') or r['_row']).replace('_', ' ')
        def rate(L, xp=xp, lo=lo, hi=hi):
            return TICKS_H / (A['GEM_T'] + A['BANK_RT'] / A['INV']) * xp * (chance(L, lo, hi) if lo != 256 else 1.0)
        add('crafting', f'Cut {nm}', lvl, 'beside a bank', 'chisel + uncut gems' + ('; members' if nm == 'dragonstone' else ''), rate, 'no',
            'uncut-gem supply (gem rocks 28,70 roll; no gem source in the fleet)', 'content', supply=lambda L: f'{TICKS_H/(A["GEM_T"]+0.3):.0f} gems/h', note='no uncut-gem source')
    for r in dbrows('craft_leather_table'):
        lvl = int(one(r, 'levelrequired')); xp = float(one(r, 'productexp')) / 10.0
        mem = one(r, 'members') == 'true'
        lv_, n = (one(r, 'leather') or ',1').split(','); n = int(n or 1)
        nm = re.sub(r'^(a pair of|some|an?) ', '', one(r, 'name') or r['_row'].replace('_', ' '))
        colour = ''
        def rate(L, xp=xp):
            return TICKS_H / (A['LEATHER_T'] + A['BANK_RT'] / A['INV']) * xp
        fl = 'run' if (not mem and lvl <= 18 and 'hard' not in lv_.lower()) else 'no'     # input = plain leather (quester tans cowhides); hard leather and dragon leather have no source
        add('crafting', f'Sew {colour+" " if colour else ""}{nm} ({n} {lv_.replace("_"," ").lower()})', lvl, 'beside a bank (needle + thread)', 'needle, thread, ' + lv_.replace('_', ' ').lower() + ('; members' if mem else ''), rate, fl,
            f'{lv_.lower()} supply ({n} per item; dragon hides need dragon kills + tanning)' if mem else 'cowhide + tanning supply', 'content',
            supply=lambda L, n=n: f'{TICKS_H/(A["LEATHER_T"]+0.3)*n:.0f} leather/h', note='quester trains leather up to chaps' if fl == 'run' else 'no input: hard leather / dragon leather / levels above the quester\'s')
    for p in ('fire_orb', 'water_orb', 'air_orb', 'earth_orb'):
        s = struct_params('skill_crafting', p)
        if not s: continue
        lvl = int(s['levelrequire']); xp = int(s['productexp']) / 10.0
        add('crafting', f'Battlestaff ({p.replace("_orb","")})', lvl, 'beside a bank', 'battlestaff + orb; members',
            (lambda L, xp=xp: TICKS_H / (A['FLETCH_T'] + A['BANK_RT'] / 14) * xp), 'no', 'orb supply (orb charging needs ~30 runes each)', 'content', note='no orb source')

# ---- smithing ---------------------------------------------------------------------------------------------------
def build_smithing():
    # smelting
    for nm in ('bronze', 'iron', 'steel', 'silver', 'gold', 'mithril', 'adamantite', 'runite'):
        p = struct_params('skill_smithing', f'smelting_{nm}_bar')
        if not p: continue
        lvl = int(p['levelrequired']); xp = int(p['productexp']) / 10.0
        pf = 0.5 if nm == 'iron' else 1.0      # 50% iron failure without a ring of forging (smelting.rs2)
        sec = int(p.get('ingredient_secondary_count', 0) or 0)
        def rate(L, xp=xp, pf=pf, sec=sec):
            load = A['INV'] // (1 + sec) if sec else A['INV']
            return TICKS_H / (A['SMELT_T'] + A['BANK_RT'] / load) * pf * xp
        fl = 'run' if nm in ('bronze', 'iron', 'steel', 'mithril') else 'can'
        add('smithing', f'Smelt {nm} bars', lvl, 'Falador / Al Kharid / Lumbridge furnace (bank beside)', 'ore' + (f' + {sec} coal' if sec else '') + ('; members' if nm in ('mithril', 'adamantite', 'runite', 'gold') else ''), rate, fl,
            'ore supply (mining: coal and rare ores are node-limited)', 'content',
            supply=lambda L, sec=sec: f'{TICKS_H/(A["SMELT_T"]+0.5):.0f} bars/h = {(1+sec)*TICKS_H/(A["SMELT_T"]+0.5):.0f} ore/h',
            note='fleet Smith job' if fl == 'run' else 'needs the ore/coal delivered')
    # anvil: best row per bar x level
    obj = content().defs['obj']
    barxp = {}
    for oname, d in obj.items():
        ps = {x.split(',')[0]: x.split(',')[1] for x in d.get('param', []) if ',' in x}
        if 'smithing_anvil_struct' in ps:
            s = struct_params('skill_smithing', ps['smithing_anvil_struct'])
            if 'xpperbar' in s: barxp[oname] = int(s['xpperbar']) / 10.0
    for r in dbrows('smithing'):
        bar = one(r, 'bar'); n = int(one(r, 'bar_amount') or 1); lvl = int(one(r, 'levelrequired'))
        if bar not in barxp: continue
        out = one(r, 'product') or r['_row']; xp = n * barxp[bar]
        def rate(L, xp=xp, n=n):
            return TICKS_H / (A['ANVIL_T'] + A['BANK_RT'] / max(A['INV'] // n, 1)) * xp
        tier = bar.replace('_bar', '')
        fl = 'run' if tier in ('bronze', 'iron', 'steel') and n <= 2 else ('can' if tier in ('bronze', 'iron', 'steel', 'mithril') else 'no')
        add('smithing', f'Anvil: {out.replace("_"," ")} ({n} {tier} bars)', lvl, 'Varrock west / Falador / Al Kharid anvil (bank beside)', 'hammer, bars' + ('; members' if tier in ('mithril', 'adamantite', 'runite') else ''), rate, fl,
            f'bar supply: {TICKS_H/(A["ANVIL_T"]+0.5)*n:.0f} bars/h per smith', 'content', supply=lambda L, n=n: f'{TICKS_H/(A["ANVIL_T"]+0.5)*n:.0f} bars/h',
            note='fleet Smith job (smaller items)' if fl == 'run' else 'needs the bars delivered' if fl == 'can' else 'rare-bar supply')

# ---- runecraft --------------------------------------------------------------------------------------------------
def build_runecraft():
    for r in dbrows('runecraft_table'):
        nm = (one(r, 'name') or '').strip(); lvl = int(one(r, 'level')); xp = float(one(r, 'experience')) / 10.0; mem = one(r, 'members') == '1'
        if nm == 'Death': continue         # enter_coord == altar_coord: not reachable in this content (Mourning's End is not in 274)
        rate = lambda L, xp=xp: TICKS_H / A['RC_CYCLE'] * A['RC_LOAD'] * xp
        fl = 'run' if nm == 'Body' else 'no'      # essence is supplied, but talismans/altars are only built for body (RC army)
        add('runecraft', f'Craft {nm} runes (trade-fed crafter)', lvl, f'{nm} altar', f'{nm} talisman, Rune Mysteries' + ('; members' if mem else ''), rate, fl,
            f'essence supply: {TICKS_H/A["RC_CYCLE"]*A["RC_LOAD"]:.0f} ess/h (~10 essence miners per crafter)', 'content+measured',
            supply=lambda L: f'{TICKS_H/A["RC_CYCLE"]*A["RC_LOAD"]:.0f} essence/h',
            note='RC army (Runelord crafts body)' if fl == 'run' else 'no input: talisman supply / altar route not built')

# ---- magic ------------------------------------------------------------------------------------------------------
def build_magic():
    rows = {r['_row']: r for r in dbrows('magic_spell_table')}
    def sp(k): r = rows[k]; return int(one(r, 'levelrequired')), float(one(r, 'experience')) / 10.0, one(r, 'runesrequired')
    def add_spell(skillname, nm, k, ticks, supply_note, fl, note, mem=False):
        lvl, xp, runes = sp(k)
        add('magic', nm, lvl, 'anywhere (bank beside)', 'runes' + ('; members' if one(rows[k], 'members') == 'true' else ''),
            (lambda L, xp=xp, ticks=ticks: TICKS_H / ticks * xp), fl, supply_note, 'content+assumed',
            supply=lambda L, ticks=ticks: f'{TICKS_H/ticks:.0f} casts/h', note=note)
    add_spell('magic', 'Enchant sapphire (lvl 1)', 'magic_spell_enchant_level1', A['SPELL_T'], 'rune + jewellery supply', 'no', 'no rune source')
    add_spell('magic', 'Enchant emerald (lvl 2)', 'magic_spell_enchant_level2', A['SPELL_T'], 'rune + jewellery supply', 'no', 'no rune source')
    add_spell('magic', 'Enchant ruby (lvl 3)', 'magic_spell_enchant_level3', A['SPELL_T'], 'rune + jewellery supply', 'no', 'no rune source')
    add_spell('magic', 'Enchant diamond (lvl 4)', 'magic_spell_enchant_level4', A['SPELL_T'], 'rune + jewellery supply', 'no', 'no rune source')
    add_spell('magic', 'Low alchemy', 'magic_spell_low_alch', A['ALCH_T'], 'nature rune + items to alch', 'no', 'no nature rune source')
    add_spell('magic', 'High alchemy', 'magic_spell_high_alch', A['ALCH_T'], 'nature rune (~1000/h) + fire runes (5 per cast)', 'no', 'no nature rune source')
    add_spell('magic', 'Superheat item', 'magic_spell_superheat', A['SUPERHEAT_T'], 'nature runes + ore (bars come out too)', 'no', 'no nature rune source')
    for a, b, nm in (('varrock', 'lumbridge', 'Varrock/Lumbridge'), ('falador', 'lumbridge', 'Falador/Lumbridge'),
                     ('camelot', 'ardougne', 'Camelot/Ardougne'), ('watchtower', 'trollheim', 'Watchtower/Trollheim')):
        la, xa, _ = sp(f'magic_spell_teleport_{a}'); lb, xb, _ = sp(f'magic_spell_teleport_{b}')
        add('magic', f'Teleport loop {nm}', max(la, lb), 'two cities', 'law runes (2/cast later); ' + ('members' if a in ('camelot', 'watchtower') else 'F2P'),
            (lambda L, x=(xa + xb) / 2: TICKS_H / A['SPELL_T'] * x), 'no', 'law rune supply (only the Magic Guild / Mage Arena shops sell them)', 'content+assumed',
            supply=lambda L: f'{TICKS_H/A["SPELL_T"]:.0f} laws/h', note='law runes: docs/CURRICULUM.md')

    # combat spells (skill_combat/configs/magic/magic_combat_spells.dbrow, same table): xp = spell xp + 2 per damage dealt (combat.rs2 magic multiplier)
    for k, r in rows.items():
        if one(r, 'maxhit') is None: continue
        nm = one(r, 'name') or k
        if not re.search(r'(Strike|Bolt|Blast|Wave)$', nm): continue
        lvl = int(one(r, 'levelrequired')); xp = float(one(r, 'experience')) / 10.0; mh = int(one(r, 'maxhit'))
        mem = one(r, 'members') == 'true'
        runes = (one(r, 'runesrequired') or '').replace('rune', ' rune').replace(',', ' ')
        add('magic', f'Cast {nm} on a high-hp monster', lvl, 'a safe spot / high-hp monster (staff of the element)', 'staff + runes' + ('; members' if mem else ''),
            (lambda L, xp=xp, mh=mh: TICKS_H / A['SPELL_T'] * (xp + 2 * A['HIT_P'] * mh / 2.0) * A['UPTIME']), 'no',
            f'rune supply ({runes.strip()} per cast); only body runes are crafted today', 'content+assumed',
            supply=lambda L: f'{TICKS_H/A["SPELL_T"]:.0f} casts/h', note='no Magic combat job, no rune source')

# ---- prayer -----------------------------------------------------------------------------------------------------
def build_prayer():
    names = {'bones': 'Bones', 'bat_bones': 'Bat bones', 'big_bones': 'Big bones', 'babydragon_bones': 'Baby dragon bones', 'dragon_bones': 'Dragon bones'}
    src = {'bones': ('cows / goblins / any kill', 'can'), 'bat_bones': ('bats', 'can'), 'big_bones': ('giants / ogres / hill giants', 'can'),
           'babydragon_bones': ('baby blue dragons (Taverley / Edgeville dungeon)', 'can'), 'dragon_bones': ('green dragons (Wilderness) / Lesser demons no; dragon kills', 'can')}
    for k, disp in names.items():
        ps = {x.split(',')[0]: x.split(',')[1] for x in content().defs['obj'][k].get('param', []) if ',' in x}
        xp = int(ps['bone_exp']) / 10.0
        rate = lambda L, xp=xp: TICKS_H / (A['BURY_T'] + A['BANK_RT'] / A['INV']) * xp
        fl = 'can' if k == 'bones' else 'no'      # the only bones a fleet kill drops are plain bones
        fr = (lambda L, xp=xp: A['BONES_H'] * xp) if k == 'bones' else None
        add('prayer', f'Bury {disp}', 1, 'beside a bank', 'bones', rate, fl,
            f'bone supply: {TICKS_H/(A["BURY_T"]+0.3):.0f}/h needed; a combatant drops ~60/h (kills)', 'content+assumed',
            supply=lambda L: f'{TICKS_H/(A["BURY_T"]+0.3):.0f} bones/h', fleet_rate=fr, note=f'bones come from kills ({src[k][0]}); fleet rate = {A["BONES_H"]:.0f} bones/h x xp' if k == 'bones' else 'no input: no job kills these')

# ---- herblore ---------------------------------------------------------------------------------------------------
HERB = [  # potion, level, xp (struct brew_potion, docs/guides/skills/herblore.md; real xp)   -- hand-copied from the generated guide
    ('Attack potion', 3, 25), ('Antipoison', 5, 37.5), ('Strength potion', 12, 50), ('Restore potion', 22, 62.5), ('Energy potion', 26, 67.5),
    ('Defence potion', 30, 75), ('Agility potion', 34, 80), ('Prayer potion', 38, 87.5), ('Super attack', 45, 100), ('Fishing potion', 50, 112.5),
    ('Super energy', 52, 117.5), ('Super strength', 55, 125), ('Weapon poison', 60, 137.5), ('Super restore', 63, 142.5), ('Super defence', 66, 150),
    ('Antifire potion', 69, 157.5), ('Ranging potion', 72, 162.5), ('Magic potion', 76, 172.5), ('Zamorak potion', 78, 175)]
def build_herblore():
    for nm, lvl, xp in HERB:
        # two clicks per potion (vial of water + herb -> unfinished, + second ingredient); xp is awarded on the second step only
        rate = lambda L, xp=xp: TICKS_H / (2 * A['BREW_T'] + A['BANK_RT'] / (A['INV'] // 2)) * xp
        add('herblore', f'Brew {nm}', lvl, 'beside a bank', 'herb + secondary + vial of water (Druidic Ritual); members', rate, 'no',
            'herb + secondary supply (members drops / Farming not in 274): no source', 'content+assumed',
            supply=lambda L: f'{TICKS_H/(2*A["BREW_T"]+0.6):.0f} potions/h', note='no herb source; `crates/swarm/src/quest/train.rs`: no Herblore method')

# ---- agility ----------------------------------------------------------------------------------------------------
COURSES = [  # name, level, lap xp (content: obstacle xp + lap bonus from skill_agility/scripts/*), lap ticks (ASSUMED, unmeasured), loc, fleet, note
    ('Gnome Stronghold course', 1, 7.5 + 7.5 + 5 + 7.5 + 5 + 7.5 + 7.5 + 39, 50, 'Gnome Stronghold (Tree Gnome Village area)', 'run', 'quester trains Agility on this course'),
    ('Barbarian Outpost course', 35, 10 + 20 + 12.5 + 7.5 + 20 + 12.5 + 42, 60, 'Barbarian Outpost (Agility 35)', 'can', 'needs a lap task for this course'),
    ('Wilderness course', 52, 15 + 12.5 + 20 + 20 + 20 + 498.9, 110, 'Wilderness north of Edgeville/Lava Maze (Agility 52; PvP area)', 'can', 'needs a lap task; Wilderness is allowed (memory)'),
]
def build_agility():
    for nm, lvl, xp, ticks, loc, fl, note in COURSES:
        add('agility', nm, lvl, loc, 'members' if lvl >= 35 else 'none', (lambda L, xp=xp, ticks=ticks: TICKS_H / ticks * xp), fl,
            'obstacle chain length (lap ticks assumed, unmeasured)', 'content+assumed', note=note)

# ---- combat (melee, ranged) -------------------------------------------------------------------------------------
MELEE = [(1, 'iron scimitar', 9), (5, 'steel scimitar', 14), (20, 'mithril scimitar', 20), (30, 'adamant scimitar', 28), (40, 'rune scimitar', 44)]   # ASSUMED gear (OSRS str bonus; req = attack level)
ARROWS = [(1, 'iron arrows', 10), (5, 'steel arrows', 16), (20, 'mithril arrows', 22), (30, 'adamant arrows', 31), (40, 'rune arrows', 49)]            # ASSUMED
def dmg_per_h(L, bonus, style_plus=3):
    """damage/h at stat L with gear bonus, the engine's max-hit formula (combat-model.py header): (eff*(bonus+64)+320)/640, hits uniform 0..max."""
    eff = L + 8 + style_plus
    mh = (eff * (bonus + 64) + 320) // 640
    return TICKS_H / A['ATK_T'] * A['HIT_P'] * (mh / 2.0) * A['UPTIME'], mh
def build_combat():
    def gear(table, L):
        best = max((t for t in table if t[0] <= L), key=lambda t: t[2]); return best
    for stat, mult, nm in (('attack', 4.0, 'Attack'), ('strength', 4.0, 'Strength'), ('defence', 4.0, 'Defence'), ('hitpoints', 4.0 / 3, 'Hitpoints')):
        def rate(L, mult=mult):
            g = gear(MELEE, L); d, _ = dmg_per_h(L, g[2]); return d * mult
        def tier_rate(L, mult=mult):
            # the fleet: duels / monsters, per docs/COMBAT.md model tiers (combat-model.py): total combat xp/h at tier = 4/dmg + hp; stat share = 4/5.33
            g = gear(MELEE, L); d, _ = dmg_per_h(L, g[2]); return d * mult
        style = {'attack': 'accurate', 'strength': 'aggressive', 'defence': 'defensive', 'hitpoints': 'any style (1.33 xp/dmg always)'}[stat]
        fr = (lambda L, rate=rate: rate(L) * 0.85)    # docs/COMBAT.md: the Duel Arena gives 80-90% of the best monster rate at the same tier
        add(stat, f'Melee {style} on a high-hp monster / Duel Arena', 1, 'Duel Arena (fleet) / Hill giants / Moss giants / Ice warriors / Ogres', 'weapon tier by level (gear: ' + '/'.join(g[1].split()[0] for g in MELEE) + ')', rate, 'run',
            'our own dps (max hit x hit chance x 4t swing) + food: ~0.8 uptime; monster respawn when many bots share', 'model', fleet_rate=fr,
            note='fleet duels (docs/COMBAT.md: ~3.3k/bot at combat 5-12 measured; model 4k at 10)')
    for nm, mult in (('ranged', 4.0),):
        def rate(L, mult=mult):
            g = gear(ARROWS, L); d, _ = dmg_per_h(L, g[2], 0); return d * mult
        add('ranged', 'Shortbow + best arrows on a high-hp monster', 1, 'any safe-spot or a high-hp monster (Hill giants, Ogres)', 'bow + arrows (arrow tier by level)', rate, 'no',
            'ammo supply: 1,500 arrows/h (fleet makes shafts only: no heads/feathers pipeline)', 'model', supply=lambda L: '~1,200 arrows/h', note='no ammo supply, no ranged job')

BUILDERS = [build_woodcutting, build_mining, build_fishing, build_thieving, build_cooking, build_firemaking, build_fletching, build_crafting,
            build_smithing, build_runecraft, build_magic, build_prayer, build_herblore, build_agility, build_combat]

SKILLS = ['attack', 'strength', 'defence', 'hitpoints', 'ranged', 'prayer', 'magic', 'cooking', 'woodcutting', 'fletching', 'fishing', 'firemaking',
          'crafting', 'smithing', 'mining', 'herblore', 'agility', 'thieving', 'runecraft']

# live fleet xp/h snapshot (bots/tools/xph.py, 91 s window, 2026-11-22, mean per bot, with the median bot level of the
# skill at the site from `swarm.sh state` levels[]): site -> (skill, mean xp/h, bots, median level)
LIVE = {
    'trees_normal': ('woodcutting', 5969, 44, 70), 'trees_oak': ('woodcutting', 10046, 26, 70), 'trees_willow': ('woodcutting', 11409, 34, 69),
    'fish_rimmington': ('fishing', 11882, 92, 71), 'iron_fight_arena': ('mining', 7058, 8, 70), 'iron_zoo': ('mining', 5738, 12, 70),
    'iron_rimmington': ('mining', 2295, 6, 65), 'coal_barbarian_village': ('mining', 2459, 4, 70), 'coal_lumbridge_swamp': ('mining', 2147, 7, 69),
    'mithril_lumbridge_swamp': ('mining', 630, 5, 70), 'thieve_lumbridge': ('thieving', None, 56, 67),
}
LIVE_SITE_METHOD = {   # site -> method-name prefix
    'trees_normal': 'Normal tree', 'trees_oak': 'Oak', 'trees_willow': 'Willow', 'fish_rimmington': 'Net: shrimps',
    'iron_fight_arena': 'Iron', 'iron_zoo': 'Iron', 'iron_rimmington': 'Iron', 'coal_barbarian_village': 'Coal', 'coal_lumbridge_swamp': 'Coal',
    'mithril_lumbridge_swamp': 'Mithril', 'thieve_lumbridge': 'Pickpocket Man',
}

def build_all():
    if METHODS: return
    for b in BUILDERS: b()

def best(skill, L, fleet):
    cands = []
    for m in METHODS:
        if m.skill != skill or m.lvl > L: continue
        if fleet and m.fleet not in ('run', 'can'): continue
        v = m.xph(L, fleet)
        if v > 0: cands.append((v, m))
    if not cands: return None
    cands.sort(key=lambda t: -t[0])
    return cands[0]

def row_for(skill, L):
    t = best(skill, L, False); f = best(skill, L, True)
    def pack(x):
        if not x: return None
        v, m = x
        return dict(method=m.name, xph=round(v), loc=m.loc, req=m.req, bottleneck=(m.bottleneck(L) if callable(m.bottleneck) else m.bottleneck), src=m.src, supply=m.supply_text(L), fleet=m.fleet, note=m.note, lvl=m.lvl)
    return dict(skill=skill, level=L, best=pack(t), fleet=pack(f))

def fmt_k(n): return f'{n/1000:.1f}k' if n >= 1000 else str(n)

def print_table(skills, bands):
    for s in skills:
        print(f'\n## {s.capitalize()}')
        print('| lvl | best (theoretical) | xp/h | where | requirements | bottleneck | fleet-feasible | fleet xp/h |')
        print('|---|---|---|---|---|---|---|---|')
        last = None
        for L in bands:
            r = row_for(s, L)
            b, f = r['best'], r['fleet']
            if not b:
                print(f'| {L} | (no method) | | | | | | |'); continue
            fl = f"{f['method']} [{f['fleet']}]" if f else 'none (blocked)'
            fx = fmt_k(f['xph']) if f else ''
            print(f"| {L} | {b['method']} | {fmt_k(b['xph'])} | {b['loc']} | {b['req']} | {b['bottleneck']} | {fl} | {fx} |")

def live_compare():
    out = subprocess.run([os.path.join(os.path.dirname(os.path.abspath(__file__)), 'xph.py'), '--secs', '60', '--jobs', 'Woodcutter,Digger,Fisher,Thief'], capture_output=True, text=True)
    print(out.stdout)
    rows = {}
    for line in out.stdout.splitlines():
        p = line.split()
        if len(p) >= 6 and p[0] in ('Woodcutter', 'Digger', 'Fisher', 'Thief') and p[1] != 'ALL':
            try: rows[p[1]] = float(p[4])
            except ValueError: pass
    return rows

def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--skill'); ap.add_argument('--level', type=int); ap.add_argument('--json', action='store_true')
    ap.add_argument('--methods'); ap.add_argument('--assumptions', action='store_true'); ap.add_argument('--live', action='store_true')
    a = ap.parse_args()
    if a.assumptions:
        for k, v in A.items(): print(f'{k:12} {v}')
        return
    build_all()
    skills = [s for s in SKILLS if not a.skill or s.startswith(a.skill.lower())]
    bands = [a.level] if a.level else BANDS
    if a.methods:
        for m in METHODS:
            if m.skill.startswith(a.methods.lower()):
                rates = ' '.join(f'{L}:{fmt_k(round(m.xph(L)))}' if m.lvl <= L else f'{L}:-' for L in bands)
                print(f'{m.skill:11} L{m.lvl:<3} [{m.fleet:3}] {m.name[:46]:46} {rates}')
        return
    if a.json:
        out = dict(assumptions=A, bands=bands, table=[row_for(s, L) for s in skills for L in bands],
                   methods=[dict(skill=m.skill, name=m.name, lvl=m.lvl, loc=m.loc, req=m.req, fleet=m.fleet, bottleneck=(m.bottleneck(99) if callable(m.bottleneck) else m.bottleneck), src=m.src,
                                 xph={str(L): round(m.xph(L)) for L in bands if m.lvl <= L},
                                 fleet_xph={str(L): round(m.xph(L, True)) for L in bands if m.lvl <= L}) for m in METHODS if m.skill in skills])
        print(json.dumps(out, indent=1)); return
    print_table(skills, bands)
    if a.live:
        rows = live_compare()
        print('\n## Live vs theoretical (gather jobs)')
        print('| site | skill | median lvl | live mean xp/h | model fleet (bronze tool, same method) | best theoretical at that level | best method |')
        print('|---|---|---|---|---|---|---|')
        for site, (sk, live0, n, lv) in LIVE.items():
            live = rows.get(site, live0)
            mname = LIVE_SITE_METHOD[site]
            fm = [m for m in METHODS if m.skill == sk and m.name.startswith(mname)]
            fx = round(fm[0].xph(lv, True)) if fm else 0
            tb = best(sk, lv, False)
            print(f'| {site} | {sk} | {lv} | {round(live) if live else "?"} | {fx} | {round(tb[0])} | {tb[1].name} |')

if __name__ == '__main__':
    main()
