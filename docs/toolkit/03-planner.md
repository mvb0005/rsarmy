# Slice 3: the item planner (`swarm::errand`, "web walking for items")

**Goal:** a role says what it needs, for example *have a mithril pickaxe*, *have 2·fare+10 coins*, or *deliver 500
iron notes to the Quartermaster*. The planner returns the whole plan: every step, its predicted ticks, the
alternatives it rejected, and why. A task (`task::errand`) runs it on the step contract.

## Scope
**Deletes:**

| function | file | becomes |
|---|---|---|
| `earn_fare` | fleet.rs | `Have { COINS, 2·fare + 10 }` |
| `retool` | fleet.rs | `Have { best_tool(skill, level), 1 }` |
| `pickaxe_trip`, `want_pickaxe` | fleet.rs | `Have { best_tool(mining, level), 1 }` |
| `knife_trip` | fleet.rs | `Have { KNIFE, 1 }`, a desk source (the Cutler) |
| `bar_trip` | quest/role.rs | `Have { IRON_BAR, n }` |
| `coin_trip` | quest/role.rs | `Have { COINS, n }` |
| `shrimps` | courier.rs | `Have { food, FOOD_MIN }` |
| `shop_for` | courier.rs | `Have { rune, batch }`, under the `RuneBatch` constraint |
| `buyer_plan`, `deliver_plan` | supply.rs | the Buyer runs `Deliver` goals; the demand book becomes goal requests |

The coin-need bookkeeping (`fleet.coin_need`, `COIN_WAITS`, `coin_wait_*`) becomes "a Desk source of COINS
(the Treasurer)", which the planner weighs against pickpocketing and the bank.

## Goals and plans
```rust
pub enum Goal {
    Have { obj: u16, n: u32, noted: bool, at: Option<Tile> },  // `at`: in the pack, at this place (else anywhere)
    Deliver { obj: u16, n: u32, to: Sink },                      // Sink::Desk(name) | Sink::Bank(Tile) | Sink::Bot(name)
    Level { stat: u8, n: u8 },                                   // picks the best xp source a bot can use now
    At(webwalk::Goal),                                           // straight to web walking
}
pub struct Limits { pub risk: u32, pub rune_batch: Option<u32>, pub food_min: u32, pub keep: Vec<u16>,
                    pub bank_to_bank: bool, pub bank_non_essentials: bool, pub max_depth: u8 }
pub struct Plan { pub goal: Goal, pub steps: Vec<PlanStep>, pub eta_t: u32, pub rejected: Vec<Alt>, pub pending: bool }
pub struct PlanStep { pub label: String, pub actions: Vec<Action>, pub check: Check, pub cost_t: u32, pub cost_src: CostSrc, pub why: String }
pub enum Check { Holds { obj: u16, n: u32 }, Banked { obj: u16, n: u32 }, At(webwalk::Goal), Varp { id: u16, value: i32 } }  // read from World
pub enum CostSrc { Static, Measured }   // shown per step; slice 4 turns Static into Measured
pub struct Alt { pub desc: String, pub cost_t: Option<u32>, pub why_not: String }   // "Nurmof: out of stock (known, 12 min)"

pub fn plan(goal: &Goal, w: &World, me: &BotFacts, items: &Items, known: &Known, eta: &dyn Eta, lim: &Limits) -> Result<Plan, NoPlan>;
```
`BotFacts` holds the levels, coins, held/worn/banked counts, quest varps, and webwalk `Caps`. `Eta` gives travel
ticks from the webwalk service: its cached render if one exists, else a straight-line estimate × 1.3 with
`pending = true` (re-planned when the render lands, the way `Travel` joins a pending render).

## Algorithm: bounded backward chaining, memoized
Not a general AND-OR planner.
1. `need(obj, n, at)`: the cheapest way to hold `n` of `obj`. Memoized per `(obj, n-bucket, place-bucket)` within
   one `plan()` call.
