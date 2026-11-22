#!/usr/bin/env python3
"""Compile every quest's RuneScript into a stage graph for the generic quest runner (quest/auto.rs).

For each quest (bots/data/quests.json: progress varp + journal stages) this walks every interaction handler in the
content (opnpcN, oplocN, opobjN, opheldN, opnpcu, oplocu, opheldu, ...) through its @label jumps, queues and procs,
and records each assignment to the quest's progress varp as a transition:

    trigger  handler kind + subject (npc / loc / obj name and id, the used item for *u triggers)
    from     the progress values the path allows (guards on the varp), to: the value it sets
    choices  the p_choice option texts on the path (in order)
    needs    inv_total guards that must hold (obj → at least n), stat guards
    takes / gives / msgs   inv_del / inv_add / mes on the path (done signals)
    where    spawn positions of the npc / loc (maps), so the runner can web-walk there

plus an item-source index over the whole content (shops, drops, ground spawns, handlers that inv_add an obj), so the
runner can chain "need obj X" back to a way of getting it. Output: bots/data/quest-graph.json, and a coverage table on
stdout (per quest: transitions resolved fully vs the gap kinds).

Usage: gen-quest-graph.py [--content PATH] [--out bots/data/quest-graph.json]
"""
import argparse, collections, importlib.util, json, os, re, sys, warnings
warnings.filterwarnings("ignore", category=SyntaxWarning)  # eval of rewritten guard predicates

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location('gen_guides', os.path.join(HERE, 'gen-guides.py'))
gg = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(gg)

TRIGGERS = ('opnpc1', 'opnpc2', 'opnpc3', 'opnpc4', 'opnpc5', 'opnpcu', 'oploc1', 'oploc2', 'oploc3', 'oploc4', 'oploc5',
            'oplocu', 'opobj1', 'opobj2', 'opobj3', 'opobj4', 'opobj5', 'opheld1', 'opheld2', 'opheld3', 'opheld4',
            'opheld5', 'opheldu', 'apnpc1', 'aploc1', 'apnpcu', 'aplocu', 'ai_queue3')
# procs that only talk or format: never descend into them
SKIP_PROCS = re.compile(r'^(p_choice\d|chatnpc|chatplayer|mesbox|objbox|doubleobjbox|chatnpc_specific|send_quest_progress|'
                        r'send_quest_complete|tostring|pluralise|.*_journal.*)$')

# ------------------------------------------------------------------ RuneScript structural parser
def strip_comments(s):
    out = []; i = 0; n = len(s)
    while i < n:
        c = s[i]
        if c == '"':
            j = i + 1
            while j < n and s[j] != '"':
                j += 2 if s[j] == '\\' else 1
            out.append(s[i:j + 1]); i = j + 1
        elif s.startswith('//', i):
            j = s.find('\n', i); i = n if j < 0 else j
        elif s.startswith('/*', i):
            j = s.find('*/', i + 2); i = n if j < 0 else j + 2
        else:
            out.append(c); i += 1
    return ''.join(out)

def match_paren(s, i, o='(', c=')'):
    """s[i] == o: index of the matching close (strings respected)."""
    d = 0; n = len(s)
    while i < n:
        ch = s[i]
        if ch == '"':
            i += 1
            while i < n and s[i] != '"': i += 2 if s[i] == '\\' else 1
        elif ch == o: d += 1
        elif ch == c:
            d -= 1
            if d == 0: return i
        i += 1
    return n - 1

def parse(s):
    """→ list of nodes: ('stmt', text) | ('if', cond, then, else) | ('switch', expr, [(labels, nodes)]) | ('while', cond, body)"""
    nodes = []; i = 0; n = len(s)
    while i < n:
        while i < n and s[i] in ' \t\r\n;': i += 1
        if i >= n: break
        m = re.match(r'(if|while)\s*\(', s[i:])
        if m:
            p = i + m.end() - 1; q = match_paren(s, p); cond = s[p + 1:q].strip()
            j = q + 1
            while j < n and s[j] in ' \t\r\n': j += 1
            if j < n and s[j] == '{':
                e = match_paren(s, j, '{', '}'); body = parse(s[j + 1:e]); i = e + 1
            else:  # single statement
                e = s.find(';', j); body = parse(s[j:e + 1]); i = e + 1
            if m[1] == 'while':
                nodes.append(('while', cond, body)); continue
            els = []
            k = i
            while k < n and s[k] in ' \t\r\n': k += 1
            if s.startswith('else', k) and not re.match(r'\w', s[k + 4:k + 5] or ' '):
                k += 4
                while k < n and s[k] in ' \t\r\n': k += 1
                if s.startswith('if', k) and re.match(r'if\s*\(', s[k:]):
                    # else if: parse the rest of the chain as one if-node
                    sub = parse_one_if(s, k); els = [sub[0]]; i = sub[1]
                elif k < n and s[k] == '{':
                    e = match_paren(s, k, '{', '}'); els = parse(s[k + 1:e]); i = e + 1
                else:
                    e = s.find(';', k); els = parse(s[k:e + 1]); i = e + 1
            nodes.append(('if', cond, body, els)); continue
        m = re.match(r'switch_\w+\s*\(', s[i:])
        if m:
            p = i + m.end() - 1; q = match_paren(s, p); expr = s[p + 1:q].strip()
            j = s.find('{', q); e = match_paren(s, j, '{', '}'); inner = s[j + 1:e]; i = e + 1
            # case labels at this switch's own brace depth only: a nested switch (Witch's House's boy: a p_choice
            # switch inside the progress switch) has its own "case 1 :" that must not split the outer arms
            depth_at = []; d = 0; in_str = False; esc = False
            for ch in inner:
                if in_str:
                    if esc: esc = False
                    elif ch == '\\': esc = True
                    elif ch == '"': in_str = False
                elif ch == '"': in_str = True
                elif ch == '{': d += 1
                elif ch == '}': d -= 1
                depth_at.append(d)
            cases = []
            for cm in re.finditer(r'(?<![\w])case\s+([^:]+?)\s*:(?!:)', inner):
                if cm.start() < len(depth_at) and depth_at[cm.start()] == 0:
                    cases.append((cm.start(), cm.end(), [x.strip() for x in cm[1].split(',')]))
            arms = []
            for idx, (cs, ce, labels) in enumerate(cases):
                end = cases[idx + 1][0] if idx + 1 < len(cases) else len(inner)
                arms.append((labels, parse(inner[ce:end])))
            nodes.append(('switch', expr, arms)); continue
        if s[i] == '{':
            e = match_paren(s, i, '{', '}'); nodes.extend(parse(s[i + 1:e])); i = e + 1; continue
        # a statement up to ';' at paren depth 0
        j = i; d = 0
        while j < n:
            ch = s[j]
            if ch == '"':
                j += 1
                while j < n and s[j] != '"': j += 2 if s[j] == '\\' else 1
            elif ch in '([': d += 1
            elif ch in ')]': d -= 1
            elif ch == ';' and d <= 0: break
            elif ch == '{' and d <= 0: break
            j += 1
        t = s[i:j].strip()
        if t: nodes.append(('stmt', t))
        i = j + 1 if j < n and s[j] == ';' else j
        if j < n and s[j] == '{': i = j
    return nodes

