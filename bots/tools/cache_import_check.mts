// Decode every later-cache import in a BUILT cache with our own 274 webclient's decoders (server/webclient/src).
// Proves the client can read what bots/tools/cache_import.py wrote: each imported loc/npc/obj/seq/spotanim/idk/flo
// config decodes to exactly its own bytes, each imported model unpacks and loads, each imported animset unpacks,
// and each imported map square runs through ClientBuild.loadGround + loadLocations (every placed loc's models load).
//
//   source ~/.nvm/nvm.sh && nvm use 24
//   cd <engine checkout> && npx tsx /path/to/bots/tools/cache_import_check.mts <built data/pack dir> <content dir> [webclient dir]
// Docs: docs/factions/CACHE-IMPORT.md ("Proving an import").
import fs from 'fs';
import os from 'os';
import path from 'path';
import zlib from 'zlib';

const [packDir, contentDir, webclientArg] = process.argv.slice(2);
if (!packDir || !contentDir) {
    console.error('usage: cache_import_check.mts <built data/pack dir> <content dir> [webclient dir]');
    process.exit(2);
}
const WC = path.resolve(webclientArg ?? path.join(process.env.RSARMY_HOME ?? path.join(os.homedir(), 'rsarmy'), 'server/webclient'));
// the client's graphics modules touch the DOM at import time; nothing here draws, so inert stubs suffice
const inert: any = new Proxy(function () {}, { get: (_t, k) => (k === Symbol.toPrimitive ? () => 0 : inert), apply: () => inert, construct: () => inert });
const g = globalThis as any;
g.document ??= inert;
g.window ??= g;
g.navigator ??= inert;
g.Image ??= inert;
g.OffscreenCanvas ??= inert;
for (const k of ['localStorage', 'sessionStorage']) Object.defineProperty(g, k, { value: { getItem: () => null, setItem: () => {} }, configurable: true });
const imp = async (p: string) => (await import(path.join(WC, 'src', p))).default;

const JagFile = await imp('io/JagFile.ts');
const Packet = await imp('io/Packet.ts');
const LocType = await imp('config/LocType.ts');
const NpcType = await imp('config/NpcType.ts');
const ObjType = await imp('config/ObjType.ts');
const SeqType = await imp('config/SeqType.ts');
const SpotType = await imp('config/SpotType.ts');
const IdkType = await imp('config/IdkType.ts');
const FloType = await imp('config/FloType.ts');
const Model = await imp('dash3d/Model.ts');
const AnimFrame = await imp('dash3d/AnimFrame.ts');
const ClientBuild = await imp('client/ClientBuild.ts');
const CollisionMap = await imp('dash3d/CollisionMap.ts');

// ---- the old-engine disk store
const dat = fs.readFileSync(path.join(packDir, 'main_file_cache.dat'));
const idx = [0, 1, 2, 3, 4].map(i => fs.readFileSync(path.join(packDir, `main_file_cache.idx${i}`)));
function read(archive: number, file: number): Uint8Array | null {
    const ix = idx[archive];
    if (file * 6 + 6 > ix.length) return null;
    const size = ix.readUIntBE(file * 6, 3);
    let sector = ix.readUIntBE(file * 6 + 3, 3);
    if (!size || !sector) return null;
    const out = Buffer.alloc(size);
    let got = 0;
    for (let part = 0; got < size; part++) {
        const o = sector * 520;
        if (dat.readUInt16BE(o) !== file || dat.readUInt16BE(o + 2) !== part || dat[o + 7] !== archive + 1) throw new Error(`bad sector chain ${archive}/${file}`);
        const n = Math.min(512, size - got);
        dat.copy(out, got, o + 8, o + 8 + n);
        got += n;
        sector = dat.readUIntBE(o + 4, 3);
    }
    return new Uint8Array(out);
}
const gunzip = (d: Uint8Array) => new Uint8Array(zlib.gunzipSync(Buffer.from(d.subarray(0, d.length - 2)), { finishFlush: zlib.constants.Z_SYNC_FLUSH }));
const ungz = (archive: number, file: number) => {
    const d = read(archive, file);
    return d ? gunzip(d) : null;
};

