//! "RC Army" view: live dashboard for bots/…/rcarmy (the runecrafting army). Toggle with `r`.
//! Reads `.tui/rcarmy.json` (written every second by the swarm) and writes `.tui/rcarmy-control.json`
//! (polled by the swarm): `p` pauses/resumes the selected bot, `+`/`-` change the active runner count.
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Axis, Block, BorderType, Borders, Cell, Chart, Dataset, Gauge, GraphType, Paragraph, Row, Sparkline, Table, TableState, Wrap};
use ratatui::symbols;
use ratatui::Frame;
use serde_json::Value;

pub struct RcView {
    status: PathBuf,
    control: PathBuf,
    pub data: Option<Value>,
    last_read: Option<Instant>,
    pub sel: usize,
    pub flash: Option<(Instant, String)>,
}

/// RS2 xp table: xp needed for `level`.
fn xp_for_level(level: u32) -> u32 {
    let mut pts = 0.0f64;
    for l in 1..level { pts += (l as f64 + 300.0 * 2f64.powf(l as f64 / 7.0)).floor(); }
    (pts / 4.0).floor() as u32
}

fn fmt_n(n: f64) -> String {
    let n = n.round() as i64;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); } out.push(c); }
    if n < 0 { format!("-{out}") } else { out }
}

impl RcView {
    pub fn new(root: &Path) -> Self {
        RcView { status: root.join(".tui/rcarmy.json"), control: root.join(".tui/rcarmy-control.json"), data: None, last_read: None, sel: 0, flash: None }
    }

    /// Re-read the status file at most every 500 ms. Returns true if data changed.
    pub fn refresh(&mut self) -> bool {
        if self.last_read.is_some_and(|t| t.elapsed().as_millis() < 500) { return false; }
        self.last_read = Some(Instant::now());
        let new = std::fs::read_to_string(&self.status).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
        let changed = new.as_ref().map(|v| v["updated"].clone()) != self.data.as_ref().map(|v| v["updated"].clone());
        if new.is_some() { self.data = new; }
        changed
    }

    /// one-line summary for the TUI header (any view): crafter, level, live xp/h, runes
    pub fn header(&mut self) -> Option<String> {
        self.refresh();
        let d = self.data.as_ref()?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        if now.saturating_sub(d["updated"].as_u64().unwrap_or(0)) > 10 { return None; }
        let m = &d["main"];
        Some(format!("{} RC {} │ {} xp/h │ {} runes │ ⛏ {} xp/h", m["name"].as_str().unwrap_or("?"), m["level"], fmt_n(m["xph_5m"].as_f64().unwrap_or(0.0)), fmt_n(m["runes"].as_f64().unwrap_or(0.0)),
            fmt_n(d["mining"]["xph_10m"].as_f64().unwrap_or(0.0))))
    }

    fn bots(&self) -> Vec<Value> { self.data.as_ref().and_then(|d| d["bots"].as_array().cloned()).unwrap_or_default() }

