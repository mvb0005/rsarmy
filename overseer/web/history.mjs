// The army's history and its live events, kept by the site itself (no host process): every minute it samples the world's
// players (/spectate/players) and the CRs kube.mjs already holds, and turns the differences into events; every 5
// minutes it stores one point per house and Work. Small and bounded: 5-minute points for 48 h, hourly means for 30
// days, daily means for a year, and the last 300 events. Saved to $MEDIA_DIR/history.json (atomic) every 5 minutes.
//
//   GET /api/history?span=48h|30d|1y[&sg=1]   {span, points: [{t, n, wp, tick, h: {house: {on, xph, lv, tot}}, w: {work: paid}, sg?}]}
//   GET /api/events                    {events: [{t, kind, ...}]} newest first
//   GET /api/player?name=              one bot: {skills (last read), hx: [[t, total xp]] hourly 7 d, dl: [[t, {skill: xp}]]
//                                      daily 30 d, inc: its last 20 incidents, items: what it carried at its last read}
//   GET /api/carriers?item=obj_name    {carriers: [{name, house, n, at}]}: who held the item (pack + bank's largest stacks)
//   GET /api/hiscores                  {read, online, cycleS, players: [{name, house, at, cb, sk: {skill: [level, xp]}}]}
//                                      every player's skills as last read (one player every 2 s, round robin)
// kinds: level (a combat level, or total level crossing a multiple of 50), skill (a skill reaching a multiple of 10, or
// any level from 70), keystone, stage (a Work's paid passing
// 25/50/75/100), phase (a Work's phase), join (a bot new to a house)
// h: on = members online, xph = their summed smoothed xp/h, lv = levels gained since the last point, tot = summed total level
// sg: {house: {skill: xp gained}} since the last point (from the skill reader; summed when downsampled)
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { kubeSnapshot } from './kube.mjs';

const DIR = process.env.MEDIA_DIR ?? '/media';
const FILE = path.join(DIR, 'history.json');
// HISTORY_SAMPLE_MS / HISTORY_POINT_MS shorten both for a local test
const SAMPLE_MS = Number(process.env.HISTORY_SAMPLE_MS ?? 60_000), POINT_MS = Number(process.env.HISTORY_POINT_MS ?? 5 * 60_000);
const H48 = 48 * 3600_000, D30 = 30 * 86400_000, Y1 = 366 * 86400_000;
const EVENTS = 300;

let world = null;
let store = { p5: [], p60: [], pday: [], events: [], skills: {} };
try { store = { ...store, ...JSON.parse(fs.readFileSync(FILE, 'utf8')) }; } catch { /* first boot, or no volume */ }
// per player (its own file, saved every 15 min): hx = total xp, one point an hour for 7 days; dl = each skill's xp, one
// snapshot a day for 30 days; inc = its last 20 incidents (from the Bot CR's lastIncident); items = what it carried at
// its last read (inventory + the bank's largest stacks), for the map's "who carries" filter
const PFILE = path.join(DIR, 'players.json');
let pstore = {};
try { pstore = JSON.parse(fs.readFileSync(PFILE, 'utf8')); } catch { /* first boot */ }
const HOUR = 3600_000, DAYMS = 86400_000;
// an item key: letters and digits only, so the obj name (bodyrune, arrow_shaft) and the display name (Body rune) meet
const objName = n => String(n ?? '').toLowerCase().replace(/[^a-z0-9]+/g, '');
function bucketPush(arr, t, v, size, max) {
    const b = Math.floor(t / size) * size;
    if (arr.length && Math.floor(arr.at(-1)[0] / size) * size === b) arr[arr.length - 1] = [t, v]; else arr.push([t, v]);
    while (arr.length > max) arr.shift();
}

const getJSON = url => new Promise((resolve, reject) => {
    const r = http.get(url, { timeout: 10_000 }, res => {
        const c = []; res.on('data', d => c.push(d));
        res.on('end', () => { try { resolve(JSON.parse(Buffer.concat(c).toString('utf8'))); } catch (e) { reject(e); } });
    });
    r.on('timeout', () => r.destroy(new Error('timeout')));
    r.on('error', reject);
});
const norm = n => (n || '').toLowerCase().replace(/[ _]+/g, '_');

