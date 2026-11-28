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

    // the five houses (Faction CRs in infra/k8s/army/factions.yaml); `key` is the board's short faction key
    const HOUSES = [
        { id: 'ninth-altar', key: 'ninth', short: 'Altar', name: 'The Ninth Altar', cape: 'purple' },
        { id: 'falador-charter', key: 'charter', short: 'Charter', name: 'The Falador Charter', cape: 'blue' },
        { id: 'greenwardens', key: 'green', short: 'Wardens', name: 'The Greenwardens', cape: 'green' },
        { id: 'iron-oath', key: 'oath', short: 'Oath', name: 'The Iron Oath', cape: 'red' },
        { id: 'unbanked', key: 'unbanked', short: 'Unbanked', name: 'The Unbanked', cape: 'black' }
    ];
    const house = k => HOUSES.find(h => h.id === k || h.key === k) ?? null;

    const NAV = [
        ['spectate', '/', 'Spectate'],
        ['map', '/?view=map', 'Map'],
        ['board', '/board', 'Muster Board'],
        ['houses', '/houses', 'Houses'],
        ['works', '/works', 'Works'],
        ['bots', '/bots', 'Bots'],
        ['incidents', '/incidents', 'Incidents'],
        ['scenes', '/scenes', 'Scenes'],
        ['stewards', '/stewards', 'Stewards'],
        ['chronicle', '/chronicle', 'Chronicle']
    ];
    function current() {
        const p = location.pathname.replace(/\/$/, '') || '/';
        if (p === '/' || p === '/index.html') return new URLSearchParams(location.search).get('view') === 'map' ? 'map' : 'spectate';
        if (p.startsWith('/board')) return 'board';
        if (p.startsWith('/bots/')) return 'bots';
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
            <nav aria-label="site">${NAV.map(([k, href, label]) => `<a href="${href}" data-nav="${k}"${k === on ? ' class="on" aria-current="page"' : ''}>${label}</a>`).join('')}</nav>
            <div class="tools"><span id="shell-status" class="num"></span><button class="theme" type="button" title="theme: auto (the OS) → light → dark">${themeLabel()}</button></div>`;
        crest(h.querySelector('canvas'));
        h.querySelector('.theme').addEventListener('click', cycleTheme);
        const strip = document.createElement('div');
        strip.className = 'housestrip';
        strip.setAttribute('aria-hidden', 'true');
        strip.innerHTML = HOUSES.map(x => `<i style="background:var(--h-${x.key})"></i>`).join('');
        h.after(strip);
        // keep the active tab in view on a phone
        h.querySelector('nav a.on')?.scrollIntoView({ block: 'nearest', inline: 'center' });
    }
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount); else mount();

    window.RS = {
        HOUSES, house, esc, kfmt, age, ago, getJSON, store,
        // a bot's profile page (public/bot.html)
        botHref: name => `/bots/${encodeURIComponent(name)}`,
        hc: k => `var(--h-${house(k)?.key ?? 'chronicle'})`,
        status(html) { mount(); const s = document.getElementById('shell-status'); if (s) s.innerHTML = html; },
        setNav(k) { document.querySelectorAll('.shell nav a').forEach(a => { const m = a.dataset.nav === k; a.classList.toggle('on', m); m ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current'); }); }
    };
})();
