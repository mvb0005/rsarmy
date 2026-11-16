//! "Combat" view: the Steel family (duelists / guard pack, docs/COMBAT.md). Toggle with `c`.
//! Reads the `duel` section and the duelists' rows of `.tui/rcarmy.json`; `m` flips the control file's
//! `duel_mode` between "duel" and "guards".
use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Sparkline, Table, TableState};
use ratatui::Frame;
use serde_json::Value;

pub struct CombatView {
    status: PathBuf,
    control: PathBuf,
    data: Option<Value>,
    last_read: Option<Instant>,
    pub sel: usize,
    flash: Option<(Instant, String)>,
}

fn fmt_n(n: f64) -> String {
    let n = n.round() as i64;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); } out.push(c); }
    if n < 0 { format!("-{out}") } else { out }
}

/// RS2 combat level (rev 274): base = (def + hp + prayer/2) / 4, melee = (att + str) * 0.325
fn combat_level(att: f64, str_: f64, def: f64, hp: f64) -> u64 { ((def + hp + 0.0) / 4.0 + (att + str_) * 0.325).floor() as u64 }

/// what a fighter is doing, from its exec state and position (camp = NW Falador guards, arena = Duel Arena)
fn doing(b: &Value) -> (String, Color) {
    let st = b["state"].as_str().unwrap_or("");
    let (x, z) = (b["pos"][0].as_i64().unwrap_or(0), b["pos"][1].as_i64().unwrap_or(0));
    if b["online"] != true { return ("offline".into(), Color::DarkGray); }
    if st.starts_with("bank") { return ("banking".into(), Color::Yellow); }
    if st.starts_with("walk") { return (format!("travelling ({})", st.trim_start_matches("walk ")), Color::Cyan); }
    if (3218..=3225).contains(&x) && (3215..=3222).contains(&z) { return ("respawned (Lumbridge)".into(), Color::Red); }
    if (2942..=2976).contains(&x) && (3372..=3402).contains(&z) { return ("fighting guards".into(), Color::Green); }
    if (3328..=3393).contains(&x) && (3203..=3325).contains(&z) { return (if z < 3260 { "duelling".into() } else { "duel lobby".into() }, Color::Magenta); }
    (st.to_string(), Color::Gray)
}

impl CombatView {
    pub fn new(root: &Path) -> Self {
        CombatView { status: root.join(".tui/rcarmy.json"), control: root.join(".tui/rcarmy-control.json"), data: None, last_read: None, sel: 0, flash: None }
    }

    pub fn refresh(&mut self) -> bool {
        if self.last_read.is_some_and(|t| t.elapsed().as_millis() < 500) { return false; }
        self.last_read = Some(Instant::now());
        let new = std::fs::read_to_string(&self.status).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
        let changed = new.as_ref().map(|v| v["updated"].clone()) != self.data.as_ref().map(|v| v["updated"].clone());
        if new.is_some() { self.data = new; }
        changed
    }

