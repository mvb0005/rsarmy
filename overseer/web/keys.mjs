// The site's write keys, one per role (docs/OVERSEER.md "Keys"). Each comes from the Secret spectate-web, all optional:
//   ARCHITECT_TOKEN  (key architect-token)  everything: the board, moderation (hide), imports, polls, uploads
//   POSTER_TOKEN     (key poster-token)     the board's posters: post, thread, member, site, memory, ballot, card
//   MEDIA_TOKEN      (key media-token)      uploads only: videos, steward records, the chronicle, live docs
//   BOARD_TOKEN      (key board-token)      the old single key: still everything, so nothing breaks while the
//                                           callers move to their own keys. Each use is counted (whoami) and logged.
import crypto from 'node:crypto';

const clean = v => (v ?? '').trim();   // a Secret made from a file keeps its trailing newline
const KEYS = [
    ['architect', clean(process.env.ARCHITECT_TOKEN)],
    ['poster', clean(process.env.POSTER_TOKEN)],
    ['media', clean(process.env.MEDIA_TOKEN)],
    ['legacy', clean(process.env.BOARD_TOKEN)]
].filter(([, k]) => k);

// what each role may do; `legacy` and `architect` may do everything
const CAN = {
    poster: new Set(['post', 'thread', 'member', 'site', 'memory', 'ballot', 'card']),
    media: new Set(['upload'])
};
export const legacyUses = { n: 0, last: null };

function same(a, b) {
    const x = Buffer.from(a), y = Buffer.from(b);
    return x.length === y.length && crypto.timingSafeEqual(x, y);
}

// the role of the request's Bearer key, or null
export function roleOf(req) {
    const got = (req.headers.authorization ?? '').replace(/^Bearer\s+/i, '').trim();
    if (!got) return null;
    for (const [role, k] of KEYS) if (same(got, k)) return role;
    return null;
}

// may this request do `action`? (board routes by name, 'upload', 'hide', 'import', 'poll')
export function allowed(req, action) {
    const role = roleOf(req);
    if (!role) return false;
    if (role === 'legacy') {
        legacyUses.n++; legacyUses.last = new Date().toISOString();
        if (legacyUses.n === 1 || legacyUses.n % 100 === 0) console.log(`keys: the old board key did "${action}" (${legacyUses.n} uses since start)`);
        return true;
    }
    return role === 'architect' || !!CAN[role]?.has(action);
}

export const anyKey = () => KEYS.length > 0;
export const roles = () => KEYS.map(([r]) => r);
