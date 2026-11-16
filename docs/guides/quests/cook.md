# Cook's Assistant

> Generated from `quests/quest_cook` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%cookquest` (complete = `^cook_complete` = 2) |
| quest points | 1 |
| journal title | The Cooks' Quest |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%cookquest = 0`**

- I can start this quest by speaking to the Cook in the
- Kitchen on the ground floor of Lumbridge Castle.

**`%cookquest = 1`**

- It's the Duke of Lumbridges' birthday and I have to help his Cook make him a birthday cake. To do this I need to bring him the following ingredients:
- I have a bucket of milk with me a bucket of milk
- I have an egg with me an egg
- I have a pot of flour with me a pot of flour

**`otherwise`**

- It was the Duke of Lumbridge's birthday, but his cook had forgotten to buy the ingredients he needed to make him a cake. I brought the cook an egg, some flour and some milk and the cook made a delicious looking cake with them.
- As a reward he now lets me use his high quality range which lets me burn things less whenever I wish to cook there.
- QUEST COMPLETE!

## Objects you interact with

| loc | name | where |
|---|---|---|
| `cooksquestrange` | Cooking range | Lumbridge (3212,3215) ×1 |

## Items the quest checks for or takes

- Bucket of milk (`bucket_milk`): taken, up to 1 at once
- Egg (`egg`): taken, up to 1 at once
- Pot of flour (`pot_flour`): taken, up to 1 at once

## Rewards (quest-complete block)

- 300 cooking xp

