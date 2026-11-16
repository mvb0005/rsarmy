# Gertrude's Cat

> Generated from `quests/quest_fluffs` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%fluffs` (complete = `^fluffs_complete` = 6) |
| quest points | 1 |
| journal title | Gertrude's Cat |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%fluffs = ^fluffs_not_started [0]`**

- I can start this quest by talking to Gertrude. She can be found in a house south of the road leading west out of Varrock.

**`%fluffs = ^fluffs_started [1]`**

- I accepted the challenge of finding Gertrude's lost cat.
- I need to speak to Shilop and Wilough at the marketplace.

**`%fluffs = ^fluffs_paid_boy [2]`**

- I spoke to Shilop, Gertrude's Son.
- I need to go to their play area and find the lost cat and return it to Gertrude.

**`%fluffs = ^fluffs_gave_milk [3]`**

- I found the lost cat but it won't come back.
- I still need to get her to follow me home.

**`%fluffs = ^fluffs_gave_sardine [4]`**

- I gave the cat milk and sardines.

**`%fluffs = ^fluffs_rescued [5]`**

- The cat didn't follow me back.
- I gave Fluffs her kitten back.
- She ran off home.

**`%fluffs = ^fluffs_complete [6]`**

- I helped Gertrude to find her lost cat,
- I fed it and returned her missing kitten,
- Gertrude gave me my very own pet for a reward.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^fluffs_not_started` | 0 |
| `^fluffs_started` | 1 |
| `^fluffs_paid_boy` | 2 |
| `^fluffs_gave_milk` | 3 |
| `^fluffs_gave_sardine` | 4 |
| `^fluffs_rescued` | 5 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `gertrudescat` | Gertrudes cat | hide | Lumber Yard (floor 1) (3306,3512) ×1 |
| `kittens_mew` | Crate | hide | Lumber Yard (3298,3514) ×6 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `gertrudefence` | Broken fence | Lumber Yard (3305,3493) ×1 |
| `gertrudeempty_barrel` | Barrel | Lumber Yard (3296,3509) ×17 |
| `gertrudeempty_crate` | Crate | Lumber Yard (3299,3516) ×28 |

## Items the quest checks for or takes

- Bucket of milk (`bucket_milk`): taken, up to 1 at once
- Coins (`coins`): taken, up to 100 at once
- Doogle leaves (`doogleleaves`): taken, up to 1 at once
- Fluffs' kitten (`gertrudekittens`): taken, up to 1 at once
- last_useitem (`last_useitem`): taken, up to 1 at once
- Raw sardine (`raw_sardine`): taken, up to 1 at once
- Seasoned sardine (`seasoned_sardine`): taken, up to 1 at once
- Clue scroll (`trail_clue_hard_map001`): checked

## Rewards (quest-complete block)

- 1525 cooking xp

