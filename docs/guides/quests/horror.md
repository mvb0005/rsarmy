# Horror from the Deep

> Generated from `quests/quest_horror` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%horrorquest` (complete = `^horror_complete` = 10) |
| quest points | 2 |
| journal title | Horror from the Deep |

## Requirements found in code

- `stat(prayer) < 50` in `[label,bless_stringsnake]` (quests/quest_horror/scripts/horror_godbook.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%horrorquest = ^horror_not_started [0]`**

- I can start this quest by speaking to Larrissa at the Lighthouse to the North of the Barbarian Outpost.
- To complete this quest I need:
- Level 35 agility
- Level 13 or higher magic will be an advantage
- I must also be able to defeat strong level 100 enemies

**`%horrorquest = ^horror_complete [10]`**

- I travelled to an isolated lighthouse north of the Barbarian outpost, to find a Fremennik girl called Larrissa locked outside, and worried about her boyfriend Jossik.
- I recovered a spare key from Larrissa's cousin Gunnjorn and repaired the bridge to Rellekka with some planks.
- After I entered the lighthouse, and repaired the lighting mechanism, I discovered a strange wall that blocked the entrance to an underground cavern, where Jossik was.
- After I killed some strange sea monsters, I managed to get Jossik out of the cavern and back to the lighthouse.
- I found a strange casket on the dead body of the sea monster, which Jossik said he could tell me about.
- QUEST COMPLETE!

**`%horrorquest > ^horror_started [1]`**

- I repaired the bridge leading to Rellekka and got a key from Gunnjorn so I could enter the lighthouse.

**`%horrorquest = ^horror_started [1]`**

- Larrissa is very worried about her boyfriend Jossik.
- I need to repair the bridge leading to Rellekka.
- I also need to use the key I got from Gunnjorn to enter the lighthouse.
- I also need to get the lighthouse key from her cousin
- Gunnjorn.

**`%horrorquest > ^horror_fixing_lighthouse [3]`**

- I managed to repair the lighthouse light with some molten glass, some swamp tar and a tinderbox.

**`%horrorquest = ^horror_entered_lighthouse [2] \| %horrorquest = ^horror_fixing_lighthouse [3]`**

- I have fixed the lighthouse lens.
- I have re-tarred the lighthouse torch.
- I have relit the lighthouse torch.
- Now I need to find some way of fixing the lighthouse lamp.

**`%horrorquest > ^horror_repaired_lighthouse [4]`**

- I found Jossik in an underground cavern, behind a strange wall where he had been attacked by some sea creatures.

**`%horrorquest = ^horror_repaired_lighthouse [4]`**

- I must search this place and find out what has happened to Larrissa's boyfriend Jossik!

**`%horrorquest = ^horror_defeated_dagjr [5]`**

