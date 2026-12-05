// The site's host-pushed files (docs/OVERSEER.md "The army's site"): scene videos from bots/tools/record.py, the
// stewards' latest records from bots/tools/steward.py, and the chronicle (bots/data/chronicle.jsonl). The host pushes;
// the pod never reads the host. Everything lives under $MEDIA_DIR (a PVC of its own, spectate-web-media), so video churn
// never touches the Muster Board's database. No dependencies.
//
//   PUT  /media/api/videos/<name>.mp4|.json   a scene video or its sidecar (raw body; .part then rename). Send the sidecar
//                                             first: after an mp4, retention keeps the newest videos (by the sidecar's
//                                             recording time) within MEDIA_KEEP_GB; the answer has {kept, removed}.
//   HEAD /media/api/videos/<name>.mp4          {size} in x-size: the uploader skips files already there at that size
//   GET  /media/api/videos                     {keepGB, usedBytes, videos: [{name, size, at, meta}]} newest first
//   GET  /media/videos/<name>.mp4              the file, with HTTP Range (a <video> streams and seeks)
//   PUT  /media/api/stewards/<house>.json      one house's latest steward record
//   GET  /media/api/stewards                   {house: record} with each record's `received`
//   GET  /media/api/stewards/prev              {house: record}: each house's plan before the latest (the Stewards diff)
//   PUT  /media/api/chronicle                  the whole chronicle.jsonl (replaces it)
//   GET  /media/api/chronicle                  {sha, chapters: [...]} oldest first (sha256 of the file: the pusher skips a match)
//   PUT  /media/api/live/<key>.json            a live doc from the host (≤ 4 MB; record.py watch: `scenes`, works.py sync:
//                                              `deliveries`), replaced each time
//   GET  /media/api/live/<key>                 one live doc (pages read only what they need: deliveries grows with the tally)
//   GET  /media/api/live                       {key: doc} with each doc's `received` (every doc: avoid on a timer)
//   POST /media/api/hide                       {video, hidden, reason}: soft-hide a video (architect key; logged; the file
//                                              stays until retention). GET videos leaves hidden ones out unless ?all=1.
//   GET  /media/api/modlog                     the hide/unhide log, newest first
// Writes need `Authorization: Bearer <key>` (keys.mjs): the media key (uploads), the architect key, or the old board key.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { allowed, anyKey, roleOf } from './keys.mjs';

const DIR = process.env.MEDIA_DIR ?? '/media';
const KEEP = Number(process.env.MEDIA_KEEP_GB ?? 8) * 1024 ** 3;
const MAX_VIDEO = 2 * 1024 ** 3;   // one upload
const MAX_JSON = 8 * 1024 ** 2;
const NAME = /^[A-Za-z0-9][A-Za-z0-9_.\-]{0,150}\.(mp4|json)$/;
const HOUSE = /^[a-z0-9-]{1,40}$/;
const sub = d => { const p = path.join(DIR, d); fs.mkdirSync(p, { recursive: true }); return p; };

const LIVE = /^[a-z0-9-]{1,40}$/;
const hiddenFile = () => path.join(sub(''), 'hidden.json');
const hiddenSet = () => readJson(hiddenFile()) ?? {};
function modlog(entry) { fs.appendFileSync(path.join(sub(''), 'modlog.jsonl'), JSON.stringify({ at: new Date().toISOString(), ...entry }) + '\n'); }
const send = (res, code, obj) => res.writeHead(code, { 'content-type': 'application/json', 'cache-control': 'no-store' }).end(JSON.stringify(obj));

// stream the body to <file>.part, then rename: a reader never sees half a file
function receive(req, res, file, max, done) {
    const len = Number(req.headers['content-length'] ?? NaN);
    if (len > max) return send(res, 413, { error: `over ${max} bytes` });
    const part = `${file}.part`;
    const out = fs.createWriteStream(part);
    let n = 0, failed = false;
    const fail = (code, msg) => { if (failed) return; failed = true; out.destroy(); fs.rm(part, { force: true }, () => {}); if (!res.headersSent) send(res, code, { error: msg }); req.destroy(); };
    req.on('data', c => { n += c.length; if (n > max) fail(413, `over ${max} bytes`); });
    req.on('error', () => fail(400, 'upload broken'));
    out.on('error', e => fail(500, `storage: ${e.message}`));
    req.pipe(out);
    out.on('finish', () => {
        if (failed) return;
        if (!Number.isNaN(len) && n !== len) return fail(400, `got ${n} of ${len} bytes`);
        try { done(part, n); } catch (e) { fail(400, String(e.message ?? e)); }
    });
}

