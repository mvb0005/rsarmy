# The bot toolkit: planned tools instead of bespoke roles

Status (2026-11-21): **slice 1 is live** (ADR "Toolkit slice 1 shipped"). **Slices 2–8 are designed, not built**, in the order and scope the user chose (Decisions, below). The
user asked for every phase to be designed before more is implemented. Each slice has its own file in
`docs/toolkit/`, written to one template, so an agent can implement it without improvising.

The user (2026-11-21): "everything seems kind of bespoke … build a suite of tools that our agents can use to build
hardened bot networks … systems like our web walker, with many actions planned out." Also: "don't worry too much
about backwards compatibility."

## Why
`bots/crates/swarm` is ~26k lines. Before slice 1, it held two real tools, web walking and the `desk.rs` trade
engine. Everything else was written per role:
- **Fetching an item** was hand-written about 9 times: fares, tools, knives, bars, coins, runes, food, the Buyer's
  orders.
- **Gather and trade loops** were copied per job. There were 1 + 4 trade engines (army `TradeCtl`, fleet `FTrade`
  ×4) beside `desk.rs`.
- **Two supervisors:** `rcarmy.rs session()` (~600 lines) and `fleet::think` (~300).
- **130 module statics**, and hardening re-solved file by file.
- **Two action vocabularies** (`exec::Action`, `quest::Do`).

## The toolkit contract (what makes web walking a tool)
A tool may be depended on by roles only once it has all seven properties:
1. **Generated knowledge.** Its facts come from the engine or content, through one shared loader. Nothing is
   hand-entered.
2. **A goal, not a script.** Callers state what they want, and the tool picks how.
3. **The whole plan up front, with a tick ETA.** Every step has a predicted cost in server ticks.
4. **Inspectable offline.** A CLI renders and explains any plan without a bot.
5. **Certified and tested.** Golden tests pin it against content and engine facts. Every live regression becomes a
   test.
6. **One fallback ladder.** It goes tick-perfect first, then slow guarded retries, then a re-plan from the real
   state, then `Stuck` with a reason.
7. **Measured against itself.** Predicted against actual ticks is logged, and its estimates are calibrated from that.

Rules from the user and memory that every slice obeys:
- one system, not parallel ones: each slice deletes what it replaces;
- tick-perfect first, slow fallback;
- small rune batches, with food and an escape plan;
- bank-to-bank moves for valuables;
- bank non-essentials;
- Wilderness spots are first-class;
- ship then verify, live within seconds.

## The layers
```
 roles as data    job specs: goals, sites, desks, limits                         slice 7   bots/data/jobs.json
 ─────────────────────────────────────────────────────────────────────────────────────────────────────────────
 supervisor       one session loop: guards in a fixed order, then the role      slice 7   swarm::runner
 planner          Have / Deliver / Level / At  →  Plan (steps, ticks, costs)    slice 3   swarm::errand
 tasks            gather ✓ · trade (desk) · process (recipes) · errand          1, 5, 6   swarm::task::*
 step contract    step ids, STEP lines, per-step fallback ladder, cycle time    slice 4   swarm::step
 knowledge        sources, recipes, dynamics, live state, calibration           slice 2   items.json + swarm::known
 ─────────────────────────────────────────────────────────────────────────────────────────────────────────────
 primitives       exec::Action, sched::Timeline, webwalk Travel                 (exist)
```

## The control plane (Kubernetes)
Coarse state is Kubernetes resources, so agents drive the army with the commands they already know: `kubectl get`,
`describe`, `scale`, `wait --for=condition`, `cordon`, `apply --dry-run`, `diff`. The pieces:
- conditions and events on `Bot`;
- `Role` (the rule language, CEL-validated);
- `RoleSet` (desired counts, with the scale subresource);
- `Site` (nodes, with taints and cordon);
- Leases for singleton roles;
- a scheduler-shaped staffing controller;
- the `kubectl rsarmy` plugin.

Ticks stay in process. Design and write budget: `toolkit/control-plane.md`. Which slice each piece lands in is listed
there.

