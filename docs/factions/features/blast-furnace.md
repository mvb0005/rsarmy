# Blast Furnace: Season 1 research spec (The Falador Charter)

> **RULING (user, 2026-11-27):** missing models may be **imported from a later cache**. The site ruling below
> (the Dwarven Mine beneath Falador) stands.


Status: research only, 2026-11-26. Nothing is built. Owner: **The Falador Charter** (Ada Smith; groups `fleet` +
`supply`, about 239 bots). This was the user's pick after striking the Grand Exchange, because the GE "rewards having
coins a bit too much" (docs/FACTIONS.md, "Season 1 features").

**Verdict up front:** rev 274 has **no Keldagrim, no Blast Furnace room and no Giant Dwarf quest**. Not one Blast
Furnace loc, NPC, obj, model, anim or interface is in the cache (section 2). Under the Season 1 rules (no map changes),
the faithful subset that can be built and played is **empty**. Section 3 sets out the options.

---

## 1. The real feature

**Era filter.** "Faithful" means the feature as it was at release (23 Aug 2005) and shortly after. The OSRS wiki
describes the 2007 snapshot plus everything Jagex changed later, and the RS wiki describes RS3 today. So:
- every OSRS change dated after 2013 is **excluded**: the dwarf helpers (2016/2017), ice gloves cooling bars (2016), the
  254 coal/tin cap (2015), the bank chest (2014), the deposit box (2016), the overheat change (2021), and the lead and
  cupronickel bars;
- the RS3-only rules are excluded too: no coal at all, overheat damage as 20% of life points, Ordan unnoting for free.

Sources, abbreviated below:
- **[OS-BF]** https://oldschool.runescape.wiki/w/Blast_Furnace
- **[RS-BF]** https://runescape.wiki/w/Blast_Furnace
- **[UPD]** https://runescape.wiki/w/Update:Blast_Furnace (the 23 Aug 2005 news post)
- **[RHQ]** https://www.runehq.com/guide.php?id=579&type=minigame (a 2005-era RuneHQ guide)
- **[OS-FM]** https://oldschool.runescape.wiki/w/Blast_Furnace_Foreman
- **[OS-PED]** https://oldschool.runescape.wiki/w/Pedals
- **[OS-PUMP]** https://oldschool.runescape.wiki/w/Pump_(Blast_Furnace)
- **[OS-STOVE]** https://oldschool.runescape.wiki/w/Stove_(Blast_Furnace)
- **[OS-ICE]** https://oldschool.runescape.wiki/w/Ice_gloves
- **[OS-GD]** https://oldschool.runescape.wiki/w/The_Giant_Dwarf
- **[OS-KEL]** https://oldschool.runescape.wiki/w/Keldagrim

### 1.1 Purpose and release
- Released 23 Aug 2005 [OS-BF][RS-BF][UPD]. It is the Mining Consortium's furnace in Keldagrim. It is short on
  workers, so "any visitors who want to use it must get their hands dirty!" Players can "smelt ore with only half the
  coal required by a regular furnace" [UPD].
- It is meant for a team: "more efficient when used by a team" [RS-BF]. RHQ lists "a group of at least 5 players"
  [RHQ]. OS-BF and RS-BF give "1+" participants. **Conflict:** 5 is a recommended team, not an enforced minimum.
  Nothing says the engine enforced a count.

