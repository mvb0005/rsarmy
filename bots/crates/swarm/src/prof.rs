//! Where the bot process spends its CPU (user, 2026-11-17: "with the eventing system I would expect the overhead to be
//! much lower"). The session loop times its two branches: a frame arriving (decode + the frame hooks) and a think
//! (planning + exec, traveling or not). One `PROF` line a minute: ms of CPU per second of wall time, and counts.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

pub static FRAME_NS: AtomicU64 = AtomicU64::new(0);
pub static FRAMES: AtomicU64 = AtomicU64::new(0);
pub static THINK_NS: AtomicU64 = AtomicU64::new(0);
pub static THINKS: AtomicU64 = AtomicU64::new(0);
pub static TRAVEL_NS: AtomicU64 = AtomicU64::new(0);
pub static TRAVELS: AtomicU64 = AtomicU64::new(0);
pub static FAST_NS: AtomicU64 = AtomicU64::new(0);
pub static FASTS: AtomicU64 = AtomicU64::new(0);

/// adds its lifetime to (ns, count) when dropped
pub struct Timer { t0: Instant, ns: &'static AtomicU64, n: &'static AtomicU64 }
impl Timer {
    pub fn frame() -> Timer { start(); Timer { t0: Instant::now(), ns: &FRAME_NS, n: &FRAMES } }
    pub fn fast() -> Timer { start(); Timer { t0: Instant::now(), ns: &FAST_NS, n: &FASTS } }
    pub fn think(traveling: bool) -> Timer { start(); if traveling { Timer { t0: Instant::now(), ns: &TRAVEL_NS, n: &TRAVELS } } else { Timer { t0: Instant::now(), ns: &THINK_NS, n: &THINKS } } }
}
impl Drop for Timer { fn drop(&mut self) { self.ns.fetch_add(self.t0.elapsed().as_nanos() as u64, Relaxed); self.n.fetch_add(1, Relaxed); } }

fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| { let _ = std::thread::Builder::new().name("prof".into()).spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        let take = |a: &AtomicU64| a.swap(0, Relaxed);
        let (fns, fne, tns, tne, vns, vne, ans, ane) = (take(&FRAME_NS), take(&FRAMES), take(&THINK_NS), take(&THINKS), take(&TRAVEL_NS), take(&TRAVELS), take(&FAST_NS), take(&FASTS));
        let ms = |ns: u64| ns as f64 / 1e6 / 60.0;
        let us = |ns: u64, n: u64| if n == 0 { 0.0 } else { ns as f64 / 1e3 / n as f64 };
        eprintln!("[rcarmy] PROF frames {:.1} ms/s ({} /s, {:.0} µs each) · thinks {:.1} ms/s ({} /s, {:.0} µs) · traveling thinks {:.1} ms/s ({} /s, {:.0} µs) · travel fast path {:.1} ms/s ({} /s, {:.0} µs)",
            ms(fns), fne / 60, us(fns, fne), ms(tns), tne / 60, us(tns, tne), ms(vns), vne / 60, us(vns, vne), ms(ans), ane / 60, us(ans, ane));
    }); });
}
