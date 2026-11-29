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

## Pitfalls hit (2026-11-16)
- Never run the route generator through a symlinked `server/` with relative paths: from a worktree it rewrote the main
  checkout's routes.json. `scripts/gen-routes.sh` now uses `$ROOT`.
- Two `sh.lock()` in one expression deadlocks silently.
- "Accepted trade." arrives before the inventory update: book the trade when the stock moves (`done_at`).
- Enqueue at the desk only with business; otherwise the desk picks a partner that already left.
- A route's first waypoint can be a whole 40-tile leg from its start: "on this route?" includes `route.from`.
- Doric's house: a target 3 tiles away was outside the wall ("I can't reach that!"). Arrival there is within 1 tile.
- Status levels read 0 until the server sends stats after login: don't judge a bot by them in its first seconds.
- Clay is the bottleneck: 2 rocks at Rimmington.
- Deaths: the server says "Oh dear you are dead!" (no comma). `"fleet" → "deaths"` in status counts them by "<site> / <nearest npc>".
  Most killers are ordinary aggressive monsters near a site (jail guards and young dark wizards in Draynor), not random
  events: `gen-fleet-sites.py` keeps work tiles 16 tiles from aggressive/ranged spawns (6 for cowardly). Escorts don't
  fix it, because those monsters respawn. A random-event monster ("It's not after you.") can only be fought by its
  target, so the counter is walking off (events.rs `NPC_GUARDIANS`: tree spirit, river troll, zombie; plus swarm,
  triffid, golem).
- When a site disappears from fleet-sites.json, its workers are reassigned on their next think.
- Fishing: one OpNpc per inventory, and no re-clicks while the server loop runs. A re-click mid-loop *ends* it
  (saltfish.rs2: op1 with `%action_delay` not now/now+3 falls through), so click again only when the spot moved, after
  a level-up or box, or after 60 s with no catch. Ceiling: shrimp 48/256 a roll every 5 ticks, about 2.2k xp/h at
  level 1 and about 4.4k at 23.
- Lost tools (a death keeps 3 items; the lost-axe random event leaves a handle): `retool()` gets the price from the
  treasury (`want_coins`), else the bank (Draynor), else by pickpocketing at Lumbridge. It then buys a net at Gerrant's
  or an axe/pickaxe at Bob's. The price is the shop's top (Bob's axe: 16 at full stock, 18 for the last one). A full
  pack banks its junk first, never drops it. Bob stocks 10 axes and gets one back a minute; on "run out of stock" the
  buyer pickpockets for 5 min (`TOOL_OUT`). 2026-11-17: `Action::Bank { until: Has(COINS) }` ended at once for a bot
  holding a coin or two, so 14 broke bots stood at the Draynor booth "thinking". Never pass an `until` the bot may
  already meet.
- A worker unpaid at the coin desk never re-plans (`at_desk`). `think` drops its need when the treasury can't pay it
  (no Treasurer online, too few coins, no slot: a full pack holding no coins can't take a trade), and after 10 min
  unpaid. Juno Baker (28 iron ore, 0 coins) failed 60 coin_out trades in a row and reset the desk for everyone.
- A message box blocks drops; World keeps `chat`/`main_if` until the caller clears them, so check once, not in a loop.
- Kit trades failed three ways after the merge (all fixed): drafted questers arrived full ("not enough inventory space";
  they bank junk first); a re-request in the one-frame gap between the trade and confirm screens closed the trade
  (no request/answer within 3 s of a window); a hot reload reset the desk's partner while a window was open (the
  Quartermaster now follows `trademain:otherplayer`, com 3417).

- 2026-11-17 audit (`scripts/q`): 280 woodcutters on 132 normal trees made ~200 xp/h each; `gather_op` rotated over the
  8 nearest trees only (now the whole site from a per-bot offset). 13/42 fishers idled behind a stale level-up box.
- Walking: `fleet::go` asks `nav::plan` first, which finds the shortest chain over every surface route, joins mid-route,
  and skips routes whose legs timed out 3× in 10 min. Add a route anywhere and every bot can use it.
- Dead nodes (2026-11-17, `tests/fleet_dead_nodes.rs`): workers clicked one tree or rock for 30+ min at 0 xp. A felled
  tree or empty rock is silent (the op on its old loc id is dropped with UnsetMapFlag), so only timeouts reveal it.
  - No tool and broke: `retool` (treasury, bank, then `earn_fare`, which waits at the spot when no mark is in sight).
  - Level under the site's `min` (the 18:23 world restart rolled ~290 bots' xp back): `under_level` reassigns. Mining's
    refusal is a mesbox (chat 356), not a message; rebalance only promotes.
  - A Digger's home rock is the n-th of `site.locs`. 3 timeouts in a row or its own "can't reach": skipped 10 min for
    that bot, which works rocks no Digger owns meanwhile.
  - "I can't reach that!" ends the op at once, but marks a loc fleet-wide only from 2 bots within 20 min
    (`FleetState::mark_unreachable`). One transient reply had marked all 9 willow_rimmington willows for good. A site
    with every loc marked tries them all.
  - Site data: a loc click walks to the tile nearest the loc's SW corner, so a tree fenced on that side says "can't
    reach" though it's reachable from the other (wc_varrock_2's x 3214 trees). It needs an `_approach` entry. Draynor
    Manor's dead forest walls in trees (wc_draynor_manor 11/30, wc_draynor_manor_2 17/30 from its arrival side).

