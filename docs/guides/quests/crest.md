# Family Crest

> Generated from `quests/quest_crest` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%crestquest` (complete = `^crest_complete` = 11) |
| quest points | 1 |
| journal title | Family Crest |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%crestquest = ^crest_not_started [0]`**

- I can start this quest by speaking to Dimintheis in East
- Varrock
- To complete this quest I need:
- Level 40 Mining
- Level 40 Crafting
- Level 40 Smithing
- Level 59 Magic
- I also need to be able to defeat a level 170 Demon
- I have agreed to restore Dimintheis' family crest to him.

**`%crestquest > ^crest_spoken_dimintheis [1]`**

- I found Caleb working as a Chef in Catherby and told him of my Quest for his father to restore his Family Crest.
- I discovered the Crest had been split into three with each of Dimintheis' three sons taking a piece each.

**`%crestquest = ^crest_spoken_dimintheis [1]`**

- I need to find his son Caleb. The last Dimintheis heard of him he was a great chef beyond White Wolf Mountain

**`%crestquest > ^crest_spoken_caleb [2]`**

- I gave Caleb the Swordfish, Bass, Tuna, Salmon and Shrimp he needed for his salad in return for his crest piece.

**`%crestquest = ^crest_spoken_caleb [2]`**

- Caleb will let me have his piece in return for:
- I have cooked Tuna with me one cooked Tuna
- I have cooked Bass with me one cooked Bass
- I have cooked Salmon with me one cooked Salmon
- I have cooked Shrimp with me one cooked Shrimp
- I have cooked Swordfish with me one cooked Swordfish
- I have one crest piece, I need to find the other two
- Caleb told me his brother Avan is on a treasure hunt in the desert somewhere - I should search for him there
- The Al-Kharid Gem Trader told me that Avan is wearing a yellow cape, and headed into the desert by the scorpions
- I found Avan by some gold rocks North of Al-Kharid.
- I should find a dwarf named Boot who lives somewhere in the mountains and knows where to find 'Perfect Gold'
- Avan gave me his crest piece in return for a ruby ring and ruby necklace made of high quality 'perfect gold'.
- Avan will give me his crest piece if I can bring him a ruby ring and ruby necklace made from 'perfect gold'
- Boot told me 'perfect gold' can be found underground somewhere East of Ardougne, but is difficult to get to
- I have a ruby ring made of 'perfect gold' with me
- I need to make a ruby ring made of 'perfect gold'
- I have a ruby necklace made of 'perfect gold' with me
- I need to make a ruby necklace made of 'perfect gold'
- The final crest piece is with their brother Johnathon who is a magical demon hunter at a tavern near the wilderness
- I found Johnathan looking very ill at the Jolly Boar Inn.
- He soon recovered when I used an antipoison potion on him.
- I found Johnathon looking very ill at the Jolly Boar Inn
- I took all three pieces of the crest back to Dimintheis in
- Varrock. As a reward Dimintheis gave me some magical gauntlets that could be enchanted by his sons to give them bonuses in specific skills, and would always return to Dimintheis for me to reclaim if I ever lost them
- QUEST COMPLETE!
- Johnathon lost his piece of the family crest to a demon named Chronozon under the Air Obelisk in the Wilderness
- Chronozon is very powerful. I need to hit him with each of the four spells of death before he can be defeated

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^crest_not_started` | 0 |
| `^crest_spoken_dimintheis` | 1 |
| `^crest_spoken_caleb` | 2 |
| `^crest_caleb_piece` | 3 |
| `^crest_caleb_where` | 4 |
| `^crest_spoken_gem_trader` | 5 |
| `^crest_spoken_avan` | 6 |
| `^crest_spoken_boot` | 7 |
| `^crest_avan_piece` | 8 |
| `^crest_spoken_johnathon` | 9 |
| `^crest_cured_johnathon` | 10 |
| `^crest_wind_blast_used` | 0 |
| `^crest_water_blast_used` | 1 |
| `^crest_earth_blast_used` | 2 |
| `^crest_fire_blast_used` | 3 |
| `^crest_north_room_lever` | 4 |
| `^crest_north_lever` | 5 |
| `^crest_south_lever` | 6 |
| `^crest_cooking_gauntlets_chosen` | 7 |
| `^crest_goldsmithing_gauntlets_chosen` | 8 |
| `^crest_chaos_gauntlets_chosen` | 9 |
| `^crest_all_spells_cast` | 15 |
| `^crest_perfect_mine_lower_bound` | 0_42_151_48_20 |
| `^crest_perfect_mine_upper_bound` | 0_42_151_52_29 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `caleb_fitzharmon` | Caleb | hide | Catherby (2819,3451) ×1 |
| `johnathon_fitzharmon` | Johnathon | hide | Lumber Yard (floor 1) (3279,3503) ×1 |
| `avan` | Man | hide | 60 tiles from Toll Gate (3295,3285) ×1 |
| `boot_the_dwarf` | Boot | hide | Kingdom of Asgarnia (underground) (2965,9811) ×1 |
| `dimintheis` | Dimintheis | hide | 82 tiles from Varrock (3279,3404) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `leveri` | Lever | 57 tiles from Legends' Guild (underground) (2722,9718) ×1 |
| `leveri2` | Lever | script-spawned or not placed |
| `leverg` | Lever | 57 tiles from Fishing Platform (underground) (2722,9710) ×1 |
| `leverg2` | Lever | script-spawned or not placed |
| `leverh` | Lever | 54 tiles from Fishing Platform (underground) (2724,9669) ×1 |
| `leverh2` | Lever | script-spawned or not placed |
| `famcrest_doorh2g1` | Door | 57 tiles from Fishing Platform (underground) (2723,9711) ×1 |
| `famcrest_doorh2` | Door | 57 tiles from Necromancer (underground) (2719,9671) ×1 |
| `famcrest_doorg2h1` | Door | 55 tiles from Fishing Platform (underground) (2722,9671) ×1 |
| `famcrest_doori2h1` | Door | 48 tiles from Fishing Platform (underground) (2727,9690) ×1 |

## Items the quest checks for or takes

- Crest part (`avan_crest`): taken, up to 1 at once
- Bass (`bass`): taken, up to 1 at once
- Crest part (`caleb_crest`): taken, up to 1 at once
- Family crest (`family_crest`): checked
- Crest part (`johnathon_crest`): taken, up to 1 at once
- last_useitem (`last_useitem`): taken, up to 1 at once
- 'perfect' necklace (`perfect_ruby_necklace`): taken, up to 1 at once
- 'perfect' ring (`perfect_ruby_ring`): taken, up to 1 at once
- Salmon (`salmon`): taken, up to 1 at once
- Shrimps (`shrimp`): taken, up to 1 at once
- Steel gauntlets (`steel_gauntlets`): taken, up to 1 at once
- Swordfish (`swordfish`): taken, up to 1 at once
- Tuna (`tuna`): taken, up to 1 at once

## Rewards (quest-complete block)

- 1 × Steel gauntlets

