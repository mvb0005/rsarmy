#!/usr/bin/env python3
"""Combat training model (docs/COMBAT.md, "Training plan from a fresh account").

Uses the engine's own melee formulas (content skill_combat: player_combat_stat.rs2 +8 and style bonus, npc +9,
roll = effective * (bonus + 64), max hit = (roll + 320) / 640, hit = randominc(att) > randominc(def)), every npc's config,
its map spawns and multiway.csv. CAL = 0.8 scales modelled DPS to the duels logged in .tui/rcarmy.log (model 1,334 xp/h vs
1,364 measured at att/str 0-4, 4,007 vs ~4,500 at ~10). Prints, per stat tier: the best monster sites (per-bot xp/h,
bots a site absorbs before respawns bind, the site's xp/h ceiling, hp lost per hour), then the Duel Arena rate.

    python3 bots/tools/combat-model.py
"""
import re,glob,collections,json,sys,os
C=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','server','content')
os.chdir(C)
def p(a,d): return a/(2*(d+1)) if a<d else 1-(d+2)/(2*(a+1))
def parse(globpat):
    out={}
    for f in glob.glob(globpat,recursive=True):
        cur=None
        for l in open(f,errors='ignore'):
            m=re.match(r'\[(\w+)\]\s*$',l)
            if m: cur=m.group(1); out.setdefault(cur,{}); continue
            if not cur: continue
            m=re.match(r'param=(\w+),(.+)',l.strip())
            if m: out[cur][m.group(1)]=m.group(2); continue
            if '=' in l: k,v=l.strip().split('=',1); out[cur].setdefault(k,v)
    return out
npcs=parse('scripts/**/*.npc'); objs=parse('scripts/**/*.obj')
hunts=parse('scripts/**/*.hunt')
def ip(d,k,dflt=0):
    try: return int(d.get(k,dflt))
    except: return dflt
