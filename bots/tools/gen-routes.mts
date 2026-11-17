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
// Body runes (docs/BODY.md, 2026-11-16 scan of hunt-mode npcs in x 3000-3270, z 3380-3519): giant spiders (3145-3149,
// 3478-3482), dark bears (3150,3507),(3162,3514), brown bear (3230,3500), aggressive black knights
// (3022-3032, 3502-3517, huntrange 5; box trimmed so the Monastery recovery spot 3045,3491 stays reachable). The chaos
// monk (3213,3476) is inside Varrock palace, off our roads: not boxed (it would cut off the recovery spot f3). Plus the whole wilderness (z >= 3520): no route may cross the ditch.
const AVOID: [number, number, number, number][] = [[3205, 3348, 3250, 3392], [2990, 3260, 3027, 3297], [3279, 3266, 3318, 3327],
    [3134, 3467, 3160, 3493], [3141, 3498, 3172, 3523], [3216, 3486, 3244, 3514], [3007, 3490, 3043, 3532],
    [2940, 3520, 3400, 3600]];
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
    tower_to_fal_guards: [0, [3105, 3162], [2958, 3383]],
    // body talismans (docs/BODY.md): the collector carries the notes from the guard pack's bank to the BankFerries' bank
    fal_west_bank_to_fal_east_bank: [0, [2946, 3368], [3013, 3356]],
    // body runes (docs/BODY.md): ruins 2457 (3052,3444) 3x3, exit portal lands (3050,3442); BankFerries loop Edgeville bank
    edgeville_bank_to_body_ruins: [0, [3094, 3491], [3050, 3442]],
    body_exit_to_edgeville_bank: [0, [3050, 3442], [3094, 3491]],
    varrock_bank_to_edgeville_bank: [0, [3253, 3420], [3094, 3491]],
    edgeville_bank_to_varrock_bank: [0, [3094, 3491], [3253, 3420]],
    tower_to_edgeville_bank: [0, [3105, 3162], [3094, 3491]],
    tower_to_body_ruins: [0, [3105, 3162], [3050, 3442]],
    body_exit_to_tower_ladder: [0, [3050, 3442], [3105, 3162]],
    // cutover from air: ferries/couriers at Falador east, the crafter from the air exit portal
    falador_bank_to_edgeville_bank: [0, [3013, 3356], [3094, 3491]],
    air_exit_to_body_ruins: [0, [2983, 3288], [3050, 3442]],
    // farm (farm.rs, user 2026-11-17): the combat family splits over the Lumbridge east cow field (10 cows, 3242-3264,
    // 3255-3298) and the Lumbridge farm chickens (9, 3225-3235, 3297-3300); hide runners bank at Draynor (no Lumbridge bank in 274)
    spawn_to_cows: [0, [3222, 3222], [3253, 3280]],
    spawn_to_chickens: [0, [3222, 3222], [3230, 3298]],
    tower_to_cows: [0, [3105, 3162], [3253, 3280]],
    tower_to_chickens: [0, [3105, 3162], [3230, 3298]],
    fal_west_bank_to_cows: [0, [2946, 3368], [3253, 3280]],
    fal_west_bank_to_chickens: [0, [2946, 3368], [3230, 3298]],
    varrock_bank_to_cows: [0, [3253, 3420], [3253, 3280]],
    cows_to_draynor_bank: [0, [3253, 3280], [3093, 3243]],
    draynor_bank_to_cows: [0, [3093, 3243], [3253, 3280]]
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
    [2213, 0, 3013, 3354, [3013, 3356]], // Falador east bank booth
    [2213, 0, 3095, 3491, [3094, 3491]], // Edgeville bank booth
    [2457, 0, 3052, 3444, [3050, 3442]], // body ruins
    [2483, 0, 2524, 4831, [2523, 4838]], // body altar (from the arrival tile)
    [2470, 0, 2523, 4825, [2523, 4838]]  // body exit portal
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

