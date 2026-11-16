# Imp Catcher

> Generated from `quests/quest_imp` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%imp` (complete = `^imp_complete` = 2) |
| quest points | 1 |
| journal title | Imp Catcher |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%imp = ^imp_not_started [0]`**

- I can start this quest by talking to Wizard Mizgog in the Wizards' Tower.

**`%imp = ^imp_started [1]`**

- I have spoken to Wizard Mizgog.
- I have collected all the missing beads and need to return them to Wizard Mizgog.
- I need to collect some items by killing Imps.
- 1 Black Bead.
- 1 Red Bead.
- 1 White Bead.
- 1 Yellow Bead.

**`otherwise`**

- I have collected all the beads.
- Wizard Mizgog thanked me for finding his beads and gave me an Amulet of Accuracy.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^imp_not_started` | 0 |
| `^imp_started` | 1 |

</details>

## Items the quest checks for or takes

- Black bead (`black_bead`): checked
- Red bead (`red_bead`): checked
- White bead (`white_bead`): checked
- Yellow bead (`yellow_bead`): checked

## Rewards (quest-complete block)

- 875 magic xp
- 1 × Amulet of accuracy

