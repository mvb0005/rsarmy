#!/usr/bin/env python3
"""Fleet work sites (docs/CURRICULUM.md) from the content maps → bots/data/fleet-sites.json, plus the route list the
route generator walks (bots/data/fleet-routes-def.json; then `scripts/gen-routes.sh fleet` → bots/data/fleet-routes.json).

Sites are spread wide on purpose (user, 2026-11-16): many small groups instead of one dense area (tick cost grows
superlinearly with players in view). Usage: python3 bots/tools/gen-fleet-sites.py [--check]

Reproducibility (iteration 12). A full run walks every tree (~5k routes of `webwalk route`): ~20 min on a quiet machine, an hour under
load. It needs (1) a webwalk binary (this tree's bots/target/release/webwalk, or $WEBWALK) built from the code the data is for (a binary
built on another branch walks differently), (2) bots/data/webwalk generated from the content (scripts/gen-webwalk.sh; in a git worktree
symlink the main clone's), (3) server/content (the generator finds the main clone's from a worktree), (4) the main clone's bots/data/danger.json
(webwalk resolves `../danger.json` beside its data; this script rewrites the tree's own first, so they match on main).
Without (1) or (2) every `webwalk route` fails and `reachable()` read that as "unreachable": a run from a bare worktree dropped every tree
tile (cap 1, 0 locs) and the underground coal/mithril and Wilderness adamantite (22k lines). It now refuses to run instead.
`--check` runs the generator and exits 1 (restoring danger.json, fleet-sites.json, fleet-routes-def.json) when the output differs from the
committed files.
2026-12-02 (iteration 12): with all of the above a regeneration of main@f6ad8540 differed by exactly the sites that gen-fleet-sites.py had
gained and the committed data never did: the Wilderness mithril (mithril_pirates_hideout, mithril_hobgoblin_mine, ..._west; PEN_ZONES, commit
cd44159f changed this script and not the data) and the routes of runite_wilderness (its site was in the json, its routes were not). Nothing in
the environment explains it; the data was stale. Since then the generator and the data agree.
"""
import json, math, os, re, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '../..'))
CHECK = '--check' in sys.argv
OUTS = [os.path.join(ROOT, 'bots/data', f) for f in ('danger.json', 'fleet-sites.json', 'fleet-routes-def.json')]
BEFORE = {p: open(p, 'rb').read() for p in OUTS if os.path.exists(p)} if CHECK else {}
# the npc configs, hunt rule, attack reach and the content path come from the npc data generator
# (bots/data/danger-npcs.json)
import importlib.util
_spec = importlib.util.spec_from_file_location('gen_danger_npcs', os.path.join(HERE, 'gen-danger-npcs.py'))
NPCDATA = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(NPCDATA)
C = NPCDATA.C

SPAWN = (3222, 3222)
QM_SPOT = (2946, 3370)        # Falador west bank, in front of the booths (2945-2949, 3367)
FAL_W_BOOTH = (2213, 2947, 3367)
DRAYNOR_BOOTH = (2213, 3091, 3242)  # the bank booth west of the Draynor square (clay_rimmington already banks at it)
DORIC = (2951, 3450)          # inside Doric's house (doors 1530 at 2949,3450 west and 2952,3453 north); npc 284 at (2952,3451)
RIM_MINE = (2979, 3240)       # Rimmington: copper x5, iron x6, tin x2, clay x2
# route planning keeps out of these boxes (copied from gen-routes.mts AVOID; the generator applies them)
AVOID = [(3205, 3348, 3250, 3392), (2990, 3260, 3027, 3297), (3279, 3266, 3318, 3327)]
# Taverley white wolves (npc 96 at 2870,3438 2872,3445 2864,3453 2842,3450): every route to a tree around them crosses the
# spawns (13 woodcutters hurt in an hour, Iris Turner died, 2026-11-22); trees within 12 of this box are dropped
WOLF_VALLEY = [(2840, 3436, 2874, 3468)]

ids = {}
for kind in ('loc', 'npc'):
    ids[kind] = {}
    for line in open(os.path.join(C, f'pack/{kind}.pack')):
        if '=' in line: i, n = line.strip().split('=', 1); ids[kind][n] = int(i)
f2p = set()
for line in open(os.path.join(C, 'maps/free2play.csv')):
    p = line.strip().split('_')
    if len(p) == 5 and p[0] == '0': f2p.add((int(p[1]), int(p[2])))

locs, npcs = {}, {}
for fn in os.listdir(os.path.join(C, 'maps')):
    m = re.match(r'm(\d+)_(\d+)\.jm2$', fn)
    if not m: continue
    bx, bz = int(m[1]) * 64, int(m[2]) * 64; sec = None
    for line in open(os.path.join(C, 'maps', fn)):
        if line.startswith('===='): sec = line.strip('= \n'); continue
        if sec not in ('LOC', 'NPC') or ':' not in line: continue
        a, b = line.split(':', 1); lvl, lx, lz = map(int, a.split())
        if lvl: continue
        (locs if sec == 'LOC' else npcs).setdefault(int(b.split()[0]), []).append((bx + lx, bz + lz))

# aggressive monsters (any huntmode, visible) kill level-3 bots: no work tile within DANGER_R of a spawn.
# 2026-11-16: a jail guard (lv 26) at the Draynor jail trees and young dark wizards (lv 7) at the Draynor shrimps killed
# ~10 fleet bots in 5 minutes. They respawn, so the site moves rather than an escort camping them.
DANGER_R = 16
npc_cfg = NPCDATA.npc
# any hunt mode: 'cowardly' only skips players too strong for it (check_nottoostrong), never a level-3 bot.
# vislevel=hide is no exemption: the Draynor Manor nasty trees (aggressive_melee, vislevel hide, 10 spawns at
# 3103-3122,3337-3348) killed 4 woodcutters at trees there (2026-11-21), the filter had skipped them
hostile = NPCDATA.HOSTILE
id_name = {v: k for k, v in ids['npc'].items()}
def num(v, d): return int(v) if str(v).lstrip('-').isdigit() else d
def danger_r(name):  # aggressive/ranged hunters wander far (jail guard: wanderrange 11 + huntrange 5); cowardly ones less so
    h = npc_cfg[name].get('huntmode', '')
    # and never under how far from its spawn its attack lands (NPCDATA.spawn_reach: chase to maxrange, then hit from its
    # attack reach; a dark wizard casts from 5 tiles)
    hit = NPCDATA.spawn_reach(name)
    if npc_cfg[name].get('wanderrange') == '0' and npc_cfg[name].get('moverestrict') == 'nomove':  # rooted (nasty tree): only its hunt range
        return max(4, num(npc_cfg[name].get('huntrange'), 5) + 3, hit)
    if h.startswith('aggressive') or h == 'ranged': return max(DANGER_R, hit)
    # cowardly/other hunters still attack a level-3 bot and wander: the scorpions at 3048,3567 killed a woodcutter at a
    # tree 10 tiles off (2026-11-21), while the old flat 6 let it through. Same reach as danger.json (spawn_r).
    return max(6, spawn_r(name))
def spawn_r(name):
    """danger.json's reach of a spawn: how far it hunts (huntrange + wanderrange) or hits from (spawn_reach), capped"""
    c = npc_cfg[name]
    return min(24, max(num(c.get('huntrange'), 5) + num(c.get('wanderrange'), 5), NPCDATA.spawn_reach(name)))
DANGER = [(x, z, danger_r(id_name[i])) for i, pts in npcs.items() if hostile(id_name.get(i, '')) for x, z in pts]
# walking safety (nav.rs, webwalk graph.rs Danger): every monster that attacks a level-3 bot on sight ('cowardly' too:
# white wolves and pack wolves are cowardly and killed ~100 bots on White Wolf Mountain, 2026-11-17), reach = spawn_r.
# Written here, before tree_tier: its webwalk routes read it.
os.makedirs(os.path.join(ROOT, 'bots/data'), exist_ok=True)
json.dump([[x, z, spawn_r(id_name[i]), i] for i, pts in npcs.items() if hostile(id_name.get(i, '')) for x, z in pts],
          open(os.path.join(ROOT, 'bots/data/danger.json'), 'w'))
