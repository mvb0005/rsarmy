//! Background probes. Each probe runs on its own thread, never blocks the render loop,
//! and treats "source missing" as a normal state. Read-only: never changes kube context
//! or minikube profiles (only `-p rsarmy` / `profile list` / `--context rsarmy`).

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const HIST: usize = 120;

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub name: String,
    pub status: String,
}

#[derive(Clone, Debug, Default)]
pub struct Cluster {
    pub checked: bool,
    pub error: Option<String>,
    pub profiles: Vec<Profile>,
    pub current_context: String,
}

impl Cluster {
    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.name == name)
    }
    pub fn rsarmy_up(&self) -> bool {
        self.profile("rsarmy").map(|p| is_ok_status(&p.status)).unwrap_or(false)
    }
}

pub fn is_ok_status(s: &str) -> bool {
    matches!(s, "OK" | "Running")
}

#[derive(Clone, Debug, Default)]
pub struct Pod {
    pub name: String,
    pub phase: String,
    pub ready: String,
    pub restarts: i64,
    pub age: String,
}

#[derive(Clone, Debug, Default)]
pub struct Pods {
    pub checked: bool,
    pub error: Option<String>,
    pub pods: Vec<Pod>,
}

#[derive(Clone, Debug)]
pub struct Port {
    pub label: String,
    #[allow(dead_code)]
    pub addr: String,
    pub open: Option<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub name: String,
    pub url: String,
    pub up: bool,
    pub error: Option<String>,
    pub players: Option<f64>,
    pub npcs: Option<f64>,
    /// Average tick ms over the last scrape interval (None if tick metrics are off).
    pub tick_ms: Option<f64>,
    pub tick_metrics_on: bool,
    pub lag_ms: Option<f64>,
    pub rss_mb: Option<f64>,
    pub heap_mb: Option<f64>,
    pub cpu_pct: Option<f64>,
    pub tick_hist: VecDeque<f64>,
    pub player_hist: VecDeque<f64>,
    prev: Option<(Instant, f64, f64, f64)>, // (when, cycle_sum, cycle_count, cpu_seconds)
}

#[derive(Clone, Debug, Default)]
pub struct Repo {
    pub name: String,
    pub branch: String,
    pub sha: String,
    pub pin: Option<String>,
    pub dirty: usize,
    pub missing: bool,
}

#[derive(Default)]
pub struct State {
    pub cluster: Cluster,
    pub pods: Pods,
    pub ports: Vec<Port>,
    pub worlds: Vec<World>,
    pub repos: Vec<Repo>,
}

pub type Shared = Arc<Mutex<State>>;

fn run(cmd: &str, args: &[&str], secs: u32) -> Result<String, String> {
    let mut full = vec![secs.to_string(), cmd.to_string()];
    full.extend(args.iter().map(|s| s.to_string()));
    match Command::new("timeout").args(&full).output() {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).into_owned()),
        Ok(o) => {
            let code = o.status.code().unwrap_or(-1);
            let err = String::from_utf8_lossy(&o.stderr);
            let line = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
            // minikube exits non-zero when some profile is stopped but still prints JSON
            let out = String::from_utf8_lossy(&o.stdout).into_owned();
            if !out.trim().is_empty() && cmd == "minikube" {
                return Ok(out);
            }
            if code == 124 {
                Err(format!("{cmd}: timed out"))
            } else {
                Err(format!("{cmd}: {}", if line.is_empty() { format!("exit {code}") } else { truncate(line, 80) }))
            }
        }
        Err(e) => Err(format!("{cmd}: {e}")),
    }
}

pub fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

fn spawn_loop(every: Duration, mut f: impl FnMut() + Send + 'static) {
    thread::spawn(move || loop {
        f();
        thread::sleep(every);
    });
}

