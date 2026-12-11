#!/usr/bin/env python3
"""Generate the data half of Farming (docs/factions/features/farming.md) into a content checkout.

Reads what the shared importer (bots/tools/cache_import.py) wrote: the rev-377 patch multilocs in
scripts/_import/r377/configs/loc (their "children by value" comment is the parent -> child table) and the patch
tiles the importer placed in maps/*.jm2. Writes scripts/skill_farming/configs/_gen/:
  farming_gen.enum    value -> child loc, one enum per patch type (the 377 varbit encoding, kept as is)
  farming_gen.dbrow   one row per patch (site, type, base loc, every tile) and one per crop
  farming_gen.varp    two perm varps per patch (state, minute of the last growth tick applied)
  ../scripts/_gen/farming_gen.rs2  per-patch varp get/set switches (RuneScript has no indirect varp access)
  (plus the Master Farmer and allotment seed tables as procs)
and, for the bots (they read patches as a client does: the loc type they are sent), bots/data/farming.json:
  every child loc id -> what it shows (patch type, weeds / growing / grown / watered / diseased / dead, stage, the
  crops it can be), the sites (patch tiles, leprechaun, gardener, water), crops, tools and interface ids. Our ids:
  rerun after `cache_import.py rebase-ids` moves them (the orchestrator's merge).

  bots/tools/gen-farming.py ~/rsarmy/wt/content-farming
"""
import json
import os
import re
import sys

CONTENT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.environ.get('RSARMY_HOME', os.path.expanduser('~/rsarmy')), 'wt/content-farming')
BOTS_JSON = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'data', 'farming.json')
IMP = os.path.join(CONTENT, 'scripts/_import/r377/configs/loc')
OUT = os.path.join(CONTENT, 'scripts/skill_farming/configs/_gen')
OUT_RS = os.path.join(CONTENT, 'scripts/skill_farming/scripts/_gen')

# patch types (int constants ^farming_type_* in farming.constant)
ALLOT, FLOWER, HERB, BIN = 1, 2, 3, 4
TYPE_NAME = {ALLOT: 'allotment', FLOWER: 'flower', HERB: 'herb', BIN: 'bin'}

# (patch id, site, label, type, later base loc id, square)
# Sites and parents from the rev 377 maps (cache_import.py import locs ... --multi parent): Falador 47_51,
# Catherby 43_54, Ardougne 41_52. North/south by the placed tiles.
PATCHES = [
    (0, 'falador', 'north-west', ALLOT, 8550, (47, 51)),
    (1, 'falador', 'south-east', ALLOT, 8551, (47, 51)),
    (2, 'falador', 'flower', FLOWER, 7847, (47, 51)),
    (3, 'falador', 'herb', HERB, 8150, (47, 51)),
    (4, 'falador', 'bin', BIN, 7836, (47, 51)),
    (5, 'catherby', 'north', ALLOT, 8552, (43, 54)),
    (6, 'catherby', 'south', ALLOT, 8553, (43, 54)),
    (7, 'catherby', 'flower', FLOWER, 7848, (43, 54)),
    (8, 'catherby', 'herb', HERB, 8151, (43, 54)),
    (9, 'catherby', 'bin', BIN, 7837, (43, 54)),
    (10, 'ardougne', 'north', ALLOT, 8554, (41, 52)),
    (11, 'ardougne', 'south', ALLOT, 8555, (41, 52)),
    (12, 'ardougne', 'flower', FLOWER, 7849, (41, 52)),
    (13, 'ardougne', 'herb', HERB, 8152, (41, 52)),
    (14, 'ardougne', 'bin', BIN, 7839, (41, 52)),
]
SITE_FLOWER = {'falador': 2, 'catherby': 7, 'ardougne': 12}

