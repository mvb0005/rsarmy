#!/usr/bin/env python3
"""Run-energy model of bot loops (docs/CURRICULUM.md). Usage: python3 bots/tools/energy-sim.py"""
# Player.updateEnergy (engine Player.ts:701) + bot hysteresis (exec.rs:146: off <10%, on >=40%)
def sim(legs, agi, kg=2.3, cycles=200, lo=10, hi=40, smart=False):
    e, run, t = 10000, True, 0
    regen = agi//6 + 8; loss = int(67 + 67*min(kg,64)/64)
    times=[]
    for c in range(cycles):
        start=t
        for kind, n in legs:
            if kind=='idle':
                for _ in range(n): e=min(e+regen,10000); t+=1
            else:
                left=n
                while left>0:
                    pct=e//100
                    if smart:
                        # run only if enough energy to... simple: run whenever >= loss
                        run = e>=loss
                    else:
                        if pct<lo: run=False
                        elif pct>=hi: run=True
                    if run and left>=2 and e>0:
                        e=max(e-loss,0); left-=2
                    else:
                        e=min(e+regen,10000); left-=1
                    t+=1
        times.append(t-start)
    return sum(times[50:])/len(times[50:])
loops = {
 'body ferry (Edgeville bank<->body ruins 46+46, ~12 idle)': [('walk',46),('idle',6),('walk',46),('idle',6)],
 'air BankFerry (Fal east<->air ruins 65+65, ~12 idle)': [('walk',65),('idle',6),('walk',65),('idle',6)],
 'courier (Varrock east<->Falador east 240+240, ~10 idle)': [('walk',240),('idle',5),('walk',240),('idle',5)],
}
for name,legs in loops.items():
    print(name)
    base=None
    for agi in (1,10,30,50,70,99):
        a=sim(legs,agi); s=sim(legs,agi,smart=True)
        base=base or a
        print(f"  agi {agi:2}: {a:6.1f} ticks/cycle (hysteresis)  {s:6.1f} (run-when-able)  vs agi1: {100*(base-a)/base:4.1f}% faster")
    allrun=sum(n/2 if k=='walk' else n for k,n in legs)
    print(f"  infinite energy: {allrun:.1f} ticks/cycle")
