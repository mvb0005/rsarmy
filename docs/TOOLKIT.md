# The bot toolkit: planned tools instead of bespoke roles

Status (2026-11-21): **slice 1 is live** (ADR "Toolkit slice 1 shipped"). **Slices 2–8 are designed, not built.** The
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
 planner          Have / Deliver / Level / At  →  Plan (steps, ticks, costs)    slice 4   swarm::errand
 tasks            gather ✓ · trade (desk) · process (recipes) · errand          1, 5, 6   swarm::task::*
 step contract    step ids, STEP lines, per-step fallback ladder, cycle time    slice 2   swarm::step
 knowledge        sources, recipes, dynamics, live state, calibration           slice 3   items.json + swarm::known
 ─────────────────────────────────────────────────────────────────────────────────────────────────────────────
 primitives       exec::Action, sched::Timeline, webwalk Travel                 (exist)
```

## Slices
| # | slice | doc | deletes (headline) | depends on |
|---|---|---|---|---|
| 1 | Gather ✓ | `toolkit/01-gather.md` | gather_op, failed_loc, the fleet gather tail | — |
| 2 | Step contract | `toolkit/02-step-contract.md` | exec livelock special cases, the stillness gate on first sends | 1 |
| 3 | Knowledge | `toolkit/03-knowledge.md` | stock-out statics (SHORT, TOOL_OUT, NURMOF_OUT, SHOP_OUT, …), hand-entered shop/spawn constants | 2 (calibration) |
| 4 | Item planner | `toolkit/04-planner.md` | earn_fare, retool, pickaxe_trip, knife_trip, bar_trip, coin_trip, shrimps, shop_for, buyer_plan | 2, 3 |
| 5 | One trade engine | `toolkit/05-trade.md` | army TradeCtl/desk_tick/runner_trade, fleet FTrade ×4, rcarmy per-item desk counters | 2 |
| 6 | Recipes and pipelines | `toolkit/06-process.md` | smith_plan/smith_ui, iron_plan, hauler_plan, cook/fish desk loops, courier shipment plans | 3, 4, 5 |
| 7 | One supervisor + job specs | `toolkit/07-supervisor.md` | rcarmy `session()` job chains, `fleet::think`, role statics | 2, 5 |
| 8 | Quests on the planner | `toolkit/08-quests.md` | quest fetch legs (Do::Take/Buy/Withdraw/Kill-for-item) | 4 (and the quester's owner) |

```
            ┌──────────── 5 trade ────────────┐
 1 gather ─▶ 2 step ─▶ 3 knowledge ─▶ 4 planner ─▶ 6 process ─▶ 7 supervisor
                │                       └──────────▶ 8 quests          ▲
                └───────────────────────────────────────────────────────┘
```
Numbering is the **recommended** build order (decision 1 below; the ROADMAP tick on slice 1 assumes it). If the planner goes first instead, slices are renumbered and an ADR records the choice. Slice 5 (trade) only needs slice 2, so it can run in parallel with slices 3–4 in another
worktree.

**Changed from the first design** (slice 1's evidence; ADR to follow on approval):
- **The step contract moved from slice 5 to slice 2.** Live, the fish YIELD lines counted about 1 load a minute
  against about 29 desk trades. Any code that replaces the exec queue (think's food drop, an interrupt) steals the
  step's Done. Until steps have identities, no ETA can be calibrated, and the planner would be built on guessed
  costs.
- **Knowledge is its own slice and has dynamics.** Spots teleport (Rimmington's 8 tiles), rocks and trees respawn
  (`trees.dbtable respawnrate`), and shops restock (`*.inv` `stockrate`, Engine-TS `World.ts` L1183). Live facts
  (stock-outs, unreachable locs, bank contents) live there too, instead of in module statics.
- **Every coordinate is `(level, x, z)`.** The floor bug (cutters upstairs clicking trees below) came from
  `claims::Key` = `(id, x, z)`.
- **Costs are cycle time, not op time.** Oak YIELD reads ~625 logs/h, about 23k xp/h, while `xph.py` measured ~11k:
  walking, dropping and fletching take the rest. The planner costs a source as
  `load × ticks_per_item + travel + empty (bank/drop/desk) + queue wait`. That is calibrated per source by the
  cycle lines (slice 2).

## Decisions for the user
1. **Order.** Recommended: the step contract (2) before knowledge and the planner (3–4), as in the table. The
   alternative is the planner first, on uncalibrated costs. It's faster to a demo, but its ETAs would be guesses.
2. **Scope of `jobs.json`** (slice 7). (a) Recommended: data for every gather, craft and delivery job, and Rust for
   the unique roles (Crafter, Mule, Cutler). (b) Everything as data, which needs a small rule language for the
   unique roles.
3. **The Crafter's trade cycle** (slice 5). It's tick-tuned at 8.2 ticks per cycle on the army's own desk code. (a)
   Recommended: move it last, in its own deploy, gated on RATE ≤ 8.2 ticks. (b) Leave it on bespoke code
   permanently.

## Slice 1 as built
See `toolkit/01-gather.md`. It covers `task::gather`, typed `exec::Fail`, the `YIELD` lines, `xph.py`, spot
following, and the floor fix.