function readJsonBody(req, res, cb) {
    const chunks = []; let n = 0;
    req.on('data', c => { n += c.length; if (n > 64 * 1024) { send(res, 413, { error: 'too large' }); req.destroy(); } else chunks.push(c); });
    req.on('end', () => {
        if (n > 64 * 1024) return;
        let v; try { v = JSON.parse(Buffer.concat(chunks).toString('utf8')); } catch { return send(res, 400, { error: 'not JSON' }); }
        try { cb(v); } catch (e) { send(res, 400, { error: String(e.message ?? e) }); }
    });
}

function readJson(file) { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return null; } }

function videos() {
    const d = sub('videos');
    return fs.readdirSync(d).filter(f => f.endsWith('.mp4')).map(f => {
        const st = fs.statSync(path.join(d, f));
        const meta = readJson(path.join(d, f.slice(0, -4) + '.json'));
        const at = meta?.recording_started ? meta.recording_started * 1000 : st.mtimeMs;
        return { name: f.slice(0, -4), size: st.size, at: new Date(at).toISOString(), meta };
    }).sort((a, b) => b.at.localeCompare(a.at));
}

// keep the newest videos (by recording time: upload the sidecar first) whose sizes add up to KEEP; delete the rest, mp4
// and sidecar. The newest one is always kept, even alone over the budget. An old video backfilled past the budget is
// deleted again at once (the answer says kept: false).
function retain() {
    const d = sub('videos');
    let used = 0;
    const gone = [];
    for (const [i, v] of videos().entries()) {
        used += v.size;
        if (used > KEEP && i > 0) {
            for (const ext of ['.mp4', '.json']) fs.rmSync(path.join(d, v.name + ext), { force: true });
            gone.push(v.name);
            used -= v.size;
        }
    }
    if (gone.length) console.log(`media: retention (${KEEP / 1024 ** 3} GB) removed ${gone.join(', ')}`);
    return gone;
}

// a video file with Range: 206 for bytes=a-b (and a-), 416 when out of range
function serveVideo(req, res, file) {
    let st;
    try { st = fs.statSync(file); } catch { res.writeHead(404, { 'content-type': 'text/plain' }).end('no such video'); return; }
    const type = file.endsWith('.json') ? 'application/json' : 'video/mp4';
    const head = { 'content-type': type, 'accept-ranges': 'bytes', 'cache-control': 'public, max-age=3600' };
    const m = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range ?? '');
    if (!m || (m[1] === '' && m[2] === '')) {
        res.writeHead(200, { ...head, 'content-length': st.size });
        if (req.method === 'HEAD') return res.end();
        return fs.createReadStream(file).pipe(res);
    }
    let start = m[1] === '' ? Math.max(0, st.size - Number(m[2])) : Number(m[1]);
    let end = m[1] !== '' && m[2] !== '' ? Math.min(Number(m[2]), st.size - 1) : st.size - 1;
    if (start >= st.size || start > end) { res.writeHead(416, { 'content-range': `bytes */${st.size}` }).end(); return; }
    res.writeHead(206, { ...head, 'content-length': end - start + 1, 'content-range': `bytes ${start}-${end}/${st.size}` });
    if (req.method === 'HEAD') return res.end();
    fs.createReadStream(file, { start, end }).pipe(res);
}

export function mediaStatus() {
    const vs = videos(), hid = hiddenSet();
    const docs = dir => { const d = sub(dir); return Object.fromEntries(fs.readdirSync(d).filter(f => f.endsWith('.json') && !f.endsWith('.prev.json')).map(f => [f.slice(0, -5), readJson(path.join(d, f))?.received ?? null])); };
    let chron = null;
    try { const st = fs.statSync(path.join(DIR, 'chronicle.jsonl')); chron = { bytes: st.size, at: st.mtime.toISOString(), chapters: fs.readFileSync(path.join(DIR, 'chronicle.jsonl'), 'utf8').split('\n').filter(Boolean).length }; } catch { /* none */ }
    return { videos: vs.length, usedBytes: vs.reduce((a, v) => a + v.size, 0), keepGB: KEEP / 1024 ** 3, hidden: Object.keys(hid).length,
        newest: vs[0] ? { name: vs[0].name, at: vs[0].at } : null, live: docs('live'), stewards: docs('stewards'), chronicle: chron };
}