- Poison food (2026-11-22): poison kills (no 1-hp floor), so every Woodcutter/Digger/Fisher keeps `GATHER_FOOD` = 2 food
  (`KEEP`), taken from the shrimps the cooks drop in the Rimmington room (`fleet::food_trip`; each bot claims its own
  pile). Trips from the trees are OFF (`FOOD_TRIPS_MAX` 0, 193113f): the room was bare at every arrival ("food: none to
  take at the cooks (0 shrimp tiles seen, 1 objs …)"), so only bots already beside the cooks take food. Fix the supply first. `state` → `fleet.gather_food` (`fed` / `online`, `trips`). The poison itself is tracked
  from its hits (`world::Poison`: any severity, the first hit's damage gives it). Smiths and the western hub carry none.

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

### Toll wood: maples, yews, magic trees and the Bowyer (W2, 2026-11-28; `swarm::wood`)
- **Tiers as data:** fleet.rs `TIERS` holds every log's levels (trees.dbrow, cut_logs.dbrow); `wc_tier` reads it (maple 3, yew 4,
  magic 5; it used to call every tier past willow "willow"). `gen-fleet-sites.py` emits `trees_maple` (all west), `trees_yew`
  and `trees_magic` (all west), routed with `--coins 100` (the boats), each with `log`, `crew` (default 6 / 2 / 2), `bank_load`,
  and `fletch` (yews only).
- **Crewed, never dealt:** `best_site` skips a site with `crew` (it would pile every WC 74+ bot on). `wood::crews` (in rebalance,
  the wood pod) fills each to `fleet.crews` (`scripts/swarm.sh ctl '{"fleet":{"crews":{"trees_maple":6}}}'` with SWARM=swarm-wood),
  else the site's `crew`, from online **Greenwardens** Woodcutters (kube label), never the steward, with the fares for a western
  tier. Yews take the best Fletching; maples and magic the best Woodcutting off the oaks/willows (shaft crew last). Over
  target: the lowest WC goes back to site work. Log: `WOOD <name>: <site> → trees_maple crew (k of n; ...)`.
- **Banked:** a full load goes to the nearest bank (BANKS has the **Seers' bank** since W2; chatmarket `seers`), everything
  but tools, coins and food (`fleet::deposit_junk`): never `bank_first`, which banks the coins a western bot needs for the boats
  home. The yews are fletched into unstrung longbows first (the Fletching climb) and those are banked. The bank view feeds
  Bot status.bank; steward.py `DIRECT_ITEMS` has the holder deliver maple logs (from 500), magic logs and the strung bows (from 1)
  to the Architect itself. A crew member east of the mountain travels to the tier's centre first (`wood::approach`): a spread
  tier has no centre walk, and gather's mountain guard drops trees across it (an eastern bot at Falador would idle).
- **The Bowyer** (`wood::bowyer`: the yew crew's best Fletching, 70+): Crafting 1 -> 10 on wool (shears from the Lumbridge
  general store slot 2, the Lumbridge sheep, the castle wheel; balls dropped), then flax from the 3 Taverley plants spun on
  the Falador wheel (0,2981,3314), a yew longbow fletched and strung at 70 and banked; at 85 it cuts one magic log on
  `trees_magic` and strings the magic longbow. Targets: `fleet.bows` (`{"yew_longbow":1,"magic_longbow":1}` default). Status:
  `state` → `fleet.wood` (tiers, crews, bowyer); its live `state` reads `bowyer: Crafting 4/10 on wool` etc.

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
## Adamant (slice 4, 2026-11-25; doc 11 (e) 4)
- **Ore:** `gen-fleet-sites.py` mines adamantite (Mining 70) where no hostile spawn reaches a rock, **the Wilderness included**
  (`ok_wild`), with webwalk risk ≤ 120 from the Quartermaster: `adamantite_lumbridge_swamp` (2 rocks) and
  `adamantite_pirates_hideout` (1 rock, Wilderness 54). Both bank at the Quartermaster's bank (every load to qm_in; a
  Digger carries only its pickaxe). Out: the hobgoblin mine (7 rocks, 24 hobgoblins 3-5 tiles away), the Dwarven Mine's 3
  (king scorpions 2-3 tiles, risk 152-161), Al Kharid (scorpions), Crandor and the Edgeville dungeon (no path), Karamja
  (no bank). A rock respawns in 800 ticks scaled by the player count (~700 ticks at 484 players): about 8 ore/h a rock.
- **Diggers:** the bar mix (`BAR_MIX` steel 4 : mithril 1 : adamant 1) deals adamantite a few Diggers. A Digger at Mining 70
  climbs off a short ore too (`ore_move` " (ore level)"), and a lower Digger refills its rock by ore demand.
- **Smelting:** only a 70+ furnace Smith smelts it (pick_recipe smelts it first). The Quartermaster keeps 6 coal per
  adamantite note (up to one 10-pack load, 240) back from smelters under 70 (`coal_reserve`).
- **Anvils:** adamant bars go only to anvil Smiths at 73+ (`smiths_bar`, `stock::bar_level`: the med helm). Stock: adamant
  scimitar 30 (75), med helm 30 (73); full helm, kite, legs and body 20 each wait for 77-88. With nothing under target a
  Smith can make, every target counts double (`RAISE`), so the anvils keep making steel and mithril kits.
- **Adamant levels / xp mode (2026-11-26):** with every piece at its raised target 8 of 12 Smiths gained nothing (1.5k xp/h each). Smithing
  xp is per bar (steel 37.5, mithril 50, adamant 62.5), so it is bar-limited. The **xp lead** (`fleet::xp_lead`: the online anvil Smith
  with the most xp under 88) alone smiths the best-xp stock piece its bars make (`stock::xp_piece`: dearest bar, then the biggest
  piece: platebodies), and the courier brings it bars the Smiths hold over `stock::XP_RESERVE` (adamant 300, mithril 1000, steel 4000;
  `anvil_short`, only when nothing else is short). The pieces stay in the lead's bank; they go to the Quartermaster only while its bank
  is under 2x target (`stock::wanted`). Live 99k xp/h for the lead (4 anvil Smiths made ~0 before). Gotchas fixed: `smith_ui` clicks the stock piece's "Make 10" before a held claim's "Make 1"; `anvil_short` appends the xp bars after the book's (an unfillable adamant bar must not hold them back); a Smith holding >= 5 usable bars skips the bar desk (`holds_bars_to_smith`).
- **Steels:** `duel::WEAPONS` starts with the adamant scimitar (slash style), so the book orders it from a 75 once a Smith
  holds 2 adamant bars. Pickaxes stay Nurmof's (rune for 45 of 79 Diggers); the adamant axe is not in the stock yet (the
  cross-pod axe drop is `MITHRIL_AXE` only).
