# Big Chompy Bird Hunting

> Generated from `quests/quest_chompybird` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%chompybird` (complete = `^chompybird_complete` = 65) |
| quest points | 2 |
| journal title | Big Chompy Bird Hunting |

## Requirements found in code

- `stat(cooking) < 30` in `[oplocu,chompybird_spitroast_empty]` (quests/quest_chompybird/scripts/raw_chompy.rs2)
- `stat(fletching) >= 5` in `[if_button,questlist:chompybird]` (quests/quest_chompybird/scripts/chompybird_journal.rs2)
- `stat(cooking) >= 30` in `[if_button,questlist:chompybird]` (quests/quest_chompybird/scripts/chompybird_journal.rs2)
- `stat(ranged) >= 30` in `[if_button,questlist:chompybird]` (quests/quest_chompybird/scripts/chompybird_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%chompybird = ^chompybird_not_started [0]`**

- I can start this quest by speaking to the ogre Rantz who lives East of the Ogre City, North of the Swamp Pool.
- To complete this quest I need:
- Level 5 Fletching
- Level 30 Cooking
- Level 30 Ranging
- I have all the stats needed to complete this quest.

**`%chompybird = ^chompybird_complete [65]`**

- Once I had Rantz's bow, it was easy to hunt chompy birds using the nearby swamp toads. I cooked and seasoned a
- Chompy Bird for Rantz and his family.
- In return for this I got some experience in :
- Fletching, cooking and ranged. Plus I kept an ogre bow.
- QUEST COMPLETE!
- I found an ogre named Rantz near a cave just East of the Ogre City. When I spoke to him he seemed obsessed with using things called 'stabbers' to hunt 'Chompy Birds'.

**`%chompybird = ^chompybird_started [5]`**

- I agreed to get Rants some 'stabbers'

**`%chompybird >= ^chompybird_given_arrows [10]`**

- It turned out that 'stabbers' are a kind of specially made ogre arrow that are quite sturdily constructed. I brought
- Rantz some so that he could catch 'chompy'.
- Rantz says I need to get some 'fatsy toadies' to make the chompy come.

**`%chompybird >= ^chompybird_kids_play_with_toad [15]`**

- Rantz told me 'fatsy toadies' grow fat on swamp gas...
- I need to bring Rantz a 'fatsy toady' to catch chompy.

**`%chompybird >= ^chompybird_shown_toad [25]`**

- I managed to trap some 'fatsy toadies' by using some gas filled ogre bellows. I took the 'fatsy toady' to Rantz.
- I should drop a toad in the spot Rantz showed to me

**`%chompybird >= ^chompybird_dropped_toad [30]`**

- I dropped a fatsy toady on the spot Rantz showed me.
- I should see how Rantz catches a Chompy Bird.

**`%chompybird > ^chompybird_rantz_gave_player_bow [45]`**

- Rantz doesn't seem to be a very good shot... maybe I should try to shoot a chompy for him?

**`%chompybird = ^chompybird_rantz_tried_to_shoot_chompy [40] \| %chompybird = ^chompybird_rantz_gave_player_bow [45]`**

- Rantz has lent me an Ogre bow so I can kill a chompy bird.

**`%chompybird >= ^chompybird_player_killed_chompy [50]`**

- Rantz taught me how to use bloated swamp toads to lure
- Chompy Birds and hunt them. I've killed a chompy bird!

**`%chompybird = ^chompybird_player_killed_chompy [50]`**

- Rantz stands no chance of shooting a chompy bird - he'll starve to death if I don't help him.
- I should take this raw chompy to Rantz.

**`%chompybird >= ^chompybird_told_to_cook_chompy [55]`**

- I showed Rantz the chompy. He seemed quite impressed.
- That cheeky ogre Rantz has asked me to cook the chompy for him and his kids, and they want it seasoning as well!

**`%chompybird >= ^chompybird_chompy_cooked [60]`**

