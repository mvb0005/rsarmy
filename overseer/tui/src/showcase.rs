//! Showcase: Claude drops markdown "cards" into `<root>/.tui/showcase/*.md` and one-line
//! messages into `<root>/.tui/ticker.log` (via `scripts/show`). The TUI live-reloads both.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct Card {
    pub slug: String,
    pub title: String,
    pub body: String,
    pub mtime: SystemTime,
}

#[derive(Clone, Debug)]
pub struct Tick {
    pub ts: i64,
    pub level: String,
    pub msg: String,
}

pub struct Showcase {
    dir: PathBuf,
    ticker: PathBuf,
    focus: PathBuf,
    pub cards: Vec<Card>,
    pub ticks: Vec<Tick>,
    ticker_len: u64,
    focus_mtime: Option<SystemTime>,
}

impl Showcase {
    pub fn new(root: &Path) -> Self {
        let base = root.join(".tui");
        let _ = std::fs::create_dir_all(base.join("showcase"));
        Showcase {
            dir: base.join("showcase"),
            ticker: base.join("ticker.log"),
            focus: base.join("focus"),
            cards: vec![],
            ticks: vec![],
            ticker_len: u64::MAX,
            focus_mtime: None,
        }
    }

    /// Rescan. Returns (slug of newest card if it changed since last scan, focus request).
    pub fn refresh(&mut self) -> (Option<String>, Option<String>) {
        let prev_newest = self.cards.iter().max_by_key(|c| c.mtime).map(|c| (c.slug.clone(), c.mtime));
        let mut cards = vec![];
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("md") {
                    continue;
                }
                let slug = p.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
                if slug.starts_with('.') {
                    continue;
                }
                let mtime = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                // reuse cached body when unchanged
                if let Some(c) = self.cards.iter().find(|c| c.slug == slug && c.mtime == mtime) {
                    cards.push(c.clone());
                    continue;
                }
                let raw = std::fs::read_to_string(&p).unwrap_or_default();
                let (title, body) = split_title(&slug, &raw);
                cards.push(Card { slug, title, body, mtime });
            }
        }
        cards.sort_by_key(|c| c.mtime);
        self.cards = cards;
        let newest = self.cards.last().map(|c| (c.slug.clone(), c.mtime));
        let changed = match (&prev_newest, &newest) {
            (_, None) => None,
            (None, Some((s, _))) => Some(s.clone()),
            (Some(a), Some(b)) if a != b => Some(b.0.clone()),
            _ => None,
        };

        // ticker: reread when size changes (cheap; file is append-only, we keep the tail)
        let len = std::fs::metadata(&self.ticker).map(|m| m.len()).unwrap_or(0);
        if len != self.ticker_len {
            self.ticker_len = len;
            let txt = std::fs::read_to_string(&self.ticker).unwrap_or_default();
            let lines: Vec<&str> = txt.lines().collect();
            let start = lines.len().saturating_sub(200);
            self.ticks = lines[start..]
                .iter()
                .filter_map(|l| {
                    let mut p = l.splitn(3, '\t');
                    let ts = p.next()?.parse().ok()?;
                    let level = p.next()?.to_string();
                    let msg = p.next()?.to_string();
                    Some(Tick { ts, level, msg })
                })
                .collect();
        }

        // focus requests: `scripts/show focus <slug>` touches .tui/focus
        let mut focus = None;
        if let Ok(m) = std::fs::metadata(&self.focus).and_then(|m| m.modified()) {
            if self.focus_mtime != Some(m) {
                focus = std::fs::read_to_string(&self.focus).ok().map(|s| s.trim().to_string());
                self.focus_mtime = Some(m);
            }
        }
        (changed, focus.filter(|s| !s.is_empty()))
    }
}

fn split_title(slug: &str, raw: &str) -> (String, String) {
    let mut lines = raw.lines();
    if let Some(first) = raw.lines().next() {
        if let Some(t) = first.strip_prefix("# ") {
            lines.next();
            return (t.trim().to_string(), lines.collect::<Vec<_>>().join("\n"));
        }
    }
    (slug.to_string(), raw.to_string())
}
