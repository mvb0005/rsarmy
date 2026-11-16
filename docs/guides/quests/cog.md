# Clock Tower

> Generated from `quests/quest_cog` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `~get_cog_progress` (complete = `^quest_cog_complete` = 8) |
| quest points | 1 |
| journal title | Clock Tower |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`~get_cog_progress = ^quest_cog_not_started [0]`**

- I can start this quest by talking to Brother Kojo at the
- Clock Tower which is located South of Ardougne

**`~get_cog_progress = ^quest_cog_tasked_with_placing_cogs [1], ^quest_cog_three_remaining_cogs [2], ^quest_cog_two_remaining_cogs [3], ^quest_cog_one_remaining_cog [4]`**

- I spoke to Brother Kojo at the Clock Tower South of
- Argougne and agreed to help him repair the clock.
- To repair the clock I need to find the four coloured cogs and place them on the four correctly coloured spindles.
- I haven't placed the Blue Cog on its spindle yet
- I have successfully placed the Blue Cog on its spindle
- I haven't placed the Black Cog on its spindle yet
- I have successfully placed the Black Cog on its spindle
- I haven't placed the White Cog on its spindle yet
- I have successfully placed the White Cog on its spindle
- I haven't placed the Red Cog on its spindle yet
- I have successfully placed the Red Cog on its spindle

**`~get_cog_progress = ^quest_cog_no_remaining_cogs [5]`**

- I have placed all four cogs successfully on the spindles.
- I should speak to Brother Kojo and claim my reward

**`~get_cog_progress = ^quest_cog_complete [8]`**

- Brother Kojo was grateful for all my help and rewarded me.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^quest_cog_not_started` | 0 |
| `^quest_cog_tasked_with_placing_cogs` | 1 |
| `^quest_cog_three_remaining_cogs` | 2 |
| `^quest_cog_two_remaining_cogs` | 3 |
| `^quest_cog_one_remaining_cog` | 4 |
| `^quest_cog_no_remaining_cogs` | 5 |
| `^quest_cog_rat_door_bit` | 4 |
| `^quest_cog_cooled` | 0 |
| `^quest_cog_blue` | 1 |
| `^quest_cog_black` | 2 |
| `^quest_cog_white` | 3 |
| `^quest_cog_red` | 4 |

</details>

## Objects you interact with

| loc | name | where |
|---|---|---|
| `ctratgatec` | Gate | Zoo (underground) (2579,9656) ×1 |
| `ctlevera` | Lever | Zoo (underground) (2591,9661) ×1 |
| `ctlevera2` | Lever | script-spawned or not placed |
| `ctleverb` | Lever | Zoo (underground) (2593,9661) ×1 |
| `ctleverb2` | Lever | script-spawned or not placed |
| `ctfoodtrough` | Food trough | Zoo (underground) (2586,9654) ×1 |
| `brokeclockpole_black` | Clock spindle | 49 tiles from Battlefield (underground) (2570,9642) ×1 |
| `brokeclockpole_red` | Clock spindle | 47 tiles from Battlefield (2568,3243) ×1 |
| `brokeclockpole_white` | Clock spindle | 45 tiles from Battlefield (floor 2) (2567,3241) ×1 |
| `brokeclockpole_blue` | Clock spindle | 47 tiles from Battlefield (floor 1) (2569,3240) ×1 |

## Items the quest checks for or takes

- Cog (`blackcog`): taken, up to 1 at once
- Cog (`bluecog`): taken, up to 1 at once
- Bucket of water (`bucket_water`): taken, up to 1 at once
- Rat poison (`rat_poison`): taken, up to 1 at once
- Cog (`redcog`): taken, up to 1 at once
- Cog (`whitecog`): taken, up to 1 at once

## Rewards (quest-complete block)

- 500 × Coins

