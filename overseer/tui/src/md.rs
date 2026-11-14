//! Tiny markdown-ish renderer for showcase cards. Supports:
//! headings (#, ##, ###), bullets (-, *, 1.), > quotes, --- rules, | tables |,
//! inline **bold**, `code`, and badges [ok] [warn] [fail] [info] [new],
//! fenced code, plus special fences:
//!   ```spark   lines of `label: 1 2 3 ...` (or just numbers)  -> sparklines
//!   ```bar     lines of `label value [unit]`                 -> horizontal bar chart
//!   ```diff    +/- coloured lines

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

const SPARK: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

pub fn sparkline(vals: &[f64], width: usize) -> String {
    if vals.is_empty() || width == 0 {
        return String::new();
    }
    let vals = &vals[vals.len().saturating_sub(width)..];
    let lo = vals.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    vals.iter()
        .map(|v| {
            if hi - lo < 1e-9 {
                SPARK[if hi > 0.0 { 3 } else { 0 }]
            } else {
                SPARK[(((v - lo) / (hi - lo)) * 7.0).round().clamp(0.0, 7.0) as usize]
            }
        })
        .collect()
}

fn fmt_num(v: f64) -> String {
    if v.abs() >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if v.abs() >= 1e4 {
        format!("{:.1}k", v / 1e3)
    } else if v.fract().abs() < 1e-9 {
        format!("{}", v as i64)
    } else {
        format!("{v:.2}")
    }
}

fn badge(tok: &str) -> Option<Span<'static>> {
    let (txt, fg, bg) = match tok {
        "[ok]" | "[pass]" | "[done]" => (" OK ", Color::Black, Color::Green),
        "[warn]" => (" WARN ", Color::Black, Color::Yellow),
        "[fail]" | "[err]" | "[error]" => (" FAIL ", Color::White, Color::Red),
        "[info]" => (" INFO ", Color::Black, Color::Cyan),
        "[new]" => (" NEW ", Color::Black, Color::Magenta),
        "[wip]" => (" WIP ", Color::Black, Color::Blue),
        _ => return None,
    };
    Some(Span::styled(txt, Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD)))
}

pub fn inline(s: &str, base: Style) -> Vec<Span<'static>> {
    let mut out = vec![];
    let mut buf = String::new();
    let mut bold = false;
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let flush = |buf: &mut String, out: &mut Vec<Span<'static>>, bold: bool| {
        if !buf.is_empty() {
            let st = if bold { base.add_modifier(Modifier::BOLD) } else { base };
            out.push(Span::styled(std::mem::take(buf), st));
        }
    };
    while i < chars.len() {
        let c = chars[i];
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            flush(&mut buf, &mut out, bold);
            bold = !bold;
            i += 2;
            continue;
        }
        if c == '`' {
            if let Some(j) = chars[i + 1..].iter().position(|&x| x == '`') {
                flush(&mut buf, &mut out, bold);
                let code: String = chars[i + 1..i + 1 + j].iter().collect();
                out.push(Span::styled(code, Style::default().fg(Color::LightYellow)));
                i += j + 2;
                continue;
            }
        }
        if c == '[' {
            if let Some(j) = chars[i..].iter().position(|&x| x == ']') {
                let tok: String = chars[i..=i + j].iter().collect::<String>().to_lowercase();
                if let Some(b) = badge(&tok) {
                    flush(&mut buf, &mut out, bold);
                    out.push(b);
                    i += j + 1;
                    continue;
                }
            }
        }
        buf.push(c);
        i += 1;
    }
    flush(&mut buf, &mut out, bold);
    out
}

pub fn render(src: &str, width: u16) -> Vec<Line<'static>> {
    let w = width.max(10) as usize;
    let mut out: Vec<Line<'static>> = vec![];
    let mut fence: Option<String> = None;
    let mut block: Vec<String> = vec![];
    let mut table: Vec<String> = vec![];

    let flush_table = |table: &mut Vec<String>, out: &mut Vec<Line<'static>>| {
        if table.is_empty() {
            return;
        }
        let rows: Vec<Vec<String>> = table
            .iter()
            .filter(|r| !r.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')))
            .map(|r| r.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect())
            .collect();
        let ncol = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut widths = vec![0usize; ncol];
        for r in &rows {
            for (i, c) in r.iter().enumerate() {
                widths[i] = widths[i].max(c.chars().count());
            }
        }
        for (ri, r) in rows.iter().enumerate() {
            let mut spans = vec![];
            for (i, c) in r.iter().enumerate() {
                let pad = widths[i].saturating_sub(c.chars().count());
                let st = if ri == 0 {
                    Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
                } else {
                    Style::default()
                };
                spans.extend(inline(c, st));
                spans.push(Span::raw(" ".repeat(pad + 2)));
            }
            out.push(Line::from(spans));
        }
        table.clear();
    };

    for raw in src.lines() {
        if let Some(lang) = &fence {
            if raw.trim_start().starts_with("```") {
                render_block(lang, &block, w, &mut out);
                block.clear();
                fence = None;
            } else {
                block.push(raw.to_string());
            }
            continue;
        }
        let line = raw.trim_end();
        if line.trim_start().starts_with('|') {
            table.push(line.to_string());
            continue;
        }
        flush_table(&mut table, &mut out);
        if let Some(rest) = line.trim_start().strip_prefix("```") {
            fence = Some(rest.trim().to_lowercase());
            continue;
        }
        if let Some(h) = line.strip_prefix("### ") {
            out.push(Line::from(Span::styled(h.to_string(), Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))));
        } else if let Some(h) = line.strip_prefix("## ") {
            if out.last().map(|l| l.width() > 0).unwrap_or(false) {
                out.push(Line::from(""));
            }
            out.push(Line::from(Span::styled(
                h.to_uppercase(),
                Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD),
            )));
        } else if let Some(h) = line.strip_prefix("# ") {
            out.push(Line::from(Span::styled(
                h.to_string(),
                Style::default().fg(Color::LightMagenta).add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            )));
        } else if line.trim() == "---" {
            out.push(Line::from(Span::styled("─".repeat(w), Style::default().fg(Color::DarkGray))));
        } else if let Some(q) = line.strip_prefix("> ") {
            let mut s = vec![Span::styled("▌ ", Style::default().fg(Color::Magenta))];
            s.extend(inline(q, Style::default().fg(Color::Gray).add_modifier(Modifier::ITALIC)));
            out.push(Line::from(s));
        } else if let Some((indent, rest)) = bullet(line) {
            let mut s = vec![Span::raw(" ".repeat(indent)), Span::styled("• ", Style::default().fg(Color::Yellow))];
            s.extend(inline(rest, Style::default()));
            out.push(Line::from(s));
        } else {
            out.push(Line::from(inline(line, Style::default())));
        }
    }
    if fence.is_some() {
        render_block(fence.as_deref().unwrap_or(""), &block, w, &mut out);
    }
    flush_table(&mut table, &mut out);
    out
}

