# Pitfalls hit (2026-11-16) and deaths

Moved verbatim from SKILL.md. Read before changing fleet planning, trades or routes.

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