def parse_one_if(s, k):
    """parse the if-chain starting at s[k] ('if'); → (node, end index)"""
    # find the extent: parse() of a slice would consume siblings; emulate by scanning the chain
    m = re.match(r'if\s*\(', s[k:]); p = k + m.end() - 1; q = match_paren(s, p)
    j = q + 1
    while j < len(s) and s[j] in ' \t\r\n': j += 1
    if s[j] == '{': e = match_paren(s, j, '{', '}')
    else: e = s.find(';', j)
    end = e + 1
    while True:
        k2 = end
        while k2 < len(s) and s[k2] in ' \t\r\n': k2 += 1
        if s.startswith('else', k2) and not re.match(r'\w', s[k2 + 4:k2 + 5] or ' '):
            k3 = k2 + 4
            while k3 < len(s) and s[k3] in ' \t\r\n': k3 += 1
            if re.match(r'if\s*\(', s[k3:]):
                m = re.match(r'if\s*\(', s[k3:]); p = k3 + m.end() - 1; q = match_paren(s, p); j = q + 1
                while j < len(s) and s[j] in ' \t\r\n': j += 1
                e = match_paren(s, j, '{', '}') if s[j] == '{' else s.find(';', j)
                end = e + 1; continue
            e = match_paren(s, k3, '{', '}') if s[k3] == '{' else s.find(';', k3)
            end = e + 1
        break
    return parse(s[k:end])[0], end

