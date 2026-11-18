// Solve the Mysterious Old Man's maze random event (mapzone 0_45_71) with the ENGINE's collision map.
// Maze doors (loc 3628-3632, category macro_maze_wall_door) are one-way: param approach_direction 0 = either side,
// 1 = only from the door's own tile, 2 = only from the far side (content: macro_event_maze.rs2 + ~check_axis).
// Opening one teleports the player through it. BFS over tiles: plain steps checked with the engine pathfinder
// (doors closed), door crossings allowed per approach_direction. One route per start tile (enum macro_maze_teleports)
// to the Strange shrine (loc 3634, 3x3 at 2911,4575) → merged into bots/data/routes.json as maze_<n>, plus "_maze" (the
// room table a bot re-planning mid-maze resumes from, below).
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

// "_maze": where to go on from, for a bot anywhere in the maze. A re-plan mid-maze (a hot reload drops every plan, a leg
// times out) used to take the start nearest the bot, and an exact route resumes only from a waypoint we stand on: 10
// bots walked at a first waypoint behind one-way doors for 30+ min (2026-11-17). Rooms are the reachable tiles joined by
// plain steps (doors closed). For each room: the route (of the four above) and its last waypoint in that room with the
// fewest doors left. A bot walks there (a plain walk inside its room), and the route resumes on that tile (swarm
// events.rs maze_resume). rows[z - z0][x - x0] is the room's char in ROOM_CHARS, '.' off the maze. Checked below: every
// reachable tile can walk to its room's waypoint, and every room has one.
const ROOM_CHARS = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';
const inSq = (p: P) => p[0] >= BX && p[0] < BX + 64 && p[1] >= BZ && p[1] < BZ + 64;
const stepMemo = new Map<string, boolean>();
const step = (a: P, b: P) => { const k = `${key(a)}>${key(b)}`; let v = stepMemo.get(k); if (v === undefined) { v = stepOk(a, b); stepMemo.set(k, v); } return v; };
const reach = new Set<string>(STARTS.map(key));
for (const q = [...STARTS]; q.length; ) {
    const c = q.shift()!;
    const nb = OFF.map(o => [c[0] + o[0], c[1] + o[1]] as P).filter(p => inSq(p) && step(c, p));
    for (const e of doorEdges.get(key(c)) ?? []) nb.push(e.to);
    for (const p of nb) if (inSq(p) && !reach.has(key(p))) { reach.add(key(p)); q.push(p); }
}
const room = new Map<string, number>();
const roomTiles: P[][] = [];
for (const k of reach) {
    if (room.has(k)) continue;
    const id = roomTiles.length, tiles: P[] = [];
    room.set(k, id);
    for (const q = [k.split(',').map(Number) as P]; q.length; ) {
        const c = q.shift()!; tiles.push(c);
        for (const o of OFF) { const p: P = [c[0] + o[0], c[1] + o[1]]; if (reach.has(key(p)) && !room.has(key(p)) && step(c, p)) { room.set(key(p), id); q.push(p); } }
    }
    roomTiles.push(tiles);
}
const best: ({ route: string; at: P; doors: number; left: number } | undefined)[] = roomTiles.map(() => undefined);
for (const [name, r] of Object.entries(out) as [string, any][]) r.steps.forEach((st: any, i: number) => {
    if (!st.walk) return;
    const id = room.get(key(st.walk));
    if (id === undefined) { console.log(`FAIL _maze: ${name} step ${i} ${st.walk} is not a reachable tile`); return; }
    const rest = r.steps.slice(i + 1), doors = rest.filter((x: any) => x.door).length, b = best[id];
    if (!b || doors < b.doors || (doors === b.doors && rest.length < b.left)) best[id] = { route: name, at: st.walk, doors, left: rest.length };
});
let bad = 0;
roomTiles.forEach((tiles, id) => {
    const b = best[id];
    if (!b) { bad++; console.log(`FAIL _maze: room ${id} (${tiles.length} tiles, e.g. ${tiles[0]}) is on no maze route`); return; }
    // the tiles that can walk to the waypoint: backwards from it, a step p → c that the engine allows
    const can = new Set([key(b.at)]);
    for (const q = [b.at]; q.length; ) { const c = q.shift()!; for (const o of OFF) { const p: P = [c[0] + o[0], c[1] + o[1]]; if (room.get(key(p)) === id && !can.has(key(p)) && step(p, c)) { can.add(key(p)); q.push(p); } } }
    const stuck = tiles.filter(t => !can.has(key(t)));
    if (stuck.length) { bad++; console.log(`FAIL _maze: room ${id}: ${stuck.length} tiles can't walk to ${b.route}'s ${b.at} (e.g. ${stuck[0]})`); }
});
if (roomTiles.length > ROOM_CHARS.length) { bad++; console.log(`FAIL _maze: ${roomTiles.length} rooms, only ${ROOM_CHARS.length} room chars`); }
const rp = path.join(root, 'bots/data/routes.json');
const routes = JSON.parse(fs.readFileSync(rp, 'utf8'));
Object.assign(routes, out);
delete routes._maze; // never keep a table from an older maze
if (bad === 0) {
    const rows = Array.from({ length: 64 }, (_, dz) => Array.from({ length: 64 }, (_, dx) => { const id = room.get(key([BX + dx, BZ + dz])); return id === undefined ? '.' : ROOM_CHARS[id]; }).join(''));
    routes._maze = { x0: BX, z0: BZ, rows, resume: best.map(b => [b!.route, b!.at[0], b!.at[1]]) };
    console.log(`ok   _maze: ${roomTiles.length} rooms, ${reach.size} tiles; every tile walks to its room's waypoint`);
}
fs.writeFileSync(rp, JSON.stringify(routes, null, 1));
process.exit(0);