2. **Options per object** (each requires its own sub-needs, recursively, to `max_depth` 4):
   - **Held:** cost 0.
   - **Bank:** `known.bank(me)` holds ≥ n. Cost = travel to the nearest booth + bank-op ticks (3) + travel on.
     With `bank_to_bank`, the only way valuables move between places.
   - **Shop:** stock > 0 and not stocked out. Needs `Have { COINS, price·n }`. Cost = travel + buy ticks per item;
     restock wait if base stock < n.
   - **Gather:** level met and a tool (`Have { tool }`). Cost = travel + `n × cycle_t(source)` (calibrated, else
     static).
   - **Ground:** cost = travel + respawn wait × ⌈n / count⌉.
   - **Pickpocket:** for coins. Cost from the calibrated cycle.
   - **Desk:** an online owner with stock, from `known.desk_stock`. Cost = travel + queue estimate + 8-tick trade.
   - **Recipe:** inputs + station (slice 6 adds this kind; slice 3 plans with what exists).
3. **Choice:** lowest ticks. Ties go to lower risk, then fewer steps (consistency over tick-perfect). Every losing
   option is kept as an `Alt` with its cost or reason.
4. **Constraints prune before costing.** Each one is named in `why_not`:
   - `RuneBatch`: never hold more than the batch, so plans buy in batches;
   - `FoodEscape`: any step with risk > 0 needs `food_min` food and a reachable bank or teleport (else rejected);
   - `BankToBank`: valuables are never carried across a leg with risk > 0;
   - `BankNonEssentials`: a deposit step is prepended when the pack holds things the plan doesn't need;
   - `Risk(budget)`: webwalk risk per leg. The Wilderness is costed, not banned.
5. **Compile:** each chosen option emits a `PlanStep`: existing `Action`s and `Travel`, plus the World `Check` that
   says it's done. There is no new action vocabulary. (Slice 4 wraps each `PlanStep` in a `step::Step`, adding an id
   and STEP lines; the `Check` becomes its `Expect`.)
6. **Running it** (`task::errand`): see "Progress from World" below. On a failed step, re-plan from the real World,
   at most twice per goal, then `Stuck(reason)`. The role holds and calls for help. A stock-out or refusal learned on
   the way is written to `known` before re-planning, so the next plan avoids it.

## Costs before calibration (planner first, user 2026-11-21)
Every source has a **static per-item cost** from slice 2. The planner then adds the cycle overhead.

| source | static per-item ticks | from |
|---|---|---|
| gather (tree, rock) | `1 / p(success at level)` × roll interval, + respawn share when depleting | dbtable success curves, `respawnrate` |
| fishing spot | as gather, + the spot-move share (280–530 t period) | fishing params, movement script |
| shop | 1 buy tick per item, + restock wait if base stock < n | `.inv` stock, `stockrate` |
| ground spawn | respawn ticks per pickup | map OBJ + engine respawn |
| bank | 3 t per op (open, withdraw, close) | measured LINK bank_ops |
| desk | 8 t trade + queue × 8 t | RATE (the Crafter's cycle is the measured template) |
| pickpocket | `1 / p(success)` × 2 t + stun share | pickpocket.dbtable |

The YIELD lines from slice 1 already measure op time per gather source. Where a YIELD exists, the planner uses it
instead of the formula, tagged `cost: measured(op)`. Cycle overhead is `travel + empty + queue`, computed, not
measured, until slice 4.

**Guard against bad static costs:** the planner may prefer a source over a measured one only when it is ≥ 25%
cheaper. That stops a wrong formula from moving every bot at once. And `errand diff` (slice 4) lists every goal
whose choice changes when measured costs arrive.

## Progress from World, not exec (planner first)
Until slice 4, exec's Done can belong to the wrong owner. `fleet::think` and the interrupts replace the queue; that
is the fish YIELD undercount. So `task::errand`:
- **after any exec outcome, and at least every 5 frames,** reads the World against the current step's `Check`. If
  it holds, the step is done, however it got there. If a *later* step's `Check` already holds (another bot traded
  it over, the bank had it), it skips ahead;
- **never re-sends** a step whose `Check` became true while an interrupt ran;
- **on no progress** (no `Check` change, no movement, no inventory change) for `max(2 × cost_t, 30 s)`, fails the
  step and re-plans. That's a slow fallback, never on a tick-perfect timer.

This makes the errand robust to stolen Dones from day one. Slice 4 adds identities on top; it doesn't replace the
World check.

## Measurement before slice 4: `ERRAND` lines
One line per finished or stuck goal, from World frames alone (no step ids needed):
`ERRAND <bot> have mithril_pickaxe: predicted 214t (static 3, measured 1), actual 260t (+46) · 3 steps · 0 replans`
- These are aggregated per goal kind per minute in the log, like LINK.
- The ratio p50 per goal kind is the planner's first accuracy signal.
- `bots/tools/triage.py` gets a class for `ERRAND … stuck`.