pub fn start(root: PathBuf, shared: Shared) {
    // cluster: slow command, poll rarely
    {
        let s = shared.clone();
        spawn_loop(Duration::from_secs(20), move || {
            let mut c = Cluster { checked: true, ..Default::default() };
            match run("minikube", &["profile", "list", "-o", "json"], 20) {
                Ok(out) => match serde_json::from_str::<serde_json::Value>(&out) {
                    Ok(v) => {
                        for key in ["valid", "invalid"] {
                            if let Some(arr) = v.get(key).and_then(|a| a.as_array()) {
                                for p in arr {
                                    let name = p.get("Name").and_then(|x| x.as_str()).unwrap_or("?").to_string();
                                    let status = if key == "invalid" {
                                        "Invalid".to_string()
                                    } else {
                                        p.get("Status").and_then(|x| x.as_str()).unwrap_or("?").to_string()
                                    };
                                    c.profiles.push(Profile { name, status });
                                }
                            }
                        }
                    }
                    Err(e) => c.error = Some(format!("minikube json: {e}")),
                },
                Err(e) => c.error = Some(e),
            }
            c.current_context = run("kubectl", &["config", "current-context"], 5)
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|_| "?".into());
            s.lock().unwrap().cluster = c;
        });
    }

    // pods in namespace rsarmy, only when the profile is up
    {
        let s = shared.clone();
        spawn_loop(Duration::from_secs(5), move || {
            let up = s.lock().unwrap().cluster.rsarmy_up();
            let mut p = Pods { checked: true, ..Default::default() };
            if !up {
                s.lock().unwrap().pods = p;
                return;
            }
            match run(
                "kubectl",
                &["--context", "rsarmy", "--request-timeout=3s", "-n", "rsarmy", "get", "pods", "-o", "json"],
                6,
            ) {
                Ok(out) => match serde_json::from_str::<serde_json::Value>(&out) {
                    Ok(v) => p.pods = parse_pods(&v),
                    Err(e) => p.error = Some(format!("pods json: {e}")),
                },
                Err(e) => p.error = Some(e),
            }
            s.lock().unwrap().pods = p;
        });
    }

    // port probes
    {
        let s = shared.clone();
        let targets: Vec<(String, String)> = vec![
            ("web".into(), "127.0.0.1:8888".into()),
            ("game".into(), "127.0.0.1:43594".into()),
            ("mgmt".into(), "127.0.0.1:8898".into()),
            ("bridge".into(), "127.0.0.1:8899".into()),
            ("ts:web".into(), "100.123.76.47:8888".into()),
        ];
        {
            let mut st = s.lock().unwrap();
            st.ports = targets
                .iter()
                .map(|(l, a)| Port { label: l.clone(), addr: a.clone(), open: None })
                .collect();
        }
        spawn_loop(Duration::from_secs(2), move || {
            let res: Vec<Port> = targets
                .iter()
                .map(|(l, a)| Port { label: l.clone(), addr: a.clone(), open: Some(tcp_open(a)) })
                .collect();
            s.lock().unwrap().ports = res;
        });
    }

    // prometheus scrape targets
    {
        let s = shared.clone();
        let targets = load_targets(&root);
        {
            let mut st = s.lock().unwrap();
            st.worlds = targets
                .iter()
                .map(|(n, u)| World { name: n.clone(), url: u.clone(), ..Default::default() })
                .collect();
        }
        spawn_loop(Duration::from_secs(2), move || {
            // auto-discover in-cluster world pods; scrape them via the API server's pod proxy
            // (mgmt 8898 is deliberately not exposed as a NodePort, see infra/k8s/base/world.yaml)
            {
                let mut st = s.lock().unwrap();
                let live: Vec<String> = st
                    .pods
                    .pods
                    .iter()
                    .filter(|p| p.name.starts_with("world") && p.phase == "Running")
                    .map(|p| format!("kube://{}", p.name))
                    .collect();
                st.worlds.retain(|w| !w.url.starts_with("kube://") || live.contains(&w.url));
                for u in live {
                    if !st.worlds.iter().any(|w| w.url == u) {
                        let name = u.trim_start_matches("kube://").to_string();
                        st.worlds.push(World { name, url: u, ..Default::default() });
                    }
                }
            }
            let urls: Vec<String> = s.lock().unwrap().worlds.iter().map(|w| w.url.clone()).collect();
            for url in urls {
                let res = match url.strip_prefix("kube://") {
                    Some(pod) => run(
                        "kubectl",
                        &[
                            "--context",
                            "rsarmy",
                            "--request-timeout=3s",
                            "get",
                            "--raw",
                            &format!("/api/v1/namespaces/rsarmy/pods/{pod}:8898/proxy/prometheus"),
                        ],
                        5,
                    ),
                    None => http_get(&url),
                };
                let mut st = s.lock().unwrap();
                if let Some(w) = st.worlds.iter_mut().find(|w| w.url == url) {
                    update_world(w, res);
                }
            }
        });
    }

    // git sub-repos vs pins.lock
    {
        let s = shared.clone();
        spawn_loop(Duration::from_secs(15), move || {
            let pins = read_pins(&root.join("pins.lock"));
            let repos = [
                ("server", root.join("server")),
                ("engine", root.join("server/engine")),
                ("content", root.join("server/content")),
                ("webclient", root.join("server/webclient")),
            ];
            let out: Vec<Repo> = repos
                .iter()
                .map(|(name, path)| git_repo(name, path, pins.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())))
                .collect();
            s.lock().unwrap().repos = out;
        });
    }
}

