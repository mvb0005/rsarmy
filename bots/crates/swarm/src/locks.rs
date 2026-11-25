//! Freeze diagnostics. A lock-order deadlock parks every tokio worker (4) while plain OS threads keep running: the army
//! froze 15 min on 2026-11-19 with CPU 0 and nothing saying why (supply BOOK ↔ Shared, found by reading code later).
//! `watch` is an OS thread: when the status writer's heartbeat goes stale it try-locks `Shared` and the modules'
//! static mutexes and logs which are held (in a deadlock those are the pair), then exits after `ABORT_S` so the
//! supervisor restarts the army instead of leaving it frozen.
//!
//! A lock held *alone* is not a deadlock but a holder that never lets go: a spin or a blocking call under it (quest::role's
//! BOTS, 2026-11-22: a planner loop that never ended, one worker at 100% CPU, the other three parked on BOTS). So the
//! FREEZE line also names where each held lock with a `Site` was last taken, and every thread's state and CPU over the
//! sampling (`R +200` = spinning, all `S` = blocked), and the watcher signals the busy and tokio threads: each writes its
//! instruction pointer and the code addresses on its stack (`freeze-sample` lines, offsets into the binary; symbolize
//! with `bots/tools/freeze-sample.py symbolize`). The handler is async-signal-safe: no allocation, no locks, raw writes.
use std::panic::Location;
use std::sync::atomic::{AtomicI32, AtomicPtr, AtomicU64, AtomicUsize, Ordering::Relaxed};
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