export function mediaApi(req, res, pathname) {
    try { route(req, res, pathname); }
    catch (e) { console.error('media:', e); if (!res.headersSent) send(res, 500, { error: 'media storage: ' + String(e.message ?? e) }); }
}

function route(req, res, pathname) {
    // the files themselves
    if (pathname.startsWith('/media/videos/')) {
        const name = decodeURIComponent(pathname.slice('/media/videos/'.length));
        if (!NAME.test(name) || (req.method !== 'GET' && req.method !== 'HEAD')) return send(res, 404, { error: 'no such video' });
        return serveVideo(req, res, path.join(sub('videos'), name));
    }
    const r = pathname.replace(/^\/media\/api\//, '');
    if (req.method === 'GET' && r === 'videos') {
        const vs = videos(), hid = hiddenSet();
        const all = new URL(req.url, 'http://x').searchParams.get('all') === '1';
        const shown = vs.filter(v => all || !hid[v.name]).map(v => hid[v.name] ? { ...v, hidden: hid[v.name] } : v);
        return send(res, 200, { keepGB: KEEP / 1024 ** 3, usedBytes: vs.reduce((a, v) => a + v.size, 0), hiddenCount: vs.filter(v => hid[v.name]).length, videos: shown });
    }
    if (req.method === 'GET' && r.startsWith('live/')) {
        const k = r.slice('live/'.length).replace(/\.json$/, '');
        const doc = LIVE.test(k) ? readJson(path.join(sub('live'), `${k}.json`)) : null;
        return doc ? send(res, 200, doc) : send(res, 404, { error: 'no such live doc' });
    }
    if (req.method === 'GET' && r === 'live') {
        const d = sub('live');
        return send(res, 200, Object.fromEntries(fs.readdirSync(d).filter(f => f.endsWith('.json')).map(f => [f.slice(0, -5), readJson(path.join(d, f))])));
    }
    if (req.method === 'GET' && r === 'modlog') {
        let lines = [];
        try { lines = fs.readFileSync(path.join(sub(''), 'modlog.jsonl'), 'utf8').split('\n').filter(Boolean).map(l => JSON.parse(l)); } catch { /* none yet */ }
        return send(res, 200, lines.reverse().slice(0, 500));
    }
    if (req.method === 'GET' && (r === 'stewards' || r === 'stewards/prev')) {
        // the latest record per house; stewards/prev: the one before it (the plan the latest replaced, for the diff)
        const d = sub('stewards'), prev = r === 'stewards/prev';
        return send(res, 200, Object.fromEntries(fs.readdirSync(d).filter(f => prev ? f.endsWith('.prev.json') : f.endsWith('.json') && !f.endsWith('.prev.json'))
            .map(f => [f.replace(/(\.prev)?\.json$/, ''), readJson(path.join(d, f))])));
    }
    if (req.method === 'GET' && r === 'chronicle') {
        let text = '';
        try { text = fs.readFileSync(path.join(DIR, 'chronicle.jsonl'), 'utf8'); } catch { /* none pushed yet */ }
        const chapters = text.split('\n').filter(Boolean).flatMap(l => { try { return [JSON.parse(l)]; } catch { return []; } });
        return send(res, 200, { sha: text ? crypto.createHash('sha256').update(text).digest('hex') : null, chapters });
    }
    if (req.method === 'HEAD' && r.startsWith('videos/')) {
        const name = r.slice('videos/'.length);
        if (!NAME.test(name)) return res.writeHead(404).end();
        try { const st = fs.statSync(path.join(sub('videos'), name)); return res.writeHead(200, { 'x-size': st.size }).end(); }
        catch { return res.writeHead(404).end(); }
    }
    if (req.method === 'POST' && r === 'hide') {
        if (!roleOf(req)) return send(res, 401, { error: anyKey() ? 'the key is wrong' : 'no key configured' });
        if (!allowed(req, 'hide')) return send(res, 403, { error: `the ${roleOf(req)} key may not hide` });
        return readJsonBody(req, res, v => {
            const name = String(v.video ?? '').replace(/\.mp4$/, '');
            if (!NAME.test(name + '.mp4') || !fs.existsSync(path.join(sub('videos'), name + '.mp4'))) return send(res, 404, { error: 'no such video' });
            const hid = hiddenSet(), hide = v.hidden !== false, reason = String(v.reason ?? '').slice(0, 200);
            if (hide) hid[name] = { at: new Date().toISOString(), reason }; else delete hid[name];
            fs.writeFileSync(hiddenFile() + '.part', JSON.stringify(hid)); fs.renameSync(hiddenFile() + '.part', hiddenFile());
            modlog({ role: roleOf(req), action: hide ? 'hide' : 'unhide', video: name, reason });
            send(res, 200, { ok: true, video: name, hidden: hide });
        });
    }
    if (req.method !== 'PUT') return send(res, 405, { error: 'method' });
    if (!roleOf(req)) return send(res, 401, { error: anyKey() ? 'the key is wrong' : 'uploads are off (no key configured)' });
    if (!allowed(req, 'upload')) return send(res, 403, { error: `the ${roleOf(req)} key may not upload` });
    if (r.startsWith('live/')) {
        const k = r.slice('live/'.length).replace(/\.json$/, '');
        if (!LIVE.test(k)) return send(res, 400, { error: 'want live/<key>.json' });
        const file = path.join(sub('live'), `${k}.json`);
        return receive(req, res, file, 4 * 1024 ** 2, (part, n) => {
            const v = JSON.parse(fs.readFileSync(part, 'utf8'));
            if (!v || typeof v !== 'object' || Array.isArray(v)) throw new Error('want a JSON object');
            fs.writeFileSync(part, JSON.stringify({ ...v, received: new Date().toISOString() }));
            fs.renameSync(part, file);
            send(res, 200, { ok: true, key: k, bytes: n });
        });
    }
    if (r.startsWith('videos/')) {
        const name = r.slice('videos/'.length);
        if (!NAME.test(name)) return send(res, 400, { error: 'want videos/<name>.mp4 or .json ([A-Za-z0-9_.-])' });
        const file = path.join(sub('videos'), name);
        const isJson = name.endsWith('.json');
        return receive(req, res, file, isJson ? MAX_JSON : MAX_VIDEO, (part, n) => {
            if (isJson) JSON.parse(fs.readFileSync(part, 'utf8'));
            fs.renameSync(part, file);
            const removed = isJson ? [] : retain();
            const self = name.slice(0, -4);
            send(res, 200, { ok: true, name, bytes: n, kept: !removed.includes(self), removed: removed.filter(x => x !== self) });
        });
    }
    if (r.startsWith('stewards/')) {
        const house = r.slice('stewards/'.length).replace(/\.json$/, '');
        if (!HOUSE.test(house)) return send(res, 400, { error: 'want stewards/<house>.json' });
        const file = path.join(sub('stewards'), `${house}.json`);
        return receive(req, res, file, MAX_JSON, (part, n) => {
            const v = JSON.parse(fs.readFileSync(part, 'utf8'));
            if (!v || typeof v !== 'object' || Array.isArray(v)) throw new Error('want a JSON object');
            fs.writeFileSync(part, JSON.stringify({ ...v, received: new Date().toISOString() }));
            // a new plan (another `at`) keeps the one it replaces as <house>.prev.json; a re-push of the same plan (its
            // posts marked) doesn't
            const cur = readJson(file);
            if (cur && cur.at !== v.at) fs.renameSync(file, path.join(sub('stewards'), `${house}.prev.json`));
            fs.renameSync(part, file);
            send(res, 200, { ok: true, house, bytes: n });
        });
    }
    if (r === 'chronicle') {
        const file = path.join(sub(''), 'chronicle.jsonl');
        return receive(req, res, file, MAX_JSON, (part, n) => {
            const lines = fs.readFileSync(part, 'utf8').split('\n').filter(Boolean);
            lines.forEach((l, i) => { try { JSON.parse(l); } catch { throw new Error(`line ${i + 1} is not JSON`); } });
            fs.renameSync(part, file);
            send(res, 200, { ok: true, chapters: lines.length, bytes: n });
        });
    }
    send(res, 404, { error: 'no such route' });
}
