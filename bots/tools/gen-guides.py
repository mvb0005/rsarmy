#!/usr/bin/env python3
"""Generate docs/guides/{skills,quests}/*.md from the LostCity content source (rev 274).

Everything in the generated files comes from code: configs (.obj/.npc/.loc/.dbrow/.dbtable/.constant), map spawns
(maps/*.jm2), quest journals ([if_button,questlist:*]), level checks and stat_advance calls. Re-run after any content
change or upstream sync; never hand-edit the output. Hand-verified notes belong in the curriculum docs
(docs/CURRICULUM.md) or a separate `docs/guides/notes/` file.

Usage: gen-guides.py [--content PATH] [--out docs/guides]
"""
import json, argparse, collections, math, os, re, subprocess, sys

# ---------------------------------------------------------------- content loading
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
        self.spawns = {'LOC': collections.defaultdict(list), 'NPC': collections.defaultdict(list)}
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
                name = self.ids[sec.lower()].get(int(b.split()[0]))
                if name: self.spawns[sec][name].append((lvl, bx + lx, bz + lz))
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

def clean_text(s):
    s = re.sub(r'@\w{3}@', '', s).replace('\\\\n', ' ').replace('\\n', ' ')
    return s

STRING = re.compile(r'"((?:[^"\\]|\\.)*)"')

def blocks(text):
    """Split a .rs2 file into (header, body) trigger blocks."""
    out = []; cur = None; buf = []
    for line in text.split('\n'):
        m = re.match(r'^\[([^\]]+)\]', line)
        if m:
            if cur: out.append((cur, '\n'.join(buf)))
            cur, buf = m[1], [line[m.end():]]
        else: buf.append(line)
    if cur: out.append((cur, '\n'.join(buf)))
    return out

def xp(arg):
    arg = arg.strip()
    if re.fullmatch(r'\d+', arg): return f'{int(arg) / 10:g}'
    return f'`{arg}` /10'

def resolve(c, expr):
    return re.sub(r'\^(\w+)', lambda m: f'^{m[1]}' + (f' [{c.const[m[1]]}]' if m[1] in c.const else ''), expr)

def md_escape(s): return s.replace('|', '\\|')

# ---------------------------------------------------------------- shared scans
SKILLS = ['attack', 'defence', 'strength', 'hitpoints', 'ranged', 'prayer', 'magic', 'cooking', 'woodcutting', 'fletching',
          'fishing', 'firemaking', 'crafting', 'smithing', 'mining', 'herblore', 'agility', 'thieving', 'runecraft']

def level_checks(c, files, skill=None):
    """stat()/stat_base() comparisons against a literal: the code's level gates."""
    out = []
    pat = re.compile(r'stat(?:_base)?\((\w+)\)\s*(<|>=|>|<=)\s*(\d+)')
    for path in files:
        if not path.endswith('.rs2'): continue
        for hdr, body in blocks(c.text(path)):
            for m in pat.finditer(body):
                if skill and m[1] != skill: continue
                out.append((m[1], m[2], int(m[3]), hdr, os.path.relpath(path, c.scripts)))
    return out

_XP_PROCS = None
def xp_procs(c):
    """procs that pass one of their int params straight to stat_advance: name -> (skill, param index)"""
    global _XP_PROCS
    if _XP_PROCS is None:
        _XP_PROCS = {}
        for path in c.files:
            if not path.endswith('.rs2'): continue
            for hdr, body in blocks(c.text(path)):
                m = re.match(r'proc,(\w+)', hdr)
                if not m: continue
                params = re.match(r'\(([^)]*)\)', body.lstrip())
                names = [p.split()[-1] for p in params[1].split(',')] if params and params[1].strip() else []
                for a in re.finditer(r'stat_advance\((\w+),\s*(\$\w+)\)', body):
                    if a[2] in names: _XP_PROCS[m[1]] = (a[1], names.index(a[2]))
    return _XP_PROCS

