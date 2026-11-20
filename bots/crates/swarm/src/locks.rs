//! Freeze diagnostics. A lock-order deadlock parks every tokio worker (4) while plain OS threads keep running: the army
//! froze 15 min on 2026-11-19 with CPU 0 and nothing saying why (supply BOOK ↔ Shared, found by reading code later).
//! `watch` is an OS thread: when the status writer's heartbeat goes stale it try-locks `Shared` and the modules'
//! static mutexes and logs which are held (in a deadlock those are the pair), then exits after `ABORT_S` so the
//! supervisor restarts the army instead of leaving it frozen.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, TryLockError};
use std::time::Duration;

use crate::army::Shared;

/// epoch s of the last status write (bin/rcarmy.rs status writer)
pub static HEARTBEAT: AtomicU64 = AtomicU64::new(0);
/// the binary's git sha (build.rs), with "-dirty" when built from uncommitted code
pub const SHA: &str = env!("RSARMY_SHA");
pub fn beat() { HEARTBEAT.store(crate::army::epoch(), Relaxed); }

/// stale after this long: report
pub const STALE_S: u64 = 20;
/// still stale after this long: exit for a supervised restart
pub const ABORT_S: u64 = 180;

/// (name, held) for one static mutex: held = another thread has it right now (a poisoned lock is not "held")
#[macro_export]
macro_rules! held {
    ($v:expr, $m:expr) => {
        $v.push((concat!(module_path!(), "::", stringify!($m)), matches!($m.try_lock(), Err(std::sync::TryLockError::WouldBlock))))
    };
}

fn probe(sh: &Arc<Mutex<Shared>>) -> Vec<(&'static str, bool)> {
    let mut v = vec![("Shared", matches!(sh.try_lock(), Err(TryLockError::WouldBlock)))];
    crate::supply::lock_probe(&mut v);
    crate::quest::role::lock_probe(&mut v);
    crate::guards::lock_probe(&mut v);
    crate::farm::lock_probe(&mut v);
    crate::body::lock_probe(&mut v);
    crate::nav::lock_probe(&mut v);
    crate::courier::lock_probe(&mut v);
    crate::fleet::lock_probe(&mut v);
    v
}

/// Start the watcher (once). `log` is how a line reaches the army log (eprintln: the event list lives in `Shared`).
pub fn watch(sh: Arc<Mutex<Shared>>) {
    let _ = std::thread::Builder::new().name("freeze-watch".into()).spawn(move || {
        let mut reported = false;
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let hb = HEARTBEAT.load(Relaxed);
            if hb == 0 { continue; }
            let stale = crate::army::epoch().saturating_sub(hb);
            if stale < STALE_S { if reported { eprintln!("[rcarmy] FREEZE over: status writing again"); } reported = false; continue; }
            // held in three samples a second apart: not a lock someone just happened to hold
            let mut always: Option<Vec<&'static str>> = None;
            for i in 0..3 {
                let now: Vec<&'static str> = probe(&sh).into_iter().filter(|(_, h)| *h).map(|(n, _)| n).collect();
                always = Some(match always { None => now, Some(a) => a.into_iter().filter(|n| now.contains(n)).collect() });
                if i < 2 { std::thread::sleep(Duration::from_secs(1)); }
            }
            let held = always.unwrap_or_default();
            if !reported || stale >= ABORT_S {
                let line = format!("[rcarmy] FREEZE: status not written for {stale} s; locks held throughout: {held:?} (a deadlock is a pair here: find the code taking them in opposite orders)");
                eprintln!("{line}");
                // also to a file: in the swarm pod the log is stdout only, and triage reads this
                let _ = std::fs::OpenOptions::new().create(true).append(true).open(".tui/freeze.log").and_then(|mut f| { use std::io::Write; writeln!(f, "{} {line}", crate::army::epoch()) });
                reported = true;
            }
            if stale >= ABORT_S {
                eprintln!("[rcarmy] FREEZE: still frozen after {ABORT_S} s; exiting for a supervised restart (scripts/rcarmy.sh supervisor)");
                std::process::exit(70);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    /// The lock-order rule as a test, so every `cargo test` gate enforces it: no `Shared` lock while a module static's
    /// guard is alive (bots/tools/lock-order.py; the 15-minute army freeze, 2026-11-19). Skipped without python3.
    #[test]
    fn no_shared_lock_under_a_module_static() {
        let tool = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/lock-order.py");
        let Ok(out) = std::process::Command::new("python3").arg(tool).output() else { eprintln!("python3 missing: skipped"); return };
        assert!(out.status.success(), "lock-order violations:\n{}", String::from_utf8_lossy(&out.stdout));
    }
}