    fn control(&self) -> Value {
        std::fs::read_to_string(&self.control).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| serde_json::json!({}))
    }
    fn write_control(&mut self, v: Value, msg: String) {
        let tmp = self.control.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(&v).unwrap()).is_ok() && std::fs::rename(&tmp, &self.control).is_ok() {
            self.flash = Some((Instant::now(), msg));
        }
    }

    pub fn key(&mut self, c: char) {
        let bots = self.bots();
        match c {
            'j' => if !bots.is_empty() { self.sel = (self.sel + 1) % bots.len(); },
            'k' => if !bots.is_empty() { self.sel = (self.sel + bots.len() - 1) % bots.len(); },
            'p' => {
                let Some(b) = bots.get(self.sel) else { return };
                let name = b["name"].as_str().unwrap_or("").to_string();
                let mut ctl = self.control();
                let mut paused: Vec<String> = ctl["paused"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let msg = if let Some(i) = paused.iter().position(|p| *p == name) { paused.remove(i); format!("resumed {name}") } else { paused.push(name.clone()); format!("paused {name}") };
                ctl["paused"] = serde_json::json!(paused);
                self.write_control(ctl, msg);
            }
            '+' | '-' => {
                let runners_total = bots.iter().filter(|b| b["job"] == "Runner").count() as i64;
                let mut ctl = self.control();
                let cur = ctl["runners"].as_i64().unwrap_or(runners_total);
                let n = (cur + if c == '+' { 1 } else { -1 }).clamp(0, runners_total.max(1));
                ctl["runners"] = serde_json::json!(n);
                self.write_control(ctl, format!("active runners → {n}"));
            }
            _ => {}
        }
    }

    pub fn draw(&mut self, f: &mut Frame, area: Rect) {
        let Some(d) = self.data.clone() else {
            let p = Paragraph::new(vec![Line::from("No RC army status yet."), Line::from(Span::styled(format!("waiting for {}", self.status.display()), Style::default().fg(Color::DarkGray))),
                Line::from(Span::styled("start it: bots/target/release/rcarmy --runners 6", Style::default().fg(Color::DarkGray)))])
                .block(panel("RC Army", Color::Magenta));
            f.render_widget(p, area);
            return;
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let stale = now.saturating_sub(d["updated"].as_u64().unwrap_or(0)) > 5;
        let rows = Layout::default().direction(Direction::Vertical)
            .constraints([Constraint::Length(16), Constraint::Min(6), Constraint::Length(9)]).split(area);
        // ---- top: main account
        let top = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Length(46), Constraint::Min(30)]).split(rows[0]);
        let m = &d["main"];
        let lvl = m["level"].as_u64().unwrap_or(1) as u32;
        let xp = m["xp"].as_u64().unwrap_or(0) as u32;
        let (lo, hi) = (xp_for_level(lvl), xp_for_level(lvl + 1));
        let frac = if hi > lo { ((xp.saturating_sub(lo)) as f64 / (hi - lo) as f64).clamp(0.0, 1.0) } else { 1.0 };
        let up = d["started"].as_u64().map(|s| now.saturating_sub(s)).unwrap_or(0);
        let label = |k: &str| Span::styled(format!("{k:>13} "), Style::default().fg(Color::DarkGray));
        let val = |s: String, c: Color| Span::styled(s, Style::default().fg(c).add_modifier(Modifier::BOLD));
        let main_lines = vec![
            Line::from(vec![label("crafter"), val(m["name"].as_str().unwrap_or("?").to_string(), Color::Magenta), Span::raw(format!("   RC lvl {lvl}"))]),
            Line::from(vec![label("xp / hour"), val(fmt_n(m["xph_5m"].as_f64().unwrap_or(0.0)), Color::Green), Span::styled(" live (5 min)", Style::default().fg(Color::DarkGray)),
                Span::raw(format!("  {} 10m  {} 60m", fmt_n(m["xph_10m"].as_f64().unwrap_or(0.0)), fmt_n(m["xph_60m"].as_f64().unwrap_or(0.0))))]),
            Line::from(vec![label("since start"), Span::raw(format!("{} xp/h, +{} xp", fmt_n(m["xph_total"].as_f64().unwrap_or(0.0)), fmt_n(m["xp_gained"].as_f64().unwrap_or(0.0))))]),
            Line::from(vec![label("air runes"), val(fmt_n(m["runes"].as_f64().unwrap_or(0.0)), Color::Cyan), Span::raw(format!("   crafts {}  ess {}", m["crafts"], m["ess_crafted"]))]),
            {
                // per-trade tick rating (rcarmy RATE): averages over the last 50 trades + the last few cycles
                let t = &m["trades"]; let a = &t["avg50"]; let ideal = t["ideal_cycle"].as_f64().unwrap_or(9.0);
                let cyc = a["cycle"].as_f64().unwrap_or(0.0);
                let c = if a["n"].as_u64().unwrap_or(0) == 0 { Color::DarkGray } else if cyc <= ideal + 0.5 { Color::Green } else if cyc <= ideal * 1.3 { Color::Yellow } else { Color::Red };
                let last: Vec<String> = t["last"].as_array().map(|v| v.iter().take(8).map(|x| x["cycle"].to_string()).collect()).unwrap_or_default();
                Line::from(vec![label("trade ticks"), val(format!("{cyc:.1}"), c),
                    Span::raw(format!(" cycle (ideal {ideal:.0}) · open {:.1} close {:.1} craft {:.1} · {:.0} ess", a["open"].as_f64().unwrap_or(0.0), a["close"].as_f64().unwrap_or(0.0), a["craft"].as_f64().unwrap_or(0.0), a["ess"].as_f64().unwrap_or(0.0))),
                    Span::styled(format!("  last {}", last.join(" ")), Style::default().fg(Color::DarkGray))])
            },
            Line::from(vec![label("total xp"), Span::raw(fmt_n(xp as f64)), Span::styled(format!("   up {}h{:02}m{}", up / 3600, (up / 60) % 60, if stale { "  STALE" } else { "" }), Style::default().fg(if stale { Color::Red } else { Color::DarkGray }))]),
        ];
        let left = Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(9), Constraint::Min(5)]).split(top[0]);
        let mp = Layout::default().direction(Direction::Vertical).constraints([Constraint::Min(5), Constraint::Length(1)]).split(inner(left[0]));
        f.render_widget(panel("Main account", Color::Magenta), left[0]);
        self.draw_mining(f, left[1], &d["mining"]);
        f.render_widget(Paragraph::new(main_lines), mp[0]);
        f.render_widget(Gauge::default().ratio(frac).gauge_style(Style::default().fg(Color::Magenta).bg(Color::Black))
            .label(format!("lvl {lvl} → {}: {}/{} xp", lvl + 1, fmt_n((xp.saturating_sub(lo)) as f64), fmt_n((hi - lo) as f64))), mp[1]);
        let spark: Vec<u64> = m["xp_per_min_30"].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as u64).collect()).unwrap_or_default();
        let peak = spark.iter().max().copied().unwrap_or(0);
        let right = Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(6), Constraint::Min(8)]).split(top[1]);
        f.render_widget(Sparkline::default().block(panel(&format!("xp / minute, last 30 min (peak {})", fmt_n(peak as f64)), Color::Green)).data(&spark).style(Style::default().fg(Color::Green)), right[0]);
        // essence flow: mined by the army vs crafted by the main account, per minute
        let flow = &d["ess_flow"];
        let series = |k: &str| -> Vec<(f64, f64)> { flow[k].as_array().map(|a| a.iter().enumerate().map(|(i, v)| (i as f64, v.as_f64().unwrap_or(0.0))).collect()).unwrap_or_default() };
        let (mined, used) = (series("mined"), series("used"));
        let ymax = mined.iter().chain(used.iter()).map(|p| p.1).fold(27.0, f64::max) * 1.1;
        let sum = |v: &[(f64, f64)], n: usize| -> f64 { v.iter().rev().take(n).map(|p| p.1).sum() };
        let title = format!("essence / min, 30 min · mined {} · used {} (last 10 min: {} vs {}/min)",
            fmt_n(flow["mined_total"].as_f64().unwrap_or(0.0)), fmt_n(flow["used_total"].as_f64().unwrap_or(0.0)),
            fmt_n(sum(&mined, 10) / 10.0), fmt_n(sum(&used, 10) / 10.0));
        let chart = Chart::new(vec![
            Dataset::default().name("mined").marker(symbols::Marker::Braille).graph_type(GraphType::Line).style(Style::default().fg(Color::Yellow)).data(&mined),
            Dataset::default().name("used").marker(symbols::Marker::Braille).graph_type(GraphType::Line).style(Style::default().fg(Color::Magenta)).data(&used),
        ])
            .block(panel(&title, Color::Yellow))
            .x_axis(Axis::default().bounds([0.0, 29.0]).labels(vec![Span::raw("-30m"), Span::raw("-15m"), Span::raw("now")]).style(Style::default().fg(Color::DarkGray)))
            .y_axis(Axis::default().bounds([0.0, ymax]).labels(vec![Span::raw("0"), Span::raw(fmt_n(ymax / 2.0)), Span::raw(fmt_n(ymax))]).style(Style::default().fg(Color::DarkGray)));
        f.render_widget(chart, right[1]);

        // ---- middle: bot table
        let bots = self.bots();
        if self.sel >= bots.len() { self.sel = bots.len().saturating_sub(1); }
        let header = Row::new(["", "name", "job", "quest", "region", "doing", "trips", "ess", "mine", "run%", "fails"].map(|h| Cell::from(h).style(Style::default().fg(Color::DarkGray).add_modifier(Modifier::BOLD))));
        let trows: Vec<Row> = bots.iter().map(|b| {
            let online = b["online"] == true;
            let paused = b["paused"] == true;
            let dot = if paused { Span::styled("‖", Style::default().fg(Color::Yellow)) } else if online { Span::styled("●", Style::default().fg(Color::Green)) } else { Span::styled("○", Style::default().fg(Color::DarkGray)) };
            let jobc = if b["job"] == "Crafter" { Color::Magenta } else { Color::Cyan };
            Row::new(vec![
                Cell::from(dot), Cell::from(b["name"].as_str().unwrap_or("").to_string()).style(Style::default().fg(jobc)),
                Cell::from(b["job"].as_str().unwrap_or("").to_string()), Cell::from(b["stage"].as_str().unwrap_or("").to_string()),
                Cell::from(b["region"].as_str().unwrap_or("").to_string()), Cell::from(b["state"].as_str().unwrap_or("").to_string()),
                Cell::from(b["trips"].to_string()), Cell::from(b["ess_delivered"].to_string()), Cell::from(b["mining"].to_string()),
                Cell::from(b["energy"].to_string()),
                Cell::from(b["fails"].to_string()).style(Style::default().fg(if b["fails"].as_u64().unwrap_or(0) > 0 { Color::Yellow } else { Color::DarkGray })),
            ])
        }).collect();
        let online = bots.iter().filter(|b| b["online"] == true).count();
        let delivered: u64 = bots.iter().map(|b| b["ess_delivered"].as_u64().unwrap_or(0)).sum();
        let t = Table::new(trows, [Constraint::Length(1), Constraint::Length(10), Constraint::Length(8), Constraint::Length(11), Constraint::Length(15), Constraint::Min(18),
            Constraint::Length(5), Constraint::Length(6), Constraint::Length(4), Constraint::Length(4), Constraint::Length(5)])
            .header(header)
            .row_highlight_style(Style::default().bg(Color::Rgb(40, 40, 60)).add_modifier(Modifier::BOLD))
            .block(panel(&format!("Army: {online}/{} online, {} essence delivered", bots.len(), fmt_n(delivered as f64)), Color::Cyan));
        let mut ts = TableState::default().with_selected(Some(self.sel));
        f.render_stateful_widget(t, rows[1], &mut ts);

        // ---- bottom: trade queue + events
        let bot = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Length(34), Constraint::Min(30)]).split(rows[2]);
        let tr = &d["trade"];
        let q: Vec<String> = tr["queue"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let mut tl = vec![Line::from(vec![Span::styled("trading: ", Style::default().fg(Color::DarkGray)), Span::raw(tr["current"].as_str().unwrap_or("-").to_string())]),
                          Line::from(vec![Span::styled("queue:   ", Style::default().fg(Color::DarkGray)), Span::raw(if q.is_empty() { "-".into() } else { q.join(", ") })])];
        tl.push(Line::from(""));
        tl.push(Line::from(Span::styled("j/k select  p pause/resume", Style::default().fg(Color::DarkGray))));
        tl.push(Line::from(Span::styled("+/- active runners  r back", Style::default().fg(Color::DarkGray))));
        if let Some((t0, msg)) = &self.flash { if t0.elapsed().as_secs() < 4 { tl.push(Line::from(Span::styled(msg.clone(), Style::default().fg(Color::Yellow)))); } }
        f.render_widget(Paragraph::new(tl).wrap(Wrap { trim: true }).block(panel("Trade desk", Color::Yellow)), bot[0]);
        let ev: Vec<Line> = d["events"].as_array().map(|a| a.iter().rev().take(bot[1].height.saturating_sub(2) as usize).map(|e| {
            let s = e.as_str().unwrap_or("").to_string();
            let c = if s.contains("FAIL") || s.contains("DESYNC") { Color::Red } else if s.contains("essence") { Color::Green } else if s.contains("stage") { Color::Magenta } else { Color::Gray };
            Line::from(Span::styled(s, Style::default().fg(c)))
        }).collect()).unwrap_or_default();
        f.render_widget(Paragraph::new(ev).block(panel("Events (newest first)", Color::Gray)), bot[1]);
    }
}

