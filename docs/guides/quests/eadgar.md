# Eadgar's Ruse

> Generated from `quests/quest_eadgar` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%eadgar_quest` (complete = `^eadgar_complete` = 110) |
| quest points | 1 |
| journal title | Eadgar's Ruse |

## Requirements found in code

- none (no skill checks or other-quest varps referenced)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`$quest_progress < ^eadgar_started [10]`**

- I can start this quest by speaking to Sanfew after completing the Druidic Ritual quest in Taverley. To complete this quest I need Level 31 Herblore. I also need to have rescued Mad Eadgar from the Troll Stronghold

**`otherwise`**

- Sanfew asked me to find him some Goutweed.

**`$quest_progress = ^eadgar_started [10]`**

- I need to find out where to get Goutweed - Mad Eadgar may be able to help.

**`$quest_progress = ^eadgar_spoken_eadgar_first [15]`**

- I need to find out where to get Goutweed - I should ask the
- Troll Cook.

**`$quest_progress >= ^eadgar_spoken_burntmeat_first [20]`**

- The Troll Cook will tell me how to find goutweed if I bring him a tasty human.
- I need to get a tasty human for the Troll Cook. Mad Eadgar may be able to help.

**`$quest_progress >= ^eadgar_needs_parrot [30]`**

- Mad Eadgar has a plan.
- I need to bring Eadgar a parrot from the Zoo

**`$quest_progress >= ^eadgar_explained_plan [50]`**

- I got the parrot Eadgar wanted.
- I need to hide the parrot somewhere it can hear what Trolls expect humans to sound like.

**`$quest_progress >= ^eadgar_hid_parrot [60]`**

- I hid the parrot under the rack in the Troll prison.
- I should go and find out the rest of Mad Eadgar's plan.

**`$quest_progress = ^eadgar_needs_items [70]`**

- Eadgar wants to make a fake human to give the Troll Cook.
- I still need to bring him:
- Logs
- <tostring($chickens_needed)> raw chickens
- <tostring($chickens_needed)> raw chicken
- <tostring($grain_needed)> sheaves of grains
- <tostring($grain_needed)> sheaf of grain
- Some Dirty Clothes

**`$quest_progress >= ^eadgar_needs_potion [80]`**

- Eadgar wants to make a fake human to give the troll cook. I gave Eadgar everything he needed.
- I made the Troll potion. I should go give it to Mad Eadgar
- I need to make a troll truth potion by putting dried, ground troll thistle in a potion of ranarr weed

**`$quest_progress >= ^eadgar_needs_parrot_back [85]`**

- I made the Troll potion and gave it to Mad Eadgar.
- I need to fetch the parrot back from the prison rack

**`$quest_progress >= ^eadgar_got_parrot_back [86]`**

- I fetched the parrot back from the Troll prison rack
- .
- I should go tell Eadgar.

**`$quest_progress >= ^eadgar_got_fake_man [87]`**

- and gave it to Eadgar.
- I got Eadgar's fake man
- I should give the fake man to the Troll cook

**`$quest_progress >= ^eadgar_got_burnt_meat [90]`**

- and gave it to the Troll Cook.
- The Troll Cook told me the key to the storeroom is in a fake bottom in the kitchen drawers.
- I should get the key to the storeroom and unlock it.

**`$quest_progress >= ^eadgar_unlocked_storeroom [100]`**

- I've unlocked the storeroom!
- I should sneak in and get some goutweed
- I snuck into the storeroom and got some goutweed.
- I should bring this to Sanfew and collect my reward.

**`$quest_progress = ^eadgar_complete [110]`**

- I snuck into the storeroom and got some goutweed. I gave it to Sanfew and he taught me the Trollheim Teleport spell.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^eadgar_given_logs` | 1 |
| `^eadgar_given_clothes` | 2 |
| `^eadgar_started` | 10 |
| `^eadgar_spoken_eadgar_first` | 15 |
| `^eadgar_spoken_burntmeat_first` | 20 |
| `^eadgar_spoken_burntmeat_second` | 25 |
| `^eadgar_needs_parrot` | 30 |
| `^eadgar_explained_plan` | 50 |
| `^eadgar_hid_parrot` | 60 |
| `^eadgar_needs_items` | 70 |
| `^eadgar_needs_potion` | 80 |
| `^eadgar_needs_parrot_back` | 85 |
| `^eadgar_got_parrot_back` | 86 |
| `^eadgar_got_fake_man` | 87 |
| `^eadgar_got_burnt_meat` | 90 |
| `^eadgar_unlocked_storeroom` | 100 |
| `^eadgar_pete_dialog_1` | 0 |
| `^eadgar_pete_dialog_2` | 11 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `eadgar_druid_washing` | Tegid | hide | 43 tiles from Taverley (2913,3417) ×1 |
| `eadgar_troll_chief_cook` | Burntmeat | hide | Troll Stronghold (underground) (floor 1) (2844,10057) ×1 |
| `eadgar_troll_thistle` | Thistle | hide | Trollheim (2891,3676) ×1 |
| `eadgar_zoo_keeper_aviary` | Parroty Pete | hide | Zoo (2611,3285) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `eadgar_aviary_wall_hatch` | Aviary Hatch | Zoo (2611,3287) ×1 |
| `eadgar_rack` | Rack | Troll Stronghold (underground) (2828,10096) ×1 |
| `eadgar_kitchen_drawers` | Kitchen Drawers | Troll Stronghold (underground) (floor 1) (2852,10049) ×2 |
| `eadgar_kitchen_drawers_open` | Kitchen Drawers | script-spawned or not placed |
| `eadgar_storeroomdoor` | Storeroom Door | Trollheim (underground) (2869,10085) ×1 |
| `eadgar_crate_goutweed` | Goutweed Crate | Troll Stronghold (underground) (2856,10074) ×2 |

## Items the quest checks for or takes

- Achey tree logs (`achey_tree_logs`): checked
- Alco-chunks (`eadgar_alco_chunks`): taken, up to 1 at once
- Dirty robe (`eadgar_dirty_druid_robe`): taken, up to 1 at once
- Drunk parrot (`eadgar_drunk_parrot`): taken, up to 1 at once
- Fake man (`eadgar_fake_man`): taken, up to 1 at once
- Goutweed (`eadgar_goutweed_herb`): checked
- Troll potion (`eadgar_ground_troll_thistle_potion`): taken, up to 1 at once
- Storeroom key (`eadgar_troll_storeroom_key`): taken, up to 1 at once
- Grain (`grain`): checked
- Logs (`logs`): checked
- Magic logs (`magic_logs`): checked
- Maple logs (`maple_logs`): checked
- Oak logs (`oak_logs`): checked
- Pineapple chunks (`pineapple_chunks`): taken, up to 1 at once
- Raw chicken (`raw_chicken`): checked
- Willow logs (`willow_logs`): checked
- Yew logs (`yew_logs`): checked

## Rewards (quest-complete block)

- 11000 herblore xp

