---
name: fleet
description: "Run, monitor, grow and debug the curriculum fleet (inside rcarmy, bots/crates/swarm/src/fleet.rs): the Quartermaster desk at Falador west bank, ore Gatherers at Rimmington, Doric's Quest questers, and the wide interim jobs (woodcut, mine, fish) dealt over many small sites. Use it whenever the user asks about the fleet, the curriculum bots, Doric's Quest bots, the Quartermaster or kits, \"grow the fleet\", \"how many bots are levelling\", or a fleet bot is stuck, lost or failing. Not for the RC army (that's rc-army)."
---

# Curriculum fleet

Plan and why: docs/CURRICULUM.md. The fleet runs **inside rcarmy** (one binary, one roster, control and status file;
user, 2026-11-16: no parallel systems), in the cluster pod `swarm-0` (StatefulSet `swarm`, groups fleet, steels and
supply; docs/BOTS.md). Its jobs (`Job::is_fleet`: Quartermaster, Gatherer, Quester,
Woodcutter, Digger, Fisher) are planned by `bots/crates/swarm/src/fleet.rs`: `fleet::think` is called from rcarmy's
session before the RC planner. Accounts are "<Given> <Trade>" with password `rsarmy-fleet`, chosen by the account's
origin (`fleet::fleet_account`: the fleet / army name families, else the job), never by its current job. A fleet account
never takes an RC job (`fleet::job_ok`, enforced in `Shared::set_job`, the Bot-spec path and unretire), and
`fleet::repair_rc_jobs` (every control poll) puts one found in an RC job back on a fleet job: log
`<name>: fleet account in RC job <Job> → fleet job (repair)`. (2026-11-28: the toll runner's weak check made 12 guild Fishers
Hide Runners, the balancer made them Miners; they looped on Aubury and relogged on "invalid username or password".) `Digger` (drop-mining) is
deliberately not `Miner`, so the RC army never recruits it as a ferry.

## Run it (the `swarm` pod; see the rc-army skill for the pods and deploys)
- Size: `scripts/swarm.sh ctl '{"fleet": {"size": 343, "gatherers": 6, "questers": 10}}'` (the pod's control file). It
  grows one bot per 2 s poll, and new logins are capped at 2 per 2 s.
- Status: `scripts/swarm.sh state` → `"fleet"` (members, jobs, sites, Quartermaster stock, kits, doric_done, per-bot
  rows); every bot also has a `Bot` (`kubectl --context rsarmy -n rsarmy get bots -l rsarmy.dev/group=fleet`).
- Code change: `scripts/swarm.sh image && scripts/swarm.sh deploy` (every bot stays logged in; the RC pod keeps its
  image until its next recreation).

## Roles
- **Quartermaster**: stands on (2946,3370) at the Falador west bank, holds clay/copper/iron notes, trades one partner
  at a time (`fleet::Desk`).
- **Gatherer**: mines at Rimmington, banks at Falador west, withdraws notes, trades them over. The first gatherer
  power-mines copper to Mining 15 (iron needs 15).
- **Quester**: kit (6 clay, 4 copper, 2 iron notes) → bank un-notes → Doric inside his house (route opens the west
  door) → talk twice. Done = 1,300 Mining xp on a quester (the quest varp isn't sent). Then `assign_job`.
- **Woodcutter / Digger / Fisher**: a site from `bots/data/fleet-sites.json`, least loaded per cap. While kits are in
  stock, `draft` pulls site workers without Doric back into the quester slots.
- **Clay** (`clay_rimmington`, 2 rocks, min 1): dealt only on the Charter's steward order (`steward.py clay_request`; `order_only` in fleet-sites.json: clay is no smelter ore, so `ore_gaps` never picks it, and its Diggers go back to the bands when the order closes). Its Diggers bank clay, carry the notes to the Quartermaster (`fleet.qm.ore_in` for obj 435 rises), and the potter's hand-over (`potter_moves`) takes them from there. Check it with `scripts/swarm.sh status` (`fleet.qm.stock.clay`, `ore_in.clay`) and the army site's orders.
- Site caps are what the resource can feed, not a flat number (gen-fleet-sites.py header): normal trees fall on every log
  (≈1 bot per 3 trees), oaks/willows ≈2 per tree, rocks 1 per rock, fishing spots 80 (tick density). `min`/`skill` gate
  a site by level (oaks 15, willows 30, iron 15). `rebalance()` (in `draft`, every 10 s, ≤4 moves) moves workers off
  over-cap sites and into better level bands, and gatherers over the control target to site work.
- **Thief** (site `thieve_lumbridge`, cap 60): pickpockets men/women next to the Lumbridge respawn (8 xp, 3 coins, ~70%
  at level 1). A failure costs 1 HP, and a death is the heal (user's choice): death keeps 1 coin, so the thief takes its
  dropped coins back (`TakeObj`; unreachable stacks are skipped for 10 min). It carries nothing but coins: anything
  else is banked first. Thief deaths count as `"thieving (death-heal)"`, emit no event and never mark nav danger.
- A site may carry its own `shop`/`bank` (Catherby: Harry's nets, Catherby booths): retool uses them before Port Sarim.
- Sites: `python3 bots/tools/gen-fleet-sites.py`; routes: `scripts/gen-routes.sh fleet` (→ `bots/data/fleet-routes.json`,
  incl. `f_tower_to_*` for bots recovery brings to the Wizards' Tower). Every line must say `ok`.

## Desks, smiths, iron, the treasury, couriers
The dated detail (fish desk and lines, bronze smiths, iron and the trade engine, the treasury, pickaxes, generic
couriers) is in `reference.md` next to this file. Read the section for the job you're touching before changing it.

## Query history (scripts/q)
rcarmy appends `.tui/metrics/{events,snap}-YYYYMMDD.jsonl`, and `scripts/q` ingests them into SQLite. Canned queries:
`sites`, `jobs`, `idle`, `deaths`, `events`, `runelord`, `bot "<name>"`; anything else through `scripts/q sql "..."`
(tables snap/main/events/sites, view `rate` for per-bot deltas). Answer "is X working?" with a query, not by eye.

## Verify
`"fleet"` in `scripts/swarm.sh state` shows `kits_given` and `doric_done` rising; the log has `desk: kit → <name>` and
`<name>: Doric's Quest done → Woodcutter at wc_…`. Quote tick time with fleet numbers (`scripts/ticks.sh 100`).

## Reference
Moved sections, verbatim. Read the one for the job you are touching.
- See [references/pitfalls.md](references/pitfalls.md) for pitfalls hit (2026-11-16) and deaths. Read before changing fleet planning, trades or routes.
- See [references/gathering-fletching.md](references/gathering-fletching.md) for gathering on task::gather, fletching and the wood pod, headless arrows, coal and stock bank. Read when touching woodcut/fletch/coal work.
- See [references/progression-slices.md](references/progression-slices.md) for adamant, combat shifts, talisman farm, rune gear, Steels loot and Prayer. Read when touching the slice 3-6 progression jobs.
- See [references/fishing-and-food.md](references/fishing-and-food.md) for the Fishing Guild tiers, food desks and couriers. Read when touching fish_tiers, the food desk or food couriers.
