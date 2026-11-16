# Jungle Potion

> Generated from `quests/quest_junglepotion` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%junglepotion` (complete = `^junglepotion_complete` = 12) |
| quest points | 1 |
| journal title | Jungle Potion |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%junglepotion = ^junglepotion_not_started [0]`**

- I can start this quest by speaking to Trufitus Shakaya who lives in the main hut in Tai Bwo Wannai village on the island of Karamja.
- I spoke to Trufitus, he needs to commune with the gods, he's asked me to help him by collecting herbs.

**`%junglepotion = ^junglepotion_get_snake_weed [1]`**

- I need to pick some fresh Snakeweed for Trufitus.

**`%junglepotion = ^junglepotion_found_snake_weed [2]`**

- I picked some fresh Snakeweed for Trufitus.
- I need to give the Snake Weed to Trufitus.

**`%junglepotion = ^junglepotion_get_ardrigal [3]`**

- I've given Snakeweed to Trufitus.
- I need to pick some fresh Ardrigal for Trufitus.

**`%junglepotion = ^junglepotion_found_ardrigal [4]`**

- I picked some fresh Ardrigal for Trufitus.
- I need to give the Ardrigal to Trufitus.

**`%junglepotion = ^junglepotion_get_sito_foil [5]`**

- I've given Snakeweed and Ardrigal to Trufitus.
- I need to pick some fresh Sito Foil for Trufitus.

**`%junglepotion = ^junglepotion_found_sito_foil [6]`**

- I picked some fresh Sito Foil for Trufitus.
- I need to give the Sito Foil to Trufitus.

**`%junglepotion = ^junglepotion_get_volencia_moss [7]`**

- I've given Snakeweed, Ardrigal and Sito Foil to Trufitus.
- I need to pick some fresh Volencia Moss for Trufitus.

**`%junglepotion = ^junglepotion_found_volencia_moss [8]`**

- I picked some fresh Volencia Moss for Trufitus.
- I need to give the Volencia Moss to Trufitus.

**`%junglepotion = ^junglepotion_get_rogues_purse [9]`**

- I've given Snakeweed, Ardrigal, Sito Foil and Volencia Moss to Trufitus.
- I need to pick some fresh Rogues Purse for Trufitus.

**`%junglepotion = ^junglepotion_found_rogues_purse [10]`**

- I picked some fresh Rogues Purse for Trufitus.
- I need to give the Rogue Purse to Trufitus.

**`%junglepotion = ^junglepotion_found_all_herbs [11]`**

- I have given Trufitus Snakeweed, Ardrigal,
- Sito Foil,Volencia moss and Rogues purse.
- Trufitus needs to commune with the gods.
- I should speak to Trufitus.

**`%junglepotion >= ^junglepotion_complete [12]`**

- Trufitus Shakaya of the Tai Bwo Wannai village needed some jungle herbs in order to make a potion which would help him commune with the gods. I collected five lots of jungle herbs for him and he was able to commune with the gods.
- As a reward he showed me some herblore techniques.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^junglepotion_not_started` | 0 |
| `^junglepotion_get_snake_weed` | 1 |
| `^junglepotion_found_snake_weed` | 2 |
| `^junglepotion_get_ardrigal` | 3 |
| `^junglepotion_found_ardrigal` | 4 |
| `^junglepotion_get_sito_foil` | 5 |
| `^junglepotion_found_sito_foil` | 6 |
| `^junglepotion_get_volencia_moss` | 7 |
| `^junglepotion_found_volencia_moss` | 8 |
| `^junglepotion_get_rogues_purse` | 9 |
| `^junglepotion_found_rogues_purse` | 10 |
| `^junglepotion_found_all_herbs` | 11 |
| `^junglepotion_complete_after_spoken` | 13 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `snake_vine_full` | Marshy jungle vine | Cairn Isle (2760,3014) ×2 |
| `ardrigal_palm_full` | Palm tree | 56 tiles from Karamja (2870,3115) ×1; 66 tiles from Karamja (2874,3124) ×1; +1 more places |
| `sito_soil_full` | Scorched earth | Tai Bwo Wannai (2784,3067) ×4 |
| `volencia_moss_rock_full` | Rock | Karamja (2850,3035) ×3 |
| `rogues_purse_cave_full` | Fungus covered Cavern wall | Karamja (underground) (2850,9476) ×2; 58 tiles from Karamja (underground) (2869,9517) ×1 |
| `pothole_cave_entrance` | Rocks | 60 tiles from Tai Bwo Wannai (2824,3118) ×1 |
| `jp_caverocksout` | Hand holds | 66 tiles from Tai Bwo Wannai (underground) (2830,9522) ×1; 66 tiles from Tai Bwo Wannai (underground) (floor 1) (2830,9522) ×1; +1 more places |

## Items the quest checks for or takes

- Ardrigal (`ardrigal`): checked
- Rogues purse (`rogues_purse`): checked
- Sito foil (`sito_foil`): checked
- Snake weed (`snake_weed`): checked
- Unidentified herb (`unidentified_snake_weed`): checked
- Volencia moss (`volencia_moss`): checked

## Rewards (quest-complete block)

- 775 herblore xp

