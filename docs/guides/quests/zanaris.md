# Lost City

> Generated from `quests/quest_zanaris` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%zanaris` (complete = `^zanaris_complete` = 6) |
| quest points | 3 |
| journal title | Lost City |

## Requirements found in code

- `stat(crafting) < 31` in `[if_button,questlist:zanaris]` (quests/quest_zanaris/scripts/zanaris_journal.rs2)
- `stat(woodcutting) < 36` in `[if_button,questlist:zanaris]` (quests/quest_zanaris/scripts/zanaris_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%zanaris = ^zanaris_not_started [0]`**

- I can start this quest by speaking to the Adventurers in the Swamp just south of Lumbridge.
- To complete this quest I need:
- Level 31 Crafting
- Level 36 Woodcutting
- Level 36 Woodcutting and be able to defeat a Level 101 Spirit without weapons

**`%zanaris = ^zanaris_started [1]`**

- According to one of the adventurers in Lumbridge Swamp the entrance to Zanaris is somewhere around there.
- Apparently there is a leprechaun hiding in a tree nearby who can tell me how to enter the Lost City of Zanaris

**`%zanaris = ^zanaris_spoken_shamus [2]`**

- I found a Leprechaun hiding in a nearby tree.
- He told me that the entrance to Zanaris is in the shed in Lumbridge swamp but only if I am carrying a Dramen Staff
- I can find a Dramen Tree in a cave on Entrana somewhere

**`%zanaris = ^zanaris_spirit_defeated [3]`**

- He told me that the entrance to Zanaris is in the shed in
- Lumbridge swamp but only if I am carrying a Dramen Staff.
- The Dramen Tree was guarded by a powerful Tree Spirit.
- With the Spirit defeated I can cut a branch from the tree

**`%zanaris = ^zanaris_tree_chopped [4]`**

- I cut a branch from the tree.
- I should craft the branch from the tree into a staff

**`%zanaris = ^zanaris_staff_made [5]`**

- I cut a branch from the tree and crafted a Dramen Staff.
- I should enter Zanaris by going to the shed in Lumbridge Swamp while keeping the Dramen staff with me

**`%zanaris = ^zanaris_complete [6]`**

- With the mystical Dramen Staff in my possession I was able to enter Zanaris through the shed in Lumbridge swamp
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^zanaris_not_started` | 0 |
| `^zanaris_started` | 1 |
| `^zanaris_spoken_shamus` | 2 |
| `^zanaris_spirit_defeated` | 3 |
| `^zanaris_tree_chopped` | 4 |
| `^zanaris_staff_made` | 5 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `zanarisleprechaun` | Shamus | hide | not placed in maps (script-spawned) |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `leprechauntree` | Tree | Jail (3138,3212) ×1 |
| `dramentree` | Dramen tree | 46 tiles from Entrana (underground) (2860,9734) ×1 |
| `zanarisdoor` | Door | Lumbridge Swamp (3202,3169) ×1 |

## Items the quest checks for or takes

- Dramen branch (`dramen_branch`): taken, up to 1 at once

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

