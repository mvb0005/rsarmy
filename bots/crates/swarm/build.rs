// the binary's git sha (status.sha on every Bot, the "army up" line): which commit a group is running
fn git(args: &[&str]) -> Option<String> {
    std::process::Command::new("git").args(args).output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
fn main() {
    let sha = git(&["rev-parse", "--short=12", "HEAD"]).unwrap_or_else(|| std::env::var("RSARMY_SHA").unwrap_or_else(|_| "unknown".into()));
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    println!("cargo:rustc-env=RSARMY_SHA={sha}{}", if dirty { "-dirty" } else { "" });
    // re-run when HEAD moves: HEAD itself only says "ref: refs/heads/main", so watch the ref it names (and packed-refs);
    // watching .git/HEAD alone baked a stale sha into every build after the first (2026-11-19)
    for p in ["HEAD", "packed-refs"] { if let Some(f) = git(&["rev-parse", "--git-path", p]) { println!("cargo:rerun-if-changed={f}"); } }
    if let Some(r) = git(&["symbolic-ref", "-q", "HEAD"]) { if let Some(f) = git(&["rev-parse", "--git-path", &r]) { println!("cargo:rerun-if-changed={f}"); } }
    // a dirty tree changes without a commit: re-check on every build of a changed source file too
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-env-changed=RSARMY_SHA");
}