def xp_calls(c, files, skill=None):
    """stat_advance calls, plus calls of procs that forward a literal xp argument to stat_advance"""
    out = []
    pat = re.compile(r'stat_advance\((\w+),\s*([^)]+)\)')
    procs = xp_procs(c)
    call = re.compile(r'~(\w+)\(([^()]*(?:\([^()]*\)[^()]*)*)\)')
    for path in files:
        if not path.endswith('.rs2'): continue
        for hdr, body in blocks(c.text(path)):
            for m in pat.finditer(body):
                if skill and m[1] != skill: continue
                out.append((m[1], m[2], hdr, os.path.relpath(path, c.scripts)))
            for m in call.finditer(body):
                if m[1] not in procs: continue
                sk, i = procs[m[1]]
                args = [a.strip() for a in re.split(r',(?![^(]*\))', m[2])]
                if skill and sk != skill or i >= len(args): continue
                out.append((sk, args[i], hdr, os.path.relpath(path, c.scripts)))
    return out

# ---------------------------------------------------------------- quests
def quest_list(c):
    body = c.text(os.path.join(c.scripts, 'general/scripts/quests.rs2'))
    blk = body[body.index('[proc,update_questlist]'):]
    blk = blk[:blk.index('if_settab')]
    out = []
    for m in re.finditer(r'send_quest_progress_colour\(questlist:(\w+),\s*([^,]+),\s*(.+?)\);', blk):
        comp, var, done = m[1], m[2].strip(), m[3].strip()
        if comp in [q[0] for q in out]: continue
        out.append((comp, var, done))
    return out

def quest_dir_for(c, comp):
    for path in c.files:
        if path.endswith('.rs2') and f'[if_button,questlist:{comp}]' in c.text(path):
            parts = path.split(os.sep)
            for i in range(len(parts) - 1, 0, -1):
                if parts[i].startswith('quest_'): return os.sep.join(parts[:i + 1]), path
            return os.path.dirname(path), path
    return None, None

def journal(c, path, comp):
    """Journal text per top-level stage (if/else-if chain or switch_int cases on the progress varp). Nested
    branches (mostly inventory checks that only change strike-through formatting) are flattened."""
    body = dict(blocks(c.text(path)))[f'if_button,questlist:{comp}']
    stages = []  # (condition, [raw text])
    depth = 0; switch_depth = None; switch_var = None
    current = 'always'
    for line in body.split('\n'):
        s = line.strip()
        if s.startswith('//'): continue
        q = s.rfind('"'); cm = s.find('//', q + 1 if q >= 0 else 0)
        if cm >= 0: s = s[:cm].strip()
        if not s: continue
        sw = re.match(r'switch_int\s*\((.*)\)\s*\{', s)
        case = re.match(r'case\s+(.+?)\s*:', s)
        m = re.search(r'(?:else\s+)?if\s*\((.*)\)\s*\{', s)
        is_else = re.match(r'\}?\s*else\s*\{', s)
        if sw and switch_depth is None:
            switch_depth, switch_var = depth, sw[1]; depth += 1
        elif case and switch_depth is not None and depth == switch_depth + 1:
            label = 'otherwise' if case[1] == 'default' else f'{switch_var} = {case[1]}'
            current = resolve(c, label); stages.append((current, []))
        elif m or is_else:
            depth -= s[:s.find('if') if m else s.find('else')].count('}')
            if depth == 0:
                current = resolve(c, m[1] if m else 'otherwise'); stages.append((current, []))
            depth += 1
        else:
            depth += s.count('{') - s.count('}')
            if switch_depth is not None and depth <= switch_depth: switch_depth = None
        if s.startswith('~quest_journal'): continue
        for lit in STRING.findall(s):
            t = clean_text(lit)
            if not t.strip('| '): continue
            if not stages: stages.append((current, []))
            stages[-1][1].append(t)
    title = re.search(r'~quest_journal\("([^"]+)"', body)
    return (title[1] if title else None), stages

def render_lines(lines):
    """Re-join the journal's hard-wrapped rows: a row continues the previous one when that one has no closing
    punctuation and this one starts lowercase."""
    out = []
    for part in '|'.join(lines).split('|'):
        part = part.strip()
        if not part: continue
        if out and not re.search(r'[.!?:]$', out[-1]) and part[0].islower(): out[-1] += ' ' + part
        else: out.append(part)
    return out

