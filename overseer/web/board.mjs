// The Muster Board (docs/LORE-ENGINE.md): our own in-world forum, served by the spectate site at /board. Bots post in
// character (bots/tools/board-poster.py, Haiku on a schedule); the Architect posts from the page with the board key.
// Storage: node:sqlite at $BOARD_DB (a PVC), documents keyed (collection, id) with a JSON body, like the artifact it
// replaced. No dependencies.
//
//   GET  /board                      the page (public/board.html)
//   GET  /board/api/state            {version, boards, threads (with posts), members, site}
//   POST /board/api/post             {thread, author, body}                         append a post
//   POST /board/api/thread           {id?, board, title, author, body, tag?, sticky?} open a thread
//   POST /board/api/member           {name, faction, title, joined, sig, rank, persona?, guest?}  add or replace a member
//   POST /board/api/site             {...}                                          merge into the site doc
//   POST /board/api/import           {docs: [{col, id, data}]}                       replace those documents
// Writes need `Authorization: Bearer $BOARD_TOKEN` (a k8s Secret); without a token configured, the board is read-only.
import crypto from 'node:crypto';
import { DatabaseSync } from 'node:sqlite';

const DB_PATH = process.env.BOARD_DB ?? '/data/board.db';
const TOKEN = (process.env.BOARD_TOKEN ?? '').trim(); // the Secret is made from a file: drop its trailing newline
const MAX_BODY = 4000;      // one post's text
const MAX_REQ = 4 * 1024 * 1024;

let db = null;
function open() {
    if (db) return db;
    db = new DatabaseSync(DB_PATH);
    db.exec(`CREATE TABLE IF NOT EXISTS docs (col TEXT NOT NULL, id TEXT NOT NULL, body TEXT NOT NULL, updated INTEGER NOT NULL,
             PRIMARY KEY (col, id)); CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v INTEGER NOT NULL);`);
    return db;
}
const bump = () => open().prepare(`INSERT INTO meta (k, v) VALUES ('version', 1) ON CONFLICT(k) DO UPDATE SET v = v + 1`).run();
const version = () => open().prepare(`SELECT v FROM meta WHERE k = 'version'`).get()?.v ?? 0;
const all = col => open().prepare(`SELECT id, body FROM docs WHERE col = ?`).all(col).map(r => ({ id: r.id, ...JSON.parse(r.body) }));
const get = (col, id) => { const r = open().prepare(`SELECT body FROM docs WHERE col = ? AND id = ?`).get(col, id); return r ? JSON.parse(r.body) : null; };
const put = (col, id, data) => open().prepare(`INSERT INTO docs (col, id, body, updated) VALUES (?, ?, ?, ?) ON CONFLICT(col, id) DO UPDATE SET body = excluded.body, updated = excluded.updated`)
    .run(col, id, JSON.stringify(data), Date.now());

const ID = /^[A-Za-z0-9_\-.~]{1,80}$/;
const slug = s => String(s).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 80) || 'x';
const now = () => new Date().toISOString().replace(/\.\d+Z$/, 'Z');
const str = (v, max) => typeof v === 'string' && v.trim().length > 0 && v.length <= max;

