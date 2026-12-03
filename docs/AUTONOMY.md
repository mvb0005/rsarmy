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
- **Measured coverage (`bots/tools/orders.py`, 2026-12-01 ~03:00Z, records 7 min old): 0 of 23 bots ordered serve their order = 0%.**
  Why the 23 aren't served: `other-system` 10, `no-site` 9, `no-bot` 4, `actionable` **0**.

  | house | order (bots; qualified) | reason |
  |---|---|---|
  | greenwardens | Woodcutter: maples ×6, magic trees ×2, yews ×1 (104 wc >= 75 qualified) | no-site (branch `wood-bows`: trees_maple/yew/magic) |
  | greenwardens | train fletch 80 -> 85 ×1 | no-bot (Bowyer on `wood-bows`) |
  | iron-oath | Duelist: green dragons ×3 (20 qualified), fire giants ×3 (19) | other-system (Steels; pens on `oath-hunts`) |
  | ninth-altar | Crafter: fire, earth, water altar ×1 each (Runelord rc 99) | other-system (RC Crafters; altars on `rune-line`) |
  | ninth-altar | train magic 0 -> 56 ×1, train craft 0 -> 46 ×1 | no-bot (no branch trains them) |
  | falador-charter | Smith to the furnace (85) ×1 (1 qualified) | other-system (Smith roles, set once; tollpile on `charter-smithing`) |
  | falador-charter | train mine 77 -> 85 ×1 | no-bot (training sites on `charter-smithing`) |

  Fleet-dealt job orders on main (the only kind `best_site` could serve): 9 (all wood), all `no-site`. Nothing the dealer
  could serve exists on main today. `mithril_ore` (Digger, sites on main) is the one order that would be `actionable`, and
  it is not open. Order keys (`job`, `site_key`) are in the records from the next steward run; `orders.py` keys older
  records from `steward.GAPS`. The host copies of the records are stale; `liverec.py` reads the PVC (kubectl exec on the
  recorder pod, or the mounted files in the cluster) and refuses a record over 30 min old.

## Iterations
- **0, measure:** the coverage tool, structured order keys, `requirements.py` reading live steward records. Record coverage here.
- **1, deal:** `rebalance`/`best_site` serve `actionable` job and training orders for the fleet's own job kinds. Re-measure.
- **2+, by the tool's answer:** land the `no-site` capabilities the orders point at (site/behaviour definitions from the
  W branches), then extend dealing to the other job systems. Pick the next step by what moves coverage the most.

### Iteration 0 result (2026-12-01)
Built: order keys in `gap_requests` (`job`, `site_key`), `orders.py`, `liverec.py`, `requirements.py` on the live records.
Recommendation for **iteration 1**: coverage is 0% and **no order is `actionable`**, so a dealer hook alone moves nothing. Ship
both halves together, in this order:
1. Land `wood-bows` (sites `trees_maple` cap 69 min 45, `trees_yew` 36 min 60, `trees_magic` 8 min 75, plus its `wood.rs`/`fleet.rs`
   tier changes; the data-only commit 06896443 alone is probably not enough: main's `wc_tier` knows 3 tiers and the maple crews and banking are in `wood.rs`). That turns the 9 wood orders (6+2+1) from
   `no-site` into `actionable`: 104 qualified Woodcutters, all `greenwardens`, job kind `Woodcutter` which `best_site` already deals.
2. The dealer hook, three places in `fleet.rs`: (a) a new `order_gaps(s, name) -> HashMap<site name, i64>` beside `ore_gaps` (~492):
   per `site_key` site, the house's ordered bots less its bots dealt there (house from `s.kube.faction`, qualified by `skill_level`);
   (b) `best_site` (~446): put `Reverse(gap > 0)` first in the `min_by_key` tuple, before the band (the same slot `d` uses for ore);
   (c) `rebalance` (~690, the `workers` loop): an `order_move` beside `ore_move`, so `shifted` is true when `b` has an order gap and `c`
   has none; it spends the same 4-move budget, and never moves a bot off a site that has its own order gap. `assign_job` (~520)
   needs no change: it calls `best_site`, so new and re-dealt bots follow the orders too. Smith, Duelist and Crafter stay out.
3. Channel: `steward.py apply()` -> `control_patches()` merges per-pod JSON via `scripts/swarm.sh ctl` (kubectl exec writes the pod's
   control file); `rcarmy.rs read_control` (~975) polls it every 2 s and hands `deliver` / `reserve` / `steward` to their modules.
   Add an `"orders"` key the same way: `control_patches` puts the house's open fleet-job orders (`job`, `skill`, `level`, `bots`,
   `site_key`, `house`) into every pod's patch (a list replaces, so `[]` releases), and `read_control` calls a new
   `fleet::set_orders(&v["orders"])` that stores them in a static like `toll::set_control`. Each pod's `FleetMode::deals` already
   filters site kinds, so the wood pod deals `wc` and the others the rest.
Re-measure with `orders.py`: coverage should reach 9/23 (39%) from wood alone. Then `charter-smithing` (runite site, mining
training) and `oath-hunts` / `rune-line` need their own dealers (Duelist, Crafter): iteration 2, by what `orders.py` shows.

### Iteration 1 result (2026-12-01 03:19Z, measured 8 min after deploy 368f517d)
- Landed: wood-bows (W2) plus the order dealer (steward control "orders" → `fleet::set_orders`, `best_site` order priority,
  `rebalance` `order_move` with a 30 min dwell; crewed wood tiers take their target from the order).
- Live: 6 Woodcutters moved willow/oak → trees_maple (crew 6/6, the order closed); trees_magic 2/2 served; trees_yew
  1 still `actionable` (its crew was trimmed 2 → 1 as "over target" while orders.py counts 0 serving: a qualification
  mismatch, fletch 70). 0 LOGOUTs.
- Of the 9 wood bots ordered at baseline, 8 are placed with no agent in the loop. The tool reports 2/18 = 11% because a
  filled order leaves the open set. **Metric fix:** count orders closed by being served.
- Left: other-system 10 (Duelists 6 oath-hunts, Crafters 3 rune-line, Smith 1 charter-smithing); no-bot 5 (training:
  fletch 85, mine 85, magic 56, craft 46, craft 10). Three of those training orders gate keystones (magic longbow,
  runite ore, water orb), so **iteration 2 = deal training orders.**

## Iteration 2: deal training orders
- 2026-12-01 cause of "train mine 77 -> 85 trainable x1, serving 0": the mining pin only took a *free* slot (`pin_site_with`), and every
  Digger band was full (adamantite 3/3, mithril 10/10, coal 35/35 of 36 Diggers at 70+), so no gap existed and nobody moved, silently.
  Fix: the pin takes the highest band over its cap (best_site `og`, rebalance cap check) and rebalance moves another worker off it.

## Iteration 3: serve the Duelist orders (2026-12-01)
- Landed: `oath-hunts` (green dragons, fire giants pens; hunts.rs) merged with main, and the Iron Oath's open Duelist orders now size the
  hunts: `farm::refresh` deals with `hunts::cap` (the order's bots from `fleet::order_bots_for("iron-oath", pen)`, never over the pen's cap;
  30 min dwell after an order closes, then 0). A Steel on a quest holds no hunt slot, so quests in progress are never cut. GAPS `site_key`
  `dragons` / `firegiants` (farm pens, not fleet sites). `duel` state carries `pen` and `quest`; `orders.py` counts Duelists on the hunt.
- Safety: Wilderness pens go through the existing gates (hp 55, Prayer 37 / 43 flicked, food 8-10, Edgeville retreat, the keystone
  load goes to the runner as soon as it is whole). No new death policy.
- Coverage before 6/18 = 33% (job 1/11), after (steward run 03:47Z, 1 min after deploy 84c4c243): **11/18 = 61%** (job 6/11 = 55%);
  fire giants 3/3, dragons 2/3 (1 actionable, still walking). Deaths in the last 30 min: 2, both Troll Stronghold quest (before the deploy), none at the hunts.
  Left: other-system 4 (Crafters 3, Smith 1), no-capability 2 (magic, craft 46).

## Iteration 4: serve the RC Crafter orders (2026-12-01)
- Landed: `rune-line` merged (altar.rs, `site::ALL` fire/earth/water, talisman supply, wizards pen) and the Ninth Altar's open Crafter
  orders now open altar lines: GAPS `site_key` fire/earth/water; the steward marks an order `ready` only while its talisman exists
  (`altarReady`, from the Bot status.bank views); `altar::line_cap` reads `fleet::order_bots_ready("ninth-altar", site)` (30 min dwell,
  cap 3); `rcarmy.rs` deals one online Miner per crafter (event `orders: altar lines`), only in the RC pod, never Runelord, a house
  steward, crafter 2, a Feeder or a Courier. Held while the order stands; an explicit `altars` entry covers its site first.
  `orders.py` counts "Altar" bots on the site as serving and names `no-talisman`; `other-system` stays for Crafters with no altar.