### 1.2 The machinery
| part | what it does | requirement | xp | source |
|---|---|---|---|---|
| Conveyor belt | The player puts ore and/or coal on it, and it carries the ore into the melting pot. It has three sections, and only the outer two connect to the pedals. | none | Each bar loaded gives 1 Smithing xp to *other* players ("helping") | [OS-BF][RS-BF] |
| Pedals | They turn the conveyor and drain run energy until the player falls off. | Agility 30 | **Conflict:** 1 Agility xp/tick with 0.5% energy drained per tick [OS-PED], or 3 xp per 1% of energy [RHQ]. The two are equal (0.5%/tick × 3 = 1.5 vs 1), so it is UNKNOWN which applied in 2005. | [OS-PED][RHQ] |
| Drive belt, cogs | Can break while running. A broken belt or cog stops the conveyor. | Crafting 30 + a hammer | 50 Crafting xp per repair | [OS-BF][OS-PED][RS-BF][RHQ] |
| Stove + coke | Use a spade on the coke pile ("Collect Coke"), then refuel the stove. It takes 30 spadefuls to fill. Coke burns down constantly. | Firemaking 30 + a spade | 5 Firemaking xp per spadeful | [OS-STOVE][RHQ][RS-BF] |
| Stove states | Low, fair or lots of coke (examine text), or white, yellow, red [RHQ]. A red stove needs less pumping but "breaks parts more often" [RHQ]. OS-BF trivia says stove temperature does not affect pipe breaks. **Conflict:** UNKNOWN for 2005. | | | [OS-STOVE][RHQ][OS-BF] |
| Pump | Pumps hot air from the stove into the melting pot and moves the temperature gauge. No xp while the stove is empty. | Strength 30 | **Conflict:** 2 Strength xp per tick [OS-PUMP], or "2 Strength XP per half-second" [RHQ]. UNKNOWN for 2005. | [OS-PUMP][RHQ] |
| Pipes | Can break. Fix them with a hammer. | Crafting 30 | 50 Crafting xp | [OS-BF][RS-BF][RHQ] |
| Temperature gauge | Bars are produced only while the needle is in the **green** zone. Start pumping when it falls to white, and stop at red. Pumping past the stop signal overheats the furnace for 10–20 damage [RHQ]. (The 2021 change that makes overheating break parts instead is excluded.) | | | [OS-BF][RHQ] |
| Bar dispenser | Molten bars arrive here. **Cool them with a bucket of water** (from the sink) before collecting. Holds up to 28 bars. Doesn't work while a dialogue is open. | a bucket of water | | [OS-BF][RS-BF][RHQ] |

- **Ice gloves (era check):** collecting hot bars without cooling them was added **14 Apr 2016** [OS-ICE]. RHQ does
  not mention it [RHQ]. So at release, bars were cooled **only with a bucket of water**. Ice gloves are out of
  Season 1 and out of the faithful build as a whole.
- **Steel ordering:** the coal must already be in the furnace before the iron ore, or the iron comes out as iron bars
  [OS-BF].
- **Storage:** up to 28 primary ore per player per load [OS-BF][RS-BF]. **Conflict:** RHQ says 200 coal can be stored,
  and OS-BF's 254 cap dates from 2015, so it is excluded. The 2005 coal cap is UNKNOWN; RHQ's 200 is the best
  2005-era figure.
- **Logging out with only coal on the belt** loses that coal permanently [OS-BF]. Whether this held in 2005 is UNKNOWN.

### 1.3 Ores, coal halving, xp per bar
Coal halving is in the release post [UPD]. Recipes per bar [OS-BF], with lead and cupronickel excluded (post-2013):

| bar | Smithing | inputs at the Blast Furnace | regular furnace in rev 274 | xp/bar |
|---|---|---|---|---|
| Bronze | 1 | 1 copper + 1 tin | same | 6.2 |
| Iron | 15 | 1 iron ore | same, but **50% fail** (`smelting.rs2:202`) | 12.5 |
| Silver | 20 | 1 silver ore | same | 13.7 (OS-BF also prints 13.6) |
| Steel | 30 | 1 iron + **1** coal | 1 iron + 2 coal (`smelting.struct:41`) | 17.5 |
| Gold | 40 | 1 gold ore | same | 22.5 (56.2 with goldsmith gauntlets) |
| Mithril | 50 | 1 mithril + **2** coal | + 4 coal (`:81`) | 30 |
| Adamantite | 70 | 1 adamantite + **3** coal | + 6 coal (`:97`) | 37.5 |
| Runite | 85 | 1 runite + **4** coal | + 8 coal (`:113`) | 50 |