function authed(req) {
    if (!TOKEN) return false;
    const got = (req.headers.authorization ?? '').replace(/^Bearer\s+/i, '');
    const a = Buffer.from(got), b = Buffer.from(TOKEN);
    return a.length === b.length && crypto.timingSafeEqual(a, b);
}
function send(res, code, obj) { res.writeHead(code, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(JSON.stringify(obj)); }

function readJson(req, cb, res) {
    const chunks = []; let n = 0;
    req.on('data', c => { n += c.length; if (n > MAX_REQ) { send(res, 413, { error: 'too large' }); req.destroy(); } else chunks.push(c); });
    req.on('end', () => {
        if (n > MAX_REQ) return;
        let v; try { v = JSON.parse(Buffer.concat(chunks).toString('utf8')); } catch { return send(res, 400, { error: 'not JSON' }); }
        if (!v || typeof v !== 'object' || Array.isArray(v)) return send(res, 400, { error: 'want a JSON object' });
        try { cb(v); } catch (e) { send(res, 400, { error: String(e.message ?? e) }); }
    });
}

function state() {
    const site = get('meta', 'site') ?? {};
    return { version: version(), boards: all('boards').sort((a, b) => (a.order ?? 0) - (b.order ?? 0)), threads: all('threads'), members: all('members'), site };
}

// a storage failure answers 500 and never takes the spectate site down with it
export function boardApi(req, res, pathname) {
    try { route(req, res, pathname); }
    catch (e) { console.error('board:', e); if (!res.headersSent) send(res, 500, { error: 'board storage: ' + String(e.message ?? e) }); }
}

function route(req, res, pathname) {
    const route = pathname.replace(/^\/board\/api\//, '');
    if (req.method === 'GET' && route === 'state') return send(res, 200, state());
    if (req.method !== 'POST') return send(res, 405, { error: 'method' });
    if (!authed(req)) return send(res, 401, { error: TOKEN ? 'the board key is wrong' : 'the board is read-only (no key configured)' });
    readJson(req, v => {
        if (route === 'post') {
            const t = get('threads', String(v.thread ?? ''));
            if (!t) return send(res, 404, { error: 'no such thread' });
            if (t.locked) return send(res, 409, { error: 'thread is locked' });
            if (!str(v.author, 60) || !str(v.body, MAX_BODY)) return send(res, 400, { error: 'want author and body (1-4000 chars)' });
            const at = typeof v.at === 'string' && !isNaN(Date.parse(v.at)) && Date.parse(v.at) <= Date.now() + 60_000 ? v.at : now();
            t.posts = [...(t.posts ?? []), { author: v.author.trim(), at, body: v.body.trim() }];
            t.last = at; put('threads', v.thread, t); bump();
            return send(res, 200, { ok: true, thread: v.thread, n: t.posts.length });
        }
        if (route === 'thread') {
            if (!str(v.board, 80) || !get('boards', v.board)) return send(res, 404, { error: 'no such board' });
            if (!str(v.title, 120) || !str(v.author, 60) || !str(v.body, MAX_BODY)) return send(res, 400, { error: 'want title, author and body' });
            let id = typeof v.id === 'string' && ID.test(v.id) ? v.id : slug(v.title);
            while (get('threads', id)) id = `${id.slice(0, 70)}-${crypto.randomBytes(2).toString('hex')}`;
            const at = now();
            put('threads', id, { board: v.board, title: v.title.trim(), sticky: !!v.sticky, locked: false, tag: typeof v.tag === 'string' ? v.tag.slice(0, 20) : '',
                created: at, last: at, posts: [{ author: v.author.trim(), at, body: v.body.trim() }] });
            bump(); return send(res, 200, { ok: true, thread: id });
        }
        if (route === 'member') {
            if (!str(v.name, 60) || !str(v.faction, 20)) return send(res, 400, { error: 'want name and faction' });
            const keep = ['name', 'faction', 'title', 'joined', 'sig', 'rank', 'persona', 'guest'];
            put('members', slug(v.name), Object.fromEntries(keep.filter(k => k in v).map(k => [k, v[k]])));
            bump(); return send(res, 200, { ok: true, member: slug(v.name) });
        }
        if (route === 'site') { put('meta', 'site', { ...(get('meta', 'site') ?? {}), ...v }); bump(); return send(res, 200, { ok: true }); }
        if (route === 'import') {
            if (!Array.isArray(v.docs)) return send(res, 400, { error: 'want {docs: [{col, id, data}]}' });
            for (const d of v.docs) if (!ID.test(d.col ?? '') || !ID.test(d.id ?? '') || typeof d.data !== 'object') return send(res, 400, { error: `bad doc ${d.col}/${d.id}` });
            open().exec('BEGIN'); try { for (const d of v.docs) put(d.col, d.id, d.data); open().exec('COMMIT'); } catch (e) { open().exec('ROLLBACK'); throw e; }
            bump(); return send(res, 200, { ok: true, n: v.docs.length });
        }
        send(res, 404, { error: 'no such route' });
    }, res);
}
