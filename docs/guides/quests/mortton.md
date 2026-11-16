# Shades of Mortton

> Generated from `quests/quest_mortton` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%morttonquest` (complete = `^mortton_quest_complete` = 85) |
| quest points | 3 |
| journal title | Shades of Mort'ton |

## Requirements found in code

- `stat(crafting) < 12` in `[label,craft_limestonebrick]` (quests/quest_mortton/scripts/quest_mortton.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%morttonquest = 0`**

- I can start this quest by exploring the town of Mort'ton which is accessible from the southern edge of Mort Myre.

**`%morttonquest = ^mortton_quest_complete [85]`**

- I travelled to the town of Mort'ton where the people had an affliction. I found the diary of 'Herbi Flax' and managed to work out the ingredients for a special serum. The serum worked on the afflicted and I was able to speak to several villagers.
- After slaying five shades and helping to rebuild a sacred temple, I was able to put the shades spirits to rest. The town has pretty much returned to normal, except for all the shade activity, but now I have a way to put the shades spirits to rest and gain access to their treasure filled lairs!
- QUEST COMPLETE!

**`%morttonquest >= ^mortton_read_diary [5]`**

- (no new text)

**`%morttonquest >= ^mortton_made_serum [10]`**

- I made my way down through Mort Myre and found the town of Mort'ton. I discovered a diary which had some notes on a special serum in it. I made the serum.

**`%morttonquest >= ^mortton_kill_shades [15]`**

- I made serum 207 from tarromin, water and ashes by using
- Herbi Flax's diary. I wonder what the serum is used for?
- I used the serum on a local NPC and I've been able to ask a few questions about the place.
- I talked to Razmire Keelgan and he asked me to kill five shades for him. He seems to hate them!

**`%morttonquest >= ^mortton_shades_to_razmire [45]`**

- I've killed five shades and showed the remains to Razmire.
- Razmire told me to show the remains to Ulsquire.

**`%morttonquest >= ^mortton_shades_to_ulsquire [47]`**

- I showed Ulsquire the shade remains and he gave me some information which may be useful.

**`%morttonquest >= ^mortton_rebuild_temple [55]`**

- Ulsquire seems to know a lot about this area, he's quite interested in 'Flaemtaer temple' and wishes he could rebuild it.

**`%morttonquest >= ^mortton_can_light_altar [60]`**

- I helped rebuild the temple using limestone bricks, wooden planks and nails.

**`%morttonquest >= ^mortton_created_sacred_oil [65]`**

- When all of the temple walls were rebuilt, a fire altar appeared. The flame from the altar was sacred.
- I placed a flask of olive oil in the flame and it became sacred oil.

**`%morttonquest >= ^mortton_created_pyre_logs [70]`**

- I used sacred oil on logs turning them into pyre logs.

**`%morttonquest >= ^mortton_logs_on_pyre [75]`**

- I placed some pyre logs onto a funeral pyre.

**`%morttonquest >= ^mortton_lit_pyre [80]`**

- I placed the shade remains on the pyre and set it on fire in order to put the Shades to rest.

**`%morttonquest = ^mortton_read_diary [5]`**

- I made my way down through Mort Myre and I found the town of Mort'ton.
- I discovered a diary which had some interesting notes in it. Maybe it was important?
- I discovered a diary which had some interesting notes in it, I placed the book in my bank.
- I've found a diary which has some interesting notes in it. Perhaps this can help me?

**`%morttonquest = ^mortton_made_serum [10]`**

- I made serum 207 from tarromin, water and ashes by using Herbi Flax's diary. I wonder what the serum is used for?

**`%morttonquest = ^mortton_kill_shades [15]`**

- I have to kill five shades.

**`%morttonquest = ^mortton_killed_1_shade [20]`**

- I've killed one shade, I need to kill another four.

**`%morttonquest = ^mortton_killed_2_shades [25]`**

- I've killed two shades, I need to kill another three.

**`%morttonquest = ^mortton_killed_3_shades [30]`**

- I've killed three shades, I need to kill another two.

**`%morttonquest = ^mortton_killed_4_shades [35]`**

- I've killed four shades, I need to kill another one.

**`%morttonquest = ^mortton_killed_5_shades [40]`**

- I've killed all five shades, I should return to Razmire now.

**`%morttonquest = ^mortton_shades_to_razmire [45]`**

- I should show the shade remains to Ulsquire.

**`%morttonquest = ^mortton_shades_to_ulsquire [47]`**

- Ulsquire seems to know a lot about this area, maybe if I investigate around here a little more I can help the locals.

