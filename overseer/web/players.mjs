// The world's online players, as deltas: one shared poll of /spectate/players every 2.5 s while anyone asked in the last
// 30 s, and each viewer gets only what changed since the version it holds. The dashboard polls this instead of the
// world's full list (~63 KB every 2.5 s per open dashboard).
//
//   GET /api/players?since=<v>   {v, tick, full: [player…]} when `since` is missing or too old,
//                                else {v, tick, changed: [player…], gone: [name…]}
import http from 'node:http';

const POLL_MS = 2500, IDLE_MS = 30_000, KEEP = 12;   // 12 versions = 30 s of history to diff against
let world = null, lastAsk = 0, timer = null, polling = false;
let v = 0, tick = null;
const snaps = new Map();   // version -> Map(name -> json string)

function fetchPlayers() {
    return new Promise((resolve, reject) => {
        const r = http.get(new URL('/spectate/players', world), { timeout: 8000 }, res => {
            const c = []; res.on('data', d => c.push(d));
            res.on('end', () => { try { resolve(JSON.parse(Buffer.concat(c).toString('utf8'))); } catch (e) { reject(e); } });
        });
        r.on('timeout', () => r.destroy(new Error('timeout')));
        r.on('error', reject);
    });
}

async function poll() {
    if (polling) return;
    polling = true;
    try {
        const j = await fetchPlayers();
        const m = new Map(j.players.map(p => [p.name, JSON.stringify(p)]));
        const cur = snaps.get(v);
        // a new version only when something changed
        if (!cur || cur.size !== m.size || [...m].some(([k, s]) => cur.get(k) !== s)) {
            v++;
            snaps.set(v, m);
            for (const k of snaps.keys()) if (k <= v - KEEP) snaps.delete(k);
        }
        tick = j.tick ?? tick;
    } catch { /* the world restarting: keep the last version */ }
    polling = false;
    if (Date.now() - lastAsk > IDLE_MS) { clearInterval(timer); timer = null; }
}

export function startPlayers(worldUrl) { world = worldUrl; }

export async function playersApi(req, res) {
    lastAsk = Date.now();
    if (!timer) { timer = setInterval(poll, POLL_MS); timer.unref(); await poll(); }
    const send = obj => res.writeHead(200, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(JSON.stringify(obj));
    const cur = snaps.get(v);
    if (!cur) return res.writeHead(502, { 'content-type': 'application/json' }).end('{"error":"world unreachable"}');
    const since = Number(new URL(req.url, 'http://x').searchParams.get('since'));
    const old = snaps.get(since);
    if (!old) return send({ v, tick, full: [...cur.values()].map(s => JSON.parse(s)) });
    const changed = [], gone = [];
    for (const [k, s] of cur) if (old.get(k) !== s) changed.push(JSON.parse(s));
    for (const k of old.keys()) if (!cur.has(k)) gone.push(k);
    send({ v, tick, changed, gone });
}