- The xp per bar matches rev 274's regular furnace (`smelting.struct:9,25,37,52,64,77,93,109`: 62/125/175/137/225/300/375/500 tenths).
- **UNKNOWN:** whether iron ore never fails at the Blast Furnace in 2005. No source states it. That decides whether
  the Blast Furnace beats a ring of forging for iron.

### 1.4 The fee and the foreman
- Below Smithing **60** (not boostable), use costs **2,500 coins per 10 minutes**. At 60 or above it is free
  [OS-BF][OS-FM][RS-BF][RHQ]. A Ring of Charos (a) halves it to 1,250 [OS-FM][RHQ]. No ring of Charos exists in
  rev 274 (`grep -i charos pack/obj.pack` is empty), so the halving is out. Its own release date was not checked.
- The foreman stands in the southern part of the area [RHQ]. He directs players by shouting what needs operating or
  repairing, explains the layout with a diagram, and warns about a broken drive belt [OS-FM][RS-BF]. Free access at
  60 is granted through his dialogue [OS-FM].
- **UNKNOWN:** what happens when paid time runs out. **UNKNOWN:** whether helpers (pumpers, stokers) below 60 must pay.
  OS-BF gives no helper level rule.
- Nearby, per [RHQ]: **Ordan** sells ore up to mithril (100 per type) and unnotes mined ore except adamant and rune.
  Jorzik's armour store sells mithril to rune, player-supplied. Three anvils need Smithing 60.

### 1.5 Access
- Keldagrim first appeared on **21 Mar 2005** (Between a Rock...) and opened on **31 May 2005** with The Giant Dwarf
  [OS-KEL][OS-GD]. Both dates are after rev 274's mid-2004 content.
- You must have **started** The Giant Dwarf [OS-BF][RHQ]. It starts with the Dwarven Boatman in the cave east of
  Rellekka (the Keldagrim entrance mine). His boat crashes into the King Alvis statue, and you arrive arrested
  [OS-GD][OS-KEL]. The quest itself (Crafting 12, Firemaking 16, Magic 33, Thieving 14) is not needed to enter [OS-GD].
- The Blast Furnace building is in **eastern Keldagrim**, marked by the furnace icon on the minimap. You go **down the
  stairs** into the basement [RHQ].
- The brief says "the trapdoor". The only trapdoor in the sources is the **Grand Exchange** trapdoor to the Keldagrim
  minecart [OS-KEL], which is a 2007 route. In 2005 the route was the stairs [RHQ]. The White Wolf Mountain and Ice
  Mountain minecarts (100/150 coins) are UNKNOWN as to date [OS-KEL].

---

## 2. What exists in rev 274

Checked on `server/content` (branch `rsarmy`, `64d0d08`).

### 2.1 Map: Keldagrim and the Blast Furnace room are absent
- Not one string matching keldagrim, blast_furnace, giant_dwarf, consortium or ordan in `server/content` (`grep -ril`;
  the only hits are "-jordan" author comments in `quest_elena`). No Keldagrim entry in `maps/labels.txt` (it lists
  White Wolf Mountain at :71, Rellekka at :131 and Trollheim at :124).
- The squares where Keldagrim would be: m44_159, m45_158, m45_159, m43_158/159 and m46_158/159 are **absent** from
  `maps/` and from `pack/map.pack`.
  - `m44_158` exists (`pack/map.pack:929`), but it holds only 741 `death_mountain_cavewall_top` filler locs.
  - `m44_157` (`map.pack:873`), `m45_156` and `m45_157` hold the **Troll Stronghold / Death Plateau** caves
    (`troll_stronghold_prisonwall`, `eadgar_troll_crate`, `death_dugupsoil_*`).
  - `m44_155` is the Ice Queen's lair under White Wolf Mountain.
