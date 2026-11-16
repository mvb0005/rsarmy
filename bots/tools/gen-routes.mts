// Precompute walking routes for the bots with the ENGINE's own collision map and PathFinder (the oracle).
// - The server's per-click pathfinder searches only ±63 tiles, so long trips are cut into legs (MAX_LEG tiles).
// - Doors: many are unnamed (loc_1536 = the Wizards' Tower door). We plan with every wall-shaped `op1=Open` loc
//   removed from collision, then emit a {door} step wherever the path crosses one; the bot opens it (no-op if open).
// Run: scripts/gen-routes.sh   → bots/data/routes.json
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

const pf = rsmod.pathfinder;
const S = 1024;
Object.assign(pf, {
    searchMapSize: S, searchHalfMapSize: S / 2, ringBufferSize: S * S,
    directions: new Int8Array(S * S), distances: new Int32Array(S * S).fill(99_999_999),
    validLocalX: new Int32Array(S * S), validLocalZ: new Int32Array(S * S)
});

type P = [number, number];
type Door = { id: number; x: number; z: number; level: number; shape: number; angle: number };

// ---- doors: wall-shaped locs whose op1 is "Open", from the map files
const doorIds = new Set<number>(JSON.parse(fs.readFileSync(path.join(root, 'bots/data/door_ids.json'), 'utf8')));
// the Al Kharid toll gate (border_gate_toll_left/right) opens only through a paid guard dialog: never plan through it
for (const id of [2882, 2883]) doorIds.delete(id);
const doors: Door[] = [];
const mapsDir = path.join(root, 'server/content/maps');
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
        if (doorIds.has(id) && ((shape >= 0 && shape <= 3) || shape === 9)) doors.push({ id, x: bx + lx, z: bz + lz, level, shape, angle });
    }
}
function setDoors(add: boolean) {
    for (const d of doors) {
        const t = LocType.get(d.id);
        if (d.shape === 9) rsmod.changeLoc(d.x, d.z, d.level, t.width, t.length, t.blockrange, add); // diagonal wall = loc collision
        else rsmod.changeWall(d.x, d.z, d.level, d.angle, d.shape, t.blockrange, add);
    }
}
setDoors(false);
// Danger zones the routes must avoid (planning only): aggressive NPCs that kill low-level bots.
// Dark wizard circle south of Varrock: 11 spawns in x 3223-3232, z 3363-3374 (content/maps, npc 172/174); killed Pebble.
// Highwaymen (npc 180, huntmode ranged, huntrange 5, wanderrange 12) at (3007,3273),(3009,3280): killed Mica on the
// tower→air-ruins road (2026-11-14). Box = spawn ± wander + hunt, trimmed so the ruins (2984,3291) stay reachable.
// Al Kharid mine scorpions (npc 107, lvl 14, hunt "cowardly" = attacks players up to 2x its level, huntrange 2, wander 12):
// spawns x 3292-3303, z 3278-3315 (2026-11-15).
const AVOID: [number, number, number, number][] = [[3205, 3348, 3250, 3392], [2990, 3260, 3027, 3297], [3279, 3266, 3318, 3327]];
for (const [x0, z0, x1, z1] of AVOID) for (let x = x0; x <= x1; x++) for (let z = z0; z <= z1; z++) rsmod.changeFloor(x, z, 0, true);
console.log(`avoiding ${AVOID.length} danger zone(s)`);
console.log(`removed ${doors.length} door/gate walls for planning`);
const doorAt = new Map<string, Door>();
for (const d of doors) doorAt.set(`${d.level},${d.x},${d.z}`, d);

// A step a→b "needs a door" if it's impossible with doors closed (engine check, doors temporarily re-added) and a
// door lies within 1 tile of a or b.
function stepBlocked(level: number, a: P, b: P): boolean {
    const p: Uint32Array = rsmod.findPath(level, a[0], a[1], b[0], b[1], 1, 1, 1, 0, -1, false, 0, 4, CollisionType.NORMAL);
    if (!p.length) return true;
    const e = ((x: number) => [(x >> 14) & 0x3fff, x & 0x3fff])(p[p.length - 1]);
    return !(e[0] === b[0] && e[1] === b[1] && p.length === 1);
}
function doorNear(level: number, a: P, b: P): Door | null {
    let best: Door | null = null, bd = 9;
    for (const d of doors) {
        if (d.level !== level) continue;
        const dd = Math.min(Math.max(Math.abs(d.x - a[0]), Math.abs(d.z - a[1])), Math.max(Math.abs(d.x - b[0]), Math.abs(d.z - b[1])));
        if (dd <= 1 && dd < bd) { best = d; bd = dd; }
    }
    return best;
}

