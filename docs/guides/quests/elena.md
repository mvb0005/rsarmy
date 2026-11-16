# Plague City

> Generated from `quests/quest_elena` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%elenaquest` (complete = `^elena_complete` = 29) |
| quest points | 1 |
| journal title | Plague City |

## Requirements found in code

- reads other quests' progress: [biohazard](biohazard.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%elenaquest = ^quest_elena_not_started [0]`**

- I can start this quest by speaking to Edmond who is in East
- Ardougne
- There aren't any requirements for this Quest.
- I've spoken to Edmond, he's asked me to help find his daughter Elena.

**`%elenaquest = ^quest_elena_started [1]`**

- I need to get some Dwellberries for Alrena so she can make me a Gasmask I'm told I'll find some in McGrubor's wood

**`%elenaquest >= ^quest_elena_gasmask [2]`**

- Alrena has given me a Gasmask to protect me from the plague while in West Ardougne.
- She's making a spare which will be in the cupboard.

**`%elenaquest = ^quest_elena_gasmask [2]`**

- I need to talk to Edmond about getting into West Ardougne

**`%elenaquest >= ^quest_elena_started_mud_patch [3]`**

- I've spoken to Edmond about getting into West Ardougne.

**`%elenaquest >= ^quest_elena_mud_patch4 [7]`**

- I've softened the ground in Edmond's garden enough to dig.
- Now I need to dig a tunnel into West Ardougne

**`%elenaquest >= ^quest_elena_started_mud_patch [3]`**

- I need to use Water to soften the ground in Edmond's garden before I can dig into it.

**`%elenaquest >= ^quest_elena_opened_tunnel [8]`**

- I've dug a tunnel into the sewers.
- I need to find a way out of the sewers and into West

**`%elenaquest >= ^quest_elena_opened_pipe [10]`**

- I've managed to clear the way into West Ardougne.
- Edmond told me to look out for an old family friend named Jethick.

**`%elenaquest = ^quest_elena_tied_rope [9]`**

- I've tied a rope to the sewer grill but I need help to pull it off.

**`%elenaquest > ^quest_elena_returned_book [21]`**

- I've spoken to Jethick, he thinks Elena was staying with the Rehnison Family, in a timber house to the north of the city.

**`%elenaquest >= ^quest_elena_shown_picture [20]`**

- (no new text)

**`%elenaquest = ^quest_elena_spoken_martha_ted [22]`**

- The Rehnisons' daughter Milli may have seen Elena.

**`%elenaquest >= ^quest_elena_spoke_to_milli [23]`**

- I've spoken to Milli about Elena, she says Elena was taken into one of the Plague Houses.

**`%elenaquest = ^quest_elena_spoke_to_milli [23]`**

- I need to get access to the Plague House. Milli said it was to the south of the city.

**`%elenaquest = ^quest_elena_spoke_to_plague_house [24] \| %elenaquest = ^quest_elena_spoke_to_clerk [25]`**

- I need clearance from either the Head Mourner or Bravek to get into the Plague House

**`%elenaquest >= ^quest_elena_spoke_to_bravek [26]`**

- Bravek might give me clearance if I make his Hangover
- Cure.

**`%elenaquest = ^quest_elena_spoke_to_bravek [26]`**

- I need to bring Bravek the Hangover Cure when I work it out.

**`%elenaquest > ^quest_elena_spoke_cured_bravek [27]`**

- I've given Bravek the Hangover Cure and he has given me a warrant to enter the plague House.

**`%elenaquest = ^quest_elena_spoke_cured_bravek [27]`**

- I need to get into the Plague House and find Elena.

**`%elenaquest >= ^quest_elena_freed_elena [28]`**

- I've freed Elena from the Plague House.

**`%elenaquest = ^quest_elena_freed_elena [28]`**

- I should go and talk to Edmond again.

**`%elenaquest >= ^elena_complete [29]`**