- Watch: `state` → `fleet.qm.bars.adamantite`, `fleet.qm.ore_in.adamantite`, `fleet.stock.pieces.adamant_*`; log
  `YIELD mine 2104|2105`, `(ore level)`.
## Combat shifts (slice 3 pilot, 2026-11-25; farm.rs "combat shifts")
- Control `"combat_shifts": {"Fisher": 40, "Digger": 87}` (swarm pod; a plain number is the Fishers'): the first N of each
  job by sorted name are its pilots (`farm::SHIFT_JOBS`; the RC group's jobs never). Pilot i of a job's N starts at
  i x 86400/N s into each UTC day and lasts 2 h (stateless: survives reloads), so N x 2/24 are on at once per job (40
  Fishers 3-4, 87 Diggers 7-8): the pilot count is the cap. Coal at 87 Digger pilots: see docs/BACKLOG.md Done (item 2).
- **Diggers (2026-11-26):** a shift starts (a guild Digger: also at work underground, `farm::start_place`; food from the food desks first, 5-min postpone; bones buried on shift) on the surface with no ore and no ore notes held (right after a bank or QM
  hand-in; the Mining Guild's Diggers start when they surface at Falador east), never for a hub (Ardougne) site's Digger.
  Food: own bank, else the cooks' desk, else postponed (never the pantry: Fishing 68). Pickaxes are kept through the bank
  visits (`farm::shift_keeps`); no tool re-wield on shift; with its pickaxe worn it fights on the pickaxe tab (5576/5579/5577).
- Shift fighters run `duel::flick_frame` on their fight ctl (`farm::shift_flick`): Thick Skin at Prayer 1, zero drain.
- A shift starts inside the window (>= 20 min left) when the Fisher holds no raw fish (right after a fish-desk delivery).
  It keeps `Job::Fisher`; `fleet::think` calls `farm::shift_note` (before the events) and `farm::shift_tick`, and the
  Fisher arm of `fleet::plan` calls `farm::shift_plan`.
- **Kit (2026-11-28; supply.rs "kits for the combat-shift pilots", doc 11 slice 3):** pilots order house stock on the Steels' book
  (`farm::kit_tick` → `fighter_tick` `Orderer::Pilot`; ≤ `KIT_ORDERERS` 6 at once, on shift first, `farm::kit_rank`); a Smith withdraws banked
  pieces before smithing (bars only above the toll reserve); the courier delivers only on shift in the pen. `state` → `supply.kit`;
  logs `SUPPLY kit queue`, `SUPPLY order (shift kit)`, `SUPPLY smith withdraws`, `SHIFT guardian` (once a shift).
- Way in: food (anchovies, then shrimps: own bank first, else the cooks' food desk, whose owner keeps up to 6 anchovies
  inside its 20), the nearest bank (junk out, food and the whole banked kit in, one visit: `supply::bank_kit`), then the recruit pens
  (cows/chickens, after the farming Steels; goblins only when full). It fights with `duel::tick`: Attack 5, Defence 5,
  then the lowest; the unarmed buttons when bare-handed. No flee in the pen, no loot, eats below half hp.
- After the window: unwield the kit, bank it with the leftover food and loot at the nearest bank, then fish.
- Live: `state` → `farm.shifts` (pilots, windows_open, jobs{Fisher,Digger}, on[]: job, mins, gained, lv0/lv, pen, kit).
  A death on shift logs `DIED ... ; on shift, food N` (food at the last think: N = 0 is a bug). Log: `SHIFT start` /
  `SHIFT end: +X combat xp in M min (X/h)`. A hot reload restarts the shift record (gained counts from the reload). Kit: `on[].worn`, `kitted_on_shift`.

## Talisman farm (farm.rs pen `hobgoblins`, 2026-11-25; doc 11 (e) 5)
- Nature talismans only (no npc drops law in rev 274). The Wilderness hobgoblin mine, zone 3064-3116, 3734-3782, camp
  3088,3758; cap 6, gate hp 40 / att-str 25, first in `PENS` (the giants take the next 8). Food 6 like the giants; food bank
  and retreat at Edgeville (`food_bank`).
- Any pen takes talismans; law/nature are banked at once (`bankable_loot`) unless a runner load is due anyway (then they go
  with it), the rest with the next runner load.
- Check: `state` → `farm.kills_60m.hobgoblins`, `farm.talismans` (dropped, picked, banked, lost by kind). Logs:
  `TALISMAN <kind> dropped by npc N at X,Z`, `TALISMAN picked up|banked|lost`. Count the Steels in the zone, not the deal.
- After any swarm reload the Steels are stat-less for a while and walk to the open pens first; they're back ~10 min later.

## Rune gear from the Champions' Guild (supply.rs `guild_plan`, 2026-11-25; doc 11 (e) 6)
- Steels buy their own Guild-route orders (the Buyer has 0 QP; the door wants 32 both ways, varp 101; all 20 Steels have
  ~61). Scavvo (npc 537, 1,3191,3351): rune sword 20,800 (the weapon; WEAPONS head), chainbody 50,000, platelegs/plateskirt
  64,000 (Defence 40). Valaine (536, 1,3193,3361): adamant platebody 16,640 (Defence 30). The .inv third field is the
  restock rate (ticks), not a price. Stock 1, restock 10,000-15,000 ticks (1.7-2.5 h) at `tick % rate == 0`.
- Flow: order (`order_for` Route::Guild, only when it beats the Smiths' and the Buyer's piece) → claim (one Steel per ware) →
  coins from the Treasurer (rcarmy's coin_out partner block, `guild_coins`) → webwalk up (door rule `championdoor` in
  gen-webwalk.mts) → Shop → wear → bank the replaced piece → back. A bought or sold-out ware is left alone 20 min (`GUILD_RETRY`,
  marks in `.tui/rune-next.json`, survive reloads). Coins over 15k with nothing open are banked and withdrawn for the next buy.
- Sold out reads "You don't have enough coins": the empty slot's price is above stock-1 price. Guild orders sit on the book for
  hours by design (stock 1, 80-150 min restock): an old Guild order with no progress is not a fault; check `supply.guild.buys`.
- Cap: `GUILD_CAP` 1.5M, ledger `.tui/rune-buys.json` (survives restarts). Deaths: at most 3 pieces (weapon, body, legs), the
  3 priciest a Steel holds, so death.rs2 keeps them anywhere (rune is worn at the Wilderness pen too).
- Check: `state` → `supply.guild` (spent, bought by item, buys, visits, misses, claims, next, coins). Logs: `RUNE claims`,
  `RUNE buying`, `RUNE buy <item> <price> for <Steel>`, `RUNE miss <item>: sold out`, `RUNE coins from the treasury`.
- After a map change: regenerate webwalk in the shared checkout and `scripts/swarm.sh webwalk-deploy` (the live bots
  render on the webwalk pod).

## Steels' loot, Prayer 43, the loot runners (2026-11-25, farm.rs "loot and Prayer", courier.rs `loot`)
- **Pickup** (`farm::is_loot`, every pen): coins, runes, arrows, herbs, uncut gems, limpwurt, key halves, rune javelins,
  adamant/rune drops, talismans, bones, and the pen's own item. The junk (iron/steel gear, beer, goblin mail) stays down.
  Before this the pickup wanted only `pen.loot`, and the giants (`loot: 0`) took nothing but talismans (Ivo Steel).
- **Bones by Prayer** (`PROTECT_PRAYER` = 43): below 43 a Steel takes its own kills' bones before the next target and buries
  every bone held at once (never kept or banked). At 43+ bones are loot and go with the runner's load.
- **Hides** are kept only in the cows pen. 15 of 20 Steels had carried 13 hides each into the giants and the Wilderness.
- **Runners:** one guild Fisher per pen (`loot::draft`: most hp, not on a shift) becomes a `Job::Carrier` tagged `loot_giants`
  or `loot_hobgoblins`. At the giants (an Iron Oath toll pen) an online Oath Hide Runner with base Hitpoints ≥ 30
  (`MIN_TOLL_RUNNER_HP`) takes over instead; a weaker *army* runner goes back to hide running (`weak_toll_runner`), a guild
  Fisher never does. `courier::special` keeps it, like the food couriers, out of the carriers target, the shipper, the
  deliverers and the weapon orders. It banks everything at the Edgeville booth, then stands at its meet spot with an empty pack:
  - giants: 3097,9872 by the trapdoor (risk 6). 3110,9907, past the north door, took Bo Chandl (16 hp) to 7 hp on the way;
  - hobgoblins: 3088,3722.
- **The trade:** with ≤ `WTS_AT` (6) free slots and a load of ≥ `LOAD_MIN` (4) slots, a Steel walks to the spot while the runner
  is open (`open_to`). The load (`runner_load`) is everything not kept; coins stay (they fund the rune gear buys). It says
  `wts loot <slots>`, the runner answers `<name> trade me` or `<name> no loot`, and one ToOwner trade moves the published offer
  (`loot::offer`: both sides read the same load). The Steel then walks back to camp. It gives up after 5 min and uses the bank
  rule for 10 min. A runner closed or missing: the old bank rule at ≤ 2 free slots, now from the dungeon too.
- **Check:** `state` → `fleet.loot_runners.<pen>` (runner, open, loads_60m, loads_banked, items_taken, banked by obj) and
  `farm.fighter_kills_60m`. Logs: `LOOT due`, `LOOT gave`, `LOOT RUNNER answer|took|bank|banked load #n`, and the status line
  `LOOT RUNNER <pen> · … loads in the last hour …` every 3 min. Burying shows on `FARM buried bones` (every 10th) and in
  `duel.bots[].pray`.

## Desks, smiths, iron, the treasury, couriers
The dated detail (fish desk and lines, bronze smiths, iron and the trade engine, the treasury, pickaxes, generic
couriers) is in `reference.md` next to this file. Read the section for the job you're touching before changing it.

## Query history (scripts/q)
rcarmy appends `.tui/metrics/{events,snap}-YYYYMMDD.jsonl`, and `scripts/q` ingests them into SQLite. Canned queries:
`sites`, `jobs`, `idle`, `deaths`, `events`, `runelord`, `bot "<name>"`; anything else through `scripts/q sql "..."`
(tables snap/main/events/sites, view `rate` for per-bot deltas). Answer "is X working?" with a query, not by eye.

## Gathering runs on `task::gather` (docs/TOOLKIT.md slice 1, 2026-11-21)
Woodcutters, Diggers, Fishers, Gatherers and Smiths' mining all run one loop, `bots/crates/swarm/src/task/gather.rs`:
claims, home rocks, refusals, fleet-wide unreachable marks (in `claims.rs`), a full pack, fishing spots that move. A
fix there reaches every gather job; don't add a gather loop in fleet.rs. Exec failures are typed (`exec::Fail`:
`f.loc()`, `f.kind`), so match the failed action and never parse `why`.
- Yields: `YIELD <task> <src>: n · items · p50/p90 ticks per item · items/h per bot`, once a minute per source.
- xp/h by job and site: `bots/tools/xph.py --secs 240` (two status samples of swarm + swarm-wood). Use it for every
  before/after claim, and keep windows ≥ 4 min: a 150 s window caught iron Diggers mid bank-trip and fishers mid
  spot-move.

## Verify
`"fleet"` in `scripts/swarm.sh state` shows `kits_given` and `doric_done` rising; the log has `desk: kit → <name>` and
`<name>: Doric's Quest done → Woodcutter at wc_…`. Quote tick time with fleet numbers (`scripts/ticks.sh 100`).

## Fishing tiers: the Fishing Guild (2026-11-25, fish_tiers)
- Sites `fish_guild` (npc 312 op1 Cage = lobster, lobster pot, cap 35) and `fish_guild_harpoon` (op3 = tuna/swordfish, harpoon, cap 20),
  Fishing 68, generated by `gen-fleet-sites.py` (fields `op`, `tool`, `tool_slot`, `tool_price`, `raw`, `cooked`, `burnt`, `desk`, `cooks`).
  The guild door (2611,3394) is a gated webwalk transport (gen-webwalk.mts `loc_2025`, Fishing 68): regenerate the map data
  (`scripts/gen-webwalk.sh`) and `webwalk-deploy` when it changes. It is west of White Wolf Mountain: the boat fares apply (70 coins).
- **Desks are per site now** (`desk_site_of`): a Fisher/Cook trades only inside its own desk; Rimmington keeps shrimps/anchovies
  (empty `raw` = RAW_FISH/COOKED_FISH, the food desk, `scale_cooks`); the guild has `cooks` (10) fixed Cooks who cook at the range
  (2616,3396), drop burnt fish and bank the cooked fish at the guild booth (stock = the Cooks' own banks; a Carrier intake to the
  Quartermaster is a later task).
- **Tools:** best_site (`can_deal`) deals a tier only to a bot holding its tool. A Rimmington Fisher at the tier's level is sent to
  Gerrant's for it (`fish_upgrade`: at most 4 at once, carries tool + 2 boat fares + 10; Gerrant stocks 2 of each, 1 per 400 ticks).
  The tier caps are the Rimmington reserve (75 Fishers - 55 = 20 stay).
- Check: `state` -> `fleet.jobs`/`fleet.sites` (`fish_guild`), `kubectl logs ... | grep "fish_guild\|fisher → Cook"`.
- **The pantry (pantry.rs, 2026-11-25; chat market, docs/toolkit/09-chat-market.md):** the guild's food bank. Every
  trade in or out is one banknote stack (cert = obj + 1).
- **Owner:** pinned in `.tui/pantry-owner`: the first guild Cook by name, kept while it is a guild Cook, online or not.
  `tier_cooks` never moves it.
  - It stands on (2585,3417) south of the booth and never cooks or fishes.
  - It holds the stock as notes in its pack. A bank visit only turns loose or banked fish into notes.
  - Desks: `pantry_in` (ToOwner: note stacks in), `pantry_out` (ToPartner: raw notes to Cooks).
- **Fishers:**
  - A Fisher banks each full pack itself at the guild booth, with everything but its spot's one tool (coins, food,
    the other tool, event junk): 27 slots are fish (user: "just holding the tool they are using and nothing else").
  - Once its bank holds `FISHER_HANDIN` (200) raw fish in all, that visit withdraws every raw kind as notes.
  - At the booth it says `wts raw lobster <n>`, and the owner answers `<name> trade me`. A Fisher with a few fish never offers.
- **Cooks:**
  - With nothing to cook or draw, a Cook says `wtb raw lobster 200`. It gets a stack of at least `CHEF_MIN` (100), or
    `<name> no raw lobster` (wait 60 s).
  - It deposits the notes and draws a pack per bank visit.
  - Cooked fish go into its own bank, and at `COOK_HANDIN` (200) they go to the owner as a stack (`wts lobster <n>`).
- **Cooks fish while the pantry is short** (user: "can they fish instead?"):
  - Under one stack (100 raw), a Cook with nothing raw of its own runs the Fisher arm: it banks its own packs and trades raw
    stacks. It keeps `Job::Cook`.
  - It cooks again at two stacks (hysteresis: `pantry::fish_switch`).
  - Logs: `COOK→fish: pantry stock N` / `fish→COOK`. Status: `fleet.pantry.cooks_fishing`.
  - A toolless Cook buys a pot like a Fisher (retool): price + 2 boat fares from the Treasurer (`want_coins`), at Gerrant's or
    Harry's, whichever has stock. It never pickpockets for it (six did at Yanille and stood there hurt, 2026-11-25).
- **Cook trainees (2026-11-26):** the guild is short of qualified Cooks (Cooking 45 + Fishing 68) and no Fisher qualifies →
  up to 3 Rimmington Cooks (Cooking 45+, best Fishing first) go back to Fishing (`Cook → fish to Fishing 68`, `train_cooks`);
  the Rimmington draft skips them (`cook_trainee`); at 68 `tier_cooks` drafts them. Live: 9 guild Cooks, no guild Fisher had Cooking 45.
- **Fallback:** no answer in ASK_WAIT (120 s), and the asker joins the desk queue itself.
- What it replaced: RAW_BANK and the guild `fish_line` hand-off are gone; Rimmington keeps its line.
- Cooked stock: `pantry::cooked_stock(site)`, status `fleet.pantry.cooked`, is the owner's notes plus bank: one stack per
  kind for a courier leg. Steels can't enter, because the gate needs Fishing 68.
- Watch:
  - `state` → `fleet.pantry` (owner, stock, cooked, givers/cooks waiting, bank_visits, in/out desk stats).
  - Logs: `CHAT ask`, `PANTRY answer`, `PANTRY notes: bank visit N`, `RATE desk pantry_*` (items = the stack).
  - Every 5 min, `PANTRY <owner> stock … in S stacks F fish (avg) … bank visits … verdict`.
- Pitfalls hit on day one (all fixed):
  - After a hot reload, players already in view have no name (`pidN`: no appearance block), so the owner ignored the
    Cooks it had walked in with. `owner_listen` now resolves them by the live player index.
  - The owner was "first online Cook", so a reload's first think picked another owner, and Ned cooked his load. It is pinned now.
  - Per-pack trades made the owner the bottleneck: 84 trades per 10 min, 7-10 givers waiting, a 75 s median wait.
    Note stacks replaced them.
- Combat shifts: 2 deaths in one shift end it for that window (`farm::SHIFT_DEATHS`), and the pilot fishes again. Guild
  raw fish and the pot or harpoon count as the Fisher's (`raw_held`, `fisher_keeps`).

## The food desks and couriers (2026-11-26, courier.rs `food`; Steel side questsupply.rs `FOOD`)
The Steels' food: the pantry's cooked fish (swordfish, lobster, tuna) carried as note stacks, bank to bank, to two desks
(user: "better food than bananas (and not obtaining it himself)", "move the food from the fishing guild").
- **Desks** (`food::DESKS`): `edgeville` (`lobster_out`, Edgeville booth, target 20k, roster tag `lobster`) and `falador west`
  (`food_out`, Falador west booth, target 10k, tag `food_central`; the bank nearest Burthorpe). Each courier is a guild Fisher
  (Fishing ≥ 68, the guild gate; a new account can't enter) drafted by `food::draft` (most coins). `courier::special` and
  `pantry::is_cooked_taker` take both tags.
- **Pickup:** under 3/4 of its target (or under `EMPTY` 60), and only while the other desk is up (never both away), it takes
  4 boat fares from the Treasurer and asks the pantry kind after kind (`pick_ask`: the target split by the pantry's surplus,
  up to `PICK_MAX` 10k a stack). The pantry keeps `pantry::reserve` (5000 lobster for the combat shifts, 1000 of the rest).
- **Serving:** notes go into the courier's bank; the pack holds `BUFFER` 20 loose of one kind, the best heal its stock has
  (`best_kind`, edible.json: swordfish 14 > lobster 12 > tuna 10). A Steel asks that kind (`wtb swordfish 8`, at most
  `STEEL_MAX` 15 a trade); `<name> trade me`, or silence while the pack tops up, or `<name> no swordfish`.
- **Steels:** the quest role adds the stage's ration (`quest::food_short`, wherever survive::supply would fetch) as a `FOOD`
  need; the farm (`fighter_plan`) asks for a food pen (hobgoblins; giants only under Protect from Melee). `questsupply::trip`
  routes it (`food::route`): the desk at the Steel's nearest bank while open; else a PM meet (chatmarket.rs) with the
  central courier at the Steel's nearest bank (only while both desks are open); else the nearest open desk. Fallback to
  the own bank: no desk known for 60 s, or nothing served in 10 min (`questsupply::fallback`), for 10 min.
- **Check:** `state` → `fleet.food` (per desk: courier, open, stock, by_kind, serves, served, meets, pickups). Logs:
  `FOOD DESK <desk> stock N` every 3 min, `FOOD served <steel> <n> <kind> at the <desk> desk` / `… by PM meet at <bank>`,
  `FOOD pickup`, `FOOD answer`, the Steel's `QUEST <id> supply: n food from …` / `FARM supply`, `FOOD got`, and every food
  withdraw from a Steel's own bank: `FOOD from own bank: … (fallen back|not via the desks; desks: …)`.