# Crops. Sources: OSRS wiki Allotment_patch / Flower_patch / Herb_patch (levels, xp, stages, seeds per patch),
# Elstan (payments), Disease_(Farming) (herb 27/128), Farming#Variable crop yield (herbs CTShigh 80).
# xp in tenths (stat_advance). base = the 377 varbit value of the seed stage; grown = base + ticks.
# cts low/high out of 256 and disease /128 for allotments and flowers are UNPUBLISHED: ours (see farming.rs2).
# (name, type, seed later id, product (ours name or later id), level, plant xp, harvest xp, base, ticks,
#  seeds, cts_low, cts_high, disease/128, payment (later id or name), payment count, protecting flower)
CROPS = [
    ('potato', ALLOT, 5318, 'potato', 1, 80, 90, 6, 4, 3, 101, 180, 12, 6032, 2, 'marigold'),
    ('onion', ALLOT, 5319, 'onion', 5, 95, 105, 13, 4, 3, 105, 180, 12, 5438, 1, 'marigold'),
    ('cabbage', ALLOT, 5324, 'cabbage', 7, 100, 115, 20, 4, 3, 107, 180, 12, 5458, 1, 'rosemary'),
    ('tomato', ALLOT, 5322, 'tomato', 12, 125, 140, 27, 4, 3, 112, 180, 12, 5478, 2, 'marigold'),
    ('sweetcorn', ALLOT, 5320, 5986, 20, 170, 190, 34, 6, 3, 120, 180, 12, 5931, 10, None),
    ('strawberry', ALLOT, 5323, 5504, 31, 260, 290, 43, 6, 3, 130, 180, 12, 5386, 1, None),
    ('watermelon', ALLOT, 5321, 5982, 47, 485, 545, 52, 8, 3, 140, 180, 12, 5970, 10, 'nasturtium'),
    ('marigold', FLOWER, 5096, 6010, 2, 85, 470, 8, 4, 1, 0, 0, 12, None, 0, None),
    ('rosemary', FLOWER, 5097, 6014, 11, 120, 665, 13, 4, 1, 0, 0, 12, None, 0, None),
    ('nasturtium', FLOWER, 5098, 6012, 24, 195, 1110, 18, 4, 1, 0, 0, 12, None, 0, None),
    ('woad', FLOWER, 5099, 'woadleaf', 25, 205, 1155, 23, 4, 1, 0, 0, 12, None, 0, None),
    ('limpwurt', FLOWER, 5100, 'limpwurt_root', 26, 215, 1200, 28, 4, 1, 0, 0, 12, None, 0, None),
    ('guam', HERB, 5291, 'unidentified_guam', 9, 110, 125, 4, 4, 1, 24, 80, 27, None, 0, None),
    ('marrentill', HERB, 5292, 'unidentified_marentill', 14, 135, 150, 4, 4, 1, 28, 80, 27, None, 0, None),
    ('tarromin', HERB, 5293, 'unidentified_tarromin', 19, 160, 180, 4, 4, 1, 31, 80, 27, None, 0, None),
    ('harralander', HERB, 5294, 'unidentified_harralander', 26, 215, 240, 4, 4, 1, 36, 80, 27, None, 0, None),
    ('ranarr', HERB, 5295, 'unidentified_ranarr', 32, 270, 305, 4, 4, 1, 39, 80, 27, None, 0, None),
    ('toadflax', HERB, 5296, 'unidentified_toadflax', 38, 340, 385, 4, 4, 1, 43, 80, 27, None, 0, None),
    ('irit', HERB, 5297, 'unidentified_irit', 44, 430, 485, 4, 4, 1, 46, 80, 27, None, 0, None),
    ('avantoe', HERB, 5298, 'unidentified_avantoe', 50, 545, 615, 4, 4, 1, 50, 80, 27, None, 0, None),
    ('kwuarm', HERB, 5299, 'unidentified_kwuarm', 56, 690, 780, 4, 4, 1, 54, 80, 27, None, 0, None),
    ('snapdragon', HERB, 5300, 'unidentified_snapdragon', 62, 875, 985, 4, 4, 1, 57, 80, 27, None, 0, None),
    ('cadantine', HERB, 5301, 'unidentified_cadantine', 67, 1065, 1200, 4, 4, 1, 60, 80, 27, None, 0, None),
    ('lantadyme', HERB, 5302, 'unidentified_lantadyme', 73, 1345, 1515, 4, 4, 1, 64, 80, 27, None, 0, None),
    ('dwarf_weed', HERB, 5303, 'unidentified_dwarf_weed', 79, 1705, 1920, 4, 4, 1, 67, 80, 27, None, 0, None),
    ('torstol', HERB, 5304, 'unidentified_torstol', 85, 1995, 2245, 4, 4, 1, 70, 80, 27, None, 0, None),
]


# Master Farmer pickpocket (OSRS wiki Master_Farmer, per-drop rates from 3.47M samples): (seed, min, max, 1/rate).
# Herb rates with a range on the wiki take the lower-level end (the common case). Left out: snape grass (no 377
# assets), the special table (mushroom, belladonna, cactus, seaweed, potato cactus: Season 2 patches).
MASTER_FARMER = [
    (5318, 1, 4, 5.65), (5319, 1, 3, 7.53), (5324, 1, 3, 14.4), (5322, 1, 2, 15.7), (5320, 1, 2, 45.2),
    (5323, 1, 1, 90.4), (5321, 1, 1, 189),
    (5305, 1, 12, 18), (5307, 1, 9, 18), (5308, 1, 6, 23.9), (5306, 1, 9, 24.1), (5309, 1, 6, 36.1),
    (5310, 1, 6, 72.2), (5311, 1, 3, 142),
    (5096, 1, 1, 21.8), (5098, 1, 1, 32.9), (5097, 1, 1, 50.9), (5099, 1, 1, 68.9), (5100, 1, 1, 86.3),
    (5101, 1, 1, 25.8), (5102, 1, 1, 36.8), (5103, 1, 1, 51.5), (5104, 1, 1, 129), (5105, 1, 1, 355), (5106, 1, 1, 937),
    (5291, 1, 1, 58.36), (5292, 1, 1, 95.6), (5293, 1, 1, 140), (5294, 1, 1, 206), (5295, 1, 1, 268.75),
    (5296, 1, 1, 443), (5297, 1, 1, 651), (5298, 1, 1, 947), (5299, 1, 1, 1389), (5300, 1, 1, 1854.4),
    (5301, 1, 1, 2976), (5302, 1, 1, 4167), (5303, 1, 1, 6944), (5304, 1, 1, 9271.98),
]
# The allotment seed table, out of 128 (OSRS wiki Drop_table): potato 64 (1-4), onion 32 (1-3), cabbage 16 (1-3),
# tomato 8 (1-2), sweetcorn 4, strawberry 2, watermelon 1, snape grass 1 (no 377 assets: nothing). Ours: sweetcorn 1-2.
ALLOTMENT_TABLE = [(5318, 1, 4, 64), (5319, 1, 3, 32), (5324, 1, 3, 16), (5322, 1, 2, 8), (5320, 1, 2, 4),
                   (5323, 1, 1, 2), (5321, 1, 1, 1)]


def later_name(kind, i):
    m = json.load(open(os.path.join(CONTENT, 'scripts/_import/import-map.json')))
    return m[kind][str(i)]['name']


def children(later_id):
    txt = open(os.path.join(IMP, f'loc377_{later_id}.loc')).read()
    m = re.search(r'// children by value: (.*)', txt)
    out = {}
    for kv in m.group(1).split():
        k, v = kv.split('=')
        out[int(k)] = None if v == '-' else v
    return out


