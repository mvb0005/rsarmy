# Slice 7: one supervisor and job specs

**Goal:** one session loop for every bot: guards in one fixed order, then the role. Roles are specs over tasks.
All task and role state rebuilds from `World` + `Shared` within seconds of a keeper resume.

## Scope
**Deletes:**
- the job-specific body of `rcarmy.rs session()` (~600 lines, L151–750): its `if job == …` chains and per-item
  counters (moved in slice 5);
- `fleet::think` (~300 lines) and its parallel copies of the watchdogs, wield, events and death handling;
- `Exec::set` (the slice-2 shim);
- role ownership statics (table below).

**Keeps:**
- the session transport (frames, flush, login gate, keeper handover, hot reload);
- the travelling fast path (a bot on a Travel timeline only advances it; the full think runs every 3 s);
- think-on-frame while trading (tick-perfect trading).

## Guards: one order, written down
Today the two loops run these in different orders, and some only in one. The order below is the merged one. Where
they differ today, the winner is noted.

| # | guard | today in | rule |
|---|---|---|---|
| 1 | logged out / server LOGOUT | session | end the session |
| 2 | hot-reload handover at a quiet moment | session | before anything sends |
| 3 | paused / shutdown | session | |
| 4 | no position yet (20 s grace) | session | |
| 5 | session livelock ladder (slice 2, step 5) | session (applies to fleet too) | |
| 6 | trade-window guard: nothing but the trade sends while a window is open; drop interruptible steps | both (fleet: `exec.set(vec![])`) | merged as `preempt("trade")` |
| 7 | watchdogs: trade window 20 s, interface/chat 30 s | both, duplicated | one copy |
| 8 | random events + mime/cube stage (`EventCtl`) | both | one copy |
| 9 | death (respawn handling, the nav death map) | both, different | fleet's "only deaths on the road block roads" rule wins |
| 10 | teleported / stranded recovery | session only (`recovery.rs`: `rec_*` routes to the Wizards' Tower, the RC army's home) | the destination comes from the role spec: the RC family keeps `rec_*`; every other family web-walks (`Travel`) to its own site or desk. Never send a fleet bot to the tower |
| 11 | survival: eat / escape (`quest::survive`, `courier::tick`'s eater) | split | one guard; any role whose limits set `food_min` |
| 12 | trade requests → desk routing | both | desk.rs only (slice 5) |
| 13 | wield tool | both | one copy; from the role spec's tool |
| 14 | role desk ticks (owner/partner) | both | desk.rs, from the spec's desks |
| 15 | planner: the role's next goal → errand/gather/process steps | both | |
| 16 | exec tick → outcome routed to the owning task (StepId) | both | |
| 17 | chat dismiss (no Dialog owns the chat, 1.2 s) | both | one copy |

Guards are `fn(&mut Ctx) -> Flow` (Continue | Handled | End), in a static array. The order is a test fixture:
changing it fails a test that names the reason.

## Role specs (`bots/data/jobs.json`)
Scope option (a) is recommended (TOOLKIT.md decisions): data for gather, craft and delivery jobs, Rust for unique
roles.
```json
{ "Woodcutter": { "family": "fleet", "goal": {"Level": ["woodcutting", 99]},
    "gather": {"stat": "woodcutting", "tier_by_level": true, "full": {"Process": "fletch_best"}},
    "tool": "best_axe", "limits": {"risk": 120, "food_min": 0, "bank_non_essentials": true},
    "draftable_to": ["Hauler", "Cutler", "Smith"] },
  "Carrier": { "family": "courier", "goal": {"Level": ["magic", 50]}, "then": {"Deliver": "shipments"},
    "limits": {"risk": 40, "rune_batch": 100, "food_min": 4, "bank_to_bank": true} },
  "Crafter": { "family": "rc", "rust": "army::crafter" } }
```
A spec's `goal` is handed to the planner (slice 4). `gather`, `process` and `desks` configure tasks (slices 1, 5,
6). `rust` names a role function for the few that stay code. The fleet's allocator (`rebalance`, `assign_job`,
`best_site`, `draft`) stays Rust, but reads the specs instead of matching on `Job`.

## State that a reload drops: where each static goes
130 `static` items exist in `bots/crates/swarm/src` (grep 2026-11-21). They fall into four classes. The implementer
produces the complete table in the PR, using `bots/tools/lock-order.py` for the locks.

| class | examples | destination |
|---|---|---|
| metrics and profiling | LINK/YIELD `AGG`, `LAST`, `THINK_NS`, `FRAME_NS`, `PROF` | stay (process-local by design) |
| caches that rebuild | `GRAPH`, `SITES`, `ALTAR_QUEUE`, `CACHE`, `SEARCH` | stay |
| knowledge | `SHORT`, `TOOL_OUT`, `NURMOF_OUT`, `SHOP_OUT`, `ZAFF_TRIED`, `BAD_TAKES`, `BAD_NPCS`, `UNREACHABLE` | `Shared.known` (slice 3) |
| ownership and role state | `COURIER_GOAL` (army), `STAGE_OWNER`/`COLLECTOR` (body), `DRAFT`/`GUESTS`/`COIN_ASK`/`BAR_ASK` (quest/role), `HOLDING`/`BOOK` (supply), `ASSIGN`/`CLAIMS` (farm), `HUB_IRON` (courier), `HOLD` (guards) | `Shared` + the reload snapshot |

The audit's example: `COURIER_GOAL` reset on every reload and sent the courier on a ~200-tile round trip.

**Principle:** after a keeper resume, a bot's next think re-derives its step from `World` + `Shared`. A test
snapshots a mid-trip `Shared`, round-trips it, and asserts identical next plans for a sample of roles.

## Migration
1. The guard array runs inside `session()` for the RC jobs, behaviour-identical (shadow mode: it logs decisions and
   diffs them against the old path for one deploy).
2. Fleet jobs leave `fleet::think` for the guard array, one family at a time (gatherers, then desks, then
   thieves/cooks).
3. Ownership statics move to `Shared`, one file per PR.
4. `jobs.json`. The RC family goes last.

## Tests
- Guard order fixture.
- Reload round-trip, next-plan equality.
- The existing `fleet_*`, `body_plan`, and `manor_pockets` tests unchanged.

## Live acceptance
- `session()` ≤ ~150 lines of transport + guard dispatch.
- `fleet::think` gone.
- A deploy mid-shift loses no ownership: no courier round trip, no desk re-pick storm. Count `desk … picked` lines
  in the 60 s after a deploy, against before.
- xph.py and Runelord `xph_60m` within noise. Thinks/s CPU (`PROF` line) no higher.

## Risks and rollback
- **The largest refactor; every bot passes through it.** Shadow mode first, then one family per deploy. Revert by
  image.

## Open questions (unverified)
- Should rcarmy keep the `swarm-wood` / `swarm-rc` / `swarm` split as specs' `pod` field, or stay a control-file
  matter?