// the frequent kinds (level, skill) and the rare ones (keystone, stage, phase, join) keep separate rings, so a busy day
// of level-ups never pushes a keystone out of the feed
const FREQUENT = new Set(['level', 'skill']);
function event(e) {
    const ring = FREQUENT.has(e.kind) ? (store.events ??= []) : (store.rare ??= []);
    ring.unshift({ t: Date.now(), ...e });
    if (ring.length > EVENTS) ring.length = EVENTS;
}

// --- per-minute sampling: the differences become events, and levels gained are counted per house for the next point
let prevPlayers = null;          // norm name -> {total, combat}
let prevWorks = null;            // id -> {paid, phase, landed: Set}
let prevMembers = null;          // norm name -> faction
let gained = {};                 // house -> levels gained since the last point
let latest = null;               // the last sample, for the next point
let gainedSk = {};               // house -> skill -> xp gained since the last point (from the skill reader)

// --- the skill reader: one online player's skills (/spectate/player) every SKILL_MS, round robin, so the whole army is
// read about every 17 minutes at 0.5 requests a second. Each re-read adds its xp gains per skill to its house, and a
// skill reaching a milestone level is an event. store.skills keeps every player's last read (the hiscores).
const SKILL_MS = Number(process.env.HISTORY_SKILL_MS ?? 2000);
let queue = [];
async function readOne() {
    if (!latest) return;
    if (!queue.length) queue = [...latest.players.values()].map(p => p.name);
    const name = queue.shift();
    let d;
    try { d = await getJSON(new URL(`/spectate/player?name=${encodeURIComponent(name)}`, world)); } catch { return; }   // logged out
    if (!d?.skills) return;
    const k = norm(d.name);
    const was = store.skills[k];
    const sk = Object.fromEntries(d.skills.map(x => [x.name, [x.base, Math.round(x.xp)]]));
    const f = latest.faction.get(k) ?? kubeSnapshot()?.bots?.find(b => norm(b.name) === k)?.faction ?? null;
    if (was) for (const [s, [lv, xp]] of Object.entries(sk)) {
        const [plv, pxp] = was.sk[s] ?? [lv, xp];
        if (xp > pxp && f) ((gainedSk[f] ??= {})[s] = (gainedSk[f][s] ?? 0) + (xp - pxp));
        if (lv > plv && (lv % 10 === 0 || lv >= 70)) event({ kind: 'skill', name: d.name, house: f, skill: s, to: lv });
    }
    store.skills[k] = { name: d.name, house: f, at: Date.now(), cb: d.combat, sk };
    const ph = (pstore[k] ??= { name: d.name, hx: [], dl: [], inc: [] });
    const now = Date.now();
    bucketPush(ph.hx, now, Object.values(sk).reduce((a, [, x]) => a + x, 0), HOUR, 168);
    bucketPush(ph.dl, now, Object.fromEntries(Object.entries(sk).map(([s, [, x]]) => [s, x])), DAYMS, 30);
    const items = {};
    for (const it of [...(d.inv ?? []), ...(d.bank?.top ?? [])]) items[objName(it.name)] = (items[objName(it.name)] ?? 0) + (it.count ?? 1);
    ph.items = items; ph.itemsAt = now;
}

