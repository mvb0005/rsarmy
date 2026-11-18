// rsarmy spectate dashboard server (overseer/web). Runs in its own pod, so dashboard/map changes deploy without
// restarting world-0 (scripts/spectate-web.sh). No dependencies: node:http only.
//
//   GET  /, /map.html, /mapview.js, /worldmap.jag   static files from ./public
//   *    /spectate/...                               proxied to the world's web port (JSON + the army feed POST)
//   GET  /healthz                                    liveness
//
// Env: PORT (default 8899), WORLD_URL (default http://world-0.world.rsarmy.svc.cluster.local:8888).
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';

const PORT = Number(process.env.PORT ?? 8899);
const WORLD = new URL(process.env.WORLD_URL ?? 'http://world-0.world.rsarmy.svc.cluster.local:8888');
const ROOT = path.join(path.dirname(new URL(import.meta.url).pathname), 'public');

const TYPES = {
    '.html': 'text/html; charset=utf-8',
    '.js': 'text/javascript; charset=utf-8',
    '.map': 'application/json',
    '.jag': 'application/octet-stream',
    '.png': 'image/png',
    '.ico': 'image/x-icon'
};

function serveStatic(req, res, pathname) {
    const rel = pathname === '/' ? 'index.html' : decodeURIComponent(pathname).replace(/^\/+/, '');
    const file = path.join(ROOT, rel);
    if (!file.startsWith(ROOT + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
        res.writeHead(404, { 'content-type': 'text/plain' }).end('not found');
        return;
    }
    const type = TYPES[path.extname(file)] ?? 'application/octet-stream';
    // html is never cached (a redeploy shows at once); the bundle and map data are revalidated
    res.writeHead(200, { 'content-type': type, 'cache-control': type.startsWith('text/html') ? 'no-store' : 'no-cache' });
    fs.createReadStream(file).pipe(res);
}

function proxy(req, res) {
    const up = http.request(
        { hostname: WORLD.hostname, port: WORLD.port, path: req.url, method: req.method, headers: { ...req.headers, host: WORLD.host }, timeout: 10_000 },
        r => {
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

http.createServer((req, res) => {
    const { pathname } = new URL(req.url ?? '/', 'http://x');
    if (pathname === '/healthz') {
        res.writeHead(200, { 'content-type': 'text/plain' }).end('ok');
    } else if (pathname.startsWith('/spectate/')) {
        proxy(req, res);
    } else if (req.method === 'GET' || req.method === 'HEAD') {
        serveStatic(req, res, pathname);
    } else {
        res.writeHead(405).end();
    }
}).listen(PORT, '0.0.0.0', () => console.log(`spectate-web on :${PORT} -> ${WORLD.href}`));
