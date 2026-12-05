// The site's service worker (registered by site/shell.js). It only takes:
//   - page loads (navigations) of the site's own pages: network first, the last good copy when offline;
//   - the shell (/site/*): network first too (a new page never meets an old shell), the cache when offline.
// Everything else (the game panes and their cache files, the websocket, /spectate/* JSON, /api/*, /board/api/*, /media/*)
// goes to the network untouched. A browser only runs it on https or localhost.
const CACHE = 'rsarmy-site-v1';
const SHELL = ['/site/shell.css', '/site/shell.js', '/site/icon-192.png', '/site/icon-512.png', '/manifest.webmanifest'];
const PAGES = /^\/($|spectate$|board$|houses$|works(\/[^/]+)?$|houses\/[^/]+$|hiscores$|admin$|season$|architect$|bots(\/[^/]+)?$|incidents$|scenes$|stewards$|chronicle$)/;

self.addEventListener('install', e => {
    e.waitUntil(caches.open(CACHE).then(c => c.addAll(SHELL)).then(() => self.skipWaiting()));
});
self.addEventListener('activate', e => {
    e.waitUntil(caches.keys().then(ks => Promise.all(ks.filter(k => k !== CACHE).map(k => caches.delete(k)))).then(() => self.clients.claim()));
});
self.addEventListener('fetch', e => {
    const req = e.request;
    if (req.method !== 'GET') return;
    const url = new URL(req.url);
    if (url.origin !== location.origin) return;
    if (req.mode === 'navigate' && PAGES.test(url.pathname)) {
        e.respondWith(fetch(req).then(r => {
            if (r.ok) { const copy = r.clone(); caches.open(CACHE).then(c => c.put(url.pathname, copy)); }
            return r;
        }).catch(() => caches.match(url.pathname).then(r => r ?? caches.match('/')).then(r => r ?? new Response(
            '<!doctype html><meta name="viewport" content="width=device-width"><body style="font:15px system-ui;padding:24px;background:#0d1014;color:#e7e4dc">The army\'s site can\'t be reached. It will come back when the network does.',
            { headers: { 'content-type': 'text/html; charset=utf-8' } }))));
        return;
    }
    if (url.pathname.startsWith('/site/') || url.pathname === '/manifest.webmanifest') {
        // network first, like the pages: a deploy's new html never runs against an old shell; the cache is for offline
        e.respondWith(caches.open(CACHE).then(c => fetch(req).then(r => { if (r.ok) c.put(req, r.clone()); return r; })
            .catch(() => c.match(req).then(hit => hit ?? Response.error()))));
    }
});