## Slices (build order, chosen by the user 2026-11-21: planner first)
| # | slice | doc | deletes (headline) | depends on |
|---|---|---|---|---|
| 1 | Gather ✓ | `toolkit/01-gather.md` | gather_op, failed_loc, the fleet gather tail | — |
| 2 | Knowledge | `toolkit/02-knowledge.md` | stock-out statics (SHORT, TOOL_OUT, NURMOF_OUT, SHOP_OUT, …), hand-entered shop/spawn/ladder constants | 1 |
| 3 | Item planner | `toolkit/03-planner.md` | earn_fare, retool, pickaxe_trip, knife_trip, bar_trip, coin_trip, shrimps, shop_for, buyer_plan | 2 |
| 4 | Step contract | `toolkit/04-step-contract.md` | exec livelock special cases, the first-send stillness gate, the planner's static costs (it now calibrates them) | 3 |
| 5 | One trade engine | `toolkit/05-trade.md` | army TradeCtl/desk_tick/runner_trade, fleet FTrade ×4, rcarmy per-item desk counters | 4 |
| 6 | Recipes and pipelines | `toolkit/06-process.md` | smith_plan/smith_ui, iron_plan, hauler_plan, cook/fish desk loops, courier shipment plans | 2, 3, 5 |
| 7 | One supervisor + job specs (everything as data) | `toolkit/07-supervisor.md` | rcarmy `session()` job chains, `fleet::think`, every role file's planner, role statics | 4, 5, 6 |
| 8 | Quests on the planner | `toolkit/08-quests.md` | quest fetch legs (Do::Take/Buy/Withdraw/Kill-for-item) | 3 (and the quester's owner) |

```
 1 gather ─▶ 2 knowledge ─▶ 3 planner ─▶ 4 step contract ─▶ 5 trade ─▶ 6 process ─▶ 7 supervisor + jobs.json
                                │                                          ▲
                                ├──────────▶ 8 quests (quester's owner)    │
                                └──────────────────────────────────────────┘
```
Slice 8 can start as soon as slice 3 lands, in the quester session's own worktree.

**What "planner first" costs, and how the design pays for it:**
- **Costs start static.** Slice 2 derives a per-item estimate for every source from content (success curves,
  respawn and restock rates, shop buy ticks) and the measured YIELD lines that already exist. Every plan shows
  `cost: static` or `cost: measured` per step. Slice 4 swaps in measured cycle costs and reports where the planner's
  choice changed (`errand diff`).
- **Progress is judged from World, not exec.** Without step ids, the executor's Done can be stolen by other code. The
  fish YIELD undercount was this: ~1 load a minute logged against ~29 desk trades. So the errand task never trusts a
  Done. After any outcome, or none for N frames, it re-reads the World against its goal (held counts, bank counts,
  position) and continues from what is true. Slice 4 makes Done trustworthy; the World check stays as the ground
  truth.

**Other changes slice 1's evidence made to the first design:**
- **Knowledge is its own slice and has dynamics.** Spots teleport (Rimmington's 8 tiles), rocks and trees respawn
  (`trees.dbtable respawnrate`), and shops restock (`*.inv` `stockrate`, Engine-TS `World.ts` ~L1183). Live facts
  (stock-outs, unreachable locs, bank contents) live there too, instead of in module statics.
- **Every coordinate is `(level, x, z)`.** The floor bug (cutters upstairs clicking trees below) came from
  `claims::Key` = `(id, x, z)`.
- **Costs are cycle time, not op time.** Oak YIELD reads ~625 logs/h, about 23k xp/h, while `xph.py` measured ~11k:
  walking, dropping and fletching take the rest. The planner costs a source as
  `load × ticks_per_item + travel + empty (bank/drop/desk) + queue wait`.

## Decisions (user, 2026-11-21)
1. **Order: planner first.** Knowledge (2) → planner (3) → step contract (4). The costs and progress rules above
   cover the gap.
2. **`jobs.json`: everything as data,** unique roles included. Slice 7 defines a rule language for them (ordered
   rules over a closed set of predicates and verbs, plus frame hooks for tick-exact moves). No role keeps a Rust
   planner. Rust holds only the tasks, the guards, and the hook kinds.
3. **Crafter: move it last, gated.** It ports to desk.rs in its own deploy and stays only if RATE ≤ 8.2 ticks over
   30 min.

## Slice 1 as built
See `toolkit/01-gather.md`. It covers `task::gather`, typed `exec::Fail`, the `YIELD` lines, `xph.py`, spot
following, and the floor fix.
