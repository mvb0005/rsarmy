#!/usr/bin/env python3
"""Batch-run quest::auto (the compiled quest graph) over many quests on the LOCAL world and tabulate how far each gets.

Each quest gets a fresh account (a killed questbot stays "already logged in" for a while, so accounts are never
reused), staff level 2 (teleport mode + setup cheats), Steel-like stats and 300 coins, a time budget, and an early stop
when its stage hasn't moved for --stall seconds. Output: a markdown table (quest | stages reached | complete | blocker)
with the blocker's gap kind from bots/data/quest-graph.json.

  auto-batch.py [--quests a,b,c | --unspecced] [--parallel 10] [--budget 1200] [--stall 480] [--out docs/quest-auto-coverage.md]

LOCAL ENGINE ONLY (127.0.0.1:53594, the dev world): questbot refuses cheats against any other world.
"""
import argparse, json, os, re, sqlite3, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '../..'))
BOTS = os.path.join(ROOT, 'bots')
# the main checkout (worktrees have no server/): RSARMY_HOME, else ~/rsarmy
DB = os.path.join(os.environ.get('RSARMY_HOME', os.path.expanduser('~/rsarmy')), 'server/engine/db.sqlite')
# questbot adds the '::' itself (with it here they went out as '::::setstat' and were silently ignored: the first
# batch passes ran with 10 hp and 25 coins)
CHEATS = 'setstat attack 36|setstat strength 37|setstat defence 30|setstat hitpoints 38|give coins 300'

def hand_specs():
    src = open(os.path.join(BOTS, 'crates/swarm/src/quest/mod.rs')).read()
    block = src.split('pub const QUESTS: &[Quest] = &[')[1].split('];')[0]
    return set(re.findall(r'(\w+)::QUEST', block))

def staff(user):
    c = sqlite3.connect(DB); c.execute('update account set staffmodlevel=2 where username=?', (user,)); c.commit()

def account(qid, tag):
    return ('q' + tag + qid.replace('_', ''))[:12]

def questbot(args, log):
    exe = os.path.join(BOTS, 'target/release/questbot')
    return subprocess.Popen([exe, '--port', '53594', '--web-port', '18888'] + args, cwd=BOTS, stdout=open(log, 'w'), stderr=subprocess.STDOUT)

def stage_of(line):
    m = re.search(r'stage Some\((\d+)\)', line); return int(m[1]) if m else None

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--quests'); ap.add_argument('--unspecced', action='store_true')
    ap.add_argument('--parallel', type=int, default=10); ap.add_argument('--budget', type=int, default=1200)
    ap.add_argument('--stall', type=int, default=480); ap.add_argument('--tag', default='b')
    ap.add_argument('--out', default=os.path.join(ROOT, 'docs/quest-auto-coverage.md'))
    ap.add_argument('--logs', default=os.path.join(ROOT, '.tmp/batch'))
    a = ap.parse_args()
    graph = json.load(open(os.path.join(BOTS, 'data/quest-graph.json')))['quests']
    qj = json.load(open(os.path.join(BOTS, 'data/quests.json')))['quests']
    if a.quests: todo = a.quests.split(',')
    else:
        hs = hand_specs()
        todo = sorted(q for q in qj if q not in hs and q in graph)
    os.makedirs(a.logs, exist_ok=True)
    print(f'{len(todo)} quests, {a.parallel} at a time, budget {a.budget}s, stall {a.stall}s', flush=True)
    # 1. accounts: a probe login creates each, then staff level 2
    pending = list(todo); running = {}; results = {}
    def start(qid):
        user = account(qid, a.tag); log = os.path.join(a.logs, f'{qid}.log')
        pr = questbot(['--user', user, '--quest', f'auto:{qid}', '--probe'], log + '.probe'); pr.wait(timeout=120)
        staff(user)
        p = questbot(['--user', user, '--quest', f'auto:{qid}', '--teleport', '--cheats', CHEATS], log)
        running[qid] = dict(p=p, log=log, t0=time.time(), last_stage=None, last_change=time.time(), user=user)
    while pending or running:
        while pending and len(running) < a.parallel:
            qid = pending.pop(0)
            try: start(qid)
            except Exception as e: results[qid] = dict(err=str(e))
        time.sleep(15)
        for qid, r in list(running.items()):
            txt = open(r['log'], errors='replace').read()
            st = [stage_of(l) for l in txt.splitlines() if 'stage Some' in l]
            st = [s for s in st if s is not None]
            cur = max(st) if st else None
            if cur != r['last_stage']: r['last_stage'] = cur; r['last_change'] = time.time()
            done = re.search(r' COMPLETE \(', txt)
            over = time.time() - r['t0'] > a.budget; stalled = time.time() - r['last_change'] > a.stall
            if done or r['p'].poll() is not None or over or stalled:
                if r['p'].poll() is None: r['p'].terminate()
                results[qid] = summarize(qid, txt, graph[qid], bool(done), 'budget' if over else 'stall' if stalled else None, time.time() - r['t0'])
                del running[qid]
                print(f'{qid}: {results[qid]["row"]}', flush=True)
    write(a.out, todo, results)