def new_lines_by_stage(stages):
    """Journals repeat every earlier step at each stage; keep only the lines a stage adds."""
    seen = set(); out = []
    for cond, lines in stages:
        fresh = []
        for l in render_lines(lines):
            k = re.sub(r'\W+', ' ', l).lower().strip()
            if k in seen: continue
            seen.add(k); fresh.append(l)
        out.append((cond, fresh))
    return out

def norm(s):
    """The quester's journal normal form (bots/crates/swarm/src/quest.rs `norm`): tags off, lowercase, runs of
    anything but letters/digits → one space."""
    return re.sub(r'[^a-z0-9]+', ' ', re.sub(r'@\w{3}@', '', s).lower()).strip()

def journal_frags(line):
    """A journal line as the fragments around its interpolations (`<tostring($n)>`): all must appear, in order."""
    return [f for f in (norm(p) for p in re.split(r'<[^>]*>', line)) if len(f) >= 4]

def pack_ids(content, pack):
    out = {}
    for line in open(os.path.join(content, 'pack', pack + '.pack')):
        k, _, v = line.rstrip('\n').partition('=')
        if k.isdigit(): out[v] = int(k)
    return out

def quest_guide(c, comp, var, done, title_hint, qdir_override=None):
    qdir, jpath = quest_dir_for(c, comp) if not qdir_override else (qdir_override, None)
    files = c.under(qdir) if qdir else []
    jtitle, stages = journal(c, jpath, comp) if jpath else (None, [])
    title = title_hint or jtitle or comp
    slug = os.path.basename(qdir).replace('quest_', '') if qdir else comp
    qp_key = next((k for k in c.const if k.endswith('_questpoints') and (k.startswith(slug) or k.startswith(comp))), None)
    done_c = done.lstrip('^')
    out = [f'# {title}', '',
           f'> Generated from `{os.path.relpath(qdir, c.scripts) if qdir else "?"}` by `bots/tools/gen-guides.py`. Do not hand-edit.', '',
           '| | |', '|---|---|',
           f'| progress varp | `{var}` (complete = `{done}`{" = " + c.const[done_c] if done_c in c.const else ""}) |',
           f'| quest points | {c.const.get(qp_key, "?")} |',
           f'| journal title | {jtitle or "?"} |', '']
    # stage constants
    stage_consts = []
    for p in files:
        if p.endswith('.constant'):
            for line in open(p):
                m = re.match(r'\^(\w+)\s*=\s*(.+?)\s*$', line)
                if m: stage_consts.append((m[1], m[2]))
    # requirements
    reqs = level_checks(c, files)
    other_q = []
    for comp2, var2, done2 in quest_list(c):
        if comp2 == comp or not var2.startswith('%'): continue
        v = var2[1:]
        if any(re.search(r'%' + re.escape(v) + r'\b', c.text(p)) for p in files if p.endswith('.rs2')):
            other_q.append(comp2)
    out += ['## Requirements found in code', '']
    if reqs:
        seen = set()
        for sk, op, n, hdr, f in reqs:
            if (sk, op, n) in seen: continue
            seen.add((sk, op, n)); out.append(f'- `stat({sk}) {op} {n}` in `[{hdr}]` ({f})')
    if other_q: out.append('- reads other quests\' progress: ' + ', '.join(f'[{q}]({q}.md)' for q in other_q) +
                           ' (often a prerequisite; check the journal)')
    if not reqs and not other_q: out.append('- none (no skill checks or other-quest varps referenced)')
    out.append('')
    # journal
    out += ['## Journal by stage', '',
            'What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are '
            'dropped; inventory-dependent variants are merged).', '']
    for cond, lines in new_lines_by_stage(stages):
        out.append(f'**`{md_escape(cond)}`**'); out.append('')
        for l in lines: out.append(f'- {l}')
        if not lines: out.append('- (no new text)')
        out.append('')
    if stage_consts:
        out += ['<details><summary>Stage constants</summary>', '', '| constant | value |', '|---|---|']
        out += [f'| `^{k}` | {v} |' for k, v in stage_consts] + ['', '</details>', '']
    # npcs and locs
    npcs = collections.OrderedDict(); locs = collections.OrderedDict()
    for p in files:
        if not p.endswith('.rs2'): continue
        for hdr, _ in blocks(c.text(p)):
            m = re.match(r'(?:op|ap)npc[u\d],(\w+)', hdr)
            if m and not m[1].startswith('_'): npcs.setdefault(m[1], set()).add(hdr.split(',')[0])
            m = re.match(r'(?:op|ap)loc[u\d],(\w+)', hdr)
            if m and not m[1].startswith('_'): locs.setdefault(m[1], set()).add(hdr.split(',')[0])
    if npcs:
        out += ['## NPCs', '', '| npc | name | level | spawns |', '|---|---|---|---|']
        for n, ops in npcs.items():
            d = c.defs['npc'].get(n, {})
            w, cnt = c.where('NPC', n)
            out.append(f'| `{n}` | {c.name("npc", n) or ""} | {(d.get("vislevel") or [""])[0]} | {w or "not placed in maps (script-spawned)"} |')
        out.append('')
    if locs:
        out += ['## Objects you interact with', '', '| loc | name | where |', '|---|---|---|']
        for n in locs:
            w, cnt = c.where('LOC', n, top=2)
            out.append(f'| `{n}` | {c.name("loc", n) or ""} | {w or "script-spawned or not placed"} |')
        out.append('')
    # items
    taken, checked, given = collections.Counter(), set(), collections.Counter()
    for p in files:
        if not p.endswith('.rs2'): continue
        t = c.text(p)
        for m in re.finditer(r'inv_del\(inv,\s*(\w+),\s*(\w+)', t): taken[m[1]] = max(taken[m[1]], int(m[2]) if m[2].isdigit() else 1)
        for m in re.finditer(r'inv_total\(inv,\s*(\w+)\)', t): checked.add(m[1])
        for m in re.finditer(r'inv_add\(inv,\s*(\w+),\s*(\w+)', t): given[m[1]] += 0
    def oname(o): return c.name('obj', o) or o
    if taken or checked:
        out += ['## Items the quest checks for or takes', '']
        for o in sorted(set(taken) | checked):
            out.append(f'- {oname(o)} (`{o}`)' + (f': taken, up to {taken[o]} at once' if o in taken else ': checked'))
        out.append('')
    # rewards
    rewards = []
    for p in files:
        if not p.endswith('.rs2'): continue
        for hdr, body in blocks(c.text(p)):
            if 'send_quest_complete' in body or (hdr.startswith('queue,') and 'complete' in hdr):
                for m in re.finditer(r'stat_advance\((\w+),\s*([^)]+)\)', body): rewards.append(f'{xp(m[2])} {m[1]} xp')
                for m in re.finditer(r'inv_add\(inv,\s*(\w+),\s*([^)]+)\)', body): rewards.append(f'{m[2].strip()} × {oname(m[1])}')
    out += ['## Rewards (quest-complete block)', '']
    out += [f'- {r}' for r in dict.fromkeys(rewards)] or ['- see journal; rewards are given outside the complete block']
    out.append('')
    other_xp = [x for x in xp_calls(c, files) if not ('complete' in x[2])]
    if other_xp:
        out += ['## Other xp given during the quest', '']
        for sk, amt, hdr, f in other_xp[:30]: out.append(f'- {xp(amt)} {sk} in `[{hdr}]`')
        out.append('')
    # the start npc: a placed quest npc named in the first journal stage, else the first placed one
    first_text = ' '.join(stages[0][1]) if stages else ''
    placed = [n for n in npcs if c.spawns['NPC'].get(n)]
    named = [n for n in placed if c.name('npc', n) and re.search(r'\b' + re.escape(clean_text(c.name('npc', n))) + r'\b', first_text)]
    start_npc = (named or placed or [None])[0]
    pts = c.spawns['NPC'].get(start_npc, []) if start_npc else []
    meta = dict(slug=slug, comp=comp, title=title, qp=c.const.get(qp_key, '?'),
                reqs=sorted({f'{sk} {n}' for sk, op, n, _, _ in reqs if op in ('<', '>=')}),
                prereqs=other_q, rewards=[r for r in dict.fromkeys(rewards) if 'xp' in r],
                start=(c.place(pts[0][1], pts[0][2]) if pts else '?'),
                how=(' '.join(new_lines_by_stage(stages)[0][1])[:220] if stages else ''),
                f2p=(c.is_f2p(pts[0][1], pts[0][2]) if pts else None),
                var=var, done=done, journal=[{'cond': cond, 'frags': [journal_frags(l) for l in lines]}
                                             for cond, lines in new_lines_by_stage(stages)],
                npcs={n: [list(p) for p in c.spawns['NPC'].get(n, [])[:4]] for n in npcs})
    return slug, '\n'.join(out) + '\n', meta

