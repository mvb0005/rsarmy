# syntax=docker/dockerfile:1.6
# The bot army (rcarmy) as an image (docs/BOTS.md). Built by scripts/swarm.sh from a clean `git archive` of one commit
# (plus the generated web-walking data, which git ignores), so the image is that commit and nothing else.
# The binary bakes its data paths at compile time (CARGO_MANIFEST_DIR): building at /app/bots and shipping the data at
# /app/bots keeps them right. Runtime state (.tui/: status, control, metrics, roster, resume) is the pod's volume at
# /app/.tui (WORKDIR /app).
FROM rust:1.96-bookworm AS build
WORKDIR /app/bots
COPY bots/ /app/bots/
ARG RSARMY_SHA=unknown
ENV RSARMY_SHA=${RSARMY_SHA}
# profile `deploy` (bots/Cargo.toml): incremental and no LTO, so with the cached target dir a small change rebuilds in
# seconds (a one-file change took 62 s under `release`, 3.5 s under `deploy`, 2026-11-19)
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/bots/target,id=swarm-target \
    cargo build --profile deploy -p swarm --bin rcarmy --bin keeper --bin webwalkd && cp target/deploy/rcarmy target/deploy/keeper target/deploy/webwalkd /usr/local/bin/

FROM debian:bookworm-slim
# python3: the triage tools run inside the pod (kubectl exec swarm-0 -- python3 bots/tools/triage.py)
RUN apt-get update && apt-get install -y --no-install-recommends python3 ca-certificates && rm -rf /var/lib/apt/lists/*
# the baked paths are "<CARGO_MANIFEST_DIR>/../../data/…": ".." only resolves through a directory that exists
RUN mkdir -p /app/bots/crates/swarm
COPY --from=build /usr/local/bin/rcarmy /usr/local/bin/keeper /usr/local/bin/webwalkd /app/bots/target/release/
COPY bots/data /app/bots/data
COPY bots/keys /app/bots/keys
COPY bots/tools /app/bots/tools
# the spectate feed (a sidecar in the swarm pod) and the health check, on the pod's state
COPY scripts/spectate-feed.py scripts/rcarmy-health.py /app/scripts/
ARG RSARMY_SHA=unknown
LABEL rsarmy.sha=${RSARMY_SHA}
WORKDIR /app
ENTRYPOINT ["/app/bots/target/release/rcarmy"]