def pack(kind):
    d = {}
    for line in open(os.path.join(CONTENT, f'pack/{kind}.pack')):
        if '=' in line:
            i, n = line.strip().split('=', 1)
            d[n] = int(i)
    return d


def tiles(base_name, square):
    mx, mz = square
    our = pack('loc')[base_name]
    out = []
    sec = None
    for line in open(os.path.join(CONTENT, f'maps/m{mx}_{mz}.jm2')):
        line = line.rstrip('\n')
        if line.startswith('===='):
            sec = line
            continue
        if sec == '==== LOC ====' and line:
            a, b = line.split(':', 1)
            lv, x, z = map(int, a.split())
            if int(b.split()[0]) == our:
                out.append((lv, mx, mz, x, z))
    return sorted(out)


def main():
    os.makedirs(OUT, exist_ok=True)
    hdr = '// GENERATED by bots/tools/gen-farming.py from the rev 377 import; do not hand-edit\n'
    # enums: one per patch type, from that type's first base loc (the children are the same at every site)
    enum = [hdr]
    for t in (ALLOT, FLOWER, HERB, BIN):
        base = next(p[4] for p in PATCHES if p[3] == t)
        kids = children(base)
        enum.append(f'[farming_children_{TYPE_NAME[t]}]\ninputtype=int\noutputtype=loc\ndefault=null')
        for v in sorted(kids):
            if kids[v]:
                enum.append(f'val={v},{kids[v]}')
        enum.append('')
        # the same as ints (the test cheat ~farmcheck prints them for the harness to compare with its client)
        locids = pack('loc')
        enum.append(f'[farming_child_ids_{TYPE_NAME[t]}]\ninputtype=int\noutputtype=int\ndefault=-1')
        for v in sorted(kids):
            if kids[v]:
                enum.append(f'val={v},{locids[kids[v]]}')
        enum.append('')
    # sacks and baskets (later ids from the 377 cache): kind * 16 + count; 0 count = the empty sack / basket
    cont = [(1, 5418, 5420, 10), (2, 5418, 5440, 10), (3, 5418, 5460, 10), (4, 5376, 5378, 5)]
    enum.append('[farming_container]\ninputtype=obj\noutputtype=int\ndefault=-1')
    enum.append(f'val={later_name("obj", 5418)},0\nval={later_name("obj", 5376)},64')
    for (k, empty, first, mx) in cont:
        for n in range(1, mx + 1):
            enum.append(f'val={later_name("obj", first + 2 * (n - 1))},{k * 16 + n}')
    enum.append('\n[farming_container_obj]\ninputtype=int\noutputtype=namedobj\ndefault=null')
    for (k, empty, first, mx) in cont:
        enum.append(f'val={k * 16},{later_name("obj", empty)}')
        for n in range(1, mx + 1):
            enum.append(f'val={k * 16 + n},{later_name("obj", first + 2 * (n - 1))}')
    enum.append('')
    # what the tool leprechaun notes (Tool_Leprechaun: produce and herbs), where our cache has the note
    objs = pack('obj')
    notable = [c[3] if isinstance(c[3], str) else later_name('obj', c[3]) for c in CROPS]
    notable += ['guam_leaf', 'marentill', 'tarromin', 'harralander', 'ranarr_weed', 'toadflax', 'irit_leaf', 'avantoe',
                'kwuarm', 'snapdragon', 'cadantine', 'lantadyme', 'dwarf_weed', 'torstol', later_name('obj', 6055)]
    enum.append('[farming_note]\ninputtype=obj\noutputtype=namedobj\ndefault=null')
    for n in notable:
        if f'cert_{n}' in objs:
            enum.append(f'val={n},cert_{n}')
    enum.append('')
    open(os.path.join(OUT, 'farming_gen.enum'), 'w').write('\n'.join(enum))

    rows = [hdr]
    for (pid, site, label, t, base, sq) in PATCHES:
        bn = later_name('loc', base)
        ts = tiles(bn, sq)
        if not ts:
            sys.exit(f'patch {pid} ({site} {label}): no tiles of {bn} in maps/m{sq[0]}_{sq[1]}.jm2; run the import first')
        rows.append(f'[farming_patch_{pid}]\ntable=farming_patch\ndata=patch,{pid}\ndata=type,{t}\ndata=base,{bn}')
        rows.append(f'data=site,{site}\ndata=label,{label}\ndata=flower,{SITE_FLOWER[site]}')
        for (lv, mx, mz, x, z) in ts:
            rows.append(f'data=tile,{lv}_{mx}_{mz}_{x}_{z}')
        rows.append('')
    for idx, c in enumerate(CROPS, 1):
        (name, t, seed, prod, lvl, pxp, hxp, base, ticks, seeds, lo, hi, dis, pay, payn, flower) = c
        seed_n = later_name('obj', seed)
        prod_n = prod if isinstance(prod, str) else later_name('obj', prod)
        rows.append(f'[farming_crop_{name}]\ntable=farming_crop\ndata=crop,{idx}\ndata=type,{t}\ndata=seed,{seed_n}')
        rows.append(f'data=product,{prod_n}\ndata=level,{lvl}\ndata=plantxp,{pxp}\ndata=harvestxp,{hxp}')
        rows.append(f'data=base,{base}\ndata=ticks,{ticks}\ndata=seeds,{seeds}\ndata=cts,{lo},{hi}\ndata=disease,{dis}')
        rows.append(f'data=name,{name.replace("_", " ")}')
        if pay is not None:
            pay_n = pay if isinstance(pay, str) else later_name('obj', pay)
            rows.append(f'data=payment,{pay_n},{payn}')
        if flower:
            rows.append(f'data=protectedby,{next(i for i, cc in enumerate(CROPS, 1) if cc[0] == flower)}')
        rows.append('')
    open(os.path.join(OUT, 'farming_gen.dbrow'), 'w').write('\n'.join(rows))

    varps = [hdr]
    for (pid, *_rest) in PATCHES:
        varps.append(f'[farming_p{pid}]\nscope=perm\nprotect=no\n\n[farming_t{pid}]\nscope=perm\nprotect=no\n')
    open(os.path.join(OUT, 'farming_gen.varp'), 'w').write('\n'.join(varps))

    rs = [hdr]
    for what in ('p', 't'):
        rs.append(f'[proc,farming_get{what}](int $patch)(int)\nswitch_int ($patch) {{')
        for (pid, *_r) in PATCHES:
            rs.append(f'    case {pid} : return(%farming_{what}{pid});')
        rs.append('}\nreturn(0);\n')
        rs.append(f'[proc,farming_set{what}](int $patch, int $value)\nswitch_int ($patch) {{')
        for (pid, *_r) in PATCHES:
            rs.append(f'    case {pid} : %farming_{what}{pid} = $value;')
        rs.append('}\n')
    # Master Farmer: one roll per pickpocket, weights in 1/100000
    rs.append('[proc,farming_master_farmer_seed]()(namedobj, int)\ndef_int $r = random(100000);')
    acc = 0
    for (o, lo, hi, rate) in MASTER_FARMER:
        acc += round(100000 / rate)
        rs.append(f'if ($r < {acc}) return({later_name("obj", o)}, ~random_range({lo}, {hi}));')
    rs.append('return(null, 0);\n')
    rs.append('[proc,farming_allotment_seed_table]()(namedobj, int)\ndef_int $r = random(128);')
    acc = 0
    for (o, lo, hi, w) in ALLOTMENT_TABLE:
        acc += w
        rs.append(f'if ($r < {acc}) return({later_name("obj", o)}, ~random_range({lo}, {hi}));')
    rs.append('return(null, 0);\n')
    os.makedirs(OUT_RS, exist_ok=True)
    open(os.path.join(OUT_RS, 'farming_gen.rs2'), 'w').write('\n'.join(rs))
    trees_gen(hdr)
    f2_gen(hdr)
    bots_json()
    print(f'wrote {OUT}: {len(PATCHES)} patches, {len(CROPS)} crops, {len(TREE_PATCHES)} tree patches; {BOTS_JSON}')


