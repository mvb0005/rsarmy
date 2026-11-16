//! rsarmy-tui: status + showcase pane meant to sit next to the primary Claude session.
//!
//!   rsarmy-tui                 run interactively
//!   rsarmy-tui --dump [WxH]    render one frame (after ~3s of probing) to stdout, plain text

mod combat;
mod md;
mod probes;
mod rcarmy;
mod reload;
mod showcase;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Wrap};
use ratatui::{Frame, Terminal};

use probes::{fmt_age, is_ok_status, truncate, Shared, State};
use showcase::Showcase;

struct App {
    shared: Shared,
    show: Showcase,
    sel: usize,
    scroll: u16,
    follow: bool,
    zoom: bool,
    started: Instant,
    flash: Option<(Instant, String)>,
    rc: rcarmy::RcView,
    rc_mode: bool,
    combat: combat::CombatView,
    combat_mode: bool,
    reloader: reload::Reloader,
    reload_msg: Option<String>,
}

fn find_root() -> PathBuf {
    if let Ok(r) = std::env::var("RSARMY_ROOT") {
        return PathBuf::from(r);
    }
    if let Ok(mut d) = std::env::current_dir() {
        loop {
            if d.join("pins.lock").exists() && d.join("overseer").exists() {
                return d;
            }
            if !d.pop() {
                break;
            }
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap_or_else(|_| PathBuf::from("."))
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let root = find_root();
    let shared: Shared = Arc::new(Mutex::new(State::default()));
    probes::start(root.clone(), shared.clone());
    let mut app = App {
        shared,
        show: Showcase::new(&root),
        sel: 0,
        scroll: 0,
        follow: true,
        zoom: false,
        started: Instant::now(),
        flash: None,
        rc: rcarmy::RcView::new(&root),
        rc_mode: args.iter().any(|a| a == "--rc"),
        combat: combat::CombatView::new(&root),
        combat_mode: args.iter().any(|a| a == "--combat"),
        reloader: reload::Reloader::new(&root),
        reload_msg: None,
    };
    app.tick_showcase();
    if let Some(n) = app.show.cards.len().checked_sub(1) {
        app.sel = n;
    }
    // state handed over by a hot reload
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    if let Some(slug) = arg("--card") {
        if let Some(i) = app.show.cards.iter().position(|c| c.slug == slug) { app.sel = i; }
    }
    if let Some(n) = arg("--rc-sel").and_then(|s| s.parse().ok()) { app.rc.sel = n; }
    if let Some(n) = arg("--scroll").and_then(|s| s.parse().ok()) { app.scroll = n; }
    if args.iter().any(|a| a == "--no-follow") { app.follow = false; }
    if args.iter().any(|a| a == "--zoom") { app.zoom = true; }

    if let Some(i) = args.iter().position(|a| a == "--dump") {
        let (w, h) = args
            .get(i + 1)
            .and_then(|s| s.split_once('x'))
            .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
            .unwrap_or((100u16, 40u16));
        // give probes time; minikube profile list can take a few seconds
        let wait = std::env::var("RSARMY_TUI_DUMP_WAIT").ok().and_then(|s| s.parse().ok()).unwrap_or(6u64);
        std::thread::sleep(Duration::from_secs(wait));
        app.tick_showcase();
        app.rc.refresh();
        app.combat.refresh();
        let mut term = Terminal::new(TestBackend::new(w, h)).expect("test backend");
        term.draw(|f| draw(f, &mut app)).expect("draw");
        let buf = term.backend().buffer().clone();
        for y in 0..h {
            let mut s = String::new();
            for x in 0..w {
                s.push_str(buf[(x, y)].symbol());
            }
            println!("{}", s.trim_end());
        }
        return Ok(());
    }

    let mut term = ratatui::init(); // installs a panic hook that restores the terminal
    let res = run(&mut term, &mut app);
    ratatui::restore();
    res
}

fn run(term: &mut ratatui::DefaultTerminal, app: &mut App) -> std::io::Result<()> {
    let mut last_draw = Instant::now() - Duration::from_secs(10);
    let mut last_scan = Instant::now();
    let mut dirty = true;
    loop {
        if let Some(exe) = app.reloader.poll() {
            let mut a: Vec<String> = Vec::new();
            if app.rc_mode { a.push("--rc".into()); }
            if app.combat_mode { a.push("--combat".into()); }
            if let Some(c) = app.show.cards.get(app.sel) { a.extend(["--card".into(), c.slug.clone()]); }
            a.extend(["--rc-sel".into(), app.rc.sel.to_string(), "--scroll".into(), app.scroll.to_string()]);
            if !app.follow { a.push("--no-follow".into()); }
            if app.zoom { a.push("--zoom".into()); }
            let err = reload::exec(&exe, &a); // only returns on failure
            app.flash = Some((Instant::now(), format!("hot reload failed: {err}")));
        }
        let msg = app.reloader.status.lock().unwrap().clone();
        if msg != app.reload_msg {
            if let Some(m) = &msg { app.flash = Some((Instant::now(), m.clone())); }
            app.reload_msg = msg;
            dirty = true;
        }
        if last_scan.elapsed() >= Duration::from_millis(500) {
            dirty |= app.tick_showcase();
            dirty |= app.rc.refresh();
            dirty |= app.combat.refresh();
            last_scan = Instant::now();
        }
        if dirty || last_draw.elapsed() >= Duration::from_secs(1) {
            term.draw(|f| draw(f, app))?;
            last_draw = Instant::now();
            dirty = false;
        }
        if event::poll(Duration::from_millis(200))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => {
                    dirty = true;
                    let n = app.show.cards.len();
                    if app.combat_mode {
                        match k.code {
                            KeyCode::Char('c') if !k.modifiers.contains(KeyModifiers::CONTROL) => { app.combat_mode = false; continue; }
                            KeyCode::Char(c @ ('j' | 'k' | 'm')) => { app.combat.key(c); continue; }
                            KeyCode::Down => { app.combat.key('j'); continue; }
                            KeyCode::Up => { app.combat.key('k'); continue; }
                            _ => {}
                        }
                    }
                    if app.rc_mode {
                        match k.code {
                            KeyCode::Char('r') => { app.rc_mode = false; continue; }
                            KeyCode::Char(c @ ('j' | 'k' | 'p' | '+' | '-' | '=')) => { app.rc.key(if c == '=' { '+' } else { c }); continue; }
                            KeyCode::Down => { app.rc.key('j'); continue; }
                            KeyCode::Up => { app.rc.key('k'); continue; }
                            _ => {}
                        }
                    }
                    match k.code {
                        KeyCode::Char('r') => { app.rc_mode = true; app.combat_mode = false; }
                        KeyCode::Char('c') if !k.modifiers.contains(KeyModifiers::CONTROL) => { app.combat_mode = true; app.rc_mode = false; }
                        KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
                        KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab if n > 0 => {
                            app.sel = (app.sel + n - 1) % n;
                            app.scroll = 0;
                            app.follow = false;
                        }
                        KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab if n > 0 => {
                            app.sel = (app.sel + 1) % n;
                            app.scroll = 0;
                            app.follow = false;
                        }
                        KeyCode::Down | KeyCode::Char('j') => app.scroll = app.scroll.saturating_add(1),
                        KeyCode::Up | KeyCode::Char('k') => app.scroll = app.scroll.saturating_sub(1),
                        KeyCode::PageDown | KeyCode::Char(' ') => app.scroll = app.scroll.saturating_add(10),
                        KeyCode::PageUp => app.scroll = app.scroll.saturating_sub(10),
                        KeyCode::Home | KeyCode::Char('g') => app.scroll = 0,
                        KeyCode::Char('f') => {
                            app.follow = !app.follow;
                            if app.follow && n > 0 {
                                app.sel = n - 1;
                                app.scroll = 0;
                            }
                        }
                        KeyCode::Char('z') => app.zoom = !app.zoom,
                        _ => {}
                    }
                }
                Event::Resize(..) => dirty = true,
                _ => {}
            }
        }
    }
}

