# 11: Fleet progression: higher-tier items and combat for every bot

User, 2026-11-25: "What I want you to focus on is driving progression of the whole fleet. We need to start accumulating
higher and higher level items and progress to combat." And: "maybe it is worth training everyone's combat over time."
Deaths are fine if recovery is clean, and weak bots carry no food (memory `deaths-ok-progression-first`).

## (a) Where we are (measured 2026-11-25 ~17:40)
Sources: `swarm.sh state` for swarm, swarm-rc and swarm-wood; `bis.py --accounts`; `inventory.py` on a copy of the
login saves (1,531 accounts); `_main` snaps in swarm-0 `metrics/snap-2026112{4,5}.jsonl`; `combat-model.py`. The host
`scripts/q` returned 0 rows because the host metrics stop at 11-20, so the per-site xp/h are **not measured** here.

- **Online: 484 bots.** swarm has 20 Steels and the Buyer, plus fleet bots: Fisher 79, Thief 60, Digger 56, Cook 26,
  Smith 12, Carrier 3, QM, Treasurer. swarm-wood: Woodcutter 104, Cutler 1. swarm-rc: Miner 84, BankFerry 32, Courier 2,
  Crafter, Mule. Median job skill: Fishing 77, Thieving 72, Mining 70 (Diggers), Cooking 91, Smithing 67 (66-75; four at
  73-75), Woodcutting 76.
- **461 bots have never fought:** every job except the Steels and the Carriers. Their HP max is 10 (highest 18).
  The Carriers are at combat 32-33. Deaths are rare: 51 non-thief DIED lines across all three pods from 11-23 to 11-25,
  against 1,184 deliberate thief death-heals. Today's 112k flee / 119k hurt events in swarm-0 are mostly Thieves at the
  Lumbridge men. The flee time of non-thieves is **not measured**.
- **Steels** (20): Attack 44-63 (median 48), Strength 40-56 (44), Defence 1-46 (33), Prayer 15 (1-41). Armour:
  mithril helm 15/20, body 16, legs 16, kite 16; the rest steel or iron. **Weapons: 14 of 20 wield nothing**, and none
  carries one. Only 5 have a mithril scimitar and 1 a steel one. The supply book has `orders: []`; the cause was not
  traced. Snapshot positions: all 20 were at the Lumbridge pens and 0 at the hill giants. The farm killed 1,072 chickens
  and 563 cows in the last 60 min, which is level-3 food for combat-48 fighters.
