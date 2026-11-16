# The Restless Ghost

> Generated from `quests/quest_priest` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%prieststart` (complete = `^priest_complete` = 5) |
| quest points | 1 |
| journal title | ? |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- The Restless Ghost

**`%prieststart = ^priest_not_started [0]`**

- I can start this quest by speaking to Father Aereck in the church next to Lumbridge Castle
- I must be unafraid of a Level 13 Skeleton
- Father Aereck asked me to help him deal with the Ghost in the graveyard next to the church.

**`%prieststart = ^priest_started [1]`**

- I should find Father Urhney who is an expert on ghosts.
- He lives in a shack in Lumbridge Swamp.
- I found Father Urhney in the swamp south of Lumbridge. He gave me an Amulet of Ghostspeak to talk to the ghost.

**`%prieststart = ^priest_spoken_urhney [2]`**

- I should talk to the Ghost to find out why it is haunting the graveyard crypt.
- I spoke to the Ghost and he told me he could not rest in peace because an evil wizard had stolen his skull.

**`%prieststart = ^priest_spoken_ghost [3]`**

- I should go and search the Wizard's Tower South West of
- Lumbridge for the Ghost's Skull.
- I found the Ghost's Skull in the basement of the Wizards'
- Tower. It was guarded by a skeleton, but I took it anyway.

**`%prieststart = ^priest_obtained_skull [4]`**

- I should take the Skull back to the Ghost so it can rest
- I placed the Skull in the Ghost's coffin, and allowed it to rest in peace once more, with gratitude for my help.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^priest_not_started` | 0 |
| `^priest_started` | 1 |
| `^priest_spoken_urhney` | 2 |
| `^priest_spoken_ghost` | 3 |
| `^priest_obtained_skull` | 4 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `ghostx` | Restless ghost | hide | not placed in maps (script-spawned) |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `shutghostcoffin` | Coffin | 42 tiles from Lumbridge (3249,3192) ×1 |
| `restless_ghost_altar` | Coffin | script-spawned or not placed |

## Items the quest checks for or takes

- Skull (`ghostskull`): taken, up to 1 at once

## Rewards (quest-complete block)

- 1125 prayer xp