# ---- F2: tree patches (OSRS wiki Tree_patch, Farming_tick: 40-minute cycle) ----
# (patch, site, later base loc, square, gardener later npc id). The Gnome Stronghold's tree patch has no rev 377 parent.
TREE_PATCHES = [
    (0, 'falador', 8389, (46, 52), 2340),    # Heskel, Falador Park
    (1, 'taverley', 8388, (45, 53), 2339),   # Alain
    (2, 'varrock', 8390, (50, 54), 2341),    # Treznor, Varrock Palace
    (3, 'lumbridge', 8391, (49, 50), 2342),  # Fayeth
]
# (name, level, plant xp x10, check-health xp x10, 377 base value, growth ticks, seed, seedling, watered seedling,
#  sapling, roots, our woodcutting row, payment later obj, count). Tree_patch: levels, xp, stages, payments.
TREES = [
    ('oak', 15, 140, 4673, 8, 4, 5312, 5358, 5364, 5370, 6043, 'oak_tree_table', 5968, 1),
    ('willow', 30, 250, 14565, 15, 6, 5313, 5359, 5365, 5371, 6045, 'willow_tree_table', 5386, 1),
    ('maple', 45, 450, 34034, 24, 8, 5314, 5360, 5366, 5372, 6047, 'maple_tree_table', 5396, 1),
    ('yew', 60, 810, 70699, 35, 10, 5315, 5361, 5367, 5373, 6049, 'yew_tree_table', 6016, 10),
    ('magic', 75, 1455, 137683, 48, 12, 5316, 5362, 5368, 5374, 6051, 'magic_tree_table', 5974, 25),
]