# ------------------------------------------------------------------ content index
class Index:
    def __init__(self, c):
        self.c = c
        self.blocks = {}                       # (kind, name) -> (path, nodes)
        self.params = {}                       # proc name -> [param names]
        self.bparams = {}                      # (label|queue, name) -> [param names]
        self.handlers = []                     # (kind, subject, path, nodes)
        for path in c.files:
            if not path.endswith('.rs2') or '/_unpack/' in path: continue
            for hdr, body in gg.blocks(strip_comments(c.text(path))):
                parts = hdr.split(',', 1)
                if len(parts) != 2: continue
                kind, name = parts[0].strip(), parts[1].strip()
                name = re.sub(r'\(.*$', '', name).strip()
                if kind == 'proc':
                    pm = re.match(r'^\s*\(([^)]*)\)', body)
                    self.params[name] = [x.strip().split()[-1].lstrip('$') for x in pm[1].split(',') if x.strip()] if pm else []
                    body = re.sub(r'^\s*\([^)]*\)(\([^)]*\))?', '', body, count=1)
                elif kind in ('label', 'queue', 'weakqueue', 'strongqueue', 'longqueue'):
                    # their parameter list too: left in, `(int $n)` glued onto the first statement (Observatory's
                    # `[queue,constellation_dialogue](int $constellation_numb)` read its `if (...) {return;}` as a bare return)
                    pm = re.match(r'^\s*\(([^)]*)\)', body)
                    if pm: self.bparams[(kind, name)] = [x.strip().split()[-1].lstrip('$') for x in pm[1].split(',') if x.strip()]
                    body = re.sub(r'^\s*\([^)]*\)', '', body, count=1)
                try: nodes = parse(body)
                except Exception: continue
                self.blocks[(kind, name)] = (path, nodes)
                if kind in TRIGGERS: self.handlers.append((kind, name, path, nodes))
        self.name_id = {k: {n: i for i, n in v.items()} for k, v in c.ids.items()}
        # ground obj spawns (maps OBJ section; gen-guides loads LOC/NPC only)
        self.obj_spawns = collections.defaultdict(list)
        mroot = os.path.join(c.root, 'maps')
        for fn in os.listdir(mroot):
            m = re.match(r'm(\d+)_(\d+)\.jm2$', fn)
            if not m: continue
            bx, bz = int(m[1]) * 64, int(m[2]) * 64; sec = None
            for line in open(os.path.join(mroot, fn)):
                if line.startswith('===='): sec = line.strip('= \n'); continue
                if sec != 'OBJ' or ':' not in line: continue
                a, b = line.split(':', 1); lvl, lx, lz = map(int, a.split())
                name = c.ids['obj'].get(int(b.split()[0]))
                if name: self.obj_spawns[name].append((lvl, bx + lx, bz + lz))
        # shops: npc param owned_shop -> inv stock
        self.shops = collections.defaultdict(list)    # obj -> [(npc, slot, inv)]
        for npc, d in c.defs['npc'].items():
            for p in d.get('param', []):
                if p.startswith('owned_shop,'):
                    inv = p.split(',', 1)[1].strip(); idef = c.defs['inv'].get(inv)
                    if not idef: continue
                    stocks = sorted(((int(k[5:]), v[0]) for k, v in idef.items() if re.fullmatch(r'stock\d+', k)))
                    for slot, (num, v) in enumerate(stocks):
                        self.shops[v.split(',')[0].strip()].append((npc, slot, inv))
        # script spawns: npc_add / loc_add / loc_change(coord, name, ...) with a literal coord or a ^constant one
        self.script_spawns = {'npc': collections.defaultdict(list), 'loc': collections.defaultdict(list)}
        def coord(expr):
            expr = expr.strip()
            if expr.startswith('^'): expr = c.const.get(expr[1:], '')
            m = re.fullmatch(r'(\d+)_(\d+)_(\d+)_(\d+)_(\d+)', expr.strip())
            return (int(m[1]), int(m[2]) * 64 + int(m[4]), int(m[3]) * 64 + int(m[5])) if m else None
        for (kind, name), (path, nodes) in self.blocks.items():
            for t in flat_stmts(nodes):
                for m in re.finditer(r'\b(npc_add|loc_add|loc_change)\(\s*([^,]+),\s*(\w+)', t):
                    pt = coord(m[2])
                    if pt:
                        k = 'npc' if m[1] == 'npc_add' else 'loc'
                        if pt not in self.script_spawns[k][m[3]]: self.script_spawns[k][m[3]].append(pt)
        for (kind, name), (path, nodes) in self.blocks.items():
            if kind == 'ai_queue3': continue
            for t in flat_stmts(nodes):
                for m in re.finditer(r'\bobj_add\(\s*([^,]+),\s*(\w+)', t):
                    pt = coord(m[1])
                    if pt and pt not in self.obj_spawns[m[2]]: self.obj_spawns[m[2]].append(pt)
        # categories: "_<category>" handlers apply to every config of that category
        self.category = {'npc': collections.defaultdict(list), 'loc': collections.defaultdict(list), 'obj': collections.defaultdict(list)}
        for k in ('npc', 'loc', 'obj'):
            for name, d in c.defs[k].items():
                for cat in d.get('category', []): self.category[k][cat.strip()].append(name)
        # npc drops: param death_drop + obj_add in [ai_queue3,npc] (one proc level deep)
        self.drops = collections.defaultdict(set)     # obj -> {npc}
        for npc, d in c.defs['npc'].items():
            for p in d.get('param', []):
                if p.startswith('death_drop,'): self.drops[p.split(',', 1)[1].strip()].add(npc)
        for (kind, name), (path, nodes) in self.blocks.items():
            if kind != 'ai_queue3': continue
            for o in self.objs_added(nodes, 'obj_add', depth=2): self.drops[o].add(name)

    def handler_gives(self):
        """obj → [(kind, subj, used)]: every handler that hands the obj out, through @label/queue/proc (3 deep), with
        the used item of a *u trigger (`switch_obj(last_useitem) case bucket_empty : @milk_cow`, `last_useitem = x`)"""
        if hasattr(self, '_hg'): return self._hg
        out = collections.defaultdict(list)
        def walk(nodes, used, depth, stack, acc):
            for nd in nodes:
                if nd[0] == 'stmt':
                    t = nd[1]
                    for m in re.finditer(r'inv_add\(inv,\s*(\w+)', t): acc.add((m[1], used))
                    for m in re.finditer(r'inv_setslot\(inv,\s*[^,]+,\s*(\w+)', t): acc.add((m[1], used))
                    # ~proc(a, b, ...) whose body adds one of its parameters (or passes it on to a proc that does:
                    # ~attempt_identify_herb(snake_weed, last_slot()) → ~identify_herb($identified_herb, $slot) → inv_setslot)
                    for name, args in calls(t, '~'):
                        for i in self.proc_gives(name):
                            if i < len(args) and re.fullmatch(r'\w+', args[i]): acc.add((args[i], used))
                    if depth > 0:
                        for m in re.finditer(r'(?<![\w$])@(\w+)', t):
                            k = ('label', m[1])
                            if k in self.blocks and k not in stack: walk(self.blocks[k][1], used, depth - 1, stack | {k}, acc)
                        for m in re.finditer(r'\b(?:queue|weakqueue|strongqueue)\(\s*(\w+)', t):
                            k = ('queue', m[1])
                            if k in self.blocks and k not in stack: walk(self.blocks[k][1], used, depth - 1, stack | {k}, acc)
                elif nd[0] == 'if':
                    um = re.search(r'last_useitem\s*=\s*(\w+)', nd[1])
                    walk(nd[2], um[1] if um else used, depth, stack, acc); walk(nd[3], used, depth, stack, acc)
                elif nd[0] == 'while': walk(nd[2], used, depth, stack, acc)
                elif nd[0] == 'switch':
                    by_used = 'last_useitem' in nd[1]
                    for labels, arm in nd[2]:
                        if by_used:
                            for l in labels:
                                if l != 'default': walk(arm, l, depth, stack, acc)
                        else: walk(arm, used, depth, stack, acc)
        for kind, subj, path, nodes in self.handlers:
            if kind == 'ai_queue3': continue
            acc = set(); walk(nodes, None, 3, frozenset(), acc)
            for o, used in acc: out[o].append((kind, subj, used))
        self._hg = out
        return out

    def proc_gives(self, name, depth=3):
        """the parameter indices of a proc that end up in the pack (inv_add / inv_setslot, or passed on to a proc that
        does, `depth` levels)"""
        ps = self.params.get(name); b = self.blocks.get(('proc', name))
        if not ps or not b or depth <= 0: return set()
        out = set()
        for t in flat_stmts(b[1]):
            for m in re.finditer(r'inv_add\(inv,\s*\$(\w+)|inv_setslot\(inv,\s*[^,]+,\s*\$(\w+)', t):
                v = m[1] or m[2]
                if v in ps: out.add(ps.index(v))
            for n2, args in calls(t, '~'):
                for i in self.proc_gives(n2, depth - 1):
                    if i < len(args) and (am := re.fullmatch(r'\$(\w+)', args[i])) and am[1] in ps: out.add(ps.index(am[1]))
        return out

    def objs_added(self, nodes, fn, depth):
        out = set()
        for t in flat_stmts(nodes):
            for m in re.finditer(fn + r'\(\s*[^,]+,\s*(\w+)', t): out.add(m[1])
            if depth > 0:
                for m in re.finditer(r'(?:~|gosub\()(\w+)', t):
                    b = self.blocks.get(('proc', m[1]))
                    if b and not SKIP_PROCS.match(m[1]): out |= self.objs_added(b[1], fn, depth - 1)
        return out

    def pos(self, kind, name):
        if kind == 'npc': pts = self.c.spawns['NPC'].get(name, [])
        elif kind == 'loc': pts = self.c.spawns['LOC'].get(name, [])
        else: pts = self.obj_spawns.get(name, [])
        # an npc / loc a script spawns (npc_add / loc_add / loc_change) is found where it's spawned
        if not pts and kind in self.script_spawns: pts = self.script_spawns[kind].get(name, [])
        return pts

    def resolve(self, kind, name):
        """(id, positions, real name) for a handler subject; "_cat" subjects → the member with the most spawns"""
        if name.startswith('_'):
            cat = name[1:]
            best = None
            for mem in self.category.get(kind, {}).get(cat, []):
                i = self.name_id.get(kind, {}).get(mem); pts = self.pos(kind, mem)
                if i is not None and (best is None or len(pts) > len(best[1])): best = (i, pts, mem)
            if best: return best
        return self.name_id.get(kind, {}).get(name), self.pos(kind, name), name

