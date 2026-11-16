# Waterfall Quest

> Generated from `quests/quest_waterfall` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%waterfall_quest` (complete = `^waterfall_complete` = 10) |
| quest points | 1 |
| journal title | Waterfall Quest |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%waterfall_quest = ^waterfall_not_started [0]`**

- I can start this quest by speaking to Almera in her house next to the Baxtorian Falls.
- I need to be able to fight Level 84 Giants.

**`%waterfall_quest = ^waterfall_started [1]`**

- I spoke to Almera in a house close to the Baxtorian waterfall. Her son was missing so I offered to help find him. The boy, Hudon's looking for treasure in the waterfall.

**`%waterfall_quest = ^waterfall_spoken_to_hudon [2]`**

- I found Hudon a short raft ride down the river. He is convinced there is treasure here somewhere. Maybe I need to do a little research.

**`%waterfall_quest = ^waterfall_opened_book_on_baxtorian [3]`**

- I found a book in the tourist office about Baxtorian. The book tells of a sad love story about 2 elf lovers. It ends with Baxtorian withdrawing to his home under the waterfall after his wife dies. It is told that only Glarial could enter their home.
- The book also mentions Glarial's tomb and a pebble, it appears that the pebble is used to enter the tomb.
- From what I understand Glarial's pebble was hidden in a cave under the Tree Gnome Village by Golrie's ancestors.

**`%waterfall_quest = ^waterfall_entered_glarial_tomb [4]`**

- I have managed to enter the tomb of Glarial.
- I found Glarial's Urn within the tomb.
- I should keep looking to see what else I can find.
- There must be something that will help me down here.
- Inside the tomb I found Glarial's amulet and ashes. I wonder if I can find my way into Baxtorian's home through the waterfall?

**`%waterfall_quest = ^waterfall_entered_waterfall [5]`**

- Inside the tomb I found Glarial's Amulet and used it to enter Baxtorian Falls. I should look around and see if I can find the treasure.

**`%waterfall_quest = ^waterfall_entered_puzzle_room [6]`**

- Inside the tomb I found Glarial's Amulet and used it to enter Baxtorian Falls.
- I found a Chalice within Baxtorian Falls which looks like it contains Baxtorian's Treasure. However, it is floating out of reach. I'll need to work out how to get to it.

**`%waterfall_quest = ^waterfall_placed_amulet [8]`**

- I found a Chalice within Baxtorian Falls which looks like it contains Baxtorian's Treasure. The Chalice was floating out of reach but I worked out how to raise the floor to get to it. Now I just need to retrieve the treasure from it.

**`%waterfall_quest = ^waterfall_complete [10]`**