# ---- F2: fruit trees, bushes, hops (farming_f2.rs2). Kinds: 1 fruit tree, 2 bush, 3 hops ----
FRUIT, BUSH, HOPS = 1, 2, 3
KIND_NAME = {FRUIT: 'fruit', BUSH: 'bush', HOPS: 'hops'}
# (patch, kind, site, later base loc, square, gardener later npc). Varps farming_f2_<patch> = 520 + patch.
F2_PATCHES = [
    (0, FRUIT, 'gnome_stronghold', 7962, (38, 53), 2343),   # Bolongo
    (1, FRUIT, 'tree_gnome_village', 7963, (38, 49), 2344), # Gileth
    (2, FRUIT, 'brimhaven', 7964, (43, 50), 2330),          # Garth
    (3, FRUIT, 'catherby', 7965, (44, 53), 2331),           # Ellena
    (4, BUSH, 'champions_guild', 7577, (49, 52), 2335),     # Dreven
    (5, BUSH, 'rimmington', 7578, (45, 50), 2336),          # Taria
    (6, BUSH, 'ardougne', 7580, (40, 50), 2338),            # Torrell
    (7, HOPS, 'yanille', 8173, (40, 48), 2332),             # Selena
    (8, HOPS, 'entrana', 8174, (43, 52), 2327),             # Francis
    (9, HOPS, 'lumbridge', 8175, (50, 51), 2333),           # Vasquen
    (10, HOPS, 'mcgrubors', 8176, (41, 55), 2334),          # Rhonen
]
# Crops: (kind, name, level, seeds per patch, plant xp x10, check xp x10, harvest xp x10, 377 base value, ticks, cycle,
#  seed, product (ours name or later id), payment (ours name or later id or None), payment count,
#  seedling, watered seedling, sapling (fruit trees only)).
# Sources: OSRS wiki Fruit_tree_patch + each seed page (Apple_tree_seed: 22 / 1,199.5 / 8.5; the others the same
# infobox fields), Bush_patch, Hops_patch (levels, seeds, xp, stages, payments). Growth: fruit trees 6 x 160 min,
# bushes 20-minute stages, hops 10 (Farming_tick).
F2_CROPS = [
    (FRUIT, 'apple', 27, 1, 220, 11995, 85, 8, 6, 160, 5283, 'cooking_apple', 5986, 9, 5480, 5488, 5496),
    (FRUIT, 'banana', 33, 1, 280, 17505, 105, 35, 6, 160, 5284, 'banana', 5386, 4, 5481, 5489, 5497),
    (FRUIT, 'orange', 39, 1, 355, 24702, 137, 72, 6, 160, 5285, 'orange', 5406, 3, 5482, 5490, 5498),
    (FRUIT, 'curry', 42, 1, 400, 29069, 150, 99, 6, 160, 5286, 5970, 5416, 5, 5483, 5491, 5499),
    (FRUIT, 'pineapple', 51, 1, 570, 46057, 215, 136, 6, 160, 5287, 'pineapple', 5982, 10, 5484, 5492, 5500),
    (FRUIT, 'papaya', 57, 1, 720, 61464, 270, 163, 6, 160, 5288, 5972, 'pineapple', 10, 5485, 5493, 5501),
    (FRUIT, 'palm', 68, 1, 1105, 101501, 415, 200, 6, 160, 5289, 5974, 5972, 15, 5486, 5494, 5502),
    (BUSH, 'redberry', 10, 1, 115, 640, 45, 5, 5, 20, 5101, 'redberries', 5478, 4, None, None, None),
    (BUSH, 'cadavaberry', 22, 1, 180, 1025, 70, 15, 6, 20, 5102, 'cadavaberries', 5968, 3, None, None, None),
    (BUSH, 'dwellberry', 36, 1, 315, 1775, 120, 26, 7, 20, 5103, 'dwellberries', 5406, 3, None, None, None),
    (BUSH, 'jangerberry', 48, 1, 505, 2845, 190, 38, 8, 20, 5104, 'jangerberries', 5982, 6, None, None, None),
    (BUSH, 'whiteberry', 59, 1, 780, 4375, 290, 51, 8, 20, 5105, 'white_berries', None, 0, None, None, None),
    (BUSH, 'poison ivy', 70, 1, 1200, 6750, 450, 197, 8, 20, 5106, 6018, None, 0, None, None, None),
    (HOPS, 'barley', 3, 4, 85, 0, 95, 49, 4, 10, 5305, 6006, 6032, 3, None, None, None),
    (HOPS, 'hammerstone', 4, 4, 90, 0, 100, 4, 4, 10, 5307, 5994, 6010, 1, None, None, None),
    (HOPS, 'asgarnian', 8, 4, 109, 0, 120, 11, 5, 10, 5308, 5996, 5458, 1, None, None, None),
    (HOPS, 'jute', 13, 3, 130, 0, 145, 56, 5, 10, 5306, 5931, 6008, 6, None, None, None),
    (HOPS, 'yanillian', 16, 4, 145, 0, 160, 19, 6, 10, 5309, 5998, 5968, 1, None, None, None),
    (HOPS, 'krandorian', 21, 4, 175, 0, 195, 28, 7, 10, 5310, 6000, 5478, 3, None, None, None),
    (HOPS, 'wildblood', 28, 4, 230, 0, 260, 38, 8, 10, 5311, 6002, 6012, 1, None, None, None),
]


