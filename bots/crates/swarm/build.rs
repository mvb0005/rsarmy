// the binary's git sha (status.sha on every Bot, the "army up" line): which commit a group is running
fn main() {
    let sha = std::process::Command::new("git").args(["rev-parse", "--short=12", "HEAD"]).output().ok()
        .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| std::env::var("RSARMY_SHA").unwrap_or_else(|_| "unknown".into()));
    let dirty = std::process::Command::new("git").args(["status", "--porcelain", "--untracked-files=no"]).output().ok()
        .is_some_and(|o| !o.stdout.is_empty());
    println!("cargo:rustc-env=RSARMY_SHA={sha}{}", if dirty { "-dirty" } else { "" });
    println!("cargo:rerun-if-changed=../../../.git/HEAD");
    println!("cargo:rerun-if-env-changed=RSARMY_SHA");
}