// ---- random-event teleport recovery (docs/RECOVERY.md). A failed Old Man / Genie event teleports the player to one
// of macro_event_fail_teleports_{members,free} (content/scripts/macro events/configs/macro_events_teleports.enum);
// maze/mime returns to the old tile, or Lumbridge (3221,3218) when blocked. For every destination: descend floor by
// floor (stair/ladder landing tiles parsed from the content scripts), then walk to the Wizards' Tower ladder room
// (TOWER_OUT, the hub every job's to_tower leads through). Karamja (an island) needs the 30-coin boat.
{
    const S2 = 2048; // ±1024 tiles: the Outpost → tower is 671 tiles in x (1024 = ±512 was "no path")
    Object.assign(pf, {
        searchMapSize: S2, searchHalfMapSize: S2 / 2, ringBufferSize: S2 * S2,
        directions: new Int8Array(S2 * S2), distances: new Int32Array(S2 * S2).fill(99_999_999),
        validLocalX: new Int32Array(S2 * S2), validLocalZ: new Int32Array(S2 * S2)
    });
    type L3 = [number, number, number];
    const coord = (s: string): L3 => { const [l, mx, mz, lx, lz] = s.split('_').map(Number); return [l, mx * 64 + lx, mz * 64 + lz]; };
    const cheb = (a: P, b: P) => Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]));
    const HUB: P = [3105, 3162];
    const scripts = path.join(root, 'server/content/scripts');
    const enumTxt = fs.readFileSync(path.join(scripts, 'macro events/configs/macro_events_teleports.enum'), 'utf8');
    const dests: { name: string; at: L3 }[] = [];
    for (const block of enumTxt.split(/^\[/m).slice(1)) {
        const list = block.startsWith('macro_event_fail_teleports_members') ? 'm' : 'f';
        let label = '';
        for (const line of block.split('\n')) {
            const c = line.match(/^\/\/\s*(.*)/); if (c) { label = c[1].replace(/\..*$/, '').slice(0, 40); continue; }
            const v = line.match(/^val=(\d+),(\d+_\d+_\d+_\d+_\d+)/);
            if (v) { const at = coord(v[2]); if (!dests.some(d => d.at.join() === at.join())) dests.push({ name: `${list}${v[1]} ${label}`, at }); }
        }
    }
    dests.push({ name: 'lumbridge (return blocked)', at: [0, 3221, 3218] });

    // landing tables: [oplocN,debugname] → per-loc-coord landing (absolute, or relative to the player's tile) + default
    type Land = { abs?: L3; rel?: L3 };
    const LAND = new Map<string, { cases: Map<string, Land>; def: Land | null }>();
    for (const f of ['ladders+stairs/scripts/stairs.rs2', 'ladders+stairs/scripts/ladders.rs2']) {
        for (const blk of fs.readFileSync(path.join(scripts, f), 'utf8').split(/^(?=\[)/m)) {
            const h = blk.match(/^\[oploc(\d),(\w+)\]/); if (!h) continue;
            const e = { cases: new Map<string, Land>(), def: null as Land | null };
            const C = '(\\d_\\d+_\\d+_\\d+_\\d+)';
            const MV = 'movecoord\\(coord\\(?\\)?, (-?\\d+), (-?\\d+), (-?\\d+)\\)';
            for (const line of blk.split('\n')) {
                let m;
                if ((m = line.match(new RegExp(`case ${C} : (?:p_telejump|p_teleport|~climb_ladder)\\(${C}`)))) e.cases.set(m[1], { abs: coord(m[2]) });
                else if ((m = line.match(new RegExp(`case ${C} : (?:p_telejump|p_teleport|~climb_ladder)\\(${MV}`)))) e.cases.set(m[1], { rel: [+m[2], +m[3], +m[4]] }); // [dx, dlevel, dz]
                else if ((m = line.match(new RegExp(`\\(\\$coord = ${C}\\)`)))) { const n = blk.slice(blk.indexOf(line)).match(new RegExp(`~climb_ladder\\(${C}`)); if (n) e.cases.set(m[1], { abs: coord(n[1]) }); }
                else if ((m = line.match(new RegExp(`case default : (?:p_telejump|~climb_ladder)\\(${MV}`)))) e.def = { rel: [+m[1], +m[2], +m[3]] };
            }
            // the fall-through: an unconditional climb at the start of a line (no switch, after the switch, after an if)
            if (!e.def) for (const line of blk.split('\n')) { const m = line.match(new RegExp(`^\\s*(?:p_telejump|~climb_ladder)\\(${MV}`)); if (m) e.def = { rel: [+m[1], +m[2], +m[3]] }; }
            LAND.set(`${h[1]}:${h[2]}`, e);
        }
    }
    const fmt = (c: L3) => `${c[0]}_${c[1] >> 6}_${c[2] >> 6}_${c[1] & 63}_${c[2] & 63}`;
    type Loc = { id: number; x: number; z: number; level: number; shape: number; angle: number };
    const allLocs: Loc[] = [];
    for (const [k, v] of locMap) { const [id, rest] = k.split('@'); const [level, x, z] = rest.split(',').map(Number); allLocs.push({ id: +id, x, z, level, ...v }); }
    /** the "go down / get out" op of a loc on this floor, with its landing (null: none, or unknown → never used) */
    function exitOp(c: Loc, ug: boolean, from: P): { op: number; land: L3 } | null {
        const t = LocType.get(c.id);
        const ops: (string | null)[] = t.op ?? [];
        for (let i = 0; i < ops.length; i++) {
            const o = (ops[i] ?? '').toLowerCase();
            if (!(ug ? o === 'climb-up' : o === 'climb-down')) continue;
            const e = LAND.get(`${i + 1}:${t.debugname}`);
            if (!e) continue;
            const l = e.cases.get(fmt([c.level, c.x, c.z])) ?? e.def;
            if (!l) continue;
            const land: L3 = l.abs ?? [c.level + l.rel![1], from[0] + l.rel![0], from[1] + l.rel![2]];
            return { op: i + 1, land };
        }
        return null;
    }
    /** shortest engine-verified tile from which `c` can be operated, reachable from `from` on `level` */
    function approachTile(level: number, from: P, c: Loc): P | null {
        const t = LocType.get(c.id);
        let best: { tile: P; len: number } | null = null;
        for (let dx = -2; dx <= t.width + 1; dx++) for (let dz = -2; dz <= t.length + 1; dz++) {
            const tile: P = [c.x + dx, c.z + dz];
            if (!rsmod.reached(level, tile[0], tile[1], c.x, c.z, t.width, t.length, 1, c.angle, c.shape, t.forceapproach)) continue;
            let len = 0;
            if (cheb(tile, from) > 0) { const p = exact(level, from, tile); if (!p.length) continue; const e = unpack(p[p.length - 1]); if (e[0] !== tile[0] || e[1] !== tile[1]) continue; len = p.length; }
            if (!best || len < best.len) best = { tile, len };
        }
        return best?.tile ?? null;
    }
    type Hop = { level: number; ug: boolean; from: P; route?: string; loc: { id: number; x: number; z: number }; op: number; land: L3; name: string };
    function escape(level: number, from: P, depth: number): { hops: Hop[]; land: L3 } | null {
        const ug = from[1] >= 6400;
        if (level === 0 && !ug) return { hops: [], land: [0, from[0], from[1]] };
        if (depth > 4) return null;
        const cands = allLocs.filter(c => c.level === level && cheb([c.x, c.z], from) <= 40).sort((a, b) => cheb([a.x, a.z], from) - cheb([b.x, b.z], from));
        for (const c of cands) {
            const ap = approachTile(level, from, c); if (!ap) continue;
            const x = exitOp(c, ug, ap); if (!x) continue;
            if (!(x.land[0] < level || (ug && x.land[2] < 6400))) continue;
            const sub = escape(x.land[0], [x.land[1], x.land[2]], depth + 1); if (!sub) continue;
            const hop: Hop = { level, ug, from, loc: { id: c.id, x: c.x, z: c.z }, op: x.op, land: x.land, name: `${LocType.get(c.id).debugname}@${c.x},${c.z}` };
            // the executor ops this loc from its engine-verified approach tile (server pathing may pick a side the stairs
            // don't face: rectest f7 Rimmington stood south of an east-facing stairstop forever, 2026-11-16)
            const key = `${c.id}@${c.x},${c.z}`; if (!(key in approach)) approach[key] = { tile: ap, ok: true };
            if (cheb(from, ap) > 0) hop.route = JSON.stringify(ap); // filled in below
            return { hops: [hop, ...sub.hops], land: sub.land };
        }
        return null;
    }
    // the boat off Karamja: customs officer (30 coins) → Port Sarim deck (Musa Point officer) or Ardougne deck (Brimhaven)
    const NpcType = (await imp('cache/config/NpcType.ts')).default;
    const officers: P[] = [];
    let officerType = -1;
    for (const n of World.npcs) { if (n && NpcType.get(n.type).debugname === 'customs_officer') { officers.push([n.x, n.z]); officerType = n.type; } }
    const recovery: unknown[] = [];
    let rfails = 0;
    dests.forEach((d, i) => {
        const [lvl, x, z] = d.at;
        const tag = `rec_${i}`;
        const e = escape(lvl, [x, z], 0);
        const entry: Record<string, unknown> = { name: d.name, at: d.at, ok: false };
        if (!e) {
            const ug = z >= 6400;
            const near = allLocs.filter(c => c.level === lvl && cheb([c.x, c.z], [x, z]) <= 40 && (LocType.get(c.id).op ?? []).some((o: string | null) => /climb|down/i.test(o ?? '')))
                .map(c => { const ap = approachTile(lvl, [x, z], c); const t = LocType.get(c.id); return `${t.debugname}@${c.x},${c.z}[${(t.op ?? []).filter(Boolean).join('/')}] ${ap ? 'reach' : 'unreachable'} ${ap ? JSON.stringify(exitOp(c, ug, ap)) : ''}`; });
            console.log(`FAIL recovery ${d.name} ${d.at}: no way down\n     ${near.join('\n     ')}`); rfails++; recovery.push(entry); return;
        }
        const hops = e.hops.map((h, k) => {
            if (h.route) {
                const ap = JSON.parse(h.route) as P; const r = route(h.level, h.from, ap);
                const rn = `${tag}_h${k}`; out[rn] = { level: h.level, from: h.from, to: ap, ...r }; h.route = r.ok ? rn : undefined;
            }
            return h;
        });
        let ground = route(0, [e.land[1], e.land[2]], HUB);
        let boat: Record<string, unknown> | null = null;
        if (!ground.ok) {
            // reachable officers from here; the deck it sails to; then down the gangplank and walk on
            for (const o of officers.sort((a, b) => cheb(a, [e.land[1], e.land[2]]) - cheb(b, [e.land[1], e.land[2]]))) {
                const toOff = route(0, [e.land[1], e.land[2]], o);
                if (!toOff.ok) continue;
                const deck: L3 = o[0] < 2815 ? coord('1_41_51_59_4') : coord('1_47_50_24_17');
                // gangplank (Cross) off the deck: category script, landing 2 tiles off the plank on L0 → nearest L0 tile reaching the hub
                const plank = allLocs.filter(c => c.level === 1 && cheb([c.x, c.z], [deck[1], deck[2]]) <= 12 && (LocType.get(c.id).op ?? []).some((s: string | null) => s === 'Cross'))[0];
                if (!plank) continue;
                let after: { r: ReturnType<typeof route>; land: P } | null = null;
                for (let r = 1; r <= 4 && !after; r++) for (let dx = -r; dx <= r && !after; dx++) for (let dz = -r; dz <= r && !after; dz++) {
                    const t: P = [plank.x + dx, plank.z + dz]; const g = route(0, t, HUB); if (g.ok) after = { r: g, land: t };
                }
                if (!after) continue;
                out[`${tag}_boat`] = { level: 0, from: [e.land[1], e.land[2]], to: o, ...toOff };
                boat = { officer: o, npc: officerType, deck, plank: { id: plank.id, x: plank.x, z: plank.z }, land: after.land, route: `${tag}_boat` };
                ground = after.r;
                break;
            }
        }
        if (ground.ok) out[tag] = { level: 0, from: boat ? boat.land : [e.land[1], e.land[2]], to: HUB, ...ground };
        const ok = ground.ok && hops.every(h => !JSON.stringify(h).includes('"route":"[') );
        Object.assign(entry, { ok, hops: hops.map(({ from: _f, ...h }) => h), land: e.land, ground: ground.ok ? tag : null, boat, tiles: ground.tiles });
        recovery.push(entry);
        if (!ok) rfails++;
        console.log(`${ok ? 'ok  ' : 'FAIL'} recovery ${d.name} ${d.at}: ${hops.map(h => `${h.name} op${h.op}→${h.land}`).join(' · ') || 'ground'}${boat ? ' · boat' : ''} · ${ground.ok ? `${ground.tiles} tiles to hub` : 'no ground path'}`);
    });
    out['_recovery'] = recovery;
    console.log(`recovery: ${dests.length - rfails}/${dests.length} destinations ok`);
    if (rfails) fails++;
}

fs.mkdirSync(path.join(root, 'bots/data'), { recursive: true });
fs.writeFileSync(path.join(root, FLEET ? 'bots/data/fleet-routes.json' : 'bots/data/routes.json'), JSON.stringify(out, null, 1) + '\n');
process.exit(fails ? 1 : 0);
