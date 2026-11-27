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

  bots/tools/gen-farming.py /home/mvb/rsarmy/wt/content-farming
"""
import json
import os
import re
import sys

CONTENT = sys.argv[1] if len(sys.argv) > 1 else '/home/mvb/rsarmy/wt/content-farming'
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
    print(f'wrote {OUT}: {len(PATCHES)} patches, {len(CROPS)} crops')


if __name__ == '__main__':
    main()