- WIP patch (`rune-line.patch`) applied whole: `TAL_AWAY` still fits (handover.rs skips a retired side); the wizards-pen test was
  rewritten because main's `PENS` now lead with the Oath hunts (the pen fills after every gated pen before it).
- Measured (steward run 04:09Z, 12 min after deploy, 0 LOGOUTs in swarm-rc and swarm): coverage 9/15 -> **10/15 = 67%** (job orders 5/8)
  once Ada Slate took the earth line; that is the 61% figure's successor, on a smaller order set. RC health: swarm-rc xph10 82k before,
  111k after (xph60 99k): Runelord's body line and the xp rate are untouched (`rune: body`).
- Blocker: **fire and water talismans do not exist** (no Bot status.bank shows one); those two orders read `no-talisman` and open no
  line until the wizards pen (2 Steels, 2/128 a kill) drops them. Earth has 172 in the Steels' banks (the views fill as they bank). Ada
  Slate (RC 1) trains air to 9 first, then `talisman_moves` hands her an earth talisman.
- Left: other-system 1 (Smith), no-capability 2 (magic, craft 46), fire/water talismans.

### Iteration 5 result (2026-12-01, merged ddce6755, swarm pod deployed 04:43Z, measured 04:59Z)
- Cause: **npc 172 was never invisible.** In every old `FARM no target in wizards (... seen 0 ...)` line `last_op` was true: the fighter had just
  killed one of the two spawns and the other was dead too (60 s respawn, `seen` counts only type 172, not the nine young wizards 174).
  The old log (swarm-0, 03:58-04:40Z) already held a water talisman (Vic Steel, 3226,3375). What starved the pen was staffing: `IDLE_REDEAL` is
  60 s, equal to the respawn, so a holder was re-dealt to goblins for 15 min after every double kill, and the name-order deal (plus the
  Prayer-43 giants rank) pulled holders off the pen (`trip to the wizards camp dropped: not its pen now`).
- Fix (farm.rs, hunts.rs): `assign_sticky` (a holder keeps the wizards before any other deal), `WIZARD_IDLE` 240 s for this pen only,
  `wizard_cap` (2 while a ninth-altar fire/water order is open and not `ready`, +30 min dwell, else 1; hunts::cap), and a
  `WIZARD kill N (npc 172, at ...; pen kills so far M)` line per kill (talisman drops/pickups already log `TALISMAN ...`).
- Measured 16 min after deploy: 14 wizard kills (2 Steels, ~0.9/min), 0 idle re-deals and 0 dropped trips, **1 fire and 1 water talisman
  dropped and picked up**; `orders.py` coverage 10/14 = 71% (job 5/7); the water Crafter order is served, fire reads `no-talisman` until the
  fire talisman is banked (the views fill at the bank). Server LOGOUTs since the deploy: 0.
- Left: fire line opens once the banked talisman shows in a Bot status.bank; magic and craft-46 trainers; Smith.

### Iteration 6 result (2026-12-01, merged 7e951cc0, swarm pod deployed 05:11Z, ops image 05:11Z, measured 05:25Z on a manual steward run)
- Landed: `charter-smithing` merged (toll pile `tollpile.rs`, owed ore weighs 3x in the Diggers' ore demand, `minetrain.rs`, runite keystone site
  `runite_wilderness` min 85, `runite` Quartermaster trade, steward `PILE_JOBS`/`BAR_ORE`). Main won where they overlapped: the iteration 2 pin stays the
  only training mechanism; the branch's two Fight Arena training sites were dropped (they shrank main's `iron_fight_arena` 9 -> 2 rocks), only
  `train_iron_varrock_east` (min 77, cap 1) was kept, so `train mine 77 -> 85` is now **served** (Bram Miller on it).
- Smith order: GAPS `runite_bar` has `site_key ["furnace"]`; `assign_smith_roles` gives an unassigned Smith at the order's level the furnace
  (`furnace_order_ok`; set roles are never flipped); the pod state exposes each bot's `anvil`; `orders.py` counts a qualified Smith with `anvil == false`.
  Live it reads `no-bot x1`, no longer `other-system`: the only Smith at 85 is Zed Cooper (88, an anvil Smith), the best furnace Smith is Una Wright (77).
  The runite bar is also blocked by 0 runite ore (Mining 85 first). STEWARDS.md "Charter mining" options (a) one-off trip for Zed or (b) wait for a furnace Smith
  to reach 85 stay the user's decision.
- Coverage 9/14 = 64% before -> **11/14 = 79%** after (job orders 5/7 -> 6/7); the gain is the mining training row and the fire altar line. Left: no-capability 2 (magic, craft 46), no-bot 1 (Smith).
- Not merged: the Wilderness mithril sites (pirates' hideout, hobgoblin mine). `gen-fleet-sites.py` run here does not reproduce main's `fleet-sites.json`
  (it drops `coal/mithril_falador_underground` and `adamantite_pirates_hideout`, changes the trees), so the new sites and routes were patched in by hand.
  Regenerate only after finding what differs. Wilderness routes are never in `fleet-routes.json` (the ditch is boxed): `runite_wilderness` has none, like adamantite.
- Safety: 0 server LOGOUTs in swarm, swarm-rc, swarm-wood. Deaths in 20 min: 1 (a Duelist on the Troll Stronghold quest, not ours). Smith/Digger incidents since deploy: 4 desk-fail
  at `qm_iron` at the reload, 7 Digger incidents (target-gone 3, reach 1, flee-short 1), none on the new sites.
- Cluster note: the steward CronJob stalled after 05:07 (etcd timeouts, `UnexpectedJob`), so the measurement used `kubectl create job --from=cronjob/steward`.
- RC xph10/xph60 come from `scripts/rcarmy-health.py` (rcarmy.json `xph_10m`/`xph_60m`).

### Iteration 7 result (2026-12-01, merged 29d33042, swarm-rc deployed 5 times 05:51-06:41Z, ops image 05:51Z and 06:00Z, measured on the 05:57Z, 06:27Z and 06:47Z steward runs)
- **Order**: ninth-altar `train craft 0 -> 46 (stafforb)`, was `no-capability`. Now served by `potter.rs`, a Crafting trainer in the RC pod, dealt like the iteration 4 altar lines
  (`rcarmy.rs`: one online Miner, never Runelord / a steward / an altar-line crafter; kept while the order stands + the 30 min dwell; the name is saved in `.tui/potter.json`
  because a deploy otherwise deals another Miner while the first holds a pack of clay). It rides `Job::Altar` (a Miner on disk) and reports pod status `potters`.
- **Route, from the content** (not memory): Crafting 46 is 67,983 xp. `skill_crafting/scripts/spinning`: flax spins at Crafting 10 for 15 xp, but the only flax the
  east side can reach (risk 0) is Taverley's 3 plants (25-tick regrowth, ~6k xp/h, and the Bowyer's); Seers' 51 plants are over White Wolf Mountain (risk 1615 for a hp 10 bot,
  60 coins of boat fare). `glass/glass.rs2`: molten glass 20 xp, orb 52.5 xp at 46, but sand and soda ash (cooked seaweed, `cooking_generic.dbrow`) have **no producer and no
  stock** anywhere. Gold jewellery: no gold stock, ring at 5. Leather: no hides. **Pottery** (`pottery/pottery.rs2`, `pottery.struct`): pot (1) 6.3 xp, pie dish (7) 15 xp,
  bowl (8) 18 xp at the wheel, +15 xp fired (oven, 5 ticks a piece and a failure roll, left out). Clay is in stock: **the Quartermaster holds 4,021 clay notes** (the Diggers' clay,
  no consumer). Soft clay is clay on a bucket of water (`make_softclay`, the bucket comes back empty: one bucket does all of it), water from the Edgeville well (`well`,
  `water_sources.rs2`). Crafting 46 is ~3,800 clay; the QM stock covers it.
- **Station**: Edgeville bank + well, Barbarian Village wheel (webwalk risk 0 for hp 10, 28 s and 27 s). The wheel is approached from the WEST (loc rotation 2 turns
  `forceapproach=east` round; from the east tile the server said "I can't reach that!").
- **Supply by hand-over, not self-gathering**: steward `potter_moves` hands the trainer 1,500 clay notes when its bank holds under 300 (raw `handover`, giver = the QM at its desk,
  bank `falador west`; the first entry was issued with the Edgeville default and walked Ada Smith 150 tiles, fixed). Done at 05:59Z (QM pack 4021 -> 2521).