Cost is planning-time arithmetic over a few hundred sources; webwalk ETAs come from its cache. The target is
p99 < 2 ms per plan on the session task, enforced by a bench test. Anything slower moves off-task like webwalk's
renders.

## Control plane (`toolkit/control-plane.md`)
This slice adds the first Kubernetes pieces, because it is the first thing with a goal and a typed Stuck reason:
- Bot `status.conditions` `Ready`, `Progressing` and `Stuck` (reason = the planner's `NoPlan`/`Stuck` reason);
- `status.goal`;
- Events (`Stuck`, `ErrandDone`, `Fail`) with series aggregation;
- `kubectl rsarmy why|plan`. The `errand` CLI ships as these plugin subcommands.

## CLI
- `errand plan --goal 'have pickaxe:mithril' --from 0,3222,3218 --stats mining:41 --coins 900 [--bank obj:n]` prints
  the steps in execution order, each with its cost, and every rejected alternative with its reason. The layout below
  is **illustrative only: the names, prices and tick counts are placeholders, not content facts**. Golden tests take
  their values from `items.json` and webwalk renders, never from this block.
  ```
  goal: have 1 mithril_pickaxe · ETA <T>t
   1. pickpocket men at Lumbridge until <price> coins     <t1>t   (coins: have 900, need <price>)
   2. travel → <shop npc> (<place>)                       <t2>t
   3. shop <shop npc>: buy mithril_pickaxe (<price> gp)   <t3>t
  rejected: <shop A> (no mithril tier) · bank (none seen) · desk Treasurer (offline)
  ```
- `errand why <bot>` reads `/status`: the live plan, the current step, predicted against actual, and the next
  fallback.
- `errand sim <spec> --bots N --minutes M`: throughput from calibrated cycles and desk rates. It answers "how many
  bots does this site or desk feed" before a deploy.

## Migration (one deleted function per deploy, each checked live)
1. `errand` + CLI + tests, with no role using them.
2. `retool`, `pickaxe_trip`, `want_pickaxe` (the fleet tools: the most-hit triage class in `fleet_retool.rs`'s
   history).
3. `earn_fare` and coin needs (with the Treasurer as a desk source).
4. `knife_trip`.
5. Courier `shop_for` + `shrimps`, under RuneBatch and FoodEscape (memory: rune training safety).
6. Quest-role `bar_trip`, `coin_trip`, coordinated with the quester's owner.
7. Supply's `buyer_plan`/`deliver_plan`, with the demand book as goal requests.

## Tests
- `tests/fleet_retool.rs`: its six stuck states from 2026-11-17 (coins at the booth, no coins and nothing to sell, no
  free slot at Bob's, a full pack at the coin desk, …) become planner acceptance tests. Each must yield a plan that
  works.
- **Golden plans** (like `webwalk_golden.rs`): a fixed `items.json` + `BotFacts` → the exact step list and ETA.
- **Constraint tests:** RuneBatch never exceeds the batch; a risk > 0 leg without food is rejected with
  `FoodEscape`; a loaded courier leg goes bank to bank.
- **Bench:** `plan()` p99 < 2 ms across the golden set.

## Live acceptance
- Triage clusters for retool, coins, shop and "lost" fall, with a fix-ledger entry per migrated function.
- xph.py no worse (≥ 4 min windows) for every job touched.
- ERRAND predicted vs actual ratio p50 within 0.67–1.5 on static costs (before slice 4). Slice 4's acceptance tightens it to 0.8–1.25 on measured costs.

## Risks and rollback
- **A wrong plan at scale,** where 100 bots go to the same empty shop. Mitigations:
  - stock-outs are learned once fleet-wide (`known`);
  - `Shop` steps check `stock ≥ n` from the shop window before buying;
  - claims-style per-source occupancy for shops and desks.
- **Rollback:** each migrated function is its own commit; revert one.

## Open questions (unverified)
- Is `noted` buyable or bankable everywhere it's needed? Bank withdraw-as-note exists (`BankOp::Withdraw.noted`).
  Shops sell unnoted only *(verify)*.
- How should `Level` pick between xp sources with a site-capacity constraint? Likely delegated to slice 7's
  allocator, with the planner only costing.
