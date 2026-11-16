# Doric's Quest

> Generated from `quests/quest_doric` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%doricquest` (complete = `^doric_complete` = 100) |
| quest points | 1 |
| journal title | Dorics' Quest |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%doricquest = 0`**

- I can start this quest by talking to Doric at his home north of Falador.

**`%doricquest = 10`**

- I have spoken to Doric
- I need to collect some items and bring them to Doric
- 6 Clay
- 4 Copper Ore
- 2 Iron Ore

**`otherwise`**

- I have collected some Clay, Copper Ore, and Iron Ore.
- Doric rewarded me for all my hard work.
- I can now use Doric's Anvils whenever I want.
- QUEST COMPLETE!

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `doric` | Doric | hide | Druids' Circle (2952,3451) ×1 |

## Items the quest checks for or takes

- Clay (`clay`): taken, up to 6 at once
- Copper ore (`copper_ore`): taken, up to 4 at once
- Iron ore (`iron_ore`): taken, up to 2 at once
- Clue scroll (`trail_clue_easy_simple022`): checked

## Rewards (quest-complete block)

- 1300 mining xp

