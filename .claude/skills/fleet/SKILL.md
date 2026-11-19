---
name: fleet
description: "Run, monitor, grow and debug the curriculum fleet (inside rcarmy, bots/crates/swarm/src/fleet.rs): the Quartermaster desk at Falador west bank, ore Gatherers at Rimmington, Doric's Quest questers, and the wide interim jobs (woodcut, mine, fish) dealt over many small sites. Use it whenever the user asks about the fleet, the curriculum bots, Doric's Quest bots, the Quartermaster or kits, \"grow the fleet\", \"how many bots are levelling\", or a fleet bot is stuck, lost or failing. Not for the RC army (that's rc-army)."
---

# Curriculum fleet

Plan and why: docs/CURRICULUM.md. The fleet runs **inside rcarmy** (one process, roster, control file, status file and
hot reload; user, 2026-11-16: no parallel systems). Its jobs (`Job::is_fleet`: Quartermaster, Gatherer, Quester,
Woodcutter, Digger, Fisher) are planned by `bots/crates/swarm/src/fleet.rs`: `fleet::think` is called from rcarmy's
session before the RC planner. Accounts are "<Given> <Trade>" with password `rsarmy-fleet`. `Digger` (drop-mining) is
deliberately not `Miner`, so the RC army never recruits it as a ferry.

## Run it (through rcarmy; see the rc-army skill for start/stop/reload)
- Size: in `.tui/rcarmy-control.json`, `"fleet": {"size": 343, "gatherers": 6, "questers": 10}`. It grows one bot per 2 s
  poll, and new logins are capped at 2 per 2 s.
- Status: `.tui/rcarmy.json` → `"fleet"` (members, jobs, sites, Quartermaster stock, kits, doric_done, per-bot rows).
  Fleet bots are not rows in the RC army table.
- Code change: `scripts/rcarmy.sh reload` (every bot stays logged in).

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

## Fish desk and lines (2026-11-17)
**Fish desk:** `fleet.cooks` cooks (control file; default 6) are drafted from the fishers with the best cooking. They stand
on the Rimmington range's approach tile (2969,3209), inside the range room (x 2963–2970, z 3209–3216; `cook_wait` 2969,3218 is outside its north door, so a cook arriving there must walk in).
- A full fisher joins the one shared `fish_line` only while it's shorter than 2 per cook in the room; otherwise it drops
  its catch. The next idle cook takes the head, and the fisher trades over all its raw shrimp and anchovies.
- The cook cooks one fish per `UseOnLoc` and drops the food. Cooks carry **nothing**, so a 27-fish load always fits.
- A fisher gives up after 120 s and drops its catch.
- Status lives at `fleet.fish_desk`; events look like "fish desk: <cook> ← N raw fish from <fisher>".

**Lines** (`swarm::line`, `bots/tools/gen-lines.mts`) put waiting bots on precomputed tiles, the way the RC runners wait
round the altar: position k stands on tile k. To give another desk a line:
1. Add `{"head": [x, z], "box": [x0, z0, x1, z1], "skip": [[x, z]]}` under `lines` in `gen-fleet-sites.py`. Head is the
   tile beside whoever serves the line; skip the server's own tile.
2. Run `python3 bots/tools/gen-fleet-sites.py && scripts/gen-routes.sh fleet`. It must print `ok line <name>: N tiles`.
3. In the waiting loop, call `crate::line::stand(name, k, w, out, &mut moved)`, with k = the bot's index in the queue.

**Rimmington range room pitfalls:**
- The range is `forceapproach`: it can only be used from the west, at (2969,3209).
- The Rimmington fireplace never cooked, so it isn't used.
- Bots idling within 6 tiles of the range stood outside the room's east wall at x=2971. Use the room box.

## Bronze smiths (2026-11-17)
`fleet.smiths` smiths (default 4) are drafted from online Diggers carrying ≥5 coins. They get the accounts that the
iron pipeline needs to Smithing 15. Each loop (`smith_plan`):
1. At the Varrock SE mine, pick up the copper and tin the Diggers drop (`TakeObj`), up to 13 of each. Mine it if
   there's none on the ground.
2. At the Lumbridge furnace, smelt one bar per use.
3. Buy a hammer (Lumbridge general store, stock index 6) if needed.
4. At a Varrock west anvil, "Make 10" of the item with the most bars per item: dagger, scimitar from level 5,
   warhammer from level 9.
5. Drop the products and go back to the mine.

About 250 xp per loop.

**Engine facts that cost a deploy:**
- Using ore *on* a furnace smelts **one bar, with no menu** (`smelt_ore_single`). The "Smelt 10" menu only opens from
  the furnace's own op. A "wait for 10 bars" after it timed out at 45 s per bar.
- The anvil's use opens the main `smithing` interface (994). Make 10 = `inv_button3` on `smithing:columnN` (1119+)
  with the product's obj and slot.
- Any client op packet (drop, wield, click, non-op walk) runs `clearPendingAction` → `closeModal` → **clears the weak
  queue**, which cancels smelting and cooking loops. Send nothing while a loop runs.
- No town has a furnace, an anvil and a bank close together (Falador furnace 26 from its bank, Varrock west anvils 11).

## Iron, the trade engine, the treasury, pickaxes (2026-11-17)
**`swarm::desk` (desk.rs) is the trade engine for every new desk.** Don't hand-roll a trade loop. You give it a
`DeskSpec` (name, flow to the owner or to the partner, spot + radius, timeout, requeue rule), call `owner_tick` from
the owner's think at the spot and `partner_tick` from the partner's.
- Success is the owner's per-item inventory delta, never "the window closed".
- Each trade logs `RATE desk <name> <owner> ↔ <partner>: … trade Nt`.
- Status is in `fleet.desks`. The army desks can move onto it one by one (peer rsarmy-3f reviews).