const MAX_LEG = 40;
const unpack = (c: number): P => [(c >> 14) & 0x3fff, c & 0x3fff];

type Step = { walk: P } | { door: { id: number; x: number; z: number } };
const exact = (level: number, from: P, to: P): Uint32Array =>
    rsmod.findPath(level, from[0], from[1], to[0], to[1], 1, 1, 1, 0, -1, false, 0, 4000, CollisionType.NORMAL);

/** Nearest tile to `to` (Chebyshev rings up to r=4) that is actually reachable from `from`. Long searches reject
 *  "move near" alternatives (> ~100 tiles of cost), so targets must be exact walkable tiles. */
function reachableNear(level: number, from: P, to: P): P | null {
    for (let r = 0; r <= 4; r++) {
        for (let dx = -r; dx <= r; dx++) for (let dz = -r; dz <= r; dz++) {
            if (Math.max(Math.abs(dx), Math.abs(dz)) !== r) continue;
            const t: P = [to[0] + dx, to[1] + dz];
            const p = exact(level, from, t);
            if (p.length) { const e = unpack(p[p.length - 1]); if (e[0] === t[0] && e[1] === t[1]) return t; }
        }
    }
    return null;
}

function route(level: number, from: P, want: P) {
    const to = reachableNear(level, from, want);
    if (!to) return { ok: false, reason: 'nothing reachable within 4 tiles of target', steps: [] as Step[] };
    const raw: Uint32Array = exact(level, from, to);
    const cps: P[] = Array.from(raw).map(unpack);
    if (cps.length === 0) return { ok: false, reason: 'no path', steps: [] as Step[] };
    const tiles: P[] = [from];
    let cur: P = from;
    for (const cp of cps) {
        while (cur[0] !== cp[0] || cur[1] !== cp[1]) {
            cur = [cur[0] + Math.sign(cp[0] - cur[0]), cur[1] + Math.sign(cp[1] - cur[1])];
            tiles.push(cur);
        }
    }
    const last = tiles[tiles.length - 1];
    const short = Math.max(Math.abs(last[0] - to[0]), Math.abs(last[1] - to[1]));
    const steps: Step[] = [];
    let sinceLeg = 0;
    setDoors(true); // check each step against closed doors
    const needDoor: (Door | null)[] = tiles.map((t, i) => (i > 0 && stepBlocked(level, tiles[i - 1], t) ? doorNear(level, tiles[i - 1], t) : null));
    setDoors(false);
    for (let i = 1; i < tiles.length; i++) {
        const d = needDoor[i];
        if (d) {
            steps.push({ walk: tiles[i - 1] }); // stand at the near side, open, then continue
            steps.push({ door: { id: d.id, x: d.x, z: d.z } });
            sinceLeg = 0;
        }
        sinceLeg++;
        if (sinceLeg >= MAX_LEG || i === tiles.length - 1) { steps.push({ walk: tiles[i] }); sinceLeg = 0; }
    }
    return { ok: short === 0, short, target: to, tiles: tiles.length, steps };
}