impl App {
    /// Returns true if something visible changed.
    fn tick_showcase(&mut self) -> bool {
        let before = (self.show.cards.len(), self.show.ticks.len(), self.show.cards.last().map(|c| c.mtime));
        let cur_slug = self.show.cards.get(self.sel).map(|c| c.slug.clone());
        let (newest, focus) = self.show.refresh();
        // keep selection pinned to the same card when the list reorders
        if let Some(s) = cur_slug {
            if let Some(i) = self.show.cards.iter().position(|c| c.slug == s) {
                self.sel = i;
            }
        }
        if let Some(slug) = newest {
            if self.follow {
                if let Some(i) = self.show.cards.iter().position(|c| c.slug == slug) {
                    if i != self.sel {
                        self.scroll = 0;
                    }
                    self.sel = i;
                }
            }
            self.flash = Some((Instant::now(), format!("updated: {slug}")));
        }
        if let Some(slug) = focus {
            if let Some(i) = self.show.cards.iter().position(|c| c.slug == slug) {
                self.sel = i;
                self.scroll = 0;
            }
        }
        if self.sel >= self.show.cards.len() {
            self.sel = self.show.cards.len().saturating_sub(1);
        }
        before != (self.show.cards.len(), self.show.ticks.len(), self.show.cards.last().map(|c| c.mtime))
    }
}

