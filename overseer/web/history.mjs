// The army's history and its live events, kept by the site itself (no host process): every minute it samples the world's
// players (/spectate/players) and the CRs kube.mjs already holds, and turns the differences into events; every 5
// minutes it stores one point per house and Work. Small and bounded: 5-minute points for 48 h, hourly means for 30
// days, daily means for a year, and the last 300 events. Saved to $MEDIA_DIR/history.json (atomic) every 5 minutes.
//
//   GET /api/history?span=48h|30d|1y   {span, points: [{t, n, wp, tick, h: {house: {on, xph, lv, tot}}, w: {work: paid}}]}
//   GET /api/events                    {events: [{t, kind, ...}]} newest first
// kinds: level (a combat level, or total level crossing a multiple of 50), keystone, stage (a Work's paid passing
// 25/50/75/100), phase (a Work's phase), join (a bot new to a house)
// h: on = members online, xph = their summed smoothed xp/h, lv = levels gained since the last point, tot = summed total level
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
let store = { p5: [], p60: [], pday: [], events: [] };
try { store = { ...store, ...JSON.parse(fs.readFileSync(FILE, 'utf8')) }; } catch { /* first boot, or no volume */ }

const getJSON = url => new Promise((resolve, reject) => {
    const r = http.get(url, { timeout: 10_000 }, res => {
        const c = []; res.on('data', d => c.push(d));
        res.on('end', () => { try { resolve(JSON.parse(Buffer.concat(c).toString('utf8'))); } catch (e) { reject(e); } });
    });
    r.on('timeout', () => r.destroy(new Error('timeout')));
    r.on('error', reject);
});
const norm = n => (n || '').toLowerCase().replace(/[ _]+/g, '_');

function event(e) {
    store.events.unshift({ t: Date.now(), ...e });
    if (store.events.length > EVENTS) store.events.length = EVENTS;
}

// --- per-minute sampling: the differences become events, and levels gained are counted per house for the next point
let prevPlayers = null;          // norm name -> {total, combat}
let prevWorks = null;            // id -> {paid, phase, landed: Set}
let prevMembers = null;          // norm name -> faction
let gained = {};                 // house -> levels gained since the last point
let latest = null;               // the last sample, for the next point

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
    const w = {};
    for (const [id, x] of latest.works ?? []) w[id] = Math.round(x.paid * 100) / 100;
    store.p5.push({ t: Date.now(), n: 1, wp: latest.players.size, tick: latest.tick, h, w });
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
        q.n += p.n;
    }
}

function save() {
    try {
        fs.mkdirSync(DIR, { recursive: true });
        fs.writeFileSync(FILE + '.part', JSON.stringify(store));
        fs.renameSync(FILE + '.part', FILE);
    } catch (e) { console.error('history: save failed:', e.message); }
}

export function startHistory(worldUrl) {
    world = worldUrl;
    // The engine's smoothed xp/h (Spectate.ts xpEma) only samples while a JSON request came in the last 30 s, and the
    // first sample after a gap books the whole gap's xp as one, a spike that decays over ~30 s. A request every 20 s
    // keeps it sampling steadily, so a point's xp/h is the army's and not the poller's (the same as one open dashboard).
    setInterval(() => getJSON(new URL('/spectate/world', world)).catch(() => {}), 20_000).unref();
    sample().catch(() => {});
    setInterval(() => sample().catch(e => console.error('history: sample:', e.message)), SAMPLE_MS).unref();
    setInterval(() => { point(); save(); }, POINT_MS).unref();
}

export function historyApi(req, res, pathname) {
    const send = (code, obj) => res.writeHead(code, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(JSON.stringify(obj));
    if (pathname === '/api/events') return send(200, { events: store.events });
    const span = new URL(req.url, 'http://x').searchParams.get('span') ?? '48h';
    const points = span === '1y' ? [...store.pday, ...store.p60, ...store.p5] : span === '30d' ? [...store.p60, ...store.p5] : store.p5;
    send(200, { span, points });
}

// for overseer/web/test-history.mjs
export const __test = { fold, store: () => store };
