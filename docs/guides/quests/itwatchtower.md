# Watch Tower

> Generated from `quests/quest_itwatchtower` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%itwatchtower` (complete = `^itwatchtower_complete` = 13) |
| quest points | 4 |
| journal title | ? |

## Requirements found in code

- `stat(agility) < 18` in `[oploc1,loc_2299]` (quests/quest_itwatchtower/scripts/quest_itwatchtower.rs2)
- `stat(agility) < 25` in `[oploc1,tanothjump1]` (quests/quest_itwatchtower/scripts/quest_itwatchtower.rs2)
- `stat(mining) < 40` in `[oploc2,rock_of_dalgroth]` (quests/quest_itwatchtower/scripts/quest_itwatchtower.rs2)
- `stat(magic) < 14` in `[if_button,questlist:itwatchtower]` (quests/quest_itwatchtower/scripts/itwatchtower_journal.rs2)
- `stat(herblore) < 14` in `[if_button,questlist:itwatchtower]` (quests/quest_itwatchtower/scripts/itwatchtower_journal.rs2)
- `stat(thieving) < 15` in `[if_button,questlist:itwatchtower]` (quests/quest_itwatchtower/scripts/itwatchtower_journal.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- Watch Tower

**`%itwatchtower = ^itwatchtower_not_started [0]`**

- I can start this quest by speaking to the Watchtower wizard on the top floor of Yanille's Watchtower.
- To complete this quest I need:
- Level 14 Magic
- Level 40 Mining
- Level 14 Herblore
- Level 15 Thieving
- Level 25 Agility
- The north west guard wants a sign of friendship.
- The north-east guard wants a surprise gift.

**`%itwatchtower = ^itwatchtower_started [1]`**

- I accepted the challenge of finding the lost crystals.
- I found some fingernails as evidence. I should take them to the Watchtower wizard in the Watchtower.
- I need to find evidence of what's happened. It has been suggested I try searching the bushes near the Watchtower
- I found some fingernails as evidence. I should take them to the Watchtower wizard.

**`(%itwatchtower >= ^itwatchtower_given_fingernails [2]) & (%itwatchtower <= ^itwatchtower_given_riddle [5])`**

- Now I need to deal with the tribal ogres.
- I should search the area to see if I can find any ogre and try and communicate with the leaders.
- I returned Og's stolen gold.
- I have Og's stolen gold; I should give it to Og for a reward.
- Og wants me to retrieve his stolen gold from Toban.
- I knocked out one of Gorad's teeth and gave it to Grew.
- I have one of Gorad's teeth; I should give it to Grew for a reward.
- Grew wants me to give him one of Gorad's teeth.
- I gave the bones to Toban.
- I have the dragon bones; I should give them to Toban for a reward.
- Toban wants the bones of an adult dragon.
- I gave the ogre relic to the north west guard.
- I wonder if this relic will do...
- I have a rock cake that is very surprising.
- I wonder if it will do...
- I gave the north-east guard a rock cake.
- Some guards gave me a puzzle to solve.

**`%itwatchtower = ^itwatchtower_solved_riddle [6]`**

- I have solved the guard's puzzle.
- I was given a map by the guard.
- I have it with me now, so I can navigate the skavid caves.
- I do not have the map with me now, so I cannot navigate the caves.
- I need to search the skavid caves.
- I have been taught a few words of the skavid language:
- ar, nod, gor, ig, cur
- 'Cur bidith' - 'Ig'
- 'Gor cur' - 'Ar'
- 'Bidith tanath' - 'Cur'
- 'Gor nod' - 'Nod'/'Tanath'
- I found my way into the skavid caves.

**`%itwatchtower = ^itwatchtower_skavid_crystal [7]`**

- I have been told that the other crystals are in the shamans' enclave. I should speak to the Watchtower wizard to find out how to get in.
- I used some cave nightshade to distract the guard.

**`%itwatchtower = ^itwatchtower_fed_nightshade [8]`**

- I need to defeat the ogre shamans and find the other crystals.
- I tried to defeat the shamans, but they are protected by powerful magics! I should speak with the Watchtower wizard to see if he has any advice for me.

**`%itwatchtower = ^itwatchtower_learned_potion [9]`**

- I have made the ogre potion. I need to get it enchanted by the Watchtower wizard.
- I need to make the potion that will defeat the ogre shamans.

**`%itwatchtower = ^itwatchtower_made_potion [10]`**

- I have made the ogre potion.
- I gave the potion to the wizard.
- He infused it into a magic ogre potion.
- I need to defeat the ogre shamans.
- Now I need to kill <tostring(calc(6 - $current_kills))> ogre shaman(s).
- I killed all the ogre shamans.
- I have mined the sacred rock and have taken the last crystal.
- I need to return all the crystals to the Watchtower wizard.
- I need to recover some of the crystals and take them to the Watchtower wizard.
- Now the shamans are dead, I should be able to mine the Rock of Dalgroth.

**`%itwatchtower = ^itwatchtower_found_all_crystals [11]`**

- I have taken the crystals to the Watchtower wizard. Now I need to throw the lever to activate the shield.

**`%itwatchtower >= ^itwatchtower_complete [13]`**

- I helped the Wizards in Yanille, and rescued the lost crystals.
- I defeated the ogres and their minions.
- My task here is done.
- QUEST COMPLETE!

**`%itwatchtower < ^itwatchtower_complete_read_scroll [14]`**

- I have been given a spell scroll as a reward, which I need to read.

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^itwatchtower_not_started` | 0 |
| `^itwatchtower_started` | 1 |
| `^itwatchtower_given_fingernails` | 2 |
| `^itwatchtower_made_relic` | 3 |
| `^itwatchtower_given_relic` | 4 |
| `^itwatchtower_given_riddle` | 5 |
| `^itwatchtower_solved_riddle` | 6 |
| `^itwatchtower_skavid_crystal` | 7 |
| `^itwatchtower_fed_nightshade` | 8 |
| `^itwatchtower_learned_potion` | 9 |
| `^itwatchtower_made_potion` | 10 |
| `^itwatchtower_found_all_crystals` | 11 |
| `^itwatchtower_complete_read_scroll` | 14 |
| `^itwatchtower_looking_relic` | 0 |
| `^itwatchtower_spoken_toban` | 1 |
| `^itwatchtower_helped_toban` | 2 |
| `^itwatchtower_spoken_grew` | 3 |
| `^itwatchtower_helped_grew` | 4 |
| `^itwatchtower_spoken_og` | 5 |
| `^itwatchtower_helped_og` | 6 |
| `^itwatchtower_relic1` | 7 |
| `^itwatchtower_relic2` | 8 |
| `^itwatchtower_relic3` | 9 |
| `^itwatchtower_market_lower` | 10 |
| `^itwatchtower_market_upper` | 11 |
| `^itwatchtower_learning_skavid` | 12 |
| `^itwatchtower_learned_ar` | 13 |
| `^itwatchtower_learned_ig` | 14 |
| `^itwatchtower_learned_cur` | 15 |
| `^itwatchtower_learned_nod` | 16 |
| `^itwatchtower_shaman_kills_lower` | 17 |
| `^itwatchtower_shaman_kills_upper` | 19 |
| `^gutanoth_looking_gold` | 1 |
| `^gutanoth_found_gold` | 2 |
| `^gutanoth_hill` | 0_39_47_50_57 |
| `^gutanoth_hill_lower` | 0_39_46_27_54 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `grew` | Grew | hide | Yanille (2513,3084) ×1 |
| `city_guard` | City guard | 83 | Gu'Tanoth (2541,3029) ×3 |
| `toban` | Toban | hide | 43 tiles from Feldip Hills (2576,3027) ×1 |
| `og` | Og | hide | 49 tiles from Yanille (2506,3116) ×1 |
| `ogre_guard1` | Ogre guard | 83 | Gu'Tanoth (2549,3029) ×2 |
| `ogre_guard2` | Ogre guard | 83 | Gu'Tanoth (2505,3062) ×2 |
| `ogre_guard3` | Ogre guard | 83 | 43 tiles from Gu'Tanoth (2501,3012) ×2 |
| `ogre_guard4` | Ogre guard | 83 | Gu'Tanoth (2526,3018) ×2 |
| `enclave_guard` | Enclave guard | 83 | Gu'Tanoth (2507,3036) ×2 |
| `skavidtalker2` | Skavid | hide | Gu'Tanoth (underground) (2515,9452) ×1 |
| `skavidtalker1` | Skavid | hide | Gu'Tanoth (underground) (2530,9465) ×1 |
| `skavidtalker3` | Skavid | hide | Gu'Tanoth (underground) (2500,9451) ×1 |
| `skavidtalker4` | Skavid | hide | Gu'Tanoth (underground) (2503,9415) ×1 |
| `scared_skavid` | Scared skavid | hide | Gu'Tanoth (underground) (2499,9433) ×1 |
| `mad_skavid` | Mad skavid | hide | Gu'Tanoth (underground) (2523,9411) ×1 |
| `ogre_shaman` | Ogre shaman | 113 | Wizards' Guild (underground) (2577,9451) ×3; 40 tiles from Wizards' Guild (underground) (2582,9437) ×1; 41 tiles from Wizards' Guild (underground) (2592,9436) ×1; 42 tiles from Wizards' Guild (underground) (2606,9438) ×1 |
| `watchtower_wizard` | Watchtower wizard | hide | Yanille (floor 2) (2544,3112) ×4; 765 tiles from Agility Training Area (floor 2) (2928,4712) ×2; 770 tiles from Agility Training Area (floor 2) (2928,4717) ×1; 769 tiles from Agility Training Area (floor 2) (2933,4716) ×1 |
| `gorad` | Gorad | 68 | Feldip Hills (2577,3021) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `loc_2299` | Climbing rocks | Yanille (2548,3119) ×1; 772 tiles from Agility Training Area (2932,4719) ×1 |
| `watchtowerbush` | Bush | Yanille (2544,3124) ×31; 777 tiles from Agility Training Area (2928,4724) ×4; +20 more places |
| `watchtowerbushnail` | Bush | 43 tiles from Tree Gnome Village (2544,3134) ×1; 787 tiles from Agility Training Area (2928,4734) ×1 |
| `watchtowerbushdagger` | Bush | 44 tiles from Yanille (2549,3135) ×1; 788 tiles from Agility Training Area (2933,4735) ×1 |
| `watchtowerbusheyepatch` | Bush | Yanille (2546,3130) ×1; 783 tiles from Agility Training Area (2930,4730) ×1 |
| `watchtowerbushrobe` | Bush | Yanille (2559,3123) ×1; 775 tiles from Agility Training Area (2943,4723) ×1 |
| `watchtowerbusharmour` | Bush | 41 tiles from Yanille (2558,3132) ×1; 784 tiles from Agility Training Area (2942,4732) ×1 |
| `towerladder` | Ladder | Yanille (2544,3111) ×1; 764 tiles from Agility Training Area (2928,4711) ×1 |
| `skavid_cave1` | Cave entrance | Feldip Hills (2560,3022) ×1 |
| `cave1exit` | Cave exit | 41 tiles from Gu'Tanoth (underground) (2497,9418) ×1 |
| `skavid_cave2` | Cave entrance | Gu'Tanoth (2522,3068) ×1 |
| `cave2exit` | Cave exit | Gu'Tanoth (underground) (2532,9470) ×1 |
| `skavid_cave3` | Cave entrance | Gu'Tanoth (2539,3052) ×1 |
| `cave3exit` | Cave exit | Gu'Tanoth (underground) (2518,9456) ×1 |
| `skavid_cave4` | Cave entrance | Gu'Tanoth (2552,3052) ×1 |
| `cave4exit` | Cave exit | Gu'Tanoth (underground) (2497,9451) ×1 |
| `skavid_cave5` | Cave entrance | Gu'Tanoth (2553,3033) ×1 |
| `cave5exit` | Cave exit | Gu'Tanoth (underground) (2504,9442) ×1 |
| `skavid_cave6` | Cave entrance | Gu'Tanoth (2527,3011) ×1 |
| `darkcaverock` | Rock | Gu'Tanoth (underground) (2503,9465) ×22; Yanille (underground) (2547,9466) ×1; +1 more places |
| `darkcave_escape` | Climbing rope | Gu'Tanoth (underground) (2536,9425) ×1 |
| `cave6exit` | Cave exit | Gu'Tanoth (underground) (2521,9411) ×1 |
| `tobanchest` | Chest | 46 tiles from Feldip Hills (2575,3031) ×1 |
| `tobancave` | Cave entrance | 63 tiles from Gu'Tanoth (2499,2989) ×1 |
| `tobanladderdown` | Ladder | 44 tiles from Feldip Hills (2575,3029) ×1 |
| `watchladderup` | Ladder | Yanille (floor 1) (2549,3111) ×1; 764 tiles from Agility Training Area (floor 1) (2933,4711) ×1 |
| `watchladderdown` | Ladder | Yanille (floor 2) (2549,3111) ×1; 764 tiles from Agility Training Area (floor 2) (2933,4711) ×1 |
| `ogreguardgate1` | City gate | Gu'Tanoth (2550,3028) ×1 |
| `ogreguardgate1right` | City gate | Gu'Tanoth (2549,3028) ×1 |
| `ogreguardgate2` | City gate | Gu'Tanoth (2504,3062) ×1 |
| `ogreguardgate2right` | City gate | Gu'Tanoth (2504,3063) ×1 |
| `tobanblock` | Battlement | Feldip Hills (floor 1) (2567,3021) ×2 |
| `tree_ropeswing4_norope` | Branch | 50 tiles from Yanille (2499,3087) ×1; 747 tiles from Agility Training Area (2883,4687) ×1 |
| `shamanentrance` | Cave entrance | Gu'Tanoth (2504,3037) ×1 |
| `ganothbattlement` | Battlement | 40 tiles from Gu'Tanoth (2507,3011) ×1; Gu'Tanoth (2507,3012) ×1 |
| `shuttanothchest1` | Chest | Gu'Tanoth (2526,3032) ×1 |
| `shuttanothchest2` | Chest | Gu'Tanoth (2511,3024) ×1 |
| `tanothjump1` | Rock | Gu'Tanoth (floor 1) (2530,3026) ×1 |
| `tanothjump2` | Rock | Gu'Tanoth (2531,3029) ×1 |
| `yanilleholein` | Hole | Gu'Tanoth (underground) (2530,9415) ×1 |
| `shamangate` | Gate | Feldip Hills (underground) (2589,9408) ×1 |
| `shamangate2` | Gate | Feldip Hills (underground) (2588,9408) ×1 |
| `enclavecave` | Cave entrance | Wizards' Guild (underground) (2598,9468) ×1 |
| `rock_of_dalgroth` | Rock of Dalgroth | Wizards' Guild (underground) (2590,9449) ×1 |
| `watchleverup` | Lever | Yanille (floor 2) (2543,3115) ×1; 768 tiles from Agility Training Area (floor 2) (2927,4715) ×1 |