const map = JSON.parse(fs.readFileSync(path.join(contentDir, 'scripts/_import/import-map.json'), 'utf8'));
const config = new JagFile(read(0, 2)!);
let failures = 0;
const fail = (m: string) => {
    failures++;
    console.log(`FAIL ${m}`);
};

// ---- configs: decode, and check the decoder stopped exactly at the next entry
const types: Record<string, [any, string]> = { loc: [LocType, 'loc'], npc: [NpcType, 'npc'], obj: [ObjType, 'obj'] };
for (const [kind, [T, file]] of Object.entries(types)) {
    if (kind === 'obj') T.init(config, true);
    else T.init(config);
    const entries = Object.entries(map[kind] ?? {}) as [string, { name: string; id: number }][];
    let ok = 0;
    for (const [later, e] of entries) {
        try {
            const t = T.list(e.id);
            const end = e.id + 1 < T.numDefinitions ? T.idx[e.id + 1] : T.dat.length;
            if (T.dat.pos !== end) fail(`${kind} ${e.name} (${e.id}, later ${later}): decoder stopped at ${T.dat.pos}, entry ends at ${end}`);
            else ok++;
            if (kind === 'loc' && t.model && t.model.length === 0) fail(`${kind} ${e.name}: empty model list`);
        } catch (err) {
            fail(`${kind} ${e.name} (${e.id}): ${err}`);
        }
    }
    console.log(`${kind}: ${ok}/${entries.length} imported configs decode exactly (of ${T.numDefinitions})`);
}
// sequential configs: decode the whole archive; an unknown opcode desyncs everything after it
for (const [kind, T] of [['seq', SeqType], ['spotanim', SpotType], ['idk', IdkType], ['flo', FloType]] as [string, any][]) {
    const logs: string[] = [];
    const orig = console.log;
    console.log = (...a: unknown[]) => logs.push(a.join(' '));
    try {
        T.init(config);
    } catch (err) {
        logs.push(String(err));
    } finally {
        console.log = orig;
    }
    const n = Object.keys(map[kind] ?? {}).length;
    if (logs.length) fail(`${kind}: ${logs.slice(0, 3).join(' | ')}`);
    const count = T.count ?? T.types?.length ?? T.list?.length;
    console.log(`${kind}: archive decodes (${count} entries, ${n} imported)` + (logs.length ? ' WITH ERRORS' : ''));
}

// ---- models: unpack every model (map squares need the 274 ones too), then load each imported one
const nModels = idx[1].length / 6;
Model.init(nModels, { requestModel: (id: number) => { throw new Error(`model ${id} requested but not in the cache`); } });
for (let i = 0; i < nModels; i++) {
    const d = ungz(1, i);
    if (d) Model.unpack(i, d);
}
const models = Object.values(map.model ?? {}) as { name: string; id: number }[];
let modelOk = 0;
let modelEmpty = 0;
const modelPack = new Map<string, number>(
    fs.readFileSync(path.join(contentDir, 'pack/model.pack'), 'utf8').split('\n').filter(Boolean).map(l => [l.slice(l.indexOf('=') + 1), parseInt(l)])
);
const importedModelIds = [...modelPack.entries()].filter(([n]) => /^(mdl|loc)\d+_/.test(n)).map(([, id]) => id);
for (const id of importedModelIds) {
    try {
        const m = Model.load(id);
        if (!m) fail(`model ${id}: does not load`);
        else {
            modelOk++;
            if (m.numFaces === 0) modelEmpty++; // the later cache has a few deliberately empty models
        }
    } catch (err) {
        fail(`model ${id}: ${err}`);
    }
}
console.log(`model: ${modelOk}/${importedModelIds.length} imported models unpack + load (${models.length} npc/obj models, the rest loc models; ${modelEmpty} have no faces in the later cache either)`);

