# Merlin's Crystal

> Generated from `quests/quest_arthur` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%arthur` (complete = `^arthur_complete` = 7) |
| quest points | 6 |
| journal title | Merlin's Crystal |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%arthur = ^arthur_not_started [0]`**

- I can start this quest by speaking to King Arthur at
- Camelot Castle, just North West of Catherby
- I must be able to defeat a level 39 enemy

**`%arthur = ^arthur_started [1]`**

- I spoke to King Arthur and he said I would be worth of becoming a Knight of the Round Table if I could free Merlin from a giant crystal that he has been trapped in.
- I should ask the other Knights if they have any advice for me on how I should go about doing this.

**`%arthur = ^arthur_spoken_gawain [2]`**

- Gawain think this was the work of Morgan Le Faye who lives in an impenetrable fortress south of here full of renegade knights led by the evil Sir Mordred

**`%arthur = ^arthur_spoken_lancelot [3]`**

- Gawain told me it was the work of Morgan Le Faye.
- I told Lancelot of Gawain's suspicions, and he told me that
- Mordred's Fortress is not completely impenetrable.
- There might be a way to enter with a delivery by sea...

**`%arthur = ^arthur_spoken_morgan_lefaye [4]`**

- I stowed away in a shipment of candles and reached the
- Stronghold of Sir Mordred, and bested him in combat.
- In return for sparing her son, Morgan Le Faye told me how I could break the spell that had imprisoned Merlin.
- I need to summon the spirit Thrantax at a magic symbol as close to the Crystal as I can possibly find.
- To bind Thrantax to my will I will need the following:
- I have the magic words from the Chaos Altar memorised
- Some magic words from a Chaos Altar
- I have a lit black candle with me
- A lit Black Candle
- I have the Holy Sword Excalibur with me
- The Holy Sword Excalibur from the Lady of the Lake
- I have some bat bones with me
- Some bat bones

**`%arthur = ^arthur_excalibur_bound [5]`**

- I summoned the Spirit Thrantax and forced him to aid me in breaking Morgan Le Fayes curse upon Merlin. He used his magic to weaken the crystal so that a blow from Excalibur would be able to shatter it for good.
- I should free Merlin by using Excalibur on the crystal

**`%arthur = ^arthur_freed_merlin [6]`**

- I freed Merlin by shattering the Crystal that trapped him
- Now that Merlin is freed I should speak to King Arthur to claim my reward and become a Knight of the Round
- Table

**`%arthur = ^arthur_complete [7]`**

- I freed Merlin by shattering the Crystal that trapped him and when I told King Arthur how I had singlehandedly freed
- Merlin from his prison when his other Knights had failed he immediately made me a Knight of the Round Table
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^arthur_not_started` | 0 |
| `^arthur_started` | 1 |
| `^arthur_spoken_gawain` | 2 |
| `^arthur_spoken_lancelot` | 3 |
| `^arthur_spoken_morgan_lefaye` | 4 |
| `^arthur_excalibur_bound` | 5 |
| `^arthur_freed_merlin` | 6 |
| `^chaosaltar_index` | 0 |
| `^blackcandle_index` | 1 |
| `^excalibur_started` | 2 |
| `^excalibur_spoken_beggar` | 3 |
| `^excalibur_rewarded` | 4 |
| `^keep_crate_coord` | 0_43_53_26_9 |
| `^catherby_crate_coord` | 0_43_53_50_49 |
| `^morgan_spawn_coord` | 2_43_53_18_11 |
| `^camelot_magic_symbol` | 0_43_54_28_59 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `lake_beggar` | Beggar | hide | not placed in maps (script-spawned) |
| `sir_mordred` | Sir Mordred | 39 | Keep Le Faye (floor 2) (2769,3403) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `merlincrate_wall` | Crate wall | Beehives (underground) (2777,9838) ×8 |
| `merlincrate_empty` | Crate | Catherby (2801,3442) ×1; Seers' Village (floor 1) (2722,3492) ×1 |
| `merlincrate_empty2` | Crate | Keep Le Faye (floor 1) (2779,3401) ×1 |
| `merlincrate_bucket` | Crate | script-spawned or not placed |
| `arhein_ship_on` | Gangplank | Catherby (floor 1) (2805,3421) ×1 |
| `thrantaxaltar` | Chaos altar | Chaos Temple (3239,3608) ×1 |
| `jewellersdoor` | Door | Port Sarim (3016,3246) ×1 |
| `jewellersladder` | Ladder | 41 tiles from Port Sarim (3013,3244) ×1 |
| `merlins_crystal` | Giant crystal | Camelot Castle (floor 2) (2767,3493) ×1 |

## Items the quest checks for or takes

- Bat bones (`bat_bones`): checked
- Bread (`bread`): taken, up to 1 at once
- Excalibur (`excalibur`): checked
- Lit black candle (`lit_black_candle`): taken, up to 1 at once

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