- **Code**: `exec.rs Action::MakeAtLoc` (the skill_multi3 Make X batch started by an item on a loc, as `Fletch` does with a knife), `potter.rs` (pure plan, 5 tests), `fleet::train_target`,
  `steward.py` (`TRAINABLE craft` to 99, `potter_moves`, `levels()` reads `potters`), `orders.py` (the trainer serves a craft order of its house), 3 new python tests.
  `cargo test -p swarm` (692+5), `test_orders`, `test_steward` pass.
- **Coverage** (orders.py): 11/14 = 79% before -> **12/14 = 86%** on the 05:57Z run (the craft row `served`; job orders 6/7). By 06:47Z it reads 10/12 = 83% on a smaller set:
  the fire/earth/water altar orders closed (vanished) by themselves. Left: magic 56 (`no-capability`), the furnace Smith (`no-bot`).
- **Live**: Bloodstn did a full cycle at 06:41Z: well (27 soft clay in ~3 min), wheel, level 2 (170 xp). 1,446 clay in its bank. At pots the rate is ~2k xp/h; at bowls (Crafting 8) it is
  ~5k xp/h, so ~12 h to 46. Expect it to be slow: softening is the cost (one `UseOnLoc` and one `UseOnHeld` a clay, ~6.7 s each).
- **Missing producer / limits**: a bucket (one, reusable) has no producer: the trainer takes a ground spawn (`BUCKET_SPOTS`; the Lumbridge one at 3225,3294 is walled in, dropped). The take
  timed out 14 times (`TakeObj` at 3026,3289) before it landed, and ended one session ("too many failures"); a Buyer supply of one bucket to the trainer's bank would replace it.
  No oven (15 xp a bowl more), so 2 buckets alternating and a 1.2 s resend would roughly double the xp/h (tick-perfect follow-up). Water orb itself (molten glass, Magic 56) is not this order.
- **Incidents** (`triage.py --job Altar --since 60`): 1 bot (Bloodstn): `reach` 14 (the bucket take), `fail-other` 2 (`make from` at the wheel before the west-side fix), `login` 3 (already logged in
  after the relog). Nothing else in swarm-rc. Bugs found live and fixed in the same session: wheel side, trainer identity lost on a restart (it was re-dealt to Ada Slate, an altar crafter),
  handover bank default.
- **LOGOUTs** (`kubectl --context rsarmy -n rsarmy logs <pod> -c rcarmy | grep -ac "server sent LOGOUT"`): swarm-0 0, swarm-rc-0 0, swarm-wood-0 0; every `swarm.sh deploy` printed 0 since the resume.

### Iteration 8 result (2026-12-01, merged b3242466 and 5 follow-ups, swarm-rc deployed 2 times, ops image 5 times)
- **Order**: ninth-altar `train magic 0 -> 56 (water_orb)`, was `no-capability`. Now served by `mage.rs`, a Magic trainer in the RC pod, dealt like the potter (one online Miner, saved in `.tui/mage.json`,
  rides `Job::Altar`, status `mages`; a candidate held in a hand-over is skipped: Ada Slate waited on the steward). `orders.py` counts it as the pin; `steward.TRAINABLE["magic"]`.