// ---------- drawing ----------

fn dot(ok: Option<bool>) -> Span<'static> {
    match ok {
        Some(true) => Span::styled("●", Style::default().fg(Color::Green)),
        Some(false) => Span::styled("○", Style::default().fg(Color::DarkGray)),
        None => Span::styled("◌", Style::default().fg(Color::DarkGray)),
    }
}

fn dim(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::default().fg(Color::DarkGray))
}

fn bold(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::default().add_modifier(Modifier::BOLD))
}

fn panel(title: &str, accent: Color) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(Span::styled(format!(" {title} "), Style::default().fg(accent).add_modifier(Modifier::BOLD)))
}

fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(3), Constraint::Length(1)])
        .split(area);
    let army = app.rc.header();
    let st = app.shared.lock().unwrap();
    draw_header(f, rows[0], &st, army);
    let status_lines = status_lines(&st, rows[1].width.saturating_sub(2));
    drop(st);
    draw_footer(f, rows[2], app);

    let body = rows[1];
    if app.combat_mode {
        app.combat.draw(f, body);
        return;
    }
    if app.rc_mode {
        app.rc.draw(f, body);
        return;
    }
    let ticker_h = if app.show.ticks.is_empty() { 0 } else { (app.show.ticks.len() as u16).min(4) + 2 };
    if app.zoom {
        draw_showcase(f, body, app);
        return;
    }
    if body.width >= 140 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(64), Constraint::Min(40)])
            .split(body);
        let left = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(5), Constraint::Length(ticker_h.max(if app.show.ticks.is_empty() { 0 } else { 6 }))])
            .split(cols[0]);
        draw_status(f, left[0], status_lines);
        draw_ticker(f, left[1], app);
        draw_showcase(f, cols[1], app);
    } else {
        let iw = body.width.saturating_sub(2).max(1) as usize;
        let wrapped: usize = status_lines.iter().map(|l| l.width().max(1).div_ceil(iw)).sum();
        let sh = (wrapped as u16 + 2).min(body.height / 2).max(5);
        let parts = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(sh), Constraint::Min(5), Constraint::Length(ticker_h)])
            .split(body);
        draw_status(f, parts[0], status_lines);
        draw_showcase(f, parts[1], app);
        draw_ticker(f, parts[2], app);
    }
}

