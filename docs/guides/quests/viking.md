# The Fremennik Trials

> Generated from `quests/quest_viking` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%viking` (complete = `^viking_complete` = 10) |
| quest points | 3 |
| journal title | The Fremennik Trials |

## Requirements found in code

- `stat(woodcutting) < 40` in `[oploc1,viking_musical_tree]` (quests/quest_viking/scripts/viking_olaf.rs2)
- `stat(crafting) < 40` in `[label,craft_unstrung_lyre]` (quests/quest_viking/scripts/viking_olaf.rs2)
- `stat(fletching) < 25` in `[opheldu,viking_unstrung_lyre]` (quests/quest_viking/scripts/viking_olaf.rs2)
- `stat(prayer) > 0` in `[queue,defeat_viking_enemy3]` (quests/quest_viking/scripts/viking_thorvald.rs2)
- `stat(hitpoints) > 0` in `[queue,combat_viking_damage_player]` (quests/quest_viking/scripts/viking_thorvald.rs2)
- reads other quests' progress: [dragon](dragon.md), [hero](hero.md), [legends](legends.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%viking = ^viking_not_started [0]`**

- I can start this quest by speaking to Chieftain Brundt in the Fremennik Longhall, which is in the town of Rellekka to the north of Sinclair Mansion.
- To complete the quest I need:
- Level 40 Woodcutting
- Level 40 Crafting
- Level 25 Fletching
- I must also be able to defeat a level 69 enemy and must not be afraid of combat without any weapons or armour

**`%viking = ^viking_complete [10]`**

- I made my way to the far north of Kandarin and found the
- Barbarian hometown of Rellekka. The tribe that live there call themselves the Fremennik, and offered me the chance to join them if I could pass their trials.
- I managed to persuade seven of the twelve council of elders to vote for me at their next meeting, and became an honorary member of the Fremennik.
- QUEST COMPLETE!
- They also gave me a new name:
- <~get_viking_name>

**`%viking < ^viking_complete [10]`**

