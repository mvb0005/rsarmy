//! The swarm pod's session keeper (src/keeper.rs): holds the bots' sockets while the army container is replaced.
//!   keeper [--socket /run/keeper/keeper.sock]
fn main() -> anyhow::Result<()> {
    let mut path = swarm::keeper::path().unwrap_or_else(|| "/run/keeper/keeper.sock".into());
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() { if a == "--socket" { path = it.next().expect("--socket needs a path"); } }
    if let Some(d) = std::path::Path::new(&path).parent() { std::fs::create_dir_all(d)?; }
    swarm::keeper::serve(&path)
}
