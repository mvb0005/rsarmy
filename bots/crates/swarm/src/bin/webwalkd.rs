//! The web-walking service (webwalk/remote.rs): renders trips for every army from one graph and one cache.
//!   webwalkd [--listen 0.0.0.0:7070] [--paths-url http://spectate-web:8899/paths]
//! The cache lives at $RSARMY_WEBWALK_CACHE (the pod's volume).
fn main() -> anyhow::Result<()> {
    let (mut listen, mut paths) = ("0.0.0.0:7070".to_string(), std::env::var("SPECTATE_PATHS_URL").ok());
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--listen" => listen = it.next().expect("--listen needs an address"),
            "--paths-url" => paths = it.next(),
            _ => anyhow::bail!("unknown arg {a}"),
        }
    }
    let svc = swarm::webwalk::service::Service::get().ok_or_else(|| anyhow::anyhow!("no webwalk data (bots/data/webwalk)"))?;
    let (renders, _, _, cached) = svc.counters();
    eprintln!("[webwalkd] graph {} loaded, {cached} cached renders ({renders} rendered)", svc.graph().version);
    swarm::webwalk::remote::serve(&listen, svc, paths.filter(|p| !p.is_empty()))
}