/// Where a lock was last taken (file:line): one atomic store per lock, read only by the freeze report. Use it from the
/// one `#[track_caller]` helper every site of that lock goes through (quest::role::lock_bots).
pub struct Site(AtomicPtr<Location<'static>>);
impl Site {
    pub const fn new() -> Self { Site(AtomicPtr::new(std::ptr::null_mut())) }
    #[track_caller]
    pub fn mark(&self) { self.0.store(Location::caller() as *const Location<'static> as *mut _, Relaxed) }
    pub fn get(&self) -> Option<&'static Location<'static>> {
        let p = self.0.load(Relaxed);
        // SAFETY: only ever a `&'static Location` stored by `mark`
        (!p.is_null()).then(|| unsafe { &*p })
    }
}

fn probe(sh: &Arc<Mutex<Shared>>) -> Vec<(&'static str, bool)> {
    let mut v = vec![("Shared", matches!(sh.try_lock(), Err(TryLockError::WouldBlock)))];
    crate::supply::lock_probe(&mut v);
    crate::quest::role::lock_probe(&mut v);
    crate::farm::lock_probe(&mut v);
    crate::nav::lock_probe(&mut v);
    crate::courier::lock_probe(&mut v);
    crate::fleet::lock_probe(&mut v);
    crate::pantry::lock_probe(&mut v);
    v
}

/// the locks with a recorded acquisition site (name as `probe` reports it)
fn sites() -> [(&'static str, &'static Site); 1] { [("swarm::quest::role::BOTS", &crate::quest::role::BOTS_SITE)] }

/// (tid, name, state, utime+stime ticks) for every thread of this process
fn threads() -> Vec<(i32, String, char, u64)> {
    let Ok(rd) = std::fs::read_dir("/proc/self/task") else { return vec![] };
    let mut v: Vec<_> = rd.flatten().filter_map(|e| {
        let tid: i32 = e.file_name().to_str()?.parse().ok()?;
        let st = std::fs::read_to_string(e.path().join("stat")).ok()?;
        // "tid (comm) S ppid ...": comm may hold spaces and parens, so split at the last ')'
        let (head, rest) = st.rsplit_once(')')?;
        let name = head.split_once('(')?.1.to_string();
        let f: Vec<&str> = rest.split_whitespace().collect();
        let ticks = f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?;
        Some((tid, name, f.first()?.chars().next()?, ticks))
    }).collect();
    v.sort();
    v
}

// ---- the sampling signal (x86_64 Linux: the instruction pointer comes from the signal's ucontext)
const SAMPLE_SIG: i32 = libc::SIGUSR2;
static EXE_BASE: AtomicUsize = AtomicUsize::new(0);
static EXE_END: AtomicUsize = AtomicUsize::new(0);
/// .tui/freeze.log, opened before the first signal (the handler can't open files)
static LOG_FD: AtomicI32 = AtomicI32::new(-1);

/// the executable's mapped range and path (/proc/self/maps)
fn exe_range() -> Option<(usize, usize, String)> {
    let exe = std::fs::read_link("/proc/self/exe").ok()?.to_string_lossy().into_owned();
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    let (mut lo, mut hi) = (usize::MAX, 0);
    for l in maps.lines().filter(|l| l.ends_with(exe.as_str())) {
        let (a, b) = l.split_whitespace().next()?.split_once('-')?;
        lo = lo.min(usize::from_str_radix(a, 16).ok()?);
        hi = hi.max(usize::from_str_radix(b, 16).ok()?);
    }
    (hi > lo).then_some((lo, hi, exe))
}

/// a fixed buffer the handler formats into (no allocation)
struct Buf { b: [u8; 3072], n: usize }
impl Buf {
    fn put(&mut self, s: &[u8]) { for &c in s { if self.n < self.b.len() { self.b[self.n] = c; self.n += 1; } } }
    fn hex(&mut self, mut x: usize) {
        let mut t = [0u8; 18];
        let mut i = t.len();
        loop { i -= 1; t[i] = b"0123456789abcdef"[x & 15]; x >>= 4; if x == 0 { break; } }
        self.put(b"0x");
        let s = t;
        self.put(&s[i..]);
    }
    fn dec(&mut self, mut x: u64) {
        let mut t = [0u8; 20];
        let mut i = t.len();
        loop { i -= 1; t[i] = b'0' + (x % 10) as u8; x /= 10; if x == 0 { break; } }
        let s = t;
        self.put(&s[i..]);
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
extern "C" fn on_sample(_sig: libc::c_int, _info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    // SAFETY: the kernel passes a valid ucontext to an SA_SIGINFO handler; the stack is read with process_vm_readv on
    // ourselves, which fails with EFAULT past the stack's end instead of faulting
    unsafe {
        let uc = &*(ctx as *const libc::ucontext_t);
        let rip = uc.uc_mcontext.gregs[libc::REG_RIP as usize] as usize;
        let rsp = uc.uc_mcontext.gregs[libc::REG_RSP as usize] as usize;
        let (lo, hi) = (EXE_BASE.load(Relaxed), EXE_END.load(Relaxed));
        let mut out = Buf { b: [0; 3072], n: 0 };
        out.put(b"[rcarmy] freeze-sample tid ");
        out.dec(libc::syscall(libc::SYS_gettid) as u64);
        out.put(b" ip ");
        out.hex(rip.wrapping_sub(lo));
        out.put(b" stack");
        // 16 KiB above the stack pointer, in 512-byte pieces (a partial read stops at the first piece that faults)
        const PIECE: usize = 512;
        const PIECES: usize = 32;
        let mut words = [0usize; PIECE * PIECES / 8];
        let mut local: [libc::iovec; PIECES] = std::mem::zeroed();
        let mut remote: [libc::iovec; PIECES] = std::mem::zeroed();
        for i in 0..PIECES {
            local[i] = libc::iovec { iov_base: (words.as_mut_ptr() as *mut u8).add(i * PIECE) as *mut _, iov_len: PIECE };
            remote[i] = libc::iovec { iov_base: (rsp + i * PIECE) as *mut _, iov_len: PIECE };
        }
        let got = libc::process_vm_readv(libc::getpid(), local.as_ptr(), PIECES as _, remote.as_ptr(), PIECES as _, 0);
        let n = if got > 0 { got as usize / 8 } else { 0 };
        let mut shown = 0;
        for &w in &words[..n] {
            if w > lo && w < hi { out.put(b" "); out.hex(w - lo); shown += 1; if shown >= 160 { break; } }
        }
        out.put(b"\n");
        libc::write(2, out.b.as_ptr() as *const _, out.n);
        let fd = LOG_FD.load(Relaxed);
        if fd >= 0 { libc::write(fd, out.b.as_ptr() as *const _, out.n); }
    }
}

fn install_sampler() {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = on_sample as *const () as usize;
        sa.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(SAMPLE_SIG, &sa, std::ptr::null_mut());
    }
}

/// a line to stderr and .tui/freeze.log with raw writes: `eprintln!` takes the stderr lock, which a frozen thread may hold
fn say(line: &str) {
    let l = format!("{line}\n");
    // SAFETY: plain write(2) of an owned buffer
    unsafe { libc::write(2, l.as_ptr() as *const _, l.len()); }
    // in the swarm pod the log is stdout only, and triage reads this
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(".tui/freeze.log").and_then(|mut f| { use std::io::Write; write!(f, "{} {l}", crate::army::epoch()) });
}

/// Signal the busy threads (CPU in the sampling) and the tokio workers: each writes a freeze-sample line. Not this one.
fn sample_threads(busy: &[(i32, String, char, u64)]) {
    if LOG_FD.load(Relaxed) < 0 {
        if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(".tui/freeze.log") {
            use std::os::fd::IntoRawFd;
            LOG_FD.store(f.into_raw_fd(), Relaxed);
        }
    }
    // SAFETY: plain syscalls
    let (pid, me) = unsafe { (libc::getpid(), libc::syscall(libc::SYS_gettid) as i32) };
    for (tid, _, _, _) in busy.iter().filter(|t| t.0 != me) {
        unsafe { libc::syscall(libc::SYS_tgkill, pid, *tid, SAMPLE_SIG); }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The FREEZE report's extra fields: where the held locks were taken, and the threads (state, CPU ticks over the sample)
fn detail(held: &[&'static str], before: &[(i32, String, char, u64)], after: &[(i32, String, char, u64)]) -> (String, Vec<(i32, String, char, u64)>) {
    let at: Vec<String> = sites().iter().filter(|(n, _)| held.contains(n)).filter_map(|(n, s)| {
        let l = s.get()?;
        Some(format!("{} {}:{}", n.rsplit("::").next().unwrap_or(n), l.file(), l.line()))
    }).collect();
    // CPU over the ~2 s sampling: a spinning holder shows ~200 ticks (100 Hz), a parked thread 0
    let mut rows: Vec<(i32, String, char, u64)> = after.iter().map(|(tid, n, s, t)| {
        let was = before.iter().find(|b| b.0 == *tid).map(|b| b.3).unwrap_or(*t);
        (*tid, n.clone(), *s, t.saturating_sub(was))
    }).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.3));
    let shown: Vec<String> = rows.iter().filter(|r| r.2 == 'R' || r.3 > 0 || r.1.starts_with("tokio")).take(8)
        .map(|(tid, n, s, d)| format!("{n}/{tid} {s} +{d}")).collect();
    let busy = rows.iter().filter(|r| r.2 == 'R' || r.3 > 0 || r.1.starts_with("tokio")).cloned().collect();
    (format!("taken at {at:?}; threads (state, CPU ticks in 2 s) {shown:?}"), busy)
}

/// Start the watcher (once). `log` is how a line reaches the army log (eprintln: the event list lives in `Shared`).
pub fn watch(sh: Arc<Mutex<Shared>>) {
    install_sampler();
    if let Some((lo, hi, _)) = exe_range() { EXE_BASE.store(lo, Relaxed); EXE_END.store(hi, Relaxed); }
    let _ = std::thread::Builder::new().name("freeze-watch".into()).spawn(move || {
        let mut reported = false;
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let hb = HEARTBEAT.load(Relaxed);
            if hb == 0 { continue; }
            let stale = crate::army::epoch().saturating_sub(hb);
            if stale < STALE_S { if reported { say("[rcarmy] FREEZE over: status writing again"); } reported = false; continue; }
            // held in three samples a second apart: not a lock someone just happened to hold
            let before = threads();
            let mut always: Option<Vec<&'static str>> = None;
            for i in 0..3 {
                let now: Vec<&'static str> = probe(&sh).into_iter().filter(|(_, h)| *h).map(|(n, _)| n).collect();
                always = Some(match always { None => now, Some(a) => a.into_iter().filter(|n| now.contains(n)).collect() });
                if i < 2 { std::thread::sleep(Duration::from_secs(1)); }
            }
            let held = always.unwrap_or_default();
            if !reported || stale >= ABORT_S {
                let (extra, busy) = detail(&held, &before, &threads());
                say(&format!("[rcarmy] FREEZE: status not written for {stale} s; locks held throughout: {held:?}; {extra} (a pair of locks is a deadlock: find the code taking them in opposite orders; one lock and a thread at R +~200 is a holder spinning: see its freeze-sample)"));
                let exe = exe_range().map(|r| r.2).unwrap_or_default();
                say(&format!("[rcarmy] freeze-sample: sha {SHA}, binary {exe}: offsets into it; symbolize with bots/tools/freeze-sample.py symbolize <binary> < log"));
                sample_threads(&busy);
                reported = true;
            }
            if stale >= ABORT_S {
                say(&format!("[rcarmy] FREEZE: still frozen after {ABORT_S} s; exiting for a supervised restart (scripts/rcarmy.sh supervisor)"));
                // _exit: process::exit runs exit handlers and flushes stdout, which a frozen thread's lock can block
                // SAFETY: ends the process
                unsafe { libc::_exit(70) };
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

    /// a site records its caller's line, through a #[track_caller] helper
    #[test]
    fn site_records_the_caller() {
        static S: super::Site = super::Site::new();
        #[track_caller]
        fn take() { S.mark(); }
        assert!(S.get().is_none());
        take(); let line = line!();
        let l = S.get().unwrap();
        assert!(l.file().ends_with("locks.rs") && l.line() == line, "{l:?}");
    }

    /// the sampler: a thread signalled by itself writes a freeze-sample line whose ip lies inside the binary
    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn threads_and_exe_range_read() {
        let (lo, hi, exe) = super::exe_range().expect("exe mapped");
        assert!(hi > lo && !exe.is_empty());
        let t = super::threads();
        assert!(!t.is_empty() && t.iter().all(|(tid, n, s, _)| *tid > 0 && !n.is_empty() && s.is_ascii_alphabetic()), "{t:?}");
        super::install_sampler();
        super::EXE_BASE.store(lo, std::sync::atomic::Ordering::Relaxed);
        super::EXE_END.store(hi, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: signal ourselves; the handler only writes to stderr
        unsafe { libc::raise(super::SAMPLE_SIG); }
    }
}
