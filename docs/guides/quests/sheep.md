# Sheep Shearer

> Generated from `quests/quest_sheep` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%sheep` (complete = `^sheep_complete` = 22) |
| quest points | 1 |
| journal title | Sheep Shearer |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%sheep = ^sheep_not_started [0]`**

- I can start this quest by speaking to Farmer Fred at his farm just a little way North West of Lumbridge
- I asked Farmer Fred, near Lumbridge, for a quest. Fred said he'd pay me for shearing his sheep for him!

**`%sheep < ^sheep_complete [22]`**

- I need to collect <tostring($ballsToGo)> more balls of wool.
- I have collected all 20 balls of wool.

**`otherwise`**

- I brought Farmer Fred 20 balls of wool, and he paid me for it!
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^sheep_not_started` | 0 |
| `^sheep_started` | 1 |
| `^sheep_last_wool` | 20 |

</details>

## Items the quest checks for or takes

- Ball of wool (`ball_of_wool`): taken, up to 1 at once

## Rewards (quest-complete block)

- 150 crafting xp
- 60 × Coins