- The Blast Furnace basement's squares (m29–31_76–78) are **absent**.
- **The coordinates are not sourced.** The wikis give none. The ranges above are my memory of the OSRS map, not
  evidence. The proof of absence is the name search, the missing quest and the release dates (1.5), not the square list.
- Rellekka has a world-map label but no Fremennik locs or NPCs (`grep -c fremennik|rellekka` on `loc.pack` and
  `npc.pack` = 0), so the Keldagrim entrance cave is absent too.

### 2.2 Quest
- **The Giant Dwarf is absent.** `scripts/quests/` has no `quest_giantdwarf` (the dwarf-adjacent quests present are
  `quest_mcannon`, `quest_upass` and `quest_hero`). Between a Rock... is absent too.

### 2.3 Locs (`pack/loc.pack`, last id 4670)
| wanted | present? | notes |
|---|---|---|
| conveyor belt, pedals, drive belt, cogs, pipes, pump, stove, coke pile, gauge, melting pot, bar dispenser, sink-by-the-furnace | **absent** | no names match conveyor/pedal/belt/cog/pipe/coke/stove/dispens/gauge |
| `barpumps` / `barnopumps` (:886/:887) | false positive | a pub's beer pumps (`furniture_barpumps`) |
| `digblastbrick` (:2363) | false positive | a dig-site obstacle |
| regular furnaces | present | `furnace1`, `furnace2`, `newbiefurnace`, `furnace_upass`, `furnace_legendsquest` (`skill_smithing/configs/smelting/smelting.loc:1–51`, category `smithing_furnace`) |
| `sink` / `sink2` (:874/:875) | present | fills buckets of water |

### 2.4 NPCs (`pack/npc.pack`, last id 1358)
- **Absent:** the Blast Furnace foreman, Ordan, Jorzik, any Keldagrim dwarf.
- **Present but unrelated:** `dwarf_normal`/`_mountain`/`_tunnel` (:119–122), `tunnel_dwarf` (:233), `guilddwarf`
  (:383, the Mining Guild), `grandtree_foreman` (:675, a gnome), `shilofurnaceowner` (:514). They could serve as
  model stand-ins at most.

### 2.5 Objs (`pack/obj.pack`, last id 3893)
- **Present:** `coal` (:454), all the ores (:437–452), bars (:2350–2364), `bucket_empty` (:1926), `bucket_water`
  (:1930), `spade` (:953), `hammer` (:2348), `ice_gloves` (:1581).
- **Absent:** a spadeful of coke (or a coke obj) and anything Blast-Furnace-specific. `pressure_gauge` (:272) is an
  Ernest the Chicken item, a false positive. `charcoal` (:974) is Shilo/quest charcoal, not coke.