## Items the quest checks for or takes

- Coins (`coins`): taken, up to 20 at once
- Death rune (`deathrune`): taken, up to 1 at once
- Dragon bones (`dragon_bones`): taken, up to 1 at once
- Finger nails (`fingernails`): checked
- Gold bar (`gold_bar`): taken, up to 1 at once
- Ground bat bones (`ground_bat_bones`): taken, up to 1 at once
- Vial (`guamjangervial`): taken, up to 1 at once
- Unfinished potion (`guamvial`): taken, up to 1 at once
- Jangerberries (`jangerberries`): taken, up to 1 at once
- Magic ogre potion (`magic_ogre_potion`): taken, up to 1 at once
- Nightshade (`nightshade`): taken, up to 1 at once
- Potion (`ogre_potion`): taken, up to 1 at once
- Ogre relic (`ogrerelic`): checked
- Ogre tooth (`ogretooth`): taken, up to 1 at once
- Crystal (`powering_crystal1`): checked
- Crystal (`powering_crystal2`): checked
- Crystal (`powering_crystal3`): checked
- Crystal (`powering_crystal4`): checked
- Relic part 1 (`relicpart1`): taken, up to 1 at once
- Relic part 2 (`relicpart2`): taken, up to 1 at once
- Relic part 3 (`relicpart3`): taken, up to 1 at once
- Rock cake (`rockcake`): taken, up to 1 at once
- Rope (`rope`): taken, up to 1 at once
- Skavid map (`skavidmap`): checked
- Gold (`stolen_gold`): taken, up to 1 at once
- Toban key (`toban_key`): taken, up to 1 at once
- Vial of water (`vial_water`): taken, up to 1 at once
- Tattered eye patch (`watch_eye_patch`): checked
- Unusual armour (`watchtowerarmour`): checked
- Damaged dagger (`watchtowerdagger`): checked
- Old robe (`watchtowerrobe`): checked
- Spell scroll (`watchtowerspell`): taken, up to 1 at once

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

## Other xp given during the quest

- 31 agility in `[oploc1,loc_2299]`
- 5 agility in `[oploc1,tanothjump1]`
- 4 agility in `[oploc1,yanilleholein]`
- 15300 magic in `[oploc1,watchleverup]`
- 10 herblore in `[opheldu,guamjangervial]`
- 10 herblore in `[label,ogrepotion_add_jangerberries]`
- 10 herblore in `[label,ogrepotion_add_jangerberries]`

