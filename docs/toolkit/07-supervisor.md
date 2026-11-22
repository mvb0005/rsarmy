# Slice 7: one supervisor and job specs

**Goal:** one session loop for every bot: guards in one fixed order, then the role. Roles are specs over tasks.
All task and role state rebuilds from `World` + `Shared` within seconds of a keeper resume.

## Scope
**Deletes:**
- every role file's planner and tick (army.rs's per-job plans, `fleet::plan`'s job arms, mule.rs, the Cutler,
  Treasurer, bar keeper and Buyer loops): they become `jobs.json` entries;
- the job-specific body of `rcarmy.rs session()` (~600 lines, L151–750): its `if job == …` chains and per-item
  counters (moved in slice 5);
- `fleet::think` (~300 lines) and its parallel copies of the watchdogs, wield, events and death handling;
- `Exec::set` (the slice-4 shim);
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
| 5 | session livelock ladder (slice 4, step 5) | session (applies to fleet too) | |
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

## As Kubernetes resources (`toolkit/control-plane.md`)
The role specs below ship as **`Role` CRs** (CEL-validated: `else` last, enum predicates, verbs and hooks, food
when risk > 0), not a `jobs.json` file. Staffing ships as **`RoleSet`s** with the scale subresource
(`kubectl scale roleset/runner --replicas=80` replaces `swarm.sh ctl '{"runners": 80}'`), priorities for drafting,
and autoscale targets. Sites ship as **`Site`** objects with taints and cordon. The staffing engine is a
scheduler-shaped controller (Filter → Score → Preempt → Bind), leader-elected by a Lease. `jobs check|explain|replay`
become `kubectl rsarmy check|why|replay`. The JSON below is the same shape as the Role `spec`.

## Role specs: everything as data (user 2026-11-21)
Every role is data, the unique ones (Crafter, Mule, Cutler) included. **Rust keeps only the machinery:**
- the tasks (gather, errand, process, desk);
- the guards;
- the predicate and verb implementations;
- the frame-hook kinds;
- the staffing engine.

No role keeps a Rust planner. The rule language is deliberately small, with no loops, no variables, and no packet
sends. Anything tick-exact goes through a fixed set of hook kinds that run in the frame handler.

### Shape
```json
{ "places": { "altar:body": {"region": "BodyAltar", "at": [0, 2523, 4833], "r": 1}, "knife_spawn": {"at": [1, 3218, 3418], "r": 0} },   // site.rs BODY.crafter_spot; fleet.rs KNIFE_SPOT
  "jobs": { "<Job>": {
      "family": "rc | fleet | combat | courier | supply",
      "staff": { … },                 // how many, drafted from where (below)
      "keep": ["…"],                  // objs never banked or dropped (bank-non-essentials applies to the rest)
      "tool": "best_axe",             // the wield guard's tool, a knowledge-derived ladder
      "limits": { "risk": 120, "food_min": 0, "rune_batch": null, "bank_to_bank": false },
      "desks": [ { … } ],             // desks this role owns or uses (desk.rs specs, slice 5)
      "rules": [ { "when": [ … ], "do": { … } }, …, { "else": { … } } ],
      "metrics": ["xp:<stat>", "<counter>"] } } }
```
(The `//` comments above are annotations for this doc; `jobs.json` itself is plain JSON, checked by `jobs check`.)
Every name resolves against knowledge or the file: objs by content name (`essence`, `knife`), places in
`places` or generated ones (`bank:site`, `altar:site` from the active `site.rs` rune), desks by name, recipes by id.

### Rules
- Evaluated top-down every think; **the first match wins**.
- A rule's `do` starts a task. The running task continues on later thinks unless a higher rule with
  `"preempt": true` matches (eat and escape always preempt, through their guard).
- `"min_s"` adds hysteresis, so two rules can't flap. `"every_s"` or `"once_per": "episode"` rate-limits one-shot
  actions such as signals and resets.
- `else` is required: a role always has something to do, even if it's `{"hold": "why"}`.

**Predicates** (a closed set, each a Rust fn over World + Shared + knowledge, unit-tested):
- inventory and bank: `holds [obj, n]`, `lacks obj`, `held_lt [obj, n]`, `holds_other_than [objs]`, `banked [obj, n]`;
- place: `in place`, `not_in place`, `at place`, `not_at place`, `ground [obj, place]`;
- stats and quests: `level [stat, n]`, `no_xp_for_s [n, stat]`, `varp [id, v]`, `quest_done id`;
- desks and fleet: `desk_queue [desk, op, n]`, `desk_stock [desk, obj, op, n]`, `role_count [job, op, n]`,
  `control [key, op, v]`, `counter [name, op, n]`;
- state: `hp_below pct`, `in_trade`, `signal_seen name`, `time_in_rule_s n`.

**Verbs** (each starts one task or one primitive):
- tasks: `goal {Have|Deliver|Level|At}` (the planner), `gather {…}`, `process recipe`, `desk_owner desk`,
  `desk_partner desk`;
- primitives: `drop obj`, `drop_except [objs]`, `bank {deposit_all_except, withdraw, keep_open}`, `take [obj, place]`,
  `wait cond`, `hold why`;
- fleet effects: `signal name` (an event others' predicates see), `reset_desks [desks]`, `count name` (bump a
  counter).

**Frame hooks** (tick-exact; inside a desk spec; a fixed list of kinds, run in the frame handler, never in think):
- `on_receive`: the load landed this frame;
- `on_window`: a trade window opened;
- `on_frame`: every frame while the role is posted.

Each hook names one hook action from a fixed list, `op_loc`, `op_npc`, `close_modal` or `answer`, with
`"frame": "same" | "next"`. These are exactly the tick-perfect moves that exist in Rust today, such as the
Crafter crafting on the frame essence lands (`rcarmy.rs` ~L218–233). Adding a kind is a Rust change with a TT/RATE
test.

