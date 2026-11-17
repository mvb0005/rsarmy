# Fleet curriculum: 1,000 bots levelling across the board

Status (2026-11-16): the guides are generated, and **fleet v1 runs** (skill `fleet`): a Quartermaster desk, ore
Gatherers, Doric's Quest questers, then interim woodcut/mine/fish jobs spread over 14 sites (user: "split them up
in a wide fashion and focus on doric"). The rest of this doc is still a proposal. Per-skill and
per-quest data lives in `docs/guides/`, generated from the content source by `bots/tools/gen-guides.py`. Every
number here comes from those guides or the engine source, unless it is marked *estimate*.

## Summary
1. **Quests are the cheapest xp the fleet can get.** Each quest bot is engineered once and then runs on every account.
   For example, Waterfall gives 13,750 Attack and 13,750 Strength (1→30 in both): 27.5M xp across 1,000 bots from a
   single quest script. Most big quests have a **combat floor**, though. Their journals say so even where the code
   doesn't check: Waterfall says "fight Level 84 Giants". Combat comes before them. Two quests have no floor: Doric's
   Quest (1,300 Mining, exactly level 10, The Knight's Sword's coded requirement) and Druidic Ritual.
2. **Support roles should feed the questers, not just the skillers.** Most early quests need items a level-1 bot can't
   make, such as iron ore (Mining 15), iron bars (Smithing 15) and redberry pies. One **Quartermaster** desk that
   hands out quest kits, fed by gatherer bots, is the RC pattern (one served by many) turned around.
3. **Mining scales on rune essence.** There are 53 copper and 62 tin rocks world-wide, while essence never depletes,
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
blocks. The combat floor is what the quest's own stage-0 journal says. **Read each quest's guide and script before
building it.** Coded checks miss forced fights and quest-point gates; Dragon Slayer, for example, needs 32 QP.

| quest | xp reward | journal-stated floor | other |
|---|---|---|---|
| Doric's Quest | 1,300 Mining (→10) | none | needs 2 iron ore (Mining 15) from the Quartermaster |
| Druidic Ritual | 250 Herblore | none | unlocks Herblore |
| The Restless Ghost | 1,125 Prayer | "unafraid of a Level 13 Skeleton" | |
| The Knight's Sword | 12,725 Smithing (→29) | "advantage if combat level 20"; Ice giants in the blurite cave | code req Mining 10; 2 iron bars, a redberry pie |
| Vampire Slayer | 4,825 Attack | "kill a level 34 Vampire" | |
| Witch's House | 6,325 Hitpoints | "defeat a level 53 enemy" | |
| Waterfall Quest | 13,750 Attack + 13,750 Strength | "fight Level 84 Giants" | heaviest engineering: raft, dungeon, a tomb with no weapons or armour, pillar puzzle; far from any route we have |
| Tree Gnome Village | 11,450 Attack | "defeat a level 112 Warlord" | |
| Fight Arena | 12,175 Attack | "defeat a level 137 enemy" | |
| Grand Tree | 18,400 Attack, 7,900 Agility, 2,150 Magic | "level 172 demon" | code req Agility 25 |
| Holy Grail | 15,300 Defence, 11,000 Prayer | Black Knight Titan (needs Excalibur) | Merlin's Crystal first |

| tier | goal | jobs | xp source |
|---|---|---|---|
| T0 recruit | tutorial skip, Rune Mysteries | exists (`army.rs` runners) | unlocks essence |
| T1 gatherers | Mining 1→30 on essence (2,673 essence each), Woodcutting on normal/oak trees, Fishing shrimp→trout | Miner (exists), new woodcut/fish jobs with banking | 5 / 25 / 10–50 xp per action |
| T2 no-floor quests | Doric's (Mining → 10), Druidic Ritual | quest bots, kits from the Quartermaster | 1,550 xp; unlocks |
| T3 combat to ~20 | the Steel curriculum (`docs/COMBAT.md`), as fighters on chickens, cows and goblins | Duelist / fighter (exists) | combat |
| T4 low-floor quests | Restless Ghost, Knight's Sword (Smithing → 29), Vampire Slayer, Witch's House | quest bots | about 25k xp per bot |
| T5 combat to ~40s, then Waterfall | Waterfall (Attack and Strength +13,750 each); Steel bots fight in the 40s first | quest bot | 27.5k xp per bot |
| T6 high-floor quests | Tree Gnome Village, Fight Arena, Grand Tree, Holy Grail | quest bots | about 78k xp per bot |
| T7 production | Smithing, Crafting, Cooking, Herblore, Magic in support pipelines (below) | support roles | |

Through T6, quests alone give 60,600 Attack xp (level 44).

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
2. Quartermaster desk plus Doric's Quest bot, a short quest with no combat floor that proves the kit flow.
3. Restless Ghost and Knight's Sword (adds the Smelter), once fighters reach about combat 20.
4. Phase 3 scale-out: staggered logins, multiple worlds, 1,000 bots spread over T1 jobs.
5. Waterfall, once the Steel family reaches the 40s. It's the biggest payoff, but the hardest quest bot and the
   farthest from our routes.

## Open questions for the user
- Should the T1 essence surplus feed a second Runelord, or should each bot craft its own essence so RC levels spread
  across the fleet? The second option means more bots walking to altars.
- What should the fleet do while all this gets built? There are two candidates, and both are gated by the same
  phase 3 tick limit:

  | | essence mining (existing Miner job) | Agility courses |
  |---|---|---|
  | new code | none: route and job assignment only | a course bot, plus routes to the Gnome Stronghold (none exist yet) |
  | capacity | unlimited rocks | single-file obstacles on 3 courses (Barbarian needs Agility 35, Wilderness 52) |
  | pays back | Mining xp now, plus essence for RC | about 7% faster logistics loops at Agility 50 |

  Recommendation: essence mining. Agility goes to the logistics bots once they exist.
