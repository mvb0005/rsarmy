// rsarmy spectate dashboard server (overseer/web). Runs in its own pod, so dashboard/map changes deploy without
// restarting world-0 (scripts/spectate-web.sh). No dependencies: node:http only.
//
//   GET  /                                           the home page (public/home.html); / with a dashboard query
//                                                    (?sel= ?view= ?watch= …, old links) redirects to /spectate
//   GET  /spectate                                   the spectate dashboard (public/index.html)
//   GET  /map.html, /mapview.js, /worldmap.jag       static files from ./public
//   GET  /pane.html, /client/*                      a game pane: our webclient build (switches player in place)
//   GET  anything else                              proxied to the world (the pane's cache files: /crc, /title…)
//   WS   (upgrade)                                  proxied to the world: the pane's game connection
//   *    /spectate/...                               proxied to the world's web port (JSON + the army feed POST)
//   GET  /healthz                                    liveness
//   GET  /board, /board/api/*, POST /board/api/*     the Muster Board, our in-world forum (board.mjs)
//   GET  /houses, /works, /bots, /incidents          the site's other pages (public/<page>.html, shared shell public/site/)
//   GET  /api/houses, /api/works, /api/bots          the army's Bot / Faction / Work CRs, polled by kube.mjs
//   GET  /api/history, /api/events, /api/hiscores    the army's history, live events and skills (history.mjs)
//   GET  /api/admin                                  every module's health (the admin page)
//   GET  /api/players?since=v                        the online players as deltas (players.mjs; the dashboard)
//   GET  /works/<id>, /hiscores, /admin              a Work's page (work.html), the hiscores, the admin view
//   GET  /bots/<name>                                one bot's profile (public/bot.html)
//   *    /media/...                                  host-pushed videos, steward records and the chronicle (media.mjs)
//   GET  /paths, POST /paths                         the bots' live web-walk trips (scripts/spectate-feed.py posts them
//                                                    from the host; in memory, so painting never needs the engine)
//
// Env: PORT (default 8899), WORLD_URL (default http://world-0.world.rsarmy.svc.cluster.local:8888), KUBE_API (kube.mjs),
// BOARD_DB / BOARD_TOKEN (board.mjs), MEDIA_DIR / MEDIA_KEEP_GB / MEDIA_TOKEN (media.mjs).
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import path from 'node:path';
import zlib from 'node:zlib';
import { boardApi, boardStatus } from './board.mjs';
import { kubeApi, kubeStatus } from './kube.mjs';
import { mediaApi, mediaStatus } from './media.mjs';
import { historyApi, historyStatus, startHistory } from './history.mjs';
import { legacyUses, roles } from './keys.mjs';
import { playersApi, startPlayers } from './players.mjs';

const PORT = Number(process.env.PORT ?? 8899);
const WORLD = new URL(process.env.WORLD_URL ?? 'http://world-0.world.rsarmy.svc.cluster.local:8888');
const ROOT = path.join(path.dirname(new URL(import.meta.url).pathname), 'public');

const TYPES = {
    '.html': 'text/html; charset=utf-8',
    '.css': 'text/css; charset=utf-8',
    '.svg': 'image/svg+xml',
    '.json': 'application/json',
    '.woff2': 'font/woff2',
    '.mp4': 'video/mp4',
    '.webmanifest': 'application/manifest+json',
    '.js': 'text/javascript; charset=utf-8',
    '.map': 'application/json',
    '.jag': 'application/octet-stream',
    '.png': 'image/png',
    '.ico': 'image/x-icon',
    '.wasm': 'application/wasm'
};
const isStatic = pathname => {
    const rel = pathname === '/' ? 'index.html' : decodeURIComponent(pathname).replace(/^\/+/, '');
    const file = path.join(ROOT, rel);
    return file.startsWith(ROOT + path.sep) && fs.existsSync(file) && fs.statSync(file).isFile();
};

const accepts = req => /\bgzip\b/.test(req.headers['accept-encoding'] ?? '');
const TEXTY = /^(text\/|application\/(json|javascript|manifest\+json)|image\/svg)/;
// gzipped static text, kept per file until the file changes (the bundles are 85-350 KB and compress ~4x)
const gzCache = new Map();
function gzOf(file, st) {
    const hit = gzCache.get(file);
    if (hit && hit.mtime === st.mtimeMs && hit.size === st.size) return hit.gz;
    const gz = zlib.gzipSync(fs.readFileSync(file), { level: 9 });
    gzCache.set(file, { mtime: st.mtimeMs, size: st.size, gz });
    return gz;
}

