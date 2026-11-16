# Holy Grail

> Generated from `quests/quest_grail` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%grail` (complete = `^grail_complete` = 10) |
| quest points | 2 |
| journal title | Holy Grail |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%grail = ^grail_not_started [0]`**

- I can start this quest by speaking to King Arthur at
- Camelot Castle, just North West of Catherby
- To complete this quest I must be able to defeat a Level
- 120 Black Knight Titan.

**`%grail = ^grail_started [2]`**

- King Arthur has sent me questing for the Holy Grail of legend. I should start my quest by speaking to Merlin in his study next to the Camelot library for directions to it.

**`%grail > ^grail_started [2]`**

- I started my Quest for the Holy Grail in Camelot Castle.
- King Arthur sent me to Merlin for advice on locating it.
- Merlin suggested two things to help find the Grail:
- Speak to Galahad who lives West of McGrubor's Wood.
- Talk to someone on a 'Holy Island' he can't remember.
- According to a Crone on Entrana I need to go to where the
- 'Six Heads' face and blow a magic whistle there.
- To get the Magic Whistle I need to carry something from the Realm of the Fisher King to a Haunted House...
- I spoke to Galahad in his shack West of McGrubor's Wood.
- Galahad gave me a napkin from the Realm of the Fisher
- King.
- I used the napkin to find a holy whistle that could teleport me to the Realm of the Fisher King.
- I blew the Whistle at the correct location and was teleported to the Realm of the Fisher King. The path to the Fisher King's castle was blocked by a mighty warrior called the Black Knight Titan who seemed invincible!
- I need to find a weapon that can defeat him somehow.
- I defeated the Black Knight Titan with Excalibur's power.Once past the Titan I entered the Grail Castle.
- The Fisher King couldn't give me the Grail, but legends say that the person who restores the land could claim the
- Grail.
- The Fisher King is very sick. He has asked me to find his son Sir Percival, a Knight of the Round Table.
- King Arthur gave me a magic golden feather to help locate
- Sir Percival - I should use it to find him!
- I honoured the Fisher King's request to find his son, and used a Magic Golden Feather to track him down. When he heard of his father's illness he rushed back to the Grail
- Castle using a Magic Whistle that I gave him.
- Now I have the Grail with me. I should take it to Arthur.
- I should follow him to the Castle to get the Holy Grail.

**`%grail >= ^grail_complete [10]`**

- I returned to the Grail Castle to find that the land had been renewed with Percival as the new King there. Out of gratitude he allowed me to take the Grail, which I took to
- King Arthur to prove my prowess as a Knight.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^grail_not_started` | 0 |
| `^grail_started` | 2 |
| `^grail_spoken_merlin` | 3 |
| `^grail_spoken_crone` | 4 |
| `^grail_failed_defeat_titan` | 7 |
| `^grail_finding_percival` | 8 |
| `^grail_given_whistle` | 9 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `sir_percival` | Sir Percival | hide | not placed in maps (script-spawned) |
| `black_knight_titan` | Black Knight Titan | 120 | 801 tiles from Agility Training Area (2791,4722) ×1 |
| `fisher_king` | The Fisher King | hide | 776 tiles from Agility Training Area (floor 1) (2762,4688) ×1 |
| `unhappy_peasant` | Peasant | hide | 808 tiles from Agility Training Area (2765,4722) ×1; 801 tiles from Agility Training Area (2776,4718) ×1; 786 tiles from Agility Training Area (2777,4703) ×1; 800 tiles from Agility Training Area (2788,4721) ×1; +1 more places |
| `happy_peasant` | Peasant | hide | 855 tiles from Agility Training Area (2637,4722) ×1; 846 tiles from Agility Training Area (2648,4718) ×1; 832 tiles from Agility Training Area (2649,4703) ×1; 844 tiles from Agility Training Area (2660,4721) ×1; +1 more places |
| `grail_maiden` | Grail Maiden | hide | 817 tiles from Agility Training Area (2631,4677) ×2; 826 tiles from Agility Training Area (2631,4687) ×2; 821 tiles from Agility Training Area (2632,4682) ×2; 777 tiles from Agility Training Area (2760,4688) ×1; +3 more places |
| `grail_fisherman` | Fisherman | hide | 782 tiles from Agility Training Area (2802,4706) ×1 |
| `grail_crone` | Crone | hide | not placed in maps (script-spawned) |
| `king_percival` | King Percival | hide | 826 tiles from Agility Training Area (floor 1) (2634,4688) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `merlinworkshop` | Door | Camelot Castle (floor 1) (2764,3503) ×1 |
| `percy_sacks` | Sacks | Goblin Village (2960,3507) ×1 |
| `whistledoor` | Door | Draynor Manor (floor 2) (3106,3361) ×1 |

## Items the quest checks for or takes

- Holy grail (`holy_grail`): taken, up to 1 at once
- Holy table napkin (`holy_table_napkin`): checked
- Magic gold feather (`magic_golden_feather`): checked
- Magic whistle (`magic_whistle`): taken, up to 1 at once

## Rewards (quest-complete block)

- 11000 prayer xp
- 15300 defence xp

