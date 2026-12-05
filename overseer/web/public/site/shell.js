// The army's site shell: the nav banner, the theme toggle, the house table and small helpers, shared by every page.
// Load it in <head> (not deferred), so the forced theme applies before the first paint; the banner fills
// <header id="shell"></header> once the DOM is ready. A page puts live status in #shell-status (RS.status(html)).
(function () {
    const THEME_KEY = 'rsarmy-theme';
    const store = {
        get(k) { try { return localStorage.getItem(k); } catch { return null; } },
        set(k, v) { try { v == null ? localStorage.removeItem(k) : localStorage.setItem(k, v); } catch { /* private window */ } }
    };
    const forced = store.get(THEME_KEY);
    if (forced === 'light' || forced === 'dark') document.documentElement.dataset.theme = forced;

    // installable on a phone or a Mac (public/manifest.webmanifest); the service worker (public/sw.js) keeps the shell
    // and the last pages for offline, and never touches the game panes, the world's JSON or the APIs
    for (const [rel, href, extra] of [['manifest', '/manifest.webmanifest'], ['apple-touch-icon', '/site/icon-180.png'], ['icon', '/site/icon-192.png', 'image/png']]) {
        const l = document.createElement('link');
        l.rel = rel; l.href = href; if (extra) l.type = extra;
        document.head.appendChild(l);
    }
    for (const [name, content] of [['theme-color', '#17202a'], ['apple-mobile-web-app-capable', 'yes'], ['mobile-web-app-capable', 'yes'], ['apple-mobile-web-app-status-bar-style', 'black-translucent']]) {
        const m = document.createElement('meta');
        m.name = name; m.content = content;
        document.head.appendChild(m);
    }
    if ('serviceWorker' in navigator && location.protocol !== 'file:') {
        addEventListener('load', () => navigator.serviceWorker.register('/sw.js').catch(() => { /* http on a LAN name: fine without it */ }));
    }
    // a touch screen: pages show tap hints instead of key hints (html.touch)
    if (matchMedia('(hover: none) and (pointer: coarse)').matches) document.documentElement.classList.add('touch');

    // the five houses (Faction CRs in infra/k8s/army/factions.yaml); `key` is the board's short faction key
    const HOUSES = [
        // shape: each house's mark beside its cape colour, so identity never rests on colour alone (purple and blue are
        // ~2 ΔE apart for a deutan reader): the same shapes as the map's dots (webclient MapView botMark)
        { id: 'ninth-altar', key: 'ninth', short: 'Altar', name: 'The Ninth Altar', cape: 'purple', shape: 'diamond', mapShape: 2 },
        { id: 'falador-charter', key: 'charter', short: 'Charter', name: 'The Falador Charter', cape: 'blue', shape: 'square', mapShape: 1 },
        { id: 'greenwardens', key: 'green', short: 'Wardens', name: 'The Greenwardens', cape: 'green', shape: 'triangle', mapShape: 3 },
        { id: 'iron-oath', key: 'oath', short: 'Oath', name: 'The Iron Oath', cape: 'red', shape: 'plus', mapShape: 4 },
        { id: 'unbanked', key: 'unbanked', short: 'Unbanked', name: 'The Unbanked', cape: 'black', shape: 'circle', mapShape: 0 }
    ];
    const SHAPES = {
        diamond: '<path d="M6 0.6 11.4 6 6 11.4 0.6 6Z"/>',
        square: '<rect x="1.2" y="1.2" width="9.6" height="9.6" rx="1"/>',
        triangle: '<path d="M6 0.8 11.4 10.8H0.6Z"/>',
        plus: '<path d="M4.2 0.8h3.6v3.4h3.4v3.6H7.8v3.4H4.2V7.8H0.8V4.2h3.4Z"/>',
        circle: '<circle cx="6" cy="6" r="5.2"/>',
        star: '<path d="M6 0.4 7.6 4.3 11.7 4.5 8.5 7.1 9.6 11.2 6 8.9 2.4 11.2 3.5 7.1 0.3 4.5 4.4 4.3Z"/>'
    };
    // a house's mark: its shape in its cape colour, outlined so black and pale capes read on either theme
    function mark(k, title = true) {
        const h = HOUSES.find(x => x.id === k || x.key === k);
        const key = h?.key ?? (k === 'architect' ? 'architect' : 'chronicle');
        const shape = h?.shape ?? (k === 'architect' ? 'star' : 'circle');
        const label = title && h ? `role="img" aria-label="${h.name}"><title>${h.name}</title>` : 'aria-hidden="true">';
        return `<svg class="mark" viewBox="0 0 12 12" ${label}<g fill="var(--h-${key})" stroke="var(--mark-ring)" stroke-width="1">${SHAPES[shape]}</g></svg>`;
    }
    const house = k => HOUSES.find(h => h.id === k || h.key === k) ?? null;

    const NAV = [
        ['home', '/', 'Now'],
        ['spectate', '/spectate', 'Spectate'],
        ['map', '/spectate?view=map', 'Map'],
        ['board', '/board', 'Muster Board'],
        ['houses', '/houses', 'Houses'],
        ['works', '/works', 'Works'],
        ['season', '/season', 'Season'],
        ['hiscores', '/hiscores', 'Hiscores'],
        ['bots', '/bots', 'Bots'],
        ['incidents', '/incidents', 'Incidents'],
        ['scenes', '/scenes', 'Scenes'],
        ['stewards', '/stewards', 'Stewards'],
        ['chronicle', '/chronicle', 'Chronicle']
    ];
    function current() {
        const p = location.pathname.replace(/\/$/, '') || '/';
        if (p === '/' || p === '/home.html') return 'home';
        if (p === '/spectate' || p === '/index.html') return new URLSearchParams(location.search).get('view') === 'map' ? 'map' : 'spectate';
        if (p.startsWith('/board')) return 'board';
        if (p.startsWith('/bots/')) return 'bots';
        if (p.startsWith('/works/')) return 'works';
        if (p.startsWith('/houses/')) return 'houses';
        if (p === '/architect') return 'works';
        return p.slice(1).replace(/\.html$/, '');
    }

    const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
    const kfmt = n => n == null || isNaN(n) ? '–' : Math.abs(n) >= 1e6 ? (n / 1e6).toFixed(Math.abs(n) >= 1e7 ? 0 : 1) + 'M' : Math.abs(n) >= 1e3 ? (n / 1e3).toFixed(Math.abs(n) >= 1e4 ? 0 : 1) + 'k' : String(Math.round(n));
    const age = s => s == null ? '–' : s < 60 ? `${s}s` : s < 3600 ? `${Math.floor(s / 60)}m${String(s % 60).padStart(2, '0')}s` : s < 172800 ? `${Math.floor(s / 3600)}h${String(Math.floor(s / 60) % 60).padStart(2, '0')}m` : `${Math.floor(s / 86400)}d`;
    const ago = iso => { const t = Date.parse(iso); return isNaN(t) ? '–' : age(Math.max(0, Math.round((Date.now() - t) / 1000))) + ' ago'; };
    const getJSON = async url => { const r = await fetch(url, { cache: 'no-store' }); if (!r.ok) throw new Error(`${url}: ${r.status}`); return r.json(); };

    function crest(canvas) {
        const css = n => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
        const g = canvas.getContext('2d');
        g.clearRect(0, 0, 11, 11);
        g.fillStyle = '#c99a1d'; g.fillRect(0, 0, 11, 1); g.fillRect(5, 0, 1, 11);
        // the banner's colours are fixed (the nav is dark in both themes), so black reads as black here
        ['#6b3fa0', '#2759b0', '#2d7a34', '#b0291f', '#1b1b1b'].forEach((c, i) => { g.fillStyle = c; g.fillRect(1 + i * 2, 1, 2, 7); });
        g.fillStyle = css('--nav-ink') || '#fff'; g.fillRect(1, 8, 10, 1); g.fillRect(3, 9, 6, 1); g.fillRect(5, 10, 2, 1);
    }

    function themeLabel() {
        const t = store.get(THEME_KEY);
        return t === 'light' ? '☀ light' : t === 'dark' ? '☾ dark' : '◐ auto';
    }
    function cycleTheme() {
        const t = store.get(THEME_KEY);
        const next = t === null ? 'light' : t === 'light' ? 'dark' : null;
        store.set(THEME_KEY, next);
        if (next) document.documentElement.dataset.theme = next; else delete document.documentElement.dataset.theme;
        const b = document.querySelector('.shell .theme');
        if (b) b.textContent = themeLabel();
        dispatchEvent(new CustomEvent('rsarmy-theme'));
    }

    function mount() {
        const h = document.getElementById('shell');
        if (!h || h.dataset.mounted) return;
        h.dataset.mounted = '1';
        h.className = 'shell';
        const on = current();
        h.innerHTML = `<a class="brand" href="/" title="the rsarmy site"><canvas width="11" height="11" aria-hidden="true"></canvas><b>THE MUSTER</b></a>
            <div class="navwrap"><nav aria-label="site">${NAV.map(([k, href, label]) => `<a href="${href}" data-nav="${k}"${k === on ? ' class="on" aria-current="page"' : ''}>${label}</a>`).join('')}</nav></div>
            <div class="tools"><span id="shell-status" class="num"></span><button class="search" type="button" title="search the site (Ctrl K)">⌕ <span>search</span></button><a class="admin${on === 'admin' ? ' on' : ''}" href="/admin" title="the site's health, keys and logs">admin</a><button class="theme" type="button" title="theme: auto (the OS) → light → dark">${themeLabel()}</button></div>`;
        crest(h.querySelector('canvas'));
        h.querySelector('.theme').addEventListener('click', cycleTheme);
        h.querySelector('.search').addEventListener('click', openSearch);
        const strip = document.createElement('div');
        strip.className = 'housestrip';
        strip.setAttribute('aria-hidden', 'true');
        strip.innerHTML = HOUSES.map(x => `<i style="background:var(--h-${x.key})"></i>`).join('');
        h.after(strip);
        // keep the active tab in view on a phone
        h.querySelector('nav a.on')?.scrollIntoView({ block: 'nearest', inline: 'center' });
        // when the tabs overflow, fade the side that has more (and show its arrow): the cue that it scrolls
        const nav = h.querySelector('nav');
        const cue = () => {
            nav.classList.toggle('more-l', nav.scrollLeft > 2);
            nav.classList.toggle('more-r', nav.scrollLeft + nav.clientWidth < nav.scrollWidth - 2);
            nav.parentElement.classList.toggle('more-r', nav.classList.contains('more-r'));
        };
        nav.addEventListener('scroll', cue, { passive: true });
        addEventListener('resize', cue);
        cue();
    }
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount); else mount();

    // ---- site search (Ctrl/Cmd K, or the banner's button): pages, bots, houses, Works, toll items and board threads,
    // indexed on first open from the APIs the pages already use ----
    let index = null, sel = 0, hits = [];
    const PAGES_EXTRA = [['/architect', "The Architect's desk", 'deliveries gifts tally trade flow'], ['/admin', 'Site admin', 'health keys logs feeds'],
        ['/stewards', 'The Stewards', 'orders plans asks'], ['/season', 'Season 1', 'score volume supply']];
    async function buildIndex() {
        const out = NAV.filter(n => n[0] !== 'home').map(([, href, label]) => ({ kind: 'page', label, href, words: label }))
            .concat(PAGES_EXTRA.map(([href, label, words]) => ({ kind: 'page', label, href, words: `${label} ${words}` })));
        for (const x of HOUSES) out.push({ kind: 'house', label: x.name, href: `/houses/${x.id}`, words: `${x.name} ${x.short} ${x.cape}`, mark: x.key });
        const [b, w, bd] = await Promise.all([getJSON('/api/bots').catch(() => null), getJSON('/api/works').catch(() => null), getJSON('/board/api/state').catch(() => null)]);
        for (const x of b?.bots ?? []) out.push({ kind: 'bot', label: x.name, href: `/bots/${encodeURIComponent(x.name)}`, words: `${x.name} ${x.job ?? ''} ${x.site ?? ''}`, sub: [x.job, house(x.faction)?.short].filter(Boolean).join(' · '), mark: x.faction });
        const items = new Map();
        for (const x of w?.works ?? []) {
            out.push({ kind: 'work', label: x.spec.title ?? x.id, href: `/works/${x.id}`, words: `${x.spec.title} ${x.id}`, mark: x.spec.owner });
            for (const a of x.spec.aspects ?? []) if (a.qty) items.set(a.item, [...(items.get(a.item) ?? []), x.spec.title.replace(/ \(.*\)$/, '')]);
        }
        for (const [it, ws] of items) { const l = it.replace(/_/g, ' ').replace(/(?<=\w)rune$/, ' rune'); out.push({ kind: 'item', label: l, href: `/spectate?carry=${it}`, words: `${l} ${it}`, sub: `who carries it · asked by ${[...new Set(ws)].join(', ')}` }); }
        for (const t of bd?.threads ?? []) if (!t.hidden) out.push({ kind: 'thread', label: t.title, href: `/board#t-${t.id}`, words: `${t.title} ${(t.posts ?? []).map(p => p.author).join(' ')}`, sub: `${(t.posts ?? []).length} posts` });
        return out;
    }
    function search(q) {
        q = q.trim().toLowerCase();
        if (!q || !index) return [];
        const terms = q.split(/\s+/);
        const scored = [];
        for (const e of index) {
            const w = e.words.toLowerCase(), l = e.label.toLowerCase();
            if (!terms.every(t => w.includes(t))) continue;
            scored.push([(l.startsWith(q) ? 0 : l.includes(q) ? 1 : 2) + { page: 0, house: 0, work: .1, bot: .2, item: .3, thread: .4 }[e.kind], e]);
        }
        return scored.sort((a, b) => a[0] - b[0] || a[1].label.localeCompare(b[1].label)).slice(0, 30).map(x => x[1]);
    }
    function paint() {
        const list = document.getElementById('rs-search-list');
        const q = document.getElementById('rs-search-q').value;
        hits = search(q);
        sel = Math.min(sel, Math.max(0, hits.length - 1));
        list.innerHTML = !index ? '<li class="faint">indexing…</li>' : !q.trim() ? '<li class="faint">bots, houses, Works, toll items, board threads, pages</li>'
            : hits.length ? hits.map((e, i) => `<li${i === sel ? ' class="on"' : ''}><a href="${esc(e.href)}"><span class="k">${e.kind}</span>${e.mark ? mark(e.mark, false) + ' ' : ''}${esc(e.label)}${e.sub ? ` <span class="faint">${esc(e.sub)}</span>` : ''}</a></li>`).join('')
            : '<li class="faint">nothing matches</li>';
        list.querySelector('li.on')?.scrollIntoView({ block: 'nearest' });
    }
    async function openSearch() {
        let d = document.getElementById('rs-search');
        if (!d) {
            d = document.createElement('div');
            d.id = 'rs-search';
            d.innerHTML = '<div class="box" role="dialog" aria-label="search the site"><input id="rs-search-q" type="search" placeholder="search bots, houses, Works, items, threads…" autocomplete="off" spellcheck="false"><ul id="rs-search-list"></ul></div>';
            document.body.appendChild(d);
            d.addEventListener('click', e => { if (e.target === d) closeSearch(); });
            const q = d.querySelector('input');
            q.addEventListener('input', () => { sel = 0; paint(); });
            q.addEventListener('keydown', e => {
                if (e.key === 'ArrowDown') { e.preventDefault(); sel = Math.min(hits.length - 1, sel + 1); paint(); }
                else if (e.key === 'ArrowUp') { e.preventDefault(); sel = Math.max(0, sel - 1); paint(); }
                else if (e.key === 'Enter' && hits[sel]) { location.href = hits[sel].href; closeSearch(); }
                else if (e.key === 'Escape') closeSearch();
            });
        }
        d.hidden = false;
        d.querySelector('input').focus();
        paint();
        if (!index) { index = await buildIndex(); paint(); }
    }
    function closeSearch() { const d = document.getElementById('rs-search'); if (d) d.hidden = true; }
    addEventListener('keydown', e => {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); openSearch(); }
    });

    // a sparkline: one series over time, a 2px line and a soft area, with a crosshair tooltip on hover/touch.
    // pts: [[t ms, value]], opts: {color, fmt(v) -> text, label, h}. Identity is the card's title, never the colour.
    function spark(pts, opts = {}) {
        const v = (pts ?? []).filter(p => p[1] != null && !isNaN(p[1]));
        const h = opts.h ?? 34;
        if (v.length < 2) return `<div class="spark-empty faint">${esc(opts.empty ?? 'history builds up every 5 minutes')}</div>`;
        const t0 = v[0][0], t1 = v.at(-1)[0], lo = Math.min(0, ...v.map(p => p[1])), hi = opts.max ?? Math.max(...v.map(p => p[1]), lo + 1e-9);
        const X = t => ((t - t0) / Math.max(1, t1 - t0)) * 100, Y = y => 2 + (1 - (y - lo) / (hi - lo)) * (h - 4);
        const line = v.map(p => `${X(p[0]).toFixed(2)},${Y(p[1]).toFixed(2)}`).join(' ');
        const col = opts.color ?? 'var(--accent)';
        return `<svg class="spark" viewBox="0 0 100 ${h}" preserveAspectRatio="none" style="height:${h}px" role="img" aria-label="${esc(opts.label ?? 'trend')}: ${esc((opts.fmt ?? String)(v.at(-1)[1]))} now"
            data-s="${esc(JSON.stringify(v.map(p => [p[0], +(+p[1]).toFixed(2)])))}" data-unit="${esc(opts.unit ?? '')}">
            <polygon points="0,${h} ${line} 100,${h}" fill="${col}" opacity=".12"/>
            <polyline points="${line}" fill="none" stroke="${col}" stroke-width="2" vector-effect="non-scaling-stroke" stroke-linejoin="round" stroke-linecap="round"/>
            <line class="x" x1="0" x2="0" y1="0" y2="${h}" stroke="var(--muted)" stroke-width="1" vector-effect="non-scaling-stroke" visibility="hidden"/></svg>`;
    }
    const TIP = new Intl.DateTimeFormat(undefined, { weekday: 'short', hour: 'numeric', minute: '2-digit' });
    function sparkHover(e) {
        const svg = e.target.closest?.('svg.spark');
        let tip = document.getElementById('rs-tip');
        if (!svg) { if (tip) tip.hidden = true; document.querySelectorAll('svg.spark line.x').forEach(l => l.setAttribute('visibility', 'hidden')); return; }
        const pts = JSON.parse(svg.dataset.s), r = svg.getBoundingClientRect();
        const x = ((e.touches?.[0]?.clientX ?? e.clientX) - r.left) / r.width;
        const t = pts[0][0] + x * (pts.at(-1)[0] - pts[0][0]);
        const p = pts.reduce((a, b) => Math.abs(b[0] - t) < Math.abs(a[0] - t) ? b : a);
        const lx = ((p[0] - pts[0][0]) / Math.max(1, pts.at(-1)[0] - pts[0][0])) * 100;
        const l = svg.querySelector('line.x'); l.setAttribute('x1', lx); l.setAttribute('x2', lx); l.setAttribute('visibility', 'visible');
        if (!tip) { tip = document.createElement('div'); tip.id = 'rs-tip'; document.body.appendChild(tip); }
        tip.hidden = false;
        tip.textContent = `${TIP.format(new Date(p[0]))} · ${kfmt(p[1])}${svg.dataset.unit}`;
        const tx = Math.min(innerWidth - tip.offsetWidth - 8, Math.max(8, r.left + (lx / 100) * r.width - tip.offsetWidth / 2));
        tip.style.left = `${tx}px`; tip.style.top = `${r.top + scrollY - tip.offsetHeight - 6}px`;
    }
    addEventListener('mousemove', sparkHover, { passive: true });
    addEventListener('touchstart', sparkHover, { passive: true });

    // the online players, {players: [...]}, as deltas from /api/players (players.mjs): the full list once per page, then
    // only what changed
    let pv = 0; const pmap = new Map();
    async function players() {
        const j = await getJSON(`/api/players?since=${pv}`);
        if (j.full) { pmap.clear(); for (const p of j.full) pmap.set(p.name, p); }
        else { for (const p of j.changed) pmap.set(p.name, p); for (const n of j.gone) pmap.delete(n); }
        pv = j.v;
        return { tick: j.tick, players: [...pmap.values()] };
    }

    window.RS = {
        spark, mark, players,
        // a house's mark as a text glyph, for SVG text and plain strings
        glyph: k => ({ diamond: '◆', square: '■', triangle: '▲', plus: '✚', circle: '●' })[house(k)?.shape] ?? (k === 'architect' ? '★' : '●'),
        HOUSES, house, esc, kfmt, age, ago, getJSON, store,
        // a bot's profile page (public/bot.html)
        botHref: name => `/bots/${encodeURIComponent(name)}`,
        hc: k => `var(--h-${house(k)?.key ?? 'chronicle'})`,
        status(html) { mount(); const s = document.getElementById('shell-status'); if (s) s.innerHTML = html; },
        setNav(k) { document.querySelectorAll('.shell nav a').forEach(a => { const m = a.dataset.nav === k; a.classList.toggle('on', m); m ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current'); }); }
    };
})();
