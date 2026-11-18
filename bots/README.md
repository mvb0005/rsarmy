# bots/: headless Rust bot swarm (Tier B)

Phase 2 in `docs/ROADMAP.md`. Working today: `rs-proto` (protocol) and `swarm` (binary `rsbot`).

```
cargo test -p rs-proto                      # golden tests vs engine-produced fixtures
cargo run --release -p swarm --bin rsbot -- --user bot1 --pass botpass --secs 60 --tele 3222,3218 --walk 3226,3224
scripts/gen-protocol.sh   scripts/gen-fixtures.sh   # regenerate tables/fixtures after upstream merges
scripts/questbot-batch.sh --quest vampire --users qernest1,qernest2 --pass rsarmy-rc --port 43594 --web-port 8888 --jobs 2
```

Planned cargo workspace:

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
