// Web walking map data, exported from the ENGINE (the oracle) for the Rust renderer (swarm::webwalk).
// Run: scripts/gen-webwalk.sh   → bots/data/webwalk/{collision.bin,doors.json,meta.json} (gitignored, stamped with the
// engine/content SHAs) + bots/crates/swarm/tests/data/webwalk-golden.json (committed: the Rust port's golden tests).
//
// collision.bin: the engine's own collision flags after World.gameMap.init(), doors CLOSED (as the server boots),
// reduced to the bits that stop a player's step (CollisionStrategy NORMAL with the BLOCK_* masks):
//   packed u16 per tile: bits 0-7 = the 8 wall bits (engine 0x01-0x80), bit 8 = LOC (0x100),
//   bit 9 = FLOOR_DECORATION (0x40000), bit 10 = FLOOR (0x200000), bit 11 = ROOF (0x80000000, not a blocker).
// Entity bits (NPC_OCC, PLAYER_OCC, BLOCK_NPC_AND_PLAYERS) are runtime state: masked out. Players' extra block flag is
// BLOCK_NPC_AND_PLAYERS (Player.blockWalkFlag), set only by entities, so a player's step depends on the static bits only.
// Format (little endian): "RSWW", u32 version, u32 zone count, then per zone: u32 key (engine zoneIndex: x>>3 | z>>3 << 11
// | level << 22; bit 31 set = all 64 tiles equal, one u16 follows) and 64 u16 (tile index = (x & 7) | (z & 7) << 3).
// Unallocated zones are absent: the engine returns CollisionFlag.NULL there (blocks everything).
import fs from 'fs';
import path from 'path';
import { execSync } from 'child_process';
import { fileURLToPath } from 'url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const eng = path.join(root, 'server/engine');
const imp = (p: string) => import(path.join(eng, 'src', p));

const t0 = Date.now();
const World = (await imp('engine/World.ts')).default;
const rsmodMod = await imp('engine/routefinder/index.ts');
const rsmod = rsmodMod.default;
const { CollisionType, CollisionFlag } = rsmodMod;
const LocType = (await imp('cache/config/LocType.ts')).default;
const ScriptProvider = (await imp('engine/script/ScriptProvider.ts')).default;
const ServerTriggerType = (await imp('engine/script/ServerTriggerType.ts')).default;
const Environment = (await imp('util/Environment.ts')).default;

World.reload();
World.gameMap.init();
console.log(`engine map loaded in ${((Date.now() - t0) / 1000).toFixed(1)} s`);

const outDir = path.join(root, 'bots/data/webwalk');
fs.mkdirSync(outDir, { recursive: true });

