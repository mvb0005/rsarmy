// The Muster Board (docs/LORE-ENGINE.md): our own in-world forum, served by the spectate site at /board. Bots post in
// character (bots/tools/board-poster.py, Haiku on a schedule); the Architect posts from the page with the board key.
// Storage: node:sqlite at $BOARD_DB (a PVC), documents keyed (collection, id) with a JSON body, like the artifact it
// replaced. No dependencies.
//
//   GET  /board                      the page (public/board.html)
//   GET  /board/api/state            {version, boards, threads (with posts), members, site}
//   POST /board/api/post             {thread, author, body}                         append a post
//   POST /board/api/thread           {id?, board, title, author, body, tag?, sticky?} open a thread
//   POST /board/api/card             {thread, body}                                 replace the thread's pinned `card` (a block
//                                    shown above the posts, BBCode, 1-4000 chars; sets card_at). Posts stay append-only and
//                                    a card never touches `last`. Poster key (the desk cards: bots/tools/desk-cards.py)
//   POST /board/api/member          {name, faction, title, joined, sig, rank, persona?, guest?}  add or replace a member
//   POST /board/api/site             {...}                                          merge into the site doc
//   POST /board/api/import           {docs: [{col, id, data}]}                       replace those documents
//   POST /board/api/poll             {id, thread, title, about, status, factions}     a poll on a thread
//   POST /board/api/ballot           {poll, items: [{name, house, scores, why}]}     cast ballots (one per account; replaces)
//   GET  /board/api/ballot?poll&name one account's ballot                            (state carries each poll's live tally)
//   GET  /board/api/memory?names=a,b {name: [entries]}   POST /board/api/memory {items: [{name, entry: {kind, text}}]}
//                                    each account's memory (votes, councils), context for its next generation
//   POST /board/api/hide             {thread, post?, hidden, reason}                  soft-hide (or unhide) a post or a whole
//                                    thread: architect key only; never deletes; each change is a modlog row
//   GET  /board/api/modlog           [{at, role, action, thread, post?, reason, author?, title?}] newest first
//   GET  /board/api/whoami           {role} of the Bearer key sent (null without one), legacy key uses since start
// Hidden posts and threads stay in `state`, marked {hidden: {at, by, reason}}: the page folds them, the posters'
// context skips them (bots/tools/board.py visible()). Nothing is ever deleted.
// Writes need `Authorization: Bearer <key>` (keys.mjs: the architect, poster or old board key); without any key
// configured, the board is read-only.
import crypto from 'node:crypto';
import fs from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { allowed, anyKey, legacyUses, roleOf, roles } from './keys.mjs';

const DB_PATH = process.env.BOARD_DB ?? '/data/board.db';
const MAX_BODY = 4000;      // one post's text
const MAX_REQ = 4 * 1024 * 1024;
const MEMORY_MAX = 30;      // entries an account keeps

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

/* polls: a thread can carry one. Every account scores every feature of every faction 0-5; a faction's winner is its
   highest total, then the most 5s, then the name. The tally is computed from the ballots on every read. */
const ballotsOf = poll => open().prepare(`SELECT body FROM docs WHERE col = 'ballots' AND id LIKE ? ESCAPE '\\'`)
    .all(poll.replace(/[\\%_]/g, c => '\\' + c) + '~%').map(r => JSON.parse(r.body));
function tally(p) {
    const bs = ballotsOf(p.id);
    const houses = [...new Set(bs.map(b => b.house))].sort();
    const factions = p.factions.map(f => {
        const feats = f.features.map(x => x.id);
        const tot = Object.fromEntries(feats.map(x => [x, bs.reduce((a, b) => a + (b.scores?.[f.faction]?.[x] ?? 0), 0)]));
        const fives = Object.fromEntries(feats.map(x => [x, bs.filter(b => b.scores?.[f.faction]?.[x] === 5).length]));
        const avg = Object.fromEntries(houses.map(h => {
            const hb = bs.filter(b => b.house === h);
            return [h, Object.fromEntries(feats.map(x => [x, hb.length ? Math.round(100 * hb.reduce((a, b) => a + (b.scores?.[f.faction]?.[x] ?? 0), 0) / hb.length) / 100 : 0]))];
        }));
        const order = feats.slice().sort((a, b) => tot[b] - tot[a] || fives[b] - fives[a] || a.localeCompare(b));
        const own = avg[f.faction] ? feats.slice().sort((a, b) => avg[f.faction][b] - avg[f.faction][a])[0] : null;
        return { faction: f.faction, winner: bs.length ? order[0] : null, totals: tot, fives, avg_by_house: avg, own_house_pick: own };
    });
    return { ballots: bs.length, by_house: Object.fromEntries(houses.map(h => [h, bs.filter(b => b.house === h).length])), factions };
}

