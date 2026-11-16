# Tai Bwo Wannai Trio

> Generated from `quests/quest_tbwt` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%tbwt_main` (complete = `^tbwt_complete` = 6) |
| quest points | 2 |
| journal title | Tai Bwo Wannai Trio |

## Requirements found in code

- `stat(firemaking) < 30` in `[label,light_jogre_bones_inv]` (quests/quest_tbwt/scripts/tbwt_jogre_bones.rs2)
- `stat(cooking) < 30` in `[label,explode_cooked_jogre_bones]` (quests/quest_tbwt/scripts/tbwt_jogre_bones.rs2)
- reads other quests' progress: [junglepotion](junglepotion.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%tbwt_main < ^tbwt_started [3]`**

- In Jungle Potion, Trufitus found Tai Bwo Wannai Village was safe to inhabit. To start this quest I must deliver the news to Timfraku, Chief of the village.
- To complete this quest I need:
- Level 30 Cooking
- Level 15 Agility
- Level 5 Fishing
- High level Agility and Herblore is a distinct advantage.
- I also need to be able to defeat level 48 Jogres
- I can start this quest by speaking to Timfraku, the Chief of Tai Bwo Wannai Village, after completing Jungle Potion.

**`%tbwt_main = ^tbwt_received_gold_reward [5] \| %tbwt_main = ^tbwt_complete [6]`**

- Trufitus communed with the gods to determine Tai Bwo
- Wannai Village is safe. I delivered the news to Timfraku, who requested that I seek out his sons and return them to the village.
- I had to help a depressed fisherman, betray another, assist in destroying an insurmountable beast and do unspeakable things to Jogre bones.
- Mention was also made of a strange accident involving these people, but they seem somewhat reluctant to discuss it.
- As a reward Timfraku gave me a stack of gold coins.
- Tamayu has given me a Karambwan poisoned rune spear and has trained me in combat technique.
- Tinsay has trained me in cooking technique. He also said he'd done something to the tribal statue, though he didn't say what.
- Tiadeche has shown me how to properly cook Karambwan, is willing to sell them at a low price and has trained me in fishing technique.
- QUEST COMPLETE!

**`%tbwt_main > ^tbwt_timfraku_asked_for_help [2] & %tbwt_main < ^tbwt_complete [6]`**

- I have found the three sons of Timfraku:
- I need to find the three sons of Timfraku:
- Tamayu
- Tinsay
- Tiadeche
- I have convinced them to return to the village.
- I must speak with Timfraku.
- I need to convince them to return to the village.
- Nothing of interest.
- He has successfully caught a Karambwan.
- He will only return to the village once he has caught a
- Karambwan.
- I have taken a Karambwan vessel to Tinsay and have retrieved crafting instructions for Tiadeche.
- I must take a Karambwan vessel to Tinsay and retrieve crafting instructions for Tiadeche.

**`%tbwt_tinsay = ^tbwt_tinsay_intro [1]`**

- (no new text)

**`%tbwt_tinsay = ^tbwt_tinsay_fetch_bananarum [2]`**

- He requires banana in Karamja rum to repair the tribal statue

**`%tbwt_tinsay = ^tbwt_tinsay_given_bananarum [3]`**

- I have given him sliced banana in Karamja rum.

**`%tbwt_tinsay = ^tbwt_tinsay_fetch_seaweedsandwich [4]`**

- He requires a seaweed in monkey skin sandwich to repair the tribal statue with.

**`%tbwt_tinsay = ^tbwt_tinsay_given_seaweedsandwich [5]`**

- I have given him a seaweed in monkey skin sandwich.

**`%tbwt_tinsay = ^tbwt_tinsay_fetch_marinatedbones [6]`**

- He requires burnt Jogre bones marinated in Karambwanji to ... repair the tribal statue with?

**`%tbwt_tinsay = ^tbwt_tinsay_complete [7]`**

