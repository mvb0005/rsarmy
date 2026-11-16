# Scorpion Catcher

> Generated from `quests/quest_scorpcatcher` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%scorpcatcher` (complete = `^scorpcatcher_complete` = 6) |
| quest points | 1 |
| journal title | Scorpion Catcher |

## Requirements found in code

- `stat(prayer) >= 31` in `[if_button,questlist:scorpcatcher]` (quests/quest_scorpcatcher/scripts/scorpcatcher_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%scorpcatcher = ^scorpcatcher_not_started [0]`**

- I can start this quest by speaking to Thormac who is in the Sorcerer's Tower south-west of Catherby.
- Requirements:
- Level 31 Prayer
- I've spoken to Thormac in the Sorcerer's Tower south-west of Catherby. He's lost his pet Kharid Scorpions and needs my help to find them.

**`%scorpcatcher = ^scorpcatcher_started [1]`**

- I need to go to the Seers' Village and talk to the Seers about the lost Kharid Scorpions.

**`%scorpcatcher > ^scorpcatcher_started [1]`**

- I've spoken to a Seer and been given the location of one of the Kharid Scorpions.

**`%scorpcatcher >= ^scorpcatcher_first_hint [2]`**

- The first Kharid Scorpion is in a secret room near some nasty spiders with two coffins nearby.
- I'll need to talk to a Seer again now I've caught the first Kharid Scorpion.
- I'll need to talk to a Seer again once I've caught the first Kharid Scorpion.

**`%scorpcatcher >= ^scorpcatcher_second_hint [3]`**

- The second Kharid Scorpion has been in a village of uncivilised-looking warriors in the east. It's been picked up by some sort of merchant.
- The third Kharid Scorpion is in some sort of upstairs room with brown clothing on a table.
- I need to take the Kharid Scorpions to Thormac.

**`%scorpcatcher = ^scorpcatcher_complete [6]`**

- I've spoken to Thormac and he thanked me for finding his pet Kharid Scorpions.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^scorpcatcher_not_started` | 0 |
| `^scorpcatcher_started` | 1 |
| `^scorpcatcher_first_hint` | 2 |
| `^scorpcatcher_second_hint` | 3 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `questscorpiona` | Kharid Scorpion | hide | Entrana (underground) (2877,9796) ×1 |
| `questscorpionb` | Kharid Scorpion | hide | Barbarian Outpost (2552,3570) ×1 |
| `questscorpionc` | Kharid Scorpion | hide | Monastery (floor 1) (3058,3488) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `scorpionwall` | Old wall | Entrana (underground) (2875,9799) ×1 |

## Items the quest checks for or takes

- last_useitem (`last_useitem`): taken, up to 1 at once
- Scorpion cage (`scorpioncagea`): checked
- Scorpion cage (`scorpioncageab`): checked
- Scorpion cage (`scorpioncageac`): checked
- Scorpion cage (`scorpioncageb`): checked
- Scorpion cage (`scorpioncagebc`): checked
- Scorpion cage (`scorpioncagec`): checked
- Scorpion cage (`scorpioncagefull`): taken, up to 1 at once

## Rewards (quest-complete block)

- 6625 strength xp

