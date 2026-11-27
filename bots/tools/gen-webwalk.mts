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

// ---------------------------------------------------------------- script parsing (doors and transports)
const ObjType = (await imp('cache/config/ObjType.ts')).default;
const VarPlayerType = (await imp('cache/config/VarPlayerType.ts')).default;
const NpcType = (await imp('cache/config/NpcType.ts')).default;
type L3 = [number, number, number];
const coordOf = (s: string): L3 => { const [l, mx, mz, lx, lz] = s.split('_').map(Number); return [l, mx * 64 + lx, mz * 64 + lz]; };
const fmt = (c: L3) => `${c[0]}_${c[1] >> 6}_${c[2] >> 6}_${c[1] & 63}_${c[2] & 63}`;
const scriptsDir = path.join(root, 'server/content/scripts');
const constants = new Map<string, number>();
(function readConstants(dir: string) {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
        const p = path.join(dir, e.name);
        if (e.isDirectory()) readConstants(p);
        else if (e.name.endsWith('.constant')) for (const line of fs.readFileSync(p, 'utf8').split('\n')) { const m = line.match(/^\^(\w+)\s*=\s*(-?\d+)/); if (m) constants.set(m[1], +m[2]); }
    }
})(scriptsDir);
const srcCache = new Map<string, string>();
function blockOf(scriptName: string): { text: string; file: string } | null {
    const s = ScriptProvider.getByName(scriptName);
    if (!s) return null;
    let p: string = s.info.sourceFilePath;
    if (!fs.existsSync(p)) { const i = p.indexOf('/scripts/'); if (i >= 0) p = path.join(scriptsDir, p.slice(i + 9)); }
    if (!fs.existsSync(p)) return null;
    let t = srcCache.get(p);
    if (t === undefined) { t = fs.readFileSync(p, 'utf8'); srcCache.set(p, t); }
    const esc = scriptName.replace(/[[\]]/g, '\\$&');
    const m = new RegExp(`^${esc}.*$`, 'm').exec(t);
    if (!m) return null;
    const rest = t.slice(m.index + m[0].length);
    const end = rest.search(/^\[/m);
    return { text: m[0] + (end < 0 ? rest : rest.slice(0, end)), file: path.relative(scriptsDir, p) };
}
type Land = { abs?: L3; rel?: L3 /* dx, dlevel, dz */ };
const C = '(\\d_\\d+_\\d+_\\d+_\\d+)';
const JUMP = '(?:p_telejump|p_teleport|~climb_ladder|~p_telejump_safe)';
const MV = 'movecoord\\(coord\\(?\\)?, (-?\\d+), (-?\\d+), (-?\\d+)\\)';
/** where this block puts a player who ops `loc` (null: no fixed landing we can read) */
function parseLanding(text: string, loc: { level: number; x: number; z: number; angle: number }): Land | null {
    const cases = new Map<string, Land>();
    const angles = new Map<number, Land>();
    let def: Land | null = null, uncondAbs: L3[] = [];
    const lines = text.split('\n');
    let inAngle = false;
    for (let i = 0; i < lines.length; i++) {
        const line = lines[i];
        let m;
        if (/switch_int\s*\(\s*loc_angle\s*\)/.test(line)) { inAngle = true; continue; }
        if (inAngle && (m = line.match(new RegExp(`case (\\d) : ${JUMP}\\(${MV}`)))) { angles.set(+m[1], { rel: [+m[2], +m[3], +m[4]] }); continue; }
        if ((m = line.match(new RegExp(`case ${C} : ${JUMP}\\(${C}`)))) { cases.set(m[1], { abs: coordOf(m[2]) }); continue; }
        if ((m = line.match(new RegExp(`case ${C} : ${JUMP}\\(${MV}`)))) { cases.set(m[1], { rel: [+m[2], +m[3], +m[4]] }); continue; }
        if ((m = line.match(new RegExp(`\\(\\$coord = ${C}\\)`)))) {
            const n = lines.slice(i, i + 4).join('\n').match(new RegExp(`${JUMP}\\(${C}`));
            if (n) cases.set(m[1], { abs: coordOf(n[1]) });
            continue;
        }
        if ((m = line.match(new RegExp(`case default : ${JUMP}\\(${MV}`)))) { def = { rel: [+m[1], +m[2], +m[3]] }; continue; }
        if ((m = line.match(new RegExp(`^\\s*${JUMP}\\(${MV}`))) && !def) { def = { rel: [+m[1], +m[2], +m[3]] }; continue; }
        if ((m = line.match(new RegExp(`^\\s*${JUMP}\\(${C}`)))) uncondAbs.push(coordOf(m[1]));
    }
    const here = fmt([loc.level, loc.x, loc.z]);
    if (cases.has(here)) return cases.get(here)!;
    if (angles.size) return angles.get(loc.angle) ?? null;
    if (def) return def;
    if (!cases.size && uncondAbs.length === 1) return { abs: uncondAbs[0] };
    return null;
}
type Req = { stat?: [string, number][]; varp?: [string, number, number, boolean][] /* name, id, min, transmitted */; items?: [number, number][]; worn?: number[] };
/** the block's failure conditions as requirements; null = a condition we can't read (skip the transport) */
function parseReqs(text: string): { req: Req; unread: string[] } {
    const req: Req = {};
    const unread: string[] = [];
    const lines = text.split('\n');
    for (let i = 0; i < lines.length; i++) {
        const m = lines[i].match(/^\s*(?:\}\s*else\s+)?if\s*\((.*)\)\s*\{?\s*$/);
        if (!m) continue;
        const cond = m[1].trim();
        if (/^(\$coord|coord|loc_coord|loc_angle|\$\w+)\s*[=!<>]/.test(cond) || /^map_members = \^true$/.test(cond)) continue; // routing on where, not a gate
        if (/^map_members = \^false$/.test(cond)) continue; // members world
        // a failure branch: returns (or only messages) before any jump within the next few lines
        const body = lines.slice(i + 1, i + 6).join('\n');
        const fails = /return;|~mesbox|mes\(/.test(body) && !new RegExp(JUMP).test(body.split('return;')[0]);
        let r;
        if (fails && (r = cond.match(/^stat(?:_base)?\((\w+)\) < (\d+)$/))) { (req.stat ??= []).push([r[1], +r[2]]); continue; }
        if (fails && (r = cond.match(/^%(\w+) < (\^?\w+)$/))) {
            const v = r[2].startsWith('^') ? constants.get(r[2].slice(1)) : +r[2];
            const vt = VarPlayerType.getByName(r[1]);
            if (v !== undefined && !Number.isNaN(v) && vt) { (req.varp ??= []).push([r[1], VarPlayerType.getId(r[1]), v, vt.transmit]); continue; }
        }
        if (fails && (r = cond.match(/^inv_total\(inv, (\w+)\) (?:< 1|= 0)$/))) { const o = ObjType.getId(r[1]); if (o >= 0) { (req.items ??= []).push([o, 1]); continue; } }
        unread.push(cond);
    }
    return { req, unread };
}
/** delays after the op script starts: p_arrivedelay, p_delay(n), the ladder proc's p_delay(0) → ticks to the landing */
function opTicks(text: string): number {
    let t = 1;
    if (/p_arrivedelay/.test(text)) t += 1;
    for (const m of text.matchAll(/p_delay\((\d+)\)/g)) t += +m[1] + 1;
    if (/~climb_ladder/.test(text)) t += 1;
    return t;
}

// ---------------------------------------------------------------- doors
type Door = { id: number; level: number; x: number; z: number; shape: number; angle: number; kind: string; script: string; bits: [number, number, number][]; added: [number, number, number][]; open: [number, number, number] | null };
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
// gates (general_use/gates.rs2) open both halves in place the same way; the members gates (doubledoors.rs2) refuse only
// on a free world; Al Kharid's curtains (loc_1528/1529, misc_locs.rs2) loc_change for 200 ticks
const OPEN_IN_PLACE = new Set(['_door_closed', '_reverse_door_closed', '_door_left_closed', '_door_right_closed', '_reverse_door_left_closed', '_reverse_door_right_closed',
    '_gate_main_closed', '_gate_outer_closed', 'loc_1528', ...(Environment.node?.members ?? true ? ['membergatel', 'membergater'] : [])]);
const WALK_THROUGH = new Set(['_door_open_and_close', '_double_door_open_and_close_left', '_double_door_open_and_close_right']);
const handlerOf = (id: number, op: number): string | null => {
    const t = LocType.get(id);
    const s = ScriptProvider.getByTrigger(ServerTriggerType.OPLOC1 + (op - 1), id, t.category);
    if (!s) return null;
    const n: string = s.info.scriptName; // "[oploc1,_door_closed]"
    return n.slice(n.indexOf(',') + 1, -1);
};
const isWall = (shape: number) => (shape >= 0 && shape <= 3) || shape === 9;
// a door-specific handler that only guards a generic open (members gates, the Duel Arena gates: `if (map_members =
// ^false) { mes; return; }` then ~open_gate): a plain door. Anything with other conditions stays special (locked,
// keys, quests): the renderer treats it as a wall unless a transport covers it.
const OPEN_PROCS = /~(open_gate|open_outer_gate|open_double_doors_left|open_double_doors_right|open_and_close_door|open_and_close_double_door\w*)\(?/;
const specialKinds = new Map<string, string>();
function classifySpecial(script: string): string {
    if (specialKinds.has(script)) return specialKinds.get(script)!;
    let kind = 'special';
    const b = blockOf(`[oploc1,${script}]`);
    if (b && OPEN_PROCS.test(b.text)) {
        const { unread } = parseReqs(b.text);
        const loose = unread.filter(c => !/^(distance\(|loc_findnext|loc_category)/.test(c)); // the gate-pair search loop
        if (!loose.length && !/inv_total|stat\(|%\w+ [<>=]/.test(b.text)) kind = /open_and_close/.test(b.text) ? 'walkthrough' : 'door';
    }
    specialKinds.set(script, kind);
    return kind;
}
const flags = rsmod.collisionFlags;
const { changeLocCollision } = await imp('engine/GameMap.ts');
const ParamType = (await imp('cache/config/ParamType.ts')).default;
const NEXT_STAGE = ParamType.getByName('next_loc_stage')?.id ?? -1;
function locCollision(id: number, level: number, x: number, z: number, shape: number, angle: number, add: boolean) {
    const t = LocType.get(id);
    if (t.blockwalk) changeLocCollision(shape, angle, t.blockrange, t.length, t.width, t.active, x, z, level, add);
}
function setDoor(d: { id: number; level: number; x: number; z: number; shape: number; angle: number }, add: boolean) { locCollision(d.id, d.level, d.x, d.z, d.shape, d.angle, add); }
/** where a door's open variant goes (doors.rs2 _door_closed: loc_coord + ~door_open(angle, shape), angle + 1;
 *  _reverse_door_closed: in place, angle + 3; door_procs.rs2). null: a handler we don't simulate (gates, double doors:
 *  only the closed collision is removed) */
function openVariant(script: string, d: { id: number; x: number; z: number; shape: number; angle: number }): { id: number; x: number; z: number; angle: number } | null {
    const id = NEXT_STAGE >= 0 ? (LocType.get(d.id).params?.get(NEXT_STAGE) as number | undefined) : undefined;
    if (id === undefined || id < 0) return null;
    if (script === '_reverse_door_closed') return { id, x: d.x, z: d.z, angle: (d.angle + 3) % 4 };
    if (script !== '_door_closed') return null;
    const straight: Record<number, [number, number]> = { 0: [-1, 0], 1: [0, 1], 2: [1, 0], 3: [0, -1] };
    const diagonal: Record<number, [number, number]> = { 0: [0, 1], 1: [1, 0], 2: [0, -1], 3: [-1, 0] };
    const o = d.shape === 9 ? diagonal[d.angle] : d.shape === 0 ? straight[d.angle] : null;
    if (!o) return null;
    return { id, x: d.x + o[0], z: d.z + o[1], angle: (d.angle + 1) % 4 };
}
const doors: Door[] = [];
const kinds: Record<string, number> = {};
for (const l of locs) {
    if (!isWall(l.shape)) continue;
    const t = LocType.get(l.id);
    if ((t.op?.[0] ?? '').toLowerCase() !== 'open') continue;
    const script = handlerOf(l.id, 1) ?? '';
    let kind = OPEN_IN_PLACE.has(script) ? 'door' : WALK_THROUGH.has(script) ? 'walkthrough' : script ? 'special' : 'noscript';
    if (kind === 'special') kind = classifySpecial(script);
    // the door's open state, exactly as its script makes it: the closed loc's collision removed and (for the handlers
    // we simulate) the open variant's added where it goes. Diff the tiles around, then put the closed door back.
    const near: [number, number][] = [];
    for (let dx = -2; dx <= Math.max(2, t.width + 1); dx++) for (let dz = -2; dz <= Math.max(2, t.length + 1); dz++) near.push([l.x + dx, l.z + dz]);
    const before = near.map(([x, z]) => flags.get(x, z, l.level) >>> 0);
    const ov = kind === 'door' ? openVariant(script, l) : null;
    setDoor(l, false);
    if (ov) locCollision(ov.id, l.level, ov.x, ov.z, l.shape, ov.angle, true);
    const after = near.map(([x, z]) => flags.get(x, z, l.level) >>> 0);
    if (ov) locCollision(ov.id, l.level, ov.x, ov.z, l.shape, ov.angle, false);
    setDoor(l, true);
    const bits: [number, number, number][] = [], added: [number, number, number][] = [];
    near.forEach(([x, z], i) => { const r = (before[i] & ~after[i]) >>> 0, a = (after[i] & ~before[i]) >>> 0; if (r) bits.push([x, z, r]); if (a) added.push([x, z, a]); });
    doors.push({ ...l, kind, script, bits, added, open: ov ? [ov.id, ov.x, ov.z] : null });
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
/** a tile a player can stand on: allocated, no LOC / FLOOR / FLOOR_DECORATION (walls only block edges) */
const walkable = (x: number, z: number, y: number) => { const p = pack(flags.get(x, z, y)); return p !== 0xffff && (p & 0x700) === 0; };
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
// every interactive loc (LocType.active: what GameMap adds as a Loc entity) with what the engine's reachedLoc needs:
// [id, level, x, z, width, length, angle, shape, forceapproach] (raw width/length; reached() rotates). The bots travel
// to a tile from which the loc is reached (webwalk Goal::Loc), not "near" it: a tile beside a chest or crate can be on
// the wrong side or across a wall ("I can't reach that!": Kit, Vic at the banana crate, Mae at the Blue Moon chest).
{
    const out: number[][] = [];
    for (const l of locs) {
        const t = LocType.get(l.id);
        if (!t || !t.active) continue;
        out.push([l.id, l.level, l.x, l.z, t.width, t.length, l.angle, l.shape, t.forceapproach ?? 0]);
    }
    fs.writeFileSync(path.join(outDir, 'locs.json'), JSON.stringify(out) + '\n');
    console.log(`locs: ${out.length} interactive`);
}
fs.writeFileSync(path.join(outDir, 'doors.json'), JSON.stringify(doors.map(d => [d.id, d.level, d.x, d.z, d.shape, d.angle, d.kind, d.script, d.bits, d.added, d.open])) + '\n');
console.log(`doors: ${doors.filter(d => d.added.length).length} open states simulated (the open variant's collision added)`);

// ---------------------------------------------------------------- transports
// Every way to change place other than walking, from the content scripts (parse broadly, enable narrowly):
// - loc ops (stairs, ladders, trapdoors, shortcuts, …): for every loc op, the engine's own handler lookup
//   (ScriptProvider.getByTrigger: type script, else category, else global), then a landing parse of that block
//   (generalized from gen-routes' LAND parser: per-coord cases, if-chains, loc_angle switches, relative movecoords,
//   unconditional jumps). Blocks with conditions we can't read are skipped and listed in transports-skipped.json.
//   Simple conditions become requirements: `if (<fail>) { … return; }` with <fail> = stat(x) < N, %varp < ^c,
//   inv_total(inv, obj) < N / = 0, map_members = ^false.
// - curated: the boats (talk → choices → deck → plank), the teleport spells (magic_spells.dbrow), the amulet of
//   glory and games necklace (enchanted_jewellry). Spells/jewelry work from anywhere: the renderer only uses them at
//   the start of a trip.
type Edge = [number, number, number, number, number]; // from x, z → landing level, x, z
type Transport = {
    id: string; kind: string; name: string; level: number; edges: Edge[]; ticks: number; radius: number; anywhere?: boolean;
    loc?: [number, number, number, number]; pre?: number; npc?: [number, number, number, number]; button?: number; opheld?: [number[], number];
    choices?: string[]; useobj?: number; plank?: [number, number, number]; deck?: L3; req: Req & { coins?: number; anyOf?: number[]; magic?: number; runes?: [number, number][] };
    consume?: [number, number][]; coins?: number; src: string
};
const transports: Transport[] = [];
const skipped: unknown[] = [];
const MOVE_OPS = /^(climb|climb-up|climb-down|walk-up|walk-down|go-up|go-down|enter|exit|leave|cross|squeeze-through|crawl-through|jump|jump-over|jump-across|climb-over|climb-through|walk-across|walk-through|pass|go-through|board|descend|ascend|swing-on|balance|use|open)$/;
const parsed = new Map<string, { text: string; file: string } | null>();
// Ship gangplanks, off the deck (general_use/scripts/gangplank.rs2 [oploc1,_gangplank_disembark]): p_teleport one tile
// along the plank, p_delay(0), then p_telejump two more and a level down. The engine's teleport moves `coord` at once
// (PathingEntity.teleport), so the landing is 3 tiles out from where the player stood: x -3·d for west/east, z +3·d for
// north/south, with d = +1 for west/north and -1 for east/south (~gangplank_dir_mod). parseLanding can't read the
// calc() chain. Without these a bot left on a deck (failed plank click, relog or reload mid-voyage) has no path off.
function gangplankLand(angle: number): Land {
    const d = angle === 0 || angle === 1 ? 1 : -1;
    return { rel: angle === 0 || angle === 2 ? [-3 * d, -1, 0] : [0, -1, 3 * d] };
}
for (const l of locs) {
    const t = LocType.get(l.id);
    const ops: (string | null)[] = t.op ?? [];
    for (let i = 0; i < 5; i++) {
        const o = (ops[i] ?? '').toLowerCase();
        if (!o || !MOVE_OPS.test(o)) continue;
        if (i === 0 && o === 'open' && isWall(l.shape)) continue; // doors: the door layer
        const name = handlerOf(l.id, i + 1);
        if (!name) continue;
        const key = `[oploc${i + 1},${name}]`;
        if (!parsed.has(key)) parsed.set(key, blockOf(key));
        let b = parsed.get(key);
        if (!b) continue;
        let land = name === '_gangplank_disembark' ? gangplankLand(l.angle) : parseLanding(b.text, l);
        // a closed trapdoor (trapdoors.rs2 [oploc1,trapdoor]: loc_change to trapdoor_open): op1 opens it in place, then op1 on
        // the open variant climbs down. One transport: `pre` = the closed loc's id (Step: op it, then the climb op on `loc`).
        let climb = l, opn = i + 1, pre: number | undefined;
        if (!land) {
            const m = /loc_change\(\s*(\w+)/.exec(b.text);
            const oid = m ? LocType.getId(m[1]) : -1;
            const oname = oid >= 0 ? handlerOf(oid, 1) : null;
            const ob = oname ? blockOf(`[oploc1,${oname}]`) : null;
            const oland = ob ? parseLanding(ob.text, { ...l, id: oid }) : null;
            if (ob && oland) { land = oland; b = ob; climb = { ...l, id: oid }; opn = 1; pre = l.id; }
        }
        if (!land) continue;
        const { req, unread } = parseReqs(b.text);
        const id = `${key}@${l.x},${l.z},${l.level}`;
        if (unread.length) { skipped.push({ id, why: 'conditions', unread, file: b.file }); continue; }
        // approach tiles: where the engine's reached() holds for this loc (forceapproach-aware) and a player can stand
        const edges: Edge[] = [];
        for (let dx = -2; dx <= t.width + 1; dx++) for (let dz = -2; dz <= t.length + 1; dz++) {
            const [ax, az] = [l.x + dx, l.z + dz];
            if (!walkable(ax, az, l.level)) continue;
            if (!rsmod.reached(l.level, ax, az, l.x, l.z, t.width, t.length, 1, l.angle, l.shape, t.forceapproach)) continue;
            const to: L3 = land.abs ?? [l.level + land.rel![1], ax + land.rel![0], az + land.rel![2]];
            if (to[0] < 0 || to[0] > 3) continue;
            edges.push([ax, az, to[0], to[1], to[2]]);
        }
        if (!edges.length) { skipped.push({ id, why: 'no approach tile', file: b.file }); continue; }
        const bad = edges.filter(e => !walkable(e[3], e[4], e[2]));
        if (bad.length === edges.length) { skipped.push({ id, why: `landing not standable ${bad[0].slice(2)}`, file: b.file }); continue; }
        transports.push({ id, kind: 'loc', name: `${t.debugname} ${ops[i]}`, level: l.level, edges: edges.filter(e => walkable(e[3], e[4], e[2])), ticks: opTicks(b.text), radius: 0,
            loc: [climb.id, l.x, l.z, opn], ...(pre !== undefined ? { pre } : {}), req, src: b.file });
    }
}
// One-way walk-through doors, as (approach a → landing b) filters. Draynor Manor (quest_haunted.rs2):
// - the front doors' script refuses from the north ("The doors won't open.", coordz(coord) > coordz(loc_coord)) and
//   slams shut behind you: an entrance, north only. Their handler is quest-specific ("special"), so without this the
//   graph had no way in at all...
// - ...and used the back door inwards, which the server ignores (no message, no move; measured 2026-11-18 on the local
//   world: inside → out 3t as predicted, outside → in nothing). An exit, inside (z 3360) → outside (z 3361) only.
// Each rule gets the door and the approach a → landing b, and returns true (free), a Req (that direction needs it) or
// false (never). `onAxis(a, d)` is the content's ~check_axis(coord, loc_coord, loc_angle) (door_procs.rs2): standing on
// the door's own tile (angles 0/2 compare x, 1/3 compare z), which the scripts call "entering".
type DoorRule = (a: [number, number], b: [number, number], d: Door) => boolean | Req;
const onAxis = (a: [number, number], d: Door) => d.angle % 2 === 0 ? a[0] === d.x : a[1] === d.z;
const MOURNER_KEY = ObjType.getId('mournerkeytw');
const DOOR_RULES: Record<string, DoorRule> = {
    haunteddoorl: (a, b) => b[1] > a[1],
    haunteddoorr: (a, b) => b[1] > a[1],
    hauntedbackdoor: (a, b) => b[1] > a[1],
    // Biohazard, West Ardougne (area_ardougne_west/scripts/doors.rs2, quest_biohazard.rs2). Directions gated on WORN
    // items are left out: Caps counts the inventory only, so a bot carrying the gown would walk into a refusal.
    // - the mourner HQ's two ground doors (2551,3320 / 2551,3328): off the axis (inside) → out is a plain
    //   open_and_close_door2; in needs %biohazard in {poisoned_stew, found_distillator} and a worn doctor's gown. Exit only.
    mournerstewdoor: (a, b, d) => !onAxis(a, d),
    // - its upstairs door (1,2547,3325): from the door tile free; from the west a worn doctor's gown. One way.
    mournerstewdoorup: (a, b, d) => onAxis(a, d),
    // - the upstairs gate (1,2551,3325/6): leaving (off axis) free; entering with the mourner key carried (oploc1 checks
    //   inv_total(inv, mournerkeytw), so op1 with the key in the pack opens it, same as using the key).
    mournerquaters_gatel: (a, b, d) => !onAxis(a, d) || (MOURNER_KEY >= 0 ? { items: [[MOURNER_KEY, 1]] } : false),
    mournerquaters_gater: (a, b, d) => !onAxis(a, d) || (MOURNER_KEY >= 0 ? { items: [[MOURNER_KEY, 1]] } : false),
    // - Guidor's bedroom (3282,3382, quest_biohazard.rs2): leaving free; entering needs biohazard >= spoken_chemist and
    //   a worn priest gown and robe. Exit only.
    guidordoor: (a, b, d) => !onAxis(a, d),
    // Sheep Herder's plague pen (2594,3361/2, sheepherder_gate.rs2): entering (on axis) needs the quest started and the
    // plague jacket and trousers worn; leaving (x 2595 → 2594) is free. Exit only (Wyn Steel trapped in the pen,
    // "no path … 184 tiles searched", 2026-11-21).
    _sheepherder_gate: (a, b, d) => !onAxis(a, d),
    // Witch's House (quest_ball.rs2). The house and its garden are pockets behind quest doors; these are their exits.
    // - the front door (2901,3473, west wall): from the door tile (inside, check_axis = $leaving) it always opens via
    //   @open_witch_house_door(true); in needs the door key and %ballquest in [started, complete). Exit only.
    witchhousedoor: (a, b, d) => onAxis(a, d),
    // - the back door (2901,3465, north wall of the garden's back-door lane): op1 refuses while %ballquest <
    //   ball_unlocked_mousedoor, both ways. ballquest isn't transmitted, so a varp req would never hold for a bot; but a
    //   bot in the garden got there through this door (or the shed, later in the quest), so %ballquest is past the mouse
    //   door, and the witch's catch that resets it also teleports the player out (witch.rs2 p_teleport 0_45_54_49_0).
    //   Garden (on axis, z 3465) → porch only. Without it the garden was a sealed pocket: Mae Steel sat in its upper
    //   lane (2920,3466) on other quests, "no path … (100 tiles searched)" ×1326, 2026-11-21.
    witchbackdoor: (a, b, d) => onAxis(a, d),
    // Varrock east gate (3264,3405/6, area_varrock/scripts/east_gate.rs2): the only refusal is map_members = ^false, both
    // ways. Leaving Varrock (3263 → 3264) while %biohazard is in [given_distillator, found_secret) a guard searches you
    // first and takes ethenea / liquid honey / sulphuric broline, then lets you pass: a Biohazard quester carrying the
    // vials must not route through here (the quest spec walks this leg itself).
    _varrock_gate: () => Environment.node?.members ?? true,
    // Fishing Guild door (2611,3394, skill_fishing/scripts/fishing_guild.rs2 oploc1,loc_2025): entering (off the door's tile)
    // needs Fishing 68; leaving from the door tile is free. The guild has the bank (2585,3418-3422), a range (2616,3396)
    // and the lobster/swordfish spots (fish_tiers, 2026-11-25).
    loc_2025: (a, b, d) => onAxis(a, d) || { stat: [['fishing', 68]] },
    // Champions' Guild door (3191,3363, area_varrock/scripts/champions_guild.rs2 [oploc1,championdoor]): `%qp < 32` refuses
    // before the axis check, so both ways need 32 quest points (%qp, varp 101, transmitted). Scavvo's rune store and Valaine's
    // shop are upstairs (supply.rs guild_plan).
    championdoor: () => ({ varp: [['qp', VarPlayerType.getId('qp'), 32, VarPlayerType.getByName('qp')?.transmit ?? true]] }),
};
const ruleOf = (d: Door) => DOOR_RULES[d.script] ?? DOOR_RULES[LocType.get(d.id).debugname ?? ''];
// walk-through doors (open_and_close): the op itself puts the player on the far side of the door
for (const d of doors.filter(d => d.kind === 'walkthrough' || (d.kind === 'special' && ruleOf(d)))) {
    const t = LocType.get(d.id);
    const rule = ruleOf(d);
    const byReq = new Map<string, { req: Req; edges: Edge[] }>();
    const sides: [number, number][] = [];
    for (let dx = -1; dx <= 1; dx++) for (let dz = -1; dz <= 1; dz++) {
        const [ax, az] = [d.x + dx, d.z + dz];
        if (walkable(ax, az, d.level) && rsmod.reached(d.level, ax, az, d.x, d.z, t.width, t.length, 1, d.angle, d.shape, t.forceapproach)) sides.push([ax, az]);
    }
    for (const a of sides) for (const b of sides) {
        if ((a[0] === b[0] && a[1] === b[1]) || rsmod.canTravel(d.level, a[0], a[1], b[0] - a[0], b[1] - a[1], 1, 0, CollisionType.NORMAL)) continue;
        /* diagonal-wall doors (shape 9) do join diagonal tiles (rsarmy-4c); otherwise straight through: the door script moves you across, never diagonally (bkfortressdoor3 lands on 3025,3511, not the exported 3025,3510: a walking quester stood at it forever, 2026-11-18) */
        if (!(Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) === 1 || (d.shape === 9 && Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1])) === 1))) continue;
        const r = rule ? rule(a, b, d) : true;
        if (r === false) continue;
        const req: Req = r === true ? {} : r;
        const k = JSON.stringify(req);
        if (!byReq.has(k)) byReq.set(k, { req, edges: [] });
        byReq.get(k)!.edges.push([a[0], a[1], d.level, b[0], b[1]]);
    }
    for (const [k, { req, edges }] of byReq) {
        const gated = k !== '{}';
        transports.push({ id: `walkthrough@${d.x},${d.z},${d.level}${gated ? ':req' : ''}`, kind: 'loc', name: `${t.debugname} (walk through${gated ? ', gated' : ''})`, level: d.level, edges, ticks: 3, radius: 1, loc: [d.id, d.x, d.z, 1], req, src: d.script });
    }
}
// Curated loc ops the landing parser can't read or the op list doesn't name (op1 "Board" isn't a MOVE_OP):
// - West Ardougne's stew fence (general_use/scripts/fence.rs2 [oploc1,mournerstewfence], 2541,3331 east wall): Climb-over
//   both ways, unconditional. From the start tile: facesquare, p_delay(0), agility_exactmove p_delay(2), teleport.
// - Hazeel Cult sewer rafts (quest_hazeelcult.rs2 [oploc1,hazeelsewerraft]): every raft but the cave's own (2567,9679)
//   floats back to the cave entrance (0_40_151_7_16 = 2567,9680), unconditionally. The cave's raft goes forward by the
//   %hazeelcult_valves bit count (a per-player puzzle state, not a minimum): left to the quester.
const CURATED: { id: string; name: string; loc: [number, number, number, number]; stand: [number, number]; land: L3; ticks: number; src: string }[] = [
    { id: 'stewfence-e', name: 'mournerstewfence Climb-over (east)', loc: [2068, 2541, 3331, 1], stand: [2541, 3331], land: [0, 2542, 3331], ticks: 5, src: 'general_use/scripts/fence.rs2' },
    { id: 'stewfence-w', name: 'mournerstewfence Climb-over (west)', loc: [2068, 2541, 3331, 1], stand: [2542, 3331], land: [0, 2541, 3331], ticks: 5, src: 'general_use/scripts/fence.rs2' },
    // The Tree Gnome Stronghold's south gate (area_gnome/scripts/gnome_gate.rs2 [oploc1,gnome_areagate], loc 190 at
    // 2459,3383, 5x2): the script walks you to the entrance tile of your side (loc + (2, -1) south, + (2, 2) north), opens
    // it and forcemoves 3 tiles across. Its op isn't a MOVE_OP ("Open") and the landing is a forcemove, so nothing
    // parsed it: the Stronghold (Gnome agility course, Grand Tree) had no way in. Refusals left out: entering at
    // %grandtree = obtained_lumber_order, leaving at released_prison (Grand Tree questers only), and the first entry
    // from the south with %femi_help = 0 while Femi stands within 6 (she spawns at 2459,3382) opens her boxes chat
    // instead of crossing: quest::train's Agility step crosses itself, answering her.
    { id: 'gnomegate-n', name: 'gnome_areagate Open (into the Stronghold)', loc: [190, 2459, 3383, 1], stand: [2461, 3382], land: [0, 2461, 3385], ticks: 4, src: 'area_gnome/scripts/gnome_gate.rs2' },
    { id: 'gnomegate-s', name: 'gnome_areagate Open (out of the Stronghold)', loc: [190, 2459, 3383, 1], stand: [2461, 3385], land: [0, 2461, 3382], ticks: 5, src: 'area_gnome/scripts/gnome_gate.rs2' },
];
{
    const RAFT = LocType.getId?.('hazeelsewerraft') ?? 2849;
    for (const l of locs) {
        if (l.id !== RAFT || (l.x === 2567 && l.z === 9679)) continue;
        CURATED.push({ id: `hazeelraft-back@${l.x},${l.z}`, name: 'hazeelsewerraft Board (back to the cave)', loc: [l.id, l.x, l.z, 1], stand: [-1, -1], land: [0, 2567, 9680], ticks: 1, src: 'quest_hazeelcult.rs2 [oploc1,hazeelsewerraft]' });
    }
}
for (const c of CURATED) {
    const t = LocType.get(c.loc[0]);
    const l = locs.find(l => l.id === c.loc[0] && l.x === c.loc[1] && l.z === c.loc[2]);
    if (!l || !walkable(c.land[1], c.land[2], c.land[0])) { skipped.push({ id: `curated:${c.id}`, why: 'loc missing or landing not walkable' }); continue; }
    const stands: [number, number][] = [];
    if (c.stand[0] >= 0) stands.push(c.stand);
    else for (let dx = -2; dx <= t.width + 1; dx++) for (let dz = -2; dz <= t.length + 1; dz++) {
        const [ax, az] = [l.x + dx, l.z + dz];
        if (walkable(ax, az, l.level) && rsmod.reached(l.level, ax, az, l.x, l.z, t.width, t.length, 1, l.angle, l.shape, t.forceapproach)) stands.push([ax, az]);
    }
    const edges: Edge[] = stands.filter(([x, z]) => walkable(x, z, l.level)).map(([x, z]) => [x, z, c.land[0], c.land[1], c.land[2]]);
    if (!edges.length) { skipped.push({ id: `curated:${c.id}`, why: 'no approach tile' }); continue; }
    transports.push({ id: `curated:${c.id}`, kind: 'loc', name: c.name, level: l.level, edges, ticks: c.ticks, radius: 0, loc: c.loc, req: {}, src: c.src });
}
// rune altars (skill_runecraft: [oplocu,_rc_ruins] → @teleport_to_ruins: the site's talisman on its ruins, p_delay(1),
// p_telejump(enter_coord) within 2; [oploc1,_rc_exit_portal] → exit_coord within 2). Sites from runecraft.dbrow by
// type = the ruins'/portal's param rune_type. Using the talisman is an item requirement like any other.
{
    const RUNE_TYPE = ParamType.getByName('rune_type')?.id ?? -1;
    const rows = new Map<number, { name: string; talisman: number; enter: L3; exit: L3 }>();
    for (const blk of fs.readFileSync(path.join(scriptsDir, 'skill_runecraft/configs/runecraft.dbrow'), 'utf8').split(/^(?=\[)/m)) {
        const f = (k: string) => blk.match(new RegExp(`^data=${k},([^,\n]*)`, 'm'))?.[1];
        const type = f('type'), tal = f('talisman'), en = f('enter_coord'), ex = f('exit_coord');
        if (!type || !tal || !en || !ex) continue;
        rows.set(+type, { name: f('name') ?? tal, talisman: ObjType.getId(tal), enter: coordOf(en), exit: coordOf(ex) });
    }
    let nr = 0, np = 0;
    for (const l of locs) {
        const t = LocType.get(l.id);
        const dn: string = t.debugname ?? '';
        const ruins = dn.endsWith('temple_ruined'), portal = dn.endsWith('temple_exit_portal');
        if (!ruins && !portal) continue;
        const row = rows.get(RUNE_TYPE >= 0 ? (t.params?.get(RUNE_TYPE) as number) : -1);
        if (!row || row.talisman < 0) continue;
        const to = ruins ? row.enter : row.exit;
        const edges: Edge[] = [];
        for (let dx = -2; dx <= t.width + 1; dx++) for (let dz = -2; dz <= t.length + 1; dz++) {
            const [ax, az] = [l.x + dx, l.z + dz];
            if (walkable(ax, az, l.level) && rsmod.reached(l.level, ax, az, l.x, l.z, t.width, t.length, 1, l.angle, l.shape, t.forceapproach)) edges.push([ax, az, to[0], to[1], to[2]]);
        }
        if (!edges.length) continue;
        if (ruins) {
            transports.push({ id: `ruins:${row.name}@${l.x},${l.z}`, kind: 'loc', name: `${row.name} ruins (talisman)`, level: l.level, edges, ticks: 3, radius: 2,
                loc: [l.id, l.x, l.z, 0], useobj: row.talisman, req: { items: [[row.talisman, 1]] }, src: 'skill_runecraft/scripts/runecraft.rs2 [oplocu,_rc_ruins]' } as Transport);
            nr++;
        } else {
            transports.push({ id: `portal:${row.name}@${l.x},${l.z}`, kind: 'loc', name: `${row.name} altar exit portal`, level: l.level, edges, ticks: 1, radius: 2,
                loc: [l.id, l.x, l.z, 1], req: {}, src: 'skill_runecraft/scripts/runecraft.rs2 [oploc1,_rc_exit_portal]' });
            np++;
        }
    }
    console.log(`rune altars: ${nr} ruins (talisman), ${np} exit portals`);
}
// boats (nav.rs boats, user 2026-11-17): talk to the sailor near `stand`, the choices pay the fare (30 coins) and sail,
// the voyage drops us on the deck (level 1), then the plank. Positions from sailors.rs2 / customs_officer.rs2 / gangplank.rs2.
const BOATS: { name: string; stand: [number, number]; npc: number; choices: string[]; deck: L3; plank: [number, number, number]; land: [number, number] }[] = [
    { name: 'Port Sarim → Karamja', stand: [3029, 3217], npc: 376, choices: ['Yes please.'], deck: [1, 2956, 3143], plank: [2082, 2956, 3144], land: [2956, 3145] },
    { name: 'Karamja → Port Sarim', stand: [2956, 3145], npc: 380, choices: ['journey on this ship', 'Search away', 'Ok.'], deck: [1, 3032, 3217], plank: [2084, 3031, 3217], land: [3029, 3217] },
    { name: 'Brimhaven → Ardougne', stand: [2772, 3233], npc: 380, choices: ['journey on this ship', 'Search away', 'Ok.'], deck: [1, 2683, 3268], plank: [2086, 2683, 3269], land: [2683, 3271] },
    { name: 'Ardougne → Brimhaven', stand: [2683, 3271], npc: 381, choices: ['Yes please.'], deck: [1, 2775, 3234], plank: [2088, 2774, 3234], land: [2772, 3233] }
];
for (const b of BOATS) {
    // from any tile within 2 of the sailor's spot (nav.rs walked near, then OPNPC paths to the npc): Musa Point's
    // stand tile has a one-sided wall, so it can be left by walking but not entered
    const near: Edge[] = [];
    for (let dx = -2; dx <= 2; dx++) for (let dz = -2; dz <= 2; dz++) if (walkable(b.stand[0] + dx, b.stand[1] + dz, 0)) near.push([b.stand[0] + dx, b.stand[1] + dz, 0, b.land[0], b.land[1]]);
    transports.push({ id: `boat:${b.name}`, kind: 'boat', name: b.name, level: 0, edges: near, ticks: 16, radius: 2,
        npc: [b.npc, b.stand[0], b.stand[1], 1], choices: b.choices, deck: b.deck, plank: b.plank, req: { coins: 30 }, coins: 30, src: 'gen-fleet-sites.py BOATS (sailors.rs2, customs_officer.rs2)' });
}
// Waterfall's raised room (quest_waterfall.rs2 [oploc1,baxtorian_door_2_waterfall_quest]): the room past Glarial's
// key (the key's teleport lands on 2604,9901) is a sealed pocket in the collision map. Its door at (2604,9900) is a wall,
// so it sits in the door layer, but its script teleports the player to ^waterfall_original_room_door_coord
// (0_40_154_6_45 = 2566,9901) rather than letting them walk through. Without this edge a bot left in the room had no way
// out at all (Ula Steel, "RECOVER HELP: no known way down" at 2602,9910, 2026-11-20). From inside only: the script
// says "The door is locked." from the other side. The quester opens it from (2604,9901) (waterfall.rs escape).
// The rest of the way out (map m40_154, same script): corridor (2568,9894) ↔ the main dungeon (2568,9892) through the
// south door, which op1 never opens ("locked on both sides": coordz(coord) < 9895), only Baxtorian's key used on it
// (oplocu: opens it and walks through); the main dungeon's door (2575,9861) teleports to the ledge (0_39_54_15_7 =
// 2511,3463); the ledge's barrel (Get in) drops to the riverside (^waterfall_fail_coord = 2527,3413).
const BAXTORIAN_KEY = 298;
const WATERFALL: { id: string; name: string; loc: [number, number, number, number]; stand: [number, number]; land: L3; useobj?: number; ticks: number }[] = [
    { id: 'raised-out', name: 'Waterfall raised room door (out)', loc: [2002, 2604, 9900, 1], stand: [2604, 9901], land: [0, 2566, 9901], ticks: 4 },
    // (the door is on the north edge of its own tile: the key from the north steps onto the door tile, already south of
    // the wall; the key from that tile steps through to the north. waterfall.rs escape_actions, live 2026-11-19)
    { id: 'south-door-out', name: 'Waterfall south door (Baxtorian key, out)', loc: [2002, 2568, 9893, 0], stand: [2568, 9894], land: [0, 2568, 9893], useobj: BAXTORIAN_KEY, ticks: 3 },
    { id: 'south-door-in', name: 'Waterfall south door (Baxtorian key, in)', loc: [2002, 2568, 9893, 0], stand: [2568, 9893], land: [0, 2568, 9894], useobj: BAXTORIAN_KEY, ticks: 3 },
    { id: 'dungeon-door-out', name: 'Waterfall dungeon door (to the ledge)', loc: [2000, 2575, 9861, 1], stand: [2575, 9862], land: [0, 2511, 3463], ticks: 2 },
    { id: 'ledge-barrel', name: 'Waterfall ledge barrel (to the riverside)', loc: [2022, 2512, 3463, 1], stand: [2511, 3463], land: [0, 2527, 3413], ticks: 3 },
];
for (const t of WATERFALL) {
    if (!walkable(t.stand[0], t.stand[1], 0) || !walkable(t.land[1], t.land[2], t.land[0])) { skipped.push({ id: `waterfall:${t.id}`, why: 'stand or landing not walkable' }); continue; }
    transports.push({ id: `waterfall:${t.id}`, kind: 'loc', name: t.name, level: 0, edges: [[t.stand[0], t.stand[1], t.land[0], t.land[1], t.land[2]]],
        ticks: t.ticks, radius: 0, loc: t.loc, ...(t.useobj ? { useobj: t.useobj } : {}), req: t.useobj ? { items: [[t.useobj, 1]] } : {},
        src: 'quest_waterfall.rs2 (curated)' });
}
// Witch's House shed (quest_ball.rs2 [oplocu,witchsheddoor]): the shed (x 2934..2937, z 3459..3467, 24 tiles) is a
// pocket behind its door (2934,3463, west wall of the door tile, which is inside). The shed key used from inside always
// opens it and lands on 2933,3463 in the garden (~open_and_close_door2, $entering = true: no hunt for players, no
// glob); op1 only once %ballquest >= ball_defeated_experiment, which a bot can't see. Inwards stays the quester's
// (quest/ball.rs): it spawns the shapeshifter. Without this edge a Steel fleeing the shapeshifter at 0 food had "no path
// from (0, 2934, 3463) (24 tiles searched)" for its flee, its rest and its food trip, and died (Zed, Lux Steel, 2026-11-22).
const WITCH_SHEDKEY = 2411;
for (const t of [{ id: 'shed-out', name: "Witch's shed door (shed key, out)", loc: [2863, 2934, 3463, 0], stand: [2934, 3463], land: [0, 2933, 3463] as L3 }]) {
    if (!walkable(t.stand[0], t.stand[1], 0) || !walkable(t.land[1], t.land[2], t.land[0])) { skipped.push({ id: `ball:${t.id}`, why: 'stand or landing not walkable' }); continue; }
    transports.push({ id: `ball:${t.id}`, kind: 'loc', name: t.name, level: 0, edges: [[t.stand[0], t.stand[1], t.land[0], t.land[1], t.land[2]]],
        ticks: 3, radius: 0, loc: t.loc, useobj: WITCH_SHEDKEY, req: { items: [[WITCH_SHEDKEY, 1]] }, src: 'quest_ball.rs2 [oplocu,witchsheddoor] (curated)' } as Transport);
}
// Troll country (quest_death.rs2, quest_troll.rs2; quest/death.rs and quest/troll.rs hop the same edges themselves). The
// landing parser drops all of these without a skipped entry: if/else on loc_angle (the pass), movecoord(loc_coord, …)
// (the stronghold stairs), labels (the rockslide), calc() chains (the stile) and forcemove climbs. Curated, so the
// rest of the bots can walk out of every pocket (Ned Steel: "no path from (1, 2906, 3541)", Harold's room, 2026-11-26)
// and a Steel's Travel crosses troll country. Gates: %death_map (315: its stage bits only) and %troll_quest (317) are perm
// varps the server never transmits; quest::troll::learn feeds them from the journal (swarm::known). The climbs can fail
// (stat_random at Agility 15 ≈ 1 in 3): radius 1, and travel.rs bans a transport after 3 fails.
{
    const id = (n: string) => LocType.getId(n);
    const vp = (name: string, min: number): Req => { const vt = VarPlayerType.getByName(name); return { varp: [[name, VarPlayerType.getId(name), min, !!vt?.transmit]] }; };
    const ag15: [string, number][] = [['agility', 15]];
    const BOOTS = ObjType.getId('death_climbingboots');
    const near = (l: { level: number; x: number; z: number; id: number; angle: number; shape: number }): [number, number][] => {
        const t = LocType.get(l.id), out: [number, number][] = [];
        for (let dx = -2; dx <= t.width + 1; dx++) for (let dz = -2; dz <= t.length + 1; dz++) {
            const [ax, az] = [l.x + dx, l.z + dz];
            if (walkable(ax, az, l.level) && rsmod.reached(l.level, ax, az, l.x, l.z, t.width, t.length, 1, l.angle, l.shape, t.forceapproach)) out.push([ax, az]);
        }
        return out;
    };
    type T = { tid: string; name: string; l: typeof locs[number]; edges: [number, number, L3][]; req: Req; ticks: number; radius: number; src: string };
    const out: T[] = [];
    const at = (n: string, level: number, x: number, z: number) => locs.find(l => l.id === id(n) && l.level === level && l.x === x && l.z === z);
    const fixed = (tid: string, n: string, lc: L3, stand: [number, number], land: L3, req: Req, ticks: number, src: string) => {
        const l = at(n, lc[0], lc[1], lc[2]);
        if (!l) { skipped.push({ id: `troll:${tid}`, why: `loc ${n} missing at ${lc}` }); return; }
        out.push({ tid, name: `${n} (${tid})`, l, edges: [[stand[0], stand[1], land]], req, ticks, radius: 0, src });
    };
    const D = 'quest_death.rs2', TR = 'quest_troll.rs2';
    // Death Plateau: Tenzing's hut (door tile inside), his back door (door tile inside), the stile, Harold's room
    fixed('hut-out', 'death_sherpa_door', [0, 2822, 3555], [2822, 3555], [0, 2823, 3555], {}, 3, D);
    fixed('hut-in', 'death_sherpa_door', [0, 2822, 3555], [2823, 3555], [0, 2822, 3555], vp('death_map', constants.get('death_spoken_tenzing') ?? 2), 3, D);
    fixed('backdoor-in', 'death_sherpa_backdoor', [0, 2820, 3557], [2820, 3558], [0, 2820, 3557], {}, 3, D);
    fixed('backdoor-out', 'death_sherpa_backdoor', [0, 2820, 3557], [2820, 3557], [0, 2820, 3558], vp('death_map', constants.get('death_got_map') ?? 7), 3, D);
    fixed('stile-n', 'death_fullstyle', [0, 2817, 3562], [2817, 3561], [0, 2817, 3564], {}, 5, D);
    fixed('stile-s', 'death_fullstyle', [0, 2817, 3562], [2817, 3564], [0, 2817, 3561], {}, 5, D);
    fixed('harold-out', 'death_harold_door', [1, 2906, 3543], [2906, 3542], [1, 2906, 3543], {}, 3, D);
    // the arena: in and out west always (Dad shouts once), the north exit once Dad is beaten
    fixed('arena-in', 'troll_stronghold_arena_entrance_left', [0, 2897, 3618], [2896, 3618], [0, 2897, 3618], {}, 3, TR);
    fixed('arena-out-w', 'troll_stronghold_arena_entrance_left', [0, 2897, 3618], [2897, 3618], [0, 2896, 3618], {}, 3, TR);
    fixed('arena-out-n', 'troll_stronghold_arena_exit_left', [0, 2916, 3629], [2916, 3628], [0, 2916, 3629], vp('troll_quest', constants.get('troll_defeated_dad') ?? 20), 3, TR);
    fixed('arena-in-n', 'troll_stronghold_arena_exit_left', [0, 2916, 3629], [2916, 3629], [0, 2916, 3628], vp('troll_quest', constants.get('troll_defeated_dad') ?? 20), 3, TR);
    // the prison door (door tile east): opened once with the key (it unlocks %troll_quest = entered_prison), freely after
    const entered = constants.get('troll_entered_prison') ?? 30;
    fixed('prison-in', 'troll_stronghold_prison_door_closed', [1, 2848, 10107], [2847, 10107], [1, 2848, 10107], vp('troll_quest', entered), 3, TR);
    fixed('prison-in-key', 'troll_stronghold_prison_door_closed', [1, 2848, 10107], [2847, 10107], [1, 2848, 10107], { items: [[ObjType.getId('troll_key_prison'), 1]] }, 3, TR);
    fixed('prison-out', 'troll_stronghold_prison_door_closed', [1, 2848, 10107], [2848, 10107], [1, 2847, 10107], vp('troll_quest', entered), 3, TR);
    // the secret door into the prison from outside: once Godric is free (or the back exit was used: a varp we don't track)
    fixed('secret-in', 'troll_stronghold_entrance', [0, 2827, 3647], [2827, 3646], coordOf('0_44_157_7_2'), vp('troll_quest', constants.get('troll_freed_godric') ?? 40), 2, TR);
    for (const l of locs) {
        const n = LocType.get(l.id).debugname ?? '';
        const e: [number, number, L3][] = [];
        let req: Req = {}, ticks = 2, radius = 0;
        if (n === 'troll_climbingrocks') {
            // @rockslide_obstacle: to loc ± 1 on the far side; %troll_quest >= started, Agility 15, boots from z 3611
            for (const [ax, az] of near(l)) {
                const land: L3 = az > l.z ? [0, l.x, l.z - 1] : az < l.z ? [0, l.x, l.z + 1] : ax > l.x ? [0, l.x - 1, l.z] : [0, l.x + 1, l.z];
                if (Math.abs(ax - l.x) + Math.abs(az - l.z) !== 1) continue;
                const r: Req = { ...vp('troll_quest', constants.get('troll_started') ?? 10), stat: ag15, ...(az === 3611 ? { worn: [BOOTS] } : {}) } as Req;
                out.push({ tid: `rocks@${l.x},${l.z}:${ax},${az}`, name: `troll_climbingrocks Climb (${ax},${az})`, l, edges: [[ax, az, land]], req: r, ticks: 4, radius: 1, src: TR });
            }
            continue;
        } else if (n === 'troll_climbingrocks_top' || n === 'troll_climbingrocks_bottom') {
            // exactmove 3 across (top), forcemove 2 + 1 (bottom): from the tile beside it in x, to 3 tiles on
            for (const ax of [l.x - 1, l.x + 1]) if (walkable(ax, l.z, 0)) e.push([ax, l.z, [0, ax < l.x ? ax + 3 : ax - 3, l.z]]);
            req = { stat: ag15 }; ticks = 3; radius = 1;
        } else if (n === 'death_climbingrocks_bottom') {
            e.push([l.x, l.z - 1, [0, l.x, l.z + 2]]); req = { worn: [BOOTS] } as Req; ticks = 4; radius = 1;
        } else if (n === 'death_climbingrocks_top') {
            e.push([l.x, l.z + 1, [0, l.x, l.z - 2]]); req = { worn: [BOOTS] } as Req; ticks = 4; radius = 1;
        } else if (n === 'troll_pass_entrance' || n === 'troll_pass_exit') {
            const to = coordOf(n === 'troll_pass_entrance' ? (l.angle === 0 ? '0_45_156_27_35' : '0_45_156_27_51') : (l.angle === 0 ? '0_45_57_28_6' : '0_45_56_24_59'));
            for (const [ax, az] of near(l)) e.push([ax, az, to]);
            ticks = 1;
        } else if (n === 'troll_stronghold_stairs' || n === 'troll_stronghold_stairstop') {
            // switch_int(loc_angle): movecoord(loc_coord, dx, dlevel, dz)
            const up = n === 'troll_stronghold_stairs';
            const off: Record<number, [number, number, number]> = up ? { 0: [0, 1, 3], 1: [3, 1, 0], 2: [0, 1, -1] } : { 0: [0, -1, -2], 1: [-2, -1, 0], 2: [0, -1, 3] };
            const o = off[l.angle];
            if (!o) continue;
            for (const [ax, az] of near(l)) e.push([ax, az, [l.level + o[1], l.x + o[0], l.z + o[2]]]);
            ticks = 2;
        } else continue;
        if (e.length) out.push({ tid: `${n}@${l.x},${l.z},${l.level}`, name: n, l, edges: e, req, ticks, radius, src: n.startsWith('death') ? D : TR });
    }
    let nt = 0;
    for (const t of out) {
        const edges: Edge[] = t.edges.filter(([x, z, to]) => walkable(x, z, t.l.level) && walkable(to[1], to[2], to[0])).map(([x, z, to]) => [x, z, to[0], to[1], to[2]]);
        if (!edges.length) { skipped.push({ id: `troll:${t.tid}`, why: 'stand or landing not walkable', edges: t.edges }); continue; }
        transports.push({ id: `troll:${t.tid}`, kind: 'loc', name: t.name, level: t.l.level, edges, ticks: t.ticks, radius: t.radius, loc: [t.l.id, t.l.x, t.l.z, 1], req: t.req, src: `${t.src} (curated)` });
        nt++;
    }
    console.log(`troll country: ${nt} transports (curated)`);
}
// teleport spells (skill_magic/configs/magic_spells.dbrow; teleport.rs2: the button runs in the read step, p_delay(2),
// then the jump: the first click at the landing counts 4 ticks after the button). Landing: map_findsquare radius 2.
const ifIds = new Map<string, number>();
for (const line of fs.readFileSync(path.join(root, 'server/content/pack/interface.pack'), 'utf8').split('\n')) { const m = line.match(/^(\d+)=(.+)$/); if (m) ifIds.set(m[2], +m[1]); }
const QUEST_SPELL: Record<string, [string, string]> = { ardougne_teleport: ['elenaquest', 'elena_complete_read_scroll'], watchtower_teleport: ['itwatchtower', 'itwatchtower_complete'], trollheim_teleport: ['eadgar_quest', 'eadgar_complete'] };
for (const blk of fs.readFileSync(path.join(scriptsDir, 'skill_magic/configs/magic_spells.dbrow'), 'utf8').split(/^(?=\[)/m)) {
    if (!blk.startsWith('[magic_spell_teleport_')) continue;
    const f = (k: string) => blk.match(new RegExp(`^data=${k},(.*)$`, 'm'))?.[1];
    const spell = f('spell')!.replace('^', '');
    const to = coordOf(f('tele_coord')!);
    const runes: [number, number][] = [];
    const rr = f('runesrequired')!.split(',');
    for (let i = 0; i + 1 < rr.length; i += 2) if (rr[i] !== 'null') runes.push([ObjType.getId(rr[i]), +rr[i + 1]]);
    const button = ifIds.get(`magic:${spell}`);
    const req: Transport['req'] = { magic: +f('levelrequired')!, runes };
    const q = QUEST_SPELL[spell];
    if (q) { const vt = VarPlayerType.getByName(q[0]); if (!vt) continue; req.varp = [[q[0], VarPlayerType.getId(q[0]), constants.get(q[1]) ?? 999, vt.transmit]]; }
    if (button === undefined) { skipped.push({ id: spell, why: 'no magic button' }); continue; }
    transports.push({ id: `spell:${spell}`, kind: 'spell', name: spell.replace(/_/g, ' '), level: -1, edges: [[0, 0, to[0], to[1], to[2]]], ticks: 4, radius: 2, anywhere: true,
        button, req, consume: runes, src: 'skill_magic/configs/magic_spells.dbrow' });
}
// jewelry (general/scripts/enchanted_jewellry): rub (opheld4), pick the place; glory lands exactly, the games necklace
// via map_findsquare radius 2 and waits p_delay(1) before its choice box
const glory = [1706, 1708, 1710, 1712].filter(o => ObjType.get(o));
for (const [choice, c] of [['Edgeville.', '0_48_54_15_40'], ['Karamja.', '0_45_49_38_40'], ['Draynor Village.', '0_48_50_33_51'], ['Al Kharid.', '0_51_49_29_27']] as const) {
    const to = coordOf(c);
    transports.push({ id: `glory:${choice}`, kind: 'item', name: `amulet of glory → ${choice.replace('.', '')}`, level: -1, edges: [[0, 0, to[0], to[1], to[2]]], ticks: 5, radius: 0, anywhere: true,
        opheld: [glory, 4], choices: [choice], req: { anyOf: glory }, consume: [[1704, 0]], src: 'general/scripts/enchanted_jewellry/amulet_of_glory.rs2' });
}
const games = [3853, 3855, 3857, 3859, 3861, 3863, 3865, 3867];
{
    const to = coordOf('0_34_77_31_12');
    transports.push({ id: 'games:Burthorpe', kind: 'item', name: 'games necklace → Burthorpe', level: -1, edges: [[0, 0, to[0], to[1], to[2]]], ticks: 6, radius: 2, anywhere: true,
        opheld: [games, 4], choices: ['Burthorpe Games Rooms.'], req: { anyOf: games }, src: 'general/scripts/enchanted_jewellry/necklace_of_minigames.rs2' });
}
// the ring of dueling (ring_of_dueling.rs2): rub, p_delay(1), pick the place; the Castle Wars option (rsarmy content,
// castle-wars) lands in the lobby by map_findsquare radius 3 (~cw_lobby_square). The lobby has no way in on foot.
const duel = [2552, 2554, 2556, 2558, 2560, 2562, 2564, 2566].filter(o => ObjType.get(o));
for (const [choice, c, r] of [['Al Kharid Duel Arena.', '0_51_50_51_35', 2], ['Castle Wars Arena.', '0_38_48_10_14', 3]] as const) {
    const to = coordOf(c);
    if (choice.startsWith('Castle') && !fs.readFileSync(path.join(scriptsDir, 'general/scripts/enchanted_jewellry/ring_of_dueling.rs2'), 'utf8').includes(choice)) continue;
    transports.push({ id: `duel:${choice}`, kind: 'item', name: `ring of dueling → ${choice.replace('.', '')}`, level: -1, edges: [[0, 0, to[0], to[1], to[2]]], ticks: 6, radius: r, anywhere: true,
        opheld: [duel, 4], choices: [choice], req: { anyOf: duel }, src: 'general/scripts/enchanted_jewellry/ring_of_dueling.rs2' });
}
const byKind: Record<string, number> = {};
for (const t of transports) byKind[t.kind] = (byKind[t.kind] ?? 0) + 1;
const gated = transports.filter(t => t.req.stat?.length || t.req.varp?.length || t.req.items?.length || t.req.worn?.length).length;
console.log(`transports: ${transports.length} ${JSON.stringify(byKind)} (${gated} loc transports with requirements); ${skipped.length} skipped (transports-skipped.json)`);
// obj store values: the renderer prices what a transport consumes (coins, runes, charges)
const prices: Record<number, number> = {};
for (const t of transports) for (const [o] of [...(t.consume ?? []), ...(t.req.runes ?? [])]) prices[o] = ObjType.get(o).cost;
for (const o of glory) prices[o] = ObjType.get(o).cost;
fs.writeFileSync(path.join(outDir, 'transports.json'), JSON.stringify({ transports, prices }) + '\n');
fs.writeFileSync(path.join(outDir, 'transports-skipped.json'), JSON.stringify(skipped, null, 1) + '\n');

// ---------------------------------------------------------------- stamp
const git = (dir: string) => { try { return execSync(`git -C ${dir} rev-parse HEAD`, { encoding: 'utf8' }).trim(); } catch { return 'unknown'; } };
// bump when this generator's output changes for the same engine/content (the bots' render cache keys on it)
const GEN_VERSION = 15; // 15: the ring of dueling (Duel Arena, Castle Wars); // 14: troll country (curated: Tenzing's doors, the stile, Harold's door out, the rocks and climbs, the arena, the pass, the stronghold stairs, the prison doors; Req.worn); // 13: closed trapdoors (transport `pre`: op the closed loc, then the climb op); // 12: the Tree Gnome Stronghold's south gate (CURATED); 11: the Witch's shed door out (shed key); 10: Witch's House exits (front door and back door, DOOR_RULES); 9: doors.json [10] = the open variant [id, x, z]
// was 8; // 8: Biohazard doors and gates, the stew fence, the sheep pen exit, Hazeel rafts back, gated door directions (DOOR_RULES)
// was 7; // 7: the Waterfall dungeon's way out (raised room, key door, dungeon door, ledge barrel)
// was 6; // 6: walk-through edges straight across only // 5: locs.json (loc reach) // 4: one-way Draynor Manor doors (ONE_WAY)
const meta = {
    gen: GEN_VERSION,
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
const golden = { meta: { engine: meta.engine, content: meta.content, gen: meta.gen }, travel, paths }; // no timestamp: regenerating the same commits rewrites the same file
const gdir = path.join(root, 'bots/crates/swarm/tests/data');
fs.mkdirSync(gdir, { recursive: true });
fs.writeFileSync(path.join(gdir, 'webwalk-golden.json'), JSON.stringify(golden) + '\n');
console.log(`golden: ${travel.length} canTravel samples (${travel.filter(t => t[5]).length} passable), ${paths.length} paths (${paths.filter((p: any) => p[5].length).length} non-empty)`);
console.log(`done in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
process.exit(0);
