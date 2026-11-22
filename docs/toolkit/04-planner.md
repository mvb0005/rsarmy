# Slice 4: the item planner (`swarm::errand`, "web walking for items")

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
pub struct PlanStep { pub label: String, pub step: step::Step, pub cost_t: u32, pub why: String }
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
   - **Recipe:** inputs + station (slice 6 adds this kind; slice 4 plans with what exists).
3. **Choice:** lowest ticks. Ties go to lower risk, then fewer steps (consistency over tick-perfect). Every losing
   option is kept as an `Alt` with its cost or reason.
4. **Constraints prune before costing.** Each one is named in `why_not`:
   - `RuneBatch`: never hold more than the batch, so plans buy in batches;
   - `FoodEscape`: any step with risk > 0 needs `food_min` food and a reachable bank or teleport (else rejected);
   - `BankToBank`: valuables are never carried across a leg with risk > 0;
   - `BankNonEssentials`: a deposit step is prepended when the pack holds things the plan doesn't need;
   - `Risk(budget)`: webwalk risk per leg. The Wilderness is costed, not banned.
5. **Compile:** each chosen option emits `step::Step`s made of existing `Action`s and `Travel`. There is no new
   action vocabulary.
6. **Running it** (`task::errand`): steps run in order through `Exec::run`. On a step failure, re-plan from the real
   World, at most twice per goal, then `Stuck(reason)`. The role holds and calls for help. A stock-out or refusal
   learned on the way is written to `known` before re-planning, so the next plan avoids it.

Cost is planning-time arithmetic over a few hundred sources; webwalk ETAs come from its cache. The target is
p99 < 2 ms per plan on the session task, enforced by a bench test. Anything slower moves off-task like webwalk's
renders.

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
- STEP `errand/*` predicted vs actual ratio p50 within 0.8–1.25 after an hour of calibration.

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