- I found a Chalice within Baxtorian Falls which contained
- Baxtorian's Treasure. The Chalice was floating out of reach but I worked out how to raise the floor to get to it. I then managed to obtain the treasure by swapping it for Glarial's
- Ashes.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^waterfall_not_started` | 0 |
| `^waterfall_started` | 1 |
| `^waterfall_spoken_to_hudon` | 2 |
| `^waterfall_opened_book_on_baxtorian` | 3 |
| `^waterfall_entered_glarial_tomb` | 4 |
| `^waterfall_entered_waterfall` | 5 |
| `^waterfall_entered_puzzle_room` | 6 |
| `^waterfall_placed_amulet` | 8 |
| `^waterfall_poured_ashes` | 10 |
| `^waterfall_fail_coord` | 0_39_53_31_21 |
| `^waterfall_raised_room_door_coord` | 0_40_154_44_45 |
| `^waterfall_original_room_door_coord` | 0_40_154_6_45 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `almera_waterfall_quest` | Almera | hide | Baxtorian Falls (2522,3498) ×1 |
| `hadley_waterfall_quest` | Hadley | hide | Baxtorian Falls (2516,3428) ×1 |
| `golrie_waterfall_quest` | Golrie | hide | Tree Gnome Village (underground) (2515,9581) ×1 |
| `gerald_waterfall_quest` | Gerald | hide | 44 tiles from Combat Training Camp (2528,3414) ×1 |
| `hudon_waterfall_quest` | Hudon | hide | Baxtorian Falls (2511,3484) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `stonepillar_small_waterfall_quest` | Pillar | Coal Trucks (underground) (2569,9910) ×7; Agility Training Area (underground) (floor 1) (2536,9909) ×6; +1 more places |
| `glarials_tombstone_waterfall_quest` | Tombstone of glarial | Kingdom of Kandarin (2558,3444) ×1 |
| `glarials_tomb_waterfall_quest` | Tomb of glarial | 47 tiles from Combat Training Camp (underground) (2542,9811) ×1 |
| `glarials_chest_closed_waterfall_quest` | Closed chest | Baxtorian Falls (underground) (2530,9844) ×1 |
| `glarials_chest_open_waterfall_quest` | Open chest | script-spawned or not placed |
| `lograft_waterfall_quest` | Log raft | Baxtorian Falls (2509,3493) ×1 |
| `crossing_rock_waterfall_quest` | Rock | Baxtorian Falls (2512,3468) ×1 |
| `overhanging_tree1_waterfall_quest` | Dead tree | Baxtorian Falls (2512,3465) ×1 |
| `waterfall_ledge_door` | Ledge | Baxtorian Falls (2511,3464) ×1 |
| `baxtorian_door_waterfall_quest` | Door | Kingdom of Kandarin (underground) (2575,9861) ×1 |
| `barrel_waterfall_quest` | Barrel | Baxtorian Falls (floor 1) (2512,3463) ×1 |
| `bookcase_waterfall_quest` | Bookcase | Baxtorian Falls (floor 1) (2520,3426) ×1 |
| `golrie_crate_waterfall_quest` | Crate | Tree Gnome Village (underground) (2548,9565) ×1 |
| `golrie_gate_waterfall_quest` | Door | Tree Gnome Village (underground) (2515,9575) ×1 |
| `baxtorian_crate_waterfall_quest` | Crate | Coal Trucks (underground) (2589,9888) ×1 |
| `baxtorian_door_2_waterfall_quest` | Door | Coal Trucks (underground) (2566,9901) ×4; Agility Training Area (underground) (2540,9900) ×1; +1 more places |
| `statue_queen_waterfall_quest` | Statue of Glarial | Agility Training Area (underground) (floor 1) (2539,9915) ×1; Agility Training Area (underground) (2565,9916) ×1; +1 more places |
| `baxtorian_chalice_waterfall_quest` | Chalice of eternity | Agility Training Area (underground) (floor 3) (2539,9910) ×1; Coal Trucks (underground) (2603,9910) ×1; +1 more places |

## Items the quest checks for or takes

- Arrow shaft (`arrow_shaft`): checked
- Ball of wool (`ball_of_wool`): checked
- Book on baxtorian (`baxtorian_book_waterfall_quest`): checked
- A key (`baxtorian_key_waterfall_quest`): checked
- Bow string (`bow_string`): checked
- Dragon leather (`dragon_leather`): checked
- Dragon leather (`dragon_leather_black`): checked
- Dragon leather (`dragon_leather_blue`): checked
- Dragon leather (`dragon_leather_red`): checked
- Glarial's amulet (`glarials_amulet_waterfall_quest`): taken, up to 1 at once
- Glarial's pebble (`glarials_pebble_waterfall_quest`): checked
- Glarial's urn (`glarials_urn_full_waterfall_quest`): taken, up to 1 at once
- A key (`golrie_key_waterfall_quest`): taken, up to 1 at once
- Hard leather (`hard_leather`): checked
- Headless arrow (`headless_arrow`): checked
- Knife (`knife`): checked
- Leather (`leather`): checked
- Logs (`logs`): checked
- Magic logs (`magic_logs`): checked
- Maple logs (`maple_logs`): checked
- Needle (`needle`): checked
- Oak logs (`oak_logs`): checked
- Thread (`thread`): checked
- Willow logs (`willow_logs`): checked
- Yew logs (`yew_logs`): checked

## Rewards (quest-complete block)

- 13750 attack xp
- 13750 strength xp
- 2 × Diamond
- 2 × Gold bar
- 40 × Mithril seeds

## Other xp given during the quest

- 0 agility in `[oploc1,baxtorian_chalice_waterfall_quest]`
- 0 agility in `[oploc1,baxtorian_chalice_waterfall_quest]`

