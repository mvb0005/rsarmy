# Fleet curriculum: 1,000 bots levelling across the board

Status (2026-11-16): **proposal**. The guides are generated; nothing in this doc has been built yet. Per-skill and
per-quest data lives in `docs/guides/`, generated from the content source by `bots/tools/gen-guides.py`. Every
number here comes from those guides or the engine source, unless it is marked *estimate*.

## Summary
1. **Quests are the cheapest xp the fleet can get.** Each quest bot is engineered once and then runs on every account.
   For example, Waterfall gives 13,750 Attack and 13,750 Strength (1→30 in both) with no skill checks in code. Across
   1,000 bots that is 27.5M xp from a single quest script. Doric's Quest gives 1,300 Mining, exactly level 10, which
   is The Knight's Sword's only coded requirement; that quest then gives 12,725 Smithing (level 29).
2. **Support roles should feed the questers, not just the skillers.** Most early quests need items a level-1 bot can't
   make, such as iron ore (Mining 15), iron bars (Smithing 15) and redberry pies. One **Quartermaster** desk that
   hands out quest kits, fed by gatherer bots, is the RC pattern (one served by many) turned around.
3. **Mining scales on rune essence.** Copper and tin have about 58 rocks each world-wide, while essence never depletes,
   gives 5 xp each, and already feeds the RC army. Rune Mysteries is already automated.
4. **Run energy: don't put the whole fleet on Agility.** From the engine formula, Agility 50 makes our real loops only
   about 7% faster, and 99 about 12%. Use more bots per pipeline and shorter relay legs. Train Agility only on
   logistics bots, or as a filler.

## Run energy, from the engine
`Player.updateEnergy` (`server/engine/src/engine/entity/Player.ts:701`) runs once per tick:
- A tick with fewer than 2 steps (standing **or walking**) recovers `floor(agility/6) + 8` units out of 10,000:
  8 per tick at Agility 1, 16 at 50, 24 at 99.
- A running tick (2 steps) drains `67 + 67·min(kg,64)/64`, so 67 to 134 depending on weight.
- Weight barely matters for us. 27 essence is 54 g and a pickaxe 2.3 kg, which gives a drain of 69 per tick. Steel
  armour is the exception for the combat family.
- Other sources: an energy potion dose restores 1,000 (10%) and a super energy dose 2,000. Death and the end of a
  duel restore 10,000. Energy potions need Herblore 26 (`skills/herblore.md`) plus Druidic Ritual.

Simulated with our bots' run toggle (`exec.rs:146`: run off below 10%, back on at 40%) by
`bots/tools/energy-sim.py`. Idle ticks are estimates for bank and trade stops.

| loop (tiles each way, idle ticks) | Agility 1 | 30 | 50 | 70 | 99 | unlimited energy |
|---|---|---|---|---|---|---|
| body ferry, Edgeville bank ↔ body ruins (46+46, 12) | 94.4 ticks | 89.8 | 87.5 (−7.2%) | 85.6 | 82.8 (−12.3%) | 58.0 |
| air BankFerry, Falador east ↔ air ruins (65+65, 12) | 128.7 | 122.5 | 119.5 (−7.2%) | 116.8 | 112.8 (−12.3%) | 77.0 |
| courier, Varrock east ↔ Falador east (240+240, 10) | 444.0 | 423.0 | 412.2 (−7.2%) | 403.0 | 389.4 (−12.3%) | 250.0 |

The steady state explains this. A bot can run a fraction R/(67+R) of the time, so sustained speed goes from 1.11
tiles/tick at Agility 1 to 1.26 at 99. The gap to unlimited energy, about 35–40%, is mostly not recoverable through
Agility. "Run only when able" instead of the 10/40 toggle made no measurable difference (within 0.2 ticks).

**What actually helps, in order:**
1. **More bots per pipeline.** Energy limits each bot, but bots are cheap. Throughput in every pipeline is capped by
   the stationary crafter, so another ferry costs less than 100k Agility xp per ferry.
2. **Short relay legs with idle time.** A bot that walks 46 tiles and then waits for a trade recovers energy while
   waiting. The bank pipeline (miners → couriers → ferries) already works like this.
3. **Teleports** once law runes are available. Varrock, Lumbridge and Falador teleports need Magic 25/31/37 plus 1 law
   rune (`magic_spells.dbrow`). The only shops that sell law runes are the Magic Guild (Magic 66) and the Mage Arena,
   so this is a later phase.
4. **Agility for logistics bots only** (couriers, ferries): 7% at level 50. The Gnome course is 86.5 xp a lap (seven
   obstacles worth 52.5 plus a 39 lap bonus, `skills/agility.md`), and Agility 50 is 101,333 xp, so about 1,170 laps.
   The lap time hasn't been measured. *Estimate*: at about 1 lap a minute, that is about 20 hours per bot.
   Agility is still a reasonable **parking job**: it needs no items, has no deaths, and nothing runs out. Split such
   bots across courses and worlds, though. 1,000 bots on one course is the dense-area case that hurts tick time.

## Constraints for a 1,000-bot fleet
- **Tick budget.** Phase 3 isn't done yet. Measured so far: 1,000 idle bots clustered on one world, 136 ms mean and
  218 ms max tick (`docs/bench/2026-11-14-tick.md`). Plan at most about 100 bots per area. Every phase below must
  report tick time at its bot count before it scales up.