- I must defeat these sea monsters to save him!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^horror_not_started` | 0 |
| `^horror_started` | 1 |
| `^horror_entered_lighthouse` | 2 |
| `^horror_fixing_lighthouse` | 3 |
| `^horror_repaired_lighthouse` | 4 |
| `^horror_defeated_dagjr` | 5 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `horror_lighthousekeeeper_injured` | Jossik | hide | 838 tiles from Agility Training Area (2518,4633) ×1 |
| `horror_lighthousekeeeper_well` | Jossik | hide | Lighthouse (floor 1) (2509,3639) ×1 |
| `horror_girlfriend_prequest` | Larrissa | hide | Lighthouse (2508,3635) ×1 |
| `horror_girlfriend_postquest` | Larrissa | hide | 857 tiles from Agility Training Area (2445,4599) ×1 |
| `horror_dagannoth_jr4` | Dagannoth | 100 | not placed in maps (script-spawned) |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `horror_lighthouse_doorway` | Doorway | 854 tiles from Agility Training Area (2445,4596) ×1; Lighthouse (2509,3636) ×1 |
| `horror_broken_bridge_left_spot` | Broken bridge | 64 tiles from Barbarian Outpost (floor 1) (2596,3608) ×1 |
| `horror_broken_bridge_right_spot` | Broken bridge | 65 tiles from Barbarian Outpost (floor 1) (2598,3608) ×1 |
| `horror_ladder_top` | Iron ladder | 860 tiles from Agility Training Area (2445,4604) ×1; Lighthouse (2509,3644) ×1 |
| `horror_ladder_down` | Iron ladder | 861 tiles from Agility Training Area (2444,4604) ×1; Lighthouse (2508,3644) ×1 |
| `horror_lighthouse_spiralstairs_base` | Staircase | 859 tiles from Agility Training Area (2442,4600) ×1; Lighthouse (2506,3640) ×1 |
| `horror_lighthouse_spiralstairs_middle` | Staircase | 859 tiles from Agility Training Area (floor 1) (2442,4600) ×1; Lighthouse (floor 1) (2506,3640) ×1 |
| `horror_lighthouse_spiralstairs_top` | Staircase | 860 tiles from Agility Training Area (floor 2) (2442,4601) ×1; Lighthouse (floor 2) (2506,3641) ×1 |
| `horror_bookcase` | Bookcase | 861 tiles from Agility Training Area (floor 1) (2444,4604) ×1; Lighthouse (floor 1) (2508,3644) ×1 |
| `horror_lighthouse_cog_broken` | Lighting mechanism | 858 tiles from Agility Training Area (floor 2) (2443,4599) ×1 |
| `horror_ladder_base` | Iron ladder | 826 tiles from Agility Training Area (floor 1) (2519,4618) ×1; Lighthouse (underground) (floor 1) (2519,9994) ×1 |
| `horror_far_left_door` | Strange wall | 836 tiles from Agility Training Area (floor 1) (2513,4627) ×1; Lighthouse (underground) (floor 1) (2513,10003) ×1 |
| `horror_far_right_door` | Strange wall | 835 tiles from Agility Training Area (floor 1) (2516,4627) ×1; Lighthouse (underground) (floor 1) (2516,10003) ×1 |
| `horror_mid_left_door` | Strange wall | 836 tiles from Agility Training Area (floor 1) (2514,4627) ×1; Lighthouse (underground) (floor 1) (2514,10003) ×1 |
| `horror_mid_right_door` | Strange wall | 835 tiles from Agility Training Area (floor 1) (2515,4627) ×1; Lighthouse (underground) (floor 1) (2515,10003) ×1 |
| `horror_ladder_top2` | Iron ladder | 838 tiles from Agility Training Area (floor 1) (2515,4630) ×1; Lighthouse (underground) (floor 1) (2515,10006) ×1 |
| `horror_ladder_base2` | Iron ladder | 838 tiles from Agility Training Area (2515,4631) ×1; Lighthouse (underground) (2515,10007) ×1 |
| `horror_jumping_spot1` | Basalt rock | 815 tiles from Agility Training Area (floor 1) (2458,4555) ×1; Lighthouse (floor 1) (2522,3595) ×1 |
| `horror_jumping_spot2` | Basalt rock | 817 tiles from Agility Training Area (floor 1) (2458,4557) ×1; Lighthouse (floor 1) (2522,3597) ×1 |
| `horror_jumping_spot3` | Basalt rock | 819 tiles from Agility Training Area (floor 1) (2458,4560) ×1; Lighthouse (floor 1) (2522,3600) ×1 |
| `horror_jumping_spot4` | Basalt rock | 820 tiles from Agility Training Area (floor 1) (2458,4562) ×1; Lighthouse (floor 1) (2522,3602) ×1 |
| `horror_jumping_spot5` | Basalt rock | 830 tiles from Agility Training Area (floor 1) (2454,4571) ×1; Lighthouse (floor 1) (2518,3611) ×1 |
| `horror_jumping_spot6` | Basalt rock | 831 tiles from Agility Training Area (floor 1) (2452,4571) ×1; Lighthouse (floor 1) (2516,3611) ×1 |
| `horror_jumping_spot7` | Basalt rock | 834 tiles from Agility Training Area (floor 1) (2450,4573) ×1; Lighthouse (floor 1) (2514,3613) ×1 |
| `horror_jumping_spot8` | Basalt rock | 835 tiles from Agility Training Area (floor 1) (2450,4575) ×1; Lighthouse (floor 1) (2514,3615) ×1 |
| `horror_jumping_spot9` | Basalt rock | 837 tiles from Agility Training Area (floor 1) (2450,4577) ×1; Lighthouse (floor 1) (2514,3617) ×1 |
| `horror_jumping_spot10` | Basalt rock | 838 tiles from Agility Training Area (floor 1) (2450,4579) ×1; Lighthouse (floor 1) (2514,3619) ×1 |

## Items the quest checks for or takes

- Coins (`coins`): taken, up to 5000 at once
- Hammer (`hammer`): checked
- Torn page 1 (`holy_book_g_page1`): taken, up to 1 at once
- Torn page 2 (`holy_book_g_page2`): taken, up to 1 at once
- Torn page 3 (`holy_book_g_page3`): taken, up to 1 at once
- Torn page 4 (`holy_book_g_page4`): taken, up to 1 at once
- Torn page 1 (`holy_book_s_page1`): taken, up to 1 at once
- Torn page 2 (`holy_book_s_page2`): taken, up to 1 at once
- Torn page 3 (`holy_book_s_page3`): taken, up to 1 at once
- Torn page 4 (`holy_book_s_page4`): taken, up to 1 at once
- Torn page 1 (`holy_book_z_page1`): taken, up to 1 at once
- Torn page 2 (`holy_book_z_page2`): taken, up to 1 at once
- Torn page 3 (`holy_book_z_page3`): taken, up to 1 at once
- Torn page 4 (`holy_book_z_page4`): taken, up to 1 at once
- Rusty casket (`horror_casket`): taken, up to 1 at once
- Lighthouse key (`horror_key`): taken, up to 1 at once
- Molten glass (`molten_glass`): taken, up to 1 at once
- Nails (`nails`): taken, up to 4 at once
- Unpowered symbol (`stringsnake`): taken, up to 1 at once
- Unblessed symbol (`stringstar`): taken, up to 1 at once
- Swamp tar (`swamp_tar`): taken, up to 1 at once
- Damaged book (`unfinished_guthixbook`): taken, up to 1 at once
- Damaged book (`unfinished_saradominbook`): taken, up to 1 at once
- Damaged book (`unfinished_zamorakbook`): taken, up to 1 at once
- Plank (`woodplank`): taken, up to 1 at once

## Rewards (quest-complete block)

- 4662 magic xp
- 4662 strength xp
- 4662 ranged xp
- 1 × Rusty casket

## Other xp given during the quest

- 0.5 agility in `[label,horror_cross_bridge]`
- 0.5 agility in `[label,horror_cross_bridge]`
- 0.5 agility in `[label,jump_basalt]`
- 0.5 agility in `[label,jump_basalt]`
- 2 agility in `[label,jump_basalt]`