async function sample() {
    const snap = kubeSnapshot();
    let players;
    try { players = (await getJSON(new URL('/spectate/players', world))).players; } catch { players = null; }
    let tick = null;
    try { tick = (await getJSON(new URL('/spectate/world', world))).tickMs?.mean ?? null; } catch { /* the world is restarting */ }
    const faction = new Map((snap?.bots ?? []).filter(b => b.faction).map(b => [norm(b.name), b.faction]));
    if (players) {
        const now = new Map(players.map(p => [norm(p.name), { name: p.name, total: p.total, combat: p.combat, xph: p.xph ?? 0 }]));
        if (prevPlayers) for (const [k, p] of now) {
            const was = prevPlayers.get(k);
            if (!was || p.total <= was.total) continue;
            const f = faction.get(k);
            if (f) gained[f] = (gained[f] ?? 0) + (p.total - was.total);
            if (p.combat > was.combat) event({ kind: 'level', name: p.name, house: f ?? null, what: 'combat', to: p.combat });
            else if (Math.floor(p.total / 50) > Math.floor(was.total / 50)) event({ kind: 'level', name: p.name, house: f ?? null, what: 'total', to: p.total });
        }
        // a player who logged out keeps its last totals, so a relog isn't counted as levels
        prevPlayers = new Map([...(prevPlayers ?? []), ...now]);
        latest = { players: now, faction, tick, at: Date.now() };
    }
    if (snap) {
        const ws = new Map(snap.works.map(w => [w.id, { title: w.spec?.title ?? w.id, owner: w.spec?.owner, paid: w.status?.paidPercent ?? 0, phase: w.status?.phase ?? 'Pending', landed: new Set(w.status?.keystonesLanded ?? []) }]));
        if (prevWorks) for (const [id, w] of ws) {
            const was = prevWorks.get(id);
            if (!was) continue;
            for (const k of w.landed) if (!was.landed.has(k)) event({ kind: 'keystone', work: id, title: w.title, house: k.split('/')[0], item: k.split('/')[1] });
            for (const s of [25, 50, 75, 100]) if (was.paid < s && w.paid >= s) event({ kind: 'stage', work: id, title: w.title, house: w.owner, stage: s });
            if (w.phase !== was.phase) event({ kind: 'phase', work: id, title: w.title, house: w.owner, from: was.phase, to: w.phase });
        }
        prevWorks = ws;
        const members = new Map((snap.bots ?? []).filter(b => b.faction).map(b => [norm(b.name), b.faction]));
        if (prevMembers) for (const [k, f] of members) if (prevMembers.get(k) !== f) {
            const b = snap.bots.find(x => norm(x.name) === k);
            event({ kind: 'join', name: b?.name ?? k, house: f, from: prevMembers.get(k) ?? null });
        }
        prevMembers = members;
        // each bot's incidents, as its CR's lastIncident changes
        for (const b of snap.bots ?? []) {
            if (!b.incident?.at) continue;
            const ph = (pstore[norm(b.name)] ??= { name: b.name, hx: [], dl: [], inc: [] });
            if (ph.inc[0]?.at === b.incident.at) continue;
            ph.inc.unshift({ at: b.incident.at, class: b.incident.class, detail: b.incident.detail ?? '' });
            if (ph.inc.length > 20) ph.inc.length = 20;
        }
        if (latest) latest.works = ws;
    }
}

// --- the 5-minute point, and the downsampling of old ones into hourly and daily means
function point() {
    if (!latest || Date.now() - latest.at > 3 * SAMPLE_MS) return;
    const h = {};
    for (const [k, p] of latest.players) {
        const f = latest.faction.get(k);
        if (!f) continue;
        const x = (h[f] ??= { on: 0, xph: 0, lv: 0, tot: 0 });
        x.on++; x.xph += p.xph; x.tot += p.total;
    }
    for (const [f, n] of Object.entries(gained)) (h[f] ??= { on: 0, xph: 0, lv: 0, tot: 0 }).lv = n;
    gained = {};
    const sg = gainedSk;
    gainedSk = {};
    const w = {};
    for (const [id, x] of latest.works ?? []) w[id] = Math.round(x.paid * 100) / 100;
    store.p5.push({ t: Date.now(), n: 1, wp: latest.players.size, tick: latest.tick, h, w, ...(Object.keys(sg).length ? { sg } : {}) });
    fold(store.p5, store.p60, H48, 3600_000);
    fold(store.p60, store.pday, D30, 86400_000);
    while (store.pday.length && store.pday[0].t < Date.now() - Y1) store.pday.shift();
}

// move the points older than `keep` from `from` into `into`, one mean per `bucket`; `lv` (levels gained) is summed
function fold(from, into, keep, bucket) {
    while (from.length && from[0].t < Date.now() - keep) {
        const p = from.shift();
        const b = Math.floor(p.t / bucket) * bucket;
        let q = into.at(-1);
        if (!q || q.t !== b) { into.push({ t: b, n: 0, wp: 0, tick: 0, h: {}, w: {} }); q = into.at(-1); }
        const m = (a, v, n) => (a * q.n + v * n) / (q.n + n);
        q.wp = m(q.wp, p.wp, p.n);
        q.tick = p.tick == null ? q.tick : m(q.tick ?? 0, p.tick, p.n);
        for (const [f, x] of Object.entries(p.h)) {
            const y = (q.h[f] ??= { on: 0, xph: 0, lv: 0, tot: 0 });
            y.on = m(y.on, x.on, p.n); y.xph = m(y.xph, x.xph, p.n); y.tot = m(y.tot, x.tot, p.n); y.lv += x.lv;
        }
        for (const [id, v] of Object.entries(p.w)) q.w[id] = m(q.w[id] ?? v, v, p.n);
        // xp gained by skill is summed, like levels
        for (const [f, sks] of Object.entries(p.sg ?? {})) for (const [s, v] of Object.entries(sks)) ((q.sg ??= {})[f] ??= {})[s] = (q.sg[f][s] ?? 0) + v;
        q.n += p.n;
    }
}