function serveStatic(req, res, pathname) {
    const rel = pathname === '/' ? 'index.html' : decodeURIComponent(pathname).replace(/^\/+/, '');
    const file = path.join(ROOT, rel);
    if (!file.startsWith(ROOT + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
        res.writeHead(404, { 'content-type': 'text/plain' }).end('not found');
        return;
    }
    const st = fs.statSync(file);
    const type = TYPES[path.extname(file)] ?? 'application/octet-stream';
    // html (and the service worker) is never cached (a redeploy shows at once); the bundle and map data are revalidated,
    // and an ETag makes a revalidation a 304 instead of the whole file again
    const etag = `"${st.size.toString(36)}-${Math.floor(st.mtimeMs).toString(36)}"`;
    const head = { 'content-type': type, 'cache-control': type.startsWith('text/html') || rel === 'sw.js' ? 'no-store' : 'no-cache', etag, vary: 'accept-encoding' };
    if (req.headers['if-none-match'] === etag) { res.writeHead(304, head).end(); return; }
    if (TEXTY.test(type) && accepts(req) && st.size > 1024) {
        const gz = gzOf(file, st);
        res.writeHead(200, { ...head, 'content-encoding': 'gzip', 'content-length': gz.length });
        res.end(req.method === 'HEAD' ? undefined : gz);
        return;
    }
    res.writeHead(200, { ...head, 'content-length': st.size });
    if (req.method === 'HEAD') { res.end(); return; }
    fs.createReadStream(file).pipe(res);
}

// a JSON route's answer, gzipped when the client takes it: wraps res so the route's writeHead(code, headers) +
// end(body) go out compressed. Only for routes that answer in one end() (the APIs), never for streams.
const gzLast = new Map();   // path -> {body, gz}: the CR lists and history change every 15 s-5 min, so most answers repeat
function gzipJson(req, res) {
    if (!accepts(req)) return;
    const key = req.url;
    const writeHead = res.writeHead.bind(res), end = res.end.bind(res);
    let code = 200, headers = null;
    res.writeHead = (c, h) => { code = c; headers = { ...(headers ?? {}), ...(h ?? {}) }; return res; };
    res.end = body => {
        const type = String(headers?.['content-type'] ?? '');
        if (headers && body && body.length > 1024 && type.includes('json')) {
            const last = gzLast.get(key);
            const gz = last && last.body === body ? last.gz : zlib.gzipSync(body, { level: 6 });
            if (gzLast.size > 200) gzLast.clear();
            gzLast.set(key, { body, gz });
            writeHead(code, { ...headers, 'content-encoding': 'gzip', vary: 'accept-encoding', 'content-length': gz.length });
            return end(gz);
        }
        if (headers) writeHead(code, headers);
        return end(body);
    };
}

function proxy(req, res) {
    const up = http.request(
        { hostname: WORLD.hostname, port: WORLD.port, path: req.url, method: req.method, headers: { ...req.headers, host: WORLD.host }, timeout: 10_000 },
        r => {
            if (String(r.headers['content-type'] ?? '').includes('json') && accepts(req) && !r.headers['content-encoding']) {
                const h = { ...r.headers, 'content-encoding': 'gzip', vary: 'accept-encoding' };
                delete h['content-length'];
                res.writeHead(r.statusCode ?? 502, h);
                r.pipe(zlib.createGzip({ level: 6 })).pipe(res);
                return;
            }
            res.writeHead(r.statusCode ?? 502, r.headers);
            r.pipe(res);
        }
    );
    up.on('timeout', () => up.destroy(new Error('upstream timeout')));
    up.on('error', e => {
        if (!res.headersSent) res.writeHead(502, { 'content-type': 'application/json' });
        res.end(JSON.stringify({ error: `world unreachable: ${e.message}` }));
    });
    req.pipe(up);
}

// the bots' live trips: {"updated", "paths": {id: [level, x, z, …]}, "bots": [[name, id, next point, eta ticks]]}
const PATHS_MAX = 2 * 1024 * 1024;
let paths = { at: 0, body: '{"paths":{},"bots":[]}' };
function pathsApi(req, res) {
    if (req.method === 'GET' || req.method === 'HEAD') {
        const age = paths.at ? Math.round((Date.now() - paths.at) / 1000) : null;
        res.writeHead(200, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(`{"ageS":${age},"feed":${paths.body}}`);
        return;
    }
    if (req.method !== 'POST') { res.writeHead(405).end(); return; }
    const chunks = [];
    let n = 0;
    req.on('data', c => { n += c.length; if (n > PATHS_MAX) { res.writeHead(413).end(); req.destroy(); } else chunks.push(c); });
    req.on('end', () => {
        if (n > PATHS_MAX) return;
        const body = Buffer.concat(chunks).toString('utf8');
        try {
            const v = JSON.parse(body);
            if (typeof v !== 'object' || !v || !Array.isArray(v.bots) || typeof v.paths !== 'object') throw new Error('shape');
        } catch {
            res.writeHead(400, { 'content-type': 'text/plain' }).end('want {"paths":{…},"bots":[…]}');
            return;
        }
        paths = { at: Date.now(), body };
        res.writeHead(204).end();
    });
}

const PAGES = new Set(['/houses', '/works', '/bots', '/incidents', '/scenes', '/stewards', '/chronicle', '/hiscores', '/admin', '/season', '/architect']);

// the admin page's one read: every module's health in one place (no secrets: key roles and counts only)
const started = new Date().toISOString();
function adminApi(req, res) {
    const safe = f => { try { return f(); } catch (e) { return { error: String(e.message ?? e) }; } };
    res.writeHead(200, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(JSON.stringify({
        started, uptimeS: Math.round(process.uptime()), rssMB: Math.round(process.memoryUsage().rss / 1e6), world: WORLD.href,
        keys: { roles: roles(), legacyUses }, kube: safe(kubeStatus), history: safe(historyStatus), media: safe(mediaStatus), board: safe(boardStatus),
        paths: { ageS: paths.at ? Math.round((Date.now() - paths.at) / 1000) : null }
    }));
}
// the dashboard's query keys: an old link to /?sel=… or /?view=map still opens the dashboard
const SPECTATE_KEYS = ['sel', 'view', 'watch', 'group', 'engine', 'lowmem', 'color', 'carry'];
const server = http.createServer((req, res) => {
    const url = new URL(req.url ?? '/', 'http://x');
    const { pathname } = url;
    if (pathname.startsWith('/api/') || pathname.startsWith('/board/api/') || (pathname.startsWith('/media/api/') && req.method === 'GET') || pathname === '/paths') gzipJson(req, res);
    if (pathname === '/' && (req.method === 'GET' || req.method === 'HEAD')) {
        if (SPECTATE_KEYS.some(k => url.searchParams.has(k))) res.writeHead(302, { location: `/spectate${url.search}` }).end();
        else serveStatic(req, res, '/home.html');
    } else if (pathname === '/spectate' && (req.method === 'GET' || req.method === 'HEAD')) {
        serveStatic(req, res, '/index.html');
    } else if (pathname === '/paths') {
        pathsApi(req, res);
    } else if (pathname.startsWith('/board/api/')) {
        boardApi(req, res, pathname);
    } else if (pathname.startsWith('/media/')) {
        mediaApi(req, res, pathname);
    } else if (pathname.startsWith('/bots/') && pathname.length > 6 && (req.method === 'GET' || req.method === 'HEAD')) {
        serveStatic(req, res, '/bot.html');
    } else if (['/api/history', '/api/events', '/api/hiscores', '/api/player', '/api/carriers'].includes(pathname)) {
        historyApi(req, res, pathname);
    } else if (pathname === '/api/players') {
        playersApi(req, res);
    } else if (pathname === '/api/admin') {
        adminApi(req, res);
    } else if (pathname.startsWith('/works/') && pathname.length > 7 && (req.method === 'GET' || req.method === 'HEAD')) {
        serveStatic(req, res, '/work.html');
    } else if (pathname.startsWith('/houses/') && pathname.length > 8 && (req.method === 'GET' || req.method === 'HEAD')) {
        serveStatic(req, res, '/house.html');
    } else if (pathname.startsWith('/api/')) {
        kubeApi(req, res, pathname);
    } else if (pathname === '/board' || pathname === '/board/') {
        serveStatic(req, res, '/board.html');
    } else if (PAGES.has(pathname.replace(/\/$/, ''))) {
        serveStatic(req, res, pathname.replace(/\/$/, '') + '.html');
    } else if (pathname === '/healthz') {
        res.writeHead(200, { 'content-type': 'text/plain' }).end('ok');
    } else if (pathname.startsWith('/spectate/')) {
        proxy(req, res);
    } else if ((req.method === 'GET' || req.method === 'HEAD') && isStatic(pathname)) {
        serveStatic(req, res, pathname);
    } else if (req.method === 'GET' || req.method === 'HEAD') {
        proxy(req, res); // a pane's cache files (/crc, /title…, on-demand maps and models)
    } else {
        res.writeHead(405).end();
    }
});
// a pane's game connection (ClientStream: ws://<this host>/): a raw TCP pipe of the upgrade to the world's web port
server.on('upgrade', (req, socket, head) => {
    const up = net.connect(Number(WORLD.port || 80), WORLD.hostname, () => {
        const headers = Object.entries({ ...req.headers, host: WORLD.host }).map(([k, v]) => `${k}: ${v}`).join('\r\n');
        up.write(`${req.method} ${req.url} HTTP/1.1\r\n${headers}\r\n\r\n`);
        if (head?.length) up.write(head);
        up.pipe(socket);
        socket.pipe(up);
    });
    const close = () => { socket.destroy(); up.destroy(); };
    up.on('error', close);
    socket.on('error', close);
    up.on('close', () => socket.destroy());
    socket.on('close', () => up.destroy());
});
startHistory(WORLD);
startPlayers(WORLD);
server.listen(PORT, '0.0.0.0', () => console.log(`spectate-web on :${PORT} -> ${WORLD.href}`));