**Iron sites:**
- Varrock SE and Rimmington Diggers bank their own ore and bring 150-note batches to the Quartermaster.
- The western hub (Ardougne zoo, Fight Arena) banks locally; get there by boat (nav `_boats`, 60 coins).
- Bots short of the fare pickpocket it at Lumbridge (`earn_fare`).
- Western re-tool is at the Port Khazard shop.

**Smiths at Smithing 15+ (`iron_plan`):**
1. Take ≤300 iron-ore notes at the Quartermaster's `qm_iron` desk.
2. Un-note them at the Falador west bank.
3. Smelt at the Falador furnace (2975,3368), one use per ore. Half fail without a ring of forging.
4. Bank the bars. At 100 banked, smith them at the Varrock west anvils: Make 10 of the most-bars item
   (platebody from 33).

**The treasury:**
- The Treasurer (a former thief) stands at the thieving spot.
- `coin_in`: a thief with ≥2,000 coins hands them all in.
- `coin_out`: a worker that registered a target total in `fleet.coin_need` gets the shortfall. Registering the
  target, not the amount, is what stops double payment.

**Pickaxes (`pickaxe_trip`):**
- Mainland Diggers buy the best tier their Mining allows: steel 6, mithril 21, adamant 31. Rune is off.
- The route is coins → the Dwarven Mine trapdoor (3019,3450) → Nurmof (2998,9844) → the ladder up (3019,9850).
- An out-of-stock tier is skipped for 15 min.
- Bots can't wield steel+ at Attack 1. The mining script takes the best pickaxe held, so tiers ride in the
  inventory, and `KEEP` holds every tier.

**Gotchas:**
- **Never call a function that takes `sh` inside an `if let`/`match` whose scrutinee locks `sh`.** In Rust 2021 the
  guard temporary lives through the whole block, and `std::sync::Mutex` isn't re-entrant. Bind it with `let` first:
  `let t = treasurer(&sh.lock().unwrap()); if let Some(t) = t { desk::partner_tick(.., sh, ..) }`.
  2026-11-17 19:33: the first thief at the new coin desk froze every rcarmy thread, and all 487 bots dropped.
  Grep before pushing: `grep -n "if let .*sh\.lock()\|match .*sh\.lock()" bots/crates/swarm/src/*.rs`.
- `gen-routes.mts` exits 1 when a route FAILs. `gen-routes.sh fleet` must still run `gen-lines.mts`, or `_lines` and
  `_boats` vanish.
- A route's start tile is a nav waypoint.
- A site is "unreachable" only if Lumbridge (with fares) can't reach it.
- Only deaths while walking a route block roads.

## Generic couriers (Job::Carrier, 2026-11-18)
Design: docs/COURIER.md. Code: bots/crates/swarm/src/courier.rs. ADR in docs/DECISIONS.md.
- Control `"fleet": {"carriers": 3}` (default 3). They're drafted from online Thieves with Thieving ≥ 46 (the Ardougne
  druid tower's lock). Status: `.tui/rcarmy.json` → `fleet.carriers` gives phase, magic level and xp, hp, food and casts left.
- Phase 1 trains Magic to 50: strike spells (`Action::CastOnNpc`, OPNPCT, one cast per action) on the Falador-farm
  chickens (npc 41, hit 0) and cows. The staff of air comes from Zaff (memberstaffshop **slot 3**). Zaff stocks 2,
  so a sold-out courier buys air runes for 15 min. Food is the cooks' dropped shrimps at the Rimmington range.
- Runes come from two shops, Betty (Port Sarim, 0.1×–5.1× cost) and Aubury (Varrock, 1×–6×). Batches are budgeted at
  the cap, and coins come from the treasury in 4-batch lumps. Each shop restocks only 600 runes an hour, and every strike
  takes a mind rune. So `FAIL shop at npc 583/553: out of stock` is expected: the courier marks that rune short there for
  10 min (courier.rs `SHORT`), casts what it holds, then buys elsewhere. Every courier at "rune shops sold out" means
  supply is the limit (docs/COURIER.md).
- A courier frozen in one state with no log lines: look for a lock held across a second `lock()` of the same static.
  The crate is Rust 2021, where an `if let X = M.lock()…` guard lives to the end of the block (the BOUGHT deadlock,
  2026-11-18). A hot reload then restarts those sessions fresh ("not ready").
- A hot reload resets the per-courier Zaff memory, so a staffless courier walks to Zaff once more.
- `Job::Courier` is a different role: the RC bank pipeline's note carrier.

## Query history (scripts/q)
rcarmy appends `.tui/metrics/{events,snap}-YYYYMMDD.jsonl`, and `scripts/q` ingests them into SQLite. Canned queries:
`sites`, `jobs`, `idle`, `deaths`, `events`, `runelord`, `bot "<name>"`; anything else through `scripts/q sql "..."`
(tables snap/main/events/sites, view `rate` for per-bot deltas). Answer "is X working?" with a query, not by eye.

## Verify
`"fleet"` in `.tui/rcarmy.json` shows `kits_given` and `doric_done` rising; the log has `desk: kit → <name>` and
`<name>: Doric's Quest done → Woodcutter at wc_…`. Quote tick time with fleet numbers (`scripts/ticks.sh 100`).