- I spoke to Brundt the Fremennik chieftan, and he told me that I could join their tribe if I could pass some trials and get seven of the twelve council members votes.
- I have seven votes! I should go speak to Brundt again
- I have six votes so far
- I have five votes so far
- I have four votes so far
- I have three votes so far
- I have two votes so far
- I have one vote so far
- I don't have any votes yet
- I should try and find some of the council members
- I now have the Navigator's vote at the council.
- The Navigator will vote for me if I can pass his trial
- I need to get from one end of his maze to the other
- The Merchant will vote for me if I can pass his trial.
- Someone in this town has a rare flower that he wants.
- The bard is looking for some new boots...
- The shopkeeper is looking for a tax reduction...
- The chieftan wants a map of new hunting grounds...
- The hunter is looking for a custom bowstring...
- The armourer is looking for a rare inedible fish...
- The fisherman is looking for a map of fishing spots...
- The navigator is looking for a weather forecast...
- The seer is looking for a warrior to be his bodyguard...
- The warrior is looking for a champions token...
- The reveller is looking for a legendary cocktail...
- All Askeladden wants is some money!
- I should use my trade goods to try and get the flower
- I now have the Merchant's vote at the council.
- I now have the Hunter's vote at the council.
- The Hunter will vote for me if I can pass his trial.
- I need to track and defeat a creature called the Draugen
- I now have the Seer's vote at the council
- The Seer will vote for me if I can pass his trial
- I need to get from one side of his house to the other
- I now have the Warrior's vote at the council
- The Warrior will vote for me if I can pass his trial
- I need to fight Koschei to the death in unarmed combat
- I now have the Reveller's vote at the council
- The Reveller will vote for me if I can pass his trial
- I need to defeat him in a drinking contest somehow!
- I now have the Bard's vote at the council.
- The Bard will vote for me if I can pass his trial
- I must make myself a lyre and play it in the longhall
- First I need to get some wood from a special musical tree
- Next I need to get some Golden Wool from a local troll
- Finally I need to get the Lake Spirit to enchant my lyre
- Now I have an enchanted Lyre I should go play it at the long hall to pass the Bard's trial
- Now I have my lyre, I should get it enchanted
- I now have some golden wool to string my lyre
- Now I have an unstrung lyre, I should get it strung
- Now I have musical wood, I should craft it into a lyre

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^viking_not_started` | 0 |
| `^viking_started` | 1 |
| `^viking_firecracker_placed` | 0 |
| `^viking_spoken_poisonsalesman` | 1 |
| `^viking_keg_lowalc` | 2 |
| `^viking_seerdoor_start` | 3 |
| `^viking_seerdoor_end` | 5 |
| `^viking_seerdoor_reddisk_1` | 6 |
| `^viking_seerdoor_reddisk_2` | 7 |
| `^viking_seerdoor_unlocked_chest` | 8 |
| `^viking_learned_olaf` | 9 |
| `^viking_swensen_start` | 10 |
| `^viking_swensen_end` | 11 |
| `^viking_reveller_start` | 12 |
| `^viking_reveller_end` | 13 |
| `^viking_sigli_start` | 14 |
| `^viking_sigli_end` | 15 |
| `^viking_thorvald_start` | 16 |
| `^viking_thorvald_end` | 17 |
| `^viking_peer_start` | 18 |
| `^viking_peer_end` | 19 |
| `^viking_olaf_start` | 20 |
| `^viking_olaf_end` | 22 |
| `^viking_sigmund_start` | 23 |
| `^viking_sigmund_end` | 26 |
| `^viking_cabbage_stew` | 27 |
| `^viking_onion_stew` | 28 |
| `^viking_rock_stew` | 29 |
| `^viking_potato_stew` | 30 |
| `^swensen_not_started` | 0 |
| `^swensen_started` | 1 |
| `^swensen_complete` | 2 |
| `^reveller_not_started` | 0 |
| `^reveller_started` | 1 |
| `^reveller_complete` | 2 |
| `^sigli_not_started` | 0 |
| `^sigli_started` | 1 |
| `^sigli_defeated_draugen` | 2 |
| `^sigli_complete` | 3 |
| `^thorvald_not_started` | 0 |
| `^thorvald_started` | 1 |
| `^thorvald_complete` | 2 |
| `^peer_not_started` | 0 |
| `^peer_started` | 1 |
| `^peer_completed_riddle` | 2 |
| `^peer_complete` | 3 |
| `^olaf_not_started` | 0 |
| `^olaf_started` | 1 |
| `^olaf_spoken_lalli` | 2 |
| `^olaf_spoken_askelapen` | 3 |
| `^olaf_spoken_lalli2` | 4 |
| `^olaf_made_stew` | 5 |
| `^olaf_complete` | 7 |
| `^sigmund_not_started` | 0 |
| `^sigmund_started` | 1 |
| `^sigmund_spoke_sailor` | 2 |
| `^sigmund_spoke_olaf` | 3 |
| `^sigmund_spoke_yrsa` | 4 |
| `^sigmund_spoke_chief` | 5 |
| `^sigmund_spoke_sigli` | 6 |
| `^sigmund_spoke_skul` | 7 |
| `^sigmund_spoke_fisherman` | 8 |
| `^sigmund_spoke_swensen` | 9 |
| `^sigmund_spoke_seer` | 10 |
| `^sigmund_spoke_thorvald` | 11 |
| `^sigmund_spoke_manni` | 12 |
| `^sigmund_spoke_thora` | 13 |
| `^sigmund_spoke_askelapen` | 14 |
| `^sigmund_complete` | 15 |
| `^viking_name_lower1` | 22 |
| `^viking_name_upper1` | 25 |
| `^viking_name_lower2` | 26 |
| `^viking_name_upper2` | 29 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `viking_askelapen` | Askeladden | hide | Rellekka (2658,3660) ×1 |
| `viking_sigli` | Sigli the Huntsman | hide | Fremennik Province (2660,3653) ×1 |
| `viking_draugen` | The Draugen | 69 | not placed in maps (script-spawned) |
| `viking_weapons_salesman` | Skulgrimen | hide | Rellekka (2663,3694) ×1 |
| `viking_sigmund` | Sigmund The Merchant | hide | Rellekka (2641,3680) ×1 |
| `viking_lalli_troll` | Lalli | hide | Golden Apple Tree (2770,3622) ×1 |
| `viking_olaf` | Olaf the Bard | hide | Rellekka (2673,3683) ×1 |
| `viking_longhall_bouncer` | Longhall Bouncer | hide | Rellekka (2667,3684) ×1 |
| `viking_heckler` | Ospak | hide | Rellekka (2660,3680) ×1 |
| `viking_heckler_2` | Styrmir | hide | Rellekka (2657,3680) ×1 |
| `viking_heckler_3` | Torbrund | hide | Rellekka (2658,3679) ×1 |
| `viking_heckler_4` | Fridgeir | hide | Rellekka (2659,3678) ×1 |
| `viking_man` | Agnar | 48 | Rellekka (2642,3677) ×1 |
| `viking_man2` | Freidir | 48 | Rellekka (2674,3675) ×1 |
| `viking_man3` | Borrokar | 48 | Rellekka (2679,3690) ×1 |
| `viking_man4` | Lanzig | 48 | Rellekka (2676,3665) ×1 |
| `viking_man5` | Pontak | 48 | Fremennik Province (2666,3652) ×1 |
| `viking_woman` | Freygerd | 48 | Rellekka (2667,3702) ×1 |
| `viking_woman2` | Lensa | 48 | Fremennik Province (2655,3652) ×1 |
| `viking_woman3` | Jennella | 48 | 43 tiles from Fremennik Province (2640,3651) ×1 |
| `viking_woman4` | Sassilik | 48 | 52 tiles from Rellekka (2627,3654) ×1 |
| `viking_woman_indoors` | Inga | 48 | Rellekka (2674,3677) ×1 |
| `viking_fur_monger` | Fur trader | hide | Rellekka (2640,3675) ×1 |
| `viking_fish_monger` | Fish monger | hide | Rellekka (2646,3675) ×1 |
| `viking_longhall_barkeep` | Thora the Barkeep | hide | Rellekka (2662,3673) ×1 |
| `viking_sailor` | Sailor | hide | 44 tiles from Rellekka (2629,3693) ×1 |
| `viking_reveller` | Bjorn | hide | Rellekka (2655,3673) ×1 |
| `viking_reveller_2` | Eldgrim | hide | Rellekka (2658,3674) ×1 |
| `viking_reveller_3` | Manni the Reveller | hide | Rellekka (2660,3673) ×1 |
| `viking_hallifred` | Swensen the Navigator | hide | Rellekka (2646,3660) ×1 |
| `viking_thorvald` | Thorvald the Warrior | hide | Rellekka (2666,3693) ×1 |
| `viking_enemy1` | Koschei the deathless | hide | not placed in maps (script-spawned) |
| `viking_enemy2` | Koschei the deathless | hide | not placed in maps (script-spawned) |
| `viking_enemy3` | Koschei the deathless | hide | not placed in maps (script-spawned) |
| `viking_enemy4` | Koschei the deathless | hide | not placed in maps (script-spawned) |
| `viking_peer` | Peer the Seer | hide | 40 tiles from Rellekka (2634,3668) ×1 |
| `viking_brundt` | Brundt the Chieftain | hide | Rellekka (2659,3669) ×1 |
| `viking_fisherman1` | Fisherman | hide | Rellekka (2641,3699) ×1 |
| `viking_clothing_shopkeeper` | Yrsa | hide | 47 tiles from Rellekka (2625,3675) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `viking_trollcave_entrance` | Cave Entrance | Golden Apple Tree (2774,3619) ×1 |
| `viking_troll_cauldron` | Lalli's Stew | Golden Apple Tree (2772,3623) ×1 |
| `viking_musical_tree` | Swaying tree | 40 tiles from Golden Apple Tree (2738,3638) ×1 |
| `viking_lake_shrine_altar` | Strange altar | 62 tiles from Fremennik Province (2626,3598) ×1 |
| `viking_bard_backstage_door` | Door | Rellekka (2667,3683) ×1 |
| `viking_fencegate_l` | Gate | Rellekka (2681,3697) ×1 |
| `viking_fencegate_r` | Gate | Rellekka (2682,3697) ×1 |
| `viking_chest_closed` | Chest | Rellekka (2679,3683) ×1 |
| `viking_chest_open` | Chest | script-spawned or not placed |
| `viking_pipe_end_longhall` | Pipe | Rellekka (2663,3674) ×1 |
| `vt_mazeladdertopentrance` | Ladder | Rellekka (2644,3657) ×1 |
| `vt_mazeladderentrance` | Ladder | 55 tiles from Fremennik Province (underground) (2631,10005) ×1 |
| `vt_mazeladderescapeladder` | Escape rope | Fremennik Province (underground) (2642,10026) ×9; 49 tiles from Fremennik Province (underground) (2630,10026) ×2; +3 more places |
| `vt_mazeladderexit` | Ladder | Fremennik Province (underground) (2665,10037) ×1 |
| `vt_mazeportal_wrong` | Portal | Fremennik Province (underground) (2642,10018) ×30; 52 tiles from Fremennik Province (underground) (2627,10026) ×4; +11 more places |
| `vt_mazeportal_1` | Portal | 56 tiles from Fremennik Province (underground) (2631,10002) ×1 |
| `vt_mazeportal_2` | Portal | 43 tiles from Fremennik Province (underground) (2639,10015) ×1 |
| `vt_mazeportal_3` | Portal | Fremennik Province (underground) (2656,10004) ×1 |
| `vt_mazeportal_4` | Portal | Fremennik Province (underground) (2665,10018) ×1 |
| `vt_mazeportal_5` | Portal | 49 tiles from Fremennik Province (underground) (2630,10023) ×1 |
| `vt_mazeportal_6` | Portal | Fremennik Province (underground) (2656,10037) ×1 |
| `vt_mazeportal_7` | Portal | Fremennik Province (underground) (2666,10029) ×1 |
| `viking_warrior_ladder` | Ladder | Rellekka (2667,3694) ×1 |
| `viking_warrior_ladder_up` | Ladder | Rellekka (underground) (floor 2) (2672,10099) ×1 |
| `viking_warrior_ladder_down` | Ladder | Rellekka (floor 1) (2667,3694) ×1 |
| `viking_seers_door1` | Door | 43 tiles from Rellekka (2631,3667) ×1 |
| `viking_seer_up_ladder` | Ladder | 44 tiles from Rellekka (2631,3663) ×1 |
| `viking_seer_down_ladder` | Ladder | 40 tiles from Rellekka (2636,3663) ×1 |
| `viking_seer_trapdoor_open` | Trapdoor | 44 tiles from Rellekka (floor 2) (2631,3663) ×1 |
| `viking_seer_bookcase` | Bookcase | 41 tiles from Rellekka (floor 2) (2634,3665) ×1; 40 tiles from Rellekka (floor 2) (2635,3665) ×1 |
| `viking_seercrate` | Crate | Rellekka (floor 2) (2638,3660) ×2 |
| `viking_seercrate_2` | Crate | 40 tiles from Rellekka (floor 2) (2637,3660) ×1 |
| `viking_seerboxes_1` | Boxes | 44 tiles from Rellekka (floor 2) (2633,3660) ×1; 41 tiles from Rellekka (floor 2) (2636,3660) ×1 |
| `viking_seerboxes_3` | Boxes | Rellekka (floor 2) (2638,3663) ×1 |
| `viking_seer_chest_closed` | Chest | 42 tiles from Rellekka (floor 2) (2635,3660) ×1; Rellekka (floor 2) (2638,3662) ×1 |
| `viking_seer_chest_open` | Chest | script-spawned or not placed |
| `viking_unimountedhead` | Unicorn's head | 45 tiles from Rellekka (floor 2) (2632,3660) ×1 |
| `viking_bullmountedhead` | Bull's head | 43 tiles from Rellekka (floor 2) (2634,3660) ×1 |
| `viking_seers_tap` | Tap | 47 tiles from Rellekka (floor 2) (2629,3661) ×1 |
| `viking_seers_drain` | Drain | 47 tiles from Rellekka (floor 2) (2629,3662) ×1 |
| `viking_small_table_frozen` | Frozen table | Rellekka (floor 2) (2638,3665) ×1 |
| `viking_cupboardhigh` | Cupboard | 47 tiles from Rellekka (floor 2) (2629,3660) ×1 |
| `viking_cupboardopen_high` | Cupboard | script-spawned or not placed |
| `viking_seer_chest_closed_scales` | Chest | 43 tiles from Rellekka (floor 2) (2632,3665) ×1 |
| `viking_seer_range` | Cooking range | 46 tiles from Rellekka (floor 2) (2629,3663) ×1 |
| `viking_seers_mural` | Abstract mural | 42 tiles from Rellekka (2634,3663) ×1 |
| `viking_seer_trapdoor_closed` | Trapdoor | 40 tiles from Rellekka (floor 2) (2636,3663) ×1 |
| `viking_seers_door2` | Door | Rellekka (2636,3667) ×1 |

## Items the quest checks for or takes

- Arrow shaft (`arrow_shaft`): checked
- Bow string (`bow_string`): checked
- Cabbage (`cabbage`): taken, up to 1 at once
- Coins (`coins`): taken, up to 5000 at once
- Headless arrow (`headless_arrow`): checked
- last_useitem (`last_useitem`): taken, up to 1 at once
- Logs (`logs`): checked
- Magic logs (`magic_logs`): checked
- Maple logs (`maple_logs`): checked
- Oak logs (`oak_logs`): checked
- Onion (`onion`): taken, up to 1 at once
- Potato (`potato`): taken, up to 1 at once
- Vase (`viking_airtight_vase`): taken, up to 1 at once
- Vase of water (`viking_airtight_vase_water`): taken, up to 1 at once
- Sealed vase (`viking_airtight_vase_with_lid`): taken, up to 1 at once
- Sealed vase (`viking_airtight_vase_with_lid_frozen`): taken, up to 1 at once
- Sealed vase (`viking_airtight_vase_with_lid_water`): taken, up to 1 at once
- Sea fishing map (`viking_another_map`): taken, up to 1 at once
- Keg of beer (`viking_beerkeg`): taken, up to 1 at once
- Custom bow string (`viking_bowstring`): taken, up to 1 at once
- Empty bucket (`viking_bucket_empty`): checked
- Champions token (`viking_champion_token`): taken, up to 1 at once
- Hunters' talisman (`viking_draugen_talisman`): checked
- Enchanted lyre (`viking_enchanted_strung_lyre`): checked
- Strange object (`viking_firecracker`): taken, up to 1 at once
- Lit strange object (`viking_firecracker_lit`): taken, up to 1 at once
- Golden wool (`viking_golden_wool`): taken, up to 1 at once
- Empty jug (`viking_jug_empty`): checked
- Seers' key (`viking_key`): checked
- Legendary cocktail (`viking_legendary_cocktail`): taken, up to 1 at once
- Low alcohol keg (`viking_low_alcahol_beerkeg`): taken, up to 1 at once
- Hunters map (`viking_map_to_hunting_grounds`): taken, up to 1 at once
- Branch (`viking_musical_tree_branch`): taken, up to 1 at once
- Sturdy boots (`viking_new_boots`): taken, up to 1 at once
- Magnet (`viking_pointless_magnet`): checked
- Small pick (`viking_pointless_pick`): checked
- Toy ship (`viking_pointless_shiptoy`): checked
- Blue thread (`viking_pointless_thread`): checked
- Fiscal statement (`viking_promissary_note`): taken, up to 1 at once
- Promissory note (`viking_promissary_note2`): taken, up to 1 at once
- Warriors' contract (`viking_promissary_note3`): taken, up to 1 at once
- Exotic flower (`viking_rare_flower`): checked
- Red herring (`viking_red_herring`): taken, up to 1 at once
- Sticky red goop (`viking_red_splat`): taken, up to 1 at once
- Red disk (`viking_red_wooden_coin`): taken, up to 1 at once
- Fremennik ballad (`viking_song`): checked
- Lyre (`viking_strung_lyre`): taken, up to 1 at once
- Wooden disk (`viking_uncoloured_wooden_coin`): taken, up to 1 at once
- Unusual fish (`viking_unique_fish`): taken, up to 1 at once
- Unstrung lyre (`viking_unstrung_lyre`): taken, up to 1 at once
- Vase lid (`viking_vase_lid`): taken, up to 1 at once
- Weather forecast (`viking_weather_forecast`): taken, up to 1 at once
- Pet rock (`vt_useless_rock`): taken, up to 1 at once
- Willow logs (`willow_logs`): checked
- Yew logs (`yew_logs`): checked

## Rewards (quest-complete block)

- $totalinv × Lyre
- 2812.4 attack xp
- 2812.4 defence xp
- 2812.4 strength xp
- 2812.4 hitpoints xp
- 2812.4 woodcutting xp
- 2812.4 fletching xp
- 2812.4 fishing xp
- 2812.4 crafting xp
- 2812.4 agility xp
- 2812.4 thieving xp

## Other xp given during the quest

- 1 woodcutting in `[oploc1,viking_musical_tree]`
- 1 crafting in `[label,craft_unstrung_lyre]`
- 1 fletching in `[opheldu,viking_unstrung_lyre]`