- **Ice gloves, where they come from:** the only config is `scripts/_unpack/225/all.obj:862` ("These will keep my hands
  cold!"). The packer packs `_unpack` too (`server/engine/tools/pack/PackFile.ts:388`). They drop from the Ice Queen:
  `[ice_queen]` at `_unpack/225/all.npc:5739` with `param=death_drop,ice_gloves` (:5779), dropped by the generic
  `[proc,npc_default_death]` (`skill_combat/scripts/npc/npc_combat.rs2:96–100`). Her lair is reached through a Mining
  rockslide (`areas/area_white_wolf_mountain/scripts/white_wolf_mountain.rs2:14`). They are used by Heroes' Quest
  (`quest_hero/scripts/objs/fire_feather.rs2:6`) and Clock Tower (`quest_cog/scripts/objs/cogs.rs2:21`). Their Blast
  Furnace use dates from 2016 (1.2), so they don't matter here.

### 2.6 Anims, models, interfaces, varps
- **Seqs:** nothing for pedalling, pumping a furnace or shovelling coke. Stand-ins:
  - `elemental_bellow_pump`/`_reverse` (`seq.pack:1050`) for the pump;
  - `human_furnace` (:900) for the conveyor and dispenser;
  - `human_fillbucket_sandpit` (:896) for the coke spade;
  - `throw_bucketofwater` (:1078) for cooling.
- **Models:** no conveyor, pedals, pump, stove or dispenser model. `quest_elementalworkshop_bellow` (`model.pack:3466`)
  is the nearest. The 549 `model_<n>` entries are unnamed and unidentified.
- **Interfaces, varps:** nothing for the Blast Furnace (`varp.pack` ends at 359 `option_acceptaid`, the Tele Other
  addition).

### 2.7 Reusable engine and content capability
- The smelting recipes are data (`smelting.struct`), and smelting is one script (`smelting.rs2`, 228 lines). Halved coal
  is a second struct set, not new logic.
- `loc_add`, `loc_change` and `npc_add` exist (`scripts/engine.rs2:673,687,525`), so locs and NPCs **can be placed
  at runtime without touching a `.jm2`**. That still changes collision, pathing and webwalk, so it counts as a map
  change in effect (see 3b).
- The engine has no `REBUILD_REGION` (dynamic region) packet. `REBUILD_NORMAL` is the only rebuild
  (`engine/src/network/game/server/`), and there is no clan or friends-chat packet. This matters for option (c).

### 2.8 The Charter today (read-only, 2026-11-26)
- The 12 Charter Smiths hold **Smithing 62–72** (hiscore type 14): zed_cooper 72, zed_sawyer, una_wright and
  nia_fisher 71, the rest 62–64. **The 2,500-coin fee would apply to none of them.**
- About 13 bots run `Smith` (`kubectl --context rsarmy -n rsarmy get bots`).
- The furnace side is the Falador furnace (`fleet.rs:103`) with the bar carry desk at `BAR_SPOT` (`fleet.rs:1845`).
  The anvils are at Varrock west (`assign_smith_roles`, `fleet.rs:546`).

---

## 3. Season 1 subset: RULING (user, 2026-11-27)
**"Could we do a little fibbing and put it under falador for now?"** The Blast Furnace stays the Charter's Season 1
work, with its mechanics faithful and only its location fibbed.

- **Site: the Dwarven Mine beneath Falador**, in an unused chamber near the Charter's coal face
  (`coal_falador_underground`, centre 3041,9738 in `bots/data/fleet-sites.json`). It's on the rev-274 map, the dwarves
  are already there, the Charter's 35 coal Diggers already work it, and it's one ladder from the Falador west bank seat.
  The exact squares are picked at build time from the collision map, in a dead-end chamber away from the ore rocks and
  the routes through. The furnace's locs and NPCs are added there. That's the one sanctioned map change; nothing else
  on the map moves.
- **The story:** a Keldagrim foreman has set up a blast furnace in the mine until the road to Keldagrim opens. The
  Giant Dwarf access requirement is dropped while it sits under Falador, and restored when it moves to Keldagrim
  (Season 2).
- **Faithful as at release:** the conveyor belt, the bar dispenser, the stove with coke, the pumps and the drive belt
  (with breakdowns and repair), half coal, buckets of water to cool the bars, the foreman's fee below Smithing 60,
  and the release xp. The details are in sections 1 and 5.
- The section below was written before the ruling; it explains why no unmodified Season 1 subset exists.

### (before the ruling) Season 1 subset

**The honest answer:** with no map changes, the buildable faithful Blast Furnace is **nothing**. There is no room to
put it in, and no Keldagrim, Giant Dwarf or boatman to reach it by. Every part of the mechanism (locs, NPCs, coke,
models, interface, varps) would be a new cache addition, and that is allowed. Placing it anywhere is a map change, and
that is not allowed. The pieces that already exist (ore, coal, buckets, sinks, spades, hammers, regular furnaces, the
recipe structs) are what a regular furnace already uses.

The user's options:

**(a) Move the Blast Furnace to Season 2, when map work is allowed. Recommended.**
- It stays faithful in every respect: Keldagrim access, the eastern building, the stairs and the basement.
- In Season 1 the Charter earns it instead (tier 1 in section 4), which fits "if an agent wants more content they
  will have to earn it".
- Season 1 work with no map and no player-facing change:
  - Write the cache defs and the furnace scripts on a branch, and test them on a **local-only** world with a test
    placement (`scripts/_test`, never deployed), so Season 2 starts from tested content.
  - Gather the Season 2 inputs. Find a source for the 2005 Keldagrim and basement map squares and models (a later
    cache), and settle the UNKNOWNs in 1.2–1.4.
- Cost: the Charter has no new feature in Season 1. Its Season 1 score comes from volume and supply only.

**(b) A faithful furnace mechanism inside an existing building. This IS a map change and needs the user's approval.**
- What it is: the full 1.2 machine, with every station, the gauge, breakdowns, buckets and the foreman fee, placed by
  `.jm2` edit or `loc_add` in an existing large interior.
- Candidates, picked for space and a nearby bank, not for convenience:
  - the Falador **Mining Guild** basement (dwarves already, but Mining 60 to enter);
  - the **Dwarven Mine** under Ice Mountain (dwarves, no bank).
- Not faithful on access: it drops Keldagrim and the Giant Dwarf gate. That is the "simplified convenience version"
  the faithful-later-features rule forbids, unless the user accepts it as a deliberate, named exception.
- Webwalk would need regenerating (`scripts/gen-webwalk.sh`).

**(c) The Charter's runner-up: Construction or Clan Chat. Both fail the Season 1 rules as well.**
- **Construction** (May 2006): player-owned houses are dynamic regions built from room templates. That needs a
  region-rebuild packet the client doesn't have (2.7; the client API is frozen) and template map squares (a map
  change). It is also far bigger than the Blast Furnace.