fn draw_header(f: &mut Frame, area: Rect, st: &State, army: Option<String>) {
    let (load, used, total) = probes::host_stats();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let clock = local_hms(now as i64);
    let mut spans = vec![
        Span::styled(" ⚔ rsarmy ", Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::raw(" "),
    ];
    let c = &st.cluster;
    if !c.checked {
        spans.push(dim("cluster ◌ checking…"));
    } else {
        match c.profile("rsarmy") {
            Some(p) => {
                spans.push(dot(Some(is_ok_status(&p.status))));
                spans.push(Span::raw(format!(" rsarmy {}", p.status)));
            }
            None => {
                spans.push(dot(Some(false)));
                spans.push(dim(" rsarmy not created"));
            }
        }
        spans.push(dim("  │ mtg "));
        match c.profile("minikube") {
            Some(p) => spans.push(dot(Some(is_ok_status(&p.status)))),
            None => spans.push(dim("?")),
        }
        spans.push(dim("  │ ctx "));
        if c.current_context == "rsarmy" {
            spans.push(Span::styled(
                " rsarmy! restore→minikube ",
                Style::default().fg(Color::White).bg(Color::Red).add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::raw(c.current_context.clone()));
        }
    }
    if let Some(a) = army {
        spans.push(dim("  │ "));
        spans.push(Span::styled(format!("⚡ {a}"), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)));
    }
    spans.push(dim(format!("  │ load {load} mem {used:.0}/{total:.0}G  {clock}")));
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn local_hms(epoch: i64) -> String {
    // local offset from `date +%z`, read once (no tz crate needed)
    static OFF: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let off = *OFF.get_or_init(|| {
        let o = std::process::Command::new("date").arg("+%z").output().ok();
        let z = o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        if z.len() == 5 {
            let sign = if z.starts_with('-') { -1 } else { 1 };
            let h: i64 = z[1..3].parse().unwrap_or(0);
            let m: i64 = z[3..5].parse().unwrap_or(0);
            sign * (h * 3600 + m * 60)
        } else {
            0
        }
    });
    let s = (epoch + off).rem_euclid(86400);
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

fn status_lines(st: &State, width: u16) -> Vec<Line<'static>> {
    let mut l: Vec<Line<'static>> = vec![];
    // ports
    let mut ports = vec![dim("ports ")];
    for p in &st.ports {
        ports.push(dot(p.open));
        ports.push(Span::raw(format!(" {}  ", p.label)));
    }
    l.push(Line::from(ports));

    // worlds (prometheus)
    for w in &st.worlds {
        let mut s = vec![bold(format!("{:<8}", truncate(&w.name, 8))), Span::raw(" ")];
        if !w.up {
            s.push(dot(Some(false)));
            s.push(dim(format!(" {} ({})", w.error.clone().unwrap_or_default(), short_url(&w.url))));
            l.push(Line::from(s));
            continue;
        }
        s.push(dot(Some(true)));
        if w.tick_metrics_on {
            let tick = w.tick_ms.map(|t| format!("{t:.1}ms")).unwrap_or_else(|| "…".into());
            let tcol = match w.tick_ms {
                Some(t) if t > 400.0 => Color::Red,
                Some(t) if t > 200.0 => Color::Yellow,
                _ => Color::Green,
            };
            s.push(Span::raw(format!(
                " players {}  npcs {}  tick ",
                w.players.map(|v| format!("{v:.0}")).unwrap_or("-".into()),
                w.npcs.map(|v| format!("{v:.0}")).unwrap_or("-".into())
            )));
            s.push(Span::styled(tick, Style::default().fg(tcol).add_modifier(Modifier::BOLD)));
            s.push(dim("/600"));
        } else {
            s.push(dim(" tick metrics off (NODE_PRODUCTION=false)"));
        }
        l.push(Line::from(s));
        let mut s2 = vec![Span::raw("         ")];
        s2.push(dim(format!(
            "lag {}  cpu {}  rss {}  heap {}",
            w.lag_ms.map(|v| format!("{v:.1}ms")).unwrap_or("-".into()),
            w.cpu_pct.map(|v| format!("{v:.0}%")).unwrap_or("-".into()),
            w.rss_mb.map(|v| format!("{v:.0}M")).unwrap_or("-".into()),
            w.heap_mb.map(|v| format!("{v:.0}M")).unwrap_or("-".into()),
        )));
        l.push(Line::from(s2));
        if !w.tick_hist.is_empty() {
            let v: Vec<f64> = w.tick_hist.iter().cloned().collect();
            let sw = (width as usize).saturating_sub(14).max(10);
            l.push(Line::from(vec![
                dim("         tick "),
                Span::styled(md::sparkline(&v, sw), Style::default().fg(Color::Green)),
            ]));
        }
        if !w.player_hist.is_empty() && w.player_hist.iter().any(|&p| p > 0.0) {
            let v: Vec<f64> = w.player_hist.iter().cloned().collect();
            let sw = (width as usize).saturating_sub(14).max(10);
            l.push(Line::from(vec![
                dim("         plyr "),
                Span::styled(md::sparkline(&v, sw), Style::default().fg(Color::Cyan)),
            ]));
        }
    }

    // pods
    let c = &st.cluster;
    if c.checked && c.profile("rsarmy").is_none() {
        l.push(Line::from(dim("pods  cluster not created yet (minikube -p rsarmy)")));
    } else if c.checked && !c.rsarmy_up() {
        l.push(Line::from(dim("pods  cluster not running")));
    } else if let Some(e) = &st.pods.error {
        l.push(Line::from(vec![dim("pods  "), Span::styled(truncate(e, 60), Style::default().fg(Color::Red))]));
    } else if st.pods.checked && st.pods.pods.is_empty() && c.rsarmy_up() {
        l.push(Line::from(dim("pods  none in ns rsarmy")));
    } else {
        let nw = st.pods.pods.iter().map(|p| p.name.len()).max().unwrap_or(4).min(30);
        for p in st.pods.pods.iter().take(12) {
            let col = match p.phase.as_str() {
                "Running" => Color::Green,
                "Succeeded" => Color::DarkGray,
                "Pending" | "ContainerCreating" | "PodInitializing" | "Terminating" => Color::Yellow,
                _ => Color::Red,
            };
            let mut s = vec![
                dim("pod   "),
                Span::raw(format!("{:<nw$} ", truncate(&p.name, nw))),
                Span::styled(format!("{:<12}", truncate(&p.phase, 12)), Style::default().fg(col)),
                Span::raw(format!(" {:>3} ", p.ready)),
            ];
            if p.restarts > 0 {
                s.push(Span::styled(format!("↻{} ", p.restarts), Style::default().fg(Color::Yellow)));
            }
            s.push(dim(p.age.clone()));
            l.push(Line::from(s));
        }
        if st.pods.pods.len() > 12 {
            l.push(Line::from(dim(format!("      … {} more", st.pods.pods.len() - 12))));
        }
    }

    // repos
    let mut r = vec![dim("repos ")];
    for repo in &st.repos {
        if repo.missing {
            r.push(dim(format!("{} missing  ", repo.name)));
            continue;
        }
        let short = &repo.sha[..repo.sha.len().min(7)];
        let at_pin = repo.pin.as_deref().map(|p| p == repo.sha);
        let bcol = if repo.branch == "rsarmy" { Color::Magenta } else { Color::Gray };
        r.push(Span::raw(format!("{} ", repo.name)));
        r.push(Span::styled(repo.branch.clone(), Style::default().fg(bcol)));
        r.push(dim(format!("@{short}")));
        match at_pin {
            Some(true) => r.push(Span::styled("=pin", Style::default().fg(Color::Green))),
            Some(false) => r.push(Span::styled("≠pin", Style::default().fg(Color::Yellow))),
            None => {}
        }
        if repo.dirty > 0 {
            r.push(Span::styled(format!(" ±{}", repo.dirty), Style::default().fg(Color::Yellow)));
        }
        r.push(Span::raw("  "));
    }
    l.push(Line::from(r));
    l
}

fn short_url(u: &str) -> String {
    u.trim_start_matches("http://").to_string()
}

fn draw_status(f: &mut Frame, area: Rect, lines: Vec<Line<'static>>) {
    let p = Paragraph::new(lines).block(panel("server", Color::Yellow)).wrap(Wrap { trim: false });
    f.render_widget(p, area);
}

fn draw_showcase(f: &mut Frame, area: Rect, app: &mut App) {
    let n = app.show.cards.len();
    let inner_w = area.width.saturating_sub(4);
    let (title, mut lines) = if n == 0 {
        (
            "showcase".to_string(),
            md::render(
                "## nothing on display yet\n\nClaude posts cards here with `scripts/show`:\n\n```sh\nscripts/show card my-thing <<'EOF'\n# Look what I built\n- [new] a thing\nEOF\nscripts/show say \"world 10 is up\" ok\n```",
                inner_w,
            ),
        )
    } else {
        let c = &app.show.cards[app.sel.min(n - 1)];
        let age = c.mtime.elapsed().map(|d| fmt_age(d.as_secs() as i64)).unwrap_or_default();
        let follow = if app.follow { " · follow" } else { "" };
        (format!("showcase {}/{} · {} · {age} ago{follow}", app.sel + 1, n, c.title), md::render(&c.body, inner_w))
    };

    // card strip
    if n > 1 {
        let mut strip = vec![];
        for (i, c) in app.show.cards.iter().enumerate() {
            let st = if i == app.sel {
                Style::default().fg(Color::Black).bg(Color::Magenta).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            strip.push(Span::styled(format!(" {} ", truncate(&c.slug, 18)), st));
            strip.push(Span::raw(" "));
        }
        lines.insert(0, Line::from(strip));
        lines.insert(1, Line::from(""));
    }

    let max_scroll = (lines.len() as u16).saturating_sub(area.height.saturating_sub(2));
    app.scroll = app.scroll.min(max_scroll);
    let block = panel(&title, Color::Magenta).padding(ratatui::widgets::Padding::horizontal(1));
    f.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }).scroll((app.scroll, 0)), area);
}

