# Elemental Workshop

> Generated from `quests/quest_elemental_workshop` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%elemental_workshop_bits` (complete = `sub(pow(2, ^elemental_workshop_complete), 1)`) |
| quest points | 1 |
| journal title | Elemental Workshop |

## Requirements found in code

- `stat(mining) < 20` in `[if_button,questlist:elemental_workshop]` (quests/quest_elemental_workshop/scripts/elemental_workshop_journal.rs2)
- `stat(smithing) < 20` in `[if_button,questlist:elemental_workshop]` (quests/quest_elemental_workshop/scripts/elemental_workshop_journal.rs2)
- `stat(crafting) < 20` in `[if_button,questlist:elemental_workshop]` (quests/quest_elemental_workshop/scripts/elemental_workshop_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`testbit(%elemental_workshop_bits, ^elemental_workshop_complete [20]) = ^true [1]`**

- I have found a battered book in a house in Seers Village.
- It tells of magic ore and a workshop created to fashion it.
- After fixing up the old workshop machinery, collecting ore and smelting it I was able to create an Elemental Shield.
- QUEST COMPLETE!

**`testbit(%elemental_workshop_bits, ^elemental_workshop_entered [13]) = ^true [1]`**

- Cutting open the spine of the book with a blade,
- I found a key hidden under the leather binding.
- I have found a secret door in the Seers Village smithy.
- Where is this workshop and how do I get in?
- I managed to get the waterwheel in the northern water area going by turning some valves and pulling a lever.
- The bellows in the eastern air area are now fixed,
- I just needed to stitch some leather over that hole.
- I lit the furnace with lava taken from the trough, using the stone bowl I found.
- I have made a bar from the elemental ore.
- Now I just need to make something from it.
- All I need to do now is make the shield.
- There is obviously lots to do here.

**`testbit(%elemental_workshop_bits, ^elemental_workshop_slashed_book [2]) = ^true [1]`**

- (no new text)

**`testbit(%elemental_workshop_bits, ^elemental_workshop_read_book [1]) = ^true [1]`**

- (no new text)

**`testbit(%elemental_workshop_bits, ^elemental_workshop_read_book [1]) = ^false [0]`**

- I can start this quest by reading a book found in Seers village.
- Minimum requirements:
- Level 20 Mining
- Level 20 Smithing
- Level 20 Crafting

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^elemental_workshop_read_book` | 1 |
| `^elemental_workshop_slashed_book` | 2 |
| `^elemental_workshop_water_controls_left` | 3 |
| `^elemental_workshop_water_controls_right` | 4 |
| `^elemental_workshop_water_flowing` | 5 |
| `^elemental_workshop_bellows_repaired` | 6 |
| `^elemental_workshop_furnace_lit` | 7 |
| `^elemental_workshop_air_blowing` | 9 |
| `^elemental_workshop_entered` | 13 |
| `^elemental_workshop_leather_found` | 14 |
| `^elemental_workshop_needle_found` | 15 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `elemental_workshop_bookcase` | Bookcase | Seers' Village (2716,3481) ×1 |
| `elemental_workshop_oddwall_l` | Odd looking wall | Seers' Village (2709,3495) ×1 |
| `elemental_workshop_oddwall_r` | Odd looking wall | Seers' Village (2710,3495) ×1 |
| `elemental_workshop_spiralstairstop` | Staircase | Seers' Village (2710,3497) ×1 |
| `elemental_workshop_spiralstairs` | Staircase | Seers' Village (underground) (2714,9887) ×1 |
| `elemental_workshop_box_1` | Crate | Seers' Village (underground) (2717,9894) ×1 |
| `elemental_workshop_box_2` | Crate | Seers' Village (underground) (2700,9887) ×1 |
| `elemental_workshop_box_4` | Boxes | Seers' Village (underground) (2724,9894) ×1 |
| `elemental_workshop_box_3` | Boxes | Seers' Village (underground) (2703,9894) ×1 |
| `elemental_workshop_box_5` | Crate | Camelot Castle (underground) (2739,9896) ×1 |
| `elemental_workshop_box_6` | Crate | Camelot Castle (underground) (2727,9904) ×1 |
| `elemental_workshop_box_7` | Crate | Seers' Village (underground) (2713,9898) ×1 |
| `elemental_workshop_box_8` | Crate | Seers' Village (underground) (2709,9880) ×1 |
| `elemental_workshop_valve_1` | Water Valve | Camelot Castle (underground) (2726,9908) ×1 |
| `elemental_workshop_valve_2` | Water Valve | Seers' Village (underground) (2713,9908) ×1 |
| `elemental_workshop_water_lever` | Lever | Seers' Village (underground) (2722,9906) ×1 |
| `elemental_workshop_air_lever` | Lever | Camelot Castle (underground) (2734,9887) ×1 |
| `elemental_workshop_trough` | Lava trough | Seers' Village (underground) (2706,9876) ×2 |
| `elemental_workshop_bellows_l` | Bellows | Camelot Castle (underground) (2734,9882) ×1 |
| `elemental_workshop_bellows_r` | Bellows | Camelot Castle (underground) (2736,9882) ×1 |
| `elemental_workshop_rock` | Pile of Rock | Seers' Village (underground) (2690,9903) ×22 |
| `elemental_workshop_furnace` | Furnace | Flax (underground) (2724,9874) ×1 |
| `elemental_workshop_workbench` | Workbench | Seers' Village (underground) (2717,9887) ×2 |

## Items the quest checks for or takes

- Coal (`coal`): taken, up to 4 at once
- Elemental metal (`elemental_workshop_bar`): taken, up to 1 at once
- Battered key (`elemental_workshop_key`): checked
- A stone bowl (`elemental_workshop_lava_bowl`): taken, up to 1 at once
- A stone bowl (`elemental_workshop_lava_bowl_full`): taken, up to 1 at once
- Elemental ore (`elemental_workshop_ore`): taken, up to 1 at once
- Battered book (`elemental_workshop_shield_book`): checked
- Hammer (`hammer`): checked
- Leather (`leather`): taken, up to 1 at once
- Needle (`needle`): checked
- Thread (`thread`): taken, up to 1 at once

## Rewards (quest-complete block)

- 5000 crafting xp
- 5000 smithing xp

## Other xp given during the quest

- 8 smithing in `[oplocu,elemental_workshop_furnace]`
- 20 smithing in `[oplocu,elemental_workshop_workbench]`