// ---- animsets: unpack each imported one; every frame id must land in the frame table
const animIndexTotal = new JagFile(read(0, 5)!).read('anim_index').length / 2;
AnimFrame.init(animIndexTotal);
const animsets = Object.values(map.animset ?? {}) as { name: string; id: number }[];
let animOk = 0;
for (const a of animsets) {
    try {
        const d = ungz(2, a.id);
        if (!d) {
            fail(`animset ${a.name} (${a.id}) is not in the cache`);
            continue;
        }
        AnimFrame.unpack(d);
        const p = new Packet(d);
        const n = p.g2();
        for (let k = 0; k < n; k++) {
            const f = p.g2();
            p.g1();
            if (!AnimFrame.list[f]) fail(`animset ${a.name}: frame ${f} missing after unpack`);
        }
        animOk++;
    } catch (err) {
        fail(`animset ${a.name}: ${err}`);
    }
}
console.log(`animset: ${animOk}/${animsets.length} imported animsets unpack (frame table ${animIndexTotal})`);

// ---- map squares: run the client's own land + loc loaders, which build every placed loc's model
const versionlist = new JagFile(read(0, 5)!);
const mi = new Packet(versionlist.read('map_index'));
const squares = new Map<number, [number, number]>();
while (mi.pos + 7 <= mi.data.length) {
    const region = mi.g2();
    squares.set(region, [mi.g2(), mi.g2()]);
    mi.g1();
}
const squareKeys = new Set(Object.keys(map.maps ?? {}));
for (const b of Object.values(map.boxes ?? {}) as { target: [number, number] }[]) squareKeys.add(`${b.target[0]}_${b.target[1]}`);
for (const key of squareKeys) {
    const [mx, mz] = key.split('_').map(Number);
    const e = squares.get((mx << 8) | mz);
    if (!e) {
        fail(`map ${key}: not in map_index`);
        continue;
    }
    try {
        const land = ungz(4, e[0])!;
        const locs = ungz(4, e[1])!;
        const SIZE = 104;
        const groundh = [0, 1, 2, 3].map(() => Array.from({ length: SIZE + 1 }, () => new Int32Array(SIZE + 1)));
        const mapl = [0, 1, 2, 3].map(() => Array.from({ length: SIZE }, () => new Uint8Array(SIZE)));
        const build = new ClientBuild(SIZE, SIZE, groundh, mapl);
        build.loadGround(land, 0, 0, 20, 20);
        const collision = [0, 1, 2, 3].map(() => new CollisionMap());
        ClientBuild.lowMem = false;
        let placed = 0;
        const realAdd = (build as any).addLoc.bind(build);
        (build as any).addLoc = (...args: any[]) => {
            placed++;
            return realAdd(...args);
        };
        build.loadLocations(locs, 20, 20, null, collision);
        console.log(`map ${key}: land ${land.length} bytes and ${placed} locs load through ClientBuild (land file ${e[0]}, loc file ${e[1]})`);
    } catch (err) {
        fail(`map ${key}: ${(err as Error).stack}`);
    }
}

// ---- sprites: the media archive must hold them, and the client's Pix32 depack must read every frame
const Pix32 = await imp('graphics/Pix32.ts');
const media = new JagFile(read(0, 4)!);
for (const s of Object.values(map.sprite ?? {}) as { sprite: string; frames: number[]; appended_at?: number | null }[]) {
    try {
        for (let i = s.appended_at ?? 0; i < (s.appended_at ?? 0) + s.frames.length; i++) {
            const p = Pix32.depack(media, s.sprite, i);
            if (!p || !p.wi || !p.data.some((v: number) => v !== 0)) fail(`sprite ${s.sprite},${i}: empty`);
        }
        console.log(`sprite ${s.sprite}: ${s.frames.length} frame(s) depack (later frames ${s.frames.join(',')})`);
    } catch (err) {
        fail(`sprite ${s.sprite}: ${err}`);
    }
}

// ---- midis: in the ondemand archive, gzip'd MIDI
for (const m of Object.values(map.midi ?? {}) as { name: string; id: number }[]) {
    const d = ungz(3, m.id);
    if (!d || String.fromCharCode(...d.subarray(0, 4)) !== 'MThd') fail(`midi ${m.name} (${m.id}): missing or not MIDI`);
    else console.log(`midi ${m.name} (${m.id}): ${d.length} bytes of MIDI`);
}

console.log(failures ? `${failures} FAILURE(S)` : 'all imported assets decode with the 274 client');
process.exit(failures ? 1 : 0);