def split_args(s):
    """'a, f(b, c), "x,y"' → ['a', 'f(b, c)', '"x,y"']"""
    out = []; depth = 0; cur = ''; q = False
    for ch in s:
        if ch == '"': q = not q
        if not q and ch == '(': depth += 1
        if not q and ch == ')': depth -= 1
        if not q and depth == 0 and ch == ',': out.append(cur.strip()); cur = ''; continue
        cur += ch
    if cur.strip(): out.append(cur.strip())
    return out

def calls(t, sigil):
    """(name, [args]) for every `~name(...)` / `@name(...)` in a statement (args with nested parens)"""
    out = []
    for m in re.finditer(r'(?<![\w$])' + re.escape(sigil) + r'(\w+)\(', t):
        i = m.end(); depth = 1; j = i
        while j < len(t) and depth:
            if t[j] == '(': depth += 1
            elif t[j] == ')': depth -= 1
            j += 1
        out.append((m[1], split_args(t[i:j - 1])))
    return out

def terminates(nodes):
    """does this branch never fall through (return / a jump at its end, or an if whose branches both terminate)?"""
    if not nodes: return False
    last = nodes[-1]
    if last[0] == 'stmt': return bool(re.match(r'(return\b|@\w)', last[1]))
    if last[0] == 'if': return terminates(last[2]) and terminates(last[3])
    return False

def flat_stmts(nodes):
    for nd in nodes:
        if nd[0] == 'stmt': yield nd[1]
        elif nd[0] == 'if': yield from flat_stmts(nd[2]); yield from flat_stmts(nd[3])
        elif nd[0] == 'while': yield from flat_stmts(nd[2])
        elif nd[0] == 'switch':
            for _, arm in nd[2]: yield from flat_stmts(arm)

# ------------------------------------------------------------------ path walker
def bind(t, ctx):
    """a statement / condition with the block's bound parameters substituted"""
    if not ctx.binds: return t
    return re.sub(r'\$(\w+)', lambda m: ctx.binds.get(m[1], m[0]), t)

class Ctx:
    __slots__ = ('guards', 'choices', 'needs', 'takes', 'gives', 'msgs', 'opts', 'sets', 'depth', 'stack', 'binds')
    def __init__(self):
        self.guards = []; self.choices = []; self.needs = {}; self.takes = {}; self.gives = {}; self.msgs = []
        self.opts = {}; self.sets = {}; self.depth = 0; self.stack = (); self.binds = {}
    def copy(self):
        n = Ctx(); n.guards = list(self.guards); n.choices = list(self.choices); n.needs = dict(self.needs)
        n.takes = dict(self.takes); n.gives = dict(self.gives); n.msgs = list(self.msgs); n.opts = {k: dict(v) for k, v in self.opts.items()}
        n.sets = dict(self.sets); n.depth = self.depth; n.stack = self.stack; n.binds = self.binds; return n

def pchoice(text):
    """~p_choiceN("a", 1, "b", 2, ...) → {value: text}"""
    m = re.search(r'~p_choice\d\s*\(', text)
    if not m: return None
    inner = text[m.end() - 1:]; inner = inner[1:match_paren(inner, 0)]
    out = {}; toks = re.findall(r'"((?:[^"\\]|\\.)*)"\s*,\s*(-?\d+|\^\w+)', inner)
    for t, v in toks: out[v] = gg.clean_text(t)
    return out