- I've spoken to Edmond and he thanked me for rescuing his daughter Elena. He's given me a spell to learn as a reward.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^quest_elena_not_started` | 0 |
| `^quest_elena_started` | 1 |
| `^quest_elena_gasmask` | 2 |
| `^quest_elena_started_mud_patch` | 3 |
| `^quest_elena_mud_patch1` | 4 |
| `^quest_elena_mud_patch2` | 5 |
| `^quest_elena_mud_patch3` | 6 |
| `^quest_elena_mud_patch4` | 7 |
| `^quest_elena_opened_tunnel` | 8 |
| `^quest_elena_tied_rope` | 9 |
| `^quest_elena_opened_pipe` | 10 |
| `^quest_elena_shown_picture` | 20 |
| `^quest_elena_returned_book` | 21 |
| `^quest_elena_spoken_martha_ted` | 22 |
| `^quest_elena_spoke_to_milli` | 23 |
| `^quest_elena_spoke_to_plague_house` | 24 |
| `^quest_elena_spoke_to_clerk` | 25 |
| `^quest_elena_spoke_to_bravek` | 26 |
| `^quest_elena_spoke_cured_bravek` | 27 |
| `^quest_elena_freed_elena` | 28 |
| `^elena_complete_read_scroll` | 30 |
| `^quest_elena_garden_coord` | 0_40_52_6_3 |
| `^quest_elena_sewer_mud_pile_coord` | 0_40_152_2_9 |
| `^quest_elena_west_ardy_manhole_coord` | 0_39_51_33_39 |
| `^quest_elena_west_ardy_manhole_tele_coord` | 0_39_51_33_40 |
| `^quest_elena_sewer_sewerpipe_coord` | 0_39_151_34_39 |
| `^quest_elena_black_cross_door_coord` | 0_39_51_44_9 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `elenap` | Elena | hide | West Ardougne (underground) (2541,9672) ×1 |
| `edmond` | Edmond | hide | 46 tiles from East Ardougne (2568,3334) ×1; West Ardougne (underground) (2535,9719) ×1 |
| `alrena` | Alrena | hide | 42 tiles from East Ardougne (2573,3333) ×1 |
| `mournertwa` | Mourner | hide | East Ardougne (2582,3329) ×1 |
| `bravek` | Bravek | hide | West Ardougne (2536,3314) ×1 |
| `billy_rehnison` | Billy Rehnison | hide | West Ardougne (2530,3331) ×1 |
| `ted_rehnison` | Ted Rehnison | hide | West Ardougne (2531,3331) ×1 |
| `martha_rehnison` | Martha Rehnison | hide | West Ardougne (2531,3333) ×1 |
| `milli` | Milli Rehnison | hide | West Ardougne (floor 1) (2531,3330) ×1 |
| `jethick` | Jethick | hide | West Ardougne (2540,3305) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `rehnisondoorshut` | Door | West Ardougne (2531,3328) ×1 |
| `loc_2534` | Door | West Ardougne (2540,3273) ×1 |
| `loc_2535` | Door | West Ardougne (2533,3272) ×1 |
| `plaguekeybarrel` | Barrel | Wizards' Tower (underground) (3142,9570) ×3; Battlefield (2534,3268) ×1; +1 more places |
| `plaguehousestairsdown` | Spooky stairs | Battlefield (2536,3268) ×1 |
| `plaguehousestairsup` | Spooky stairs | West Ardougne (underground) (2536,9671) ×1 |
| `elenagateshut` | Door | West Ardougne (underground) (2539,9672) ×1 |
| `plaguemudpile` | Mud pile | 47 tiles from West Ardougne (underground) (2561,9738) ×1 |
| `plaguemudpatch1` | Mud patch | 45 tiles from East Ardougne (2566,3331) ×1; 46 tiles from East Ardougne (2566,3333) ×1 |
| `plaguemudpatch2` | Mud patch | 46 tiles from East Ardougne (2566,3332) ×1 |
| `rehnisonstairs` | Stairs | West Ardougne (2527,3332) ×1 |
| `rehnisonstairstop` | Stairs | West Ardougne (floor 1) (2527,3332) ×1 |
| `plaguesewerpipe` | Sewer pipe | West Ardougne (underground) (2530,9701) ×1 |

## Items the quest checks for or takes

- A magic scroll (`ardougnescroll`): taken, up to 1 at once
- Dwellberries (`dwellberries`): taken, up to 1 at once
- Picture (`elena_picture`): checked
- A small key (`elenakey`): checked
- Gas mask (`gasmask`): checked
- Hangover cure (`hangover_cure`): taken, up to 1 at once
- Rope (`rope`): taken, up to 1 at once
- Book (`turnip_book`): taken, up to 1 at once
- Warrant (`warrant`): checked

## Rewards (quest-complete block)

- 2425 mining xp
- 1 × A magic scroll