- I have given him a burnt Jogre bones marinated in
- Karambwanji paste.
- He will only return to the village once he has slain Shaikahan.
- He appears to be having difficulty in the hunt.
- I have increased his agility to match the Shaikahan's.
- I have give him a stronger and Karambwan poisoned spear.
- He will only return to the village once he has slain
- Shaikahan.
- Tamayu has slain the Shaikahan!
- Lubufu:
- Lubufu is a crochety old fisherman just south of
- Brimhaven.
- He appears to have a local monopoly over the sale of
- Lubufu has difficulty collecting bait, due to his age. I have offered to help collect bait. Lubufu has accepted.
- Apparently the bait is Karambwanji, which shoal in a Holy
- Lake south of Tai Bwo Wannai.
- Lubufu has difficulty collecting bait, due to his age. I have offered to help collect bait.
- I need to give Lubufu 20 Karambwanji.
- I have given Lubufu 20 Karambwanji.
- Lubufu has offered to train me as his apprentice.
- I have accepted Lubufu's offer.
- I have betrayed the secret of the Karambwan to Tiadeche!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^tbwt_not_started` | 0 |
| `^tbwt_spoke_to_timfraku` | 1 |
| `^tbwt_timfraku_asked_for_help` | 2 |
| `^tbwt_started` | 3 |
| `^tbwt_completed_all_brothers` | 4 |
| `^tbwt_received_gold_reward` | 5 |
| `^tbwt_timfraku_title_start` | 0 |
| `^tbwt_timfraku_title_end` | 1 |
| `^tbwt_tiadeche_received_karambwan` | 2 |
| `^tbwt_tamayu_agility_count_start` | 3 |
| `^tbwt_tamayu_agility_count_end` | 5 |
| `^tbwt_tamayu_received_acceptable_spear` | 6 |
| `^tbwt_tamayu_received_poisoned_spear` | 7 |
| `^tbwt_tamayu_received_kp_spear` | 8 |
| `^tbwt_timfraku_rovingadventurer` | 0 |
| `^tbwt_timfraku_travellingexplorer` | 1 |
| `^tbwt_timfraku_wanderingwayfarer` | 2 |
| `^tbwt_timfraku_nobody` | 3 |
| `^tbwt_tiadeche_unknown` | 0 |
| `^tbwt_tiadeche_intro` | 1 |
| `^tbwt_tiadeche_return_when_caught_karambwan` | 2 |
| `^tbwt_tiadeche_caught_karambwan` | 3 |
| `^tbwt_tiadeche_request_manual` | 4 |
| `^tbwt_tiadeche_player_received_manual` | 5 |
| `^tbwt_tiadeche_complete` | 6 |
| `^tbwt_tiadeche_claimed_final_reward` | 7 |
| `^tbwt_tamayu_unknown` | 0 |
| `^tbwt_tamayu_intro` | 1 |
| `^tbwt_tamayu_slay_shaikahan` | 2 |
| `^tbwt_tamayu_watched_cutscene` | 3 |
| `^tbwt_tamayu_complete` | 4 |
| `^tbwt_tamayu_claimed_final_reward` | 5 |
| `^tbwt_tinsay_unknown` | 0 |
| `^tbwt_tinsay_intro` | 1 |
| `^tbwt_tinsay_fetch_bananarum` | 2 |
| `^tbwt_tinsay_given_bananarum` | 3 |
| `^tbwt_tinsay_fetch_seaweedsandwich` | 4 |
| `^tbwt_tinsay_given_seaweedsandwich` | 5 |
| `^tbwt_tinsay_fetch_marinatedbones` | 6 |
| `^tbwt_tinsay_complete` | 7 |
| `^tbwt_tinsay_claimed_final_reward` | 8 |
| `^tbwt_lubufu_unknown` | 0 |
| `^tbwt_lubufu_intro` | 1 |
| `^tbwt_lubufu_initialops` | 2 |
| `^tbwt_lubufu_asked_what_do` | 3 |
| `^tbwt_lubufu_offered_to_help` | 4 |
| `^tbwt_lubufu_fetch_karambwanji` | 5 |
| `^tbwt_lubufu_given_karambwanji` | 25 |
| `^tbwt_lubufu_asked_questions` | 28 |
| `^tbwt_lubufu_offered_apprentice` | 29 |
| `^tbwt_lubufu_became_apprentice` | 30 |
| `^tbwt_lubufu_complete` | 31 |
| `^tbwt_tamayu_spawn` | 0_44_47_28_34 |
| `^tbwt_player_cutscene_spawn` | 0_39_71_24_24 |
| `^tbwt_tamayu_hunter_cutscene_spawn` | 0_39_71_27_23 |
| `^tbwt_shaikahan_cutscene_spawn` | 0_39_71_28_23 |
| `^tbwt_player_cutscene_final_spawn` | 0_39_71_41_24 |
| `^tbwt_tamayu_hunter_cutscene_final_spawn` | 0_39_71_45_21 |
| `^tbwt_shaikahan_cutscene_final_spawn` | 0_39_71_44_22 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `tbwt_tiadeche` | Tiadeche | hide | 78 tiles from Karamja (2912,3118) ×1; 797 tiles from Agility Training Area (2528,4589) ×1 |
| `monkey` | Monkey | 3 | Karamja (2834,3035) ×6; Cairn Isle (2787,3002) ×6; Zoo (2598,3276) ×6; Brimhaven (2755,3170) ×4; +34 more places |
| `tbwt_tamayu` | Tamayu | hide | Karamja (2844,3042) ×1 |
| `tbwt_lubufu` | Lubufu | hide | Brimhaven (2770,3169) ×1 |
| `lubufu_karambwan` | Fishing spot | hide | Brimhaven (2768,3165) ×1 |
| `tbwt_tinsay` | Tinsay | hide | Cairn Isle (2764,2976) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `tbwt_bamboo_door` | Bamboo Door | Tai Bwo Wannai (2782,3057) ×3 |
| `tbwt_tribal_statue` | Tribal Statue | Tai Bwo Wannai (2795,3090) ×1 |

## Items the quest checks for or takes

- Banana (`banana`): taken, up to 1 at once
- Fire rune (`firerune`): taken, up to 4 at once
- Karamjan rum (`karamja_rum`): taken, up to 1 at once
- Nature rune (`naturerune`): taken, up to 1 at once
- Seaweed (`seaweed`): taken, up to 1 at once
- Silk (`silk`): taken, up to 1 at once
- Karamjan rum (`tbwt_banana_in_karamja_rum`): taken, up to 1 at once
- Burnt jogre bones (`tbwt_burnt_jogre_bones`): taken, up to 1 at once
- Pasty jogre bones (`tbwt_burnt_jogre_bones_in_cooked_karambwanji_paste`): taken, up to 1 at once
- Pasty jogre bones (`tbwt_burnt_jogre_bones_in_raw_karambwanji_paste`): taken, up to 1 at once
- Marinated j' bones (`tbwt_burnt_jogre_bones_marinated_in_karambwanji`): taken, up to 1 at once
- Karambwanji paste (`tbwt_cooked_karambwanji_paste`): taken, up to 1 at once
- Crafting manual (`tbwt_crafting_manual`): taken, up to 1 at once
- Jogre bones (`tbwt_jogre_bones`): taken, up to 1 at once
- Pasty jogre bones (`tbwt_jogre_bones_in_cooked_karambwanji_paste`): taken, up to 1 at once
- Pasty jogre bones (`tbwt_jogre_bones_in_raw_karambwanji_paste`): taken, up to 1 at once
- Marinated j' bones (`tbwt_jogre_bones_marinated_in_karambwanji`): taken, up to 1 at once
- Karambwan vessel (`tbwt_karambwan_vessel`): taken, up to 1 at once
- Karambwan vessel (`tbwt_karambwan_vessel_loaded_with_karambwanji`): taken, up to 1 at once
- Monkey corpse (`tbwt_monkey_corpse`): taken, up to 1 at once
- Monkey skin (`tbwt_monkey_skin`): taken, up to 1 at once
- Raw karambwan (`tbwt_raw_karambwan`): checked
- Raw karambwanji (`tbwt_raw_karambwanji`): taken, up to 1 at once
- Karambwanji paste (`tbwt_raw_karambwanji_paste`): taken, up to 1 at once
- Stuffed monkey (`tbwt_seaweed_in_monkey_corpse`): taken, up to 1 at once
- Seaweed sandwich (`tbwt_seaweed_in_monkey_skin_sandwich`): taken, up to 1 at once
- Sliced banana (`tbwt_sliced_banana`): taken, up to 1 at once
- Karamjan rum (`tbwt_sliced_banana_in_karamja_rum`): taken, up to 1 at once
- Tinderbox (`tinderbox`): checked

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

## Other xp given during the quest

- 25 cooking in `[label,tbwt_smelt_jogre_bones]`
- 53 magic in `[label,tbwt_jogre_bones_superheat]`
- 25 cooking in `[label,tbwt_jogre_bones_superheat]`
- 90 firemaking in `[proc,firemaking_jogre_bones_success]`
- 1500 fishing in `[label,tbwt_lubufu_learn_karambwan_fishing]`