// ---------------------------------------------------------------- doors
type Door = { id: number; level: number; x: number; z: number; shape: number; angle: number; kind: string; script: string; bits: [number, number, number][] };
const mapsDir = path.join(root, 'server/content/maps');
const locs: { id: number; level: number; x: number; z: number; shape: number; angle: number }[] = [];
for (const fn of fs.readdirSync(mapsDir)) {
    const m = fn.match(/^m(\d+)_(\d+)\.jm2$/);
    if (!m) continue;
    const bx = +m[1] * 64, bz = +m[2] * 64;
    let sec = '';
    for (const line of fs.readFileSync(path.join(mapsDir, fn), 'utf8').split('\n')) {
        if (line.startsWith('====')) { sec = line.replace(/=/g, '').trim(); continue; }
        if (sec !== 'LOC' || !line.includes(':')) continue;
        const [a, b] = line.split(':');
        const [level, lx, lz] = a.trim().split(/\s+/).map(Number);
        const [id, shape = 10, angle = 0] = b.trim().split(/\s+/).map(Number);
        locs.push({ id, level, x: bx + lx, z: bz + lz, shape, angle });
    }
}
// generic door handlers (content/scripts/doors): the op opens the door in place (loc_del + loc_add for 500 ticks), or
// walks the player through it (open_and_close: p_teleport to the far side, 3-tick inviswall)
const OPEN_IN_PLACE = new Set(['_door_closed', '_reverse_door_closed', '_door_left_closed', '_door_right_closed', '_reverse_door_left_closed', '_reverse_door_right_closed']);
const WALK_THROUGH = new Set(['_door_open_and_close', '_double_door_open_and_close_left', '_double_door_open_and_close_right']);
const handlerOf = (id: number, op: number): string | null => {
    const t = LocType.get(id);
    const s = ScriptProvider.getByTrigger(ServerTriggerType.OPLOC1 + (op - 1), id, t.category);
    if (!s) return null;
    const n: string = s.info.scriptName; // "[oploc1,_door_closed]"
    return n.slice(n.indexOf(',') + 1, -1);
};
const isWall = (shape: number) => (shape >= 0 && shape <= 3) || shape === 9;
const flags = rsmod.collisionFlags;
function setDoor(d: { id: number; level: number; x: number; z: number; shape: number; angle: number }, add: boolean) {
    const t = LocType.get(d.id);
    if (d.shape === 9) rsmod.changeLoc(d.x, d.z, d.level, t.width, t.length, t.blockrange, add);
    else rsmod.changeWall(d.x, d.z, d.level, d.angle, d.shape, t.blockrange, add);
}
const doors: Door[] = [];
const kinds: Record<string, number> = {};
for (const l of locs) {
    if (!isWall(l.shape)) continue;
    const t = LocType.get(l.id);
    if ((t.op?.[0] ?? '').toLowerCase() !== 'open') continue;
    const script = handlerOf(l.id, 1) ?? '';
    const kind = OPEN_IN_PLACE.has(script) ? 'door' : WALK_THROUGH.has(script) ? 'walkthrough' : script ? 'special' : 'noscript';
    // this door's own collision bits: the tiles it touches, before and after removing it (then put it back)
    const near: [number, number][] = [];
    for (let dx = -1; dx <= Math.max(1, t.width); dx++) for (let dz = -1; dz <= Math.max(1, t.length); dz++) near.push([l.x + dx, l.z + dz]);
    const before = near.map(([x, z]) => flags.get(x, z, l.level) >>> 0);
    setDoor(l, false);
    const after = near.map(([x, z]) => flags.get(x, z, l.level) >>> 0);
    setDoor(l, true);
    const bits: [number, number, number][] = [];
    near.forEach(([x, z], i) => { const d = (before[i] & ~after[i]) >>> 0; if (d) bits.push([x, z, d]); });
    doors.push({ ...l, kind, script, bits });
    kinds[kind] = (kinds[kind] ?? 0) + 1;
}
console.log(`doors: ${doors.length} wall locs with op1=Open: ${JSON.stringify(kinds)}`);

// ---------------------------------------------------------------- collision export
const ENTITY = (CollisionFlag.NPC_OCC | CollisionFlag.PLAYER_OCC | CollisionFlag.BLOCK_NPC_AND_PLAYERS) >>> 0;
function pack(f: number): number {
    f = (f & ~ENTITY) >>> 0;
    if (f === CollisionFlag.NULL) return 0xffff;
    let p = f & 0x1ff; // walls + LOC
    if (f & CollisionFlag.FLOOR_DECORATION) p |= 1 << 9;
    if (f & CollisionFlag.FLOOR) p |= 1 << 10;
    if (f & CollisionFlag.ROOF) p |= 1 << 11;
    return p;
}
const zones: Map<number, Uint32Array> = flags.zones;
const keys = [...zones.keys()].sort((a, b) => a - b);
const chunks: Buffer[] = [];
const head = Buffer.alloc(12);
head.write('RSWW', 0, 'ascii'); head.writeUInt32LE(1, 4); head.writeUInt32LE(keys.length, 8);
chunks.push(head);
let uniform = 0;
for (const k of keys) {
    const z = zones.get(k)!;
    const p = Array.from(z, pack);
    if (p.every(v => v === p[0])) {
        const b = Buffer.alloc(6); b.writeUInt32LE((k | 0x80000000) >>> 0, 0); b.writeUInt16LE(p[0], 4); chunks.push(b); uniform++;
    } else {
        const b = Buffer.alloc(4 + 128); b.writeUInt32LE(k >>> 0, 0); p.forEach((v, i) => b.writeUInt16LE(v, 4 + i * 2)); chunks.push(b);
    }
}
const bin = Buffer.concat(chunks);
fs.writeFileSync(path.join(outDir, 'collision.bin'), bin);
console.log(`collision.bin: ${keys.length} zones (${uniform} uniform), ${(bin.length / 1e6).toFixed(1)} MB`);
fs.writeFileSync(path.join(outDir, 'doors.json'), JSON.stringify(doors.map(d => [d.id, d.level, d.x, d.z, d.shape, d.angle, d.kind, d.script, d.bits])) + '\n');

