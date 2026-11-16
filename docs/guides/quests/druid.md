# Druidic Ritual

> Generated from `quests/quest_druid` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%druidquest` (complete = `^druid_complete` = 4) |
| quest points | 4 |
| journal title | Druidic Ritual |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%druidquest = ^druid_not_started [0]`**

- I can start this quest by speaking to Kaqemeex who is at the Druids Circle just North of Taverley

**`%druidquest = ^druid_started [1]`**

- I told Kaqemeex I would help them prepare their ceremony.
- I should speak to Sanfew in the village to the South

**`%druidquest = ^druid_spoken_sanfew [2]`**

- Sanfew told me for the ritual they would need me to place raw bear meat, raw chicken, raw rat meat and raw beef in the Cauldron of Thunder in the dungeon South of Taverley

**`%druidquest = ^druid_given_ingredients [3]`**

- The ceremony required various meats being placed in the
- Cauldron of Thunder. I did this and gave them to Sanfew.
- I should speak to Kaqemeex again and claim my reward

**`otherwise`**

- Kaqemeex then taught me the basics of the skill Herblore.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^druid_not_started` | 0 |
| `^druid_started` | 1 |
| `^druid_spoken_sanfew` | 2 |
| `^druid_given_ingredients` | 3 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `cauldron_of_thunder` | Cauldron of Thunder | Taverley (underground) (2893,9831) ×1 |

## Items the quest checks for or takes

- Raw bear meat (`raw_bear_meat`): taken, up to 1 at once
- Raw beef (`raw_beef`): taken, up to 1 at once
- Raw chicken (`raw_chicken`): taken, up to 1 at once
- Raw rat meat (`raw_rat_meat`): taken, up to 1 at once

## Rewards (quest-complete block)

- 250 herblore xp

