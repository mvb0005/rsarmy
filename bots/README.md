# bots/: headless Rust bot swarm (Tier B)

Not created yet; phase 2 in `docs/ROADMAP.md`. Planned cargo workspace:

```
bots/
  Cargo.toml          [workspace]
  crates/rs-proto     buffers, bit access, ISAAC, RSA login, opcode/size tables, packet types
  crates/rs-world     minimal client-side world model built from server packets
  crates/rs-cache     (optional) cache reader: collision, names, transport graph
  crates/rs-brain     task state machines, scheduler, account manager
  crates/swarm        binary: spawn N bots, staggered login, metrics, control API
```

Constraints: never embed or run the Java client. One process hosts thousands of bots. Keep allocation
off the hot path. Every perf claim quotes both bot-process RSS/CPU **and** server tick time.
Protocol sources: `docs/PROTOCOL.md`. Shared target dir: the user has `~/.cargo-target` (check `~/.cargo/config.toml`).