# ---------------------------------------------------------------- skills
def dbtables(c, files):
    tables = collections.OrderedDict()
    for p in files:
        if not p.endswith('.dbrow'): continue
        cur = None; row = None
        for line in open(p, errors='replace'):
            line = line.strip()
            m = re.match(r'^\[([^\]]+)\]', line)
            if m: row = {'_row': m[1]}; continue
            if row is None: continue
            if line.startswith('table='):
                tables.setdefault(line[6:], []).append(row)
            elif line.startswith('data='):
                k, v = line[5:].split(',', 1) if ',' in line[5:] else (line[5:], '')
                row.setdefault(k, []).append(v)
    return tables

def display(c, v):
    out = []
    for tok in v.split(','):
        n = c.name('obj', tok) or c.name('loc', tok) or c.name('npc', tok)
        out.append(n if n and n != 'null' else tok)
    return ','.join(out)

def render_table(c, tname, rows):
    cols = []
    for r in rows:
        for k in r:
            if k != '_row' and k not in cols: cols.append(k)
    lines = [f'### `{tname}` ({len(rows)} rows)', '', '| row | ' + ' | '.join(cols) + ' |', '|---|' + '---|' * len(cols)]
    for r in rows:
        cells = []
        for k in cols:
            vals = [display(c, v) for v in r.get(k, [])]
            # *_exp / exp columns are in tenths
            if re.search(r'(exp|xp|experience|xpperbar)$', k): vals = [xp(v) if re.fullmatch(r'\d+', v) else v for v in vals]
            s = '; '.join(dict.fromkeys(vals))
            cells.append(md_escape(s[:120] + ('…' if len(s) > 120 else '')))
        lines.append(f'| `{r["_row"]}` | ' + ' | '.join(cells) + ' |')
    return lines + ['']

