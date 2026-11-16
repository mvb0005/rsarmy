# Temple of Ikov

> Generated from `quests/quest_ikov` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%ikov` (complete = `^ikov_completed_armadyl` = 80) |
| quest points | 1 |
| journal title | ? |

## Requirements found in code

- `stat(thieving) >= 42` in `[oploc2,ikov_traplever]` (quests/quest_ikov/scripts/ikov_dungeon.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- Temple of Ikov

**`%ikov = ^ikov_not_started [0]`**

- I can start this quest at the Flying Horse Inn in Ardougne by speaking to Lucien
- I must have:
- Level 42 thieving
- Level 40 ranged

**`%ikov = ^ikov_started [10]`**

- Lucien has asked me to retrieve the Staff of Armadyl from the Temple of Ikov. The entrance is near Hemenster. He has given me a pendant so I can enter the chamber of fear.

**`(%ikov = ^ikov_disabled_trap [20]) \| (%ikov = ^ikov_pulled_lever [30])`**

- I have entered the chamber of fear. I found a trap on a lever and have disabled it. I pulled the lever.
- I have found some boots of lightness. I have entered the
- Ice Cavern and found some arrows made of ice.

**`%ikov < ^ikov_completed_armadyl [80]`**

- I have entered the chamber of fear. I found a trap on a lever and have disabled it. I pulled the lever; I went into another chamber and was attacked by a Fire Warrior! I killed it using arrows made of ice and my trusty bow.
- My path is blocked by lava. Winelda will teleport me across if I first get her twenty limpwurt roots
- My path was blocked by lava. Winelda teleported me across after I got her twenty limpwurt roots.
- I agreed to help the Guardians of Armadyl, I will kill Lucien. The guardians gave me a pendant that I will need to enable me to attack him
- I now have the staff. Lucien said that he would be staying in his house north of Varrock

**`%ikov = ^ikov_completed_armadyl [80]`**

- I agreed to help the Guardians of Armadyl. I killed
- Lucien and banished him from this plane!

**`%ikov = ^ikov_completed_lucien [90]`**

- I recovered the Staff of Armadyl from the Temple of Ikov.
- Lucien was staying at his house north of Varrock. He said that the staff had made him more powerful!
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^ikov_not_started` | 0 |
| `^ikov_started` | 10 |
| `^ikov_disabled_trap` | 20 |
| `^ikov_pulled_lever` | 30 |
| `^ikov_defeated_fire_warrior` | 40 |
| `^ikov_spoken_winelda` | 50 |
| `^ikov_paid_winelda` | 60 |
| `^ikov_helping_armadyl` | 70 |
| `^ikov_lever` | 0 |
| `^ikov_bridge` | 1 |
| `^ikovbridge_zone_lower` | 0_41_153_24_36 |
| `^ikovbridge_zone_upper` | 0_41_153_26_37 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `ikov_firewarrior` | Fire Warrior of Lesarkus | 84 | not placed in maps (script-spawned) |
| `ikov_winelda` | Winelda | hide | McGrubor's Wood (underground) (2656,9875) ×1 |
| `ikov_lucien1` | Lucien | hide | East Ardougne (2573,3321) ×1 |
| `ikov_lucien2` | Lucien | 14 | Palace (3176,3476) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `secretdoor2` | Wall | McGrubor's Wood (underground) (2643,9892) ×1; 53 tiles from Battlefield (underground) (2575,9631) ×1 |
| `ikov_darkstairsdown` | Stairs | Hemenster (underground) (2651,9808) ×1 |
| `ikov_dooroffearl` | Gate | Hemenster (underground) (2662,9815) ×1 |
| `ikov_dooroffearr` | Gate | Hemenster (underground) (2661,9815) ×1 |
| `ikov_mendedleverdoorl` | Gate | Hemenster (underground) (2662,9803) ×1 |
| `ikov_mendedleverdoorr` | Gate | Hemenster (underground) (2661,9803) ×1 |
| `ikov_darkstairs` | Stairs | 58 tiles from East Ardougne (underground) (2638,9740) ×1; 50 tiles from Fishing Guild (underground) (2638,9763) ×1 |
| `ikov_leverbracket` | Lever bracket | Hemenster (underground) (2671,9804) ×1 |
| `ikov_mendedlever` | Lever | script-spawned or not placed |
| `ikov_chestclosed` | Closed chest | Flax (underground) (2710,9850) ×5; Sorcerers' Tower (underground) (2719,9838) ×1 |
| `ikov_chestopen` | Open chest | script-spawned or not placed |
| `ikov_traplever` | Lever | Hemenster (underground) (2665,9855) ×1 |
| `ikov_trapladder` | Ladder | Hemenster (underground) (2682,9849) ×1 |
| `ikov_trapleverdoor` | Door | Hemenster (underground) (2648,9857) ×1 |
| `ikov_firewarriordoor` | Door | McGrubor's Wood (underground) (2646,9870) ×1 |
| `ikov_shinykeydoor` | Door | McGrubor's Wood (2657,3496) ×1 |
| `ikov_luciendoor` | Door | Palace (3176,3481) ×1 |

## Items the quest checks for or takes

- Lever (`ikov_lever`): taken, up to 1 at once
- Shiny key (`ikov_shinykey`): checked
- Staff of armadyl (`ikov_staffofarmardyl`): taken, up to 1 at once
- Limpwurt root (`limpwurt_root`): taken, up to 20 at once

## Rewards (quest-complete block)

- 10500 ranged xp
- 8000 fletching xp

