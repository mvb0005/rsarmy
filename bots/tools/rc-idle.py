#!/usr/bin/env python3
"""Idle ticks between the crafter's trades, by cause (rc-army skill, "Measure xp/h honestly").

  kubectl --context rsarmy -n rsarmy exec swarm-rc-0 -c rcarmy -- sh -c \\
    'grep -aE "RATE |TT |→ crafter" /app/.tui/metrics/events-YYYYMMDD.jsonl' > /tmp/ev.jsonl
  bots/tools/rc-idle.py /tmp/ev.jsonl <t0 epoch> <t1 epoch> [-v]

Per trade it pairs the TT line (cycle ms), the RATE line (craft/open/close/cycle ticks) and the "→ crafter" line
("N s from pick": when the desk picked the partner, i.e. whether a ferry was already waiting). Buckets:
  event(>30)   a hole over 30 ticks (random event, failed hand-over, stall): read the log around it
  close>2      the confirm took 3+ ticks (login order: the giver is read after the crafter)
  craft>1      the craft click landed late
  open slow, pick late   no ferry in the altar when the last trade closed: supply
  open slow, pick early  a ferry waited but the requests went out late: timing
"""
import json, re, collections, sys

path, t0, t1 = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
ev = []
for l in open(path):
    if l.startswith('/app'): l = l.split(':', 1)[1]
    try: e = json.loads(l)
    except ValueError: continue
    if t0 <= e['t'] < t1 and (e['msg'].startswith(('RATE ', 'TT ')) or '→ crafter:' in e['msg']): ev.append(e)
ev.sort(key=lambda e: e['t'])
rows, cur = [], {}
for e in ev:
    m = e['msg']
    if m.startswith('TT '): cur = {'tot': int(re.search(r'cycle (\d+) ms', m).group(1)), 'tt': m}
    elif m.startswith('RATE '):
        g = re.search(r'craft (\d+)t · open (\d+)t · close (\d+)t · cycle (\d+)t', m); cur['r'] = tuple(map(int, g.groups()))
    elif '→ crafter:' in m and 'r' in cur and 'tot' in cur:
        pk = float(re.search(r'\(([\d.]+) s from pick', m).group(1))
        rows.append((cur['r'], round((cur['tot'] - pk * 1000) / 600, 1), m.split(' →')[0], cur['tt'])); cur = {}
n = len(rows); T = sum(r[0][3] for r in rows) or 1
print(f'trades {n}, {n / ((t1 - t0) / 3600):.0f}/h; cycle ticks {T}, idle {T - 8 * n} = {(T - 8 * n) / T * 100:.2f}%')
b, idle = collections.Counter(), collections.Counter()
for r, pa, p, _ in rows:
    if r[3] == 8: continue
    cat = 'event(>30)' if r[3] > 38 else 'close>2' if r[2] > 2 and r[1] == 5 else 'craft>1' if r[0] > 1 else ('open slow, pick late' if pa > 2.5 else 'open slow, pick early')
    b[cat] += 1; idle[cat] += r[3] - 8
for k in b: print(f'  {k}: {b[k]} trades, {idle[k]} ticks = {idle[k] / T * 100:.2f}%')
if '-v' in sys.argv:
    for r, pa, p, tt in rows:
        if r[3] != 8: print(r, pa, p, tt[14:220])
