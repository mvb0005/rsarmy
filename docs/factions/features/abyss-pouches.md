# The Abyss + essence pouches (Ninth Altar, Season 1)

> **RULING (user, 2026-11-27):** "abyss, we will need to build this." The Abyss itself is **in Season 1**: import its
> map squares, locs, NPCs and models from a later cache, with the outer-ring obstacles, the inner-ring rifts, the
> creatures and the pouch drops (all four pouches). **The Mage of Zamorak's rune shop opens** ("yes open the shop").
> This replaces the "Season 1 subset" below, which predates the ruling.

## Season 1 scope (re-scoped by the orchestrator, 2026-11-27)

This section **replaces sections 3, 4 and 6**, the "Abyss can't be in Season 1" verdict, and section 5's size and
exit criterion. Sections 1 and 2 (the research and the rev-274 inventory) stand, and section 5's miniquest and
pouch-script plan stands with the changes below. The open questions are closed: NPC spawn lines in the maps are
fine (ruling 1), the shop opens (ruling 4), and **the rifts are not staged**: the Abyss is built in full, as it was.

**Sources of truth:** rules from the OSRS wiki's current pages where the 2005 rule is UNKNOWN (section 1 lists
them). Assets from the later cache through the shared importer (`cache-import`): the Abyss map square (47,75)
replaces our filler `m47_75`, with its locs, the three creatures, the Mage of Zamorak, the Dark Mage, the pouch,
orb and book objs, and their models and anims. Stand-ins only where a conversion fails.

### In
- **The Mage of Zamorak** at the Lum source in the Wilderness (level 6) and in the Varrock chaos temple: Talk-to,
  **Trade** (the rune shop), **Teleport**. He refuses to talk or trade with anyone wearing Saradomin or Guthix items.