- **Bars and armour exist and sit unused** (Smiths' banks and packs): **8,126 steel bars, 2,087 mithril bars**, 340
  iron bars, and **45,123 iron platebodies**, 1,184 iron warhammers and 477 iron scimitars (all xp output). Mithril
  pieces fleet-wide: helm 22, platebody 22, kite 18, scimitar 20. `armour_flow`: smelted 20,519, made 1, delivered 1.
- **Rates (net change in the QM figures over the last 1-3 h; ore_in resets on restart, so the 6-24 h windows are
  unusable):** steel bars +171-180/h, mithril bars +59-78/h, coal mined 620-765/h, iron 1,230-1,340/h, mithril ore
  67-75/h. QM iron stock: −2,450 to −3,060 ore/h, mostly into iron platebodies.
- **QM (Ada Smith) holds** 142,174 iron-ore notes, **13 coal notes**, 600 mithril-ore notes, 4,021 clay and 2,685
  copper (all in the pack; the bank holds only junk). The **Treasurer (Hal Forger) carries 12.2M coins**; 16.8M coins
  fleet-wide. Also banked: 10.5M body runes, 3.9M air runes, 18.5M arrow shafts, 3.8M noted blank runes, 3.3k uncut gems.
- **Coal is the gate.** The three coal sites cap at 13 Diggers (7+4+2), the rock timeouts are heavy (one Digger has
  475 fails), and each steel bar takes 2 coal and each mithril bar 4. Meanwhile 28 Diggers mine iron that we already
  hold 52 h of.
- **Stale tool input:** `bis.py` still says "mined ores: bronze, iron" and Smiths at 72, so its iron-kiteshield picks
  and doc 10's "no coal or mithril" blocker are out of date.

## (b) Ladder
Set = full helm 2 + platebody 5 + platelegs 3 + kiteshield 3 bars (13), + scimitar 2 = **15 bars**. Smithing levels
are from `docs/guides/skills/smithing.md`.

| tier | ore (Mining) + coal/bar | bar (Smithing) | helm · kite · legs · body · scim (Smithing) | wear Def / wield Att | have | per-set coal |
|---|---|---|---|---|---|---|
| iron | iron 15 | 15 | 22 · 27 · 31 · 33 · 20 | 1 / 1 | 142k ore notes, 45k plates | 0 |
| steel | iron 15 + 2 coal (30) | 30 | 37 · 42 · 46 · 48 · 35 | 5 / 5 | **8,126 bars ≈ 540 sets** | 30 |
| mithril | mithril 55 + 4 coal | 50 | 57 · 62 · 66 · 68 · 55 | 20 / 20 | **2,087 bars ≈ 139 sets** | 60 |
| adamant | adamantite 70 + 6 coal | 70 | 77 · 82 · 86 · 88 · 75 | 30 / 30 | 0 ore; Smiths 73-75 reach med helm 73, sword 74, scimitar 75 | 90 |
| rune | runite 85 + 8 coal | 85 | 92 · 97 · 99 · 99 · 90 | 40 / 40 (body: Dragon Slayer) | Diggers at 70, 5 rocks (Lava Maze, Druids' Circle, Wilderness) | 120 |

**So the steel bars on hand outfit every one of the 461 recruits once they reach Defence 5.** Mithril (Defence 20)
needs ~6,900 bars for the whole fleet: 2,087 on hand, plus about 60/h until coal is fixed. Adamant can be made now:
Diggers mine adamantite at Mining 70, and three adamantite rocks lie at x 3008-3071, z 9728-9791 (the dwarven
mine/Mining Guild area, `find-map.py loc 2104 2105`; exact spot and access to verify). The adamant scimitar (Smithing
75) is the first adamant ware. Rune is weeks out (Mining 85, Smithing 85-99).

## (c) Combat for the whole fleet
- **Trainer: the Duel Arena, bot vs bot** (the existing duel.rs). `combat-model.py` gives 1.3k xp/h at 1/1/1,
  4.0k at 10, 8.9k at 20/20/20 (steel scimitar) and 11.6k at 30 (mithril), with no food, no deaths and no respawn
  limit. Monster sites absorb only 2-7 bots each before respawns bind (cow 5.9, goblin 3-4.5, Al Kharid warrior multi),
  so the farm pens (26 slots in all) can't take 461 bots. They are for the Steels and for drops.
- **Shifts:** every eligible bot gets **one 2 h combat shift a day** (~8% of its hours, ~38 bots in the arena at once).
  The bots fight in a block so the travel is paid once. Model estimate: ~3 shift-hours to 20/20/20 (HP ~20) and ~6 to
  30/30/30 (HP ~29), so the fleet is at combat ~30 in 3-4 days. The travel time to the arena is **not measured**.
- **Order of stats:** Defence 5 and Attack 5 first, so steel kits go on from the stock, then all three to 20 (mithril),
  then to 30 (adamant scimitar).
- **Who goes first:** jobs whose output is surplus: Fishers (125k fish already in the desk), Woodcutters (18.5M
  shafts banked) and Thieves (coins far above need; HP 30 also means fewer death-heal trips). Then Cooks and Diggers.
  Smiths, desks and the RC group (at its ceiling and supply-tight) go last or never.
- **Steels:** off chickens and cows. A pen below combat 20 is for recruits only. Steels take the hill giants (cap 5;
  the cap and the spawn count still need checking), more giant / moss giant sites from the danger data, and the arena.
  Prayer 15 → 43 comes from big bones (doc 10, prayer flicking).
- **Rules:** extend farm.rs/duel.rs in rcarmy; don't start a new system. Every shift step quotes the tick ms at its
  arena N.

## (d) Accumulation
- **One stock bank** (account to be decided; the QM's own bank at Falador west is the default). Smiths stay at their
  stations (single-station rule). Bars and finished pieces move by **bank-to-bank** errands (the Carriers), never on a
  loaded walk.
- **A Smith with no open order makes the next tier toward a stock target, never iron for xp:** steel kits up to
  (recruits at Def ≥ 5 without steel) + 50, then mithril scimitars for every bot at Attack 20, then mithril kits,
  then the adamant pieces it can make (73-75). Steel pieces pay more xp per bar than iron, so the Smiths' levelling
  doesn't suffer.
- **Coal first:** move the iron Diggers (fight arena 9, Rimmington 6, zoo 13) to the Mining Guild / dwarven mine underground, which has **42
  coal and 5 mithril rocks within 30 tiles of (3040, 9740)** (Mining 60; Diggers 70) against today's 13 coal slots.
  The danger and webwalk access still need checking. Mine adamantite when a Digger is free.
- **Stop the iron sink.** Freeze iron platebody making. Leaving the 45k plates and 142k ore as they are is a question
  for the user.
- **Refresh bis.py's inputs** (the ore list and the Smiths' max level from live state), so that the BIS lists and
  `--plan` count steel and mithril as smithable.

## (e) First three slices (each fits one agent)
1. **Arm the Steels, retire the pens for Steels.** Find out why the book's `orders` is empty while 14 Steels hold no
   weapon. Fill those orders with mithril scimitars from the Smiths' bars (20 already exist in banks). Gate the pens
   by combat level. **Exit (live):** 20/20 Steels wield a mithril scimitar or better within 1 h of the reload; 0 Steel
   kills on chickens/cows in the next 60 min (today 1,072/563); Steel xp/h before vs after, from snaps.
2. **Coal at the Mining Guild + Smiths stock the next tier.** Add the site in gen-fleet-sites (with the danger filter)
   and move the iron Diggers there. When the book is empty, a Smith makes steel/mithril kit pieces into the stock bank
   by bank-to-bank. Iron platebodies stop. **Exit:** coal mined ≥ 1,500/h (from ~700), steel+mithril bars net ≥
   +300/h, iron platebodies made per hour = 0, and ≥ 300 steel/mithril pieces in the stock bank within 24 h.
3. **Combat shift pilot: 40 Fishers (swarm pod, the same one as the duels).** One 2 h arena block a day, then a steel
   kit from the stock at Defence 5. **Exit:** within 48 h the pilot's median HP max goes 10 → ≥ 20 and ≥ 35/40 wear a
   steel kit; the Fishers' fish into the desk drops ≤ 10%; tick ms (mean/max) quoted at the arena N; non-thief
   DIED/day for the pilot does not rise. Then roll out job by job.
   **Live 2026-11-25 (farm.rs "combat shifts", control `combat_shifts: 40`; fleet skill).** Not the arena (deleted
   2026-11-21): the recruit pens, cows and chickens, which the Steels left at Attack 20. 3 on shift at a time (schedule
   test: 3-4 all day), anchovies from the cooks' desk eaten, kit = each pilot's own banked bronze sword + wooden shield
   (2 of 4; no stock yet, so no steel kit). Measured: 1/1/1/10 → 8/8/8/13 in ~1 h 47 min of shift (Gwen Glazer);
   on-shift combat xp/h 1.6k in the first 15 min, 3.0-3.5k from level 5, pooled 2.8k (4 pilots, 50 min, absolute xp).
   HP 20 needs ~13k combat xp, so ~4 shift-hours: 48 h (4 shift-hours) is borderline, day 3 likely. Fisher fishing xp/h per
   bot 9.4k before, 9.2-9.7k during (fish_in unusable: 12 hot reloads in the hour, and `fish-tiers` drafted 20 Fishers to
   Cooks). Tick 391 ms mean before, 135-286 during (other loads moved too; ~3 extra fighters is noise). 0 pilot deaths.
   **Kits from the stock (2026-11-28, branch `shift-kit`; user: "when bots take shifts killing cows they don't kit with
   combat gear. They should").** The 127 pilots (40 Fishers, 87 Diggers, att/def 13-21 live) fought unarmoured: `kit` 0 for
   all 8 on shift. Now each pilot orders on the Steels' book (supply.rs `Orderer::Pilot`, from `farm::kit_tick`): per
   combat slot, the best stock piece its levels wear (`kit_choice`: steel at Defence/Attack 5, mithril at 20, adamant at
   30), that an anvil Smith banks or can make, Smith route only. **The queue:** at most `KIT_ORDERERS` (6) pilots hold
   orders at once: on shift first (most time left), then in a window, then the soonest next window; under 30 min left counts as
   tomorrow (`farm::kit_rank`, `kit_admit`). **The source:** a Smith fills a
   claim from its own bank first (`make_next` `withdraw`: the xp lead held ~8,500 steel platebodies), and smiths the rest
   only from bars over the toll reserve (`fleet::iron_plan` `bars_free`; the stock's own under-target pieces too). The
   courier at the anvils carries it (ware_in, `deliver_plan`), and hands it over while the pilot fights in its pen (only
   there: `receive`). The pilot wears it in the pen, banks it after the shift, and the next shift's one bank visit takes
   it out with the food (`supply::bank_kit`; the one-piece-per-visit loop is gone). A higher tier is a new order; the old
   piece is banked after that shift. A skill guardian (the prayer zombie 419-424 and the rest) on a shift fighter: no
   fight (`shift_tick` stands down, `shift_flick` drops the cow so its OPNPC2 can't cancel the walk-off), logged once a
   shift (`SHIFT guardian ...`), and once more if auto-retaliate hit it anyway (busy2: only between flee steps).

4. **Adamant (2026-11-25, Q5; ADR "Slice 4").** Adamantite at Lumbridge swamp (2 rocks) and the Pirates' Hideout (1 rock,
   Wilderness 54), both banked at the Quartermaster's. The hobgoblin mine (7 rocks) is out: 24 hobgoblins stand 3-5 tiles
   from its rocks. The Dwarven Mine's 3 are out too (king scorpions 2-3 tiles away). Mining-70 Diggers climb to adamantite
   ("ore level"). The Quartermaster keeps the adamant notes' coal from smelters under 70. Adamant bars go to anvils at 73+.
   Stock: adamant scimitar and med helm now, armour at 77-88. With nothing makeable under target, the targets double.
   The adamant scimitar is a Steel weapon. **Live:** measured 20:35-21:21 UTC, 46 min. 3 Diggers moved in within 2 min (2 by ore demand off mithril/iron, 1 hub iron
   Digger who bought a rune pickaxe first). About 12 adamantite mined (~15/h; the rocks cap it near 25/h at 484 players).
   Una Wright (73) smelted the first 4 adamant bars from a reserved 24-coal pack. 0 adamant pieces yet: a bar run needs 8
   bars at the furnace. Coal at the QM: 1,397 in 15 min (lumpy hand-ins; ≥ 1.5k/h held). 0 Digger deaths at the adamant
   sites. Tick 150 ms mean / 224 p95 at 484 players (153 / 290 before). RAISE restarted the anvils at once. It also exposed a
   hand-over bug: 27 bars and a hammer left no slot for the notes, and 5 Smiths' withdraws timed out. Fixed in 95faca5 (0 since).

5. **Law and nature talismans (2026-11-25; farm.rs pen `hobgoblins`).** User: "put some of our combat bots focused on
   getting law and nature talismans". From content: **no npc drops a law talisman** in rev 274 (only the Troll Stronghold
   reward and Dunstan's re-gift after it, to an account holding none). Nature comes only from the gem table `randomjewel`
   (4/128) and only on the surface (`coordz > 6400` gives chaos, so the Edgeville dungeon giants never drop one). Per kill:
   fire giant 1/367 (underground), shadow warrior 1/512 (underground), moss giant 1/1024 (surface clusters of 3-5), hill
   giant 1/1365, hobgoblin 1/2048, armed skeleton 1/2048. Site: the **Wilderness hobgoblin mine** (26 hobgoblin_unarmed,
   level 28, Wilderness 28-32, single-way, aggressive in the Wilderness, nothing else within 25 tiles; 79 s and risk 187
   from the Edgeville bank). Pen cap 6 (the spawns absorb ~9), gate hp 40 / att-str 25, food 6 (lobster desk or cooks),
   food bank and retreat at Edgeville. Every pen now picks up talismans on its own kill tiles; law and nature go to the
   nearest bank at once, the rest with the next loot trip. Banks are per account, so each Steel holds its own; moving them
   into one account is a trade job (the body-runes collector pattern). **Live** 16:00-16:47 local, 484 players: 6/6 at the
   mine 10 min after the deploy; ~85 kills/h per Steel in the steady windows (model 115), 0 Steel deaths, 0 nature yet
   (~250 kills, 0.12 expected); air 1, body 2, earth 1 picked up elsewhere, body 1 banked, 0 lost. Two other agents'
   deploys (16:18, 16:46) each cost ~10 min: after a reload the Steels have no stats and walk to the open pens first.
   Tick 211-577 ms mean (p95 320-867) at 484, dominated by other loads. **Projection ~0.25 nature/h (~6/day), ~0.34/h
   without reloads.** A worn ring of wealth would roughly double it (`randomjewel` rolls random(65)).
   **RC follow-up (not built):** nature RC 44 (9 xp, ruins on Karamja, double at 91), law RC 54 (9.5 xp, ruins on Entrana).
   Rev 274 has no pure essence: rune essence works for both. The Entrana monk refuses any weapon or armour, worn or held
   (`has_entrana_restricted_items`: every weapon/armour category, pickaxes, axes, capes), so law crafters and ferries go
   naked and bank-to-bank via Port Sarim. Karamja needs the 30 gp boat (or the Brimhaven route). Law talismans need
   Troll Stronghold (Death Plateau first), then Dunstan re-gifts one each time the account holds none.

6. **Rune gear from the Champions' Guild (2026-11-25; supply.rs `guild_plan`, fleet skill).** User: "yes build it": buy rune
   for the 20 Steels with the Treasurer's coins (~12.2M), cap 1.5M this pass. **Gate:** the guild door wants 32 quest points
   both ways (`championdoor`, varp 101); all 20 Steels have ~61 (28 quests each), so 20/20 qualify and no quester work is
   needed. The Buyer (Flint) has none, so each Steel buys its own Guild-route order. **Shops** (the .inv third field is the
   restock rate, not a price; prices are shop.rs2 calc_shop_value at full stock): Scavvo sells at cost: rune sword 20,800,
   longsword 32,000, chainbody 50,000, platelegs/plateskirt 64,000. Valaine sells at 1.3x: adamant platebody 16,640. Stock 1
   each, restock 7,000-15,000 ticks (1.2-2.5 h), at `tick % rate == 0`. Oziach's rune platebody needs Dragon Slayer to wear
   (none of the Steels has it). **Gear:** the weapon is the rune sword, not the longsword. combat-model.py puts the sword ahead at
   every level from 40 to 60 (1.35 vs 1.21 dps at 50 vs hill giants, 1.25 vs 1.13 vs armed hobgoblins; the mithril scimitar
   is 1.03 / 0.94). It is a stab weapon on the existing stab buttons, cheaper, and restocks faster. Body: rune chainbody at
   Defence 40 (8 Steels), adamant platebody at 30-39 (12). Legs: rune platelegs or plateskirt at Defence 40. **Deaths:** at
   most 3 guild pieces per Steel (weapon, body, legs). They are the 3 priciest items it holds, and death.rs2 keeps the 3 priciest
   on any unskulled death, so rune is worn at the Wilderness pen too. **Live** 02:50-03:50 UTC, with 7 hot reloads (4 of them
   other agents'), 0 LOGOUTs: the initial stock sold in 5 min (02:55-02:59). Tam got the sword (20,800) and the plateskirt, Pip the
   platelegs, Ivo the chainbody, Wyn the adamant platebody (16,640). That is 215,440 spent of 1.5M; 4 Steels now wear upgrades.
   The next ~9 visits were all misses (an empty slot prices over the coins carried, so the shop says "not enough coins"). That
   is consistent with the restock rates: nothing came back within 50 min of a buy. Expect ~1 piece per 80-150 min per ware, so
   20 swords takes ~1.5 days. Combat xp/h of the upgraded Steels before/after (16 min vs 10 min windows, reloads and buy trips
   inside): Ivo 19.2k → 10.2k, Pip 18.1k → 14.7k, Tam 5.4k → 12.1k, Wyn 2.7k → 1.5k. This is too noisy for a verdict; re-measure
   over a quiet hour. Fixes found live: wait anywhere in the coin desk's reach (a Travel back timed out every coin_out turn);
   retry marks persisted in `.tui/rune-next.json` (reloads sent Steels up for pieces just bought); leftover coins over 15k
   banked, not carried to the Wilderness.

## (f) Open questions for the user
1. Stock bank: the QM's bank, or a dedicated "Armoury" account?
2. The combat budget: is 2 h per bot per day right, and should the RC group and the Diggers be exempt?
3. Do gatherers wear their kit while working (fewer hits, but the plate weight speeds run drain) or bank it until a
   shift?
4. The 45k iron platebodies and 142k iron ore: sell them to shops for coins, or leave them?
5. Adamant: mine the Wilderness and Crandor adamantite now (Wilderness is OK), or wait for the Smiths' 77-88 and the
   shops' restock?
6. Should Woodcutter axes (104 bronze axes, 0.35x a rune axe) count as progression, ahead of armour for the
   gatherers?

## (g) Decisions (2026-11-25)
User: "It could make sense for them to use anchovies for food to train. Also I don't think we want full armor on all the
bots all the time, given how run energy works."
- **Armour (Q3):** gatherers and every non-combat job work **without armour**: plate weight drains run energy and slows
  every trip. A combat kit is worn only for a combat shift (withdrawn at the shift's bank, banked again after). Steels
  wear their kit full time. Weapons and tools are the exception: a gatherer's best tool is always held.
- **Training food:** combat shifts use **the fleet's own cheap fish**: cooked anchovies (and shrimps) from the fish desk,
  not lobsters. A shift starts with a few anchovies, eats below ~50% hp, and refills from the desk. This lets shifts
  train at monster sites as well as the arena.
- **Stock bank (Q1):** the Quartermaster's bank, bank-to-bank.
- **Combat budget (Q2):** a 2 h shift per bot per day as a pilot, Fishers first (slice 3). The RC group is exempt (Runelord
  is supply-bound on ferries; see the rc-army skill). Diggers come after the pilot.
- **Iron (Q4):** stop iron platebodies for xp; keep the iron ore for steel (coal is the limit). Sell surplus iron
  platebodies only if coins are ever short (the Treasurer holds 12.2M). *Changed 2026-12-16 (DECISIONS, backlog 51): that
  reason was an iron shortage. While the Quartermaster holds over 30,000 iron notes (`IRON_SURPLUS`) the Smiths spend
  their idle time on iron: furnace Smiths smelt it after coal work, the xp lead smiths platebodies when it has no
  steel, mithril or adamant bar. The platebodies stay in the Smith's bank (never sold or handed on).*
- **Adamant (Q5):** wait until mithril flows (slice 2), then mine adamantite (Wilderness OK). Started 2026-11-25 (slice 4, (e) 4).
- **Axes (Q6):** yes, upgrade Woodcutter axes from stock in slice 2 (tools beat armour for gatherers).
