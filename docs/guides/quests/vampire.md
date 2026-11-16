# Vampire Slayer

> Generated from `quests/quest_vampire` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%vampire` (complete = `^vampire_complete` = 3) |
| quest points | 3 |
| journal title | Vampire Slayer |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%vampire = ^quest_vampire_not_started [0]`**

- I can start this quest by speaking to Morgan who is in Draynor Village.
- Requirements:
- Must be able to kill a level 34 Vampire.

**`%vampire = ^quest_vampire_started [1]`**

- I spoke to Morgan in Draynor Village. He told me that the locals are being attacked by a terrifying Vampire!
- I need to speak to Dr Harlow who can normally be found in the Jolly Boar Inn North East of Varrock.

**`%vampire = ^quest_vampire_spoke_to_harlow [2]`**

- I have spoken to Dr Harlow. He seemed terribly drunk, and he kept asking me to buy him drinks.
- I should see what advice Dr Harlow can give me about killing Vampires.
- Dr Harlow gave me a stake to finish off the Vampire when
- I'm fighting it, and I have some garlic which should weaken the Vampire.
- I'll need a hammer to drive the stake deeply into the Vampire's chest. I can get a hammer from any general store.
- I'm fighting it.
- Dr Harlow said I should get some garlic to weaken the Vampire. He thought I might find some garlic somewhere in Morgan's house.
- I'll also need a hammer to drive the stake deeply into the Vampire's chest. I can get a hammer from any general store.
- I'm fighting it. I've got a hammer to drive the stake deep into the Vampire's chest, and I have some garlic which should weaken the Vampire.
- I'm fighting it. I've got a hammer to drive the stake deep into the Vampire's chest.
- When I'm ready, I should go to Draynor Manor, north of Draynor to kill the Vampire that's living in the basement.

**`otherwise`**

- I have killed the Vampire, Count Draynor. Draynor
- Village is now safe!
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^quest_vampire_not_started` | 0 |
| `^quest_vampire_started` | 1 |
| `^quest_vampire_spoke_to_harlow` | 2 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `loc_2614` | Coffin | 43 tiles from Draynor Manor (underground) (3077,9775) ×1 |
| `vampcoffinopen` | Coffin | script-spawned or not placed |

## Items the quest checks for or takes

- Garlic (`garlic`): checked
- Hammer (`hammer`): checked
- Stake (`stake`): taken, up to 1 at once

## Rewards (quest-complete block)

- 4825 attack xp