// name: [level, from, to]. Transports (stairs, ladders, ruins, portals, teleports) are bot actions, not route steps.
const ROUTES: Record<string, [number, P, P]> = {
    spawn_to_castle_stairs: [0, [3222, 3222], [3206, 3209]],          // stairs loc (3204,3207) 2x2; up → L1 (3205,3209)
    castle_l1_to_duke: [1, [3205, 3209], [3211, 3220]],               // duke (3212,3220) L1
    duke_to_castle_l1_stairs: [1, [3211, 3220], [3206, 3209]],        // down (op3) → L0 (3205,3209)
    castle_to_tower_ladder: [0, [3205, 3209], [3105, 3162]],          // laddertop approach tile (inside the diagonal-door ladder room); down → (3104,9576)
    basement_to_sedridor: [0, [3104, 9576], [3104, 9572]],            // sedridor (3103,9571); mine exit lands (3106,9572)
    sedridor_to_basement_ladder: [0, [3104, 9572], [3104, 9577]],     // basement ladder (3103,9576); up → (3105,3162)
    tower_to_aubury: [0, [3105, 3162], [3253, 3400]],                 // aubury (3253,3402); bot first steps 3105,3162→3103,3164 (search from the arrival tile itself fails)
    aubury_to_tower_ladder: [0, [3253, 3400], [3105, 3162]],
    tower_to_air_ruins: [0, [3105, 3162], [2985, 3289]],              // ruins (2984,3291) 3x3; enter → (2841,4830)
    air_exit_to_tower_ladder: [0, [2983, 3288], [3105, 3162]],        // exit portal (2841,4828) → (2983,3288)
    // pickaxe recovery after a death: sell starter gear at the general store, buy a bronze pickaxe from Bob
    spawn_to_general_store: [0, [3222, 3222], [3210, 3246]],          // generalshopkeeper1 (3209,3247); respawn is Lumbridge
    tower_to_general_store: [0, [3105, 3162], [3210, 3246]],
    general_store_to_bob: [0, [3210, 3246], [3231, 3204]],            // bob (3232,3203)
    bob_to_tower_ladder: [0, [3231, 3204], [3105, 3162]],
    // coins for the pickaxe: every account has the tutorial's 25 coins in its bank → Draynor bank
    tower_to_draynor_bank: [0, [3105, 3162], [3093, 3243]],
    spawn_to_draynor_bank: [0, [3222, 3222], [3093, 3243]],
    draynor_bank_to_bob: [0, [3093, 3243], [3231, 3204]],
    tower_to_castle_stairs: [0, [3105, 3162], [3206, 3209]],          // back to the Duke (lost talisman)
    // bank pipeline: miners loop Aubury ↔ Varrock east bank, carry notes to Falador east bank; ferries loop that bank ↔ ruins
    aubury_to_varrock_bank: [0, [3253, 3401], [3253, 3420]],          // mine exit (essence_mine_to_aubury 0_50_53_53_9); booths z=3419
    varrock_bank_to_aubury: [0, [3253, 3420], [3253, 3400]],          // aubury (3253,3402) op4 = teleport
    varrock_bank_to_falador_bank: [0, [3253, 3420], [3013, 3356]],    // Falador east booths (3011-3015,3354)
    falador_bank_to_varrock_bank: [0, [3013, 3356], [3253, 3420]],
    falador_bank_to_air_ruins: [0, [3013, 3356], [2985, 3289]],
    air_exit_to_falador_bank: [0, [2983, 3288], [3013, 3356]],
    tower_to_varrock_bank: [0, [3105, 3162], [3253, 3420]],           // first switch from the Sedridor loop
    // combat family (docs/COMBAT.md): Lumbridge spawn → Duel Arena lobby (post-duel teleport zone 3355-3379, 3267-3279)
    spawn_to_duel_lobby: [0, [3222, 3222], [3365, 3272]],
    tower_to_duel_lobby: [0, [3105, 3162], [3365, 3272]],              // lost duelist (random-event teleport): to_tower, then here
    // guard pack (docs/COMBAT.md): multi-combat guards in NW Falador, 5 at 2950-2968,3379-3384 (+3 north gate, +3 at 3006,3322)
    duel_lobby_to_fal_guards: [0, [3365, 3272], [2958, 3383]],
    spawn_to_fal_guards: [0, [3222, 3222], [2958, 3383]],
    tower_to_fal_guards: [0, [3105, 3162], [2958, 3383]]
};