id2name={int(a):b for a,b in (l.strip().split('=',1) for l in open('pack/npc.pack'))}
multi=set()
for l in open('maps/multiway.csv'):
    m=re.match(r'(\d+)_(\d+)_(\d+)_(\d+)_(\d+)',l.strip())
    if m:
        lv,mx,mz,lx,lz=map(int,m.groups()); multi.add((lv,(mx*64+lx)//8,(mz*64+lz)//8))
sp=collections.defaultdict(list)
for f in glob.glob('maps/m*_*.jm2'):
    mx,mz=map(int,re.findall(r'm(\d+)_(\d+)',f)[0]);sec=None
    for l in open(f):
        if l.startswith('===='): sec=l.strip(); continue
        if sec=='==== NPC ====':
            m=re.match(r'(\d+) (\d+) (\d+): (\d+)',l)
            if m:
                lv=int(m[1]);x=mx*64+int(m[2]);z=mz*64+int(m[3]); sp[id2name.get(int(m[4]),'?')].append((lv,x,z))
def wsum(names,key): return sum(ip(objs.get(n,{}),key) for n in names)
ARM={'none':[], 'iron':['iron_full_helm','iron_platebody','iron_platelegs','iron_kiteshield'],
     'mithril':['mithril_full_helm','mithril_platebody','mithril_platelegs','mithril_kiteshield'],
     'adamant':['adamant_full_helm','adamant_platebody','adamant_platelegs','adamant_kiteshield']}
TIERS=[('T1 1/1/1 bronze sword',1,1,1,10,'bronze_sword','none'),
       ('T10 10/10/1 iron scim',10,10,1,12,'iron_scimitar','none'),
       ('T20 20/20/20 steel scim+iron',20,20,20,20,'steel_scimitar','iron'),
       ('T30 30/30/30 mith scim+mith',30,30,30,30,'mithril_scimitar','mithril'),
       ('T40 40/40/40 addy lsword+addy',40,40,40,40,'adamant_longsword','adamant')]
CAL=0.8; WALK=3.0
def tier_vs(t,n):
    name,a,s,d,hpl,wep,arm=t
    wo=objs.get(wep,{}); spd=ip(wo,'attackrate',4)
    best=None
    for typ in ('stab','slash','crush'):
        ab=ip(wo,typ+'attack'); ar=(a+8)*(ab+64); dr=(ip(n,'defence',1)+9)*(ip(n,typ+'defence')+64)
        mx=int(((s+8+3)*(ip(wo,'strengthbonus')+64)+320)/640)
        dps=p(ar,dr)*mx/2/(spd*0.6)*CAL
        if not best or dps>best[0]: best=(dps,typ)
    dps=best[0]; hp=ip(n,'hitpoints',1)
    kill=hp/dps if dps>0 else 1e9
    # npc on us
    dt=n.get('damagetype','^crush_style').strip('^').replace('_style','')
    if dt not in('stab','slash','crush'): dt='crush'
    nar=(ip(n,'attack',1)+9)*(ip(n,'attackbonus')+64); nmx=int(((ip(n,'strength',1)+9)*(ip(n,'strengthbonus')+64)+320)/640)
    pdef=(d+8)*(wsum(ARM[arm],dt+'defence')+64)
    taken=p(nar,pdef)*nmx/2/(ip(n,'attackrate',4)*0.6)
    return dps,kill,taken
rows=[]
for nm,n in npcs.items():
    if n.get('op2','')!='Attack': continue
    hp=ip(n,'hitpoints',0)
    if hp<8: continue
    pts=[q for q in sp.get(nm,[])]
    if len(pts)<3: continue
    # largest cluster (64x64 box)
    cl=collections.Counter((lv,x//48,z//48) for lv,x,z in pts)
    (lv,cx,cz),cn=cl.most_common(1)[0]
    cpts=[q for q in pts if (q[0],q[1]//48,q[2]//48)==(lv,cx,cz)]
    mx_=sum(q[1] for q in cpts)//cn; mz_=sum(q[2] for q in cpts)//cn
    mfrac=sum(1 for q in cpts if (q[0],q[1]//8,q[2]//8) in multi)/cn
    hm=n.get('huntmode','')
    h=hunts.get(hm,{})
    agg='-' if not hm or h.get('type')!='player' else ('ALWAYS' if h.get('check_nottoostrong')=='off' else f"<={2*ip(n,'vislevel')}cb")
    wild = 2944<=mx_<3392 and 3520<=mz_<4000
    resp=ip(n,'respawnrate',100)*0.6
    rows.append(dict(nm=nm,lvl=n.get('vislevel'),hp=hp,att=ip(n,'attack',1),df=ip(n,'defence',1),resp=resp,spawns=cn,at=(mx_,mz_,lv),multi=round(mfrac,2),agg=agg,wild=wild,n=n))
res={}
for t in TIERS:
    out=[]
    for r in rows:
        dps,kill,taken=tier_vs(t,r['n'])
        cyc=kill+WALK
        bot_xph=r['hp']*5.33*3600/cyc
        cap = r['spawns'] if r['multi']<0.5 else r['spawns']  # bots absorbed (single): spawns*kill/(kill+resp)
        absorb = r['spawns']*cyc/(cyc+r['resp']) if r['multi']<0.5 else 99
        site_xph = r['spawns']*r['hp']*5.33*3600/(r['resp']+kill)
        food = taken*kill*3600/cyc  # hp lost per hour fighting
        out.append(dict(r, n=None, dps=dps, kill=kill, bot_xph=bot_xph, absorb=absorb, site_xph=site_xph, food=food))
    res[t[0]]=out

for t in TIERS:
    v=[x for x in res[t[0]] if x['food']<400 and x['kill']<180]
    v.sort(key=lambda x:-x['bot_xph'])
    print('==',t[0])
    for x in v[:12]:
        print(f"  {x['nm']:26s} lvl{x['lvl']:>4} hp{x['hp']:3d} resp{x['resp']:4.0f}s n{x['spawns']:3d} at {x['at']} multi {x['multi']:.1f} agg {x['agg']:7s}{' WILD' if x['wild'] else ''} | kill {x['kill']:5.1f}s bot {x['bot_xph']:6.0f}/h absorb {x['absorb']:4.1f} site {x['site_xph']:6.0f}/h food {x['food']:3.0f}hp/h")
    name,a,s,d,hpl,wep,arm=t
    w=objs.get(wep,{}); spd=ip(w,'attackrate',4)
    for opd in sorted({1,d}):
        ar=(a+8)*(ip(w,'slashattack')+64); dr=(opd+8)*64
        mx=int(((s+8+3)*(ip(w,'strengthbonus')+64)+320)/640)
        dps=p(ar,dr)*mx/2/(spd*0.6)*CAL
        print(f"  DUEL vs naked partner def {opd:2d}: hit {p(ar,dr):.2f} max {mx} -> {5.33*dps*3600*0.8:6.0f} xp/h per bot (80% of the time fighting, logged)")


