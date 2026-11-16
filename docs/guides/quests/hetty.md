# Witch's Potion

> Generated from `quests/quest_hetty` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%hetty` (complete = `^hetty_complete` = 3) |
| quest points | 1 |
| journal title | Witch's Potion |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%hetty = ^hetty_not_started [0]`**

- I can start this quest by speaking to Hetty in her house in Rimmington, West of Port Sarim

**`%hetty = ^hetty_started [1]`**

- I spoke to Hetty in her house at Rimmington. Hetty told me she could increase my magic power if I can bring her certain ingredients for a potion.
- Hetty needs me to bring her the following:
- I have an onion with me
- An onion
- I have a rat's tail with me
- A rat's tail
- I have a piece of burnt meat with me
- A piece of burnt meat
- I have an eye of newt with me
- An eye of newt

**`%hetty = ^hetty_objects_given [2]`**

- I brought her an onion, a rat's tail, a piece of burnt meat and an eye of newt which she used to make a potion.
- I should drink from the cauldron and improve my magic!

**`otherwise`**

- I drank from the cauldron and my magic power increased!
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^hetty_not_started` | 0 |
| `^hetty_started` | 1 |
| `^hetty_objects_given` | 2 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `hettycauldron` | Cauldron | Rimmington (2967,3205) ×1 |

## Items the quest checks for or takes

- Burnt meat (`burnt_meat`): checked
- Eye of newt (`eye_of_newt`): checked
- Onion (`onion`): checked
- Rats tail (`rats_tail`): checked

## Rewards (quest-complete block)

- 325 magic xp