SKILL_STAT = {'combat': None, 'runecraft': 'runecraft'}

def skill_guide(c, d):
    sk = os.path.basename(d).replace('skill_', '')
    stat = SKILL_STAT.get(sk, sk)
    files = c.under(d)
    out = [f'# {sk.capitalize()}', '', f'> Generated from `{os.path.relpath(d, c.scripts)}` by `bots/tools/gen-guides.py`. Do not hand-edit. '
           'Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.', '']
    tables = dbtables(c, files)
    for p in files:
        if not p.endswith('.struct'): continue
        rows = []; row = None
        for line in open(p, errors='replace'):
            line = line.strip()
            m = re.match(r'^\[([^\]]+)\]', line)
            if m: row = {'_row': m[1]}; rows.append(row); continue
            if row is not None and line.startswith('param=') and ',' in line:
                k, v = line[6:].split(',', 1)
                if k.endswith('_message') or k.endswith('_text'): continue
                row.setdefault(k, []).append(v)
        rows = [r for r in rows if len(r) > 1]
        if rows:
            # drop the shared prefix of the param names (brew_potion_level -> level)
            keys = {k for r in rows for k in r if k != '_row'}
            pre = os.path.commonprefix(sorted(keys)) if len(keys) > 1 else ''
            pre = pre[:pre.rfind('_') + 1] if '_' in pre else ''
            rows = [{('_row' if k == '_row' else k[len(pre):]): v for k, v in r.items()} for r in rows]
            tables[os.path.basename(p)] = rows
    if tables:
        out += ['## Data tables', '']
        for t, rows in tables.items(): out += render_table(c, t, rows)
    # level gates
    gates = level_checks(c, files, stat) if stat else level_checks(c, files)
    if gates:
        out += ['## Level gates in scripts', '', '| check | trigger | file |', '|---|---|---|']
        seen = set()
        for s, op, n, hdr, f in sorted(gates, key=lambda g: g[2]):
            if (s, n, hdr) in seen: continue
            seen.add((s, n, hdr)); out.append(f'| `stat({s}) {op} {n}` | `[{hdr}]` | {f} |')
        out.append('')
    calls = xp_calls(c, files, stat) if stat else xp_calls(c, files)
    lit = [x for x in calls if re.fullmatch(r'\d+', x[1].strip())]
    if lit:
        out += ['## Fixed xp awards in this skill\'s scripts', '', '| xp | skill | trigger |', '|---|---|---|']
        for s, amt, hdr, f in lit[:80]: out.append(f'| {xp(amt)} | {s} | `[{hdr}]` ({f}) |')
        out.append('')
    # locations
    locs = [n for p in files if p.endswith('.loc') for n, _ in [(k, None) for k in c.defs['loc'] if c.def_file[('loc', k)] == p]]
    placed = [(n, *c.where('LOC', n, top=4)) for n in locs]
    placed = [p for p in placed if p[2]]
    if placed:
        out += ['## Where (map spawns of this skill\'s objects)', '', '| loc | name | count | top places |', '|---|---|---|---|']
        for n, w, cnt in sorted(placed, key=lambda p: -p[2]): out.append(f'| `{n}` | {c.name("loc", n) or ""} | {cnt} | {w} |')
        out.append('')
    npcs = [k for k in c.defs['npc'] if c.def_file[('npc', k)].startswith(d + os.sep)]
    nplaced = [(n, *c.where('NPC', n, top=4)) for n in npcs]
    nplaced = [p for p in nplaced if p[2]]
    if nplaced:
        out += ['## NPCs (map spawns)', '', '| npc | name | count | top places |', '|---|---|---|---|']
        for n, w, cnt in sorted(nplaced, key=lambda p: -p[2]): out.append(f'| `{n}` | {c.name("npc", n) or ""} | {cnt} | {w} |')
        out.append('')
    if stat:
        elsewhere = collections.Counter()
        for s, amt, hdr, f in xp_calls(c, [p for p in c.files if not p.startswith(d + os.sep)], stat):
            elsewhere[f.split('/')[0] + '/' + f.split('/')[1] if f.count('/') > 1 else f] += 1
        if elsewhere:
            out += [f'## Other {stat} xp sources (stat_advance calls outside this directory)', '']
            out += [f'- `{f}`: {n} call(s)' for f, n in elsewhere.most_common(25)] + ['']
    return sk, '\n'.join(out) + '\n'

