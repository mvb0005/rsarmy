# Tribal Totem

> Generated from `quests/quest_totem` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%totemquest` (complete = `^totem_complete` = 5) |
| quest points | 1 |
| journal title | Tribal Totem |

## Requirements found in code

- `stat(thieving) < 21` in `[if_button,questlist:totem]` (quests/quest_totem/scripts/totem_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%totemquest = ^totem_not_started [0]`**

- I can start this quest by speaking to Kangai Mau in the Shrimp & Parrot restaurant in Brimhaven
- To complete this quest I need:
- Level 21 Thieving

**`%totemquest = ^totem_started [1]`**

- I agreed to help Kangai Mau on Brimhaven recover the tribal totem stolen from his village by Lord Handelmort.
- I need to get into Lord Handelmorts Mansion in Ardougne

**`%totemquest = ^totem_crate_marked [2]`**

- I found a package due for delivery to Lord Handelmort at the R.P.D.T. depot, and swapped the label for the Wizard
- Cromperty's experimental teleport block.
- I should get the R.P.D.T. men to deliver the crate now.

**`%totemquest = ^totem_crate_delivered [3]`**

- I got the R.P.D.T. men to deliver the teleport block.
- I should get Wizard Cromperty to teleport me inside now.

**`%totemquest = ^totem_teleported [4]`**

- I got the R.P.D.T. men to deliver the teleport block to Lord
- Handelmort and teleported myself inside.
- I need to find the combination for the security door.
- I worked out the combination for the door.
- I should take the tribal totem back to Kangai Mau in Brimhaven and claim my reward for helping his tribe
- I should find the Tribal Totem and return it!

**`%totemquest = ^totem_complete [5]`**

- After bypassing the traps and security inside the mansion I was able to reclaim the totem, and take it back to Kangai Mau, who rewarded me for all of my help.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^totem_not_started` | 0 |
| `^totem_started` | 1 |
| `^totem_crate_marked` | 2 |
| `^totem_crate_delivered` | 3 |
| `^totem_teleported` | 4 |
| `^totem_stairs_fail_coord` | 0_41_151_16_55 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `tribaltotemdoor` | Door | 44 tiles from East Ardougne (2635,3321) ×1 |
| `horncrate` | Crate | Necromancer (2650,3273) ×1 |
| `teleportcrate` | Crate | 46 tiles from East Ardougne (2638,3320) ×1; Necromancer (2650,3271) ×1 |
| `combodoor` | Door | 44 tiles from East Ardougne (2634,3323) ×1 |
| `totemtrapstairs` | Stairs | 41 tiles from East Ardougne (2631,3322) ×1 |
| `totemshutchest` | Chest | 48 tiles from East Ardougne (floor 1) (2638,3324) ×1 |
| `totemopenchest` | Chest | script-spawned or not placed |

## Items the quest checks for or takes

- Totem (`tribal_totem`): checked
- Address label (`tribal_totem_label`): taken, up to 1 at once

## Rewards (quest-complete block)

- 1775 thieving xp
- 5 × Swordfish