// ---------------------------------------------------------------- stamp
const git = (dir: string) => { try { return execSync(`git -C ${dir} rev-parse HEAD`, { encoding: 'utf8' }).trim(); } catch { return 'unknown'; } };
const meta = {
    generated: new Date().toISOString(),
    engine: git(path.join(root, 'server/engine')),
    content: git(path.join(root, 'server/content')),
    members: Environment.node?.members ?? true,
    zones: keys.length,
    doors: doors.length,
    format: 'collision.bin v1 (see bots/tools/gen-webwalk.mts)'
};
fs.writeFileSync(path.join(outDir, 'meta.json'), JSON.stringify(meta, null, 1) + '\n');

// ---------------------------------------------------------------- golden fixtures (the Rust port must match these)
// Deterministic samples: canTravel on (tile, direction) pairs and findPath (a move click: size 1, shape -1, moveNear,
// 25 waypoints) between nearby tiles, on every level, against the collision exported above (doors closed).
let seed = 0x2f6e2b1;
const rnd = (n: number) => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) % n; };
const allocated = keys;
/** a tile a player can stand on: allocated, no LOC / FLOOR / FLOOR_DECORATION (walls only block edges) */
const walkable = (x: number, z: number, y: number) => { const p = pack(flags.get(x, z, y)); return p !== 0xffff && (p & 0x700) === 0; };
const tileIn = (k: number): [number, number, number] => [((k & 0x7ff) << 3) + rnd(8), (((k >> 11) & 0x7ff) << 3) + rnd(8), (k >> 22) & 3];
const DIRS: [number, number][] = [[0, -1], [0, 1], [-1, 0], [1, 0], [-1, -1], [-1, 1], [1, -1], [1, 1]];
const travel: number[][] = [];
while (travel.length < 6000) {
    const [x, z, y] = tileIn(allocated[rnd(allocated.length)]);
    const [dx, dz] = DIRS[rnd(8)];
    travel.push([y, x, z, dx, dz, rsmod.canTravel(y, x, z, dx, dz, 1, 0, CollisionType.NORMAL) ? 1 : 0]);
}
const paths: unknown[] = [];
let tries = 0;
while (paths.length < 600 && tries++ < 200000) {
    const [x, z, y] = tileIn(allocated[rnd(allocated.length)]);
    if (!walkable(x, z, y)) continue;
    const r = paths.length < 400 ? 40 : 70; // some beyond the 128-tile search box (±64): moveNear / no path cases
    const tx = x + rnd(2 * r + 1) - r, tz = z + rnd(2 * r + 1) - r;
    const wp: Uint32Array = rsmod.findPath(y, x, z, tx, tz, 1, 1, 1, 0, -1, true, 0, 25, CollisionType.NORMAL);
    paths.push([y, x, z, tx, tz, Array.from(wp, c => [(c >> 14) & 0x3fff, c & 0x3fff])]);
}
const golden = { meta, travel, paths };
const gdir = path.join(root, 'bots/crates/swarm/tests/data');
fs.mkdirSync(gdir, { recursive: true });
fs.writeFileSync(path.join(gdir, 'webwalk-golden.json'), JSON.stringify(golden) + '\n');
console.log(`golden: ${travel.length} canTravel samples (${travel.filter(t => t[5]).length} passable), ${paths.length} paths (${paths.filter((p: any) => p[5].length).length} non-empty)`);
console.log(`done in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
process.exit(0);