**`%morttonquest = ^mortton_ulsquire_temple [50]`**

- (no new text)

**`%morttonquest = ^mortton_rebuild_temple [55]`**

- I've started rebuilding the temple using limestone bricks, wooden planks and nails. I wonder what power the temple has, if any?
- I have some olive oil which Ulsquire said may be useful when the temple is constructed.

**`%morttonquest = ^mortton_can_light_altar [60]`**

- There must be some way to make use of the altar that appears in the middle of the temple.

**`%morttonquest = ^mortton_created_sacred_oil [65]`**

- Ulsquire said something about putting the Shades to rest by giving them a holy cremation, maybe this oil can help?

**`%morttonquest = ^mortton_created_pyre_logs [70]`**

- Maybe the pyre logs are connected to the Shade remains?
- I have some Shade remains, I need to find a way to put its spirit to rest.
- I have some pyre logs, perhaps I can use these somehow to put a Shades spirit to rest.
- I have some Shade remains and I have some pyre logs, I can now try to put a shades spirit to rest.

**`%morttonquest = ^mortton_logs_on_pyre [75]`**

- I need to put the shade remains on the funeral pyre and then light it in order to put the shade spirit to rest.

**`%morttonquest = ^mortton_lit_pyre [80]`**

- The shades spirit was released, I should tell Ulsquire.

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^mortton_used_serum_on_ulsquire` | 0 |
| `^ulsquire_visible` | 1 |
| `^mortton_used_serum_on_razmire` | 2 |
| `^razmire_visible` | 3 |
| `^shadeattack` | 4 |
| `^ulsquire_perm_serum_used` | 5 |
| `^razmire_perm_serum_used` | 6 |
| `^player_made_perm_serum` | 7 |
| `^shades_table_searched` | 8 |
| `^shades_ulsquire_oil_given` | 28 |
| `^mortton_unlocked_shade_lair` | 29 |
| `^mortton_gave_dairy_to_apothecary` | 30 |
| `^mortton_temple_fullpool_warning` | 31 |
| `^mortton_not_started` | 0 |
| `^mortton_read_diary` | 5 |
| `^mortton_made_serum` | 10 |
| `^mortton_kill_shades` | 15 |
| `^mortton_killed_1_shade` | 20 |
| `^mortton_killed_2_shades` | 25 |
| `^mortton_killed_3_shades` | 30 |
| `^mortton_killed_4_shades` | 35 |
| `^mortton_killed_5_shades` | 40 |
| `^mortton_shades_to_razmire` | 45 |
| `^mortton_shades_to_ulsquire` | 47 |
| `^mortton_ulsquire_temple` | 50 |
| `^mortton_rebuild_temple` | 55 |
| `^mortton_can_light_altar` | 60 |
| `^mortton_created_sacred_oil` | 65 |
| `^mortton_created_pyre_logs` | 70 |
| `^mortton_logs_on_pyre` | 75 |
| `^mortton_lit_pyre` | 80 |
| `^mortton_temple_shadow_transform_center_coord` | 0_54_51_46_54 |
| `^mortton_razmire_coord` | 0_54_51_33_32 |
| `^mortton_temple_altar_coord` | 0_54_51_50_52 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `apothecary` | Apothecary | hide | 48 tiles from Varrock (3195,3404) ×1 |
| `ulsquire_shauncy` | Ulsquire Shauncy | hide | not placed in maps (script-spawned) |
| `ulsquire_shauncy_afflicted` | Afflicted(Ulsquire) | hide | Mort'ton (3496,3289) ×1 |
| `razmire_keelgan` | Razmire Keelgan | hide | not placed in maps (script-spawned) |
| `razmire_keelgan_afflicted` | Afflicted(Razmire) | hide | Mort'ton (3489,3296) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `shades_experimentshelf` | Shelf | Mort'ton (3481,3279) ×1 |
| `shades_experimenttable` | Smashed table | Mort'ton (3482,3278) ×1 |
| `mortton_signpost` | Signpost | 40 tiles from Mort'ton (3463,3310) ×1 |

## Items the quest checks for or takes

- Limestone (`limestone`): taken, up to 1 at once
- Diary (`serum_book`): taken, up to 1 at once
- Loar remains (`shade_bones1`): taken, up to 2 at once

## Rewards (quest-complete block)

- 2000 crafting xp
- 2000 herblore xp

## Other xp given during the quest

- 335 herblore in `[label,apothecary_give_diary]`
- 1.5 crafting in `[label,craft_limestonebrick]`
- 6 crafting in `[label,craft_limestonebrick]`

