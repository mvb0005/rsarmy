# Decisions (ADR log)

Append-only. Format: date, decision, why, how to reverse.

## 2026-11-14: Base on LostCity (2004Scape) Engine-TS + Content + Client-TS
- Why: open source (MIT), actively maintained, and already used by the user (`~/osrs/Server`, rev 225).
  It ships a browser client (ideal for MBP oversight) and a full server we can modify at both the
  script and engine level. OSRS-era stacks (RSMod + RuneLite) were considered: the protocol is
  heavier and obfuscated per revision, and the client is Java-only. That's a worse fit for headless bots.
- Reverse: high cost, since everything protocol-specific gets redone.

## 2026-11-14: Revision 274 (Nov 23 2004), not 225
- Why: on 2026-11-14, upstream `274` branches were the most active stable ones (engine commit
  2026-11-11), while `225` engine was last touched 2026-02-23. `289` / `377` are marked WIP.
  The user's earlier checkout was 225. **Confirmed by the user 2026-11-14.**
- Reverse: cheap now (re-clone at another branch via `REV=225 scripts/bootstrap.sh`). It gets
  expensive once `rs-proto` exists, because opcodes and sizes differ per revision.

## 2026-11-14: Everything runs in a dedicated minikube profile `rsarmy`
- Why: the user's requirement. A separate profile keeps it isolated from the existing `minikube`
  profile that hosts the user's MTG site.
- Reverse: the manifests are plain kustomize, so moving to k3s or a real cluster later is cheap.

## 2026-11-14: Bots are headless Rust protocol clients; Java client never used for bots
- Why: the user's hard constraint, and the efficiency goal. An in-engine agent tier stays available for load tests.

## 2026-11-14: Measure before rewriting the server in Rust
- Why: the expected bottleneck is the per-world tick. Engine-TS's actual limits are unknown until phase 1.
