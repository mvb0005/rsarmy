// Solve the Mysterious Old Man's maze random event (mapzone 0_45_71) with the ENGINE's collision map.
// Maze doors (loc 3628-3632, category macro_maze_wall_door) are one-way: param approach_direction 0 = either side,
// 1 = only from the door's own tile, 2 = only from the far side (content: macro_event_maze.rs2 + ~check_axis).
// Opening one teleports the player through it. BFS over tiles: plain steps checked with the engine pathfinder
// (doors closed), door crossings allowed per approach_direction. One route per start tile (enum macro_maze_teleports)
// to the Strange shrine (loc 3634, 3x3 at 2911,4575) → merged into bots/data/routes.json as maze_<n>.
// Run: scripts/gen-routes.sh maze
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
const LocType = (await imp('cache/config/LocType.ts')).default;
World.reload();
World.gameMap.init();

type P = [number, number];
const BX = 45 * 64, BZ = 71 * 64;
const STARTS: P[] = [[BX + 11, BZ + 53], [BX + 53, BZ + 53], [BX + 53, BZ + 11], [BX + 11, BZ + 11]];
const SHRINE = { id: 3634, x: 2911, z: 4575 };
const APPROACH_DIR: Record<number, number> = { 3628: 0, 3629: 1, 3630: 2, 3631: 2, 3632: 1 };

// maze doors from the map file
type Door = { id: number; x: number; z: number; angle: number };
const doors: Door[] = [];
let sec = '';
for (const line of fs.readFileSync(path.join(root, 'server/content/maps/m45_71.jm2'), 'utf8').split('\n')) {
    if (line.startsWith('====')) { sec = line.replace(/=/g, '').trim(); continue; }
    if (sec !== 'LOC' || !line.includes(':')) continue;
    const [a, b] = line.split(':');
    const [level, lx, lz] = a.trim().split(/\s+/).map(Number);
    const [id, , angle = 0] = b.trim().split(/\s+/).map(Number);
    if (level === 0 && id in APPROACH_DIR) doors.push({ id, x: BX + lx, z: BZ + lz, angle });
}
console.log(`maze: ${doors.length} doors`);
const OFF: P[] = [[-1, 0], [0, 1], [1, 0], [0, -1]]; // wall angle 0=west 1=north 2=east 3=south

const key = (p: P) => `${p[0]},${p[1]}`;
function stepOk(a: P, b: P): boolean {
    const r: Uint32Array = rsmod.findPath(0, a[0], a[1], b[0], b[1], 1, 1, 1, 0, -1, false, 0, 4, CollisionType.NORMAL);
    if (r.length !== 1) return false;
    return ((r[0] >> 14) & 0x3fff) === b[0] && (r[0] & 0x3fff) === b[1];
}
// door crossings: from tile → (to tile, door)
const doorEdges = new Map<string, { to: P; door: Door }[]>();
for (const d of doors) {
    const own: P = [d.x, d.z], far: P = [d.x + OFF[d.angle][0], d.z + OFF[d.angle][1]];
    const dir = APPROACH_DIR[d.id];
    const add = (f: P, t: P) => { const k = key(f); if (!doorEdges.has(k)) doorEdges.set(k, []); doorEdges.get(k)!.push({ to: t, door: d }); };
    if (dir === 0 || dir === 1) add(own, far); // player on the door's tile: check_axis = true
    if (dir === 0 || dir === 2) add(far, own);
}
const t = LocType.get(SHRINE.id);
const atShrine = (p: P) => rsmod.reached(0, p[0], p[1], SHRINE.x, SHRINE.z, t.width, t.length, 1, 0, 10, t.forceapproach);

const out: Record<string, unknown> = {};
STARTS.forEach((s, n) => {
    const prev = new Map<string, { from: string; door?: Door }>();
    const q: P[] = [s]; prev.set(key(s), { from: '' });
    let goal: P | null = null;
    while (q.length && !goal) {
        const c = q.shift()!;
        if (atShrine(c)) { goal = c; break; }
        const nb: { to: P; door?: Door }[] = OFF.map(o => ({ to: [c[0] + o[0], c[1] + o[1]] as P })).filter(e => stepOk(c, e.to));
        nb.push(...(doorEdges.get(key(c)) ?? []));
        for (const e of nb) {
            if (e.to[0] < BX || e.to[0] >= BX + 64 || e.to[1] < BZ || e.to[1] >= BZ + 64 || prev.has(key(e.to))) continue;
            prev.set(key(e.to), { from: key(c), door: e.door }); q.push(e.to);
        }
    }
    if (!goal) { console.log(`FAIL maze_${n} from ${s}`); return; }
    // walk back: tiles + door crossings
    const chain: { p: P; door?: Door }[] = [];
    for (let k = key(goal); k; ) { const e = prev.get(k)!; chain.unshift({ p: k.split(',').map(Number) as P, door: e.door }); k = e.from; }
    // steps: before each door, walk to the exact tile on the correct side, then the door (teleports us through)
    const steps: unknown[] = [];
    for (let i = 1; i < chain.length; i++) {
        if (chain[i].door) { steps.push({ walk: chain[i - 1].p }); steps.push({ door: { id: chain[i].door!.id, x: chain[i].door!.x, z: chain[i].door!.z } }); steps.push({ walk: chain[i].p }); }
    }
    steps.push({ walk: goal });
    out[`maze_${n}`] = { ok: true, level: 0, from: s, target: goal, steps, exact_doors: true };
    console.log(`ok   maze_${n}: ${chain.length} tiles, ${steps.filter((x: any) => x.door).length} doors, ends ${goal}`);
});
const rp = path.join(root, 'bots/data/routes.json');
const routes = JSON.parse(fs.readFileSync(rp, 'utf8'));
Object.assign(routes, out);
fs.writeFileSync(rp, JSON.stringify(routes, null, 1));
process.exit(0);
