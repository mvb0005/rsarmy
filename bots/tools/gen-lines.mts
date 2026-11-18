// Lines: where bots stand while they wait their turn at a desk, the way the RC army waits round the altar
// (gen-altar-queue.mts). Each line is an ordered list of walkable tiles: tile 0 is the head (next to whoever serves the
// line), and every next tile is one step from the one before when the room allows, so moving up the line is one step.
// Position k in the line stands on tile k (swarm::line). Definitions: bots/data/fleet-routes-def.json "lines":
//   { "<name>": { "via": [[x, z], ...] } }   a drawn line: straight (orthogonal) runs between the waypoints, every step
//                                              engine-checked (user, 2026-11-17: straight out of the door, round the building)
//   { "<name>": { "head": [x, z], "box": [x0, z0, x1, z1], "skip": [[x, z], ...] } }   fill a room from the head
//   (level 0; skip = keep free)
// Output: bots/data/fleet-routes.json "_lines": { "<name>": [[x, z], ...] }. Run: scripts/gen-routes.sh fleet (runs this last)
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const eng = path.join(root, 'server/engine');
const imp = (p: string) => import(path.join(eng, 'src', p));
const World = (await imp('engine/World.ts')).default;
const rsmodMod = await imp('engine/routefinder/index.ts');
const rsmod = rsmodMod.default;
const { CollisionType } = rsmodMod;
World.reload();
World.gameMap.init();

type P = [number, number];
const key = (p: P) => `${p[0]},${p[1]}`;
function stepOk(a: P, b: P): boolean {
    const r: Uint32Array = rsmod.findPath(0, a[0], a[1], b[0], b[1], 1, 1, 1, 0, -1, false, 0, 4, CollisionType.NORMAL);
    return r.length === 1 && ((r[0] >> 14) & 0x3fff) === b[0] && (r[0] & 0x3fff) === b[1];
}
const DIRS: P[] = [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]];

const defPath = path.join(root, 'bots/data/fleet-routes-def.json');
const outPath = path.join(root, 'bots/data/fleet-routes.json');
const defs: Record<string, { via?: P[]; head: P; box: [number, number, number, number]; skip?: P[] }> = JSON.parse(fs.readFileSync(defPath, 'utf8')).lines ?? {};
const out = JSON.parse(fs.readFileSync(outPath, 'utf8'));
const lines: Record<string, P[]> = {};
let fails = 0;
for (const [name, d] of Object.entries(defs)) {
    if (d.via) {
        const tiles: P[] = [d.via[0]];
        let bad = '';
        for (let i = 1; i < d.via.length && !bad; i++) {
            const [a, b] = [d.via[i - 1], d.via[i]];
            if (a[0] !== b[0] && a[1] !== b[1]) { bad = `segment ${key(a)} → ${key(b)} isn't straight`; break; }
            const sx = Math.sign(b[0] - a[0]), sz = Math.sign(b[1] - a[1]);
            let c: P = a;
            while (key(c) !== key(b)) {
                const n: P = [c[0] + sx, c[1] + sz];
                if (!stepOk(c, n)) { bad = `can't step ${key(c)} → ${key(n)}`; break; }
                tiles.push(n); c = n;
            }
        }
        if (bad) { console.log(`FAIL line ${name}: ${bad}`); fails++; continue; }
        lines[name] = tiles;
        console.log(`ok   line ${name}: ${tiles.length} tiles drawn from ${key(tiles[0])} to ${key(tiles[tiles.length - 1])}`);
        continue;
    }
    const [x0, z0, x1, z1] = d.box;
    const skip = new Set((d.skip ?? []).map(key));
    const inBox = (p: P) => p[0] >= x0 && p[0] <= x1 && p[1] >= z0 && p[1] <= z1 && !skip.has(key(p));
    // walking distance from the head, inside the box
    const dist = new Map<string, number>([[key(d.head), 0]]);
    const q: P[] = [d.head];
    while (q.length) {
        const c = q.shift()!;
        for (const [dx, dz] of DIRS) {
            const n: P = [c[0] + dx, c[1] + dz];
            if (dist.has(key(n)) || !inBox(n) || !stepOk(c, n)) continue;
            dist.set(key(n), dist.get(key(c))! + 1); q.push(n);
        }
    }
    // chain from the head through every tile (Warnsdorff: step to the unused neighbour with the fewest unused
    // neighbours of its own, so corners get filled on the way instead of stranded); ties: nearer the head, orthogonal
    // first. A gap (a non-adjacent step) only when boxed in.
    const left = new Map([...dist.entries()].filter(([k]) => k !== key(d.head)).map(([k, v]) => [k, v]));
    const tiles: P[] = [d.head];
    let gaps = 0;
    const onward = (p: P) => DIRS.filter(([dx, dz]) => { const n: P = [p[0] + dx, p[1] + dz]; return left.has(key(n)) && stepOk(p, n); }).length;
    while (left.size) {
        const c = tiles[tiles.length - 1];
        let next: P | null = null, best = Infinity;
        for (const [dx, dz] of DIRS) {
            const n: P = [c[0] + dx, c[1] + dz];
            const v = left.get(key(n));
            if (v === undefined || !stepOk(c, n)) continue;
            left.delete(key(n)); const deg = onward(n); left.set(key(n), v);
            const score = deg * 1000 + v * 2 + (dx !== 0 && dz !== 0 ? 1 : 0);
            if (score < best) { best = score; next = n; }
        }
        if (!next) { gaps++; const [k] = [...left.entries()].sort((a, b) => a[1] - b[1])[0]; next = k.split(',').map(Number) as P; }
        tiles.push(next); left.delete(key(next));
    }
    if (tiles.length < 2) { console.log(`FAIL line ${name}: head ${key(d.head)} has no walkable tiles round it`); fails++; continue; }
    lines[name] = tiles;
    console.log(`ok   line ${name}: ${tiles.length} tiles from ${key(d.head)}, ${gaps} gaps`);
}
out._lines = lines;
// boats (gen-fleet-sites.py BOATS → nav.rs boat edges): copied through unchanged
out._boats = JSON.parse(fs.readFileSync(defPath, 'utf8')).boats ?? [];
fs.writeFileSync(outPath, JSON.stringify(out, null, 1) + '\n');
process.exit(fails ? 1 : 0);