fn parse_pods(v: &serde_json::Value) -> Vec<Pod> {
    let mut out = vec![];
    let Some(items) = v.get("items").and_then(|i| i.as_array()) else { return out };
    for it in items {
        let name = it.pointer("/metadata/name").and_then(|x| x.as_str()).unwrap_or("?").to_string();
        let mut phase = it.pointer("/status/phase").and_then(|x| x.as_str()).unwrap_or("?").to_string();
        if it.pointer("/metadata/deletionTimestamp").is_some() {
            phase = "Terminating".into();
        }
        let statuses = it.pointer("/status/containerStatuses").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let total = it.pointer("/spec/containers").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
        let ready = statuses.iter().filter(|c| c.get("ready").and_then(|r| r.as_bool()) == Some(true)).count();
        let restarts: i64 = statuses.iter().filter_map(|c| c.get("restartCount").and_then(|r| r.as_i64())).sum();
        // surface waiting reasons like CrashLoopBackOff / ImagePullBackOff
        for c in &statuses {
            if let Some(r) = c.pointer("/state/waiting/reason").and_then(|x| x.as_str()) {
                phase = r.to_string();
            }
        }
        let age = it
            .pointer("/status/startTime")
            .and_then(|x| x.as_str())
            .and_then(age_from_rfc3339)
            .unwrap_or_else(|| "-".into());
        out.push(Pod { name, phase, ready: format!("{ready}/{total}"), restarts, age });
    }
    out
}

/// Minimal RFC3339 (UTC, "2026-11-14T01:02:03Z") → age string. No chrono dependency.
fn age_from_rfc3339(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    // days from civil (Howard Hinnant)
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let t = days * 86400 + h * 3600 + mi * 60 + se;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(fmt_age((now - t).max(0)))
}

pub fn fmt_age(secs: i64) -> String {
    match secs {
        s if s < 60 => format!("{s}s"),
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86400 => format!("{}h{}m", s / 3600, (s % 3600) / 60),
        s => format!("{}d{}h", s / 86400, (s % 86400) / 3600),
    }
}

fn tcp_open(addr: &str) -> bool {
    let Ok(mut it) = addr.to_socket_addrs() else { return false };
    let Some(sa) = it.next() else { return false };
    TcpStream::connect_timeout(&sa, Duration::from_millis(300)).is_ok()
}

/// Scrape targets: `.tui/targets` (lines: `name url`), else env RSARMY_TUI_TARGETS
/// (`name=url,name=url`), else the local engine's management port.
fn load_targets(root: &Path) -> Vec<(String, String)> {
    if let Ok(txt) = std::fs::read_to_string(root.join(".tui/targets")) {
        let t: Vec<_> = txt
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut p = l.split_whitespace();
                Some((p.next()?.to_string(), p.next()?.to_string()))
            })
            .collect();
        if !t.is_empty() {
            return t;
        }
    }
    if let Ok(env) = std::env::var("RSARMY_TUI_TARGETS") {
        let t: Vec<_> = env
            .split(',')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect();
        if !t.is_empty() {
            return t;
        }
    }
    vec![("local".into(), "http://127.0.0.1:8898/prometheus".into())]
}

