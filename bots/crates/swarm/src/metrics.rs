//! Queryable history: append-only JSONL under `<status dir>/metrics/`, one file per UTC day.
//! - `events-YYYYMMDD.jsonl`: every `Shared::event` line, `{"t": epoch, "msg": ...}`.
//! - `snap-YYYYMMDD.jsonl`: one row per bot every `SNAP_EVERY` seconds (the status rows), plus a `"_main"` row.
//! `bots/tools/q.py` ingests them incrementally into SQLite and answers questions with SQL (`scripts/q`).
use std::io::Write;
use std::sync::OnceLock;

pub const SNAP_EVERY: u64 = 60;
static DIR: OnceLock<String> = OnceLock::new();

pub fn init(status_path: &str) {
    let dir = std::path::Path::new(status_path).parent().map(|p| p.join("metrics")).unwrap_or_else(|| "metrics".into());
    let _ = std::fs::create_dir_all(&dir);
    let _ = DIR.set(dir.to_string_lossy().into_owned());
}

fn day(t: u64) -> String {
    // civil date from epoch days (Howard Hinnant's algorithm)
    let z = (t / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}{m:02}{d:02}")
}

fn append(kind: &str, t: u64, lines: &[String]) {
    let Some(dir) = DIR.get() else { return };
    let path = format!("{dir}/{kind}-{}.jsonl", day(t));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let mut buf = String::new();
        for l in lines { buf.push_str(l); buf.push('\n'); }
        let _ = f.write_all(buf.as_bytes());
    }
}

pub fn event(t: u64, msg: &str) {
    append("events", t, &[serde_json::json!({ "t": t, "msg": msg }).to_string()]);
}

/// One row per bot from the status JSON (army `bots` and fleet `fleet.bots`), plus the crafter/flow summary.
pub fn snapshot(t: u64, status: &serde_json::Value) {
    let mut rows = vec![];
    for (src, list) in [("army", &status["bots"]), ("fleet", &status["fleet"]["bots"])] {
        for b in list.as_array().into_iter().flatten() {
            let mut b = b.clone();
            b["t"] = t.into();
            b["src"] = src.into();
            rows.push(b.to_string());
        }
    }
    let m = &status["main"];
    rows.push(serde_json::json!({ "t": t, "src": "_main", "name": m["name"], "level": m["level"], "xp": m["xp"], "runes": m["runes"],
        "crafts": m["crafts"], "ess_crafted": m["ess_crafted"], "trades": m["trades"]["avg50"],
        "mined_total": status["ess_flow"]["mined_total"], "used_total": status["ess_flow"]["used_total"],
        "queue": status["trade"]["queue"].as_array().map(|q| q.len()).unwrap_or(0),
        "fleet_deaths": status["fleet"]["deaths"], "qm": status["fleet"]["qm"], "body": { "phase": status["body"]["phase"],
        "staged": status["body"]["staged"], "collector_notes": status["body"]["collector_notes"] } }).to_string());
    append("snap", t, &rows);
}