// ROUTE_SET=fleet: the fleet's routes (bots/data/fleet-routes-def.json from gen-fleet-sites.py) → fleet-routes.json
const FLEET = process.env.ROUTE_SET === 'fleet' ? JSON.parse(fs.readFileSync(path.join(root, 'bots/data/fleet-routes-def.json'), 'utf8')) : null;
const out: Record<string, unknown> = {};
let fails = 0;
for (const [name, [lvl, from, to]] of Object.entries((FLEET?.routes ?? ROUTES) as Record<string, [number, P, P]>)) {
    const r = route(lvl, from, to);
    out[name] = { level: lvl, from, to, ...r };
    const nd = r.steps.filter(s => 'door' in s).length;
    if (!r.ok) fails++;
    console.log(`${r.ok ? 'ok  ' : 'FAIL'} ${name}: ${r.tiles ?? 0} tiles, ${r.steps.length} steps (${nd} doors)${r.ok ? '' : ` (${'reason' in r ? r.reason : 'ends ' + r.short + ' tiles short'})`}`);
}
// ---- approach tiles: where the engine would walk a player to interact with each loc (forceapproach-aware),
// computed with the engine's own findPathToLoc from a nearby reachable tile. Bots MOVE_OPCLICK to this tile.
const locMap = new Map<string, { shape: number; angle: number }>();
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
        locMap.set(`${id}@${level},${bx + lx},${bz + lz}`, { shape, angle });
    }
}
// [id, level, x, z, from]
const APPROACH: [number, number, number, number, P][] = [
    [1738, 0, 3204, 3207, [3206, 3209]], // castle stairs L0 (climb up)
    [1739, 1, 3204, 3207, [3205, 3209]], // castle stairs L1 (climb down)
    [2147, 0, 3104, 3162, [3103, 3164]], // tower ladder top (route target)
    [2148, 0, 3103, 9576, [3104, 9576]], // basement ladder (from the ladder-down arrival tile)
    [2452, 0, 2984, 3291, [2985, 3289]], // air ruins
    [2478, 0, 2843, 4833, [2841, 4830]], // air altar
    [2465, 0, 2841, 4828, [2841, 4830]], // air exit portal
    [2491, 0, 2891, 4847, [2912, 4833]], [2491, 0, 2893, 4812, [2912, 4833]], [2491, 0, 2925, 4848, [2912, 4833]], [2491, 0, 2927, 4814, [2912, 4833]],
    [2492, 0, 2885, 4850, [2912, 4833]], [2492, 0, 2889, 4813, [2912, 4833]], [2492, 0, 2932, 4854, [2912, 4833]], [2492, 0, 2933, 4815, [2912, 4833]],
    [2213, 0, 3091, 3243, [3093, 3243]], // Draynor bank booth (op2 = bank)
    [2213, 0, 3253, 3419, [3253, 3420]], // Varrock east bank booth
    [2213, 0, 3013, 3354, [3013, 3356]]  // Falador east bank booth
];
const approach: Record<string, unknown> = {};
for (const [id, level, x, z, from] of (FLEET?.approach ?? APPROACH) as [number, number, number, number, P][]) {
    const lm = locMap.get(`${id}@${level},${x},${z}`);
    const t = LocType.get(id);
    if (!lm) { console.log(`FAIL approach ${id}@${x},${z}: loc not in map`); fails++; continue; }
    // brute force: tiles around the loc where reached() holds and which have an exact path from `from`
    let best: { tile: P; len: number } | null = null;
    for (let dx = -2; dx <= t.width + 1; dx++) for (let dz = -2; dz <= t.length + 1; dz++) {
        const c: P = [x + dx, z + dz];
        if (!rsmod.reached(level, c[0], c[1], x, z, t.width, t.length, 1, lm.angle, lm.shape, t.forceapproach)) continue;
        let len = 0;
        if (c[0] !== from[0] || c[1] !== from[1]) {
            const pp = exact(level, from, c);
            if (!pp.length) continue;
            const e = unpack(pp[pp.length - 1]);
            if (e[0] !== c[0] || e[1] !== c[1]) continue;
            len = pp.length + Math.max(Math.abs(c[0] - from[0]), Math.abs(c[1] - from[1]));
        }
        if (!best || len < best.len) best = { tile: c, len };
    }
    const ok = !!best;
    const end = best ? best.tile : from;
    approach[`${id}@${x},${z}`] = { tile: end, ok };
    console.log(`${ok ? 'ok  ' : 'FAIL'} approach ${id}@${x},${z} (w${t.width} l${t.length} shape ${lm.shape} angle ${lm.angle} force ${t.forceapproach}) → ${end}`);
    if (!ok) fails++;
}
out['_approach'] = approach;

fs.mkdirSync(path.join(root, 'bots/data'), { recursive: true });
fs.writeFileSync(path.join(root, FLEET ? 'bots/data/fleet-routes.json' : 'bots/data/routes.json'), JSON.stringify(out, null, 1) + '\n');
process.exit(fails ? 1 : 0);
