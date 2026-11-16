# Sea Slug Quest

> Generated from `quests/quest_seaslug` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%seaslugquest` (complete = `^seaslug_complete` = 12) |
| quest points | 1 |
| journal title | Sea Slug |

## Requirements found in code

- `stat(firemaking) < 30` in `[opheld1,dry_sticks]` (quests/quest_seaslug/scripts/quest_seaslug.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%seaslugquest = ^seaslug_not_started [0]`**

- I can start this quest by speaking to Caroline who is East of Ardougne
- Requirements:
- You'll need level 30 Firemaking

**`%seaslugquest = ^seaslug_started [1]`**

- I have spoken to Caroline and agreed to help.
- I need to talk to Holgart He'll take me to the Fishing Platform.
- I need to get to the Fishing Platform and find out what's happened to Kent and Kennith.

**`%seaslugquest = ^seaslug_spoken_holgart [2]`**

- I've spoken to Holgart, but his boat is broken.
- He needs me to bring him some Swamp Paste.
- I can make Swamp Paste by mixing Swamp Tar with Flour and then heating the mixture on a Fire.
- I can find Swamp Tar in the Swamp South of Lumbridge.
- I need to take the Swamp Paste to Holgart He's near Caroline, they're East of Ardougne.

**`%seaslugquest = ^seaslug_boat_repaired [3]`**

- I gave Holgart the Swamp Paste and his boat is now ready to take me to the Fishing Platform.
- I need to find Kent and Kennith.

**`%seaslugquest = ^seaslug_spoken_kennith [4], ^seaslug_sailed_kent [5]`**

- I've found Kennith, he's hiding behind some boxes.
- I need to find Kent.

**`%seaslugquest = ^seaslug_spoken_kent [6]`**

- I've found Kent on a small island.
- Kent has asked me to help Kennith escape.
- After speaking to Bailey, I found out that Sea Slugs are afraid of heat.
- I should find a way of lighting this damp torch.

**`%seaslugquest = ^seaslug_lit_torch [7]`**

- Kennith won't go near the Sea Slugs.
- I need to find another way to get him out.

**`%seaslugquest = ^seaslug_kennith_need_escape [8], ^seaslug_panel_opened [9]`**

- I've created an opening to let Kenneth escape.

**`%seaslugquest = ^seaslug_need_kennith_path [10]`**

- Kennith can't get downstairs without some help.

**`%seaslugquest = ^seaslug_saved_kennith [11]`**

- I've used the Crane to lower Kennith into the boat.
- I need to take the boat back to shore and talk to Caroline.

**`%seaslugquest = ^seaslug_complete [12]`**

- I've spoken to Caroline and she thanked me for rescuing her family from the Sea Slugs.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^seaslug_not_started` | 0 |
| `^seaslug_started` | 1 |
| `^seaslug_spoken_holgart` | 2 |
| `^seaslug_boat_repaired` | 3 |
| `^seaslug_spoken_kennith` | 4 |
| `^seaslug_sailed_kent` | 5 |
| `^seaslug_spoken_kent` | 6 |
| `^seaslug_lit_torch` | 7 |
| `^seaslug_kennith_need_escape` | 8 |
| `^seaslug_panel_opened` | 9 |
| `^seaslug_need_kennith_path` | 10 |
| `^seaslug_saved_kennith` | 11 |
| `^seaslug_island_coord` | 0_43_51_48_56 |
| `^seaslug_shore_coord` | 0_42_51_34_41 |
| `^seaslug_platform_coord` | 0_43_51_30_9 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `seaslug` | Sea slug | hide | Fishing Platform (2761,3284) ×23; Fishing Platform (floor 1) (2766,3282) ×10 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `slugladder` | Ladder | Fishing Platform (floor 1) (2784,3286) ×1 |
| `loosepanel` | Loose panel | Fishing Platform (floor 2) (2765,3288) ×1 |
| `fishingcrane` | Crane | Fishing Platform (floor 2) (2768,3286) ×1 |
| `kennithwall` | Crates | Fishing Platform (floor 2) (2763,3287) ×2 |

## Items the quest checks for or takes

- Damp sticks (`damp_sticks`): taken, up to 1 at once
- Pot of flour (`pot_flour`): taken, up to 1 at once
- Swamp tar (`swamp_tar`): taken, up to 1 at once
- Swamp paste (`swamppaste`): checked
- Torch (`torch_lit`): checked
- Torch (`torch_unlit`): taken, up to 1 at once

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

