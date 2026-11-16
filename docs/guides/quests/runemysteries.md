# Rune Mysteries Quest

> Generated from `quests/quest_runemysteries` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%runemysteries` (complete = `^runemysteries_complete` = 6) |
| quest points | 1 |
| journal title | Rune Mysteries |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%runemysteries = ^runemysteries_not_started [0]`**

- I can start this quest by speaking to Duke Horacio of Lumbridge, upstairs in Lumbridge Castle

**`%runemysteries = ^runemysteries_started [1]`**

- I spoke to Duke Horacio and he showed me a strange talisman that had been found by one of his subjects.
- I agreed to take it to the Wizards' Tower, South West of
- Lumbridge for further examination by the wizards.
- I need to find the Head Wizard and give him the Talisman

**`%runemysteries = ^runemysteries_given_talisman [2]`**

- I gave the Talisman to the Head Wizard of the Tower and agreed to help him with his research into rune stones.
- I should talk to the Head Wizard again

**`%runemysteries = ^runemysteries_received_package [3]`**

- I should take this Research Package to Aubury in Varrock

**`%runemysteries = ^runemysteries_given_package [4]`**

- I took the research package to Varrock and delivered it.
- I should speak to Aubury again when he has finished examining the research package I have delivered him.

**`%runemysteries = ^runemysteries_received_notes [5]`**

- Aubury was interested in the research package and gave me his own research notes to deliver to Sedridor.
- I should take the notes to Sedridor and see what he says

**`otherwise`**

- I delivered the notes to Sedridor. As a thank you for my help, he granted me permission to use the Rune
- Essence Mine whenever I please.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^runemysteries_not_started` | 0 |
| `^runemysteries_started` | 1 |
| `^runemysteries_given_talisman` | 2 |
| `^runemysteries_received_package` | 3 |
| `^runemysteries_given_package` | 4 |
| `^runemysteries_received_notes` | 5 |

</details>

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