class Walker:
    def __init__(self, ix, qvar, consts, getter=None, setters=()):
        self.ix = ix; self.qvar = qvar; self.c = consts; self.found = []; self.steps = 0; self.gives = []
        # progress behind procs (Clock Tower: ~get_cog_progress / ~cog_update_main_quest_step(^step)): rewrite the
        # getter to the pseudo varp and setter calls to assignments, so everything below sees %qvar
        self.rw = []
        if getter: self.rw.append((re.compile(r'~' + re.escape(getter) + r'(?:\(\s*\))?'), '%' + qvar))
        for st in setters: self.rw.append((re.compile(r'~' + re.escape(st) + r'\(\s*([^,)]+?)\s*\)'), '%' + qvar + r' = \1'))

    def norm(self, t):
        for rx, rep in self.rw: t = rx.sub(rep, t)
        return t

    def val(self, v):
        v = v.strip()
        if re.fullmatch(r'-?\d+', v): return int(v)
        if v.startswith('^') and v[1:] in self.c:
            try: return int(self.c[v[1:]])
            except ValueError: return None
        if v in ('true', '^true'): return 1
        if v in ('false', '^false'): return 0
        return None

    def cond_guards(self, cond, ctx, positive):
        """translate an if-condition into guards / choices / needs (only simple conjunctions are used positively)"""
        cond = self.norm(cond)
        conj = [x.strip() for x in re.split(r'\s&\s|&(?=\s*[~%$a-z(])', cond)] if positive else [cond]
        if positive and '|' in cond: conj = [cond]  # a disjunction: keep only for the varp check below
        for part in conj:
            p = part.strip().strip('()').strip()
            m = re.fullmatch(r'\$(\w+)\s*=\s*(-?\d+|\^\w+)', p)
            if m and positive and m[1] in ctx.opts:
                t = ctx.opts[m[1]].get(m[2])
                if t: ctx.choices.append(t)
                continue
            m = re.fullmatch(r'inv_total\(inv,\s*(\w+)\)\s*(>=|>|=|!|<=|<)\s*(\d+)', p)
            if m:
                o, op, n = m[1], m[2], int(m[3])
                # what the branch implies: ('need', k) = at least k held, ('lacks',) = none held
                if positive:
                    imp = {'>': ('need', n + 1), '>=': ('need', n), '!': ('need', 1) if n == 0 else None,
                           '=': ('lacks',) if n == 0 else ('need', n), '<': ('lacks',) if n <= 1 else None, '<=': ('lacks',) if n == 0 else None}[op]
                else:
                    imp = {'>': ('lacks',) if n == 0 else None, '>=': ('lacks',) if n <= 1 else None, '!': ('lacks',) if n == 0 else None,
                           '=': ('need', 1) if n == 0 else None, '<': ('need', n), '<=': ('need', n + 1)}[op]
                if imp and imp[0] == 'need' and imp[1] > 0: ctx.needs[o] = max(ctx.needs.get(o, 0), imp[1])
                elif imp and imp[0] == 'lacks': ctx.guards.append(('lacks', o))
                continue
            m = re.fullmatch(r'last_useitem\s*=\s*(\w+)', p)
            if m and positive:
                ctx.guards.append(('used', m[1])); continue
            m = re.fullmatch(r'stat(?:_base)?\((\w+)\)\s*(>=|>|<|<=)\s*(\d+)', p)
            if m and positive:
                ctx.guards.append(('stat', m[1], m[2], int(m[3]))); continue
        # the progress varp: kept as a predicate (with negation) whatever its shape
        if re.search(r'%' + re.escape(self.qvar) + r'\b', cond):
            ctx.guards.append(('q', cond, positive))
        else:
            for vm in re.finditer(r'%(\w+)\s*(=|!|<|>|<=|>=)\s*(-?\d+|\^\w+)', cond):
                ctx.guards.append(('var', vm[1], vm[2], vm[3], positive))

    def walk(self, nodes, ctx, trig):
        for ni, nd in enumerate(nodes):
            self.steps += 1
            if self.steps > 400000: return
            if nd[0] == 'stmt':
                if self.stmt(bind(nd[1], ctx), ctx, trig) == 'stop': return
            elif nd[0] == 'if':
                cond = bind(nd[1], ctx)
                a = ctx.copy(); self.cond_guards(cond, a, True); self.walk(nd[2], a, trig)
                b = ctx.copy(); self.cond_guards(cond, b, False); self.walk(nd[3], b, trig)
                # the code after an if runs after a branch that falls through. A then-branch that returns or jumps
                # (`if (inv_total(inv, cadava) = 0) { ...; return; }`) means what follows holds the negation
                ta, tb = terminates(nd[2]), terminates(nd[3])
                if ta and tb: return
                if ta: ctx = b
                elif tb: ctx = a
            elif nd[0] == 'while':
                self.walk(nd[2], ctx.copy(), trig)
            elif nd[0] == 'switch':
                expr = bind(nd[1], ctx)
                inline = pchoice(expr) if '~p_choice' in expr else None  # switch_int(~p_choice3("a", 1, ...))
                falls = []
                arms = nd[2]
                # a switch on a bound parameter is decided: Jungle Potion's pick proc `switch_namedobj($unid)` sets the
                # progress for the herb it was called with only
                if expr != nd[1] and re.fullmatch(r'\^?\w+', expr.strip()):
                    hit = [a for a in arms if expr.strip() in a[0]]
                    arms = hit or [a for a in arms if 'default' in a[0]]
                for labels, arm in arms:
                    a = ctx.copy()
                    m = re.fullmatch(r'\$(\w+)', expr)
                    if inline is not None:
                        for l in labels:
                            t = inline.get(l)
                            if t: a.choices.append(t)
                    elif m and m[1] in a.opts:
                        for l in labels:
                            t = a.opts[m[1]].get(l)
                            if t: a.choices.append(t)
                    elif re.search(r'%' + re.escape(self.qvar) + r'\b', self.norm(expr)) and 'default' not in labels:
                        expr = self.norm(expr)
                        a.guards.append(('q', ' | '.join(f'{expr} = {l}' for l in labels), True))
                    self.walk(arm, a, trig)
                    if not terminates(arm): falls.append((labels, a))
                # the code after the switch runs after an arm that falls through: Observatory's telescope picks a
                # constellation (`switch_int($constellation_numb)`, a reward per case) and only then sets
                # `%itgronigen = ^itgronigen_complete`. Follow one such arm, a real case before the default.
                falls.sort(key=lambda f: 'default' in f[0])
                if falls and ni + 1 < len(nodes): self.walk(nodes[ni + 1:], falls[0][1], trig)
                return

    def stmt(self, t, ctx, trig):
        t = self.norm(t)
        # p_choice into a local
        m = re.match(r'(?:def_int\s+)?\$(\w+)\s*=\s*(~p_choice\d.*)$', t, re.S)
        if m:
            ctx.opts[m[1]] = pchoice(m[2]) or {}; return
        m = re.match(r'%(\w+)\s*=\s*(.+)$', t, re.S)
        if m:
            var, rhs = m[1], m[2].strip()
            if var == self.qvar:
                to = self.val(rhs); rel = None
                cm = re.fullmatch(r'calc\(\s*%' + re.escape(self.qvar) + r'\s*([+-])\s*(\d+)\s*\)', rhs)
                if cm: rel = int(cm[2]) * (1 if cm[1] == '+' else -1)
                self.found.append(dict(trig=trig, to=to, rel=rel, rhs=rhs, guards=list(ctx.guards), choices=list(ctx.choices),
                                       needs=dict(ctx.needs), takes=dict(ctx.takes), gives=dict(ctx.gives),
                                       msgs=list(ctx.msgs[-3:]), sets=dict(ctx.sets)))
            else:
                v = self.val(rhs)
                if v is not None: ctx.sets[var] = v
            return
        for m in re.finditer(r'inv_del\(inv,\s*(\w+),\s*(\w+)', t):
            ctx.takes[m[1]] = int(m[2]) if m[2].isdigit() else 1
        for m in re.finditer(r'inv_add\(inv,\s*(\w+),\s*(\w+)', t):
            ctx.gives[m[1]] = int(m[2]) if m[2].isdigit() else 1
            self.gives.append(dict(trig=trig, obj=m[1], guards=list(ctx.guards), choices=list(ctx.choices), needs=dict(ctx.needs)))
        for m in re.finditer(r'(?:mes|~mesbox)\("((?:[^"\\]|\\.)*)"', t):
            ctx.msgs.append(gg.clean_text(m[1]))
        if ctx.depth > 14: return
        # @multiN("text", label, "text", label, ...): the chosen text leads to its label
        mm = re.match(r'@multi\d\s*\((.*)\)\s*$', t, re.S)
        if mm:
            for txt, lab in re.findall(r'"((?:[^"\\]|\\.)*)"\s*,\s*(\w+)', mm[1]):
                n = ctx.copy(); n.choices.append(gg.clean_text(txt)); self.into(('label', lab), n, trig)
            return 'stop'
        # control flow into other blocks
        for m in re.finditer(r'(?<![\w$])@(\w+)', t):
            self.into(('label', m[1]), ctx, trig, dict(calls(t, '@')).get(m[1])); return 'stop'
        for m in re.finditer(r'\b(?:queue|weakqueue|strongqueue|longqueue)\(\s*(\w+)', t):
            self.into(('queue', m[1]), ctx, trig)
        for m in re.finditer(r'(?:~|gosub\()(\w+)', t):
            if SKIP_PROCS.match(m[1]): continue
            b = self.ix.blocks.get(('proc', m[1]))
            if b and re.search(r'%' + re.escape(self.qvar) + r'\b', self.norm(json.dumps(b[1]))):
                self.into(('proc', m[1]), ctx, trig, dict(calls(t, '~')).get(m[1]))
        if re.match(r'return\b', t): return 'stop'

    def into(self, key, ctx, trig, args=None):
        b = self.ix.blocks.get(key)
        if not b or key in ctx.stack: return
        n = ctx.copy(); n.depth += 1; n.stack = ctx.stack + (key,)
        # the block's parameters bound to the call's plain arguments (Jungle Potion's
        # `@trufitus_give_herb(snake_weed, unidentified_snake_weed)` checks `inv_total(inv, $herb)`); a new block's
        # locals start empty
        ps = self.ix.params.get(key[1]) if key[0] == 'proc' else self.ix.bparams.get(key)
        n.binds = {p: a for p, a in zip(ps or [], args or []) if re.fullmatch(r'\^?\w+', a)}
        self.walk(b[1], n, trig)