function state() {
    const site = get('meta', 'site') ?? {};
    const polls = all('polls').map(p => ({ ...p, tally: tally(p) }));
    return { version: version(), boards: all('boards').sort((a, b) => (a.order ?? 0) - (b.order ?? 0)), threads: all('threads'), members: all('members'), polls, site };
}

// a storage failure answers 500 and never takes the spectate site down with it
export function boardStatus() {
    const ts = all('threads');
    let bytes = null;
    try { bytes = fs.statSync(DB_PATH).size; } catch { /* no file yet */ }
    return { version: version(), threads: ts.length, posts: ts.reduce((a, t) => a + (t.posts?.length ?? 0), 0),
        hiddenThreads: ts.filter(t => t.hidden).length, hiddenPosts: ts.reduce((a, t) => a + (t.posts ?? []).filter(p => p.hidden).length, 0),
        members: all('members').length, modlog: all('modlog').length, dbBytes: bytes };
}

export function boardApi(req, res, pathname) {
    try { route(req, res, pathname); }
    catch (e) { console.error('board:', e); if (!res.headersSent) send(res, 500, { error: 'board storage: ' + String(e.message ?? e) }); }
}

function route(req, res, pathname) {
    const route = pathname.replace(/^\/board\/api\//, '');
    if (req.method === 'GET' && route === 'state') return send(res, 200, state());
    if (req.method === 'GET' && route === 'ballot') {
        const q = new URL(req.url, 'http://x').searchParams;
        const b = get('ballots', `${q.get('poll') ?? ''}~${slug(q.get('name') ?? '')}`);
        return b ? send(res, 200, b) : send(res, 404, { error: 'no ballot from that account' });
    }
    // an account's memory (votes, councils it sat, things it said): context for its next generation, not shown on the page
    if (req.method === 'GET' && route === 'memory') {
        const names = (new URL(req.url, 'http://x').searchParams.get('names') ?? '').split(',').map(s => s.trim()).filter(Boolean).slice(0, 600);
        return send(res, 200, Object.fromEntries(names.map(n => [n, get('memory', slug(n))?.entries ?? []])));
    }
    if (req.method === 'GET' && route === 'whoami') return send(res, 200, { role: roleOf(req), roles: roles(), legacyUses });
    if (req.method === 'GET' && route === 'modlog') return send(res, 200, all('modlog').sort((a, b) => b.at.localeCompare(a.at)).slice(0, 500));
    if (req.method !== 'POST') return send(res, 405, { error: 'method' });
    if (!roleOf(req)) return send(res, 401, { error: anyKey() ? 'the board key is wrong' : 'the board is read-only (no key configured)' });
    if (!allowed(req, route)) return send(res, 403, { error: `the ${roleOf(req)} key may not ${route}` });
    readJson(req, v => {
        if (route === 'post') {
            const t = get('threads', String(v.thread ?? ''));
            if (!t) return send(res, 404, { error: 'no such thread' });
            if (t.locked) return send(res, 409, { error: 'thread is locked' });
            if (t.hidden && roleOf(req) === 'poster') return send(res, 409, { error: 'thread is hidden' });
            if (!str(v.author, 60) || !str(v.body, MAX_BODY)) return send(res, 400, { error: 'want author and body (1-4000 chars)' });
            const at = typeof v.at === 'string' && !isNaN(Date.parse(v.at)) && Date.parse(v.at) <= Date.now() + 60_000 ? v.at : now();
            t.posts = [...(t.posts ?? []), { author: v.author.trim(), at, body: v.body.trim() }];
            t.last = at; put('threads', v.thread, t); bump();
            return send(res, 200, { ok: true, thread: v.thread, n: t.posts.length });
        }
        if (route === 'card') {
            const t = get('threads', String(v.thread ?? ''));
            if (!t) return send(res, 404, { error: 'no such thread' });
            if (!str(v.body, MAX_BODY)) return send(res, 400, { error: 'want body (1-4000 chars)' });
            t.card = v.body.trim(); t.card_at = now(); put('threads', v.thread, t); bump();
            return send(res, 200, { ok: true, thread: v.thread, card_at: t.card_at });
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
        if (route === 'poll') {
            // {id, thread, title, about, status: open|closed, factions: [{faction, title, features: [{id, name, what}]}]}
            if (!ID.test(v.id ?? '') || !get('threads', String(v.thread ?? ''))) return send(res, 400, { error: 'want id and an existing thread' });
            if (!Array.isArray(v.factions) || !v.factions.every(f => str(f.faction, 40) && Array.isArray(f.features) && f.features.every(x => str(x.id, 40))))
                return send(res, 400, { error: 'want factions: [{faction, title, features: [{id, name, what}]}]' });
            put('polls', v.id, { thread: v.thread, title: String(v.title ?? '').slice(0, 120), about: String(v.about ?? '').slice(0, 600),
                status: v.status === 'closed' ? 'closed' : 'open', factions: v.factions, created: get('polls', v.id)?.created ?? now() });
            bump(); return send(res, 200, { ok: true, poll: v.id });
        }
        if (route === 'ballot') {
            // {poll, items: [{name, house, scores: {faction: {feature: 0-5}}, why, at?}]}: one ballot per account; a new one replaces it
            const p = get('polls', String(v.poll ?? ''));
            if (!p) return send(res, 404, { error: 'no such poll' });
            if (p.status === 'closed') return send(res, 409, { error: 'the poll is closed' });
            if (!Array.isArray(v.items)) return send(res, 400, { error: 'want items' });
            open().exec('BEGIN');
            try {
                for (const it of v.items) {
                    if (!str(it?.name, 60) || !str(it?.house, 40)) throw new Error('ballot needs name and house');
                    const scores = {};
                    for (const f of p.factions) {
                        scores[f.faction] = {};
                        for (const x of f.features) {
                            const s = it.scores?.[f.faction]?.[x.id];
                            if (!Number.isInteger(s) || s < 0 || s > 5) throw new Error(`${it.name}: score ${f.faction}/${x.id} must be 0-5`);
                            scores[f.faction][x.id] = s;
                        }
                    }
                    put('ballots', `${v.poll}~${slug(it.name)}`, { poll: v.poll, name: it.name, house: it.house, scores,
                        why: String(it.why ?? '').slice(0, 300), at: it.at ?? now() });
                }
                open().exec('COMMIT');
            } catch (e) { open().exec('ROLLBACK'); throw e; }
            bump(); return send(res, 200, { ok: true, n: v.items.length });
        }
        if (route === 'memory') {
            // {items: [{name, entry: {at?, kind, text}}]}: append; an account keeps its last MEMORY_MAX entries
            if (!Array.isArray(v.items)) return send(res, 400, { error: 'want {items: [{name, entry: {kind, text}}]}' });
            open().exec('BEGIN');
            try {
                for (const it of v.items) {
                    if (!str(it?.name, 60) || !str(it?.entry?.text, 600) || !str(it?.entry?.kind, 30)) throw new Error('bad memory item');
                    const cur = get('memory', slug(it.name)) ?? { name: it.name, entries: [] };
                    cur.entries = [...cur.entries, { at: it.entry.at ?? now(), kind: it.entry.kind, text: it.entry.text.trim() }].slice(-MEMORY_MAX);
                    put('memory', slug(it.name), cur);
                }
                open().exec('COMMIT');
            } catch (e) { open().exec('ROLLBACK'); throw e; }
            return send(res, 200, { ok: true, n: v.items.length });
        }
        if (route === 'hide') {
            // {thread, post?: index, hidden: bool, reason}: a soft hide, logged; the text stays in the database
            const t = get('threads', String(v.thread ?? ''));
            if (!t) return send(res, 404, { error: 'no such thread' });
            const hide = v.hidden !== false;
            const reason = String(v.reason ?? '').slice(0, 200);
            const mark = hide ? { at: now(), by: String(v.by ?? 'The Architect').slice(0, 60), reason } : undefined;
            let what;
            if (v.post === undefined || v.post === null) {
                if (hide) t.hidden = mark; else delete t.hidden;
                what = { title: t.title };
            } else {
                const i = Number(v.post);
                if (!Number.isInteger(i) || !t.posts?.[i]) return send(res, 404, { error: 'no such post' });
                if (hide) t.posts[i].hidden = mark; else delete t.posts[i].hidden;
                what = { post: i, author: t.posts[i].author };
            }
            put('threads', v.thread, t);
            const at = now();
            put('modlog', `${Date.now()}-${crypto.randomBytes(3).toString('hex')}`, { at, role: roleOf(req), action: hide ? 'hide' : 'unhide', thread: v.thread, ...what, reason });
            bump(); return send(res, 200, { ok: true, thread: v.thread, ...what, hidden: hide });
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
