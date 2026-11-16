# Fishing Contest

> Generated from `quests/quest_fishingcompo` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%fishingcompo` (complete = `^fishingcompo_complete` = 5) |
| quest points | 1 |
| journal title | Fishing Contest |

## Requirements found in code

- `stat(fishing) < 10` in `[if_button,questlist:fishingcompo]` (quests/quest_fishingcompo/scripts/fishingcompo_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%fishingcompo = ^fishingcompo_not_started [0]`**

- I can start this quest by speaking to the Dwarves at the tunnel entrances on either side of White Wolf Mountain.
- I must have level 10 fishing.

**`%fishingcompo = ^fishingcompo_started [1]`**

- The Dwarves will let me use the tunnel through White Wolf
- Mountain if I can win the Hemenster Fishing Competition.
- They gave me a Fishing Contest Pass to enter the contest. I need to bring them back the Hemenster Fishing Trophy

**`%fishingcompo = ^fishingcompo_in_comp [2]`**

- My fishing spot in the contest is next to the willow tree I need to catch the biggest fish to win!

**`%fishingcompo = ^fishingcompo_garlic_comp [3]`**

- My fishing spot in the contest is next to the pipes I need to catch the biggest fish to win!

**`%fishingcompo = ^fishingcompo_won_comp [4]`**

- I easily won the contest by catching some Giant Carp.
- I should take the Trophy back to the Dwarf at the side of White Wolf Mountain and claim my reward

**`%fishingcompo = ^fishingcompo_complete [5]`**

- The Dwarves wanted me to earn their friendship by winning the Hemenster Fishing Competition.
- I scared away a vampire with some garlic and easily won the contest by catching some Giant Carp.
- As a reward for getting the Fishing Competition Trophy the Dwarves will let me use their tunnel to travel quickly and safely under White Wolf Mountain anytime I wish.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^fishingcompo_not_started` | 0 |
| `^fishingcompo_started` | 1 |
| `^fishingcompo_in_comp` | 2 |
| `^fishingcompo_garlic_comp` | 3 |
| `^fishingcompo_won_comp` | 4 |
| `^hemenster_comp_not_entered` | 0 |
| `^hemenster_comp_paidfee` | 1 |
| `^hemenster_comp_fish_caught` | 2 |
| `^hemenster_comp_all_fish_caught` | 4 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `0_41_53_compofishspot` | Fishing spot | hide | Hemenster (2630,3435) ×1 |
| `0_41_53_sinisterfishspot` | Fishing spot | hide | Hemenster (2637,3444) ×1 |
| `0_41_53_bigdavefishspot` | Fishing spot | hide | Hemenster (2632,3425) ×1 |
| `0_41_53_joshuafishspot` | Fishing spot | hide | Fishing Guild (2627,3415) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `tunnelstairstop` | Stairs | White Wolf Mountain (2820,3484) ×1 |
| `tunnelstairstop2` | Stairs | Heros' Guild (2876,3480) ×1 |
| `tunnelstairs` | Stairs | White Wolf Mountain (underground) (2820,9883) ×1 |
| `tunnelstairs2` | Stairs | Heros' Guild (underground) (2876,9880) ×1 |
| `garlicpipe` | Wall Pipe | East Ardougne (underground) (2563,9678) ×5; Hemenster (2636,3446) ×3 |

## Items the quest checks for or takes

- Fishing pass (`fishing_competition_pass`): checked
- Fishing rod (`fishing_rod`): checked
- Garlic (`garlic`): taken, up to 1 at once
- Red vine worm (`red_vine_worm`): checked

## Rewards (quest-complete block)

- 2437 fishing xp

