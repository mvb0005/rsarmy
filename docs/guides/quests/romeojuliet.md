# Romeo & Juliet

> Generated from `quests/quest_romeojuliet` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%rjquest` (complete = `^romeojuliet_complete` = 100) |
| quest points | 5 |
| journal title | Romeo & Juliet |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%rjquest = ^romeojuliet_not_started [0]`**

- I can start this quest by talking to Romeo in Varrock Square.

**`%rjquest = ^romeojuliet_spoken_romeo [10]`**

- I have agreed to find Juliet for Romeo and tell her how he feels. For some reason he can't just do this himself.
- I should go and speak to Juliet. I can find her west of Varrock.

**`%rjquest = ^romeojuliet_spoken_juliet [20]`**

- I found Juliet on the Western edge of Varrock, and told her about Romeo. She gave me a message to take back.
- I should take the message from Juliet to Romeo.

**`%rjquest = ^romeojuliet_passed_message [30]`**

- I delivered the message to Romeo, and he was sad to hear that Juliet's father opposed their marriage. However, he said that Father Lawrence might be able to overcome this.
- I should find Father Lawrence and see how we can help

**`%rjquest = ^romeojuliet_spoken_father [40]`**

- I found Father Lawrence and he suggested the use of a potion to fool Juliet's father that she is dead so that
- Romeo and Juliet can be together in peace.
- I need to find the Apothecary to make a cadava potion.

**`%rjquest = ^romeojuliet_spoken_apothecary [50]`**

- I went to the Apothecary regarding making this cadava potion, and he told me to bring him some cadava berries.
- I should take this cadava potion to Juliet.
- I should take these cadava berries to the Apothecary.
- I will have to find some cadava berries.

**`%rjquest = ^romeojuliet_juliet_crypt [60]`**

- After the Apothecary made me the potion, I delivered it to
- Juliet. She asked me to tell Romeo the plan.
- I have to find Romeo and tell him what's happened.

**`otherwise`**

- I told Romeo what was going to happen, but I'm not exactly sure he understood what was happening. Ah well, I was rewarded for all of my help regardless.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^romeojuliet_not_started` | 0 |
| `^romeojuliet_spoken_romeo` | 10 |
| `^romeojuliet_spoken_juliet` | 20 |
| `^romeojuliet_passed_message` | 30 |
| `^romeojuliet_spoken_father` | 40 |
| `^romeojuliet_spoken_apothecary` | 50 |
| `^romeojuliet_juliet_crypt` | 60 |

</details>

## Items the quest checks for or takes

- Cadava potion (`cadava`): checked
- Cadava berries (`cadavaberries`): checked

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

