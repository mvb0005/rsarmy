# Slice 4: the step contract

**Goal:** every unit of work a task hands to the executor is a **Step** with an identity, a prediction, and an
expected effect. The executor credits Done/Fail/Preempted to the step that owns them. Every step logs predicted
against actual. One fallback ladder applies per step. It turns the planner's static costs (slice 3) into measured
ones, and it is the measuring stick slices 5–7 are judged with.

## Why it matters (it follows the planner, by the user's choice of order)
- **Attribution.** Slice 1's fish YIELD counted ~1 load a minute against ~29 desk trades: `fleet::think` replaces the
  exec queue (food drop, interrupts, desk hand-offs), and the next Done or Fail belongs to someone else. Today the
  owner can't tell its step from a stranger's.
- **Cycle time.** Planner costs are cycles (load, travel, empty), not ops. A cycle is a chain of steps, so it needs
  step identity.
- **The first-send gate.** It is still live. LINK on 2026-11-21 shows the stillness gate at `gate 2.13–2.32f` for
  `op_loc` and `op_npc`, the same ~2 ticks per click the 2026-11-17 audit measured (finding 1, target ≈ 0). The
  contract makes "first send at once, gate only resends" a property of every step, not of each Action arm.
- **Calibrating the planner.** Slice 3 plans on static costs and judges progress from World. This slice adds the
  measured per-source CYCLE costs it switches to, and `errand diff` to show what that changes.

## Scope
**Deletes or replaces:**
- the ad-hoc `exec.set(vec![...])` calls that interrupt silently (they become `Exec::preempt(reason)`);
- `exec.livelock()`'s private ladder (it becomes the per-step ladder below);
- the stillness check before a **first** send in the `OpLoc`, `OpNpc`, `TakeObj`, `Shop`, `Bank` arms (exec.rs);
- the gather `State.started` bookkeeping (it becomes the step record).

**Keeps:** `Action` as the only executor vocabulary; `sched::Timeline` for Travel; the typed `Fail`.

## Types
```rust
// swarm::step
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct StepId(pub u64);  // per session, monotonic

pub struct Step {
    pub owner: &'static str,        // the task: "gather", "trade", "errand", "quest:<id>", "role:<job>"
    pub kind: &'static str,         // metrics key within the owner: "wc", "bank", "buy", "travel", "talk"
    pub label: String,              // human text (status, `errand why`)
    pub actions: Vec<Action>,       // run in order by Exec
    pub predict: Option<Predict>,   // None = unmeasured (logged as such, never fails on time)
    pub expect: Vec<Expect>,        // the observable effects that mean "it worked"
}
pub struct Predict { pub ticks: u32, pub slack: u32 }  // fallback starts at ticks + slack
pub enum Expect {
    Inv { obj: u16, delta: i32 },   // ±n of obj in the pack (noted objs are their own id)
    Bank { obj: u16, delta: i32 },
    Xp { stat: u8, at_least: u32 },
    At(Goal),                       // webwalk goal reached
    Varp { id: u16, value: i32 },
    Cond(Cond),                     // escape hatch: anything exec can already evaluate
}

pub enum Outcome { Done { id: StepId, ticks: u64 }, Failed { id: StepId, fail: Fail }, Preempted { id: StepId, by: &'static str } }

impl Exec {
    pub fn run(&mut self, w: &World, step: Step) -> StepId;  // replaces set() for task-owned work
    pub fn preempt(&mut self, by: &'static str);                 // interrupts: the current step reports Preempted
    pub fn outcome(&mut self) -> Option<Outcome>;                // drained by the supervisor, routed to the owner
}
```
`Exec::set` stays until slice 7 as a shim that wraps its actions in an anonymous step; slice 7 removes it.

**Done means the expectations hold.** An action chain that finishes without its `expect` deltas is `Failed`, with
`kind = NoEffect`. This is desk.rs's "success is the items, not the window", made general.

## The per-step fallback ladder (one place, every step)
Frame-based (audit finding 2): `World.frames`, not wall time, for everything on the primary path.
1. **Primary:** the first packet goes on the frame the step starts. No stillness gate. The server paths to locs and
   npcs itself.
2. **Resend:** only once the step is clearly dead. That means past `predict.ticks + slack`, no movement and no
   expected delta for `STALL_F` frames, at most every `RESEND_F`, and `MAX_RESENDS` times. These are the `sched.rs`
   constants, shared.