fn draw_ticker(f: &mut Frame, area: Rect, app: &App) {
    if area.height < 3 {
        return;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let room = area.height.saturating_sub(2) as usize;
    let start = app.show.ticks.len().saturating_sub(room);
    let lines: Vec<Line> = app.show.ticks[start..]
        .iter()
        .rev()
        .map(|t| {
            let (sym, col) = match t.level.as_str() {
                "ok" => ("✔", Color::Green),
                "warn" => ("▲", Color::Yellow),
                "err" | "fail" | "error" => ("✖", Color::Red),
                "new" => ("★", Color::Magenta),
                _ => ("›", Color::Cyan),
            };
            let mut s = vec![
                Span::styled(format!("{sym} "), Style::default().fg(col)),
                dim(format!("{:>4} ", fmt_age(now - t.ts))),
            ];
            s.extend(md::inline(&t.msg, Style::default()));
            Line::from(s)
        })
        .collect();
    f.render_widget(Paragraph::new(lines).block(panel("claude", Color::Cyan)), area);
}

fn draw_footer(f: &mut Frame, area: Rect, app: &App) {
    let mut s = vec![dim(if app.combat_mode { " COMBAT  j/k select  m duel/guards  c back  q quit" } else if app.rc_mode { " RC ARMY  j/k select  p pause/resume  +/- runners  r back  q quit" } else { " ←/→ card  j/k scroll  f follow  z zoom  r RC army  c combat  q quit" })];
    if let Some((t, msg)) = &app.flash {
        if t.elapsed() < Duration::from_secs(4) {
            s.push(Span::raw("   "));
            s.push(Span::styled(format!(" {msg} "), Style::default().fg(Color::Black).bg(Color::Magenta)));
        }
    }
    let up = app.started.elapsed().as_secs() as i64;
    s.push(dim(format!("   up {}", fmt_age(up))));
    f.render_widget(Paragraph::new(Line::from(s)), area);
}