# ------------------------------------------------------------------ predicates over the progress varp
def q_allows(cond, positive, qvar, val, v):
    """does progress value v satisfy (or, negated, fail) this condition? Unknown shapes: allow."""
    expr = cond
    def atom(m):
        lhs, op, rhs = m[1], m[2], m[3]
        if lhs != qvar: return 'None'
        r = val(rhs)
        if r is None: return 'None'
        return {'=': v == r, '!': v != r, '<': v < r, '>': v > r, '<=': v <= r, '>=': v >= r}[op] and 'True' or 'False'
    s = re.sub(r'%(\w+)\s*(<=|>=|=|!|<|>)\s*(-?\d+|\^\w+)', atom, expr)
    s = re.sub(r'%\w+\s*(?:<=|>=|=|!|<|>)\s*[^&|)]+', 'None', s)
    s = re.sub(r'inv_total\([^)]*\)\s*(?:<=|>=|=|!|<|>)\s*\d+', 'None', s)
    s = re.sub(r'~?[a-z_]+\([^()]*\)(\s*(?:<=|>=|=|!|<|>)\s*[\w^$%]+)?', 'None', s)
    s = s.replace('&', ' and ').replace('|', ' or ')
    s = re.sub(r'\$\w+\s*(?:<=|>=|=|!|<|>)\s*[\w^]+', 'None', s)
    try:
        r = eval(s, {'__builtins__': {}}, {'True': True, 'False': False, 'None': None})
    except Exception:
        return True
    if r is None: return True
    return bool(r) if positive else not bool(r)

def stage_values(cond, qvar, val, domain):
    if cond == 'otherwise': return None
    cond = re.sub(r'\s*\[-?\d+\]', '', cond)  # gen-guides' " [value]" annotations
    # a switch case list "%q = ^a, ^b, ^c" (gen-guides writes case labels that way): any of them
    m = re.fullmatch(r'%(\w+)\s*=\s*((?:-?\d+|\^\w+)(?:\s*,\s*(?:-?\d+|\^\w+))+)', cond.strip())
    if m:
        vs = [val(x) for x in m[2].split(',')]
        return [v for v in domain if v in vs]
    return [v for v in domain if q_allows(cond, True, qvar, val, v)]

# ------------------------------------------------------------------ main
def chained_stages(jst, qvar, val, domain):
    """A journal of several top-level `if` chains (gen-guides' "new_if" marks each chain's first stage) shows a stage
    of every chain at once: Tree Gnome Village strikes "I spoke to Montai" (`%treequest > ^tree_started`) above the
    current "I need to bring Montai logs" (`= ^tree_spoken_montai`). quest::stage_of reads the last stage whose lines
    are on screen, so each progress value belongs to the last stage (with journal lines) shown at it; within a chain
    the else-if exclusion still holds. Side stages (Hazeel Cult) keep their overlapping values."""
    shown = []; covered = set()
    for i, st in enumerate(jst):
        if st.get('new_if'): covered = set()
        # a stage on another varp (Death Plateau's `~death_get_map`) says nothing about this one: no values
        if st['cond'] != 'otherwise' and not re.search(r'%' + re.escape(qvar) + r'\b', st['cond']):
            shown.append(set()); continue
        sv = stage_values(st['cond'], qvar, val, domain)
        side = st.get('side', False)
        sv = [v for v in domain if v not in covered] if sv is None else sv if side else [v for v in sv if v not in covered]
        shown.append(set(sv))
        if not side: covered |= set(sv)
    owner = {}
    for i, st in enumerate(jst):
        if st.get('side') or not st['frags']: continue
        for v in shown[i]: owner[v] = i
    return [sorted(shown[i]) if st.get('side') else sorted(v for v, o in owner.items() if o == i) for i, st in enumerate(jst)]

