# Witch's House

> Generated from `quests/quest_ball` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%ballquest` (complete = `^ball_complete` = 7) |
| quest points | 4 |
| journal title | Witch's House |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%ballquest = ^ball_not_started [0]`**

- I can start this quest by speaking to the little boy standing by the long garden just north of taverley
- I must be able to defeat a level 53 enemy

**`%ballquest = ^ball_started [1]`**

- A small boy has kicked his ball over the fence into the nearby garden, and I have agreed to retrieve it for him.
- I should find a way into the garden where the ball is

**`%ballquest = ^ball_found_magnet [2]`**

- I have found a magnet in a cupboard in the basement

**`%ballquest = ^ball_unlocked_mousedoor [3], ^ball_read_diary_after_door [5]`**

- I have worked out how to unlock the back door to the garden

**`%ballquest = ^ball_defeated_experiment [6]`**

- Now the shapeshifter is dead I should return the boy's ball

**`%ballquest = ^ball_complete [7]`**

- After puzzling through the strangely elaborate security system, and defeating a very strange monster, I returned the child's ball to him, and he thanked me for my help.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^ball_not_started` | 0 |
| `^ball_started` | 1 |
| `^ball_found_magnet` | 2 |
| `^ball_unlocked_mousedoor` | 3 |
| `^ball_read_diary_after_door` | 5 |
| `^ball_defeated_experiment` | 6 |
| `^witchrat_coord` | 0_45_54_23_10 |
| `^ball_experiment_spawn_coord` | 0_45_54_55_6 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `witchrat` | Mouse | hide | not placed in maps (script-spawned) |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `witchpot` | Potted plant | Taverley (2900,3474) ×1 |
| `witchhousedoor` | Door | Taverley (2901,3473) ×1 |
| `magnetcbshut` | Cupboard | Taverley (underground) (2898,9873) ×1 |
| `magnetcbopen` | Cupboard | script-spawned or not placed |
| `witchmousehole` | Mouse hole | Taverley (2903,3466) ×1 |
| `witchbackdoor` | Door | Taverley (2901,3465) ×1 |
| `witchsheddoor` | Door | Druids' Circle (2934,3463) ×1 |
| `witchfountain` | Fountain | Taverley (2909,3470) ×1 |

## Items the quest checks for or takes

- Ball (`ball`): taken, up to 1 at once
- Cheese (`cheese`): taken, up to 1 at once
- Magnet (`magnet`): taken, up to 1 at once
- Door key (`witches_doorkey`): checked

## Rewards (quest-complete block)

- 6325 hitpoints xp

