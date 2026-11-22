"""The one content loader (docs/toolkit/02-knowledge.md): every generator that reads server/content imports this,
instead of parsing it again. gen-guides.py, gen-fleet-sites.py and gen-items.py use it.

    from content import Content, find_content
    c = Content(find_content())
    c.defs['npc']['bob']['param']       # every config def by extension and name: {key: [values]}
    c.ids['loc'][1276]                  # pack ids → names (loc, npc, obj); c.id_of('obj', 'knife') the reverse
    c.spawns['LOC'|'NPC'|'OBJ'][name]   # [(level, x, z)], OBJ entries [(level, x, z, count)]
"""
import collections, math, os, re, subprocess, sys

def find_content():
    here = os.path.dirname(os.path.abspath(__file__))
    for root in (os.path.join(here, '../..'),):
        p = os.path.join(root, 'server/content')
        if os.path.isdir(p): return os.path.normpath(p)
    # in a git worktree server/ isn't checked out: use the main checkout
    common = subprocess.run(['git', '-C', here, 'rev-parse', '--git-common-dir'], capture_output=True, text=True).stdout.strip()
    p = os.path.join(os.path.dirname(os.path.abspath(os.path.join(here, common))), 'server/content')
    if os.path.isdir(p): return os.path.normpath(p)
    sys.exit('server/content not found; pass --content')

class Content:
    def __init__(self, root):
        self.root = root; self.scripts = os.path.join(root, 'scripts')
        self.defs = collections.defaultdict(dict)        # ext -> name -> {key: [values]}
        self.def_file = {}                                # (ext, name) -> path
        self.const = {}                                   # ^name -> value
        self.files = []
        for dp, _, fns in os.walk(self.scripts):
            for fn in fns: self.files.append(os.path.join(dp, fn))
        # _unpack holds the original dump; real dirs override it
        for path in sorted(self.files, key=lambda p: ('/_unpack/' not in p, p)):
            ext = path.rsplit('.', 1)[-1]
            if ext == 'constant':
                for line in open(path, errors='replace'):
                    m = re.match(r'\^(\w+)\s*=\s*(.+?)\s*$', line)
                    if m: self.const[m[1]] = m[2]
            elif ext in ('obj', 'npc', 'loc', 'dbrow', 'dbtable', 'varp', 'inv'):
                cur = None
                for line in open(path, errors='replace'):
                    line = line.rstrip('\n')
                    m = re.match(r'^\[([^\]]+)\]', line)
                    if m:
                        cur = self.defs[ext][m[1]] = collections.defaultdict(list); self.def_file[(ext, m[1])] = path; continue
                    if cur is not None and '=' in line and not line.startswith('//'):
                        k, v = line.split('=', 1); cur[k].append(v)
        self.ids = {}
        for kind in ('loc', 'npc', 'obj'):
            d = {}
            for line in open(os.path.join(root, 'pack', f'{kind}.pack')):
                if '=' in line:
                    i, n = line.strip().split('=', 1); d[int(i)] = n
            self.ids[kind] = d
        self.labels = []
        for line in open(os.path.join(root, 'maps/labels.txt')):
            parts = line.strip().lstrip('=').split(',')
            if len(parts) >= 3: self.labels.append((parts[0].replace('/', ' '), int(parts[1]), int(parts[2])))
        self.spawns = {'LOC': collections.defaultdict(list), 'NPC': collections.defaultdict(list), 'OBJ': collections.defaultdict(list)}
        mroot = os.path.join(root, 'maps')
        for fn in os.listdir(mroot):
            m = re.match(r'm(\d+)_(\d+)\.jm2$', fn)
            if not m: continue
            bx, bz = int(m[1]) * 64, int(m[2]) * 64; sec = None
            for line in open(os.path.join(mroot, fn)):
                if line.startswith('===='): sec = line.strip('= \n'); continue
                if sec not in self.spawns or ':' not in line: continue
                a, b = line.split(':', 1)
                lvl, lx, lz = map(int, a.split())
                f = b.split()
                name = self.ids[sec.lower()].get(int(f[0]))
                if not name: continue
                # OBJ lines carry a count: "0 5 27: 882 1"
                self.spawns[sec][name].append((lvl, bx + lx, bz + lz) + ((int(f[1]) if len(f) > 1 else 1,) if sec == 'OBJ' else ()))
        f2p = set()
        for line in open(os.path.join(mroot, 'free2play.csv')):
            p = line.strip().split('_')
            if len(p) == 5 and p[0].isdigit(): f2p.add((int(p[1]), int(p[2])))
        self.f2p_squares = f2p

    def text(self, path): return open(path, errors='replace').read()
    def under(self, d): return [p for p in self.files if p.startswith(d + os.sep)]

    def name(self, ext, n):
        d = self.defs[ext].get(n)
        return d['name'][0] if d and d.get('name') else None

    def place(self, x, z):
        best = min(self.labels, key=lambda l: (l[1] - x) ** 2 + (l[2] - z) ** 2)
        dist = int(math.hypot(best[1] - x, best[2] - z))
        return best[0] if dist < 40 else f'{dist} tiles from {best[0]}'

    def is_f2p(self, x, z): return (x // 64, z // 64) in self.f2p_squares

    def where(self, kind, name, top=4):
        """'N spawns: Place (x,z) xK; ...' grouped by nearest label."""
        pts = self.spawns[kind].get(name, [])
        if not pts: return '', 0
        groups = collections.OrderedDict()
        for lvl, x, z in pts:
            # dungeons / upper floors keep the surface label but say so
            sx, sz = x, z - 6400 if z >= 6400 else z
            key = self.place(sx, sz) + (' (underground)' if z >= 6400 else '') + (f' (floor {lvl})' if lvl else '')
            groups.setdefault(key, []).append((x, z, lvl))
        parts = []
        for key, g in sorted(groups.items(), key=lambda kv: -len(kv[1]))[:top]:
            x, z, lvl = g[0]
            parts.append(f'{key} ({x},{z}) ×{len(g)}')
        more = len(groups) - top
        return '; '.join(parts) + (f'; +{more} more places' if more > 0 else ''), len(pts)

    def id_of(self, kind, name):
        """pack id of a config name (None if unknown)"""
        if not hasattr(self, '_rev'): self._rev = {k: {n: i for i, n in d.items()} for k, d in self.ids.items()}
        return self._rev[kind].get(name)