- **Route, from the content** (`skill_combat/configs/magic/magic_combat_spells.dbrow`, xp in tenths; cast delay 5 ticks in `player_magic.rs2`): Magic 56 = 184,040 xp. Wind strike (mind+air, 5.5 xp) to 17, then wind bolt
  (1 chaos + 2 air, 13.5 xp): ~13,500 bolts, 13.5k chaos, 27k air, ~16k xp/h at one cast per 3 s (~12 h plus banking). Fire bolt (22.5 xp) would halve the chaos but the keystone owes 18,000 firerune, so it is left out.
  Alchemy/superheat need fire; teleports and telegrab need law (4.2k, no producer); curses need water/earth (20k/5k). Stock (Bot status.bank): air 8.4M (Runelord's army), body 17.7M, chaos 16.7k, mind 6.4k, fire 29.7k, law 4.2k.
- **Missing producer**: chaos runes (the chaos altar line; GAPS has `chaosrune`, nobody runs it). The stock covers 81% of the route; it sits in ~157 small banks (Steels 3.5k, Thieves 3.6k, Diggers 2.9k, Fishers 1.6k).
- **Supply** (`steward.mage_moves`, raw hand-overs bank to bank, the trainer walks): air (30k, from a Miner, never the Crafter2/Mule/Feeder/BankFerry/Cook), chaos 1,500, mind 400 (level < 17), 25 swordfish. Givers are within 250 tiles of the trainer's
  bank (Ardougne/Yanille walks are webwalk-exposed, 1619 > 330), nearest big holder first; a Steel may give chaos/mind it never casts. Bugs found live and fixed: Crafter2 Quartz picked as air giver, far givers.
- **Safety gates** (mage.rs, tests): the pack holds one batch (100 casts; a pile in the pack is banked and one batch taken out); food first (no cast under 3 pieces, 5 carried); escape at hp <= 4 with no food to the refuge; the tick-eater
  flees to the refuge; chickens (hit 0) and the cows beside them only; no casting without a bank look; waits at the bank when the bank lacks a rune.
- **Coverage** (orders.py): 10/12 = 83% before; the magic row is `served` once the trainer reports (Bram Iolite, dealt 07:0x). Xp/h, runes used and incidents: not measured. At the time of writing the first hand-overs
  (air, mind, food at Varrock east / Falador east) were in flight and the trainer had not yet cast. Follow-up: measure `mages.xp_h`, `triage.py --job Altar`.
- **LOGOUTs**: swarm-0 0, swarm-rc-0 0, swarm-wood-0 0 (`kubectl --context rsarmy -n rsarmy logs <pod> -c rcarmy | grep -ac "server sent LOGOUT"`); both swarm-rc deploys printed 0.
- **Follow-ups**: a chaos stockpile at one bank (consolidation) to cut the trainer's walking; the chaos altar line; verify the Falador east bank to the pen walk and the cast rate live.

### Iteration 9a result (2026-12-02, merged 3ec2b9c7 + 3 deal fixes (06f38cf8, c0475137, 3e1b7b22), swarm / swarm-rc / swarm-wood deployed ~04:50Z, swarm-wood 3 more times, ops image 04:55Z)
- **Order**: greenwardens `train ranged 0 -> 50 (ranged_50)`. There was no Ranged order, so coverage could not see it. The target comes from the content: `levelrequire/scripts/tier50.rs2` has
  `[opheld2,magic_longbow] @levelrequire_ranged(50, last_slot)`. Delivering the Wardens' magic longbow keystone only needs Fletching 85 to string it, so Ranged 50 is the plan's chosen gate (the Wardens' own
  wielders), not a production need. Wired as a pseudo-need of `magic_longbow` (`GAPS["ranged_50"]`, `train_only`: it asks for nothing once the house's best bot has 50, so no bogus job row), `TRAINABLE["ranged"]`,
  `levels()` reads the pod status `rangers`, `orders.py` counts the trainer as the pin of its house's order (`bot_table`, `pinned`).
- **Who**: `ranger.rs`, dealt in `rcarmy.rs` like the mage: one online east-side (`!west_side`) Greenwardens Woodcutter of the wood pod that is on no crew, not the Bowyer, not a steward, not Unbanked-sworn, saved in
  `.tui/ranger.json`, kept while the order stands + the 30 min dwell (`valid` ignores `online`: a session down for a relog or a deploy keeps its place). It stays a Woodcutter on disk: `fleet::plan` gives its thinking to
  `ranger::plan`; `ranger::tick` runs the tick-eater every frame. Traps fixed up front: the fleet's tool-wield every 3 s (would put the axe back over the bow), `flees_attackers` (a retaliating chicken would send it fleeing
  from its own target), `wood::pick` (a crew pick must not take the trainer).
- **Route, from the content** (`skill_combat/scripts/player/player_ranged.rs2`, `configs/ranged/{arrows,bows}.obj`, `combat.constant`): Ranged 50 is 101,333 xp. Xp is the damage dealt, capped at the npc's hp; a shortbow shoots every 5-6
  ticks (`attackrate`). **The bow gates the ammo** (`player_ranged_check_ammo`: an arrow whose `levelrequire` is above the bow's is refused): shortbow/longbow are 1, so only **bronze and iron arrows (1)** fire; steel is 5, mithril 20
  (the oak shortbow, level 5, is the next rung and a Bowyer product). Arrows fly only from the worn quiver slot; a picked-up arrow lands in the pack and is wielded back (`Wield` until the pack loses it). **One arrow in five is destroyed**
  (`^dropammo_chance = 5`), the rest land on the npc's tile and can be picked up.
- **Pen**: Fred's chicken coop west of Lumbridge (5 chickens at 3185-3191, 3277-3279; gate 1553 at 3189,3279). Not the Falador farm (Bram Iolite casts there) and not the Lumbridge pens (farm.rs, Steels). Webwalk risk for a 10-hp bot:
  Falador east bank -> pen **0** (271 tiles, ETA ~85 s); Draynor bank -> pen 6; Varrock west -> pen 1 (244 tiles); Rimmington cows 220; Ardougne cows unreachable (1,643 > 330). The chickens hit 0. The trainer banks at Falador east.
  Feathers are left on the ground in 9a (a bonus for 9b: the arrow line wants them, 494k are banked already).
- **Stock found** (`bots/tools/inventory.py` over the login pod's 1,588 saves, 2026-12-02): shortbow 135 banked + 16 in packs (one each, the tutorial kit); **iron arrows 38k banked + 17k in Steels' packs**; bronze 2.1k banked; steel 13k banked + 11k
  carried (unusable with a level-1 bow); rune 84; feathers 494k banked; headless arrows 9k; arrow shafts 45.9M (83 bots); unstrung oak/willow/yew longbows 2.6k; no oak shortbow, no strung longbow, no arrowtips. 21 Greenwardens already bank a
  shortbow. Cheapest path = **hand over what is there**: no new producer in 9a.
- **Supply** (`steward.ranger_moves`, raw hand-overs bank to bank on the Wardens' record, the trainer walks to the giver's bank): one shortbow if its bank shows none, 1,500 iron arrows per ask (low-water 300), 25 swordfish. Givers: nearest big
  holder within 250 tiles of the trainer's bank, never the RC army's working jobs; a Steel may give (its arrows are loot). `toll.rs VIEW_EXTRA` now shows `shortbow`, `iron_arrow`, `bronze_arrow` in Bot status.bank (as each bot next
  opens its bank; swarm-0, swarm-rc and swarm-wood were all deployed).
- **Safety gates** (ranger.rs, 5 tests): food first (no shooting under 3 pieces, 5 carried); one batch of 200 arrows (a pile in the pack is banked and one batch taken out); never without the bow worn and 30+ arrows; escape at hp <= 4 with no food
  to the refuge and the tick-eater's flee; chickens only; no shooting without a bank look; waits at the bank when it lacks a bow, arrows (steel does not count) or food; a shot that gained no xp skips that chicken 30 s; an arrow tile is retried
  after 25 s only.
- **Coverage** (orders.py): 8/9 = 89% before; 8/10 = 80% with the new order and no trainer; **9/10 = 90%** with the trainer dealt (the ranged row reads `served`; job orders unchanged 1/2, the furnace Smith `no-bot` is the one left).
- **Live state at the time of writing: no shot fired yet** (xp 0). The trainer is **Fen Weaver** (Woodcutter, Rimmington willows; his bank has a shortbow and 131 iron arrows, 40 more in the pack), saved in `.tui/ranger.json`. What is pending is the
  food: hand-overs Bram Forger -> Fen 25 swordfish (Draynor) and Pip Steel -> Fen 1,500 iron arrows (Edgeville) are issued (`stw-tal-ranger-1796188242-*`) but neither giver has traded yet. Without 3 pieces of food the trainer waits (user rule).
  Once the food lands it banks at Falador east (withdraws a batch), walks to Fred's chickens and shoots. **First attack and xp: not seen.** Xp/h, arrows used per hour and the chicken kill rate: not measured.
- **Bugs found live, fixed (3 deal fixes)**: (1) the deal read `online` in `valid`, so pausing the first trainer (Eli Mason, to refresh a hand-over's names) re-dealt Fen Weaver; (2) `started` is in memory, so a deploy mid hand-over re-dealt the
  trainer over the dealt one; (3) at a restart the kube view (the houses) is not loaded yet, every trainer read as invalid and was dropped (the first control read printed `ranged trainer -> {}`): no deal before the kube view loads. The potter and mage
  share the in-memory `started` rule and the same restart window; they are untouched here.
- **Hand-overs after a hot reload stall** (found live, not fixed, the real blocker of the first shot): `others.names` and the build-area `order` are lost at a hot reload, and the server sends an appearance only once per viewer and appearance
  version (`rs-proto/pinfo.rs`), so a session that was reloaded sees "the receiver / giver is not in view" for every player it had already seen, and with a crowd that never empties the view it stays desynced until a relog. Wren Potter and Eli Mason, both
  at Falador west, waited 20 min for each other. Relogging one side (control `paused`, then un-pause) heals that session; it cost Eli Mason his place twice before fix (1). Every deploy of a pod therefore stalls the hand-overs in flight (mage and ranger).
  Follow-up for a stronger agent: re-request names after a reload (a relog of the sessions that wait on a hand-over, or an appearance refresh), or have a hot reload keep `others` in the snapshot.
- **Incidents** (`triage.py --since 60`, the trainer): none besides one `wait timed out` for the deliberate pause of Eli Mason. Nothing from Fen Weaver (it has not worked yet). **LOGOUTs**: swarm-0 0, swarm-rc-0 0, swarm-wood-0 0
  (`kubectl --context rsarmy -n rsarmy logs <pod> -c rcarmy | grep -ac "server sent LOGOUT"`); every `swarm.sh deploy` printed 0 (6 deploys). Fix ledger: `bot:Fen Weaver` `new` at 06f38cf8 (the first entry, Eli Mason at 3ec2b9c7, is closed `superseded`); it checks `fail`/relog-loops at the pen once it works.
  (Housekeeping: while pausing for the relog the swarm-0 control `paused` list was overwritten with `[]` once; restored to `["Cy Amber", "Siv Coral"]`, the Bot CRs' own pauses were never touched.)
- **Follow-ups / 9b**: (1) verify the first live shot: the shot rate, `xp_h`, arrows per hour (`rangers.<name>`: `quiver`, `bank_arrows`), the Defence xp (the attack style should be accurate: if Defence rises, send the style button once), whether arrows are picked back up, and whether the
  chickens are reachable over the fence from inside the gate; (2) the hand-over reload stall above; (3) **9b, the arrow line**: the model says ~5-6 ticks a shot (~600-700 shots/h), an average hit of 0.5-1.5 at Ranged 1-20 (4 xp a point of damage, ~2-6 xp a shot, ~1.5-4k xp/h) and 20% of the arrows destroyed
  (the rest picked up): ~120-140 arrows/h, i.e. ~4-6k iron arrows to 50 from the 38k banked + 17k carried, so the stock covers 9a; the real constraint is the **next rung**: past 5 a level-1 shortbow cannot use steel/mithril (needs an oak/willow/maple bow, i.e. the Bowyer's strung
  oak and willow shortbows: 2.6k unstrung longbows are in stock), and past 40 the xp/h wants rune-tier ammo (arrowtips from an anvil Smith, 494k feathers and 45.9M shafts are banked; the missing pieces are a Fletcher making headless arrows and arrowtips). These numbers are the model's, not measured.

## Season push (2026-12-02): iterations sized by Season rows, not by order coverage
User, 2026-12-02: "I don't think you are biting off big enough bites." Order coverage reads 90%, but `requirements.py`
shows tolls 22/35, keystones landing slowly, builds 0/5. Coverage hid the gap: **three owed rows had no order at all**.
The ninth-altar's fire/earth/water Crafter job orders closed on 2026-12-01 (`closedOrders` in its record), while 17,973
fire, 4,595 earth and 15,000 water are still owed. So no altar line runs. Quartz (crafter2, Runecraft 89) is pinned
to air (8.4M banked), and the Altar's own crafters make no stretch runes. From now on, each iteration is a bite that
closes Season rows end to end.

Open rows (requirements.py, 2026-12-02 ~06:00Z) and their next step:

| row(s) | blocker now | iteration |
|---|---|---|
| abyss/Altar firerune 27/18k, earthrune 405/5k, waterrune 0/15k | no production order after the job orders closed; no line dealt | **10** |
| cw/Altar water_orb keystone | Magic 39→56 and Crafting 36→46 (trainers served); unpowered orb needs molten glass (sand + soda ash: no producer); the potter's clay is out (QM 0 notes); 3 cosmic runes asked of the Oath | **10** (ETA + producer) |
| slayer/Oath dragon_bones 1/3, cw/Oath big_bones 300/600 | stock exists (2 bones held, 52k big bones); delivery and hand-over reliability | **11** |
| cw/Oath rune_scimitar | one held (Ada Steel) is working stock (likely wielded): stays with the fire-giants hunt, not a hand-over | 11 checks it, no gaming |
| cw/Wardens yew_longbow, farming/Wardens magic_longbow | Bowyer Crafting 10 + flax; Fletching 85 (~1.09M xp): a log-hauler funnel to one fletcher | 12 |
| abyss/Altar law_talisman, cosmic_talisman | Troll Stronghold Duelist deaths; big-net casket fishing not built | 13 |
| blast/Charter runite_bar, cw/Charter runite_ore | Mining 79→85 time-gated (~70 h); Zed's one-off smelt | 14 (check the rate only) |

Rune multiples (content `skill_runecraft/configs/runecraft.dbrow`: water every 19 levels, earth 26, fire 35): at
RC 89, water 5x, earth 4x, fire 3x, so ~3k + 1.2k + 6k essence. At crafter2's ~7.4k essence/h that is about 2-3 h of
crafting, if an RC-high crafter runs these altars. crafter2 only does air/nature (`crafter2.rs line()`). The fire/earth/water
lines are `altar.rs`.

- **Iteration 10 (ninth-altar stretch runes + water orb ETA).** It owns steward order emission (GAPS, production orders
  for owed rows), `altar.rs`, `crafter2.rs`, and a coverage check for owed rows with no order. Must close: fire, earth,
  water delivered. Also: a named glass/orb route with an ETA, and clay for the potter. Guard rail: Runelord xph10 ~171k.
- **Iteration 11 (logistics SLO).** It owns `handover.rs`, the message-drain audit across every job's think (7253ba90 was
  the second fix of the class after 74b652e4), and delivery routing. Measure hand-over outcomes per entry key from a
  durable source (a `dropped (the other side finished it)` is a success; REFUSED is route safety). Target: owed
  stock-payable rows delivered (dragon bones, big bones), receivers in every job answer, and the Ranged trainer supplied.

### Iteration 11 result (2026-12-02, merged 8b70c9c5 + 2ce27ac7 (+ d3c85c04); swarm / swarm-rc / swarm-wood deployed at 2ce27ac7, ops image 2ce27ac7; LOGOUTs 0 on every deploy)
- **Measure** (`bots/tools/logistics.py`, tests `test_logistics.py`): per entry tag, from durable sources: every pod's `.tui/handover-log.jsonl` (handover.rs and deliver.rs `log_outcome`: start/done/dropped_done/abandoned/refused/lost/cancelled/retired, with `why` and age)
  and the steward ledger `handover-ledger.jsonl` on the ops PVC (`steward.append_ledger`: issued with `at`, settled, expired, dropped; the record itself keeps only the last run). Classes: ok, refused/retired (kept out of the SLO), **empty** ("nothing to give": not a success),
  abandoned, lost, expired, cancelled, stuck (>15 min, no end). `--legacy-logs` rebuilds a baseline from the rotating pod logs.
- **Baseline** (`--legacy-logs`, ~16 h since the last restarts, errand start to end, no issue time): 118 errands, 26 refused (route safety, excluded), 92 counted: **16 ok = 17%**, **70 empty (76%)**, 6 abandoned (Ned/Sol Smith swordfish to the Fishers and Fen Weaver: the drain class).
  p50 101 s, p90 846 s for the ok ones. The old tally counted "done, nothing to give" as done: it was not a delivery.
- **Failure classes, by count, and the roots**
  1. **empty / phantom stock (70)**: Gwen Miller>Tuff dragon bone x20, Ada Slate>Ned Sunstone 405 earth runes x20, Barite>Ned Sunstone fire/water x16, Wyn Weaver chaos x5 ... The saves (1,588, `inventory.py`) show none of these items exist at the giver. Cause: Bot `status.bank` (the steward's stock) is a **merge patch that never
     deleted a key**: an item that fell to 0 stayed in the status for ever, and it was only refreshed while a bank window was open at publish (an errand's visit closed it first). The steward then re-issued the same empty hand-over every 10-50 min (Tuff's 300 big bones: delivered, never held).
     Fixed: `kube_bots::status_patch` nulls every viewable item the view lacks; `toll::publish_bank` after a giver's/deliverer's own bank look; `deliver` no longer believes a view older than its visit (`opened`); the steward restores an expired Architect delivery to `book` only up to the observed hold.
  2. **abandoned (6)**: the receiver never saw the giver's `:tradereq:` (the drain class, below).
  3. **refused (26)**: route safety (Ned Smith/Bo Chandl to the Architect, exposed 786 > 330 and Ardougne trips): left as is. Stranded-bot recovery is docs/RECOVERY.md.
- **Drain audit** (every consumer of `w.messages`): fleet::think drains at the top and re-adds the plant answers and `:tradereq:` (its desk loop, Treasurer/Smith/Cutler/Carrier/QM, reads the drained copy in the same think), `retain`s tradereqs after the events, and `clear`s after an errand; rcarmy's army path reads `w.messages` for the desks (Crafter, HideRunner, Mule,
  Buyer, Courier, Crafter2, ferries, Architect 131/168, chatmarket 636) and drains once at its end, after `handover::tick`. events.rs/woodtest/architecttest clear only in tests. **Root fix, not another retain**: `World::trade_reqs` records every `:tradereq:` (seq, who, time) at the packet and nothing drains it;
  `handover::tick` answers from it (fresh 6 s, once per seq via `Hand::answered`). Pins: `a_trade_request_survives_every_messages_drain`, `the_tick_reads_trade_reqs_not_messages` (handover.rs source must not read `w.messages`). The desk readers (heard_request) still depend on `w.messages` inside their own think; the pin covers handover only.
  Quiet: the per-message HANDOVER msg line and the per-request tradereq event are gone; the state/why lines are every 5 min.
- **Oath rows** (saves, ground truth): **dragon_bones 1/3**: the world holds 2: the Architect's 1 (delivered) and **Ula Steel's 1, banked** (a Duelist: protected working stock, left alone: the smaller safe option). Gwen Miller's was a phantom. A third does not exist: **blocker = one more green-dragon kill**, so the row maxes at 2/3 even with Ula's.
  **big_bones 300/600**: 62k real in the Steels' banks (Bo Chandl 8,856 ...); Tuff holds none (his 300 was the phantom). With the status fixed the steward sees Tuff at 0 and consolidates a real giver to Tuff, then Tuff to the Architect. Not yet observed (Tuff's status still read 300 right after the deploy: it clears at his next errand/publish). **rune_scimitar 0/1**: Ada Steel's is in her bank (not worn), a Duelist's working stock: untouched, stays with the fire-giants hunt.
- **Ranged trainer**: Fen Weaver shoots: Ranged 45, 61,636 xp, 3.8k xp/h, quiver 1,236 iron arrows, food 8 (hand-overs Pia Baker 616 + Wyn Weaver 590 arrows, Ivo Steel 1,500 arrows, Finn Scoria 8 swordfish landed; Pip Steel/Bram Forger's entries were superseded by these).
- **Re-measure**: the durable log starts at the deploy, so the window is minutes, not hours: **not measured**. Run `bots/tools/logistics.py --hours 24` after a few steward cycles; target >= 90% of non-refused entries ok within 15 min.
- **Left**: the 90% target unverified; Ula's dragon bone (needs a Duelist-loot exception in `giveable`); the hot-reload view desync of 9a (hand-overs after a reload); desk readers still on `w.messages`.

### Iteration 10 result (2026-12-02, merged e92d5e6d, a steward fix + strong crafter + mage fix; swarm-rc deployed twice (e4a1efe1, ab3bad00), ops image rebuilt twice)
- **Root cause**: `steward.plan_house` called `gap_requests` only at `total == 0`. The first runes banked (191 of 17,973 fire, 405 earth, 54 water) made it false, the Crafter orders closed (12-01), the `altar.rs` dwell sent
  the crafters back to mining, and `closed_rows` keyed holders on job `Crafter` (never "Altar"), so the closed orders read `vanished` and never entered the coverage denominator: the blind spot. Fix: order while `total < owed`
  (n = the shortfall); held >= owed is delivery-pending (iteration 11's dragon_bones 2/2, rune_scimitar 1/1 stay order-free). Regression test `test_a_stretch_row_that_banked_a_few_keeps_its_production_order`.
- **Check**: `orders.blind_rows` (orders.py output `BLIND:` lines, requirements.py `BLIND:` lines, `delivery pending` list). Live before the fix it named exactly firerune, earthrune, waterrune. An open ask covers a row (law/cosmic talismans).
  Also: no ask to the Oath for an altar talisman that exists (talisman_moves hands it over).
- **Who crafts**: control `crafter2` (Quartz, RC 89) is dealt one open altar site at a time, fire first, then water, then earth (`altar::strong_site`, rcarmy.rs deal); order-dealt Miners (Barite RC 21 earth, Bram Iolite RC 6 water) fill the other
  open sites. Reason: only Runelord (99) and Quartz (89) are over RC 21; multiples are fire 3x, water 5x, earth 4x at 89 against 1-2x for a trainee. Quartz returns to air (crafter 2) when no order stands (+30 min dwell). Crafts solo from its own
  bank (56k essence): 27 essence a trip, ~106 ticks a trip at fire (webwalk: bank to ruins 44 ticks, risk 0) = ~1.5k essence/h = ~4.5k fire/h modelled (**measured: only the first trip, 105/h, not steady state**). His 14 Feeders park in the air temple
  holding 25 essence (no Crafter2 owner) until he returns. No food on the altar line (risk 0 fire/earth, water 120).
- **ETA (model, not measured)**: fire 17.8k at 4.5k/h ~4 h; water after (3k essence, ~2.8 h); earth by the trainee, ~3 h. Delivery is the Altar job's direct giver path.
- **Bug found and fixed**: a deploy re-dealt the Magic trainer (Finn Scoria, Magic 39) to Cinnabar because `mage::started` is in memory and Finn was fed by a hand-over; now `.tui/mage-started.json`. Finn restored by hand in `.tui/mage.json`.
- **Stalls (iteration 11's)**: the fire talisman hand-over Sol Steel -> Quartz stalled twice ("giver is not in view" after a reload; relogging Quartz healed it; the steward then re-issued it).
- **Water orb route** (content): unpowered orb = Crafting 46 (glass interface, skill_multi3) from molten glass + glassblowing pipe; molten glass = bucket of sand + soda ash on a furnace (smelting.rs2); sand = empty bucket on a sandpit loc (maps: 2542,3103 Yanille side;
  2816,3341); soda ash = cooked or burnt seaweed (range/fire, level 1), seaweed from the big-net spot (fishing 16, ~4%/roll) or ground spawns; ground spawns of soda ash, bucket of sand and a pipe exist (m41_52, m38_49, m41_53/m44_52). No shop sells them.
  One orb needs one of each, so a one-shot gather trip, not a producer. **Not built**: the orb is gated by Magic 56 (Finn 39, 1.4k xp/h, ~150k xp to go ~ 100 h) and Crafting 46 (Bloodstn ~25k of 68k xp, ~2.4k clay), so the ETA is >4 days either way.
- **Clay** (not fixed): no Digger site on main mines clay (rocks 2108/2109; the Doric Gatherers that fed the Quartermaster were killed 2026-11-21, QM `ore_in clay 0`). Needs a `clay_*` fleet site (generator `ore_sites('clay')` in gen-fleet-sites.py) and a Charter Digger order
  (steward request with its own `house`). A regeneration of fleet-sites.json on this tree was not reproducible (590 changed lines), so nothing shipped.
- **3 cosmic runes ask**: not answered by any mechanism (asks are posts). 3,588 cosmic runes exist in the Steels' banks; a hand-over to the orb caster is a job for when Magic 56 nears.

### Iteration 13 result (2026-12-03, merged de938350; swarm-wood deployed at de938350 (hot reload, 0 LOGOUTs), ops image de938350)
- **Root cause of the yew keystone stall**: the Bowyer (Rhea Hewer, not Kai Tanner) stood at 2981,3315 and used her flax on the Falador wheel for 46 timeouts. The wheel (loc 2644, `forceapproach=south`, rotation 3 there) turns the approach side to the EAST tile (2982,3314); the Lumbridge wheel (rotation 2) is approached from the north, which is why wool worked. The failure text `use X on loc N: timed out` matches fleet.rs's "depleted rock" quiet filter, so it never reached triage. Fix: `wood::wheel_goal` travels to webwalk `loc_goal` (engine reach rule), east tile as the fallback; the UseOnLoc failure now carries the last 3 server messages (`heard [...]`).
- **yew_longbow**: spun, strung one of the 714 banked unstrung yew longbows (`taking an unstrung yew longbow out of the bank`: no log to cut), banked at Falador east, `stw-greenwardens-00092` issued by the steward. Delivery see below.
- **The funnel (smith-funnel pattern)**: one fletcher (the Bowyer) stands at Seers' bank (fleet BANKS[8], where the magic and maple crews bank) and cycles bank -> take 26 logs -> one Make X for the pack -> bank, nonstop (wood.rs `funnel_step`). Best xp/log first: magic shortbow at Fletching 80 (83.3 xp), then yew longbow (75), then maple longbow (58.3); all are 2 ticks a log. The magic logs it fletches leave 5 for the magic longbow. The logs come to its bank as **noted hand-overs** (one trade slot for 2,000 logs) from the crews' banks near Seers' (steward.py `fletch_moves`, chunk 2,000 magic then 3,000 maple, one entry in flight per fletcher, `bank: seers`); the existing handover.rs, no new trade code. Members: fletcher Rhea Hewer (Fletching 83, 2,761,202 xp; `.tui/bowyer-made.json` + her roster site `trees_yew` keep her identity across deploys); haulers Lia Weaver (2,304 magic), Kai Tanner (1,716 magic), the maple holders within 200 tiles of Seers'.
- **Numbers**: level 85 is 3,258,594 xp, so **~497k xp to go** (the doc's 1.09M was Kai Tanner's 80 -> 85). Ceiling (2 ticks a log, 26-log packs, ~7 ticks bank+menu per pack): ~2,450 logs/h = ~204k xp/h on magic logs, ~143k xp/h on maples. Supply: 4,020 magic logs (335k xp) + ~2.9k maples (168k). **Modelled ETA to 85: ~3 h of fletching after the logs land**; not yet measured, see below.
- **After 85** (coded, tested, no agent): spin both bowstrings on the one flax trip (the yew one and the magic one), `taking a magic log out of the bank` (the reserved 5), Make X the magic longbow (91.5 xp), string, bank, steward delivers direct; `bowyer-made.json` stops a second bow after each delivery.
- **Bug found live and fixed (35fb5cdb)**: right after her yew keystone, a second yew crew member with a higher Fletching (Zed Delver 84) became `bowyer()` (it was "max Fletching on the crew") while Rhea held the funnel's 2,000 log notes. The identity is now sticky on the volume (`.tui/bowyer.json`, seeded Rhea Hewer). Delivery (Rhea -> Architect, 24 min each way by boat) ran before the funnel could start: the stack should have been routed past the delivery; ~50 min lost.
- **Measured (live, 2026-12-03)**: the hand-over Lia Weaver -> Rhea Hewer 2,000 noted magic logs at Seers' completed (`done, gave 2000`); the funnel then fletches magic shortbows: **78 logs per 170 s, three packs of 26 = ~57 s a cycle = ~1,650 logs/h = ~137k Fletching xp/h** (bank_magic 2000 -> 1922 -> 1844). The 94 ticks a cycle against 52 ticks of fletching is ~42 ticks of bank + menu overhead: **the ceiling above (204k xp/h) is not reached; tuning the bank/Make X gap is the next gain**. Before: the yew crew's lead cut and fletched alone (a Woodcutter's ~500-800 yews/h at most, <=60k xp/h, never measured as a fletcher: it spent its time walking to the bank and the flax). **ETA to 85 at the measured rate: ~3.6 h of fletching (magic 335k xp = 2.4 h, then maples 162k xp at 96k/h = 1.7 h) = ~4-5 h with hand-over latencies.** Not measured to the end.
- **Left / not verified**: (1) the end of the funnel (85, the magic log from the bank, the Make X of the longbow, stringing, the banked bow and the delivery from Seers' to the Architect: risk 56 by webwalk) is tested in code only; (2) the second bowstring is the one spare Rhea banked (flax is two boats away if it is lost); (3) maple hand-overs are untested live (the magic ones come first); (4) Ranged 50 for the wielding requirement: Fen Weaver is at 45 (steward's `ranged_50` training order), it is not a delivery gate; (5) **main's docker build cache (`swarm-target`) went corrupt (undefined-symbol links) after concurrent builds**: worked around by bumping the workspace version in the build context only; the next image build by anyone may hit it. (6) altar::tests::control_parses_sites_and_reports_changes failed once in a full run, passes alone (iteration 12's, a shared-file race).
- **Tests**: `wood::tests` (funnel cycle, best-xp order, reserve, starved wait, 85 transition, wheel east tile), `FletchFunnel` in test_steward.py; `cargo test -p swarm` 721 pass.

### Iteration 12 result (2026-12-03, merged through d0cec2ea + the skill doc; swarm-rc deployed 3 times, ops image 4 times; LOGOUTs 0 on every deploy)
- **Fed stretch line** (`swarm/src/fed.rs`, skill rc-army "Fed stretch line"): Quartz (RC 89) crafts the owed fire/water/earth at the ruins' door, fed by crafter 2's 15 Feeders (no talisman for them: the nature Ferry pattern). Desk on the exit tile, 25 essence a trade, ~27 s a load. Measured at fire: **~9-10k runes/h** (300 in 108 s; a 6 min delivery trip each time it delivers). Fire owed 18,000: first lump of 1,575 delivered through the Altar's direct-giver path (`requirements.py` firerune 27 -> 1,602, now 2,688 delivered, 15,312 owed), **fire ETA ~1.7 h**; water (5x, Falador bank, food, walk risk 32) ~1 h and earth ~25 min after it, each after a talisman hand-over to Quartz (Sol Steel banks 53 water, 35 earth), so all three ~3.3 h plus hand-over stalls. Not yet watched: the switch to water and earth.
- **Bugs found live and fixed**: the owner must keep running its desk while holding a load (else the trade is never booked and the planner never enters); a bank trip planned from the desk tile was cancelled by the tick (one `ready()` gates both); altar lines were in memory, so every deploy re-dealt them (Quartz became crafter 2 and walked off, Barite lost earth for water and died at Draynor): now `.tui/altar-lines.json`; no trainee on the water line; my own lump rule first turned a 1,650-rune holding into a steward consolidation to Seers (Ned Sunstone and Barite died on the walk): fixed, the stale entry cancelled. After a deploy that first re-deals, relog the owner (pause/unpause its Bot) if it holds a stale travel.
- **Delivery**: strong crafter (RC >= 80) delivers in 5.5k lumps (`steward.ALTAR_LUMP`), never consolidated.
- **Magic**: `mage_moves` ranks big holders first, allows 2 live chaos entries, skips givers whose status is stale, and hands the caster 6 cosmic runes (landed in Finn Scoria's bank: the orb's 3-cosmic ask is answered). Cast-only rate measured **~4.8 s a cast, ~19.5 xp a bolt (~14.6k xp/h), ~10.6k xp/h with banking** (was 1.4k when starved). Finn: Magic 42, 48,325 xp; 136k to 56 at ~11-12k/h = **~11-12 h**, needs ~7k chaos of the 18.9k that exist. Fire bolts left out (fire row first).
- **Crafting 46 / clay**: branch `season-clay` (93686354, NOT merged): generator guard (`--check`, refuses without webwalk), clay_rimmington (2 rocks, order-only) + the Charter's clay Digger order, ~500-600 clay/h estimated, 2.4k clay ~4-5 h from the order. Cause of the 590-line drift: stale committed data (the generator's Wilderness mithril sites were never regenerated; `runite_wilderness` routes missing), not the environment. The regenerated data adds Wilderness mithril sites for 10-hp Diggers: not shipped without a decision; the clay site alone should be cherry-picked.
- **Orb ETA**: Magic 56 ~11-12 h (was ~100 h); Crafting 46 pending clay (>= 5 h after the clay order ships); molten glass + pipe still an unbuilt one-shot trip. So ~12 h at best if clay ships.
- **Runelord**: xph5m 172k, avg cycle 7.02 ticks (ideal 7): the 155k dip was reload windows (6 ferries logged in after him), not the deal; each of my deploys cost one 10-min dip.
- **Left / unverified**: water and earth switch; Quartz's essence draw on the Feeders' banks (empty banks go to the Edgeville notes desk); clay unmerged; hand-over reload desync (iteration 11) unfixed.

### Iteration 14 result (2026-12-03, merged through 9bbdf787; swarm deployed 4 times (hot reload, 0 LOGOUTs each), ops image once, faction manifest applied; swarm-rc / swarm-wood untouched)
- **cw/Oath big_bones 600/600: delivered.** The route was never the stock (62k real) but the steward: `infra/k8s/army/factions.yaml` already named Ora Steel (2026-11-28), the cluster still said Tuff (HP 10, 0 coins, a HideRunner at the cows). `kubectl apply -f factions.yaml` (iron-oath only changed: `steward.account` Tuff -> Ora Steel) and the next steward run had Ora, who banks 2,417 big bones and is sturdy (hp 67), deliver to the Architect from her own bank: 300 -> 600, requirements.py 24/35 -> 25/35, within ~10 min. Lesson: merging a faction manifest is not applying it (`up.sh` and `ops.sh apply` leave Faction objects alone).
- **cw/Oath rune_scimitar: the fire giants pen is live; ETA ~6-8 h (not measured to the end).** Root cause of "not dealt": `steward.plan_house` closed the order when `total >= need` and Ada Steel's own scimitar (a Duelist: working stock, never a giver) made total 1, so `orders.py` read "delivery pending 1/1" and no `Duelist to firegiants` order existed (`vanished`). Fix: a keystone only counts as held when a giver may give it (or the steward/Architect has it); Ada's stays hers. With the order back, the farm deal (`farm::refresh`, Prayer 43+ first, a questing Steel holds no slot) put Ada/Bo/Cy Steel into the dungeon room (3045-3060,10334-10352). Measured: 6 kills in the first ~25 min on the pen (incl. the 20 min walk), then all three left with **Prayer points 2/43** (Protect from Melee flicking drains and nothing restores it in the pen), so kills/h is dominated by the walk and the prayer refill, not the giants. At ~1/128 a kill: ~128 kills expected, p90 ~295. At ~15-20 kills/h for the three: **~7 h expected, ~15 h p90**. The cheap gain left: restore prayer (an altar trip is what ends each shift) or Prayer potions. No cheaper legitimate source in content (rune bars need Smithing 85 + runite).
- **abyss/Altar law_talisman: Troll Stronghold completes; talisman in two Steels' banks, hand-over to an altar crafter in progress (see the end of this section).** Two Steels finished the quest after the fixes: **Ned Steel COMPLETE at 01:50:46Z** (stairs at 01:40:17Z on the first try, prison, Twig's key, Godric, home: ~10 min from the hall) and Ivo Steel shortly after (the Altar row's stock reads 2). Root causes, in order found:
  1. `Do::Locs` stood at the wrong tile: the stairstop (loc 3789, `forceapproach=north`) turns with its angle (map rotation 1 = north -> **east**, 2845,10108/9; transports.json and the engine's own `reachedLoc` on the live pack agree). The spec stood at 2841,10107: "I can't reach that!" x6 -> `QUEST troll STUCK`. Stands fixed (DOWN_TO_1 east, DOWN_TO_0 north 2852,10109), pinned by `the_stairstop_hops_stand_on_the_approach_side`.
  2. Not enough: standing on 2845,10108 (live, Ivo Steel) the op still failed. `net.rs op_loc_from` sends a **MOVE_OPCLICK to the loc's own tile before the OPLOC** (`exec.approach` = the `_approach` table of routes.json, default (x,z)); that tile is blocked floor, so the server walks the bot to the nearest tile, 2843,10107 (south, not an approach side), and the interaction dies. Fix: `_approach` entries for the four stairstops (`routes.json`, `gen-routes.mts` APPROACH). Probe (the engine's own RouteFinder + live maps-server.zip): reached(angle 1) is true at 2845,10108/9 only.
  3. **Duelist deaths**: not a fight problem. Every death in the window (Ivo 2878,3689; 2908,3688; Ned 2904,3694; 2899,3697) is the walk home after a `STUCK` at the stairs with 0 food, through the throwers' plateau (`flee: 0 food left at hp 6`). The stair failure caused the stage-cap / 6-fail STUCK; with it fixed there was no death in the two clean runs (deaths per 30 min: not yet re-measured). A STUCK inside the stronghold still walks home by the generic web path (left).
  4. **Hand-over** (steward.py): a law/cosmic talisman in a Duelist's or Fisher's `status.bank` is the Altar's (`loot_holders` pens `troll` / `caskets` -> ninth-altar), `giveable` lets it go (the scimitar still not), the consolidation picks an **altar crafter** (job Altar: delivers direct) at an **east bank** (`EAST_BANKS`, the giver nearest one first), not the essence-mining steward (16 abandoned Talc > Ned hand-overs) or Seers (a crafter's trip there is REFUSED: exposed 1619 > 330). Found live in this order: a Duelist's live entry was dropped as "working stock" every run and re-issued from the other holder (Ned Steel and Onyx cancelled mid-trade); crafters' positions live in the RC pod's `bots`, not `fleet.bots`; an entry meeting at Seers blocked the replan for 45 min.
- **abyss/Altar cosmic_talisman: casket Fishers built and running unattended; no talisman yet. Modelled ~1 h for 4 Fishers, but the first ~3 fisher-hours yielded ~1 casket (the model says ~25), so the ETA is unconfirmed: 1 h if the model holds, 4-8 h if the observed rate does.** `swarm/src/casket.rs` + fleet site `fish_casket_catherby` (a crewed site: never dealt, never a fish_upgrade target; Catherby `memberfish` spots, Harry's shop slot 5 sells the Big Net, booths 30 tiles west; in `fleet-sites.json` and `gen-fleet-sites.py`). The Charter's record carries the order (`steward.CASKET_ORDER`: 4 Fishers per missing talisman, max 8) until a cosmic talisman exists anywhere; control `fleet.crews` overrides. Per Fisher: buy the net (retool, the site shop), cast, `OpHeld` each casket as it comes, bank the talisman (the planner reads `status.bank`), drop the rest when full (`KEEP` now holds the net, casket, talisman). Content: `fish_roll_big_net` every 6 ticks (1,000 rolls/h); casket `stat_random(fishing,1,2)` = `floor(99-L)/98 + floor(2(L-1)/98) + 1` of 256 (engine PlayerOps) = 1/256 at L16-49, **2/256 at L50-98**; casket -> cosmic talisman 8/128 = 1/16. Model per Fisher at L50+: 7.8 caskets/h, 0.49 talismans/h; 4 Fishers ~2/h, P(>=1 in an hour) ~86 %. `pick` prefers the guild's L68+ Fishers. **Open question**: caskets seen so far: 1 opened (Gwen Glazer, 01:36Z; the `casket.opened` counter and the CASKET log lines reset with every rcarmy restart, so the real total is not seen; the catch rate itself is fine, ~0.2 items/s a Fisher, so ~1,000 rolls/h), i.e. the casket roll looks 5-10x rarer than `stat_random(fishing,1,2)` = 2/256: re-count from the `CASKET ... opening` lines over a clean hour before trusting either ETA; the scripts read `fish_roll_big_net` as modelled. Live 2026-12-03: crew filled in 1 min (Ivo Potter 83, Gus Fisher 82, Hugo Reeve 82, Bo Hewer 81); Bo Hewer was at the spot with the net 12 min after the order; catch rate observed 8 items / 90 s (25 rolls). Bugs found live: (a) `rebalance`'s level band moved the first member back to the guild in a minute: a crewed site's workers are now skipped; (b) guild Fishers arrive with 27 raw lobsters, and retool banked them at the nearest *fleet* bank, Yanille's, 320 tiles away (Gus Fisher hp 5): `casket::prep` drops a netless full pack, `pick` prefers room and coins.
- **Rows**: tolls 24/35 -> **25/35** (big_bones 600/600). law/cosmic/scimitar open: law: quest done twice, 2 talismans banked, the hand-over to Finn Scoria (an altar-job account at Falador west) in progress (receiver stuck in a trade window after my hot reloads: the iteration-11 reload desync; relogging it did not clear it in 3 min); cosmic: crew running, unconfirmed ETA (above); scimitar ~7 h.
- **Left / not verified**: (1) the law talisman actually landing at the Architect (quest completed live; the Ned/Ivo Steel -> altar-crafter trade at Falador west kept stalling in the trade window, first with cancellations I caused (fixed), then a receiver-side hang: re-check `logistics.py`, and `requirements.py` law_talisman); (2) the first cosmic talisman and its hand-over; (3) kills/h of the fire giants pen to a drop; prayer refill is the lever; (4) STUCK inside the stronghold still walks home through the throwers; (5) Wyn Steel stranded at Burthorpe (2856,3525), 0 coins, the mountain guard refuses every trip east (37 STUCK reports): needs the fare coins by hand (docs/RECOVERY.md); (6) the Kill step always picks general 1115, so two Steels contest one general ("Someone else is fighting that", the 203 old stage-cap reports): pick per Steel when it recurs.
- **Tests**: `casket::tests` (5), `troll::tests::the_stairstop_hops_stand_on_the_approach_side`, `test_steward.py` (+4: working-stock keystone keeps its order, the Charter's casket order, a Fisher's talisman is the Altar's and goes to an altar crafter, the law talisman from a Duelist); `cargo test -p swarm --lib` 727 pass (altar::control_parses_sites_and_reports_changes flakes in a full run, 12b's shared-file race).

### Iteration 12b result (2026-12-03, merged 70f462ce, e30e605a, bda6ad5a, ef611b4d, aa02e3f6 (+ fixes); swarm-rc deployed once (70f462ce), swarm twice (e30e605a, bda6ad5a), ops image 5 times; LOGOUTs 0 on every deploy)
- **Rows** (requirements.py, delivered to the Architect): fire 2,688 -> **18,000 done 05:22Z**; water 0 -> **15,000 done ~04:42Z**; earth 405 -> 2,187 (Onyx) -> **5,000 done 06:02Z** (Quartz's last 2,813 delivered 05:57Z, the counter lags a few minutes). Quartz crafted fire ~8-10k runes/h, water ~7-11k/h, earth ~6k/h; each delivery to the Architect is a ~3-5 min trip.
- **Prefetch** (fed.rs `spare`, altar.rs View `fed/spare/spare_ok`, steward.py `spare_moves`): the owner's 28 slots are 25 essence + rune stack + talisman, so ONE other altar talisman rides in the last slot, on the food-free lines only (fire, earth). The water line has food, so earth cannot ride along there: it came by the existing want-based hand-over (Zed Steel -> Quartz at Draynor, 123 s). The water talisman landed in 109 s while fire still ran (Sol Steel -> Quartz at Varrock east); the switch to water needed no hand-over. Known waste: on the earth line `spare_moves` handed a second water talisman (SPARE_ORDER is water, earth regardless of what is owed).
- **Switch issues found and fixed**
  1. **Stale view**: every pod's `altars` status lists every assigned line with a default View for accounts it does not run, so steward.py read Quartz at level 0 from swarm-wood and consolidated his 225 fire runes to Edgeville (a 6 min trip). `altar_crafters` now takes the owner pod's view.
  2. **Deadlock on a stretch row**: Duelists' drops (754+405 fire at Ivo/Ned Steel) counted as held, so the fire production order closed while only 2,544 of 3,537 were collectable and Quartz's 2,175 sat under its lump. A stretch row's `have` now excludes working stock. Quartz returned to fire for the last ~900 and the row closed.
  3. The Quartermaster's clay is banked after each potter hand-over, so the steward saw 0 notes; `toll.VIEW_EXTRA` now reports `clay` (bank + notes) and `potter_moves` uses it. The potter received 119 then 1,500 clay notes.
- **Flap**: the water line was dropped for fire twice (the water order read closed for a run), costing ~2 delivery trips; Quartz keeps a line only while its order stands. Left as is.
- **Clay**: `season-clay` merged (generator `--check` + webwalk guard, `clay_rimmington` order-only, the Charter's Digger order, Wilderness mithril sites + `runite_wilderness` routes). Diggers Sol Cooper and Jo Miller were dealt to `clay_rimmington` at the first deal; clay reaches the Quartermaster (ore_in clay 313) and the potter hand-over ran. **Measured clay: ~125/h for the two Diggers, not the estimated 500-600**: a round trip Rimmington-Draynor-Falador is ~4 min for 28 clay, and the Falador `qm_in` desk fails most hand-ins ("closed without the load": 162 fails to 48 successes an hour fleet-wide), so a Digger sits at the desk. Clay is not the Crafting limiter: Bloodstn (Crafting 39, 35.5k xp, 3.2k xp/h, bank 1.2k clay) needs ~33k more xp for 46 = **~10 h of bowls**, the potter's rate. `--check` reproduces after `aa02e3f6` added the fish_casket_catherby routes (iteration 14's hand-inserted site had none).
- **Wilderness Diggers**: Lena Brewer (mithril_hobgoblin_mine_west -> mithril_pirates_hideout) got `path-unsafe` once while already inside the Wilderness, stepped out and mined at (3054,3942); no loop, triage shows one group. Ledger entry: scope `job:Digger`, class loop (sha e30e605a).
- **Runelord**: xph10 172-174k outside the deploy dip (160k right after the swarm-rc deploy).
- **Left**: Quartz goes back to air on its own (+30 min dwell) now that the three lines are closed: not watched past 06:00Z. The `qm_in` desk failure rate (a pre-existing class) and the clay rate; the `spare_moves` order; the line flap.