def monsters(c):
    rows = []
    for n, d in c.defs['npc'].items():
        if 'Attack' not in d.get('op2', []): continue
        w, cnt = c.where('NPC', n, top=3)
        if not cnt: continue
        lvl = (d.get('vislevel') or ['0'])[0]
        hp = (d.get('hitpoints') or [''])[0]
        rows.append((int(lvl) if lvl.isdigit() else 0, n, c.name('npc', n) or n, hp, cnt, w,
                     c.is_f2p(*c.spawns['NPC'][n][0][1:])))
    rows.sort()
    out = ['# Monsters', '', '> Generated by `bots/tools/gen-guides.py` from npc configs with an Attack op and their map spawns. '
           'Do not hand-edit.', '', '| level | npc | name | hp | spawns | f2p | top places |', '|---|---|---|---|---|---|---|']
    for lvl, n, name, hp, cnt, w, f2p in rows:
        out.append(f'| {lvl} | `{n}` | {name} | {hp} | {cnt} | {"yes" if f2p else ""} | {w} |')
    return '\n'.join(out) + '\n'

# ---------------------------------------------------------------- main
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--content'); ap.add_argument('--out')
    a = ap.parse_args()
    content = a.content or find_content()
    here = os.path.dirname(os.path.abspath(__file__))
    outdir = a.out or os.path.normpath(os.path.join(here, '../../docs/guides'))
    c = Content(content)
    sha = subprocess.run(['git', '-C', content, 'rev-parse', '--short', 'HEAD'], capture_output=True, text=True).stdout.strip()
    os.makedirs(f'{outdir}/skills', exist_ok=True); os.makedirs(f'{outdir}/quests', exist_ok=True)
    titles = {}
    qif = os.path.join(c.scripts, 'player/interfaces/questlist.if'); cur = None
    for line in open(qif):
        m = re.match(r'^\[(\w+)\]', line)
        if m: cur = m[1]
        elif cur and line.startswith('text='): titles[cur] = line.strip()[5:]
    metas = []; used = set()
    for comp, var, done in quest_list(c):
        slug, md, meta = quest_guide(c, comp, var, done, titles.get(comp))
        open(f'{outdir}/quests/{comp}.md', 'w').write(md); metas.append(meta)
        used.add(quest_dir_for(c, comp)[0])
    # quest dirs with no quest-list entry (miniquests such as the Barbarian bar crawl): no journal, same scans
    qroot = os.path.join(c.scripts, 'quests')
    for d in sorted(os.listdir(qroot)):
        qd = os.path.join(qroot, d)
        if not d.startswith('quest_') or qd in used: continue
        comp = d[len('quest_'):]
        slug, md, meta = quest_guide(c, comp, '(none: not in the quest list)', '?', f'{comp} (miniquest, no quest-list entry)', qd)
        open(f'{outdir}/quests/{comp}.md', 'w').write(md); metas.append(meta)
    skills = []
    for d in sorted(os.listdir(c.scripts)):
        if d.startswith('skill_'):
            sk, md = skill_guide(c, os.path.join(c.scripts, d))
            open(f'{outdir}/skills/{sk}.md', 'w').write(md); skills.append(sk)
    open(f'{outdir}/skills/monsters.md', 'w').write(monsters(c))
    idx = ['# Guides (generated)', '',
           f'> `bots/tools/gen-guides.py`, content @ `{sha}`. Re-run after content changes: `python3 bots/tools/gen-guides.py`. '
           'Curriculum and hand-verified notes: `docs/CURRICULUM.md`.', '',
           '## Skills', '', ' · '.join(f'[{s}](skills/{s}.md)' for s in skills) + ' · [monsters](skills/monsters.md)', '',
           '## Quests', '', 'Requirements are the skill checks found in the quest\'s code (`stat(x) < n`); prerequisites are other '
           'quests whose progress varp the quest reads. Both are leads to verify, not a complete list.', '',
           '| quest | QP | how to start (journal) | skill checks | reads quests | xp rewards |', '|---|---|---|---|---|---|']
    for m in metas:
        idx.append(f'| [{m["title"]}](quests/{m["comp"]}.md) | {m["qp"]} | {md_escape(m["how"])} | '
                   f'{", ".join(m["reqs"])} | {", ".join(m["prereqs"])} | {"; ".join(m["rewards"])} |')
    open(f'{outdir}/README.md', 'w').write('\n'.join(idx) + '\n')
    # machine-readable: the quester's stage detection (bots/crates/swarm/src/quest.rs)
    ifs = pack_ids(content, 'interface'); npc_ids = pack_ids(content, 'npc')
    qdata = {'content': sha, 'journal_coms': [ifs[f'questjournal_scroll:qj{i}'] for i in range(1, 200) if f'questjournal_scroll:qj{i}' in ifs],
             'quests': {m['comp']: {'title': m['title'], 'com': ifs.get(f'questlist:{m["comp"]}'), 'var': m['var'], 'done': m['done'],
                                    'qp': m['qp'], 'stages': m['journal'],
                                    'npcs': {n: {'id': npc_ids.get(n), 'spawns': sp} for n, sp in m['npcs'].items()}}
                        for m in metas if ifs.get(f'questlist:{m["comp"]}') is not None}}
    dpath = os.path.normpath(os.path.join(here, '../data/quests.json'))
    os.makedirs(os.path.dirname(dpath), exist_ok=True)
    json.dump(qdata, open(dpath, 'w'), indent=1, sort_keys=True)
    print(f'{len(metas)} quests, {len(skills)} skills -> {outdir}')

if __name__ == '__main__':
    main()
