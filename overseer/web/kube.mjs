// The army's custom resources (Bots, Factions, Works) for the site's Houses / Works / Bots pages. One poller for every
// viewer: it lists the three kinds every POLL_MS with the pod's read-only ServiceAccount (spectate-web.yaml: get/list/
// watch on bots, factions, works) and serves trimmed JSON from memory, so a page load never touches the API server.
// No dependencies: node:https / node:http only.
//
//   GET /api/houses   {ageS, error, factions: [{id, spec, status, live: {total, byJob, bots}}], works: [...]}
//   GET /api/works    {ageS, error, works: [{id, spec, status}]}
//   GET /api/bots     {ageS, error, bots: [{name, id, faction, group, job, phase, state, pos, hp, ...}]}
//
// Env: KUBE_API. Unset: in cluster (the ServiceAccount token exists) https://kubernetes.default.svc; else off (the pages
// say so). Local dev: `kubectl --context rsarmy proxy --port 18001` and KUBE_API=http://127.0.0.1:18001 (no auth).
// KUBE_NAMESPACE (default: the SA's namespace, else rsarmy). POLL_MS (default 15000).
import fs from 'node:fs';
import http from 'node:http';
import https from 'node:https';

const SA = '/var/run/secrets/kubernetes.io/serviceaccount';
const inCluster = fs.existsSync(`${SA}/token`);
const API = process.env.KUBE_API ? new URL(process.env.KUBE_API) : inCluster ? new URL('https://kubernetes.default.svc') : null;
const NS = process.env.KUBE_NAMESPACE ?? (inCluster ? fs.readFileSync(`${SA}/namespace`, 'utf8').trim() : 'rsarmy');
const POLL_MS = Number(process.env.POLL_MS ?? 15_000);
const ca = API?.protocol === 'https:' && fs.existsSync(`${SA}/ca.crt`) ? fs.readFileSync(`${SA}/ca.crt`) : undefined;

function list(plural) {
    return new Promise((resolve, reject) => {
        const headers = { accept: 'application/json' };
        // a projected token rotates: read it on every request
        if (inCluster && !process.env.KUBE_API) headers.authorization = `Bearer ${fs.readFileSync(`${SA}/token`, 'utf8').trim()}`;
        const lib = API.protocol === 'https:' ? https : http;
        const req = lib.request({
            hostname: API.hostname, port: API.port || (API.protocol === 'https:' ? 443 : 80), method: 'GET',
            path: `${API.pathname.replace(/\/$/, '')}/apis/rsarmy.dev/v1/namespaces/${NS}/${plural}`, headers, ca, timeout: 10_000
        }, res => {
            const chunks = [];
            res.on('data', c => chunks.push(c));
            res.on('end', () => {
                const body = Buffer.concat(chunks).toString('utf8');
                if (res.statusCode !== 200) return reject(new Error(`${plural}: HTTP ${res.statusCode} ${body.slice(0, 160)}`));
                try { resolve(JSON.parse(body).items ?? []); } catch (e) { reject(new Error(`${plural}: ${e.message}`)); }
            });
        });
        req.on('timeout', () => req.destroy(new Error(`${plural}: timeout`)));
        req.on('error', reject);
        req.end();
    });
}

const L = 'rsarmy.dev/';
function trimBot(b) {
    const m = b.metadata ?? {}, s = b.spec ?? {}, st = b.status ?? {}, lb = m.labels ?? {}, an = m.annotations ?? {};
    const out = {
        name: s.account ?? m.name, id: m.name, faction: lb[`${L}faction`] ?? null, group: s.group ?? lb[`${L}group`] ?? null,
        job: st.job || s.job || null, site: s.site ?? null, stage: s.stage ?? null, paused: !!s.paused,
        phase: st.phase ?? null, state: st.state ?? null, pos: st.position ?? null, hp: st.hp ?? null, fails: st.fails ?? 0,
        idleS: st.idleSeconds ?? null, owner: st.owner ?? null, updated: st.updated ?? null, since: st.since ?? null
    };
    if (st.task) out.task = st.task;
    if (st.lastError) out.error = st.lastError;
    if (st.lastIncident) out.incident = st.lastIncident;
    if (lb[`${L}oath`]) out.oath = lb[`${L}oath`];
    if (lb[`${L}role`]) out.role = lb[`${L}role`];
    if (an[`${L}recruit`]) out.recruit = an[`${L}recruit`];
    if (an[`${L}shunned`]) out.shunned = an[`${L}shunned`];
    return out;
}
const trimObj = o => ({ id: o.metadata?.name, spec: o.spec ?? {}, status: o.status ?? {} });

let cache = { at: 0, error: API ? 'not loaded yet' : 'no Kubernetes API configured (set KUBE_API, or run in the cluster)', bots: [], factions: [], works: [] };
let houses = {}, works = {}, bots = {};
const head = () => ({ ageS: cache.at ? Math.round((Date.now() - cache.at) / 1000) : null, at: cache.at ? new Date(cache.at).toISOString() : null, error: cache.error });

function rebuild() {
    const byFaction = new Map();
    for (const b of cache.bots) {
        if (!b.faction) continue;
        const f = byFaction.get(b.faction) ?? { total: 0, byJob: {}, bots: [] };
        f.total++;
        f.byJob[b.job ?? '?'] = (f.byJob[b.job ?? '?'] ?? 0) + 1;
        f.bots.push(b.name);
        byFaction.set(b.faction, f);
    }
    const factions = cache.factions.map(f => ({ ...f, live: byFaction.get(f.id) ?? { total: 0, byJob: {}, bots: [] } }));
    houses = { factions, works: cache.works };
    works = { works: cache.works };
    bots = { bots: cache.bots };
}

async function poll() {
    if (!API) return;
    try {
        const [b, f, w] = await Promise.all([list('bots'), list('factions'), list('works')]);
        cache = { at: Date.now(), error: null, bots: b.map(trimBot), factions: f.map(trimObj), works: w.map(trimObj) };
    } catch (e) {
        cache = { ...cache, error: String(e.message ?? e) }; // keep the last good lists; the page shows the error and the age
    }
    rebuild();
}
rebuild();
poll();
setInterval(poll, POLL_MS).unref();

export function kubeApi(req, res, pathname) {
    const body = { houses, works, bots }[pathname.replace(/^\/api\//, '')];
    if (!body) { res.writeHead(404, { 'content-type': 'application/json' }).end('{"error":"no such route"}'); return; }
    if (req.method !== 'GET' && req.method !== 'HEAD') { res.writeHead(405).end(); return; }
    res.writeHead(200, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(JSON.stringify({ ...head(), ...body }));
}

// the latest lists, for history.mjs (null until the first good poll)
export const kubeSnapshot = () => (cache.at ? cache : null);
export const kubeStatus = () => ({ ...head(), bots: cache.bots.length, factions: cache.factions.length, works: cache.works.length });
