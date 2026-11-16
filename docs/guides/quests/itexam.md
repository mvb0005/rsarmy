# Digsite Quest

> Generated from `quests/quest_itexam` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `~itexam_progress` (complete = `^itexam_complete` = 9) |
| quest points | 2 |
| journal title | ? |

## Requirements found in code

- `stat(herblore) < 10` in `[opheldu,postcharcoalmixture]` (quests/quest_itexam/scripts/itexam_chemistry.rs2)
- `stat(agility) >= 10` in `[if_button,questlist:itexam]` (quests/quest_itexam/scripts/itexam_journal.rs2)
- `stat(herblore) >= 10` in `[if_button,questlist:itexam]` (quests/quest_itexam/scripts/itexam_journal.rs2)
- `stat(thieving) >= 25` in `[if_button,questlist:itexam]` (quests/quest_itexam/scripts/itexam_journal.rs2)
- `stat(agility) < 10` in `[label,digsite_winch_teleport]` (quests/quest_itexam/scripts/area_digsite.rs2)
- `stat(thieving) < 25` in `[label,pickpocket_digworkman1]` (quests/quest_itexam/scripts/digsite_workman.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- The Dig Site

**`%itexamlevel = ^itexam_not_started [0]`**

- I can start this quest by speaking to the Examiner at the Digsite Exam Centre.
- To complete this quest I need:
- Level 10 Agility
- Level 10 Herblore
- Level 25 Thieving
- I should speak to the Examiner about taking Earth
- Science Exams.

**`$progress > ^itexam_stamping [1]`**

- I should take the letter the Examiner has given me to the Curator of the Varrock Museum for his approval.
- I need to return the letter of recommendation from the
- Curator of Varrock Museum, to the Examiner at the
- Exam Centre for inspection.

**`$progress = ^itexam_stamping [1]`**

- I need to return the letter of recommendation from the Curator of Varrock Museum, to the Examiner at the

**`$progress > ^itexam_first_exam [2]`**

- I have passed my first Earth Science exam.

**`$progress = ^itexam_first_exam [2]`**

- I need to study for my first exam. Perhaps the students on the digsite can help?
- I need to speak to the student in the green top about the exams.
- He gave me an answer to one of the questions on the first exam.
- I have agreed to help the student in the green top.
- He has lost his rock sample and thinks he may have dropped it around the digsite.
- I need to find it and return it to him.
- I should talk to him to see if he can help with any exams.
- I need to speak to the student in the purple shirt about the exams.
- She gave me an answer to one of the questions on the first exam.
- I agreed to help the student in the purple shirt.
- She has lost her rock sample and thinks she may have
- @str dropped it in a bush. I need to find it and return it to her.
- I should talk to her to see if she can help with any exams.
- She has lost her rock sample and thinks she may have dropped it in a bush. I need to find it and return it to her.
- I need to speak to the student in the orange top about the exams.
- I have agreed to help the student in the orange top.
- He has lost his rock sample and thinks he may have dropped it in the water.
- I should talk to the Examiner to take my first exam. If I have forgotten anything I can always ask the students again.

**`$progress > ^itexam_second_exam [3]`**

- I have passed my second Earth Science exam.

**`$progress = ^itexam_second_exam [3]`**

- I need to study for my second exam. Perhaps the three students on the digsite can help me again?
- I should talk to the Examiner to take my second exam. If I have forgotten anything I can always ask the students again.

**`$progress > ^itexam_third_exam [4]`**

- I have passed my third Earth Science exam.

**`$progress = ^itexam_third_exam [4]`**

- I need to study for my third exam. Perhaps the three students on the digsite can help me again?
- I need to bring her an opal.
- I should talk to the Examiner to take my third exam. If I have forgotten anything I can always ask the students again.

**`$progress > ^itexam_impress_archeological_expert [5]`**

- I need a find from the site to impress the archeological expert at the Exam Centre.
- I need to take the letter to a workman near a winch.

**`$progress = ^itexam_impress_archeological_expert [5]`**

- (no new text)

**`$progress > ^itexam_mineshaft_permit [6]`**

- I need to investigate the dig shafts.
- I need to find a way to move the rocks blocking the way in the shaft. Perhaps someone else in these dig shafts can help me.

**`$progress = ^itexam_mineshaft_permit [6]`**

- (no new text)

**`$progress > ^itexam_poured_compound_on_bricks [7]`**

- I covered the rocks in the cave with an explosive compound.
- I need to ignite the explosive compound and blow up the rocks blocking the way.

**`$progress = ^itexam_poured_compound_on_bricks [7]`**

- (no new text)

**`$progress > ^itexam_removed_blockage [8]`**

- I should look for an interesting find in the secret room I found, and show it to the archeological expert at the Exam Centre.

**`$progress = ^itexam_removed_blockage [8]`**

- (no new text)

**`$progress = ^itexam_complete [9]`**

- The expert was impressed with the Zarosian tablet that I found, and I also discovered an ancient altar!
- I was rewarded for my findings.
- My work here is done.
- I should also talk to the expert about any other finds.
- QUEST COMPLETE!

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^itexam_not_started` | 0 |
| `^itexam_stamping` | 1 |
| `^itexam_first_exam` | 2 |
| `^itexam_second_exam` | 3 |
| `^itexam_third_exam` | 4 |
| `^itexam_impress_archeological_expert` | 5 |
| `^itexam_mineshaft_permit` | 6 |
| `^itexam_poured_compound_on_bricks` | 7 |
| `^itexam_removed_blockage` | 8 |
| `^itexam_errand_student1` | 0 |
| `^itexam_errand_student3` | 1 |
| `^itexam_errand_student2` | 2 |
| `^itexam_errand_not_started` | 0 |
| `^itexam_errand_started` | 1 |
| `^itexam_errand_answered` | 2 |
| `^itexam_bit_panning_guide_tea_given` | 1 |
| `^itexam_bit_winch_rope_attached` | 2 |
| `^itexam_bit_private_winch_rope_attached` | 3 |
| `^itexam_bit_barrel_open` | 4 |
| `^itexam_bit_stone_tablet_taken` | 5 |
| `^itexam_bit_shown_ancient_symbol` | 7 |
| `^itexam_bit_stamped_letter` | 9 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `student1` | Student | hide | Dig Site (3356,3406) ×4 |
| `student3` | Student | hide | Dig Site (3349,3410) ×4 |
| `archaeological_expert` | Archaeological expert | hide | Exam Centre (3355,3333) ×1 |
| `examiner` | Examiner | hide | Exam Centre (3360,3343) ×3 |
| `panning_guide` | Panning guide | hide | Exam Centre (3376,3377) ×1 |
| `digworkman2` | Digsite workman | hide | Exam Centre (underground) (3352,9757) ×1; Dig Site (underground) (3352,9821) ×1 |
| `student2` | Student | hide | Dig Site (3348,3424) ×4 |
| `digworkman1` | Digsite workman | hide | Dig Site (3356,3385) ×17 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `samplecupboardshut` | Cupboard | Exam Centre (3355,3337) ×1 |
| `samplecupboardopen` | Cupboard | script-spawned or not placed |
| `digbookcase` | Bookcase | Exam Centre (3366,3334) ×1 |
| `panning_point` | Panning point | Exam Centre (3376,3372) ×5; 42 tiles from Dig Site (3384,3381) ×1 |
| `digsitebush` | Bush | Dig Site (3329,3420) ×28; Exam Centre (3336,3373) ×19; +7 more places |
| `digsitebushsample` | Bush | Exam Centre (3357,3372) ×1 |
| `halfburiedskeleton1` | Buried skeleton | Dig Site (3353,3398) ×3; Sorcerers' Tower (underground) (2702,9842) ×1 |
| `digsitesacks` | Sacks | Exam Centre (underground) (3348,9758) ×7; Dig Site (underground) (3348,9822) ×7; +1 more places |
| `digsamplesacks` | Sacks | Dig Site (3358,3418) ×6 |
| `digsigntrain` | Signpost | Dig Site (3354,3395) ×2 |
| `digsign1` | Signpost | Dig Site (3361,3401) ×4 |
| `digsign2` | Signpost | Dig Site (3355,3423) ×2 |
| `digsign3` | Signpost | Dig Site (3349,3407) ×3 |
| `specimen_tray` | Specimen tray | Dig Site (3353,3386) ×2 |
| `digwinch1` | Winch | Dig Site (3352,3417) ×1 |
| `digwinch2` | Winch | Dig Site (3370,3428) ×1 |
| `digsignprivate` | Signpost | Dig Site (3369,3424) ×1 |
| `winchladder1` | Rope | Exam Centre (underground) (3353,9753) ×1; Dig Site (underground) (3353,9817) ×1 |
| `winchladder2` | Rope | Exam Centre (underground) (3370,9763) ×1; Dig Site (underground) (3370,9827) ×1 |
| `digblastbrick` | Brick | Dig Site (underground) (3379,9825) ×1 |
| `digchestclosed` | Chest | Exam Centre (3374,3378) ×1 |
| `digchestopen` | Chest | script-spawned or not placed |
| `digbarrelclosed` | Barrel | Exam Centre (3363,3379) ×3 |
| `digcentresign` | Signpost | Exam Centre (3335,3348) ×1 |

## Items the quest checks for or takes

- Ammonium nitrate (`ammonium_nitrate`): taken, up to 1 at once
- Arcenia root (`arcenia_root`): taken, up to 1 at once
- Charcoal (`charcoal`): taken, up to 1 at once
- Cup of tea (`cup_of_tea`): taken, up to 1 at once
- Chest key (`digchestkey`): taken, up to 1 at once
- Chemical compound (`digcompound`): taken, up to 1 at once
- Invitation letter (`digexpertscroll`): taken, up to 1 at once
- Unstamped letter (`digplainletter`): checked
- Book on chemicals (`digsitebook`): checked
- Talisman of zaros (`digtalisman`): checked
- Ground charcoal (`ground_charcoal`): taken, up to 1 at once
- Nitroglycerin (`nitroglycerin`): taken, up to 1 at once
- Nuggets (`nuggets`): taken, up to 3 at once
- Opal (`opal`): taken, up to 1 at once
- Mixed chemicals (`postcharcoalmixture`): taken, up to 1 at once
- Mixed chemicals (`precharcoalmixture`): taken, up to 1 at once
- Stamped letter (`recommendedletter`): checked
- Rock sample 1 (`rock_sample1`): checked
- Rock sample 2 (`rock_sample2`): checked
- Rock sample 3 (`rock_sample3`): checked
- Rock pick (`rockpick`): checked
- Rope (`rope`): taken, up to 1 at once
- Specimen brush (`specimen_brush`): checked
- Specimen jar (`specimen_jar`): checked
- Clue scroll (`trail_clue_hard_riddle019`): checked
- Puzzle box (`trail_clue_hard_riddle019_puzzlebox`): taken, up to 1 at once
- Panning tray (`tray_empty`): taken, up to 1 at once
- Panning tray (`tray_mud`): taken, up to 1 at once
- Trowel (`trowel`): checked
- Unidentified liquid (`unidentified_liquid`): taken, up to 1 at once
- Chemical powder (`unidentified_powder`): taken, up to 1 at once
- Vial (`vial_empty`): taken, up to 1 at once
- Stone tablet (`zarosstonetablet`): taken, up to 1 at once

## Rewards (quest-complete block)

- 15300 mining xp
- 2000 herblore xp
- 2 × Gold bar

## Other xp given during the quest

- 2.5 herblore in `[label,itexam_mixed_chemicals1]`
- 2.5 herblore in `[label,itexam_mixed_chemicals2]`
- 2.5 herblore in `[label,itexam_explosive]`
- 2 mining in `[label,panning_action]`
- 2 fishing in `[label,panning_action]`
- 5 mining in `[label,dig_training_site]`
- 6 mining in `[label,dig_level_1_site]`
- 7 mining in `[label,dig_level_2_site]`
- 8 mining in `[label,dig_level_3_site]`
- 0.5 mining in `[oploc2,specimen_tray]`
- 2 agility in `[label,digsite_winch_teleport]`
- 2 agility in `[label,digsite_private_winch_teleport]`
- 10.4 thieving in `[label,pickpocket_digworkman1]`