    pub fn key(&mut self, c: char) {
        let n = self.rows().len();
        match c {
            'j' => if n > 0 { self.sel = (self.sel + 1) % n; },
            'k' => if n > 0 { self.sel = (self.sel + n - 1) % n; },
            'm' => {
                let mut ctl: Value = std::fs::read_to_string(&self.control).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| serde_json::json!({}));
                let next = if ctl["duel_mode"] == "guards" { "duel" } else { "guards" };
                ctl["duel_mode"] = serde_json::json!(next);
                let tmp = self.control.with_extension("json.tmp");
                if std::fs::write(&tmp, serde_json::to_vec_pretty(&ctl).unwrap()).is_ok() && std::fs::rename(&tmp, &self.control).is_ok() {
                    self.flash = Some((Instant::now(), format!("duel_mode → {next}")));
                }
            }
            _ => {}
        }
    }

    /// (duel stats row, live bot row) per fighter, by name
    fn rows(&self) -> Vec<(Value, Value)> {
        let Some(d) = &self.data else { return vec![] };
        let live: Vec<Value> = d["bots"].as_array().cloned().unwrap_or_default();
        d["duel"]["bots"].as_array().map(|a| a.iter().map(|s| {
            let l = live.iter().find(|b| b["name"] == s["name"]).cloned().unwrap_or(Value::Null);
            (s.clone(), l)
        }).collect()).unwrap_or_default()
    }

    pub fn draw(&mut self, f: &mut Frame, area: Rect) {
        let Some(d) = self.data.clone() else {
            f.render_widget(Paragraph::new("No status yet (.tui/rcarmy.json).").block(panel("Combat", Color::Red)), area);
            return;
        };
        let du = &d["duel"];
        let rows = self.rows();
        let parts = Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(9), Constraint::Min(8), Constraint::Length(8)]).split(area);
        let top = Layout::default().direction(Direction::Horizontal).constraints([Constraint::Length(58), Constraint::Min(30)]).split(parts[0]);

        // ---- summary
        let label = |k: &str| Span::styled(format!("{k:>12} "), Style::default().fg(Color::DarkGray));
        let bold = |s: String, c: Color| Span::styled(s, Style::default().fg(c).add_modifier(Modifier::BOLD));
        let mode = du["mode"].as_str().unwrap_or("?").to_string();
        let cbs: Vec<u64> = rows.iter().map(|(s, _)| combat_level(s["att"].as_f64().unwrap_or(1.0), s["str"].as_f64().unwrap_or(1.0), s["def"].as_f64().unwrap_or(1.0), s["hp"].as_f64().unwrap_or(10.0))).collect();
        let avg_cb = if cbs.is_empty() { 0.0 } else { cbs.iter().sum::<u64>() as f64 / cbs.len() as f64 };
        let held = |obj: u64| -> u64 { rows.iter().map(|(_, l)| l["inv"].as_array().map(|a| a.iter().filter(|e| e[0].as_u64() == Some(obj)).map(|e| e[1].as_u64().unwrap_or(0)).sum::<u64>()).unwrap_or(0)).sum() };
        let lines = vec![
            Line::from(vec![label("mode"), bold(mode.clone(), if mode == "guards" { Color::Green } else { Color::Magenta }), Span::styled("   (m to switch)", Style::default().fg(Color::DarkGray))]),
            Line::from(vec![label("fleet xp/h"), bold(fmt_n(du["xph_fleet_10m"].as_f64().unwrap_or(0.0)), Color::Green), Span::raw(format!(" 10m   {} 60m", fmt_n(du["xph_fleet_60m"].as_f64().unwrap_or(0.0))))]),
            Line::from(vec![label("fighters"), Span::raw(format!("{}   combat avg {avg_cb:.1}  min {}  max {}", rows.len(), cbs.iter().min().unwrap_or(&0), cbs.iter().max().unwrap_or(&0)))]),
            if mode == "guards" {
                Line::from(vec![label("guard kills"), bold(du["kills"].to_string(), Color::Yellow), Span::raw(format!("   {} in the last 10 min   target #{}", du["kills_10m"], du["target"].as_u64().map(|t| t.to_string()).unwrap_or("-".into())))])
            } else {
                Line::from(vec![label("duels"), bold(du["duels"].to_string(), Color::Yellow), Span::raw(format!("   {} pairs   setup {:.1}s  fight {:.1}s", du["pairs"], du["avg_setup_s"].as_f64().unwrap_or(0.0), du["avg_fight_s"].as_f64().unwrap_or(0.0)))])
            },
            Line::from(vec![label("body talisman"), bold(du["talismans"].to_string(), Color::Magenta), Span::raw(" picked up (banked at Falador west)")]),
            Line::from(vec![label("carrying"), Span::raw(format!("{} coins · {} bones", fmt_n(held(995) as f64), held(526)))]),
        ];
        f.render_widget(Paragraph::new(lines).block(panel("Steel family", Color::Red)), top[0]);
        let spark: Vec<u64> = du["xp_per_min_30"].as_array().map(|a| a.iter().map(|v| v.as_u64().unwrap_or(0)).collect()).unwrap_or_default();
        let peak = spark.iter().max().copied().unwrap_or(0);
        f.render_widget(Sparkline::default().block(panel(&format!("combat xp / minute, last 30 min (peak {})", fmt_n(peak as f64)), Color::Green)).data(&spark).style(Style::default().fg(Color::Green)), top[1]);

        // ---- fighters
        if self.sel >= rows.len() { self.sel = rows.len().saturating_sub(1); }
        let header = Row::new(["", "name", "cb", "att", "str", "def", "hp", "xp gained", "doing", "pos"].map(|h| Cell::from(h).style(Style::default().fg(Color::DarkGray).add_modifier(Modifier::BOLD))));
        let trows: Vec<Row> = rows.iter().zip(&cbs).map(|((s, l), cb)| {
            let dot = if l["online"] == true { Span::styled("●", Style::default().fg(Color::Green)) } else { Span::styled("○", Style::default().fg(Color::DarkGray)) };
            let (hp, hpmax) = (s["hp_now"].as_u64().unwrap_or(0), s["hp"].as_u64().unwrap_or(10));
            let hpc = if hp * 2 < hpmax { Color::Red } else if hp < hpmax { Color::Yellow } else { Color::Green };
            let (what, wc) = doing(l);
            Row::new(vec![
                Cell::from(dot), Cell::from(s["name"].as_str().unwrap_or("").to_string()).style(Style::default().fg(Color::Red)),
                Cell::from(cb.to_string()).style(Style::default().add_modifier(Modifier::BOLD)),
                Cell::from(s["att"].to_string()), Cell::from(s["str"].to_string()), Cell::from(s["def"].to_string()),
                Cell::from(format!("{hp}/{hpmax}")).style(Style::default().fg(hpc)),
                Cell::from(fmt_n(s["gained"].as_f64().unwrap_or(0.0))),
                Cell::from(what).style(Style::default().fg(wc)),
                Cell::from(format!("{},{}", l["pos"][0], l["pos"][1])).style(Style::default().fg(Color::DarkGray)),
            ])
        }).collect();
        let t = Table::new(trows, [Constraint::Length(1), Constraint::Length(10), Constraint::Length(3), Constraint::Length(4), Constraint::Length(4), Constraint::Length(4),
            Constraint::Length(6), Constraint::Length(10), Constraint::Min(22), Constraint::Length(10)])
            .header(header)
            .row_highlight_style(Style::default().bg(Color::Rgb(40, 40, 60)).add_modifier(Modifier::BOLD))
            .block(panel("Fighters (j/k select · m switch duel/guards · c back)", Color::Red));
        let mut ts = TableState::default().with_selected(Some(self.sel));
        f.render_stateful_widget(t, parts[1], &mut ts);

        // ---- combat events
        let mut ev: Vec<Line> = d["events"].as_array().map(|a| a.iter().rev().filter_map(|e| e.as_str())
            .filter(|s| s.contains("Steel") || s.contains("GUARDS") || s.contains("DUEL") || s.contains("duel_mode"))
            .take(parts[2].height.saturating_sub(2) as usize).map(|s| {
                let c = if s.contains("talisman") { Color::Magenta } else if s.contains("DIED") || s.contains("FAIL") { Color::Red } else if s.contains("DUEL") { Color::Yellow } else { Color::Gray };
                Line::from(Span::styled(s.to_string(), Style::default().fg(c)))
            }).collect()).unwrap_or_default();
        if let Some((t0, msg)) = &self.flash { if t0.elapsed().as_secs() < 4 { ev.insert(0, Line::from(Span::styled(msg.clone(), Style::default().fg(Color::Yellow)))); } }
        f.render_widget(Paragraph::new(ev).block(panel("Combat events (newest first)", Color::Gray)), parts[2]);
    }
}

fn panel(title: &str, accent: Color) -> Block<'static> {
    Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::default().fg(Color::DarkGray))
        .title(Span::styled(format!(" {title} "), Style::default().fg(accent).add_modifier(Modifier::BOLD)))
}
