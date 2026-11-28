//! The pod-level login outage alarm (audit 2026-11-28 F9). On 2026-11-28 the world came up before the login server
//! and all 504 bots looped "login timed out" for 13 min with no alarm: each bot's failure was quiet-suppressed noise.
//! Here every login attempt reports in (counters only, no Shared lock), and a once-per-10-s monitor logs
//!   `LOGIN DOWN: <n> waiting, 0 ok in <s> s, last: <err>`   every minute while it lasts, and
//!   `LOGIN UP after <s> s`                                    when it clears.
//! Down = at least MIN_WAITING bots waiting to log in, no login succeeded for WINDOW_S, and the last failure (within
//! WINDOW_S) was an outage error: a timeout, code 8 (login server offline) or the server closing the socket (EOF).
//! bots/tools/triage.py classes the line as `login-down` (severity 5, never quiet-suppressed).
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;

pub const WINDOW_S: u64 = 120;
pub const MIN_WAITING: usize = 5;
pub const REPEAT_S: u64 = 60;

static WAITING: AtomicUsize = AtomicUsize::new(0);
static LAST_OK: AtomicU64 = AtomicU64::new(0);
static LAST_FAIL: AtomicU64 = AtomicU64::new(0);
static LAST_FAIL_OUTAGE: AtomicBool = AtomicBool::new(false);
static LAST_ERR: Mutex<String> = Mutex::new(String::new());

/// A bot that is waiting to log in (from its first attempt until it is in a session). Counted once; the Drop
/// uncounts it, so a panic or an early return can't leave the count high.
#[derive(Default)]
pub struct Waiting(bool);
impl Waiting {
    pub fn set(&mut self) { if !self.0 { WAITING.fetch_add(1, Relaxed); self.0 = true; } }
    pub fn clear(&mut self) { if self.0 { WAITING.fetch_sub(1, Relaxed); self.0 = false; } }
}
impl Drop for Waiting { fn drop(&mut self) { self.clear(); } }

/// a failure that says the login path itself is down, not this account
pub fn outage_error(msg: &str) -> bool {
    msg.contains("login timed out") || msg.contains("login failed: 8 ") || msg.contains("unexpected end of file") || msg.contains("early eof")
}

pub fn note_ok() { LAST_OK.store(crate::army::epoch(), Relaxed); }

pub fn note_fail(e: &anyhow::Error) {
    let m = format!("{e:#}");
    LAST_FAIL.store(crate::army::epoch(), Relaxed);
    LAST_FAIL_OUTAGE.store(outage_error(&m), Relaxed);
    if let Ok(mut l) = LAST_ERR.lock() { *l = m.chars().take(120).collect(); }
}

/// What the monitor sees each round.
#[derive(Clone, Debug, Default)]
pub struct Sample { pub now: u64, pub waiting: usize, pub last_ok: u64, pub last_fail: u64, pub last_fail_outage: bool, pub last_err: String }

/// The alarm's state: when the outage began, when its line was last logged.
#[derive(Default, Debug)]
pub struct Watch { pub started: u64, pub down_since: Option<u64>, pub last_line: u64 }

impl Watch {
    /// Is the login path down? `started` stands in for the last ok before the first login.
    pub fn down(&self, s: &Sample) -> bool {
        let ok = s.last_ok.max(self.started);
        s.waiting >= MIN_WAITING && s.now.saturating_sub(ok) >= WINDOW_S && s.last_fail_outage && s.now.saturating_sub(s.last_fail) <= WINDOW_S
    }
    /// The line to log this round, if any.
    pub fn step(&mut self, s: &Sample) -> Option<String> {
        if self.down(s) {
            let first = self.down_since.is_none();
            if first { self.down_since = Some(s.now); }
            if first || s.now.saturating_sub(self.last_line) >= REPEAT_S {
                self.last_line = s.now;
                let ok_for = s.now.saturating_sub(s.last_ok.max(self.started));
                return Some(format!("LOGIN DOWN: {} waiting, 0 ok in {ok_for} s, last: {}", s.waiting, s.last_err));
            }
            None
        } else {
            self.down_since.take().map(|t| format!("LOGIN UP after {} s", s.now.saturating_sub(t)))
        }
    }
}

fn sample() -> Sample {
    Sample { now: crate::army::epoch(), waiting: WAITING.load(Relaxed), last_ok: LAST_OK.load(Relaxed), last_fail: LAST_FAIL.load(Relaxed),
        last_fail_outage: LAST_FAIL_OUTAGE.load(Relaxed), last_err: LAST_ERR.lock().map(|l| l.clone()).unwrap_or_default() }
}

/// The monitor: every 10 s, to the log and the metrics events (no Shared lock).
pub fn spawn() {
    tokio::spawn(async move {
        let mut w = Watch { started: crate::army::epoch(), ..Default::default() };
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            if let Some(line) = w.step(&sample()) {
                eprintln!("[rcarmy] {line}");
                crate::metrics::event(crate::army::epoch(), &line);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(now: u64, waiting: usize, last_ok: u64, last_fail: u64, outage: bool) -> Sample {
        Sample { now, waiting, last_ok, last_fail, last_fail_outage: outage, last_err: "login timed out after 30 s".into() }
    }

    #[test]
    fn an_outage_alarms_once_a_minute_and_clears() {
        let mut w = Watch { started: 1000, ..Default::default() };
        // a normal relog wave: logins succeed
        assert_eq!(w.step(&s(1100, 400, 1095, 1090, true)), None);
        // no ok since 1095, 400 waiting, timing out: down after 120 s
        assert_eq!(w.step(&s(1200, 400, 1095, 1199, true)), None, "only 105 s");
        let l = w.step(&s(1220, 400, 1095, 1219, true)).expect("down");
        assert_eq!(l, "LOGIN DOWN: 400 waiting, 0 ok in 125 s, last: login timed out after 30 s");
        assert_eq!(w.step(&s(1250, 400, 1095, 1249, true)), None, "once a minute");
        assert!(w.step(&s(1281, 400, 1095, 1280, true)).is_some());
        // a login lands: up
        assert_eq!(w.step(&s(1300, 399, 1299, 1280, true)).as_deref(), Some("LOGIN UP after 80 s"));
        assert_eq!(w.step(&s(1310, 300, 1309, 1280, true)), None);
    }

    #[test]
    fn not_down_for_a_few_bots_or_account_errors_or_at_start() {
        let w = Watch { started: 1000, ..Default::default() };
        assert!(!w.down(&s(2000, 4, 0, 1999, true)), "fewer than 5 waiting");
        assert!(!w.down(&s(2000, 50, 0, 1999, false)), "the last failure was not an outage error (code 5, say)");
        assert!(!w.down(&s(2000, 50, 0, 1700, true)), "no failure in the window");
        assert!(!w.down(&s(1100, 50, 0, 1099, true)), "100 s after the start");
        assert!(w.down(&s(1130, 50, 0, 1129, true)), "130 s after the start, none ok");
    }

    #[test]
    fn outage_errors() {
        assert!(outage_error("login timed out after 30 s"));
        assert!(outage_error("read login response: unexpected end of file"));
        assert!(outage_error("login failed: 8 (login server offline)"));
        assert!(!outage_error("login failed: 5 (already logged in)"));
        assert!(!outage_error("login failed: 3 (invalid username or password)"));
    }

    #[test]
    fn waiting_counts_once_and_uncounts_on_drop() {
        let before = WAITING.load(Relaxed);
        { let mut a = Waiting::default(); a.set(); a.set(); assert_eq!(WAITING.load(Relaxed), before + 1); }
        assert_eq!(WAITING.load(Relaxed), before);
    }
}