impl RcView {
    /// whole-army mining xp: total, xp/h, levels, xp per minute
    fn draw_mining(&self, f: &mut Frame, area: Rect, mi: &Value) {
        let label = |k: &str| Span::styled(format!("{k:>9} "), Style::default().fg(Color::DarkGray));
        let lv: Vec<u64> = mi["levels"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64()).collect()).unwrap_or_default();
        let avg = if lv.is_empty() { 0.0 } else { lv.iter().sum::<u64>() as f64 / lv.len() as f64 };
        let n99 = lv.iter().filter(|&&l| l >= 99).count();
        let lines = vec![
            Line::from(vec![label("total xp"), Span::styled(fmt_n(mi["total_xp"].as_f64().unwrap_or(0.0)), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::styled(format!("  +{} tracked · {} accts", fmt_n(mi["gained"].as_f64().unwrap_or(0.0)), mi["accounts"]), Style::default().fg(Color::DarkGray))]),
            Line::from(vec![label("xp / hour"), Span::styled(fmt_n(mi["xph_10m"].as_f64().unwrap_or(0.0)), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(format!(" 10m  {} 60m", fmt_n(mi["xph_60m"].as_f64().unwrap_or(0.0))))]),
            Line::from(vec![label("levels"), Span::raw(format!("avg {avg:.1}  min {}  max {}{}", lv.first().unwrap_or(&0), lv.last().unwrap_or(&0),
                if n99 > 0 { format!("  {n99}×99") } else { String::new() }))]),
        ];
        let spark: Vec<u64> = mi["xp_per_min_30"].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as u64).collect()).unwrap_or_default();
        f.render_widget(panel("Army mining", Color::Yellow), area);
        let ia = inner(area);
        let parts = Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(3), Constraint::Min(1)]).split(ia);
        f.render_widget(Paragraph::new(lines), parts[0]);
        f.render_widget(Sparkline::default().data(&spark).style(Style::default().fg(Color::Yellow)), parts[1]);
    }
}

fn inner(r: Rect) -> Rect { Rect { x: r.x + 1, y: r.y + 1, width: r.width.saturating_sub(2), height: r.height.saturating_sub(2) } }

fn panel(title: &str, accent: Color) -> Block<'static> {
    Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::default().fg(Color::DarkGray))
        .title(Span::styled(format!(" {title} "), Style::default().fg(accent).add_modifier(Modifier::BOLD)))
}
