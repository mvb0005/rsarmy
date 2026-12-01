# Bot autonomy: demand-driven job dealing

User, 2026-12-01: "keep iterating on bot autonomy. build, measure, iterate." This doc holds the goal, the metric, the
baseline, and each iteration's result. Append to the iteration log, don't rewrite it.

## Problem
The stewards already compute demand. Each run, `bots/tools/steward.py` (`gap_requests`, ~line 519) writes per house
**job** orders ("6 Woodcutter to the maples, wc 45"), **training** orders ("train fletch 80 -> 85, 1 bot") and **ask**
orders (items from another house). Nothing in the bots reads them. The fleet's dealer `fleet::best_site`
(`fleet.rs:446`) only uses demand for Diggers' ore (`ore_gaps`). The planner `fleet::rebalance` (`fleet.rs:615`, 4 moves
per poll) only keeps fixed role counts. Today the orders reach the Muster Board and move only when an agent
hand-codes a workstream (W1-W6). That is the most expensive path we have.

## Goal
Open job and training orders get served by the bots without an agent in the loop, whenever the capability exists on main.
Where it doesn't, the measurement names the missing capability, so agent work goes only there.

## Metrics
- **Fast: order coverage.** For each open job/training order: bots requested, bots qualified (level), bots serving it
  (job and site match), and why the rest aren't: `no-site` (the site isn't on main; name the branch), `no-bot` (nobody
  qualified: a training gap), `other-system` (Steels/Duelists, RC Crafters, Smith roles: not dealt by fleet), or
  `actionable` (could be served now). Coverage = serving / requested.
- **Slow: Season progress.** Toll rows done and keystones landed per day (`requirements.py`).
- **Guard rail:** incidents per bot-hour (`triage.py`) must not rise as bots move to new sites.

## Constraints (don't break these)
- One system: orders reach the pods by the channel the steward's deliver entries already use (the control file), not a new one.
- Orders carry a machine key (fleet site name/kind, job, skill) beside the prose; no string matching on "the maples".
- Plug into `fleet::rebalance` (move budget, steadiness) and `best_site`, not a new allocator. Respect: Smith roles are
  set once (a flip is a 240-tile walk), `job_ok` (fleet accounts take fleet jobs only), farm combat shifts, quester routing.
- The steward runs in-cluster (ops-state PVC). The host copies in `~/.local/state/rsarmy/steward-*.json` are stale since
  2026-11-28; `requirements.py` on the host plans from them (bug, fix in iteration 0).

## Baseline (2026-12-01 ~03:00Z, live steward records on the PVC)
- Season: tolls 14/35 rows done, 0/9 keystones, 0/5 builds released.
- Open job/training orders (11; asks excluded):
  - falador-charter: Smith to the furnace (85) ×1; train mine 77 -> 85 ×1
  - greenwardens: Woodcutter to the maples (45) ×6, magic trees (75) ×2, yews (70) ×1; train fletch 80 -> 85 ×1
  - iron-oath: Duelist to the green dragons (37) ×3, fire giants (60) ×3
  - ninth-altar: Crafter to the fire (14) / earth (9) / water (5) altar ×1 each; train magic 0 -> 56 ×1; train craft 0 -> 46 ×1
- Coverage: not measured yet (iteration 0 builds the tool). Expected: mostly `no-site` (maples/yews/magic on `wood-bows`,
  dragons/giants on `oath-hunts`, altars on `rune-line`, all unmerged) and `other-system`.

## Iterations
- **0, measure:** the coverage tool, structured order keys, `requirements.py` reading live steward records. Record coverage here.
- **1, deal:** `rebalance`/`best_site` serve `actionable` job and training orders for the fleet's own job kinds. Re-measure.
- **2+, by the tool's answer:** land the `no-site` capabilities the orders point at (site/behaviour definitions from the
  W branches), then extend dealing to the other job systems. Pick the next step by what moves coverage the most.