### The unique roles, expressed (the acceptance cases for the language)
```json
"Crafter": { "family": "rc", "staff": {"count": 1, "login": "last"},
  "keep": ["runes:site", "essence"],
  "desks": [{ "name": "crafter", "own": true, "flow": "to_owner", "load": [["essence", 27]], "answer": "once_per_request",
              "hooks": { "on_receive": [{"op_loc": {"op": 1, "loc": "altar:site"}, "frame": "same"}] } }],
  "rules": [
    { "when": [{"not_in": "altar:site"}, {"lacks": "talisman:site"}], "do": {"desk_partner": "rescue"} },
    { "when": [{"not_in": "altar:site"}], "do": {"goal": {"At": "altar:site"}} },
    { "when": [{"holds": ["talisman:site", 1]}, {"in": "altar:site"}], "do": {"drop": "talisman:site"} },
    { "when": [{"no_xp_for_s": [60, "runecraft"]}], "do": {"signal": "crafter_help"}, "once_per": "episode" },
    { "when": [{"no_xp_for_s": [180, "runecraft"]}, {"in": "altar:site"}], "do": {"reset_desks": ["bank", "courier", "ferry", "varrock"]}, "every_s": 180 },
    { "else": {"desk_owner": "crafter"} } ],
  "metrics": ["xp:runecraft", "crafts", "craft_latency_ms", "muled"] },

"Mule": { "family": "rc", "staff": {"count": "control:mule"},
  "desks": [{ "name": "mule", "own": true, "flow": "to_owner", "load": [["runes:site", 0], ["coins", 0]], "asks": "owner" }],
  "rules": [
    { "when": [{"not_at": "bank:site"}], "do": {"goal": {"At": "bank:site"}} },
    { "when": [{"desk_queue": ["mule", ">", 0]}], "do": {"desk_owner": "mule"} },
    { "else": {"bank": {"deposit_all_except": [], "keep_open": true}} } ] },

"Cutler": { "family": "fleet", "staff": {"count": 1, "draft_from": "Woodcutter", "pick": "max held:knife", "stick": true},
  "keep": ["knife", "coins", "best_axe"],
  "desks": [{ "name": "knife", "own": true, "flow": "to_partner", "load": [["knife", 1]], "level": 1 }],
  "rules": [
    { "when": [{"holds_other_than": ["knife", "coins", "best_axe"]}], "do": {"drop_except": ["knife", "coins", "best_axe"]} },
    { "when": [{"not_at": "knife_spawn"}], "do": {"goal": {"At": "knife_spawn"}} },
    { "when": [{"desk_queue": ["knife", ">", 0]}], "do": {"desk_owner": "knife"} },
    { "when": [{"held_lt": ["knife", 24]}, {"ground": ["knife", "knife_spawn"]}], "do": {"take": ["knife", "knife_spawn"]} },
    { "else": {"hold": "waiting for a knife respawn"} } ] }
```
These are transcriptions of `army::crafter_tick` + the session loop's crafter paths, `mule.rs plan/tick`, and
`fleet::cutler_plan` + the Cutler draft in `rebalance`. The Crafter's dashboard stats, `HELP` lines and muled
accounting become `metrics` + the signal and counter verbs.

### Staffing as data
```json
"staff": { "count": 12 | "control:<key>" | {"per_site": "<site kind>", "cap": "site.cap"},
           "draft_from": "<Job>" | ["<Job>", …], "pick": "min level:fletching" | "max held:<obj>" | "first by name",
           "stick": true, "release_when": [ <predicates> ], "login": "first" | "last" | "any" }
```
The Rust staffing engine (today's `rebalance`, `assign_job`, `best_site`, `draft`, `scale_cooks`, `fletch_swaps`)
runs these declaratively. Their special rules become `pick`/`release_when` lines; for example, "never draft a hub
Digger" is `release_when` / an exclusion predicate.

### Tooling for agents
- `jobs check`: every name resolves, every job has an `else`, hooks are valid kinds, there are no unreachable rules
  (a rule fully shadowed by an earlier one), and the staffing references exist.
- `jobs explain <bot>` (via `/status`): which rule matched this think, and why each earlier rule didn't.
- `jobs replay <job> --snapshots <dir>`: runs the rules over saved hot-reload Worlds and diffs the result against the
  Rust role's plans. This is the shadow-mode acceptance for each port.

## State that a reload drops: where each static goes
130 `static` items exist in `bots/crates/swarm/src` (grep 2026-11-21). They fall into four classes. The implementer
produces the complete table in the PR, using `bots/tools/lock-order.py` for the locks.

| class | examples | destination |
|---|---|---|
| metrics and profiling | LINK/YIELD `AGG`, `LAST`, `THINK_NS`, `FRAME_NS`, `PROF` | stay (process-local by design) |
| caches that rebuild | `GRAPH`, `SITES`, `ALTAR_QUEUE`, `CACHE`, `SEARCH` | stay |
| knowledge | `SHORT`, `TOOL_OUT`, `NURMOF_OUT`, `SHOP_OUT`, `ZAFF_TRIED`, `BAD_TAKES`, `BAD_NPCS`, `UNREACHABLE` | `Shared.known` (slice 2) |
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
4. `jobs.json`, one family per deploy, each port accepted by `jobs replay` (no plan differences on the saved
   snapshots, or each difference explained) plus live xph.py. The order is fleet gather jobs, then fleet desks
   (Quartermaster, Treasurer, Cutler, bar keeper), courier/supply, combat, and the RC family last, with the Crafter
   alone.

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