fn http_get(url: &str) -> Result<String, String> {
    let rest = url.strip_prefix("http://").ok_or("only http:// supported")?;
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let hp = if hostport.contains(':') { hostport.to_string() } else { format!("{hostport}:80") };
    let sa: SocketAddr = hp.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no addr")?;
    let mut s = TcpStream::connect_timeout(&sa, Duration::from_millis(500)).map_err(|_| "unreachable".to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok();
    s.set_write_timeout(Some(Duration::from_secs(2))).ok();
    write!(s, "GET {path} HTTP/1.0\r\nHost: {hostport}\r\nConnection: close\r\n\r\n").map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let txt = String::from_utf8_lossy(&buf).into_owned();
    let (head, body) = txt.split_once("\r\n\r\n").ok_or("bad http response")?;
    let status = head.lines().next().unwrap_or("");
    if !status.contains(" 200") {
        return Err(truncate(status, 40));
    }
    Ok(body.to_string())
}

fn metric(body: &str, name: &str) -> Option<f64> {
    // sums across label sets; matches `name ` or `name{`
    let mut total = None;
    for l in body.lines() {
        if l.starts_with('#') {
            continue;
        }
        let Some(rest) = l.strip_prefix(name) else { continue };
        let val = if rest.starts_with(' ') {
            rest.trim()
        } else if rest.starts_with('{') {
            rest.rsplit_once('}').map(|(_, v)| v.trim()).unwrap_or("")
        } else {
            continue;
        };
        if let Some(v) = val.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()) {
            *total.get_or_insert(0.0) += v;
        }
    }
    total
}

fn push(h: &mut VecDeque<f64>, v: f64) {
    if h.len() >= HIST {
        h.pop_front();
    }
    h.push_back(v);
}

fn update_world(w: &mut World, res: Result<String, String>) {
    match res {
        Err(e) => {
            w.up = false;
            w.error = Some(e);
            w.prev = None;
            w.tick_ms = None;
            w.cpu_pct = None;
        }
        Ok(body) => {
            w.up = true;
            w.error = None;
            let count = metric(&body, "lostcity_cycle_ms_count").unwrap_or(0.0);
            let sum = metric(&body, "lostcity_cycle_ms_sum").unwrap_or(0.0);
            let cpu = metric(&body, "process_cpu_seconds_total").unwrap_or(0.0);
            w.tick_metrics_on = count > 0.0;
            w.players = metric(&body, "lostcity_active_players").filter(|_| w.tick_metrics_on);
            w.npcs = metric(&body, "lostcity_active_npcs").filter(|_| w.tick_metrics_on);
            w.lag_ms = metric(&body, "nodejs_eventloop_lag_seconds").map(|s| s * 1000.0);
            w.rss_mb = metric(&body, "process_resident_memory_bytes").map(|b| b / 1048576.0);
            w.heap_mb = metric(&body, "nodejs_heap_size_used_bytes").map(|b| b / 1048576.0);
            let now = Instant::now();
            if let Some((t0, s0, c0, cpu0)) = w.prev {
                let dc = count - c0;
                if dc > 0.0 {
                    let ms = (sum - s0) / dc;
                    w.tick_ms = Some(ms);
                    push(&mut w.tick_hist, ms);
                }
                let dt = now.duration_since(t0).as_secs_f64();
                if dt > 0.0 {
                    w.cpu_pct = Some(((cpu - cpu0) / dt * 100.0).max(0.0));
                }
            }
            if let Some(p) = w.players {
                push(&mut w.player_hist, p);
            }
            w.prev = Some((now, sum, count, cpu));
        }
    }
}

fn read_pins(path: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

fn git_repo(name: &str, path: &Path, pin: Option<String>) -> Repo {
    let p = path.to_string_lossy().to_string();
    let g = |args: &[&str]| {
        let mut a = vec!["-C", p.as_str()];
        a.extend_from_slice(args);
        run("git", &a, 5).map(|s| s.trim().to_string())
    };
    let Ok(sha) = g(&["rev-parse", "HEAD"]) else {
        return Repo { name: name.into(), missing: true, pin, ..Default::default() };
    };
    let branch = g(&["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
    let dirty = g(&["status", "--porcelain", "--untracked-files=no"]).map(|s| s.lines().count()).unwrap_or(0);
    Repo { name: name.into(), branch, sha, pin, dirty, missing: false }
}

pub fn host_stats() -> (String, f64, f64) {
    let load = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().next().map(str::to_string))
        .unwrap_or_else(|| "?".into());
    let mi = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kb = |k: &str| {
        mi.lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let total = kb("MemTotal:") / 1048576.0;
    let avail = kb("MemAvailable:") / 1048576.0;
    (load, total - avail, total)
}