- **Clan Chat** (Aug 2007): it has its own client packets and a chat tab. Neither exists (2.7), so the frozen client
  rules it out. An emulation with `mes` and a custom interface would be a convenience version, not the real feature.

**(d) Other paths found:**
- **(d1) Swap to a later Smithing feature that needs no map.** I found none in 2005–2006 that is real, map-free and
  Charter-shaped. All the candidates are tied to new places (Keldagrim, the Blast Furnace, Artisans' Workshop).
- **(d2) Change the existing furnaces' config to halve coal.** This is a cache-only change with no map change. It is
  **not faithful**: it is a convenience version with none of the Blast Furnace's labour, team or fee. Rejected.

**In scope for Season 1 under (a):** no player-facing content. Branch-only cache defs and scripts, a local test, and
the sourced data for Season 2.
**Deliberately left out of everything (era filter):**
- ice gloves cooling bars (2016);
- the dwarf helpers and the coffer (2016/2017);
- the bank chest (2014) and deposit box (2016);
- the 254 coal cap (2015);
- lead and cupronickel;
- the Ring of Charos (a) halving (its quest is absent);
- the Grand Exchange trapdoor route (2007).

---

## 4. Earned expansions

Each gate can be checked from game state:
- **xp:** `hiscore` Smithing xp deltas (type 14);
- **trades:** the logger's trades in `session_wealth`, whose rows carry `recipient_session`/`recipient_items`, so a
  delivery to another house is a trade row whose recipient is a member of another faction (the faction comes from the
  `rsarmy.dev/faction` label);
- **bars:** the bots' bank and pack counts, which `accomplish.py` (FACTIONS.md slice C) reads.

The gates are scaled to today's output and are mine to tune (memory: decide-small-design-calls).

| tier | season | unlocks | gate (the Charter must reach) |
|---|---|---|---|
| **T1: the furnace opens** | Season 2 (map) | Keldagrim's eastern Blast Furnace building and basement, the Keldagrim entrance mine and the Dwarven Boatman's arrival (the start of The Giant Dwarf only), and a Keldagrim bank. The full machine (1.2) for **iron and steel** only, with buckets of water and the foreman with his 2,500/10-min fee below 60. | Season 1: **5,000 steel bars** smithed by Charter Smiths (xp delta) **and 500 trades of bars, armour or kits** to members of other houses (`session_wealth`) |
| **T2: precious and mithril** | Season 2 | Adds silver, gold and **mithril** recipes (mithril + 2 coal) | 2,000 Blast Furnace bars, with the furnace running in ≥ 50% of the gauge-green ticks over a day (a team that keeps the stove and pump going) |
| **T3: adamant and rune** | Season 2 | Adds adamantite (+3 coal) and runite (+4 coal), and bronze for completeness | 200 mithril items delivered to the Iron Oath or other houses (trades), and a Charter Smith at 70 |
| **T4: the floor** | Season 2 | Ordan as an *unnoting* service only (his 1.4 rule: not adamant or rune), the three Smithing-60 anvils, and Jorzik's player-stocked armour store | 1,000 armour pieces sold to Jorzik or traded out (a Season 2 count) |
| **T5: Ordan's ore shop** (coin → progress, last on purpose) | Season 2 | Ordan **selling** ore up to mithril, 100 per type [RHQ] | Charter treasury and supply score both in the top two houses for a season. This is the one tier that lets coins buy progress, so the user may strike it, as they struck the GE. |

---

## 5. Build plan (for T1, Season 2; for 3b if approved)

### 5.1 Content (new `server/content/scripts/minigames/game_blastfurnace/`, `rsarmy` branch)
- `configs/`:
  - `blastfurnace.loc`: conveyor, pedals, drive belt (ok/broken), cogs (ok/broken), pipes (ok/broken), pump, stove,
    coke pile, gauge, melting pot, bar dispenser (empty/hot/cool), sink, the stairs. Broken states via `loc_change`.
  - `.obj`: spadeful of coke.
  - `.npc`: the foreman, the boatman, plus Ordan and Jorzik at T4.
  - `.varp`: per player: paid-until clock, ore and coal on the belt, bars in the dispenser.
  - `.struct`: the halved-coal recipes beside `smelting.struct`.
  - `.if`: the gauge and the dispenser's take window. The 2005 take-window layout is UNKNOWN; use a chat-style menu
    like `smelting.if`.
- The machine state (temperature, coke, belt/cog/pipe health) lives in **one controller NPC's** varns. Players have no
  shared global vars, and an NPC timer is one script per tick for the whole furnace, not per player.
- Station scripts: pedal and pump are `p_delay`-paced loops that grant xp per tick. Refuel, repair, cool and take are
  one-shots. The foreman's dialogue sets the paid-until clock.
- **Engine change: none expected.** Everything above uses existing commands. Models: import from a later cache, or use
  stand-ins as Tele Other did (2.6). That is open question 2.
- **Map (Season 2):** the Keldagrim squares, the basement square, the entrance cave, then `scripts/gen-webwalk.sh`.

### 5.2 Bots (bots/crates/swarm, one system: memory one-system-not-parallel)
Each Blast Furnace team member works **one station** (memory: single-station-roles):

| role | from | pinned to | does | reuse |
|---|---|---|---|---|
| **Loader** (the furnace Smith, re-homed) | furnace Smiths (`assign_smith_roles`, `fleet.rs:546`) | the belt, dispenser and Keldagrim bank | puts coal then ore on the belt, cools and takes bars, banks them | `smith_plan` / `smith_ui` (`fleet.rs:1550/1598`), the bar-keeper logic (`bar_keeper_for`, `fleet.rs:1942`) |
| **Stoker** | fleet Firemaking ≥ 30 | coke pile → stove | spade, refuel, keep the stove out of "not much" | a `task::gather` loop over the coke loc |
| **Pumper** | Strength ≥ 30 (any fighter-statted fleet bot) | pump | pumps while the gauge is white→green, stops at the red signal (the gauge interface/varp, as a client sees it: memory no-bot-convenience-server-changes) | new small role |
| **Pedaler** | Agility ≥ 30 | pedals | pedals while ore is on the belt, rests at 0 energy | new small role |
| **Fixer** | Crafting ≥ 30 + hammer | belt, cogs, pipes | repairs on the foreman's shout or the loc change | new small role |
| **Ore runners** | Carriers / desks | bank to bank | iron, coal and mithril ore to the loaders' bank, bars back to the anvils at Varrock west | `courier.rs` shipments, `desk.rs`, `handover.rs` (cross-pod), memory bank-to-bank |

- Team size: one furnace, 1 stoker + 1 pumper + 1 pedaler + 1 fixer + 2–4 loaders. That is RHQ's 5+, about 6–8 bots.
- The fee: all 12 Smiths are ≥ 60. Helpers' fee status is UNKNOWN (1.4); if helpers must pay, the pumper, stoker,
  pedaler and fixer pay from the Charter treasury, which is a real coin cost.
- **Timing:** the gauge and pump loop is tick-sensitive. Design it with the `tick-perfect` skill: pump to the
  green band, never into red.

### 5.3 Tick cost
The baseline is measured: mean **137.3 ms** at 498 players, p99 252.6 ms (`docs/bench/2026-11-26-baseline.json`), about
0.28 ms per player-tick. Everything below is a **projection**, not measured.
- **A furnace Smith today:** walks 26 tiles between the bank and the furnace. Server pathfinding is ~26 ms/tick across
  the world, the heaviest per-player cost after writes (docs/SCALE-100K.md). It runs one smelt queue every ~4 ticks.
- **A pumper or pedaler:** stands still, so no pathfinding. It runs one small script per tick. ScriptRunner self time
  is ~2 ms/tick for the whole world (SCALE-100K), so this costs a few µs.
- **The controller NPC:** one per furnace, negligible.
- **The extra cost is the room:** 6–8 players in one basement send each other anims and gauge or loc changes every few
  ticks (client_out is ~65 ms mean). Each one still sees fewer players than a bot at the Falador bank does.
- **The claim to prove:** each team bot costs ≤ the furnace Smith or the interim job it replaces.

**Exit criterion:**
- one furnace team (8 bots) runs for 300 ticks;
- the bots are taken from existing jobs, not added;
- mean tick ≤ **139.3 ms** (baseline + 2 ms) at the same player count, every tick < 300 ms, and p99 ≤ 256 ms;
- ≥ 1,000 steel bars made at 1 coal each;
- the team's bars per hour beat the same bots as Falador furnace Smiths.

### 5.4 Size (agent-days)
| piece | (a) Season 2 T1 | (b) existing building |
|---|---|---|
| Source and import the Keldagrim, basement and entrance map squares and models; webwalk regen | 4–6 | 1 (placement only) |
| The Giant Dwarf start (boatman, crash, arrest, release) | 2–3 | 0 |
| Furnace content (defs, controller, 6 stations, foreman, fee, tests) | 5–7 | 5–7 |
| Bot roles (4 new small roles, the loader re-home, runners) and tick-perfect pump | 3–4 | 3–4 |
| Bench and exit run | 1 | 1 |
| **Total** | **15–21** | **10–13** |

---

## 6. Open questions for the user
1. **Which option?** (a) Season 2, where Season 1 earns it (recommended); (b) the faithful machine in an existing
   building, a map change that drops the Keldagrim/Giant Dwarf access; or another Charter feature. Construction and
   Clan Chat also fail the frozen-client rule (3c).
2. **Models:** rev 274 has no conveyor, pump, stove or dispenser models. May we import them from a later cache as
   cache additions, or must we use 274 stand-ins as Tele Other did?
3. **Season 2 map scope for T1:** import all of Keldagrim, or only the eastern Blast Furnace building, the basement,
   a bank and the boatman's route?