- **The shop:** today's stock (fire, water, air, earth, mind, body, chaos and death runes; body leaves and blood
  arrives after the miniquest, as in OSRS), today's prices and stock sizes. Blood runes stay off the shelf until a
  blood source exists in our game (they have no use in 274's spellbook); that one line is ours and is labelled.
- **Enter the Abyss** as section 1.4: orb, three distinct teleporters, 1,000 xp, abyssal book, small pouch.
- **The teleport:** from the Wilderness mage only, after the miniquest. On arrival the player is skulled and
  Prayer drops to 0. It works under Tele Block. Arrival is at a random point of the outer ring.
- **The outer ring:** multicombat; the 12 layouts chosen per entry; tendrils (Woodcutting, axe), rock (Mining,
  pickaxe), eyes (Thieving), gap (Agility), boil (Firemaking, tinderbox), passage, blockage; success at
  (level+1)%, 25 xp, retry on failure. The layout is per player and uses the Farming owner's per-player loc overlay
  if it has landed; otherwise the obstacle's pass/fail is per player and the look is shared (labelled ours).
- **Creatures:** abyssal leech, guardian and walker with today's stats, aggression and drop tables, including the
  **in-order pouch drops** at 1/42.
- **The inner ring:** the Dark Mage (free repair, also of banked pouches; replaces a lost small pouch or book) and
  the rifts. **Open rifts:** air, mind, water, earth, fire, body, cosmic (needs Lost City), chaos, nature, law (no
  weapons or armour, as the altar's own rule). **Sealed rifts:** death, blood and soul, because rev 274 has no such
  altar; each answers with one line.
- **All four pouches:** capacities 3/6/9/12 at Runecraft 1/25/50/75, degradation by today's hidden counter, the
  degraded capacities, repair. Contents are per-player state; rune essence only (no pure essence in 274).
  Death: the pouch drops like any untradeable and its contents are cleared (ours, labelled).
- **Bots (the Ninth Altar):**
  1. the miniquest as a quest spec, paced (section 5.2 item 1);
  2. the small pouch on Miners (section 5.2 item 2);
  3. **Abyss crafters:** a new lap for the house's crafters of the ten rune types: Edgeville bank → the mage →
     an obstacle the bot's skills can pass → rift → craft → home → bank, with pouches filled at the bank and
     repaired at the Dark Mage. It replaces the talisman walk per rune type once the Abyss is unlocked. Runelord's
     trade-fed line is unchanged.

### Out
- Tiaras, combination runes, the necklace of binding (same update, other features). The abyssal bracelet, lantern,
  needle and colossal pouch, the Abyssal Nexus passage, Abyssal Space, Slayer-task and Rune-cape rules (later).
- The death, blood and soul altars.

### Order of work (one owner; each slice testable on `tw-abyss-pouches`)
1. **A0:** pouches (all four, degrade, Check), the miniquest, both mage spawns and the shop. No map needed.
2. **A1:** the map import, teleport, skull and drain, obstacles, creatures and drops, the Dark Mage, the rifts.
3. **Bots:** the miniquest spec and the Miner pouch, then the Abyss crafter lap.

### Size (re-estimated)
| piece | agent-days |
|---|---|
| importer share: square (47,75), its locs, 5 NPCs, objs, models and anims | 2 |
| A0 content (section 5.5's first row, plus three more pouches, degradation, the shop) | 3 |
| A1 content: teleport, 12 layouts, obstacles, creatures, drops, Dark Mage, rifts | 4.5 |
| bots: miniquest spec, Wilderness corridor, Miner pouch | 2 |
| bots: the Abyss crafter lap (obstacle choice, pouch upkeep, ten rifts) | 3 |
| measurement, ADR, deploy share | 0.5 |
| **total** | **15 agent-days = 60 buildHours** (was 50) |

The toll changes with buildHours. It is recomputed once, together with the re-measured rates (`works.py plan`,
workstream 4).

### Exit criterion (replaces 5.6)
- On `tw-abyss-pouches`, a scripted test in the style of `teleothertest` passes: the miniquest end to end; the
  god-item refusal; the orb not charging twice from one teleporter; Fill, Empty and Check on each pouch at its level
  and below it; degradation to each degraded capacity and repair; the shop's stock before and after the miniquest;
  the teleport (skull, Prayer 0); each obstacle kind passed and failed; a pouch drop arriving in order; every open
  rift landing at its altar and every sealed rift refusing.
- A bot runs the miniquest, then 20 unattended Abyss laps for each of three rune types on the test world, with a
  medium pouch won from a creature and repaired once.
- Tick time is quoted from a `scripts/ticks.sh 300` capture with 20 bots lapping. (User, 2026-11-27: tick rate is
  not a gate for now; record it, don't block on it.)
- After the unlock on world-0: ≥ 100 Altar members hold a small pouch, Miners carry 30 essence a trip, and
  Runelord's cycle stays at 8.0 ticks and 27 essence per trade.


Status (2026-11-26): research spec, nothing built. Owner: **The Ninth Altar** (leader Runelord, group `rc`, 124 members).
Season 1 winner of the re-vote (docs/FACTIONS.md, "Season 1 features"). Built to the real later implementation
(memory: faithful-later-features). Season 1 rules: no map changes, a frozen client API, and no more tick per bot than
the job a new job replaces.

**The verdict up front:** the Abyss **map is not in our cache**. Its map square is filler water with no locs and no
NPCs (section 2). So Season 1 is **Enter the Abyss and the small pouch** on the existing map. The Abyss itself and the
three larger pouches, which only drop from Abyss creatures, are Season 2. A second finding changes the pitch: **pouches
can't raise Runelord's xp/h**, because he is fed by trade and a trade carries at most 27 essence (section 5).

Source tags used below:
- **[2005]** the 13 June 2005 update post, "RuneCraft Update and Tweaks" (RS wiki `Update:RuneCraft_Update_and_Tweaks`).
- **[OSRS]** the current OSRS wiki page named in the row.
- **[RS3]** the current RS wiki page.
- **UNKNOWN** no source states it, or the sources disagree.

Most detailed rules come from current wiki pages. Where a page doesn't date a rule, the release-era behaviour is UNKNOWN.

---

## 1. The real feature

### 1.1 Release
- Everything below was released on **13 June 2005** in "RuneCraft Update and Tweaks": the Abyss, the Mage of Zamorak,
  the pouches, the scrying orb and Enter the Abyss [2005; OSRS Abyss, Small pouch, Enter the Abyss, Mage of Zamorak, Abyssal leech].
- The same update also added tiaras, combination runes and the necklace of binding [2005]. They are separate features
  and out of scope here. None of them is in our cache (`pack/obj.pack` has no tiara; its only binding item is
  `730=book_of_binding`).
- What the 2005 post says about the mage, verbatim in substance: members who have completed Rune Mysteries can use a
  Zamorakian mage "for a faster but potentially dangerous RuneCrafting method, after doing a favour for him". He is
  found "at the river source north of Edgeville" and "also serves as an emergency rune shop" [2005]. The post says
  nothing about pouches, obstacles or rifts.

### 1.2 Essence pouches
| pouch | Runecraft to use | capacity | uses before it degrades | degraded capacities | source |
|---|---|---|---|---|---|
| small | 1 | 3 | never degrades | none | [OSRS Essence pouch, Small pouch] |
| medium | 25 | 6 | ~45 | 6 → 3 → destroyed | [OSRS Essence pouch] |
| large | 50 | 9 | ~29 | 9 → 7 → 5 → 3 → destroyed | [OSRS Essence pouch] |
| giant | 75 | 12 | ~11 (the same page's text says 10; [RS3 Giant pouch] says 12 uses, then 9) | 12 → 9 → 8 → 7 → 6 → 5 → 3 → destroyed | [OSRS Essence pouch] |

- **Item:** members only, not tradeable, not equipable, not stackable, not notable. Options are Fill, Empty, Check and
  Drop. Examine (small): "A small pouch used for storing essence." [OSRS Small pouch]
- **Degradation, OSRS current:** it counts essence stored, not essence emptied. Each essence adds a random 0–3 to a
  hidden counter [OSRS Essence pouch].
  - Whether pouches degraded at release, and with which counts: **UNKNOWN**. The RS3 Giant pouch page says "no update
    entry mentions degradation".
  - Later protections are out of scope: the Runecraft cape (no skillcapes in 2005) and the Abyssal lantern.
- **Repair:** the Dark Mage (Z.M.I. initiate) at the centre of the Abyss repairs them for free. The pouches don't have to
  be in your inventory, and he repairs pouches held in the bank [OSRS Dark mage (Abyss); RS3 Abyss].
  - Astral Contact (Jan 2014) and Apprentice Cordelia's pearls (Guardians of the Rift) came later and are out of scope.
  - Whether repair was free in 2005: **UNKNOWN**. Free is the only rule any source gives.
- **Where they come from:**
  - The **small** pouch comes from the Mage of Zamorak on finishing Enter the Abyss [OSRS Small pouch, Enter the Abyss].
  - **Every size** drops from abyssal leeches, guardians and walkers, **in order**: "Players will only get a pouch if they
    have all the smaller pouches" (inventory or bank). The Runecraft level isn't needed to receive one [OSRS Essence
    pouch, Abyssal leech].
  - Drop rate: 1/42 for each size [OSRS Abyssal leech, from a 2014 moderator tweet]. [RS3 Giant pouch] gives the giant
    pouch 6/256. The rate in 2005: **UNKNOWN**.
- **A lost small pouch:** the sources disagree, so this is **UNKNOWN**.
  - [OSRS Mage of Zamorak]: you "may claim a small pouch from him if they lose one".
  - [OSRS Small pouch]: the Mage "won't replace a lost pouch"; the Dark Mage will.
  - [OSRS Dark mage (Abyss)]: the Dark Mage replaces a lost small pouch or abyssal book.
- **Contents:** they are per-player state, not stored on the item. That fits "not tradeable", but no page says it
  outright: **UNKNOWN**, our design. The pouch held rune essence only in 2005. Pure essence isn't in our cache
  (`pack/obj.pack:1437` `1436=blankrune` is the only essence).
- **What happens to a pouch and its contents on death:** **UNKNOWN**.

### 1.3 The Mage of Zamorak
- **Where:**
  - In 2005: "the river source north of Edgeville" [2005].
  - OSRS current: the end of the River Lum, roaming Wilderness levels 4–7 [OSRS Enter the Abyss]. The wiki map puts
    him at **(3104, 3560)**, which is Wilderness level 6 (`Abyss?action=raw`, the Map template).
  - He also stands at the Zamorakian altar in Varrock [OSRS Mage of Zamorak].
- **Options:** Talk-to, Trade, Teleport [OSRS Mage of Zamorak].
  - Teleport takes you to the Abyss once Enter the Abyss is done, and it works under Tele Block [OSRS Mage of Zamorak].
  - He won't talk or trade with anyone wearing Saradomin or Guthix items. Items in the inventory are fine. He still
    teleports them [OSRS Mage of Zamorak, Enter the Abyss].
- **Shop:** an "emergency rune shop" [2005].
  - OSRS stock: elemental, mind, chaos and death runes, plus body runes before the miniquest and blood runes after it
    [OSRS Mage of Zamorak].
  - The 2005 stock and prices: **UNKNOWN**.

### 1.4 Enter the Abyss (members miniquest, Order of Wizards #2)
Sources: [OSRS Enter the Abyss], [OSRS Scrying orb], [RS3 Enter the Abyss].
- **Requirement:** Rune Mysteries complete. No items are needed.
- **Steps:**
  1. Talk to the mage in the Wilderness. "Too dangerous to talk in the Wilderness": he sends you to Varrock.
  2. In the Zamorak (chaos) temple in Varrock, south-east of Aubury's shop, ask where he gets his runes. He explains the
     Abyss and gives you a **scrying orb**.
  3. Carry the orb on teleports to the rune essence mine from **3 different teleporters**. Each one partly fills the orb;
     three fill it.
     - The usual three are Aubury (Varrock), Sedridor (Wizards' Tower basement) and Cromperty (East Ardougne).
     - Brimstail (Gnome Stronghold) and Distentor (Wizards' Guild) also count.
     - OSRS current: 3 of 5. Carwen's Burthorpe teleport doesn't count (that's RS3).
  4. Go back to the Varrock temple and talk to the mage.
- **Rewards:** access to the Abyss, **1,000 Runecraft xp**, an **abyssal book** and a **small pouch** [OSRS Enter the Abyss].
  The RS wiki doesn't say whether the 2005 version gave the xp or the book: **UNKNOWN**.
- **The orb:**
  - Two ids, 5518 and 5519 [OSRS Scrying orb]; the full variant is pictured separately. Not tradeable, quest item.
  - Examine: "This orb apparently contains a cypher spell."
  - It had Drop until 23 Mar 2022, when Drop became Destroy.
- **Changes since 2005 (all excluded):**
  - the 23 Mar 2022 dialogue rewrite: the original framed the knowledge as "a Saradominist secret" [OSRS Enter the Abyss];
  - the 5 Dec 2022 move of the start from Edgeville into the Wilderness [RS3 Enter the Abyss];
  - the 2025 Slayer-task change.
- The full 2005 dialogue text: **UNKNOWN**. There is no transcript.

### 1.5 The Abyss
Sources: [OSRS Abyss], [RS3 Abyss].
- **Map:** region (47,75), x 3011–3071 by y 4803–4862 (OSRS `Abyss?action=raw`: `mapID=40|X=3040|Y=4832`, box
  3011,4862 / 3071,4803).
- **Entry:**
  - The Mage's Teleport, from the Wilderness north of Edgeville.
  - On arrival **Prayer drops to 0** and the player is **skulled**. An abyssal bracelet (later) prevents the skull.
  - The run to the mage is PvP. The Abyss itself is not PvP.
  - The skull and the drain at release: the OSRS page gives no date; [RS3] documents only later changes. Treat them as
    likely but **UNKNOWN for 2005**.
- **Outer ring:** multicombat, with aggressive creatures. Each obstacle passed gives **25 xp** in its skill [OSRS Abyss].

| obstacle | skill | tool | rule (OSRS current) |
|---|---|---|---|
| tendrils | Woodcutting | axe | level+1 % per attempt |
| rock | Mining | pickaxe | level+1 % |
| eyes | Thieving | none | level+1 % |
| gap | Agility | none | level+1 % |
| boil | Firemaking | tinderbox | level+1 % |
| passage | none | none | always succeeds |
| blockage | none | none | impassable |

  - There are 12 obstacle layouts, randomised on each entry. The nearest passable obstacle is always rocks or a gap.
  - What a failed attempt does: **UNKNOWN**; the page says only that you retry.
  - RS3 made obstacles unfailable (30 in the skill) on 4 Oct 2021. That rule is not 2005.
  - The one-way passage to the Abyssal Nexus came in 2015 and is out of scope.
- **Creatures** [OSRS Abyss, Abyssal leech]:
  - abyssal leech, combat 41, 10 hp, max hit 2, attacks every 2 ticks;
  - abyssal guardian, combat 59, melee and magic;
  - abyssal walker, combat 81, melee.
  - All are aggressive. Walkers and guardians can hit over 12. Players aren't damaged by monsters while passing through
    to the inner ring.
- **Inner ring:** no monsters. The Dark Mage floats at the centre. Rifts lead to the runic altars, and **talismans and
  tiaras aren't needed**.
  - Cosmic needs Lost City. Law needs Troll Stronghold (in OSRS the law rift's no-equipment rule was lifted on 11 Nov 2026).
    Death needs Mourning's End II, which came later (Oct 2005). Blood was usable from 2016. Soul is Kourend.
  - Which rifts worked in June 2005: **UNKNOWN**.

---

## 2. What already exists in rev 274

Searched `server/content` on branch `rsarmy`: `pack/*.pack`, `scripts/**`, `maps/*.jm2`, `maps/labels.txt`. (The first
grep pass was broken by zsh globbing, so every search here was rerun over plain directories.)

### Present
| what | where | notes |
|---|---|---|
| Rune Mysteries (the requirement) | `scripts/quests/quest_runemysteries/configs/quest_runemysteries.varp:1`, `.constant:1-4` | varp `%runemysteries`, checked as `^runemysteries_complete` |
| all 5 essence-mine teleporters | `scripts/skill_runecraft/configs/runecraft.constant:15-19` (`^essence_mine_to_aubury/sedridor/disentor/brimstail/cromperty`) | callers: `area_varrock/scripts/aubury.rs2:33,47`, `area_wizard_tower/scripts/sedridor.rs2:40,45`, `area_yanille/scripts/wizard_distentor.rs2:9,16`, `area_gnome/scripts/brimstail.rs2:14,21`, `area_ardougne_east/scripts/wizard_cromperty.rs2:10,48` |
| the teleport, one shared label | `scripts/skill_runecraft/scripts/essence_mine.rs2:1-25` (`[label,teleport_to_essence_mine](coord $tele_back_coord)`) | line 8 already records the origin in `%exit_essence_mine_coord`: this is the scrying orb's hook |
| the Varrock Zamorak temple altar | `pack/loc.pack:412` `411=chaosaltar`, placed at `maps/m50_52.jm2:7193` (`0 59 53: 411 10`) = **(3259,3381)** | south-east of Aubury (3253,3401), as the walkthrough says |
| the River Lum source, Wilderness level 6 | `maps/m48_55.jm2` (terrain present) | NPC section `:5788-5803` has skeletons (npc 90/92) around (3096–3106, 3548–3570), right at the mage's spot |
| rune objs for a shop | `pack/obj.pack:560,561,563,566` (`559=bodyrune`, `560=deathrune`, `562=chaosrune`, `565=bloodrune`) | |
| item and NPC ops over existing packets | engine OPHELD1..5 and OPNPC1..5; bot side `bots/crates/swarm/src/net.rs:164` (`op_held1`), `:166` (OPHELD2), `exec.rs:136` (`Action::OpHeld`, op1 only) | Fill, Empty and Check are OPHELD1–3: no new packet |
| model stand-ins | `quest_druidspirit/configs/*.obj` `[druid_pouch]` uses `model=inv_bagofbirdseed` with recolours; `pack/model.pack:1191` `1190=furniture_crystalball_table`; the man models in `mage_arena.npc:362-384` | the real pouch, orb and Mage models aren't in our cache |

### Partial or unrelated (don't count these)
- `pack/npc.pack:913` `912=zamorak_mage` is the **Mage Arena "Battle mage"** (`area_mage_arena/configs/mage_arena.npc:362-364`,
  `name=Battle mage`), not the Mage of Zamorak.
- `pack/synth.pack:857-859` holds `abyssal_attack`, `abyssal_death` and `abyssal_hit`. These are sounds only: no NPC,
  seq or model uses the name.
- The druid pouch (`quest_druidspirit.rs2:276-331`) is a Nature Spirit quest item, not an essence pouch.
- **Map square m47_75, the Abyss's square** (`pack/map.pack:153-154`: `160=m47_75`, `161=l47_75`;
  `maps/m47_75.jm2`, 4,099 lines). It exists as **filler terrain only**:
  - lines 1–4098 are the MAP section;
  - line 4099 is an empty `==== LOC ====`, and there is no NPC or OBJ section;
  - level 0 is 3,269 blocked tiles of `gungywater` (`f1` = `BLOCK_MAP_SQUARE 0x1`, `engine/src/engine/GameMap.ts:27`;
    tokens parsed in `engine/tools/pack/map/Pack.js:77-92`; `pack/flo.pack:7` `6=gungywater`) and 827 plain tiles,
    split by one diagonal.
  - Its neighbour `m46_75` is the same kind of filler (2,548 lines, 0 locs). `m45_75`, with 4,636 locs, is the rune
    essence mine.
  - There is no ring, no obstacles and no rifts. Building the Abyss means drawing this square: a map change.

### Absent
- **Objs:** no essence pouch (small, medium, large, giant or degraded), no scrying orb, no abyssal book. `obj.pack` ends
  at `3893=wearable_stool_white`, and there is no "pouch", "scry" or "abyss" obj.
- **NPCs:** no Mage of Zamorak, no Dark Mage, no abyssal leech, guardian or walker. `npc.pack` ends at
  `1358=boardgames_barmaid2`, and there is no "abyss" or "dark_mage" npc.
- **Locs:** no obstacle (tendrils, rock, eyes, gap, boil, passage, blockage) and no rift. No "abyss" or "rift" in
  `loc.pack`, and no Abyss label in `maps/labels.txt`.
- **Anims and models:** no "abyss" seq or model (`seq.pack`, `model.pack`). Only `seq.pack:1139` `1138=godsorb` and
  generic orb anims exist.
- **Varps:** nothing for pouch contents, a miniquest stage or orb charges.
- **Script hooks:** no Abyss teleport, skull-on-teleport, prayer drain or rift script.

**Consequence:** the Abyss can't be in Season 1. The Mage of Zamorak, the Varrock temple, the 5 teleporters and the
Rune Mysteries gate are all on the existing map, so the miniquest and the small pouch can be.

---

## 3. Season 1 subset

**In scope:** Enter the Abyss, the Mage of Zamorak and the small pouch, built faithfully, on the existing map.
1. **The Mage of Zamorak**, a new NPC config (cache addition) with Talk-to. He refuses anyone wearing Saradomin or Guthix
   items (the ones in our cache, listed at build time). Two spawns:
   - the Wilderness one at the Lum source, (3104,3560), level 6 [OSRS map; 2005 "river source north of Edgeville"];
   - the Varrock one beside the chaosaltar at (3259,3381).
   - A spawn is an NPC line in `maps/*.jm2`. It changes neither terrain nor locs, so webwalk data doesn't move. It is
     still a line under `maps/`: open question 1.
2. **Enter the Abyss** (members miniquest), as in 1.4:
   - the Wilderness talk, then the Varrock talk;
   - the scrying orb (2 objs: empty and full; not tradeable; Drop, as before 2022), charged by 3 distinct teleporters out
     of Aubury, Sedridor, Cromperty, Brimstail and Distentor;
   - the return to Varrock.
   - Rewards follow OSRS: 1,000 RC xp, an abyssal book, a small pouch. The 2005 xp and book are UNKNOWN; we follow the
     only source.
   - Dialogue: the pre-2022 OSRS flow, since the 2005 text is UNKNOWN. Written in our words, it keeps the "Saradominist
     secret" framing.
   - Miniquest state lives in a server-only varp. It is not transmitted (memory: no-bot-convenience-server-changes).
3. **The small pouch:**
   - capacity 3, RC 1, never degrades, members only, not tradeable;
   - ops Fill, Empty, Check, Drop; Check says how many essence it holds;
   - contents in a per-player varp, rune essence only.
   - Stand-in model: the druid pouch's `inv_bagofbirdseed`, recoloured. This is a stand-in, as with Tele Other's anims.
4. **A lost small pouch:** the Mage of Zamorak hands out a new one if you hold none. The sources disagree (1.2). Season 1
   has no Dark Mage, and the [OSRS Mage of Zamorak] page says he does, so we follow it.
5. **Death:** the pouch drops like any other item, and its contents are cleared. The release behaviour is UNKNOWN; this
   is our choice.

**Deliberately left out of Season 1:**
- **The Mage's Teleport option.** Without the map there is nowhere faithful to send anyone. The NPC has no op3 until
  Season 2, and he tells you the way isn't open yet. That is the only line we invent, and it ties to Runelord's
  "sealed ninth altar".
- The Abyss: the map, skull, prayer drain, obstacles, creatures, inner ring, rifts and the Dark Mage.
- The medium, large and giant pouches, their degradation and their repair. They only come from Abyss creatures, so
  adding them without that source would be a convenience.
- **The Mage's rune shop.** It is real [2005], but it is an economy-level call: open question 2.
- Tiaras, combination runes and the necklace of binding: same update, different feature.

**Who in the Ninth Altar does the miniquest:**
- Rune Mysteries is done by all 132 Miners, BankFerries and Feeders in the `swarm-rc` pod (live `rcarmy.json`, stage
  "quest done"), and by Quartz.
  - 109 of them carry the `ninth-altar` label (`kubectl --context rsarmy -n rsarmy get bots -L rsarmy.dev/faction`).
  - The other 23 have no Bot CRD, so no label. Most are the new Feeder accounts.
  - Label them before the gates count them (`factions.py sync` / `bots-import.py`).
- **Runelord is excluded.** His stage is `sedridor`, so he never finished Rune Mysteries, and his oath keeps him at the
  altar. That fits the lore: the one who never leaves is the one who never sees the Abyss.

---

## 4. Earned expansions

Gates are read from game state, for Slice C's `accomplish.py`:
- RC xp from `hiscore.value` with `type=21` (verified: Runelord is type 21, level 99);
- essence crafted from the status `main.ess_crafted` and Quartz's crafter-2 counters, cross-checked by the RC xp delta
  ÷ xp per essence;
- miniquest completions from save files (an accomplishment counter, not bot knowledge).

Live today: Runelord 19,850 ess/h, crafter 2 7,980 ess/h, so about 27.8k/h or ~670k a day.

**The RC-level wall:** none of the 134 Miners, BankFerries, Feeders and Couriers has a Runecraft hiscore row, so all
are RC level 1. Verified 2026-11-26 with underscore usernames. The Mule has no row either. Quartz is 51 and Runelord 99.
- 1,000 xp from the miniquest makes them level 9 (969 xp; level 10 is 1,154).
- So the medium (25), large (50) and giant (75) pouches mean nothing to the supply chain until members craft
  themselves. That only becomes worthwhile with the Abyss.

| tier | season | what opens (all to the real rules in 1.2–1.5) | gate (verifiable) |
|---|---|---|---|
| T0 | **Season 1** | the Mage of Zamorak (Talk), Enter the Abyss, scrying orb, abyssal book, small pouch | none: the Season 1 feature |
| T1 "The Abyss opens" | Season 2 (map: m47_75 drawn) | the Mage's Teleport; skull and Prayer drain; the outer ring's 12 layouts and 7 obstacle kinds with 25 xp each; leeches, guardians and walkers with in-order pouch drops (medium, large and giant appear); the inner ring; the Dark Mage (free repair, replaces lost pouches); rifts to **air, mind, water, earth, fire, body** | **≥ 100 Altar members completed Enter the Abyss** and **10M essence crafted by the Altar since Season 1 began** (~15 days at today's rate) |
| T2 "The deeper rifts" | Season 2 | the **chaos, nature and cosmic** rifts (cosmic still needs Lost City, as in the real game) | **20 Altar members at RC ≥ 25**, the medium-pouch level, and **1M nature runes** crafted by the crafter-2 line |
| T3 "The law rift" | Season 2 | the **law** rift (it still needs Troll Stronghold) and a Dark Mage repair route for the giant pouch, its first real use | **one Altar member besides Runelord at RC 75** (giant-pouch level) and **25M essence** crafted in all |
| T4 "Death" | Season 2+ | the **death** rift | the real requirement is Mourning's End II, which isn't in rev 274. It is a separate covet (the Death altar), so this opens only if that feature is built. Blood (2016+) is out |

Staging the rifts (T1–T3) is a deviation: in the real Abyss every rift was there from the start, and only quests gated
them. A rift that isn't earned yet answers "The rift is sealed." This is the user's "earn it" rule, told as Runelord's
dig: open question 3.

---

## 5. Build plan (Season 1 = T0)

### 5.1 Content: `server/content`, branch `rsarmy` (skill engine-change)
**New** `scripts/minigames/` or `scripts/quests/miniquest_enterabyss/`:
- `configs/enterabyss.npc`: `[mage_of_zamorak]` (Talk-to; stand-in man models with Zamorak-red recolours, after
  `mage_arena.npc:362-384`).
- `configs/enterabyss.obj`:
  - `small_pouch`: members, `tradeable=no`, iops Fill/Empty/Check/Drop, model `inv_bagofbirdseed` recoloured;
  - `scrying_orb` and `scrying_orb_full`: not tradeable; model a stand-in from the orb/crystal-ball models;
  - `abyssal_book`: book pages from the wiki transcript, or one placeholder page; a small call made at build time.
- `configs/enterabyss.varp`:
  - `%enterabyss`: stage 0..n, server-only;
  - `%scrying_orb_mask`: 5 bits, one per teleporter;
  - `%pouch_small`: 0–3, server-only.
- `scripts/mage_of_zamorak.rs2`: the dialogue for both spawns, the god-item check and the rewards.
- `scripts/essence_pouch.rs2`, written for all four sizes so Season 2 only adds objs:
  - `[opheld1,small_pouch]` Fill: moves `min(free capacity, blankrune held)`, after an RC level check;
  - `[opheld2,...]` Empty: moves `min(contents, free slots)`;
  - `[opheld3,...]` Check: a `mes` with the count.

**Changed:**
- `scripts/skill_runecraft/scripts/essence_mine.rs2`: after line 8, if `inv_total(inv, scrying_orb) > 0` and the
  miniquest is at the orb stage, set the bit for `$tele_back_coord` and swap to `scrying_orb_full` at 3 bits. There is
  one hook for all 5 callers.
- **2 NPC spawn lines**: `maps/m48_55.jm2` (NPC section, ~line 5788) and `maps/m50_52.jm2` (NPC section at line 8225).
  See open question 1.

**Engine:** none. **Cache additions:** 1 NPC, 4 objs, 3 varps. **Client:** unchanged; everything goes over OPHELD/OPNPC
and dialogue packets.

**Local test** (engine-local-boot), in the style of `teleothertest`:
- the miniquest end to end on a fresh Rune-Mysteries account;
- the Saradomin-item refusal;
- the orb not charging twice from the same teleporter;
- Fill at 24/25/26/27 essence held, Empty with 0/1/3 free slots, Check;
- a lost-pouch replacement.

### 5.2 Bots: `bots/crates/swarm`
1. **The miniquest as a quest spec**: `src/quest/enterabyss.rs`, registered in `quest/mod.rs` and run by the generic
   quester (skill `quest`).
   - Steps: Edgeville → the Lum source (Talk) → Varrock temple (Talk) → Aubury op4 → Sedridor → a third teleporter →
     Varrock temple (Talk).
   - The bot reads progress the way a player would: the orb's obj id (empty or full) in the inventory, the small pouch
     in the inventory, and dialogue text.
   - Third teleporter: **Cromperty** (East Ardougne). The nature line already travels to Ardougne. Distentor needs the
     Wizards' Guild (Magic 66), and Brimstail is farther for these bots. The trip ETA still has to be measured with the
     webwalk CLI.
   - **Wilderness:** `bots/tools/gen-routes.mts:71-74` boxes off all of z ≥ 3520. Add one carve-out corridor from the
     Edgeville ditch to (3104,3560), used only by this errand (skill webwalk; regenerate).
   - Skeletons spawn there (`m48_55.jm2:5789-5796`). The bots have 10 hp, so it's a dash: talk, then leave. Deaths are
     OK (memory: deaths-ok-progression-first), and the bot carries nothing but what the errand needs (memory:
     bank-non-essentials).
   - It runs as a **paced errand**. At most `abyss_quest_max` (default 6) members are on it at once, taken from Miners
     first. Its status shows in `rcarmy.json` (`split.abyss`: done/active/stuck).
2. **Pouch use: Miners only.** The slot math decides it.
   - **Miners** wield the pickaxe and carry 28 essence a trip (`army.rs:1086-1088`, `full_load` at `:98`).
     - With a pouch it's 27 in the pack + 3 in the pouch = **30**.
     - In the mine: at 27 held, OpHeld Fill, then mine 3 more.
     - At the Varrock east bank: deposit, close, Empty, then deposit again (`BankOps`) before the note withdraw.
     - Code: `miner_plan` (`army.rs:1063`) and `mine_plan`; `Action::OpHeld` gets an `op` field, today hard-wired to
       OPHELD1 (`exec.rs:136`, `net.rs:164`).
   - **BankFerries don't use it.** A ferry holds its talisman plus 27 essence, 28 slots.
     - A pouch would leave 26 in the pack and 3 in the pouch. Pouch contents can't be offered in a trade, and Runelord's
       window fits 27 (`army.rs:1526` `fits = 28 − his inv`).
     - So the ferry would deliver 26 in one trade and need a second, 8-tick trade for 3. That **cuts** his xp/h.
     - Ferries and Feeders bank the pouch (memory: bank-non-essentials).
   - **Runelord and Quartz don't use it.** They are fed by trade, so their rate is trades × 27.

### 5.3 Expected xp/h and trip ticks (live numbers, 2026-11-26 `rcarmy.json`)
- **Runelord's xp/h: unchanged.** He is at his ceiling now: avg50 cycle **8.0 ticks, 27 essence per trade**, 19,850
  ess/h. Pouches can't add to a trade.
- **Supply isn't the constraint.** Mined is 39,805 ess/h against 19,850 + 7,980 used, and the courier notes hold
  **3.38M essence**. So pouches don't buy more essence to craft. What they buy is fewer walks per essence.
- **Miner trip, from live numbers:**
  - 82 miners × 485 ess/h means 17.3 trips/h at 28, or ~347 ticks a trip.
  - With the pouch, the trip carries 30 essence. It adds 2 mining actions and ~4 ticks of bank close/Empty/reopen.
  - **This part is an assumption, not a result:** trip = F + 28·m, where F is the fixed teleport, walk and bank time.
    - The per-essence rate changes by 30·(F + 28·m) / (28·(F + 4 + 30·m)), with 28·m = 347 − F.
    - At F ≈ 60 (m ≈ 10 ticks per essence) that is **≈ 0 %**. At F = 150 (faster mining, levels 40–60) it is
      **≈ +2 %**. Either way it is within noise.
    - Measure F from the `MINE`/bank timestamps before quoting a number.
  - **Walks and teleports per essence: −6.7 %** (35.7 → 33.3 trips per 1,000 essence). Each miner makes about **1.1
    fewer bank round trips an hour**.
- **The miniquest itself:** each of the 132 eligible members gets 1,000 RC xp once, **132k RC xp** in all, plus 132
  quest completions toward Season 1's *volume* score. That counts 109 labelled members plus the 23 still to be labelled.

### 5.4 Tick cost per bot
- Baseline (`docs/bench/2026-11-26-baseline.json`): **mean 137.3 ms, p50 129.9, p99 252.6, at 498 players**. That is
  ~276 µs of tick per player.
- **A pouch Miner:** the same job plus 2 OPHELD packets per ~350-tick trip. That costs less than one extra packet per
  100 ticks against the ~4 writes per player per tick the server already makes. The 6.7 % fewer walk clicks per essence
  more than offset it.
  - Expected per-bot cost: **≤ today's Miner** (rule met).
  - Measured from `client_in` plus the pathfinding share, it is too small to resolve (< 1 µs per bot per tick).
- **An errand member** has the cost class of a **Runner**, the existing job it resembles: a walking quester doing Rune
  Mysteries, then becoming a Miner.
  - Decided: the errand counts as a Runner-class job. Per bot it costs ≤ a Runner: the same walking and NPC talks, over
    one ~30–40 min trip (an estimate; measure with webwalk).
  - The bot then returns to Miner at ≤ Miner cost.
  - Capped at 6 at once, so the world-level tick stays flat as well (exit criterion).

### 5.5 Size
| piece | agent-days |
|---|---|
| content: NPC, objs, varps, dialogue, pouch script, orb hook, spawns, local test | 2.0 |
| quest spec `enterabyss.rs` + the Wilderness carve-out + webwalk regen + travel ETA | 1.5 |
| miner pouch fill/empty, `OpHeld` op field, status counters | 0.5 |
| deploy (needs a world restart, batched with Tele Other's), rollout, ship-then-verify | 0.5 |
| **total** | **~4.5** |

### 5.6 Exit criterion
1. **≥ 100 Ninth Altar members** (labelled) hold a small pouch from the miniquest (status `split.abyss.done`, cross-checked in save
   files).
2. **Miners deliver 30 essence a trip** (median over 1 h).
3. Over a 300-tick capture **during** the errand rollout and again **after** it, at 498 ± 10 players:
   - world-0 tick **mean ≤ 144 ms** (baseline 137.3 + 5 %) and **p99 ≤ 265 ms** (252.6 + 5 %);
   - Runelord's avg50 stays at **cycle 8.0, 27 essence per trade**.
4. The local test passes (5.1).

---

## 6. Open questions (for the user)
1. **Are two NPC spawn lines in `maps/*.jm2` "no map change"?** The Mage of Zamorak needs one in the Wilderness and one
   in the Varrock temple. Terrain, locs and webwalk stay untouched.
   - The alternative is a scripted spawn with `npc_add` (`scripts/engine.rs2:525`). Content only uses it on demand with
     a duration, e.g. `minigames/game_ranging/scripts/ranging_guild_tower.rs2:10-12` re-adds archers when a player
     climbs the tower.
   - That would mean a respawn-on-approach trigger for a permanent NPC: workable, but unusual.
2. **Should the Mage's rune shop open in Season 1?** It is part of the real NPC [2005]. In OSRS it sells chaos, death
   and, after the miniquest, blood runes. That would unblock Magic training for every house (docs/XPH.md lists Magic as
   blocked for lack of runes), so it reaches past the Altar.
3. **Season 2: stage the rifts by accomplishment (T1–T3), or open the whole Abyss at once?** In the real game all the
   rifts opened together, gated only by quests. Staging them is the "earn it" rule, told as Runelord's dig.