def summarize(qid, txt, g, done, cut, secs):
    lines = txt.splitlines()
    st = [stage_of(l) for l in lines if 'stage Some' in l]; st = [s for s in st if s is not None]
    reached = max(st) if st else 0
    n = len(g['stages'])
    fails = [l.split('action failed: ', 1)[1] for l in lines if 'action failed: ' in l]
    last_plan = [l for l in lines if 'stage Some' in l]
    blocker = ''
    if not done:
        # the gap kind at the stage it stopped on: no open transition, no id/position, or a needed item without a source
        vals = g['stages'][reached] if reached < n else []
        out = [t for t in g['trans'] if t['frm'] in vals]
        if not out: gap = 'no transition out of this stage (dead stage)'
        elif all(t['id'] is None for t in out): gap = 'no id'
        elif all(not t['at'] and not t['kind'].startswith('opheld') for t in out): gap = 'no position (script-spawned?)'
        else:
            miss = sorted({o for t in out for o in t['needs'] if not g['items'].get(o)})
            gap = f'no source for {", ".join(miss[:3])}' if miss else 'runtime (see failure)'
        if g.get('requires') and gap.startswith('runtime'): gap = 'prerequisite quests not done: ' + ', '.join(g['requires'][:4])
        f = fails[-1][:90] if fails else (last_plan[-1].split('→', 1)[-1].strip()[:90] if last_plan else 'no login / no plan')
        blocker = f'{gap}; {f}' + (f' [{cut}]' if cut else '')
    row = f'{reached}/{n - 1} | {"yes" if done else "no"} | {blocker}'
    return dict(reached=reached, n=n, done=done, blocker=blocker, secs=int(secs), row=row)

def write(out, todo, results):
    rows = []
    for q in todo:
        r = results.get(q)
        if not r or 'err' in r: rows.append(f'| {q} | - | no | {r.get("err", "not run") if r else "not run"} |'); continue
        rows.append(f'| {q} | {r["reached"]}/{r["n"] - 1} | {"yes" if r["done"] else "no"} | {r["blocker"].replace("|", "/")} |')
    comp = sum(1 for r in results.values() if r.get('done'))
    part = sum(1 for r in results.values() if not r.get('done') and r.get('reached', 0) > 0)
    blk = sum(1 for r in results.values() if not r.get('done') and r.get('reached', 0) == 0)
    hdr = ['# quest::auto batch coverage', '',
           '> Generated by `bots/tools/auto-batch.py`: the compiled quest graph (`bots/tools/gen-quest-graph.py` →',
           '> `bots/data/quest-graph.json`) run by `quest::auto` on the local world, teleport mode, fresh accounts with',
           '> Steel-like stats (attack 36, strength 37, defence 30, hitpoints 38) and 300 coins. Stages are journal stages',
           '> (quests.json order); "reached" is the highest stage seen. Blocker = the gap kind at that stage, then the last',
           '> failed action (or the last planned step); [budget] / [stall] = cut by the time budget / no stage change.', '',
           f'**{comp} complete, {part} partial (some stages), {blk} blocked at stage 0** of {len(todo)} quests.', '',
           '| quest | stages reached | complete | blocker |', '|---|---|---|---|']
    open(out, 'w').write('\n'.join(hdr + rows) + '\n')
    print(f'→ {out}: {comp} complete, {part} partial, {blk} blocked')

if __name__ == '__main__': main()