- **Resource capacity** (map spawns from `docs/guides/skills/*.md`):

  | resource | world-wide | note |
  |---|---|---|
  | normal trees | 2,978 | effectively unlimited |
  | oak trees | 1,068 | |
  | copper / tin rocks | 53 / 62 | **scarce**: 1,000 bots can't train here |
  | iron rocks | 115 | scarce, and needed for quests |
  | coal rocks | 228 | |
  | rune essence | unlimited (no respawn, always succeeds) | needs Rune Mysteries (automated) |
  | anvils | 34 (7 in Varrock west) | |
  | furnaces | 15 placed (2 variants) | Falador, Lumbridge, Al Kharid, Wilderness ruins, … (`skills/smithing.md`) |
- **No cheats** (house rule): bots stay staff level 0 and get no engine shortcuts. Random events are played, not
  disabled.
- **Accounts.** 1,000 accounts get auto-created on first login (`website.registration=false`). bcrypt runs at login,
  so stagger logins (this is a phase 3 item).

## Curriculum (every bot)
Tiers run in order, and each tier is a set of jobs the swarm can assign. Quest xp is from the guides' reward
blocks. "Code reqs" are only the `stat()` checks found in code. **Read each quest's guide and script before building
it**: several quests force fights that their code doesn't check for, such as Tree Gnome Village's Khazard warlord.

| tier | goal | jobs | xp source |
|---|---|---|---|
| T0 recruit | tutorial skip, Rune Mysteries | exists (`army.rs` runners) | unlocks essence |
| T1 gatherers | Mining 1→30 on essence (2,673 essence each), Woodcutting on normal/oak trees, Fishing shrimp→trout | Miner (exists), new woodcut/fish jobs with banking | 5 / 25 / 10–50 xp per action |
| T2 quest pack A (cheap, high value) | Doric's (+1,300 Mining → 10), The Knight's Sword (+12,725 Smithing → 29), Restless Ghost (+1,125 Prayer), Waterfall (+13,750 Atk, +13,750 Str → 30/30), Witch's House (+6,325 HP), Vampire Slayer (+4,825 Atk) | one quest bot per quest, kits from the Quartermaster | about 54k xp per bot |
| T3 combat | the Steel curriculum (`docs/COMBAT.md`), starting at 30/30 Atk/Str after Waterfall instead of 1/1 | Duelist / fighter | combat |
| T4 quest pack B | Fight Arena (+12,175 Atk), Tree Gnome Village (+11,450 Atk), Holy Grail (+15,300 Def, +11,000 Prayer), Druidic Ritual (unlocks Herblore), Grand Tree (+18,400 Atk, +7,900 Agility; code req Agility 25) | needs combat 40s+ | about 79k xp per bot |
| T5 production | Smithing, Crafting, Cooking, Herblore, Magic in support pipelines (below) | support roles | |

After T2 and T4, Attack alone is at 60,600 xp (level 44) from quests, before any combat training.

## Support roles: one bot served by many
The RC army proved the shape: one stationary producer, many cheap feeders, and handoffs through trade desks and bank
notes. Candidates, in order of what they unlock for the fleet:

| role | serves | fed by | needs | reuses |
|---|---|---|---|---|
| **Quartermaster** | every quester: kits of iron ore, iron bars, clay, redberry pies, runes for Waterfall | gatherers, Smelter, Cook | a bank near the quest hub; a kit table per quest | trade desk, `Desk::Stage` (`body.rs`), notes |
| **Smelter/Smith** | Quartermaster (iron bars for Knight's Sword), fighters (scimitars, armour), miners (pickaxes) | iron and coal miners | one bot raised to Smithing 15 for iron bars; Knight's Sword gets every bot to 29 | bank pipeline |
| **Cook** | fighters: food | fishers (trout/salmon at Barbarian Village) | Cooking 15+ for trout; a range or fire | trade desk |
| **Runelord(s)** | magic training for the fleet (air for Wind Strike; mind needs talismans), Waterfall's air runes | essence miners: the whole T1 Mining track | maybe a second crafter, because T1 makes far more essence than one can craft | everything in `army.rs` |
| **Herbalist** (later) | logistics bots: energy potions | herb drops from fighters, chocolate dust | Druidic Ritual, Herblore 26 | |
| **Coin source** (open since 2026-11-14) | everyone who buys tools or gear | | ideas: sell runes to Aubury (the price falls with stock), pickpocket men | |

## Build order (proposed)
1. Gatherer jobs on the swarm: woodcut and fish with banking, and essence mining as the default Mining track.
   Measure xp/h and tick time at 100, then 500 bots.
2. Quartermaster desk plus Doric's Quest bot, a short quest that proves the kit flow. Then Knight's Sword, which
   adds the Smelter.
3. Waterfall Quest bot, the biggest single payoff. It also gives the combat family 30/30.
4. Phase 3 scale-out: staggered logins, multiple worlds, 1,000 bots spread over T1 jobs.

## Open questions for the user
- Should the T1 essence surplus feed a second Runelord, or should each bot craft its own essence so RC levels spread
  across the fleet? The second option means more bots walking to altars.
- How many accounts should be logistics bots that get Agility, versus parking surplus bots on the Agility courses?
