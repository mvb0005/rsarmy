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
// ALTAR_SITE=body: the Body Altar (docs/BODY.md; crafter on the altar's approach tile 2523,4833) → "_altar_queue_body"
const BODY = process.env.ALTAR_SITE === 'body';
const CRAFTER: P = BODY ? [2523, 4833] : [2842, 4833];
const ALTAR = BODY ? { x: 2524, z: 4831, w: 3, l: 3 } : { x: 2843, z: 4833, w: 3, l: 3 };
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
// A spiral: ring 1 around the altar starting beside the crafter and heading toward the portal (south, then east,
// north, west: counter-clockwise), then ring 2 the same way, then ring 3. Each ring ends next to where the next one
// starts, so moving up the queue is always one step to an adjacent tile.
const cx = ALTAR.x + (ALTAR.w - 1) / 2, cz = ALTAR.z + (ALTAR.l - 1) / 2;
const a0 = Math.atan2(CRAFTER[1] - cz, CRAFTER[0] - cx); // the crafter's side (west)
// from the crafter toward the portal: west → south → east → north (angle increasing from the west, x right / z up)
const sweep = (p: P) => { let a = Math.atan2(p[1] - cz, p[0] - cx) - a0; while (a <= 0) a += 2 * Math.PI; while (a > 2 * Math.PI) a -= 2 * Math.PI; return a; };
// Ring 1 touches the 3x3 collision footprint, but the altar MODEL overhangs it: bots there look like they stand inside
// the stone. Only tile 0 (beside the crafter, on its own side, toward the portal) is in ring 1; the spiral starts at ring 2.
// Body: the ferries arrive from the north (2523,4838), so tile 0 is directly north of the crafter and each ring runs
// clockwise from there (user, 2026-11-16: from the south tile the next trader walked round the crafter, who moved to trade)
const DIR = BODY ? 1 : -1; // ring start: north (+z) for body, south for air
const TILE0: P = [CRAFTER[0], CRAFTER[1] + DIR];
const tiles: P[] = [TILE0];
// each ring starts straight south of the crafter (in line behind tile 0, toward the portal) and runs east, north, west
for (const r of [2, 3, 4]) {
    const start: P = [CRAFTER[0], CRAFTER[1] + DIR * r];
    const s0 = Math.atan2(start[1] - cz, start[0] - cx);
    // air: counter-clockwise (south → east → north); body: clockwise (north → east → south)
    const sw = (p: P) => { let a = BODY ? s0 - Math.atan2(p[1] - cz, p[0] - cx) : Math.atan2(p[1] - cz, p[0] - cx) - s0; while (a < -1e-9) a += 2 * Math.PI; return a; };
    tiles.push(...ring(r).filter(p => dist.has(key(p)) && key(p) !== key(CRAFTER)).sort((a, b) => sw(a) - sw(b)));
}
const gaps = tiles.slice(1).filter((p, i) => Math.max(Math.abs(p[0] - tiles[i][0]), Math.abs(p[1] - tiles[i][1])) > 1).length;
console.log(`spiral: ${tiles.length} tiles, ${gaps} non-adjacent steps (blocked tiles skipped)`);
const rp = path.join(root, 'bots/data/routes.json');
const routes = JSON.parse(fs.readFileSync(rp, 'utf8'));
routes[BODY ? '_altar_queue_body' : '_altar_queue'] = tiles;
fs.writeFileSync(rp, JSON.stringify(routes, null, 1));
process.exit(0);
