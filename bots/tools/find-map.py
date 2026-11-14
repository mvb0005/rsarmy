#!/usr/bin/env python3
"""Find locs/NPCs by id in content/maps/*.jm2 (absolute coords). Usage:
  find-map.py loc 2452 2478    |  find-map.py npc 741 300    |  find-map.py loc 1276 --near 3222,3218 --radius 40
jm2 sections: ==== LOC ==== lines 'level lx lz: id shape [angle]'; ==== NPC ==== lines 'level lx lz: id'."""
import os, re, sys
root = os.path.join(os.path.dirname(__file__), '../../server/content/maps')
kind = sys.argv[1].upper(); ids = set(); near = None; radius = 10**9
args = sys.argv[2:]; i = 0
while i < len(args):
    if args[i] == '--near': near = tuple(map(int, args[i+1].split(','))); i += 2
    elif args[i] == '--radius': radius = int(args[i+1]); i += 2
    else: ids.add(int(args[i])); i += 1
for fn in sorted(os.listdir(root)):
    m = re.match(r'm(\d+)_(\d+)\.jm2$', fn)
    if not m: continue
    bx, bz = int(m[1]) * 64, int(m[2]) * 64
    sec = None
    for line in open(os.path.join(root, fn)):
        if line.startswith('===='): sec = line.strip('= \n'); continue
        if sec != kind or ':' not in line: continue
        a, b = line.split(':', 1)
        lvl, lx, lz = map(int, a.split()); parts = b.split()
        if int(parts[0]) not in ids: continue
        x, z = bx + lx, bz + lz
        if near and max(abs(x - near[0]), abs(z - near[1])) > radius: continue
        print(f"{kind.lower()} {parts[0]} level={lvl} x={x} z={z} extra={' '.join(parts[1:])}")