print(f'danger.json: {sum(len(p) for i, p in npcs.items() if hostile(id_name.get(i, "")))} hostile spawns')

def ok_tile(x, z):
    # members areas are fine (user, 2026-11-17: "you don't need to worry about f2p spots"); never the Wilderness
    return (z < 3520 and not any(x0 - 12 <= x <= x1 + 12 and z0 - 12 <= z <= z1 + 12 for x0, z0, x1, z1 in AVOID)
            and not any(abs(x - dx) <= r and abs(z - dz) <= r for dx, dz, r in DANGER))

def labels():
    out = []
    for line in open(os.path.join(C, 'maps/labels.txt')):
        p = line.strip().lstrip('=').split(',')
        if len(p) >= 3: out.append((p[0].replace('/', ' '), int(p[1]), int(p[2])))
    return out
LABELS = labels()
def place(x, z): return min(LABELS, key=lambda l: (l[1] - x) ** 2 + (l[2] - z) ** 2)[0]
def slug(s): return re.sub(r'[^a-z0-9]+', '_', s.lower()).strip('_')

def clusters(points, cell=16, min_n=8, apart=45, top=8, near=None, ok=None):
    """greedy: densest 16x16 cells first, at least `apart` tiles from each other"""
    ok_tile = ok or globals()['ok_tile']
    bins = {}
    for x, z in points:
        if ok_tile(x, z): bins.setdefault((x // cell, z // cell), []).append((x, z))
    picked = []
    for (cx, cz), pts in sorted(bins.items(), key=lambda kv: -len(kv[1])):
        if len(pts) < min_n: break
        mx, mz = sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts)
        if near and math.dist((mx, mz), near) > 260: continue
        if any(math.dist((mx, mz), (p['center'][0], p['center'][1])) < apart for p in picked): continue
        # members: every point within 12 tiles of the centroid (cells cut clusters arbitrarily)
        mem = sorted([p for p in points if ok_tile(*p) and math.dist(p, (mx, mz)) <= 12], key=lambda p: math.dist(p, (mx, mz)))
        picked.append({'center': [round(mx), round(mz)], 'pts': mem[:30]})
        if len(picked) >= top: break
    return picked

sites = []
# Caps come from what the resource can feed (2026-11-17 audit: 280 woodcutters on 132 normal trees made ~60k xp/h, ~200
# each; 35 bots per site, most clicking stumps). `min` = the level a bot needs for the site (fleet.rs assign_job).
# - normal tree: falls on *every* log (woodcut.rs2: respawnrate 0 → deplete_chance 0), back in 120-199 ticks scaled by
#   player count; one level-12 bot with a bronze axe cuts a log every ~13 ticks, so it alone keeps ~5-10 trees busy.
# - oak / willow: fall 1 in 8 logs, back in 30 ticks: about 2 bots per tree.
# - copper / tin / iron: one ore then gone, back in a few ticks: about 1 bot per rock.
# - fishing spots never deplete and take any number of players; the limit is player density (tick cost).
# Tree sites by web walking (user, 2026-11-20: "now that we have a competent web walker we should have access to many more
# trees"): every candidate cluster anywhere on the surface (no 260-tile leash on the spawn, the Wilderness included: user,
# 2026-11-19), each tree kept only if webwalk finds a walk from the spawn to a tile next to it (`webwalk route`, no coins:
# no boats) with a trip risk ≤ TREE_RISK. Caps count reachable trees only: Draynor Manor's dead forest walls most of its
# trees in (from its centre not even the nearest had a free side), and its 3 sites were sized for 25 bots on ~11 trees.
def _webwalk():
    """$WEBWALK or this tree's build (not the main clone's: its binary may have been built on another branch)"""
    p = os.environ.get('WEBWALK') or os.path.join(ROOT, 'bots/target/release/webwalk')
    if not os.path.exists(p):
        raise SystemExit('gen-fleet-sites: no webwalk binary at ' + p + ' (cd bots && cargo build --release -p swarm --bin webwalk, or set WEBWALK=): without it every web-walked site is silently dropped')
    print('gen-fleet-sites: webwalk', p)
    return p
WW = _webwalk()
if not os.path.exists(os.path.join(ROOT, 'bots/data/webwalk/collision.bin')):
    raise SystemExit('gen-fleet-sites: no bots/data/webwalk/collision.bin here (scripts/gen-webwalk.sh, or symlink the main clone\'s bots/data/webwalk): webwalk would fail every route and drop every web-walked site')
TREE_RISK = 120   # fleet.rs RISKY_TRIP: above it a bot banks before the trip
def ok_tree(x, z):
    return (not any(x0 - 12 <= x <= x1 + 12 and z0 - 12 <= z <= z1 + 12 for x0, z0, x1, z1 in AVOID + WOLF_VALLEY)
            and not any(abs(x - dx) <= r and abs(z - dz) <= r for dx, dz, r in DANGER))
_reach = {}
def reachable(pts, coins=0):
    """{pt: risk} for the trees webwalk can walk next to from the spawn (in parallel; cached across calls). `coins`: the
    fares a woodcutter carries (the western tiers: the boats over to Karamja and Ardougne, 2 x 30)"""
    import concurrent.futures as cf
    todo = [p for p in pts if (p, coins) not in _reach]
    def one(p):
        r = subprocess.run([WW, 'route', f'0,{SPAWN[0]},{SPAWN[1]}', f'0,{p[0]},{p[1]},1'] + (['--coins', str(coins)] if coins else []),
                           capture_output=True, text=True, timeout=60, cwd=ROOT)
        m = re.search(r'risk (\d+)', r.stdout.splitlines()[-1] if r.stdout.strip() else '')
        return p, (int(m[1]) if m and 'FAIL' not in r.stdout else None)
    with cf.ThreadPoolExecutor(max_workers=12) as ex:
        for p, risk in ex.map(one, todo): _reach[(p, coins)] = risk
    return {p: _reach[(p, coins)] for p in pts if _reach.get((p, coins)) is not None and _reach[(p, coins)] <= TREE_RISK}
# Trees, not sites (user, 2026-11-20: "find some cuttable, safe trees and assign the bot to them. Sites are less
# important"): one catalog per tier of every tree webwalk can walk next to safely. A woodcutter claims the nearest free one
# from wherever it stands (swarm::claims, fleet.rs gather_op) and web-walks to it when it's far; the tier "site" only
# carries the level gate, the per-tree capacity and the fletching tier.
NORMAL_TREES = ('tree', 'lighttree', 'tree2', 'tree3', 'lighttree2', 'deadtree1', 'deadtree1_large', 'deadtree4', 'lightdeadtree1',
                'deadtree2', 'deadtree2_dark', 'deadtree3', 'deadtree2_snowy', 'snowtree1', 'snowtree2', 'snowtree3', 'deadtree2_swamp',
                'deadtree6', 'evergreen_snowy_large', 'evergreen_vsnowy_large', 'evergreen_large', 'evergreen')  # trees.dbrow normal_tree_table (regicide's: elf lands)
# trees web walking reaches that the engine doesn't: the Draynor market willow at (3062,3251) is approachable only from
# inside a sealed 4-tile pocket (the old willow_market pin, engine-checked 2026-11-17)
DROP_TREES = {(3062, 3251)}
def tree_tier(names, name, per_tree, lvl, center, coins=0, extra=None):
    at = {p: ids['loc'][t] for t in names if t in ids['loc'] for p in locs.get(ids['loc'][t], []) if p[1] < 6400 and ok_tree(*p) and p not in DROP_TREES}
    reach = reachable(list(at), coins)
    trees = sorted(reach)
    print(f'{name}: {len(at)} safe candidates, {len(trees)} reachable (risk <= {TREE_RISK}{f", {coins} coins" if coins else ""})')
    sites.append({'name': name, 'kind': 'wc', 'spread': True, 'center': list(center), 'locs': [[at[p], p[0], p[1]] for p in trees],
                  'cap': max(1, round(len(trees) * per_tree)), 'skill': 'wc', 'min': lvl, **(extra or {})})
# normal trees fall on every log and come back in 120-199 ticks: one cutter keeps ~3 busy, so a claim per tree and a cap
# of a third; oaks and willows fall 1 in 8 logs, back in 30 ticks: 2 per tree
tree_tier(NORMAL_TREES, 'trees_normal', 1 / 3, 1, SPAWN)
tree_tier(('oaktree',), 'trees_oak', 2, 15, SPAWN)
tree_tier(('willowtree',), 'trees_willow', 2, 30, SPAWN)
# The toll tiers (W2 wood & bows, 2026-11-28: the Greenwardens' maple stretch, magic-log and longbow keystones). Their level
# and log come from trees.dbrow. Each is **crewed**, not dealt (`crew`: the default number of Woodcutters; control
# fleet.crews overrides; fleet.rs best_site never deals one, wood.rs crews fills it), and **banks its load** (`bank_load`:
# the logs, or the yew tier's unstrung bows, go to the nearest bank, never dropped). Maple and magic trees are all west of
# White Wolf Mountain (Seers', the Gnome Stronghold, Tirannwn), so they are reached by the boats (`coins` 100 covers the two
# 30-coin fares) and centred on the Seers' bank: fleet.rs can_cross_to deals them only to a bot with the fares. Maples,
# yews and magic trees fall 1 in 8 logs (woodcut.rs2) and come back in 120 / 200 / 400 ticks: one cutter a tree.
def tree_row(loc):
    """(levelrequired, product obj) of the trees.dbrow row whose `tree` is this loc name"""
    row = None
    for line in open(os.path.join(C, 'scripts/skill_woodcutting/configs/trees.dbrow')):
        line = line.strip()
        if line.startswith('['): row = {}
        elif row is not None and line.startswith('data='):
            k, _, v = line[5:].partition(','); row.setdefault(k, v)
            if k == 'tree' and v != loc: row = None
        if row and 'levelrequired' in row and 'product' in row and row.get('tree') == loc:
            objs = {n: int(i) for i, n in (l.strip().split('=', 1) for l in open(os.path.join(C, 'pack/obj.pack')) if '=' in l)}
            return int(row['levelrequired']), objs[row['product']]
    raise KeyError(loc)
SEERS_BANK = (2725, 3491)
for loc, name, center, coins, crew, fletch in (('mapletree', 'trees_maple', SEERS_BANK, 100, 6, False),
                                               ('yewtree', 'trees_yew', SPAWN, 100, 2, True),
                                               ('magictree', 'trees_magic', SEERS_BANK, 100, 2, False)):
    lvl, log = tree_row(loc)
    tree_tier((loc,), name, 1, lvl, center, coins, {'log': log, 'crew': crew, 'bank_load': True, 'fletch': fletch})
# mining (drop). Rimmington is the Quartermaster's ore site, not a drop site.
def rock_sites(names, prefix, top, lvl):
    rock_at = {p: ids['loc'][n] for n in names for p in locs.get(ids['loc'][n], [])}
    for cl in clusters(list(rock_at), min_n=4, top=top, near=SPAWN, apart=30):
        if math.dist(cl['center'], RIM_MINE) < 20: continue
        if cl['center'][1] < 3100: continue  # the desert (Shantay Pass): no route (gen-routes: nothing reachable)
        rocks = [[rock_at[p], p[0], p[1]] for p in cl['pts'] if p in rock_at]
        sites.append({'name': prefix + slug(place(*cl['center'])), 'kind': 'mine', 'center': cl['center'],
                      'locs': rocks, 'cap': len(rocks), 'skill': 'mine', 'min': lvl})
rock_sites(('copperrock1', 'copperrock2', 'tinrock1', 'tinrock2'), 'mine_', 6, 1)
# iron (user, 2026-11-17: "map all the iron close-ish to a bank and make sure it's staffed, with a courier"). Every
# iron cluster (rocks chained within 10 tiles), members areas included (user: no F2P restriction), with all rocks
# clear of hostile spawns and a bank booth within 120 tiles. The Diggers drop the ore; a Hauler per site picks it up,
# notes it at haul_bank and brings the notes to the Quartermaster when nav finds a safe road there; otherwise it
# stockpiles them in that bank for a regional smelter (fleet.rs Job::Hauler).
# open booths only (bank_booth.loc): `bankboothclosed` (2215) has no ops, so the engine drops the op2 click (OpLocHandler:
# "not a valid loc option") and the bank never opens. 2026-11-17: the Fight Arena site banked at the closed booth at
# Yanille (2614,3097); its Diggers timed out on every trip. `newbiebankbooth` is Tutorial Island's.
IRON_BOOTHS = sorted({(ids['loc']['bankbooth'], x, z) for x, z in locs.get(ids['loc']['bankbooth'], []) if z < 4000})
# the mining tables (skill_mining/configs/mine.dbrow): ore → (rocks, level, output obj). Iron, coal and mithril sites read
# their rocks, level and ore from here, and the noted id from the obj pack (`cert_<ore>`), never a hand list
def mining_tables():
    tabs, cur = {}, None
    for line in open(os.path.join(C, 'scripts/skill_mining/configs/mine.dbrow'), errors='ignore'):
        line = line.strip()
        m = re.match(r'^\[(\w+)_rock_table\]', line)
        if m: cur = tabs[m[1]] = {'rocks': []}; continue
        if cur is None or not line.startswith('data='): continue
        k, *v = line[5:].split(',')
        if k == 'rock' and not v[0].startswith('macro_'): cur['rocks'].append(v[0])
        elif k == 'rock_output': cur['out'] = v[0]
        elif k == 'rock_level': cur['lvl'] = int(v[0])
        elif k == 'rock_respawnrate': cur['respawn'] = int(v[0])
    return tabs
MINING = mining_tables()
obj_ids = {n: int(i) for i, n in (l.strip().split('=', 1) for l in open(os.path.join(C, 'pack/obj.pack')) if '=' in l)}
# Underground rocks (z >= UNDER; the floor above is z - UNDER). Coal is the gate (docs/toolkit/11-fleet-progression.md (d),
# 2026-11-25): the Mining Guild under Falador holds ~37 coal and 5 mithril rocks against the surface's 13 coal slots.
# ok_tile keeps surface work on the surface, so an underground rock is kept when no hostile spawn reaches it (DANGER) and
# web walking reaches it from the Quartermaster with a trip risk <= TREE_RISK; the dwarven-mine side (scorpions: risk 135)
# drops out. Its site's `min` is the Mining level the way in needs (the guild ladder: Mining 60), asked of webwalk.
UNDER = 6400
def ok_under(x, z):
    return z >= UNDER and not any(abs(x - dx) <= r and abs(z - dz) <= r for dx, dz, r in DANGER)
def ww_risk(dst, mining):
    """the trip risk from the Quartermaster to a tile next to `dst` for a bot with this Mining level (None: no safe path)"""
    r = subprocess.run([WW, 'route', f'0,{QM_SPOT[0]},{QM_SPOT[1]}', f'0,{dst[0]},{dst[1]},1', '--level', f'mining:{mining}'], capture_output=True, text=True, timeout=60, cwd=ROOT)
    m = re.search(r'risk (\d+)', r.stdout.splitlines()[-1] if r.stdout.strip() else '')
    return int(m[1]) if m and 'FAIL' not in r.stdout else None
def ww_ok(dst, mining):
    risk = ww_risk(dst, mining)
    return risk is not None and risk <= TREE_RISK
def entry_level(dst, lo):
    """the lowest Mining level (>= lo) whose bot web walking takes to `dst` (a skill-gated ladder or door on the way)"""
    hi = 99
    while lo < hi:
        mid = (lo + hi) // 2
        if ww_ok(dst, mid): hi = mid
        else: lo = mid + 1
    return lo
# the Dwarven Mine's trapdoor area (fleet.rs in_dwarf_mine): a bot there is on a pickaxe trip and climbs out (dwarf_plan)
DWARF_MINE = (2960, 9780, 3080, 9900)
# Adamantite (doc 11 slice 4, 2026-11-25): rocks in the Wilderness count too (user, 2026-11-18: the Wilderness is OK; deaths are
# OK, 2026-11-25) when no hostile spawn reaches the rock (DANGER) and web walking reaches it from the Quartermaster with a trip
# risk <= TREE_RISK. Such a site banks at the Quartermaster's own bank (no booth within 120 tiles in the Wilderness: every load
# goes straight in, so a Digger carries nothing but its pickaxe). Kept out: the hobgoblin mine (7 rocks at 3075-3083,3754-3760:
# 24 hobgoblins within 3-5 tiles), the Dwarven Mine's 3 (king scorpions 2-3 tiles off, risk 152-161), Al Kharid's 2 (scorpions),
# Crandor and Edgeville dungeon (no path), Karamja (no bank within 120).
def in_wild(x, z): return 2944 <= x < 3392 and 3520 <= z < 6400
def ok_wild(x, z):
    return in_wild(x, z) and not any(abs(x - dx) <= r and abs(z - dz) <= r for dx, dz, r in DANGER)
# Mithril in the Wilderness (W3 charter smithing, 2026-11-28: the mithril ore toll; user: the Wilderness is first-class, deaths are
# OK): the pirates' hideout rocks pass the rules above. The 19 rocks of the hobgoblin mine sit inside the Iron Oath's hobgoblin pen
# (farm.rs HOBGOBLINS zone), where six Steels camp and kill the hobgoblins, so DANGER and the TREE_RISK cap are waived there (webwalk
# risk 161-291 from the Quartermaster, under the walk's MAX_RISK 330). Capped at PEN_CAP Diggers until a live run shows they mine
# rather than flee (a Digger leaves any npc that hits it: events.rs flee_attackers).
PEN_ZONES = [(3064, 3734, 3116, 3782)]
PEN_CAP = 6
# PEN_ON False since 2026-12-09: the hobgoblins (npc 122, aggressive, follow a fleeing Digger) kill a Digger on every trip (11 deaths in 113 min for one
# Digger, ~10 attacks a life, mithril ore lost on death, none banked), so the pen sites stay out until a Digger can mine there without the Steels' help.
PEN_ON = False
MAX_RISK = 330
def in_pen(x, z): return any(x0 <= x <= x1 and z0 <= z <= z1 for x0, z0, x1, z1 in PEN_ZONES)
def pen_ok(x, z):
    risk = ww_risk((x, z), 99)
    return in_pen(x, z) and risk is not None and risk <= MAX_RISK
# Mining training (W3, 2026-11-28; swarm minetrain.rs): the runite rocks need Mining 85, the Charter's best was 77 at ~3k xp/h on
# the guild coal (one Digger per rock, banked). Each training site is a 3-4 rock iron spot that one Digger works rock to rock as each
# respawns (no home rock), the ore dropped (iron: 132k notes in stock): ~25k xp/h with a rune pickaxe. The rocks leave the ore
# sites. Varrock east's are in a giant rat's reach (level 3), all of them, so task::gather works them anyway. The Fight Arena's rocks stay the hub's ore site (iteration 6:
# main wins; the 76 sites were dropped).
TRAIN = [  # (name, rocks, centre, min): the best Digger takes the 77 site first (fleet.rs best_site band)
    ('train_iron_varrock_east', [(3285, 3368), (3285, 3369), (3286, 3369)], (3286, 3368), 77),
]
TRAIN_ROCKS = {p for _, rocks, _, _ in TRAIN for p in rocks}
CRAFT_GUILD = (2929, 3278, 2943, 3290)   # the Crafting Guild building (brick walls at x 2943; rocks 2937-2943)
def ore_sites(ore, partial=False, wild=False, walk=False):
    t = MINING[ore]
    at = {p: ids['loc'][n] for n in t['rocks'] for p in locs.get(ids['loc'][n], [])}
    # walk: only rocks web walking reaches from the Quartermaster. The Crafting Guild's six clay rocks (2937-2943,3282-3285) are inside its
    # walls (door: Crafting 40 + apron): webwalk finds no path to four, and for the two on the east wall (x 2943) it ends outside at
    # (2944,3281), with a brick wall between that tile and the rock, so the engine would not let a Digger mine it from there
    if walk: at = {p: i for p, i in at.items() if ww_ok(p, 99) and not (CRAFT_GUILD[0] <= p[0] <= CRAFT_GUILD[2] and CRAFT_GUILD[1] <= p[1] <= CRAFT_GUILD[3])}
    at = {p: i for p, i in at.items() if p not in TRAIN_ROCKS}
    pen = ore == 'mithril'
    # coal/mithril: a safe rock stays if its neighbour isn't; underground rocks only by the rules above
    near_bank = lambda x, z: any(max(abs(b[1] - x), abs(b[2] - (z - UNDER))) <= 120 for b in IRON_BOOTHS)
    is_wild = lambda x, z: wild and ((ok_wild(x, z) and ww_ok((x, z), 99)) or (pen and pen_ok(x, z)))
    if partial: at = {p: i for p, i in at.items() if ((ok_under(*p) and near_bank(*p) and ww_ok(p, 99)) if p[1] >= UNDER else (ok_tile(*p) or is_wild(*p)))}
    left = set(at)
    while left:
        grp = [left.pop()]; q = list(grp)
        while q:
            c = q.pop()
            for p in [p for p in left if max(abs(p[0] - c[0]), abs(p[1] - c[1])) <= 10]: left.discard(p); grp.append(p); q.append(p)
        wild_grp = wild and all(in_wild(x, z) for x, z in grp)
        if not all(ok_tile(x, z) or (partial and z >= UNDER) or wild_grp for x, z in grp): continue
        c = [round(sum(p[0] for p in grp) / len(grp)), round(sum(p[1] for p in grp) / len(grp))]
        under = c[1] >= UNDER
        above = (c[0], c[1] - UNDER if under else c[1])
        b = FAL_W_BOOTH if wild_grp else min(IRON_BOOTHS, key=lambda b: max(abs(b[1] - above[0]), abs(b[2] - above[1])))
        if not wild_grp and max(abs(b[1] - above[0]), abs(b[2] - above[1])) > 120: continue
        assert not (under and any(DWARF_MINE[0] <= x <= DWARF_MINE[2] and DWARF_MINE[1] <= z <= DWARF_MINE[3] for x, z in grp)), f'{ore} rocks in the Dwarven Mine box: {grp}'
        # (45 min of respawns, was 25: qm_in is one desk and a coal Digger spent 22% of an hour in its line at 15 notes a visit, 2026-12-15)
        flush = max(5, min(28, round(2700 / t['respawn'])))
        # a bank within 100 tiles of the Quartermaster: notes every 2 loads (5 loads of coal at the guild is ~75 min a Digger)
        near_qm = max(abs(b[1] - QM_SPOT[0]), abs(b[2] - QM_SPOT[1])) <= 100
        # (an underground site is named after its bank above: the guild's centre is nearest Falador's park label)
        penned = wild_grp and all(in_pen(x, z) for x, z in grp)
        if penned and not PEN_ON: continue   # 2026-12-09: Diggers there die to the hobgoblins every trip and lose the ore (header of PEN_ZONES)
        site = {'name': ore + '_' + slug(place(b[1], b[2]) + ' underground' if under else ('hobgoblin mine' if penned else place(*c))), 'kind': 'mine', 'center': c, 'locs': [[at[p], p[0], p[1]] for p in sorted(grp)],
                'cap': min(len(grp), PEN_CAP) if penned else len(grp), 'skill': 'mine', 'min': entry_level(c, t['lvl']) if under else t['lvl'], 'haul_bank': list(b),  # one Digger per rock (fleet.rs home_rank)
                'ore': obj_ids[t['out']], 'cert': obj_ids['cert_' + t['out']],
                # a Digger sits on its own rock and gets one ore per respawn (mine.dbrow rock_respawnrate ticks, 0.6 s each): bank
                # at the ore count it has after ~25 min (a full pack at iron's 20 ticks; 15 coal at 100, 5 mithril at 400) and
                # carry a batch of 5 loads' notes to the Quartermaster, or a slow ore's notes never reach it
                'flush': flush, 'haul': (2 if near_qm else 5) * flush}
        if ore == 'clay': site['order_only'] = True   # dealt only on the Charter's clay order (fleet.rs best_site_with): no smelter wants clay
        # west of White Wolf Mountain: the Ardougne regional hub (user, 2026-11-17). Its iron stays in the local bank for
        # smelters at the Ardougne furnace; workers come and go by boat (BOATS below)
        # re-tool out west too (a lost pickaxe sailed Oli Glazer back east to Bob's, 2026-11-17): the Port Khazard
        # shopkeeper (khazardshop stock 1 = bronze pickaxe), coins from the hub bank
        if c[0] < 2800 and ore != 'iron': continue  # the hub's couriers and smelters take iron only
        if c[0] < 2800: site.update({'hub': 'ardougne', 'shop': [555, 0, 2641, 3171], 'bank': list(b)})
        # (the hobgoblin mine's rocks are two groups: a second site of one name gets its side)
        if any(s['name'] == site['name'] for s in sites):
            site['name'] += '_east' if c[0] > next(s for s in sites if s['name'] == site['name'])['center'][0] else '_west'
        sites.append(site)
for ore in ('iron', 'coal', 'mithril', 'adamantite'): ore_sites(ore, partial=ore != 'iron', wild=ore in ('mithril', 'adamantite'))
# Clay (iteration 12): the potter's Crafting 46 wants ~2.4k clay and the Quartermaster's notes are 0 (the Doric Gatherers that fed it were
# killed 2026-11-21; no Digger site mined it). Level 1 rocks, 6-tick respawn: the sites are every clay group clear of hostile spawns, reached by web walking and
# with a bank within 120 tiles: Rimmington's pair (the Crafting Guild's six are inside its walls, Varrock's three sit in a mugger's reach). The dealer sends Diggers there only on the Charter's clay order (steward.py clay_request:
# clay is no smelter ore, so the ore-demand shares never deal it).
ore_sites('clay', walk=True)
iron_at = {p: ids['loc'][n] for n in MINING['iron']['rocks'] for p in locs.get(ids['loc'][n], [])}
for name, rocks, centre, lvl in TRAIN:
    assert all(p in iron_at for p in rocks), f'{name}: not all iron rocks: {rocks}'
    sites.append({'name': name, 'kind': 'mine', 'center': list(centre), 'locs': [[iron_at[p], p[0], p[1]] for p in rocks], 'cap': 1, 'skill': 'mine',
                  'min': lvl, 'train': True})
# The runite keystone (W3, 2026-11-28; minetrain.rs): the Wilderness runite rocks (level 46, east of the lava maze). Mining 85; one
# Digger, dealt by its level band while the house holds fewer than 2 runite ore. Every ore is banked at once (flush 1: a rock respawns
# in 2400 ticks scaled by the player count) and carried to the Quartermaster (haul 1), like the Wilderness adamantite. One rock is in
# a deadly red spider's reach; task::gather works the calm one. (mine.dbrow's runite table runs on into the blurite and gem rows, so
# the rocks are named here.)
RUNE_ROCKS = sorted(p for n in ('runiterock1', 'runiterock2') for p in locs.get(ids['loc'][n], []) if in_wild(*p))
assert RUNE_ROCKS, 'no runite rocks in the Wilderness'
rune_at = {p: ids['loc'][n] for n in ('runiterock1', 'runiterock2') for p in locs.get(ids['loc'][n], [])}
sites.append({'name': 'runite_wilderness', 'kind': 'mine', 'center': [3061, 3883], 'locs': [[rune_at[p], p[0], p[1]] for p in RUNE_ROCKS], 'cap': 1,
              'skill': 'mine', 'min': 85, 'haul_bank': list(FAL_W_BOOTH), 'ore': obj_ids['runite_ore'], 'cert': obj_ids['cert_runite_ore'], 'flush': 1, 'haul': 1})
# furnace recipes (skill_smithing/configs/smelting/smelting.struct): the bars the smelters make from the Quartermaster's
# stock. `ore` x `n` plus `sec` x `sec_n` (coal) per bar; with 2+ coal in the pack an iron ore smelts to steel (smelting.rs2)
def smelting_recipes():
    structs, cur = {}, None
    for line in open(os.path.join(C, 'scripts/skill_smithing/configs/smelting/smelting.struct'), errors='ignore'):
        line = line.strip()
        m = re.match(r'^\[smelting_(\w+)_bar\]', line)
        if m: cur = structs[m[1]] = {}; continue
        if cur is not None and line.startswith('param='): k, v = line[6:].split(',', 1); cur[k] = v
    out = []
    for name in ('iron', 'steel', 'mithril', 'adamantite'):
        t = structs[name]
        out.append({'name': name, 'bar': obj_ids[t['product']], 'level': int(t['levelrequired']), 'ore': obj_ids[t['ingredient']],
                    'n': int(t['bar_count']), 'sec': obj_ids[t['ingredient_secondary']] if 'ingredient_secondary' in t else None,
                    'sec_n': int(t.get('ingredient_secondary_count', 0))})
    return out
recipes = smelting_recipes()
# the note stacks the Quartermaster trades (fleet.rs qm_trades): every mined ore's noted obj, in this order
trades = [{'name': o, 'ore': obj_ids[MINING[o]['out']], 'cert': obj_ids['cert_' + MINING[o]['out']]} for o in ('clay', 'copper', 'iron', 'coal', 'mithril', 'adamantite')]
# (mine.dbrow's runite table runs on into the next rows, so its 'out' is not runite ore: named here, like the runite site)
trades.append({'name': 'runite', 'ore': obj_ids['runite_ore'], 'cert': obj_ids['cert_runite_ore']})
# fishing (small net: shrimp 10 xp, anchovies 40 xp at 15). Draynor's 327 spot at 3086,3229 is next to the young dark
# wizards: dropped by the danger filter. Catherby (members) has a bank and a range next to the spots.
# Catherby (320) is off: every walking way in crosses White Wolf Mountain (aggressive wolves). 2026-11-17: ~100 of 81
# rebalanced fishers' deaths at 2842-2861,3470-3508 in 15 minutes.
# cooking locs (category cooking_oven = ranges, cooking_fire = fireplaces/fires; skill_cooking/scripts/cooking.rs2)
loc_cat, cur = {}, None
for dp, _, fns in os.walk(os.path.join(C, 'scripts')):
    for fn in fns:
        if not fn.endswith('.loc'): continue
        for line in open(os.path.join(dp, fn), errors='ignore'):
            m = re.match(r'^\[(\w+)\]', line)
            if m: cur = m[1]; continue
            if cur and line.startswith('category='): loc_cat[cur] = line.strip().split('=', 1)[1]
cook_locs = [(ids['loc'][n], x, z) for n, cat in loc_cat.items() if cat in ('cooking_oven', 'cooking_fire') and n in ids['loc']
             for x, z in locs.get(ids['loc'][n], [])]
ovens = {ids['loc'][n] for n, cat in loc_cat.items() if cat == 'cooking_oven' and n in ids['loc']}
# where each fishing spot type can be: it teleports every 280-530 ticks to a random free coord of its
# fishing_movement_enum (skill_fishing/scripts/fishing_movement.rs2). Rimmington's runs from 2986,3177 south to
# 2996,3155, 23 tiles from where the fishers waited: out of view, so all 91 sat out exec's 600 s timeout (2026-11-21).
# task::gather's Spot source walks these when no spot is in view.
def spot_positions(nid):
    name, fdir = id_name.get(nid), os.path.join(C, 'scripts/skill_fishing/configs')
    enum, cur = None, None
    for line in open(os.path.join(fdir, 'fishing.npc'), errors='ignore'):
        m = re.match(r'^\[(\w+)\]', line)
        if m: cur = m[1]; continue
        if cur == name and line.startswith('param=fishing_movement_enum,'): enum = line.strip().split(',', 1)[1]
    pts, cur = [], None
    for line in open(os.path.join(fdir, 'fishing_movement.enum'), errors='ignore'):
        m = re.match(r'^\[(\w+)\]', line)
        if m: cur = m[1]; continue
        v = re.match(r'^val=\d+,(\d+)_(\d+)_(\d+)_(\d+)_(\d+)', line)
        if cur == enum and v:
            lvl, mx, mz, lx, lz = map(int, v.groups())
            if lvl == 0: pts.append([mx * 64 + lx, mz * 64 + lz])
    return pts or [list(p[:2]) for p in npcs.get(nid, [])]
for nid, c in ((327, (3086, 3229)), (325, (2991, 3168))):
    if not all(ok_tile(*p) for p in npcs.get(nid, [])): print(f'fish {nid} at {c}: next to aggressive npcs; skipped'); continue
    site = {'name': 'fish_' + slug(place(*c)), 'kind': 'fish', 'center': list(c), 'npc': nid, 'cap': 120, 'skill': 'fish', 'min': 1, 'spots': spot_positions(nid)}
    # a local tool shop and bank (retool there instead of Port Sarim: Gerrant stocks 5 nets, ~1 a minute)
    if nid == 320: site.update({'shop': [576, 0, 2834, 3445], 'bank': [2213, 2809, 3442]})  # Harry; Catherby booths
    # cook the catch (fishing + cooking xp; the food is dropped, banking not needed for shrimp): the 2 nearest ranges /
    # fires within 45 tiles, one per bot by name hash (fleet.rs Fisher)
    # ranges only: no bot ever cooked on Rimmington's fireplace (2724 at 2967,3203; every use timed out from the
    # engine's approach tile, 2026-11-17), and players don't block each other at a range
    near_cook = sorted((max(abs(x - c[0]), abs(z - c[1])), [i, x, z]) for i, x, z in cook_locs if ok_tile(x, z) and i in ovens)
    site['cook'] = [l for d, l in near_cook if d <= 45][:1]
    # the fish desk's room: everyone (cooks and the fishers' shared line) waits inside it, not outside the east wall
    # (walls from m46_50: x 2963-2970, z 3209-3213 around the range at 2970,3209). Hand-placed: one range so far.
    # cooks idle on the range's approach tile; the fishers' line (gen-lines.mts) starts beside it and fills the room
    # The line runs straight up the room's east corridor (x 2968), out of its only door (north: 2969,3215→3217), along the
    # north wall and down the west side (user: "a straight line out of the door and wrapping around the building"; the
    # room-filling line wove round the furniture). Fishers arrive at cook_wait, just outside the door.
    if site['cook'] == [[2728, 2970, 3209]]:
        site.update({'cook_room': [2963, 3209, 2970, 3216], 'cook_wait': [2969, 3218], 'cook_idle': [2969, 3209],
                     'cook_line': [[2968, 3209], [2968, 3215], [2969, 3215], [2969, 3217], [2961, 3217], [2961, 3200]]})
    sites.append(site)
# the Fishing Guild (Fishing 68; fish_tiers, 2026-11-25): the rarefish spots (npc 312: op1 Cage = lobster with a lobster pot,
# Fishing 40; op3 Harpoon = tuna 35 / swordfish 50), a bank (booths 2585,3418-3422) and a range (2616,3396) all inside. The
# door (2611,3394) is gated in the webwalk graph by gen-webwalk.mts (loc_2025). Guild Fishers hand the raw fish to guild
# Cooks at the range; the Cooks bank the cooked fish at the guild booth. Tools: Gerrant, Port Sarim (stock 2 each, a
# restock every 400 ticks: fleet.rs fish_upgrade sends a few at a time). Rimmington keeps a crew (the dealer's cap).
GUILD_RANGE = [ids['loc']['range'], 2616, 3396]
if all(p in [tuple(x) for x in locs.get(ids['loc']['range'], [])] for p in [(2616, 3396)]) and 312 in npcs:
    gspots = spot_positions(312)
    g = {'name': 'fish_guild', 'kind': 'fish', 'center': [2606, 3417], 'npc': 312, 'cap': 35, 'skill': 'fish', 'min': 68, 'spots': gspots,
         'op': 1, 'tool': obj_ids['lobster_pot'], 'tool_slot': 4, 'tool_price': 60,
         'raw': [obj_ids[n] for n in ('raw_lobster', 'raw_tuna', 'raw_swordfish')],
         'cooked': [obj_ids[n] for n in ('lobster', 'tuna', 'swordfish')],
         'burnt': [obj_ids[n] for n in ('burnt_lobster', 'burntfish4', 'burnt_swordfish', 'burntfish2', 'burntfish3', 'burntfish5')],
         'cook': [GUILD_RANGE], 'cook_wait': [2615, 3397], 'cook_idle': [2615, 3396], 'cooks': 10, 'bank': [2213, 2585, 3419]}
    sites.append(g)
    sites.append({'name': 'fish_guild_harpoon', 'kind': 'fish', 'center': [2606, 3417], 'npc': 312, 'cap': 20, 'skill': 'fish', 'min': 68, 'spots': gspots,
                  'op': 3, 'tool': obj_ids['harpoon'], 'tool_slot': 3, 'tool_price': 40, 'desk': 'fish_guild',
                  'raw': g['raw'], 'cooked': g['cooked'], 'burnt': g['burnt']})
# The casket tier (autonomy iteration 14, swarm casket.rs): the Big Net (op1 `Net`, Fishing 16) at Catherby's memberfish spots (npc 322)
# rolls a casket 2/256 a cast, and 1/16 of the caskets hold the cosmic talisman (the Altar's keystone). Crewed (`crew` 0 = nobody until
# an order or control fleet.crews fills it), never dealt by best_site; Harry's shop (2834,3445) sells the net (stock slot 5) and the booths
# 2807-2811,3442 bank the talisman.
if 322 in npcs:
    sites.append({'name': 'fish_casket_catherby', 'kind': 'fish', 'center': [2843, 3432], 'npc': 322, 'cap': 8, 'skill': 'fish', 'min': 16,
                  'spots': spot_positions(322), 'op': 1, 'tool': obj_ids['big_net'], 'tool_slot': 5, 'tool_price': 30, 'crew': 0,
                  'shop': [576, 5, 2834, 3445], 'bank': [2213, 2809, 3442]})
# thieving (pickpocket men/women: 8 xp, 3 coins, level 1): the 12 spawns within 40 tiles of the Lumbridge respawn, since
# a death is the thief's heal (fleet.rs Job::Thief). Several thieves can pick one npc; cap by tick density for a start.
people = [ids['npc'][n] for n in ('man', 'man2', 'man3', 'woman', 'woman2', 'woman3')]
near = [(x, z) for i in people for x, z in npcs.get(i, []) if math.dist((x, z), SPAWN) <= 40]
if near:
    sites.append({'name': 'thieve_lumbridge', 'kind': 'thieve', 'center': [round(sum(p[0] for p in near) / len(near)), round(sum(p[1] for p in near) / len(near))],
                  'npcs': people, 'cap': 60, 'skill': 'thieve', 'min': 1})
# The farm crew (docs/BACKLOG.md 49): Farmers (npc 7, pickpocket level 10: 14.5 xp, 9 coins) north of Lumbridge. A crew of Thieves
# assigned by fleet.rs thieve_squad (never dealt by best_site: `squad`), one mark per `pickers` Thieves. Each squad is a Farmer
# spawn standing in open ground: the centre is a tile beside the spawn, in the walkable field (webwalk, doors shut). Slice 1 put the
# centre between the field's Farmer (3233,3308) and the one penned in the coop (3227,3290): (3230,3299), a yard behind a gate, so the
# crew was walked into the yard and clicked marks it could not reach (25% of its time on the penned one, 2026-12-16).
FARMER = ids['npc']['farmer1']
# (Farmer spawn, centre): each centre is a tile in the walkable ground beside its spawn (webwalk route 0 doors / entity_reachable, risk 0 from
# Lumbridge, no hostile spawn within 30 tiles in danger.json). (3240,3345) has no path from Lumbridge and is left out.
FARM_SPOTS = [((3233, 3308), (3234, 3306)), ((3262, 3325), (3263, 3323)), ((3165, 3324), (3166, 3322)), ((3154, 3293), (3154, 3294))]
for k, (spawn, centre) in enumerate(FARM_SPOTS):
    if spawn in npcs.get(FARMER, []):
        sites.append({'name': 'thieve_farms' if k == 0 else f'thieve_farms_{k + 1}', 'kind': 'thieve', 'center': list(centre),
                      'npcs': [FARMER], 'cap': 10 if k == 0 else 8, 'skill': 'thieve', 'min': 10, 'squad': 10 if k == 0 else 8, 'pickers': 8})
# the Quartermaster's ore site
rim =[p for n in ('copperrock1', 'copperrock2', 'ironrock1', 'ironrock2', 'clayrock1', 'clayrock2') for p in locs.get(ids['loc'][n], [])]
rim_at = {p: ids['loc'][n] for n in ('copperrock1', 'copperrock2', 'ironrock1', 'ironrock2', 'clayrock1', 'clayrock2') for p in locs.get(ids['loc'][n], [])}
gather = {'name': 'rim_mine', 'kind': 'gather', 'center': list(RIM_MINE),
          'locs': [[rim_at[p], p[0], p[1]] for p in rim if math.dist(p, RIM_MINE) <= 14]}

seen = {}
for s in sites:
    seen[s['name']] = seen.get(s['name'], 0) + 1
    if seen[s['name']] > 1: s['name'] += f"_{seen[s['name']]}"
# Centres the engine shows are sealed off. A cluster centroid can land on a tree whose standable neighbours form a
# pocket nobody can walk into. willow_market's centroid (3060,3252) is a willow beside a sealed 4-tile pocket
# (3059-3061, 3251-3252). Right after the Travel cutover (2026-11-17) its workers logged 36 "webwalk: no path ...
# 0,3060,3252~3", and the site was skipped fleet-wide. webwalk now arrives in the largest walkable area within r
# (render.rs arrival_area), so trips there work again. The pin still matters: it keeps the centre a real standable tile
# for exact or small-radius goals and for the fallback route graph (whose exit route from a blocked centre fails to
# generate), and it drops the locs that only the pocket reaches; the cap keeps its per-loc rate. Before adding a pin,
# check it with the engine: the centre is standable and reachable, and every loc left is workable from it with the
# doors shut.
PINNED = {
    # haul_bank by straight line picked Falador east (116 tiles) over Falador west (129). The Diggers' trips there ended
    # at its south-west corner (3008,3352), where web walking and the engine disagree on the way in: 889 re-plans and
    # relogs, ~470 iron notes stuck in their packs, smiths idle (2026-11-17). Falador west is the Quartermaster's bank.
    'iron_rimmington': {'haul_bank': list(FAL_W_BOOTH)},
    # the Mining Guild's nearest booth is that same Falador east one: bank at the Quartermaster's instead, every load goes
    # straight to it (fleet.rs iron_bank_trip qm_bank; 75 tiles from the guild ladder, risk 0)
    'coal_falador_underground': {'haul_bank': list(FAL_W_BOOTH)},
    'mithril_falador_underground': {'haul_bank': list(FAL_W_BOOTH)},
    # Lumbridge swamp's 2 adamantite rocks: the nearest booth is Al Kharid's (26 tiles, but a 503-tile walk round the fence).
    # Every load goes straight to the Quartermaster's bank instead (152 s), so no 25-note haul holds the ore back for hours
    'adamantite_lumbridge_swamp': {'haul_bank': list(FAL_W_BOOTH)},
    # Lumbridge swamp's coal and mithril: Al Kharid's booth is 347 ticks away by the fence detour (webwalk ETA), Falador west 248,
    # Draynor 88 (and 113 on from Draynor to the Quartermaster). Banked at Draynor, the notes go to the Quartermaster as a
    # `haul` batch (fleet.rs iron_bank_trip), so the long trip is made once per 135 coal / 35 mithril, not once per load.
    'coal_lumbridge_swamp': {'haul_bank': list(DRAYNOR_BOOTH)},
    'mithril_lumbridge_swamp': {'haul_bank': list(DRAYNOR_BOOTH)},
}
for s in sites:
    pin = PINNED.get(s['name'])
    if not pin: continue
    if 'haul_bank' in pin: s['haul_bank'] = pin['haul_bank']
    if 'center' not in pin: continue
    keep = [l for l in s['locs'] if [l[1], l[2]] not in pin.get('drop', [])]
    s.update(center=pin['center'], cap=s['cap'] * len(keep) // len(s['locs']), locs=keep)
for n in sorted(set(PINNED) - {s['name'] for s in sites}): print(f'WARN: pinned site {n} was not generated; re-check PINNED')
# Rounds (minetrain.rs, BACKLOG 53 trial): one Digger owns each set of adjacent rocks and works whichever is up, so a set takes
# one Digger's cap, not one per rock. The coal there respawns in ~88 ticks, a Digger waited ~78% of its time at an empty rock and
# its rock stood unworked while it hauled. The first four triples of the guild's rocks by walk (all within 2-3 tiles).
ROUNDS = {'coal_falador_underground': [[[3049, 9734], [3049, 9735], [3051, 9735]], [[3035, 9734], [3037, 9733], [3037, 9735]],
                                       [[3039, 9733], [3040, 9732], [3042, 9734]], [[3031, 9739], [3032, 9737], [3034, 9739]]]}
for s in sites:
    if s['name'] in ROUNDS:
        s['rounds'] = ROUNDS[s['name']]
        s['cap'] -= sum(len(r) - 1 for r in s['rounds'])
routes = {
    'f_spawn_to_qm': [0, list(SPAWN), list(QM_SPOT)],
    'f_qm_to_doric': [0, list(QM_SPOT), list(DORIC)],
    'f_doric_to_qm': [0, list(DORIC), list(QM_SPOT)],
    'f_spawn_to_rim': [0, list(SPAWN), list(RIM_MINE)],
    'f_rim_to_qm': [0, list(RIM_MINE), list(QM_SPOT)],
    'f_qm_to_rim': [0, list(QM_SPOT), list(RIM_MINE)],
}
# recovery (swarm::recovery) brings teleported bots to the Wizards' Tower ladder room: a way on from there to everything
TOWER = (3105, 3162)
for name, to in (('qm', QM_SPOT), ('rim', RIM_MINE), ('doric', DORIC)):
    routes[f'f_tower_to_{name}'] = [0, list(TOWER), list(to)]
for s in sites:
    routes[f"f_tower_to_{s['name']}"] = [0, list(TOWER), s['center']]
    routes[f"f_doric_to_{s['name']}"] = [0, list(DORIC), s['center']]
    routes[f"f_spawn_to_{s['name']}"] = [0, list(SPAWN), s['center']]
    # and a way out: every route above ends at the site, so a bot leaving a site no other route passes (oak_varrock,
    # 2026-11-17: 5 bots held there, "no route") had no edge to join. One exit to the spawn hub connects it to everything.
    routes[f"f_{s['name']}_to_spawn"] = [0, s['center'], list(SPAWN)]
# re-tooling (a death keeps only 3 items, so nets/axes/pickaxes get lost): coins from the Draynor bank (the tutorial
# leaves 25), a net at Gerrant's (Port Sarim), an axe or pickaxe at Bob's (Lumbridge). fleet.rs: retool()
DBANK, GERRANT, BOB = (3092, 3243), (3014, 3225), (3231, 3205)
for f, at in (('spawn', SPAWN), ('tower', TOWER)):
    routes[f'f_{f}_to_dbank'] = [0, list(at), list(DBANK)]
for f, at in (('spawn', SPAWN), ('tower', TOWER), ('dbank', DBANK)):
    routes[f'f_{f}_to_gerrant'] = [0, list(at), list(GERRANT)]
    routes[f'f_{f}_to_bob'] = [0, list(at), list(BOB)]
for s in sites:
    if s['kind'] == 'fish':
        routes[f"f_{s['name']}_to_dbank"] = [0, s['center'], list(DBANK)]
        routes[f"f_{s['name']}_to_gerrant"] = [0, s['center'], list(GERRANT)]
        routes[f"f_gerrant_to_{s['name']}"] = [0, list(GERRANT), s['center']]
        if s.get('cook_wait'):
            routes[f"f_{s['name']}_to_cookq"] = [0, s['center'], s['cook_wait']]
            routes[f"f_cookq_{s['name']}_back"] = [0, s['cook_wait'], s['center']]
        for i, (_, x, z) in enumerate(s.get('cook', [])):
            routes[f"f_{s['name']}_to_cook{i}"] = [0, s['center'], [x, z]]
            routes[f"f_cook{i}_{s['name']}_back"] = [0, [x, z], s['center']]
approach = [[FAL_W_BOOTH[0], 0, FAL_W_BOOTH[1], FAL_W_BOOTH[2], [FAL_W_BOOTH[1], FAL_W_BOOTH[2] + 2]]]
# Boats (nav.rs boat edges; user 2026-11-17: ship travel, paid for by the thieves). Each: talk to `npc` near `stand`,
# answer `choices`, the voyage drops us on `deck` (level 1), cross `plank` to `land`. Positions from the engine
# (sailors.rs2, captain_barnaby.rs2, customs_officer.rs2, gangplank.rs2: disembark lands 2 tiles off the deck spot).
SARIM_DOCK, MUSA, BRIM_DOCK, ARDY_DOCK = [3029, 3217], [2956, 3145], [2772, 3233], [2683, 3271]
BOATS = [
    {'name': 'sarim_to_karamja', 'stand': SARIM_DOCK, 'npc': 376, 'choices': ['Yes please.'], 'deck': [1, 2956, 3143], 'plank': [2082, 2956, 3144], 'land': MUSA},
    {'name': 'karamja_to_sarim', 'stand': MUSA, 'npc': 380, 'choices': ['journey on this ship', 'Search away', 'Ok.'], 'deck': [1, 3032, 3217], 'plank': [2084, 3031, 3217], 'land': SARIM_DOCK},
    {'name': 'brimhaven_to_ardougne', 'stand': BRIM_DOCK, 'npc': 380, 'choices': ['journey on this ship', 'Search away', 'Ok.'], 'deck': [1, 2683, 3268], 'plank': [2086, 2683, 3269], 'land': ARDY_DOCK},
    {'name': 'ardougne_to_brimhaven', 'stand': ARDY_DOCK, 'npc': 381, 'choices': ['Yes please.'], 'deck': [1, 2775, 3234], 'plank': [2088, 2774, 3234], 'land': BRIM_DOCK},
]
for a, b, pa, pb in (('qm', 'sarim_dock', list(QM_SPOT), SARIM_DOCK), ('spawn', 'sarim_dock', list(SPAWN), SARIM_DOCK), ('musa', 'brim_dock', MUSA, BRIM_DOCK)):
    routes[f'f_{a}_to_{b}'] = [0, pa, pb]; routes[f'f_{b}_to_{a}'] = [0, pb, pa]
for s in sites:
    if s.get('hub') == 'ardougne':
        routes[f"f_ardy_dock_to_{s['name']}"] = [0, ARDY_DOCK, s['center']]; routes[f"f_{s['name']}_to_ardy_dock"] = [0, s['center'], ARDY_DOCK]
        routes[f"f_{s['name']}_to_khazard_shop"] = [0, s['center'], [2641, 3172]]; routes[f"f_khazard_shop_to_{s['name']}"] = [0, [2641, 3172], s['center']]
# haulers: the mine ↔ its bank, and the bank ↔ the Quartermaster
for s in sites:
    if s.get('haul_bank'):
        bt = [s['haul_bank'][1], s['haul_bank'][2] + 1]
        routes[f"f_{s['name']}_to_hbank"] = [0, s['center'], bt]
        routes[f"f_hbank_{s['name']}_back"] = [0, bt, s['center']]
        if max(abs(bt[0] - QM_SPOT[0]), abs(bt[1] - QM_SPOT[1])) > 10 and not s.get('hub'):
            routes[f"f_hbank_{s['name']}_to_qm"] = [0, bt, list(QM_SPOT)]
            routes[f"f_qm_to_{s['name']}"] = [0, list(QM_SPOT), s['center']]
        approach.append([s['haul_bank'][0], 0, s['haul_bank'][1], s['haul_bank'][2], s['center']])
# the bronze smithy (fleet.rs Job::Smith, user 2026-11-17): smiths pick up the copper and tin the Diggers drop at the
# Varrock SE mine, smelt at the Lumbridge furnace, smith at the Varrock west anvils (no town has furnace + anvil + bank)
smine = next((s for s in sites if s['name'] == 'mine_exam_centre'), None)  # pinned: new mine sites mustn't move the smiths
smithy = None
if smine:
    smithy = {'mine': smine['name'], 'furnace': [ids['loc']['furnace1'], 3226, 3255],
              'anvils': [[ids['loc']['anvil'], 3188, z] for z in (3421, 3424, 3426)], 'store': [3210, 3246]}
    fx, fz = smithy['furnace'][1:]
    ax, az = 3188, 3424
    for a, b, pa, pb in (('mine', 'furnace', smine['center'], [fx, fz]), ('furnace', 'anvil', [fx, fz], [ax, az]), ('anvil', 'mine', [ax, az], smine['center'])):
        routes[f'f_smith_{a}_to_{b}'] = [0, pa, pb]
        routes[f'f_smith_{b}_to_{a}'] = [0, pb, pa]
    routes['f_smith_furnace_to_store'] = [0, [fx, fz], smithy['store']]
    routes['f_smith_store_to_furnace'] = [0, smithy['store'], [fx, fz]]
    approach.append([smithy['furnace'][0], 0, fx, fz, smine['center']])
    # iron (fleet.rs iron_plan): smelt at Falador (furnace1 at 2975,3368, 26 tiles from the west bank where the
    # Quartermaster holds the iron notes), smith at the Varrock west anvils next to that bank
    routes['f_falbank_to_furnace'] = [0, list(QM_SPOT), [2975, 3368]]; routes['f_furnace_to_falbank'] = [0, [2975, 3368], list(QM_SPOT)]
    # Varrock west booths are a column at x 3186 (z 3436-3446, every 2) served from the west: (3186,3437) is counter
    # (f_varbank_to_anvil from it was a FAIL), the booth fleet.rs VAR_W_BOOTH (3186,3436) is used from (3185,3436)
    VAR_BANK = [3185, 3436]
    routes['f_varbank_to_anvil'] = [0, VAR_BANK, [3188, 3424]]; routes['f_anvil_to_varbank'] = [0, [3188, 3424], VAR_BANK]
    approach.append([ids['loc']['bankbooth'], 0, 3186, 3436, [3188, 3424]])
    approach.append([ids['loc']['furnace1'], 0, 2975, 3368, list(QM_SPOT)])
# better pickaxes (fleet.rs pickaxe_trip): Nurmof is under the Dwarven Mine trapdoor north of Falador (3019,3450)
for a, pa in (('qm', list(QM_SPOT)), ('spawn', list(SPAWN))):
    routes[f'f_{a}_to_trapdoor'] = [0, pa, [3019, 3451]]; routes[f'f_trapdoor_to_{a}'] = [0, [3019, 3451], pa]
    for i, x, z in smithy['anvils']: approach.append([i, 0, x, z, [fx, fz]])
# cooking locs: ranges have forceapproach (Rimmington's is usable from the west only; bots stood east of it and every
# use timed out, 2026-11-17): the engine-checked tile, walked from the site
for s in sites:
    for i, x, z in s.get('cook', []): approach.append([i, 0, x, z, s['center']])

out = {'smithy': smithy, 'dbank': DBANK, 'gerrant': GERRANT, 'bob': BOB, 'spawn': SPAWN, 'qm_spot': QM_SPOT, 'fal_w_booth': FAL_W_BOOTH, 'doric': DORIC, 'gather': gather, 'sites': sites, 'trades': trades, 'recipes': recipes}
os.makedirs(os.path.join(ROOT, 'bots/data'), exist_ok=True)
json.dump(out, open(os.path.join(ROOT, 'bots/data/fleet-sites.json'), 'w'), indent=1)
# desk lines (gen-lines.mts): where bots stand waiting their turn, k-th in line on tile k (swarm::line)
lines = {s['name']: {'via': s['cook_line']} for s in sites if s.get('cook_line')}
json.dump({'routes': routes, 'approach': approach, 'lines': lines, 'boats': BOATS}, open(os.path.join(ROOT, 'bots/data/fleet-routes-def.json'), 'w'), indent=1)
for s in sites: print(f"{s['kind']:5} {s['name']:28} center {s['center']} {len(s.get('locs', []))} locs cap {s.get('cap')}")
print(f"gather rim_mine: {len(gather['locs'])} rocks; {len(routes)} routes")
if CHECK:
    bad = [p for p in OUTS if open(p, 'rb').read() != BEFORE.get(p)]
    for p in OUTS:
        if p in BEFORE: open(p, 'wb').write(BEFORE[p])
    if bad:
        print('gen-fleet-sites --check: NOT reproducible, differs: ' + ', '.join(os.path.relpath(p, ROOT) for p in bad)); sys.exit(1)
    print('gen-fleet-sites --check: reproduces the committed files')