- I've cooked the chompy for that cheeky ogre and his kids,
- I'd better take it to them before they starve!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^chompybird_not_started` | 0 |
| `^chompybird_started` | 5 |
| `^chompybird_given_arrows` | 10 |
| `^chompybird_kids_play_with_toad` | 15 |
| `^chompybird_removed_rock_from_chest` | 20 |
| `^chompybird_shown_toad` | 25 |
| `^chompybird_dropped_toad` | 30 |
| `^chompybird_chompy_bird_spawned` | 35 |
| `^chompybird_rantz_tried_to_shoot_chompy` | 40 |
| `^chompybird_rantz_gave_player_bow` | 45 |
| `^chompybird_player_killed_chompy` | 50 |
| `^chompybird_told_to_cook_chompy` | 55 |
| `^chompybird_chompy_cooked` | 60 |
| `^chompybird_varbit_made_arrows` | 0 |
| `^chompybird_varbit_rantz_flavour` | 1 |
| `^chompybird_varbit_bugs_flavour_start` | 2 |
| `^chompybird_varbit_bugs_flavour_end` | 3 |
| `^chompybird_varbit_fycie_flavour_start` | 4 |
| `^chompybird_varbit_fycie_flavour_end` | 5 |
| `^chompybird_varbit_bought_feathers` | 6 |
| `^chompybird_varbit_bought_scratchers` | 7 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `chompybird_dead` | Chompy bird | hide | not placed in maps (script-spawned) |
| `chompy_bird` | Chompy bird | 6 | not placed in maps (script-spawned) |
| `rantz` | Rantz | hide | 64 tiles from Feldip Hills (2630,2981) ×1 |
| `bugs` | Bugs | hide | 74 tiles from Feldip Hills (underground) (2640,9391) ×1 |
| `fycie` | Fycie | hide | 84 tiles from Feldip Hills (underground) (2650,9393) ×1 |
| `toad` | Swamp toad | hide | Feldip Hills (2528,2983) ×12; 42 tiles from Feldip Hills (2524,2981) ×2; 43 tiles from Feldip Hills (2523,2977) ×1; 40 tiles from Feldip Hills (2599,2962) ×1; +1 more places |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `chompybird_spitroast_empty` | Ogre spit-roast | 64 tiles from Feldip Hills (2630,2990) ×1 |
| `rantzogrecaveentrance` | Cave entrance | 64 tiles from Feldip Hills (2629,2998) ×1 |
| `rantzogrecaveexitr` | Cave exit | 80 tiles from Feldip Hills (underground) (2646,9377) ×1 |
| `rantzogrecaveexitl` | Cave exit | 81 tiles from Feldip Hills (underground) (2647,9377) ×1 |
| `swampbubbles` | Swamp bubbles | The Hollows (3476,3409) ×59; Morytania (3457,3421) ×58; +69 more places |
| `swampbubbles_swamp` | Swamp bubbles | Wizards' Guild (underground) (2585,9454) ×114; Mort Myre Swamp (3425,3409) ×21; +5 more places |
| `chompybird_chest` | Locked Ogre chest | 72 tiles from Feldip Hills (underground) (2637,9398) ×1 |
| `chompybird_chest_open` | Unlocked Ogre chest | script-spawned or not placed |

## Items the quest checks for or takes

- Bloated toad (`bloated_toad`): taken, up to 1 at once
- Cabbage (`cabbage`): taken, up to 1 at once
- Chisel (`chisel`): checked
- Coins (`coins`): taken, up to 50 at once
- Cooked chompy (`cooked_chompy`): taken, up to 1 at once
- Seasoned chompy (`cooked_s_chompy`): taken, up to 1 at once
- Doogle leaves (`doogleleaves`): taken, up to 1 at once
- Equa leaves (`equa_leaves`): taken, up to 1 at once
- Ogre bellows (1) (`filled_ogre_bellow1`): taken, up to 1 at once
- Ogre bellows (2) (`filled_ogre_bellow2`): taken, up to 1 at once
- Ogre bellows (3) (`filled_ogre_bellow3`): taken, up to 1 at once
- Knife (`knife`): checked
- Ogre arrow (`ogre_arrow`): taken, up to 6 at once
- Ogre bow (`ogre_bow`): checked
- Onion (`onion`): taken, up to 1 at once
- Potato (`potato`): taken, up to 1 at once
- Raw chompy (`raw_chompy`): taken, up to 1 at once
- Tomato (`tomato`): taken, up to 1 at once
- Clue scroll (`trail_clue_medium_anagram020`): checked

## Rewards (quest-complete block)

- 262 fletching xp
- 1470 cooking xp
- 735 ranged xp

## Other xp given during the quest

- 14 cooking in `[label,cook_chompy_offquest]`
- 14.2 cooking in `[label,cook_chompy_quest]`
- 30000 ranged in `[queue,chompybird_kill]`