def f2_gen(hdr):
    locs = pack('loc')
    nm = lambda x: x if isinstance(x, str) else later_name('obj', x)
    enum = [hdr]
    for k in (FRUIT, BUSH, HOPS):
        kids = children(next(p[3] for p in F2_PATCHES if p[1] == k))
        enum.append(f'[farming_children_{KIND_NAME[k]}]\ninputtype=int\noutputtype=loc\ndefault=null')
        enum += [f'val={v},{kids[v]}' for v in sorted(kids) if kids[v]]
        enum += ['', f'[farming_child_ids_{KIND_NAME[k]}]\ninputtype=int\noutputtype=int\ndefault=-1']
        enum += [f'val={v},{locs[kids[v]]}' for v in sorted(kids) if kids[v]]
        enum.append('')
    open(os.path.join(OUT, 'farming_f2_gen.enum'), 'w').write('\n'.join(enum))
    rows = [hdr]
    for (pid, k, site, base, sq, gar) in F2_PATCHES:
        bn = later_name('loc', base)
        ts = tiles(bn, sq)
        if not ts:
            sys.exit(f'F2 patch {pid} ({site}): no {bn} in maps/m{sq[0]}_{sq[1]}.jm2')
        rows.append(f'[farming_f2_patch_{pid}]\ntable=farming_f2_patch\ndata=patch,{pid}\ndata=kind,{k}\ndata=base,{bn}')
        rows += [f'data=tile,{lv}_{mx}_{mz}_{x}_{z}' for (lv, mx, mz, x, z) in ts]
        rows.append(f'data=site,{site}\ndata=gardener,{later_name("npc", gar)}\n')
    for idx, c in enumerate(F2_CROPS, 1):
        (k, name, lvl, seeds, pxp, cxp, hxp, base, ticks, cyc, seed, prod, pay, payn, sdl, wsdl, sap) = c
        rows.append(f'[farming_f2_crop_{idx}]\ntable=farming_f2_crop\ndata=crop,{idx}\ndata=kind,{k}\ndata=name,{name}')
        rows.append(f'data=level,{lvl}\ndata=seeds,{seeds}\ndata=plantxp,{pxp}\ndata=checkxp,{cxp}\ndata=harvestxp,{hxp}')
        rows.append(f'data=base,{base}\ndata=ticks,{ticks}\ndata=cycle,{cyc}\ndata=seed,{nm(seed)}\ndata=product,{nm(prod)}')
        if pay is not None:
            rows.append(f'data=payment,{nm(pay)},{payn}')
        if sap:
            rows.append(f'data=seedling,{nm(sdl)}\ndata=watered,{nm(wsdl)}\ndata=sapling,{nm(sap)}')
            rows.append(f'data=seedling_n,{nm(sdl)}\ndata=watered_n,{nm(wsdl)}\ndata=sapling_n,{nm(sap)}')
        rows.append('')
    open(os.path.join(OUT, 'farming_f2_gen.dbrow'), 'w').write('\n'.join(rows))
    varps = [hdr] + [f'[farming_f2_{p[0]}]\nscope=perm\nprotect=no\n' for p in F2_PATCHES]
    open(os.path.join(OUT, 'farming_f2_gen.varp'), 'w').write('\n'.join(varps))
    rs = [hdr, '[proc,farming_f2_get](int $patch)(int)\nswitch_int ($patch) {']
    rs += [f'    case {p[0]} : return(%farming_f2_{p[0]});' for p in F2_PATCHES]
    rs += ['}\nreturn(0);\n', '[proc,farming_f2_set](int $patch, int $s)\nswitch_int ($patch) {']
    rs += [f'    case {p[0]} : %farming_f2_{p[0]} = $s;' for p in F2_PATCHES]
    rs.append('}\n')
    open(os.path.join(OUT_RS, 'farming_f2_gen.rs2'), 'w').write('\n'.join(rs))


def trees_gen(hdr):
    locs = pack('loc')
    kids = children(TREE_PATCHES[0][2])
    enum = [hdr, '[farming_children_tree]\ninputtype=int\noutputtype=loc\ndefault=null']
    enum += [f'val={v},{kids[v]}' for v in sorted(kids) if kids[v]]
    enum += ['', '[farming_child_ids_tree]\ninputtype=int\noutputtype=int\ndefault=-1']
    enum += [f'val={v},{locs[kids[v]]}' for v in sorted(kids) if kids[v]]
    enum.append('')
    open(os.path.join(OUT, 'farming_tree_gen.enum'), 'w').write('\n'.join(enum))
    rows = [hdr]
    for (pid, site, base, sq, gar) in TREE_PATCHES:
        bn = later_name('loc', base)
        ts = tiles(bn, sq)
        if len(ts) != 1:
            sys.exit(f'tree patch {pid} ({site}): want one {bn} in maps/m{sq[0]}_{sq[1]}.jm2, found {ts}')
        (lv, mx, mz, x, z) = ts[0]
        rows.append(f'[farming_tree_patch_{pid}]\ntable=farming_tree_patch\ndata=patch,{pid}\ndata=base,{bn}\ndata=tile,{lv}_{mx}_{mz}_{x}_{z}')
        rows.append(f'data=site,{site}\ndata=gardener,{later_name("npc", gar)}\n')
    for idx, t in enumerate(TREES, 1):
        (name, lvl, pxp, cxp, base, ticks, seed, sdl, wsdl, sap, roots, wc, pay, payn) = t
        n = lambda i: later_name('obj', i)
        rows.append(f'[farming_tree_{name}]\ntable=farming_tree_crop\ndata=crop,{idx}\ndata=name,{name}\ndata=level,{lvl}')
        rows.append(f'data=plantxp,{pxp}\ndata=checkxp,{cxp}\ndata=base,{base}\ndata=ticks,{ticks}')
        rows.append(f'data=seed,{n(seed)}\ndata=seedling,{n(sdl)}\ndata=watered,{n(wsdl)}\ndata=sapling,{n(sap)}\ndata=roots,{n(roots)}')
        rows.append(f'data=seedling_n,{n(sdl)}\ndata=watered_n,{n(wsdl)}\ndata=sapling_n,{n(sap)}')
        rows.append(f'data=wc,{wc}\ndata=payment,{n(pay)},{payn}\n')
    open(os.path.join(OUT, 'farming_tree_gen.dbrow'), 'w').write('\n'.join(rows))


# growth cycle in minutes per patch type (Farming_tick): allotments 10, flowers 5, herbs 20
CYCLE = {ALLOT: 10, FLOWER: 5, HERB: 20}
GARDENER = {'falador': 2323, 'catherby': 2324, 'ardougne': 2325}
WATER = ('sink', 'sink2', 'fountain', 'goldfountain')   # category=watersource (general_use/configs/water_sources.loc)


def spawns(square, npc_id):
    mx, mz = square
    out, sec = [], None
    for line in open(os.path.join(CONTENT, f'maps/m{mx}_{mz}.jm2')):
        line = line.rstrip('\n')
        if line.startswith('===='):
            sec = line
            continue
        if sec == '==== NPC ====' and line:
            a, b = line.split(':', 1)
            lv, x, z = map(int, a.split())
            if int(b) == npc_id:
                out.append((mx * 64 + x, mz * 64 + z))
    return out


