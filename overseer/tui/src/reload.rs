//! Hot reload: when the TUI's sources change, rebuild in the background; when the binary changes, exec it in place
//! (same terminal, same view), so a running `scripts/tui` always shows the latest code without a restart.
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

pub struct Reloader {
    exe: PathBuf,
    exe_mtime: Option<SystemTime>,
    crate_dir: PathBuf,
    last_check: Instant,
    /// sources newest mtime that the last build attempt covered
    built_src: Option<SystemTime>,
    pub status: Arc<Mutex<Option<String>>>,
    building: Arc<Mutex<bool>>,
}

fn mtime(p: &Path) -> Option<SystemTime> { std::fs::metadata(p).and_then(|m| m.modified()).ok() }

fn newest_src(dir: &Path) -> Option<SystemTime> {
    let mut best = mtime(&dir.join("Cargo.toml"));
    for e in std::fs::read_dir(dir.join("src")).ok()?.flatten() {
        if let Some(t) = mtime(&e.path()) { best = best.max(Some(t)); }
    }
    best
}

impl Reloader {
    pub fn new(root: &Path) -> Self {
        let exe = std::env::current_exe().unwrap_or_default();
        let crate_dir = root.join("overseer/tui");
        let exe_mtime = mtime(&exe);
        Reloader { built_src: exe_mtime, exe, exe_mtime, crate_dir, last_check: Instant::now(), status: Default::default(), building: Default::default() }
    }

    /// Call often; returns the new binary's path when it is time to exec it.
    pub fn poll(&mut self) -> Option<PathBuf> {
        if self.last_check.elapsed() < Duration::from_secs(2) { return None; }
        self.last_check = Instant::now();
        if *self.building.lock().unwrap() { return None; }
        // a new binary that has been stable for a second
        if let Some(t) = mtime(&self.exe) {
            if Some(t) != self.exe_mtime && t.elapsed().map(|e| e > Duration::from_secs(1)).unwrap_or(false) { return Some(self.exe.clone()); }
        }
        // sources newer than the last build → rebuild in the background
        let src = newest_src(&self.crate_dir);
        if src.is_some() && src > self.built_src {
            self.built_src = src;
            *self.building.lock().unwrap() = true;
            *self.status.lock().unwrap() = Some("TUI sources changed: rebuilding…".into());
            let (dir, building, status) = (self.crate_dir.clone(), self.building.clone(), self.status.clone());
            std::thread::spawn(move || {
                let out = std::process::Command::new("cargo").args(["build", "--release", "--quiet"]).current_dir(&dir)
                    .stdin(std::process::Stdio::null()).output();
                let msg = match out {
                    Ok(o) if o.status.success() => None,
                    Ok(o) => Some(format!("TUI rebuild failed: {}", String::from_utf8_lossy(&o.stderr).lines().find(|l| l.starts_with("error")).unwrap_or("see cargo build"))),
                    Err(e) => Some(format!("TUI rebuild failed: {e}")),
                };
                *status.lock().unwrap() = msg;
                *building.lock().unwrap() = false;
            });
        }
        None
    }
}

/// Replace this process with `exe`, keeping the terminal (raw mode + alternate screen stay on; the new process
/// re-inits them) and passing the current view along.
pub fn exec(exe: &Path, args: &[String]) -> std::io::Error {
    std::process::Command::new(exe).args(args).exec()
}