fn bullet(line: &str) -> Option<(usize, &str)> {
    let indent = line.len() - line.trim_start().len();
    let t = line.trim_start();
    if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
        return Some((indent, r));
    }
    None
}

fn render_block(lang: &str, block: &[String], w: usize, out: &mut Vec<Line<'static>>) {
    match lang {
        "spark" | "sparkline" => {
            let parsed: Vec<(String, Vec<f64>)> = block
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| {
                    let (label, nums) = match l.split_once(':') {
                        Some((a, b)) => (a.trim().to_string(), b),
                        None => (String::new(), l.as_str()),
                    };
                    let v = nums
                        .split(|c: char| c.is_whitespace() || c == ',')
                        .filter_map(|x| x.parse::<f64>().ok())
                        .collect();
                    (label, v)
                })
                .collect();
            let lw = parsed.iter().map(|(l, _)| l.chars().count()).max().unwrap_or(0);
            for (label, v) in parsed {
                let lo = v.iter().cloned().fold(f64::INFINITY, f64::min);
                let hi = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                let last = v.last().cloned().unwrap_or(0.0);
                let stats = format!(" {} (min {} max {})", fmt_num(last), fmt_num(lo), fmt_num(hi));
                let sw = w.saturating_sub(lw + 2 + stats.chars().count()).max(8);
                out.push(Line::from(vec![
                    Span::styled(format!("{label:<lw$}  "), Style::default().fg(Color::Gray)),
                    Span::styled(sparkline(&v, sw), Style::default().fg(Color::Green)),
                    Span::styled(stats, Style::default().fg(Color::DarkGray)),
                ]));
            }
        }
        "bar" | "bars" => {
            let parsed: Vec<(String, f64, String)> = block
                .iter()
                .filter_map(|l| {
                    let parts: Vec<&str> = l.split_whitespace().collect();
                    // label may contain spaces: find the last numeric token
                    let idx = parts.iter().rposition(|p| p.parse::<f64>().is_ok())?;
                    let v = parts[idx].parse::<f64>().ok()?;
                    Some((parts[..idx].join(" "), v, parts[idx + 1..].join(" ")))
                })
                .collect();
            let lw = parsed.iter().map(|(l, _, _)| l.chars().count()).max().unwrap_or(0);
            let max = parsed.iter().map(|(_, v, _)| *v).fold(0.0, f64::max);
            let palette = [Color::Green, Color::Cyan, Color::Yellow, Color::Magenta, Color::Blue, Color::LightRed];
            for (i, (label, v, unit)) in parsed.iter().enumerate() {
                let tail = format!(" {}{}{}", fmt_num(*v), if unit.is_empty() { "" } else { " " }, unit);
                let bw = w.saturating_sub(lw + 2 + tail.chars().count()).max(4);
                let frac = if max > 0.0 { v / max } else { 0.0 };
                let cells = frac * bw as f64;
                let full = cells.floor() as usize;
                let part = ((cells - full as f64) * 8.0).round() as usize;
                let mut bar = "█".repeat(full);
                if part > 0 && full < bw {
                    bar.push(['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'][part - 1]);
                }
                out.push(Line::from(vec![
                    Span::styled(format!("{label:<lw$}  "), Style::default().fg(Color::Gray)),
                    Span::styled(bar, Style::default().fg(palette[i % palette.len()])),
                    Span::styled(tail, Style::default().add_modifier(Modifier::BOLD)),
                ]));
            }
        }
        "diff" => {
            for l in block {
                let st = match l.chars().next() {
                    Some('+') => Style::default().fg(Color::Green),
                    Some('-') => Style::default().fg(Color::Red),
                    Some('@') => Style::default().fg(Color::Cyan),
                    _ => Style::default().fg(Color::Gray),
                };
                out.push(Line::from(Span::styled(l.clone(), st)));
            }
        }
        _ => {
            let st = Style::default().fg(Color::LightYellow).bg(Color::Rgb(30, 30, 38));
            if !lang.is_empty() {
                out.push(Line::from(Span::styled(format!(" {lang} "), Style::default().fg(Color::Black).bg(Color::DarkGray))));
            }
            for l in block {
                let l = l.replace('\t', "    ");
                let pad = w.saturating_sub(l.chars().count() + 1);
                out.push(Line::from(Span::styled(format!(" {l}{}", " ".repeat(pad)), st)));
            }
        }
    }
}