def main():
    ap = argparse.ArgumentParser(); ap.add_argument('--content'); ap.add_argument('--out')
    ap.add_argument('--only'); a = ap.parse_args()
    c = gg.Content(a.content or gg.find_content()); ix = Index(c)
    qj = json.load(open(os.path.join(HERE, '../data/quests.json')))['quests']
    graph = {}; cov = []
    val_cache = {}
    for qid, q in sorted(qj.items()):
        if a.only and qid not in a.only.split(','): continue
        getter = None; setters = []
        if q['var'].startswith('~'):
            getter = q['var'][1:]; gb = ix.blocks.get(('proc', getter))
            um = re.search(r'%(\w+)', json.dumps(gb[1])) if gb else None
            if not um: continue
            under = um[1]; qvar = getter
            # setters: procs that assign the underlying varp from a parameter
            for (k, n), (pp, nodes) in ix.blocks.items():
                if k == 'proc' and n != getter and re.search(r'%' + re.escape(under) + r'\s*=\s*setbit_range_toint\(', json.dumps(nodes)):
                    setters.append(n)
        else:
            qvar = q['var'].lstrip('%')
            # setter procs on a plain varp too: Plague City's ~quest_elena_set_progress($stage) is "%elenaquest = $stage"
            for (k, n), (pp, nodes) in ix.blocks.items():
                if k == 'proc' and re.search(r'%' + re.escape(qvar) + r'\s*=\s*\$\w+', json.dumps(nodes)):
                    setters.append(n)
        if not re.fullmatch(r'\w+', qvar): continue
        w = Walker(ix, qvar, c.const, getter, setters)
        # every handler that mentions the varp, or jumps into a label/queue/proc that does (one hop is enough to seed:
        # the walker follows the rest)
        rx = re.compile(r'%' + re.escape(qvar) + r'\b')
        touching = {k for k, (p, nodes) in ix.blocks.items() if rx.search(w.norm(json.dumps(nodes)))}
        names = {k[1] for k in touching}
        for kind, subj, path, nodes in ix.handlers:
            blob = json.dumps(nodes)
            if (kind, subj) in touching or any(('@' + n) in blob or ('(' + n) in blob or ('~' + n) in blob for n in names if len(n) > 3):
                w.walk(nodes, Ctx(), (kind, subj))
        # domain of progress values: stage conds + sets
        vals = set()
        for st in q['stages']:
            st['cond'] = w.norm(st['cond'])
            for m in re.finditer(r'(-?\d+|\^\w+)', st['cond']):
                v = w.val(m[1]);  vals.add(v) if v is not None else None
        for t in w.found:
            if t['to'] is not None: vals.add(t['to'])
        done_v = w.val(q['done']) or 0
        vals.add(0); vals.add(done_v)
        # every value up to complete when that's a small range (counters like Sheep Shearer's 1..20 balls)
        if 0 < done_v <= 400: vals |= set(range(0, done_v + 1))
        domain = sorted(v for v in vals if v is not None and v >= 0 and v <= max(done_v, 0) + 1000)
        stages = []
        covered = set()
        for st in q['stages']:
            sv = stage_values(st['cond'], qvar, w.val, domain)
            # the journal is an if / else-if chain: a value an earlier stage matched isn't this one's
            # (Sheep Shearer's stage 1 "%sheep < 22" would otherwise include 0, the not-started stage)
            # except a side stage (gen-guides' "side": a branch on another varp split at its own progress checks): the
            # good and the evil side of Hazeel Cult both have a stage at progress 4, told apart by the journal only
            side = st.get('side', False)
            if sv is not None and not side: sv = [v for v in sv if v not in covered]
            stages.append(sv)
            if not side: covered |= set(sv or [])
        # 'otherwise' = whatever the earlier stages didn't cover (in domain)
        stages = [sv if sv is not None else [v for v in domain if v not in covered] for sv in stages]
        if any(st.get('new_if') for st in q['stages']):
            stages = chained_stages(q['stages'], qvar, w.val, domain)
        def ent(kind, subj):
            k = 'npc' if 'npc' in kind or kind == 'ai_queue3' else 'loc' if 'loc' in kind else 'obj'
            i, pts, _ = ix.resolve(k, subj)
            return k, i, pts[:6]
        trans = []; seen = set()
        for t in w.found:
            froms = [v for v in domain if all(q_allows(g[1], g[2], qvar, w.val, v) for g in t['guards'] if g[0] == 'q')]
            for f in froms:
                to = f + t['rel'] if t['rel'] is not None else t['to']
                if to is None or to == f or to < f: continue  # resets / unknown / backwards
                kind, subj = t['trig']
                used = None
                # the used item of a *u trigger: subject 'npc' plus a last_useitem guard
                tk = (f, to, kind, subj, tuple(t['choices']), tuple(sorted(t['needs'].items())))
                if tk in seen: continue
                seen.add(tk)
                # qg: the path checks the progress varp (a death handler or a generic op that sets the varp whatever it
                # was "opens" from every value: General Khazard's kill at Fight Arena's stage 0)
                trans.append(dict(qg=any(g[0] == 'q' for g in t['guards']), frm=f, to=to, kind=kind, subj=subj, choices=t['choices'], needs=t['needs'], takes=t['takes'],
                                  gives=t['gives'], msgs=t['msgs'], guards=[g for g in t['guards'] if g[0] != 'q'], sets=t['sets']))
        # resolve subjects to ids + positions
        def _ent_unused(kind, subj):
            k = 'npc' if 'npc' in kind or kind == 'ai_queue3' else 'loc' if 'loc' in kind else 'obj'
            i = ix.name_id.get(k, {}).get(subj)
            return k, i, ix.pos(k, subj)[:6]
        for t in trans:
            k, i, pts = ent(t['kind'], t['subj']); t['ent'] = k; t['id'] = i; t['at'] = pts
        # a path with no choices beside siblings (same trigger, same from → to) that have them came through a dialogue
        # branch whose option text we couldn't resolve: the runner would click blindly, so drop it
        sib = collections.defaultdict(list)
        for t in trans: sib[(t['frm'], t['to'], t['kind'], t['subj'])].append(t)
        trans = [t for t in trans if t['choices'] or not any(u['choices'] for u in sib[(t['frm'], t['to'], t['kind'], t['subj'])])]
        for t in trans:
            k, i, pts = ent(t['kind'], t['subj']); t['ent'] = k; t['id'] = i; t['at'] = pts
            us = [g[1] for g in t['guards'] if g[0] == 'used']
            t['used'] = us[0] if us else None
        # quest-internal sources: handler paths (with the stages they're open at) that inv_add the obj
        qsrc = collections.defaultdict(list); qseen = set()
        for gv in w.gives:
            froms = [v for v in domain if all(q_allows(g[1], g[2], qvar, w.val, v) for g in gv['guards'] if g[0] == 'q')]
            kind, subj = gv['trig']
            k, i, pts = ent(kind, subj)
            us = [g[1] for g in gv['guards'] if g[0] == 'used']
            key = (gv['obj'], kind, subj, tuple(gv['choices']))
            if key in qseen or i is None or not froms: continue
            qseen.add(key)
            qsrc[gv['obj']].append(dict(how='quest', kind=kind, ent=k, subj=subj, id=i, at=pts, choices=gv['choices'],
                                        needs=gv['needs'], used=us[0] if us else None, frm=froms if len(froms) < len(domain) else None))
        def srcs(o): return qsrc.get(o, [])[:6] + sources(ix, o)
        # item sources for every needed obj (quest-internal first: the generic index has no stage knowledge)
        items = {}
        for t in trans:
            for o in list(t['needs']) + [g[1] for g in t['guards'] if g[0] == 'lacks']:
                if o in items: continue
                items[o] = srcs(o)
        for t in trans:
            if t.get('used') and t['used'] not in items: items[t['used']] = srcs(t['used'])
        # one level deeper: the items those sources need (the used item of a *u source, its needs)
        for _ in range(2):
            for o in list(items):
                for src in items[o]:
                    for o2 in ([src['used']] if src.get('used') else []) + list(src.get('needs', {})):
                        if o2 and o2 not in items: items[o2] = srcs(o2)
        objs = {o: ix.name_id['obj'].get(o) for o in items}
        # prerequisites: other quests whose progress varp this quest's handlers check (Holy Grail reads Merlin's
        # Crystal's, Eadgar's Ruse reads Druidic Ritual's and Troll Stronghold's): a fresh account sees the
        # "not yet" dialogue branch
        others = {q2['var'].lstrip('%'): id2 for id2, q2 in qj.items() if id2 != qid and q2['var'].startswith('%')}
        # the quest's own blocks only: the quest list / journal / cheat scripts read every quest's varp
        blob = ' '.join(json.dumps(ix.blocks[k][1]) for k in touching
                        if k[0] != 'if_button' and not re.search(r'/(general|_test|player|interfaces)/', ix.blocks[k][0]))
        requires = sorted({others[v] for v in re.findall(r'%(\w+)\s*(?:<=|>=|=|!|<|>)', blob) if v in others})
        graph[qid] = dict(var=qvar, done=done_v, stages=stages, trans=trans, items=items, objs=objs, requires=requires)
        # coverage: a transition is full when its target has an id + a position and every needed obj has a source
        held = lambda t: t['kind'].startswith('opheld')
        full = sum(1 for t in trans if t['id'] is not None and (t['at'] or held(t)) and all(items.get(o) for o in t['needs']))
        gaps = collections.Counter()
        for t in trans:
            if t['id'] is None: gaps['no-id'] += 1
            elif not t['at'] and not held(t): gaps['no-pos'] += 1
            for o in t['needs']:
                if not items.get(o): gaps['no-source:' + o] += 1
        # stages with no way forward (the last stage aside)
        nexts = {t['frm'] for t in trans}
        stuck = [i for i, sv in enumerate(stages[:-1]) if sv and not any(v in nexts for v in sv)]
        cov.append((qid, len(trans), full, stuck, gaps))
        graph[qid]['dead_stages'] = stuck
    out = a.out or os.path.join(HERE, '../data/quest-graph.json')
    json.dump(dict(quests=graph), open(out, 'w'), indent=0, default=list)
    tot_full = tot_part = tot_none = 0
    print(f'{"quest":22} trans full  dead-stages  gaps')
    for qid, n, full, stuck, gaps in cov:
        status = 'FULL' if n and full == n and not stuck else 'PART' if full else 'NONE'
        if status == 'FULL': tot_full += 1
        elif status == 'PART': tot_part += 1
        else: tot_none += 1
        print(f'{qid:22} {n:5} {full:4}  {",".join(map(str, stuck)) or "-":11}  {dict(gaps.most_common(3))} {status}')
    print(f'\nquests: {tot_full} fully resolved, {tot_part} partly, {tot_none} not; graph → {out}')