3. **Re-plan:** the step fails (`kind = Stalled`); its owner re-plans from the real World.
4. **Owner budget:** N failures of one `(owner, kind)` in a row mark that kind stuck for this bot. That is the
   quester's MAX_FAILS idea, made generic, and the owner picks a different alternative (another source, another
   site).
5. **Session ladder (supervisor):** no expected delta from any step for 5 min → preempt and drop plans; 10 min →
   relog; a second time within an hour → park and alert. This is `exec.livelock()`'s rule, unchanged in numbers.

## Control plane
- `Progressing` and `Degraded` conditions are computed from step outcomes.
- `triage.py --source events` reads the Bot Events next to the logs until both agree
  (`toolkit/control-plane.md`).

## Measurement
- **`STEP` lines,** once a minute per `(owner, kind)`, like LINK:
  `STEP gather/wc: n 812 · done 790 failed 18 preempted 4 · predicted p50 7t · actual p50 8t p90 15t · ratio 1.12`
- **`CYCLE` lines,** once a minute per `(owner, source)`: one cycle = the steps from one "pack emptied" to the next.
  `CYCLE gather/wc 1281: n 31 · items 27/cycle · p50 412t · 236 items/h per bot`. This is the number the planner
  costs sources with (slice 2 stores it).
- **The per-bot ring buffer** of the last 50 outcomes goes into `/status` (`steps: [...]`). That feeds `errand why`,
  triage briefs and spectate.

## Migration
1. Add `step.rs` and `Exec::run`/`preempt`/`outcome` beside `set`.
2. **Gather** moves onto `run`. Then check: YIELD fish `n` within 10% of the fish desk's trade count.
3. Every `exec.set` that interrupts becomes `preempt("<why>")`. Grep `exec.set(` in `fleet.rs` and `rcarmy.rs`;
   each one is listed in the PR.
4. Remove the first-send stillness gate per arm (op_loc, op_npc, take_obj, shop, bank). One arm per deploy, each
   checked on LINK.
5. The RC miners (`army::mine_plan`) go onto `task::gather` with step ids, in a separate deploy on `swarm-rc`.
6. **The planner switches to measured costs.** `task::errand`'s `PlanStep`s run as `step::Step`s (their `Check`
   becomes `Expect`). `known.cycle(source)` (slice 2) fills from CYCLE lines, and the planner prefers
   `cost: measured`. Before the switch, `errand diff --fleet` replays every live goal of the last hour on static and
   measured costs and lists each one whose choice changes. Read it before enabling.

## Tests
- `exec.rs` harness: a preempted step reports `Preempted`, never `Done`. A Done without its expected delta is
  `Failed(NoEffect)`. The first send happens on the start frame (a regression test for audit finding 1).
- Gather: a fish load interrupted by a food drop credits nothing. The next load credits fully.
- The existing `fleet_*` and `webwalk_*` tests pass unchanged.

## Live acceptance
- LINK `gate` ≤ 0.3f for op_loc, op_npc, take_obj and bank_ops (today 2.1–2.6f).
- YIELD fish n ≈ desk trades (±10%). CYCLE lines present for every gather source.
- xph.py (windows ≥ 4 min) no worse than slice 1 for any job: Woodcutter 9.3k, Digger 7.1k, Fisher 9.1k medians,
  with zero-xp bots at 0.
- Triage: no new cluster, and `wedged` count no higher.
- After the switch: ERRAND predicted vs actual ratio p50 within 0.8–1.25 per goal kind (slice 3 accepted 0.67–1.5 on
  static costs).

## Risks and rollback
- **Removing the stillness gate** could re-introduce double clicks: a re-click ends fishing loops, and a second op
  closes a trade window. Mitigation: the resend rules stay. Only the first send changes. Fishing keeps its
  "looping" guard, and trades stay on desk.rs's one-op rule.
- **Rollback:** revert per arm. `set` is still there until slice 7.

## Open questions (unverified)
- Can every Action report its own expected delta, or do some (Dialog, Button) need `Expect::Cond`? Expected: Cond
  suffices.
- Ring buffer size against `/status` payload at ~500 bots: 50 outcomes × ~80 B ≈ 2 MB. Possibly too big. Measure,
  then cap or serve per bot.
