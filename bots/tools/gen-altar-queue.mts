// Queue tiles inside the Air Altar, wrapping around the altar: ring 1 (touching the 3x3 altar) then ring 2, each ordered
// by walking distance from the crafter's tile (2842,4833, the altar's approach tile). Only tiles the engine's
// collision map lets you walk to. Merged into bots/data/routes.json as "_altar_queue": [[x, z], ...]; index 0 is
// the tile next to the crafter where the current trade partner stands. Run: scripts/gen-routes.sh queue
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
const CRAFTER: P = [2842, 4833];
const ALTAR = { x: 2843, z: 4833, w: 3, l: 3 };
const key = (p: P) => `${p[0]},${p[1]}`;
function stepOk(a: P, b: P): boolean {
    const r: Uint32Array = rsmod.findPath(0, a[0], a[1], b[0], b[1], 1, 1, 1, 0, -1, false, 0, 4, CollisionType.NORMAL);
    return r.length === 1 && ((r[0] >> 14) & 0x3fff) === b[0] && (r[0] & 0x3fff) === b[1];
}
// BFS walking distance from the crafter's tile
const dist = new Map<string, number>([[key(CRAFTER), 0]]);
const q: P[] = [CRAFTER];
while (q.length) {
    const c = q.shift()!;
    for (const [dx, dz] of [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]]) {
        const n: P = [c[0] + dx, c[1] + dz];
        if (dist.has(key(n)) || Math.abs(n[0] - CRAFTER[0]) > 12 || Math.abs(n[1] - CRAFTER[1]) > 12) continue;
        if (!stepOk(c, n)) continue;
        dist.set(key(n), dist.get(key(c))! + 1); q.push(n);
    }
}
// Chebyshev ring r around the altar block
const ring = (r: number): P[] => {
    const out: P[] = [];
    for (let x = ALTAR.x - r; x < ALTAR.x + ALTAR.w + r; x++) for (let z = ALTAR.z - r; z < ALTAR.z + ALTAR.l + r; z++) {
        const dx = x < ALTAR.x ? ALTAR.x - x : x >= ALTAR.x + ALTAR.w ? x - (ALTAR.x + ALTAR.w - 1) : 0;
        const dz = z < ALTAR.z ? ALTAR.z - z : z >= ALTAR.z + ALTAR.l ? z - (ALTAR.z + ALTAR.l - 1) : 0;
        if (Math.max(dx, dz) === r) out.push([x, z]);
    }
    return out;
};
// 1) the line from the crafter toward the portal (the entry tile 2841,4830, where everyone arrives): a shortest path
const ENTRY: P = [2841, 4830];
const line: P[] = [];
for (let c = ENTRY; key(c) !== key(CRAFTER); ) {
    line.unshift(c);
    const d = dist.get(key(c))!;
    let next: P | null = null;
    for (const [dx, dz] of [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]]) {
        const n: P = [c[0] + dx, c[1] + dz];
        if (dist.get(key(n)) === d - 1 && stepOk(n, c)) { next = n; break; }
    }
    if (!next) break;
    c = next;
}
// 2) then wrap around the outside of the altar (rings 2 and 3), starting from the portal end
const fromEntry = new Map<string, number>([[key(ENTRY), 0]]);
{ const q2: P[] = [ENTRY]; while (q2.length) { const c = q2.shift()!; for (const [dx, dz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { const n: P = [c[0] + dx, c[1] + dz]; if (!dist.has(key(n)) || fromEntry.has(key(n))) continue; fromEntry.set(key(n), fromEntry.get(key(c))! + 1); q2.push(n); } } }
const used = new Set([key(CRAFTER), ...line.map(key)]);
const outside = [...ring(2), ...ring(3)].filter(p => dist.has(key(p)) && !used.has(key(p)))
    .sort((a, b) => (fromEntry.get(key(a)) ?? 999) - (fromEntry.get(key(b)) ?? 999));
const tiles: P[] = [...line, ...outside];
console.log(`line to portal: ${line.map(key).join(' ')}`);
console.log(`altar queue: ${tiles.length} tiles; first ${tiles.slice(0, 6).map(key).join(' ')}`);
const rp = path.join(root, 'bots/data/routes.json');
const routes = JSON.parse(fs.readFileSync(rp, 'utf8'));
routes['_altar_queue'] = tiles;
fs.writeFileSync(rp, JSON.stringify(routes, null, 1));
process.exit(0);
