# Gathering on task::gather, fletching and the wood pod, headless arrows, coal and stock bank

Moved verbatim from SKILL.md. Read when touching woodcut/fletch/coal work.

## Gathering runs on `task::gather` (docs/TOOLKIT.md slice 1, 2026-11-21)
Woodcutters, Diggers, Fishers, Gatherers and Smiths' mining all run one loop, `bots/crates/swarm/src/task/gather.rs`:
claims, home rocks, refusals, fleet-wide unreachable marks (in `claims.rs`), a full pack, fishing spots that move. A
fix there reaches every gather job; don't add a gather loop in fleet.rs. Exec failures are typed (`exec::Fail`:
`f.loc()`, `f.kind`), so match the failed action and never parse `why`.
- Yields: `YIELD <task> <src>: n · items · p50/p90 ticks per item · items/h per bot`, once a minute per source.
- xp/h by job and site: `bots/tools/xph.py --secs 240` (two status samples of swarm + swarm-wood). Use it for every
  before/after claim, and keep windows ≥ 4 min: a 150 s window caught iron Diggers mid bank-trip and fishers mid
  spot-move.

## Fletching and the wood pod (2026-11-20)
- The woodcutters run in pod **`swarm-wood`** (group `wood`, control `fleet.mode: "wood"`; swarm runs `"nowood"`):
  `SWARM=swarm-wood scripts/swarm.sh logs|state|ctl|deploy`. Created by `scripts/swarm.sh split wood`.
- A full load is fletched first (`Action::Fletch`): normal logs → 15 arrow shafts (kept, banked at 3000); oak/willow →
  the best bow the level allows (dropped). Only normal logs make shafts in this content.
- The 44 on normal trees are the shaft crew. `fletch_swaps` moves a woodcutter up a tier only by Fletching (20 oak, 35
  willow), one-for-one with the lowest Fletching up there; Woodcutting level no longer promotes.
- Knives: the **Cutler** (control `fleet.cutlers`, default 1) stands on the Varrock spawn upstairs (1,3218,3418), takes
  each knife, and hands one per woodcutter at desk `knife_out` (level 1). It's saved as a Woodcutter at site
  "cutler" and restored on load. Status: `state` → `fleet.fletching` (tiers with knives, shafts held, stock, claims).
- Never send a client op while a fletch batch runs: any op closes the modal and clears the weak queue.
- **Trees, not sites (2026-11-20):** woodcutters work tier catalogs `trees_normal` / `trees_oak` / `trees_willow`
  (`spread: true`): every tree webwalk can walk next to from the spawn with risk ≤ 120, Wilderness included
  (`gen-fleet-sites.py tree_tier`, ~10 min: one `webwalk route` per tree, 12 at a time). Each bot claims the nearest free
  tree (`swarm::claims`: 1 per normal tree, 2 per oak/willow; "I can't reach that!" hides it from that bot for 10 min)
  and web-walks to it when it's over 14 tiles away. Measured right after: normal 7.0k, oak 11.3k, willow 14.1k xp/h per
  bot, none at 0 (the sites before: 0.5-3k normal, 4-12k oak/willow).

### Headless arrows: feathers travel, shafts stay (BACKLOG 12, 2026-11-26)
- The woodcutters fletch (their Fletching is 55-75, so this is xp, not unlocks). Their banked shafts stay in their own banks: only
  **feathers** cross pods (a Steel in swarm gives, a Woodcutter in swarm-wood receives; `fleet::think` `handing_feathers`).
  Shafts and feathers **stack** (no notes: `noted` stays off; the shaft/feather ids have no cert, `give()` would be obj+1 = the headless arrow).
- Entry in BOTH pods' ctl `handover` list (`ctl` replaces the list: read it, append):
  `{"from":"<Steel>","to":"<Woodcutter>","obj":314,"n":5000,"bank":"varrock west","tag":"r1"}`. A new `tag` runs the same pair again.
  One Woodcutter per Steel giver (a giver serves entries in order, 20 min each).
- `fleet::headless_step` (Woodcutter plan, before the knife trip): feathers held -> shaft stack out of the bank -> `UseOnHeld`
  feather on shaft (15 a use, 1 xp each, no delay) until a side is gone -> `DepositAll(HEADLESS_ARROW)` (the rest of the shafts
  go back by the `SHAFT_BANK` rule). Feathers and headless arrows are in `KEEP`.

## Coal and the stock bank (slice 2, 2026-11-25; docs/toolkit/11-fleet-progression.md)
- **Coal at the Mining Guild:** `gen-fleet-sites.py` keeps underground rocks (z ≥ 6400) that webwalk reaches from the
  Quartermaster with risk ≤ 120, and sets the site's `min` to the Mining level the way in needs (the guild ladder: 60).
  It banks at Falador east, and hauls notes every 2 loads. `fleet::at_underground_site` stops recovery from treating
  its Diggers as lost. Hub (Ardougne) iron Diggers are dealt east coal while iron is in surplus (`hub_surplus`), and
  they earn the boat fares at Yanille first. Measure coal by `qm.ore_in.coal` or the `YIELD mine` lines, not the QM's
  coal notes: the smelters draw those down at once.
- **Stock (`stock.rs`):** an anvil Smith with no book order smiths the stock's next piece (`STOCK`: the targets, mithril
  axes first) with "Make 10". There is no iron for xp any more. Pieces move as notes. The Smith banks them, and with 10
  banked hands the notes to the stationed courier (the ware_in desk). The courier banks them at Varrock west, and with
  25 banked runs them to Falador west and hands them in at qm_in. The Quartermaster banks them. Watch `state` →
  `fleet.stock` (`bank` = the QM's bank, `have` = the bank plus what's on the way).
- **Axes to swarm-wood:** desks don't cross pods, so a courier drops ≤ 10 mithril axes on the Cutler's tile (the knife
  spot). The Cutler takes what its Woodcutters lack (60 s after the drop), and the courier takes the rest back at 150 s.
  The Cutler hands them out at the knife desk. Look for `STOCK axe run` events and `fleet.stock.axes`.