def sources(ix, o):
    s = []
    for npc, slot, inv in ix.shops.get(o, [])[:12]:
        i = ix.name_id['npc'].get(npc); pts = ix.pos('npc', npc)[:3]
        if i is not None and pts: s.append(dict(how='buy', npc=npc, id=i, slot=slot, at=pts))
    for npc in sorted(ix.drops.get(o, []))[:12]:
        i = ix.name_id['npc'].get(npc); pts = ix.pos('npc', npc)[:6]
        if i is not None and pts: s.append(dict(how='kill', npc=npc, id=i, at=pts))
    pts = ix.obj_spawns.get(o, [])
    if pts: s.append(dict(how='take', at=pts[:24]))
    # handlers that hand the obj out (milk a cow with a bucket, fill a jug at the sink, pick a bush, a dialogue)
    n = 0
    for kind, subj, used in ix.handler_gives().get(o, []):
        k = 'npc' if 'npc' in kind else 'loc' if 'loc' in kind else 'obj'
        i, pts, _ = ix.resolve(k, subj)
        if i is None or (not pts and not kind.startswith('opheld')) or (used and used == o): continue
        # an item op (identify a herb, open a bag): only with the item held
        needs = {subj: 1} if kind.startswith('opheld') and kind != 'opheldu' and k == 'obj' else {}
        s.append(dict(how=kind, subj=subj, ent=k, id=i, at=pts[:12], used=used, **({'needs': needs} if needs else {}))); n += 1
        if n >= 8: break
    return s

if __name__ == '__main__': main()