let savedAt = null;
export function historyStatus() {
    let bytes = null;
    try { bytes = fs.statSync(FILE).size; } catch { /* not saved yet */ }
    return { players: Object.keys(pstore).length, points: { p5: store.p5.length, p60: store.p60.length, pday: store.pday.length }, events: store.events.length + (store.rare?.length ?? 0),
        skillsRead: Object.keys(store.skills).length, fileBytes: bytes, savedAt, lastSample: latest ? new Date(latest.at).toISOString() : null };
}

let psavedAt = 0;
function save() {
    if (Date.now() - psavedAt > 15 * 60_000) {
        try { fs.writeFileSync(PFILE + '.part', JSON.stringify(pstore)); fs.renameSync(PFILE + '.part', PFILE); psavedAt = Date.now(); }
        catch (e) { console.error('history: players save failed:', e.message); }
    }
    try {
        fs.mkdirSync(DIR, { recursive: true });
        fs.writeFileSync(FILE + '.part', JSON.stringify(store));
        fs.renameSync(FILE + '.part', FILE);
        savedAt = new Date().toISOString();
    } catch (e) { console.error('history: save failed:', e.message); }
}

export function startHistory(worldUrl) {
    world = worldUrl;
    // The engine's smoothed xp/h (Spectate.ts xpEma) only samples while a JSON request came in the last 30 s, and the
    // first sample after a gap books the whole gap's xp as one, a spike that decays over ~30 s. A request every 20 s
    // keeps it sampling steadily, so a point's xp/h is the army's and not the poller's (the same as one open dashboard).
    setInterval(() => getJSON(new URL('/spectate/world', world)).catch(() => {}), 20_000).unref();
    sample().catch(() => {});
    setInterval(() => readOne().catch(() => {}), SKILL_MS).unref();
    setInterval(() => sample().catch(e => console.error('history: sample:', e.message)), SAMPLE_MS).unref();
    setInterval(() => { point(); save(); }, POINT_MS).unref();
}

export function historyApi(req, res, pathname) {
    const send = (code, obj) => res.writeHead(code, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(JSON.stringify(obj));
    if (pathname === '/api/events') return send(200, { events: [...(store.rare ?? []), ...store.events].sort((a, b) => b.t - a.t) });
    const q = new URL(req.url, 'http://x').searchParams;
    if (pathname === '/api/player') {
        const k = norm(q.get('name') ?? '');
        const ph = pstore[k];
        return ph || store.skills[k] ? send(200, { name: ph?.name ?? store.skills[k]?.name, skills: store.skills[k] ?? null, hx: ph?.hx ?? [], dl: ph?.dl ?? [], inc: ph?.inc ?? [], items: ph?.items ?? null, itemsAt: ph?.itemsAt ?? null })
            : send(404, { error: 'not read yet' });
    }
    if (pathname === '/api/carriers') {
        // who held an item at its last read: [{name, house, n, at}], most first
        const it = objName(q.get('item') ?? '');
        const out = Object.values(pstore).filter(p => p.items?.[it]).map(p => ({ name: p.name, house: store.skills[norm(p.name)]?.house ?? null, n: p.items[it], at: p.itemsAt }))
            .sort((a, b) => b.n - a.n);
        return send(200, { item: it, carriers: out, read: Object.values(pstore).filter(p => p.items).length });
    }
    if (pathname === '/api/hiscores') {
        const ps = Object.values(store.skills);
        return send(200, { cycleS: Math.round((latest?.players.size ?? 0) * SKILL_MS / 1000), read: ps.length, online: latest?.players.size ?? 0, players: ps });
    }
    const span = new URL(req.url, 'http://x').searchParams.get('span') ?? '48h';
    const all = span === '1y' ? [...store.pday, ...store.p60, ...store.p5] : span === '30d' ? [...store.p60, ...store.p5] : store.p5;
    // per-skill gains (sg) are the bulk of a point: only for ?sg=1 (the hiscores)
    const points = new URL(req.url, 'http://x').searchParams.get('sg') === '1' ? all : all.map(({ sg, ...p }) => p);
    send(200, { span, points });
}

// for overseer/web/test-history.mjs
export const __test = { fold, store: () => store };
