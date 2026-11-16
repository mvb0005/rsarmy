# The Knight's Sword

> Generated from `quests/quest_squire` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%squire` (complete = `^squire_complete` = 7) |
| quest points | 1 |
| journal title | The Knight's Sword |

## Requirements found in code

- `stat(mining) < 10` in `[if_button,questlist:squire]` (quests/quest_squire/scripts/squire_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%squire = ^squire_not_started [0]`**

- I can start this quest by talking to the Squire in the courtyard of the White Knights' Castle.
- I need a mining level of 10
- I have a mining level of 10
- I would have an advantage if I had a combat level of 20.
- I told the Squire I would help him to replace the sword he had lost. It could only be made by an Imcando dwarf.

**`%squire = ^squire_started [1]`**

- D
- The Squire suggests I speak to Reldo in the Varrock Palace
- Library for information about the Imcando Dwarves.

**`%squire = ^squire_spoken_reldo [2]`**

- Reldo couldn't give me much information about the Imcando except a few live on the southern peninsula of Asgarnia, they dislike strangers, and LOVE redberry pies.
- I found an Imcando dwarf named Thurgo thanks to information provided by Reldo. He wasn't very talkative until I gave him a Redberry pie, which he gobbled up.

**`%squire = ^squire_given_pie [3]`**

- He will help me now I have gained his trust through pie.

**`%squire = ^squire_spoken_thurgo [4]`**

- Thurgo needs a picture of the sword before he can help.
- I should probably ask the Squire about obtaining one.

**`%squire = ^squire_looking_portrait [5]`**

- Turgo needed a picture of the sword to replace.
- The Squire told me about a portrait of Sir Vyvin's father which has a picture of the sword in Sir Vyvin's room.
- Turgo needed a picture of the sword before he could start work on a replacement. I took him a portrait of it.

**`%squire = ^squire_looking_blurite [6]`**

- Thurgo has now smithed me a replica of Sir Vyvin's sword.
- I should return it to the Squire for my reward.
- According to Thurgo to make a replica sword he will need two
- Iron Bars and some Blurite Ore. Blurite Ore can only be found deep in the caves below Thurgo's house. I should prepare myself to fend off Ice giants.
- After bringing Thurgo two iron bars and some blurite ore he made me a fine replica of Sir Vyvin's sword, which I returned to the Squire for a reward.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^squire_not_started` | 0 |
| `^squire_started` | 1 |
| `^squire_spoken_reldo` | 2 |
| `^squire_given_pie` | 3 |
| `^squire_spoken_thurgo` | 4 |
| `^squire_looking_portrait` | 5 |
| `^squire_looking_blurite` | 6 |

</details>

## Items the quest checks for or takes

- Blurite ore (`blurite_ore`): taken, up to 1 at once
- Blurite sword (`faladian_sword`): taken, up to 1 at once
- Iron bar (`iron_bar`): taken, up to 2 at once
- Portrait (`knights_portrait`): taken, up to 1 at once
- Redberry pie (`redberry_pie`): taken, up to 1 at once

## Rewards (quest-complete block)

- 12725 smithing xp

