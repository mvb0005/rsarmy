# The bot toolkit: planned tools instead of bespoke roles

Status: **slice 1 live (2026-11-21, ADR "Toolkit slice 1 shipped"); slices 2–6 design** (user: "everything seems kind of bespoke … build a suite of tools that our agents can
use to build hardened bot networks … systems like our web walker, with many actions planned out"). The slices at the end are the plan. ADR: `docs/DECISIONS.md` 2026-11-21 "The bot toolkit".

## Why: what the code looks like today
`bots/crates/swarm` is ~26k lines. Two things in it are already tools: **web walking** (`webwalk/`, `travel.rs`,
`sched.rs`) and the **desk trade engine** (`desk.rs`). Everything else is written per role:

- **Getting an item is hand-written every time.** `fleet::earn_fare` (coins for a boat), `retool` (a lost axe or net),
  `pickaxe_trip` + `want_pickaxe` (a better pickaxe), `knife_trip` (a knife for fletching), `quest::role::bar_trip` /
  `coin_trip`, `courier::shop_for` + `shrimps` (runes, food), the whole `supply.rs` Buyer. Each one picks its own source, shop,
  bank and route, and carries its own lessons in dated comments. Not one of them can say how long it will take.
- **Gather loops are copied.** `fleet::plan`'s Woodcutter/Digger/Fisher arm (`fleet.rs` ~L853–965) is a ~110-line
  priority chain: fares, retool, knives, shafts, pickaxes, hub iron, iron banking, the fish desk, drop or fletch, site
  walk, rock claims. The RC miners, farm fighters and hide runners each have their own version.
- **Trade loops are copied.** The army's `TradeCtl`/`desk_tick` and the fleet's `FTrade` + `qm_tick` / `cook_tick` /
  `fish_give_tick` still sit beside `desk.rs` (audit 2026-11-17, step 5: only partly migrated).
- **Two action vocabularies.** `exec::Action` (~27 variants) and `quest::Do` (~25, most tagged "added for <quest>")
  overlap: Take/TakeObj, OpLoc, UseOnNpc, Withdraw/BankOps, Kill.
- **Hardening is per role.** Watchdogs, stuck budgets, module-static ownership state (`mule::HERE_MS`,
  `supply::BOOK`, `fleet::TOOL_OUT`, …), and "a bot that dies re-derives its plan" are re-solved in each file.

The result: a new job costs a new 500–2500-line file, a fix in one job reaches no other, and an agent can't ask "what
will this bot do next, and how long will it take?" for anything except a walk.

## What makes the web walker a tool (the template)
1. **Generated knowledge:** the map is exported from the engine's own data (`gen-webwalk.mts`), not hand-entered.
2. **A goal, not a script:** callers say `Action::Travel(Goal)`. The planner picks doors, boats and teleports.
3. **The whole plan up front, with a tick ETA:** `render` returns every step, and `sched::Timeline` puts every step
   on a server tick.
4. **Inspectable offline:** the `webwalk` CLI renders and explains any trip without a bot.
5. **Certified and tested:** legs are checked by an exact port of the server's BFS, and golden tests pin it.
6. **One fallback ladder for everything:** tick-perfect first, slow guarded retries, then re-plan from where the bot
   really is, then `Stuck` with a reason.
7. **Measured against itself:** every trip logs `TRAVEL … predicted Nt, actual Mt`, and the cache learns from it.

**The toolkit contract:** every tool below must have all seven properties before a role is allowed to depend on it.

## The layers
```
 roles as data   Job specs: which goals, which sites/desks, which limits (food, risk, rune batch)   jobs.json
 ───────────────────────────────────────────────────────────────────────────────────────────────────────────
 runner          one supervisor: run a Plan, watch progress, fallback ladder, re-plan, report      swarm::runner
 planner         Goal → Plan (every step, ticks, preconditions, success deltas)                     swarm::errand
 knowledge       where every item comes from and what every station makes, from content            bots/data/items.json
 ───────────────────────────────────────────────────────────────────────────────────────────────────────────
 primitives      exec::Action, sched::Timeline, webwalk Travel, desk.rs trades                     (exist)
```

### Knowledge (generated, like the webwalk map)
`bots/tools/gen-items.*` reads `server/content` and the webwalk graph, and writes `bots/data/items.json`:
- **Sources** of every obj, each with its requirements and its yield per tick:
  - gather: loc or npc, skill, level, tool, respawn ticks, and reachable stand tiles at a stated risk (the tree catalog in ADR
    2026-11-20 is this, for trees only);
  - shops: npc, stock, base price, restock rate (`shop.rs2`, the `.inv` configs);
  - ground spawns with respawn ticks;
  - npc drops, where content makes them deterministic;
  - bank (the bot's own last-seen bank, at run time).
- **Recipes:** inputs, station (furnace, anvil, range, wheel, altar), level, ticks per item, and the make-menu buttons.
  This covers smelt, smith, cook, fletch, spin, craft and runecraft.
- **Banks** and **desks** (the live `desk.rs` specs) as places where items move between holders.

`gen-guides.py` already parses most of this for the docs. The new generator shares that parsing, and the guides become
one more consumer of it.

### Planner: `swarm::errand` ("web walking for items")
Goals:
- `Have { obj, n, noted }`, optionally `at` a place;
- `Deliver { obj, n, to: Desk | Bank }`;
- `Level { skill, n }`;
- `At(Goal)`, which hands straight to webwalk.

The planner searches the knowledge graph backwards from the goal (shops, banks, gathering, recipes, desks), costing
each option in ticks with webwalk ETAs plus the source's yield rate. It is gated by the bot's levels, coins, quests and
the role's limits (risk, food, rune batch size, "bank to bank", "bank non-essentials"). The result is a `Plan`: an
ordered list of `Step`s, each carrying:
- its `Action`s (or a `Travel`);
- its predicted ticks;
- its precondition;
- its **success as an observed delta** (inventory, bank, xp, position): the `desk.rs` rule "success is the items, not
  the window", made general;
- its fallback (another source, re-plan, or hold and call for help).

Plans are pure functions of a (`World`, goal, limits) snapshot. They can be cached, diffed and rendered offline.

The hand-written trips above all reduce to goals:

| today | as a goal |
|---|---|
| `earn_fare` | `Have { COINS, 2·fare+10 }` (the planner picks pickpocketing, the bank, or a desk) |
| `retool`, `pickaxe_trip`, `want_pickaxe` | `Have { best_tool(skill, level), 1 }` |
| `knife_trip` | `Have { KNIFE, 1 }`, sourced from the Cutler desk |
| `bar_trip`, `coin_trip` | `Have { IRON_BAR, n }`, `Have { COINS, n }` |
| `courier::shop_for`, `shrimps` | `Have { rune, batch }`, `Have { food, FOOD_MIN }` |
| supply Buyer orders | `Deliver { scimitar, 1, to: orderer }` |
| Gatherer → Quartermaster | `Deliver { CERT_IRON, n, to: qm_iron_desk }` |
| iron Digger banking | `Gather` with the policy `bank` |

### Gather as one task
`Gather { source_set, until, full: Bank | Drop | Deliver(desk) | Process(recipe) }` is the loop every gather job runs:
claim a resource (`claims.rs`), op it, wait for the delta, re-click on respawn, and act on a full pack. It replaces
the Woodcutter/Digger/Fisher arm, the RC miners' mine plan, and farm fighters' loot loops (sources: npc kills).
Fletch-on-full and cook-on-full become `Process(recipe)`.

### Runner: one supervisor with one fallback ladder
One `runner::tick(bot, plan)` for every job, replacing the copies in `rcarmy.rs`, `fleet::think` and the per-role
`*_tick`s:
- **Progress watchdog:** each step declares its expected delta and ETA. No delta for 2× ETA → resend (slow and guarded,
  `sched.rs` rules) → re-plan from the real state → relog → park and alert. This is the same ladder the audit's
  livelock fix started, now applied to every step.
- **Interrupts** (random events, death, low hp → eat or escape, a trade request) are handled once, here.
- **State lives in `Shared`** and in the reload snapshot. Tools get no module statics.
- **Every step logs one line:** `STEP <bot> <job> <step>: predicted Nt, actual Mt, Δ <items>`. That gives a
  calibrated ETA (like `TRAVEL`) and a ready-made input for `triage.py`: a step class that keeps missing its
  prediction is an incident cluster by definition.

### Roles as data
A job becomes a spec:
```json
{ "job": "Woodcutter", "goal": {"Level": ["woodcutting", 99]},
  "gather": {"skill": "woodcutting", "tier_by_level": true, "full": {"Process": "fletch_best"}},
  "limits": {"risk": 120, "food": 0, "bank_non_essentials": true}, "draftable": ["Hauler", "Cutler"] }
```
Allocation (who works which site, desk or quest) stays in the fleet's rebalancer, but it reads specs. A new job is a
spec plus, at most, a new `Source` or `Recipe` kind. It is never a new planner file.

## Tools for the agents that build networks
Every layer comes with a CLI that works without a bot, the way the `webwalk` CLI does:
- `errand plan --goal 'Have pickaxe:mithril' --from <snapshot|x,z,level>`: shows the full plan, the ETA of each step,
  and the alternatives it rejected, with their costs.
- `errand why <bot>`: shows the live plan, the current step, predicted against actual, and the next fallback.
- `errand sim <job spec> --bots N --minutes M`: an offline throughput model (xp/h, items/h, desk queue lengths)
  built from the knowledge yields and ETAs. It answers "how many bots should this site or desk have?" before a
  deploy.
- **Snapshot tests:** saved hot-reload `World`s in, a plan out, as golden files (`tests/webwalk_golden.rs` is the
  model). Each regression the watchdog confirms turns into a snapshot test.
- **A skill** (`errand`, made after its first real use) for agents: adding a source or recipe, writing a job spec,
  and reading a STEP cluster.

## Slices (each one ships, runs live, and deletes the code it replaces)
1. **`Gather` + the runner's step contract.** Move Woodcutter, Digger and Fisher onto it. Measure xp/h and tick time
   before and after (ADR 2026-11-20 gives the baseline: 7.0k / 11.3k / 14.1k xp/h per tree tier). Delete the old arm.
2. **Knowledge v1 + `Have`** for tools, coins and food (shops, banks, gather, desks). Collapse `earn_fare`, `retool`,
   `pickaxe_trip`, `knife_trip`, `shrimps` and `shop_for`. Build the `errand plan` CLI.
3. **One trade engine:** army `TradeCtl` and fleet `FTrade` move onto `desk.rs` (finishes audit step 5). Desks become
   `Deliver` targets.
4. **Recipes + `Process` / `Deliver`:** smith, cook, fletch, and the Quartermaster/Gatherer/courier pipeline as goals.
5. **One supervisor:** `rcarmy.rs` / `fleet::think` / the role `*_tick`s fold into `runner`. Job specs in `jobs.json`.
6. **`quest::Do` onto Steps** (coordinated with the quester's owner). Quest steps become `Have` / `At` / `Talk`
   goals, so a quest spec stops hand-writing its fetch legs.

Measure before claiming (CLAUDE.md): every slice quotes STEP predicted-against-actual and xp/h or items/h at its live bot
count, before and after.