def all_locs(ids):
    """every level-0 placement of these loc ids: (id, x, z)"""
    out = []
    for f in os.listdir(os.path.join(CONTENT, 'maps')):
        m = re.match(r'm(\d+)_(\d+)\.jm2$', f)
        if not m:
            continue
        mx, mz, sec = int(m[1]), int(m[2]), None
        for line in open(os.path.join(CONTENT, 'maps', f)):
            line = line.rstrip('\n')
            if line.startswith('===='):
                sec = line
                continue
            if sec == '==== LOC ====' and line:
                a, b = line.split(':', 1)
                lv, x, z = map(int, a.split())
                lid = int(b.split()[0])
                if lv == 0 and lid in ids:
                    out.append((lid, mx * 64 + x, mz * 64 + z))
    return out


def bots_json():
    objs, locs, npcs, coms = pack('obj'), pack('loc'), pack('npc'), pack('interface')
    o = lambda later: objs[later_name('obj', later)]
    cname = lambda c: c[0]
    # what each child shows, by evaluating farming_value's encoding (farming_patch.rs2) over every state
    kids_by_type = {t: children(next(p[4] for p in PATCHES if p[3] == t)) for t in (ALLOT, FLOWER, HERB, BIN)}
    shows = {}

    def put(t, value, kind, stage=None, crop=None):
        child = kids_by_type[t].get(value)
        if not child:
            return
        e = shows.setdefault(locs[child], {'type': TYPE_NAME[t], 'kind': kind, 'stage': stage, 'crops': []})
        if (e['kind'], e['stage']) != (kind, stage):
            sys.exit(f'child {child} shows two states: {e} and {kind} {stage}')
        if crop and crop not in e['crops']:
            e['crops'].append(crop)
    for t in (ALLOT, FLOWER, HERB):
        for w in range(4):
            put(t, w, 'weeds' if w < 3 else 'empty', stage=w)
        for c in CROPS:
            if c[1] != t:
                continue
            base, ticks = c[7], c[8]
            for st in range(ticks + 1):
                put(t, base + st, 'grown' if st == ticks else 'growing', st, cname(c))
                if st < ticks and t != HERB:
                    put(t, base + st + 64, 'watered', st, cname(c))
                if 0 < st < ticks:
                    put(t, base + st + (123 if t == HERB else 128), 'diseased', st, cname(c))
                    put(t, base + st + (165 if t == HERB else 192), 'dead', st, cname(c))
    sites = {}
    water_ids = {locs[n]: n for n in WATER if n in locs}
    water = all_locs(set(water_ids))
    for (pid, site, label, t, base, sq) in PATCHES:
        s = sites.setdefault(site, {'patches': []})
        if t == BIN:
            s['bin'] = {'patch': pid, 'base': locs[later_name('loc', base)], 'tiles': [[x + mx * 64, z + mz * 64] for (_, mx, mz, x, z) in tiles(later_name('loc', base), sq)]}
            continue
        s['patches'].append({'patch': pid, 'type': TYPE_NAME[t], 'label': label, 'base': locs[later_name('loc', base)],
                             'tiles': [[x + mx * 64, z + mz * 64] for (_, mx, mz, x, z) in tiles(later_name('loc', base), sq)]})
        if 'leprechaun' not in s:
            lep = spawns(sq, npcs[later_name('npc', 3021)])
            gar = spawns(sq, npcs[later_name('npc', GARDENER[site])])
            s['leprechaun'] = list(lep[0])
            s['gardener'] = {'npc': npcs[later_name('npc', GARDENER[site])], 'at': list(gar[0])}
            lx, lz = lep[0]
            near = sorted(water, key=lambda w: max(abs(w[1] - lx), abs(w[2] - lz)))[:3]
            s['water'] = [list(w) for w in near]
    mf = npcs[later_name('npc', 2234)]
    mfs = []
    for f in os.listdir(os.path.join(CONTENT, 'maps')):
        m = re.match(r'm(\d+)_(\d+)\.jm2$', f)
        if m:
            mfs += [list(p) for p in spawns((int(m[1]), int(m[2])), mf)]
    crops = []
    for c in CROPS:
        (name, t, seed, prod, lvl, pxp, hxp, base, ticks, seeds, *_r) = c
        prod_n = prod if isinstance(prod, str) else later_name('obj', prod)
        crops.append({'name': name, 'type': TYPE_NAME[t], 'seed': o(seed), 'product': objs[prod_n],
                      'note': objs.get(f'cert_{prod_n}'), 'level': lvl, 'ticks': ticks, 'cycle': CYCLE[t], 'seeds': seeds})
    # trees: the same encoding over farming_tree.rs2's values (weeds 0-3, base+stage growing, base+ticks grown,
    # +1 checked (choppable), +2 stump, +64 diseased, +128 dead)
    tkids = children(TREE_PATCHES[0][2])
    tshows = {}
    def tput(value, kind, stage=None, crop=None):
        child = tkids.get(value)
        if not child:
            return
        e = tshows.setdefault(locs[child], {'type': 'tree', 'kind': kind, 'stage': stage, 'crops': []})
        if (e['kind'], e['stage']) != (kind, stage) and value < 64:
            sys.exit(f'tree child {child} shows two states: {e} and {kind} {stage}')
        if crop and crop not in e['crops']:
            e['crops'].append(crop)
    for w in range(4):
        tput(w, 'weeds' if w < 3 else 'empty', stage=w)
    for t in TREES:
        (name, _l, _p, _c, base, ticks, *_r) = t
        for st in range(ticks + 1):
            tput(base + st, 'grown' if st == ticks else 'growing', st, name)
            if 0 < st < ticks:
                tput(base + st + 64, 'diseased', st, name)
                tput(base + st + 128, 'dead', st, name)
        tput(base + ticks + 1, 'checked', ticks, name)
        tput(base + ticks + 2, 'stump', ticks, name)
    for k, v in tshows.items():
        shows[k] = v
    # F2: fruit trees, bushes, hops, by farming_f2.rs2's farming_f2_value
    for kind in (FRUIT, BUSH, HOPS):
        kk = children(next(p[3] for p in F2_PATCHES if p[1] == kind))
        fs = {}
        def fput(value, what, stage=None, crop=None):
            child = kk.get(value)
            if not child:
                return
            e = fs.setdefault(locs[child], {'type': KIND_NAME[kind], 'kind': what, 'stage': stage, 'crops': []})
            if crop and crop not in e['crops']:
                e['crops'].append(crop)
        for w in range(4):
            fput(w, 'weeds' if w < 3 else 'empty', stage=w)
        for ci, c in enumerate(F2_CROPS):
            (k, name, _l, _s, _p, _c, _h, base, ticks, *_r) = c
            if k != kind:
                continue
            for st in range(ticks):
                fput(base + st, 'growing', st, name)
                if 0 < st:
                    if kind == FRUIT:
                        fput(base + 12 + st, 'diseased', st, name); fput(base + 18 + st, 'dead', st, name)
                    else:
                        fput(base + st + (128 if kind == HOPS else 64), 'diseased', st, name)
                        fput(base + st + (192 if kind == HOPS else 128), 'dead', st, name)
                if kind == HOPS:
                    fput(base + st + 64, 'watered', st, name)
            if kind == FRUIT:
                fput(base + 26, 'check', ticks, name); fput(base + 25, 'stump', ticks, name)
                for f in range(7):
                    fput(base + ticks + f, 'fruit', f, name)
            elif kind == BUSH:
                bi = [x[1] for x in F2_CROPS if x[0] == BUSH].index(name)
                fput(250 + bi, 'check', ticks, name)
                for f in range(5):
                    fput(base + ticks + f, 'fruit', f, name)
            else:
                fput(base + ticks, 'grown', ticks, name)
        for k2, v in fs.items():
            shows.setdefault(k2, v)
    tree_sites = {}
    for (pid, site, base, sq, gar) in TREE_PATCHES:
        (_lv, mx, mz, x, z) = tiles(later_name('loc', base), sq)[0]
        gs = spawns(sq, npcs[later_name('npc', gar)])
        tree_sites[site] = {'patch': pid, 'base': locs[later_name('loc', base)], 'tile': [mx * 64 + x, mz * 64 + z],
                            'gardener': {'npc': npcs[later_name('npc', gar)], 'at': list(gs[0]) if gs else None}}
    trees = [{'name': t[0], 'level': t[1], 'ticks': t[5], 'cycle': 40, 'seed': o(t[6]), 'seedling': o(t[7]), 'watered': o(t[8]),
              'sapling': o(t[9]), 'roots': o(t[10]), 'payment': [o(t[12]), t[13]]} for t in TREES]
    out = {
        '_': 'GENERATED by bots/tools/gen-farming.py from the content checkout; our ids (rerun after rebase-ids)',
        'tree_sites': tree_sites, 'trees': trees,
        # fruit trees grow from saplings the same way (the bot's sapling step and nest seeds)
        'fruit_trees': [{'name': c[1], 'level': c[2], 'ticks': c[8], 'cycle': c[9], 'seed': o(c[10]), 'seedling': o(c[14]), 'watered': o(c[15]),
                         'sapling': o(c[16]), 'roots': 0, 'payment': [0, 0]} for c in F2_CROPS if c[0] == FRUIT],
        'nests': [o(i) for i in (5070, 5071, 5072, 5073, 5074)], 'empty_nest': o(5075), 'trowel': o(5325),
        'f2_sites': {site: {'patch': pid, 'kind': KIND_NAME[k], 'base': locs[later_name('loc', base)],
                            'tiles': [[mx * 64 + x, mz * 64 + z] for (_lv, mx, mz, x, z) in tiles(later_name('loc', base), sq)],
                            'gardener': {'npc': npcs[later_name('npc', gar)], 'at': list((spawns(sq, npcs[later_name('npc', gar)]) or [(0, 0)])[0])}}
                     for (pid, k, site, base, sq, gar) in F2_PATCHES}, 'pot': o(5350), 'pot_filled': o(5354),
        'children': {str(k): v for k, v in sorted(shows.items())},
        'sites': sites, 'crops': crops, 'master_farmers': sorted(mfs),
        'npcs': {'leprechaun': npcs[later_name('npc', 3021)], 'master_farmer': mf, 'sarah': npcs[later_name('npc', 2304)]},
        'sarah_at': [list(p) for p in spawns((47, 51), npcs[later_name('npc', 2304)])][0],
        'objs': {'rake': o(5341), 'dibber': o(5343), 'spade': objs['spade'], 'secateurs': o(5329), 'trowel': o(5325),
                 'cans': [o(5331)] + [o(i) for i in range(5333, 5341)], 'compost': o(6032), 'supercompost': o(6034),
                 'cure': o(6036), 'bucket': objs['bucket_empty'], 'weeds': o(6055), 'vial': objs['vial_empty']},
        'coms': {'store': coms['farming_tools'], 'store_grid': coms['farming_tools:tools'], 'store_side': coms['farming_tools_side:inv']},
        # the store grid's slots (farming_leprechaun.rs2 farming_lep_grid_slot)
        'store_grid': ['rake', 'dibber', 'spade', 'secateurs', 'can', 'trowel', 'bucket', 'compost', 'supercompost'],
    }
    json.dump(out, open(BOTS_JSON, 'w'), indent=1)


if __name__ == '__main__':
    main()
