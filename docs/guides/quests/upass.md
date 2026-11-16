# Underground Pass

> Generated from `quests/quest_upass` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `1` (complete = `^upass_complete` = 10) |
| quest points | 5 |
| journal title | ? |

## Requirements found in code

- `stat(thieving) < 50` in `[oploc1,cave_railings5]` (quests/quest_upass/scripts/quest_upass.rs2)
- reads other quests' progress: [biohazard](biohazard.md), [regicide](regicide.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`always`**

- Underground Pass

**`%upass = ^upass_complete [10]`**

- I have informed King Lathas that I have destroyed Iban.
- He told me that he would send magi to restore the well.
- QUEST COMPLETE!

**`%upass = ^upass_not_started [0]`**

- I can start this quest by speaking to King Lathas who is in East Ardougne.
- King Lathas asked me to meet a tracker named Koftik. He can be found by a cave entrance in far West Ardougne.

**`%upass = ^upass_spoken_koftik [1]`**

- I have met Koftik. He fears these caves, but he agreed to help. He said to meet him at the bridge inside the cave.
- I have met Koftik at an underground river where there is a drawbridge. But it's held up by ropes and pulleys. Koftik found a damp cloth amongst the charred remains of some arrows.
- I managed to cross the bridge by shooting the stay rope with a burning arrow. I guess the only way now is onwards.

**`%upass = ^upass_passed_bridge [2]`**

- I must work my way deeper into these caverns.
- I have found a journal, it tells of a well that I must enter, but it's blocked due to too much holy energy in the area.
- After destroying four orbs I was able to climb down a well.

**`%upass = ^upass_entered_second_area [3]`**

- Something is watching me, I'm starting to understand Koftik's fear.
- Something is watching me, I'm starting to understand
- Koftik's fear.

**`%upass = ^upass_killed_unicorn [4]`**

- I have found yet another well. Upon it an inscription says that I must 'feed' it three crests and a creature's remains.

**`%upass = ^upass_entered_main_area [5]`**

- After 'feeding' crests and a horn to the well I was able to pass through the double doors that lead to a huge cavern.
- Maybe I should do a little exploration down here.
- I have seen Koftik again, I fear for his sanity. In his raving he did mention dwarfs that live in the south of this cavern.

**`%upass = ^upass_spoken_nilhoof [6]`**

- I have met some dwarfs living here, the group leader said to seek Iban's advisor: a witch living on a platform above.
- After distracting the witch with her cat I was able to steal a doll and a book. The book may give some clues.
- The book tells of four elements that brought Iban back from the dead:
- Flesh
- Blood
- Shadow
- Conscience

**`(%upass = ^upass_found_doll [7]) \| (%upass = ^upass_confronted_iban [8])`**

- Having burned Iban's tomb, I was able to collect some of his ashes. I rubbed some of the ash into the doll.
- I killed the huge blood-drinking spider, Kalrag. As it died I managed to smear some of its fluids onto the doll.
- Collecting Shadow was tough, but after defeating 3 demons I was able to open a chest. The doll now has Iban's shadow.
- After searching some cages I found some dove bones. Crushing these over the doll imbued it with Iban's conscience
- I have completed the doll, all that remains is to face Iban.
- Even with the doll, how do I kill something that's dead?

**`%upass = ^upass_defeated_iban [9]`**

- Throwing Iban's doll into the Well of the Damned, I sent him to meet his god. Knowing how forgiving Zamorak is, I doubt I'll be seeing anything from him again.
- I must report back to the king and tell him about all this.

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^upass_not_started` | 0 |
| `^upass_spoken_koftik` | 1 |
| `^upass_passed_bridge` | 2 |
| `^upass_entered_second_area` | 3 |
| `^upass_killed_unicorn` | 4 |
| `^upass_entered_main_area` | 5 |
| `^upass_spoken_nilhoof` | 6 |
| `^upass_found_doll` | 7 |
| `^upass_confronted_iban` | 8 |
| `^upass_defeated_iban` | 9 |
| `^upass_blood_on_doll` | 1 |
| `^upass_dove_on_doll` | 2 |
| `^upass_ashes_on_doll` | 3 |
| `^upass_shadow_on_doll` | 4 |
| `^upass_orb1_bit` | 5 |
| `^upass_orb2_bit` | 6 |
| `^upass_orb3_bit` | 7 |
| `^upass_orb4_bit` | 8 |
| `^upass_dropped_cat` | 9 |
| `^upass_read_journal_of_randas` | 10 |
| `^upass_started_bit` | 11 |
| `^upass_searched_area2_crate` | 12 |
| `^upass_spoken_jerro` | 13 |
| `^upass_thrown_jerro_badge` | 14 |
| `^upass_thrown_carl_badge` | 15 |
| `^upass_thrown_harry_badge` | 16 |
| `^upass_koftik_gone_insane` | 17 |
| `^upass_thrown_unicorn_horn` | 18 |
| `^upass_read_history` | 19 |
| `^upass_read_well_inscription` | 20 |
| `^upass_poured_brew` | 21 |
| `^upass_grid_col1` | 0_38_151_43_9 |
| `^upass_grid_col3` | 0_38_151_39_9 |
| `^upass_grid_col5` | 0_38_151_35_9 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `cavewitchcat` | Witches cat | hide | 1046 tiles from Lighthouse (floor 1) (2131,4602) ×1 |
| `cavewitch` | Kardia | hide | 1004 tiles from Lighthouse (floor 1) (2155,4566) ×1 |
| `boulder_upass` | Boulder | hide | 62 tiles from Observatory (underground) (2396,9595) ×1 |
| `upassdwarf2` | Klank | hide | 109 tiles from Arandar (underground) (2323,9804) ×1 |
| `caveguide1` | Koftik | hide | Underground Pass (2436,3315) ×1 |
| `caveguide2` | Koftik | hide | Underground Pass (underground) (2449,9716) ×1 |
| `caveguide3` | Koftik | hide | 50 tiles from Underground Pass (underground) (2479,9679) ×1 |
| `caveguide4` | Koftik | hide | not placed in maps (script-spawned) |
| `caveguide5` | Koftik | hide | 56 tiles from Observatory (underground) (2443,9607) ×1 |
| `ibanmonk` | Iban disciple | 13 | 1081 tiles from Lighthouse (floor 1) (2149,4646) ×3; 1083 tiles from Lighthouse (floor 1) (2150,4648) ×2; 1189 tiles from Lighthouse (floor 1) (2021,4710) ×2; 1190 tiles from Lighthouse (floor 1) (2022,4712) ×2; +16 more places |
| `upassdwarf3` | Kamen | hide | 104 tiles from Arandar (underground) (2325,9799) ×1 |
| `upass_paladin1` | Sir Jerro | 62 | Underground Pass (underground) (2424,9721) ×1 |
| `upassdwarf1` | Nilhoof | hide | 112 tiles from Arandar (underground) (2315,9806) ×1 |
| `upass_paladin3` | Sir Harry | 62 | Underground Pass (underground) (2426,9718) ×1 |
| `upass_paladin2` | Sir Carl | 62 | Underground Pass (underground) (2422,9718) ×1 |
| `cave_slave1` | Slave | hide | 67 tiles from Arandar (underground) (2392,9653) ×1 |
| `cave_slave2` | Slave | hide | 63 tiles from Arandar (underground) (2392,9659) ×1; 66 tiles from Arandar (underground) (2394,9658) ×1 |
| `cave_slave3` | Slave | hide | 62 tiles from Arandar (underground) (2389,9658) ×1 |
| `cave_slave4` | Slave | hide | 63 tiles from Arandar (underground) (2387,9653) ×1 |
| `cave_slave5` | Slave | hide | 57 tiles from Arandar (underground) (2384,9659) ×1; 59 tiles from Arandar (underground) (2385,9657) ×1 |
| `cave_slave6` | Slave | hide | 58 tiles from Arandar (underground) (2381,9654) ×1; 60 tiles from Arandar (underground) (2382,9653) ×1 |
| `cave_slave7` | Slave | hide | 54 tiles from Arandar (underground) (2380,9659) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `portcullis_lever_up` | Lever | 48 tiles from Underground Pass (underground) (2466,9672) ×1 |
| `upass_grilltrap_hand_holds` | Protruding rocks | 45 tiles from Observatory (underground) (2395,9559) ×2; 44 tiles from Observatory (underground) (2396,9559) ×2 |
| `cavewitch_door` | Door | 1003 tiles from Lighthouse (floor 1) (2158,4566) ×1 |
| `upass_witchwindow` | Window | 1002 tiles from Lighthouse (floor 1) (2158,4565) ×1 |
| `cavewitchchest` | Chest | 1001 tiles from Lighthouse (floor 1) (2157,4564) ×1 |
| `cavewitchchestopen` | Chest | script-spawned or not placed |
| `upass_caveentrance2` | Cave entrance | Underground Pass (2433,3313) ×1 |
| `cave_exit_upass` | Underground Pass Exit | West Ardougne (underground) (2496,9713) ×1 |
| `cave_well` | Well | 49 tiles from Underground Pass (underground) (2416,9674) ×1 |
| `mudpile_upass` | Rockpile | 57 tiles from Underground Pass (underground) (2423,9661) ×1 |
| `caveorb_vis` | Orb of Light | 50 tiles from Arandar (underground) (2382,9668) ×1 |
| `cavefood1` | Crate | 62 tiles from Underground Pass (underground) (2417,9658) ×1 |
| `upass_mud` | Mud | 70 tiles from Arandar (underground) (2393,9650) ×1 |
| `cave_railings2` | Cage | 57 tiles from Arandar (underground) (2381,9655) ×2; 64 tiles from Arandar (underground) (2390,9655) ×2; +6 more places |
| `cave_railings5` | Cage | 86 tiles from Arandar (underground) (2380,9619) ×1; 77 tiles from Observatory (underground) (2404,9620) ×1 |
| `cave_railings3` | Cage | 69 tiles from Observatory (underground) (2396,9605) ×2; 68 tiles from Observatory (underground) (2398,9605) ×1 |
| `unicorncage_destroyed_upass` | Smashed cage | 86 tiles from Observatory (underground) (2371,9603) ×1 |
| `upass_unicorn_doorr` | Tunnel | 43 tiles from Arandar (underground) (2370,9665) ×1; 87 tiles from Observatory (underground) (2376,9611) ×1; +1 more places |
| `upass_unicorn_doorl` | Tunnel | 43 tiles from Arandar (underground) (2371,9665) ×1; 88 tiles from Observatory (underground) (2375,9611) ×1; +1 more places |
| `bloodwell_upass` | Well | Arandar (underground) (2373,9718) ×1 |
| `cavetempledoor2l` | Door | Arandar (underground) (2368,9717) ×1; 1134 tiles from Frozen Waste Plateau (floor 1) (2174,4726) ×1 |
| `cavetempledoor2r` | Door | Arandar (underground) (2368,9719) ×1; 1133 tiles from Frozen Waste Plateau (floor 1) (2174,4724) ×1 |
| `cavewalltunnel_upass_down` | Cave Stairs | 986 tiles from Lighthouse (floor 1) (2150,4545) ×1; 1172 tiles from Lighthouse (floor 1) (2112,4729) ×1 |
| `cavewalltunnel_upass_up` | Cave Stairs | 97 tiles from Arandar (underground) (2336,9793) ×1; 100 tiles from Gnome Ball Field (underground) (2304,9915) ×1 |
| `upassdwarfbrewbarrel` | Barrel | 103 tiles from Arandar (underground) (2327,9799) ×1 |
| `upass_cage_dummy` | Cage | 1139 tiles from Lighthouse (floor 1) (2134,4702) ×1 |
| `upass_cage_dummy_dummy` | Cage | 1136 tiles from Lighthouse (floor 1) (2122,4695) ×2; 1149 tiles from Lighthouse (floor 1) (2120,4708) ×1; +12 more places |
| `upassshutchest1` | Chest | 1022 tiles from Lighthouse (floor 1) (2136,4578) ×1 |
| `upass_templedoor_closed_right` | Door | 1085 tiles from Lighthouse (floor 1) (2143,4648) ×1; 1193 tiles from Lighthouse (floor 1) (2015,4712) ×1 |
| `upass_templedoor_closed_left` | Door | 1084 tiles from Lighthouse (floor 1) (2143,4647) ×1; 1192 tiles from Lighthouse (floor 1) (2015,4711) ×1 |
| `cave_temple_altar` | Well | 1086 tiles from Lighthouse (floor 1) (2136,4647) ×1 |
| `upass_last_out` | Cave | 56 tiles from Observatory (underground) (2438,9607) ×1 |
| `stone_tablet1_upass` | Stone tablet | Underground Pass (underground) (2480,9721) ×1 |
| `stone_tablet2_upass` | Stone tablet | Underground Pass (underground) (2458,9701) ×1 |
| `stone_tablet3_upass` | Stone tablet | Underground Pass (underground) (2438,9682) ×1 |
| `stone_tablet4_upass` | Stone tablet | 48 tiles from Underground Pass (underground) (2422,9671) ×1 |
| `stone_tablet5_upass` | Stone tablet | 86 tiles from Tree Gnome Stronghold (underground) (2360,9807) ×1 |
| `oldbridge_guiderope` | Guide rope | Underground Pass (underground) (2443,9718) ×1 |
| `upass_lever_up` | Lever | Underground Pass (underground) (2436,9716) ×1 |
| `rockslide2_obstacle_upass` | Rockslide | Underground Pass (underground) (2458,9712) ×7; 65 tiles from Underground Pass (underground) (2448,9650) ×1; +7 more places |
| `upass_swampbubbles1` | Swamp | Underground Pass (underground) (2433,9690) ×25; 73 tiles from Haunted Woods (3634,3518) ×2; +16 more places |
| `caverockpile` | Pile of rocks | 64 tiles from Underground Pass (underground) (2443,9651) ×1 |
| `upass_pipe5` | Obstacle pipe | Underground Pass (underground) (2451,9692) ×1 |
| `upass_pipe4` | Obstacle pipe | Underground Pass (underground) (2451,9689) ×1 |
| `obstical_rockswing_middle` | Rock | Underground Pass (underground) (2462,9700) ×2; Underground Pass (underground) (floor 1) (2463,9691) ×1 |
| `loc_2276` | Rock | Underground Pass (underground) (floor 1) (2460,9699) ×2; Underground Pass (underground) (2460,9699) ×1 |
| `loc_2274` | Rope swing | Underground Pass (underground) (2461,9692) ×1 |
| `upass_speartrap` | Odd markings | Underground Pass (underground) (2440,9677) ×2; 42 tiles from Underground Pass (underground) (2430,9675) ×1; +2 more places |
| `upass_double_springtrap_trigger` | Flat rock | Underground Pass (underground) (2406,9719) ×4; 56 tiles from Arandar (underground) (2393,9676) ×1; +5 more places |
| `upass_logtrap_trigger` | Flat rock | 50 tiles from Arandar (underground) (2382,9668) ×1 |
| `upass_ledge` | ledge | 62 tiles from Arandar (underground) (floor 1) (2374,9643) ×2; 66 tiles from Arandar (underground) (floor 1) (2374,9639) ×1; +3 more places |
| `walkway_upass_narrow_mid_top` | Stone bridge | 73 tiles from Arandar (underground) (floor 1) (2380,9634) ×1; 80 tiles from Arandar (underground) (floor 1) (2387,9631) ×1; +5 more places |
| `upass_pipe6` | Obstacle pipe | 74 tiles from Observatory (underground) (2388,9605) ×1; 60 tiles from Observatory (underground) (2413,9605) ×1; +1 more places |
| `bridgecollapsed1` | Bridge | 1038 tiles from Lighthouse (floor 1) (2127,4592) ×1; 1028 tiles from Lighthouse (floor 1) (2136,4584) ×1; +13 more places |
| `bridgecollapsed2` | Bridge | 1031 tiles from Lighthouse (floor 1) (2123,4582) ×1; 1015 tiles from Lighthouse (floor 1) (2126,4566) ×1; +13 more places |

## Items the quest checks for or takes

- Adamnt fire arrows (`adamant_litarrow`): checked
- Adamnt fire arrows (`adamant_unlitarrow`): checked
- Bucket (`bucket_empty`): taken, up to 1 at once
- Unicorn horn (`cave_unicorn_horn`): taken, up to 1 at once
- Orb of light (`caveorb1`): checked
- Orb of light (`caveorb2`): checked
- Orb of light (`caveorb3`): checked
- Orb of light (`caveorb4`): checked
- Piece of railing (`caverailing`): checked
- Witches cat (`cavewitchcat`): taken, up to 1 at once
- Coins (`coins`): taken, up to 5000 at once
- Damp cloth (`damp_cloth`): taken, up to 1 at once
- Amulet of doomion (`doomion_amulet`): taken, up to 1 at once
- Amulet of holthion (`holthion_amulet`): taken, up to 1 at once
- Doll of iban (`ibandoll`): taken, up to 1 at once
- Iban's ashes (`ibans_ashes`): taken, up to 1 at once
- Iban's dove (`ibansdove`): taken, up to 1 at once
- Iban's shadow (`ibansshadow`): taken, up to 1 at once
- Iron fire arrows (`iron_litarrow`): checked
- Iron fire arrows (`iron_unlitarrow`): checked
- Klank's gauntlets (`klanks_gauntlets`): checked
- Lit arrows (`litarrow`): checked
- Mithril fire arrows (`mithril_litarrow`): checked
- Mithril fire arrows (`mithril_unlitarrow`): checked
- History of iban (`old_journal`): checked
- Amulet of othanian (`othainian_amulet`): taken, up to 1 at once
- Paladin's badge (`paladinbadge1`): taken, up to 1 at once
- Paladin's badge (`paladinbadge2`): taken, up to 1 at once
- Paladin's badge (`paladinbadge3`): taken, up to 1 at once
- Rope (`rope`): taken, up to 1 at once
- Rune fire arrows (`rune_litarrow`): checked
- Rune fire arrows (`rune_unlitarrow`): checked
- Steel fire arrows (`steel_litarrow`): checked
- Steel fire arrows (`steel_unlitarrow`): checked
- Tinderbox (`tinderbox`): checked
- Unlit arrows (`unlitarrow`): checked
- Dwarf brew (`upassdwarfbrew`): taken, up to 1 at once

## Rewards (quest-complete block)

- 3000 agility xp
- 3000 attack xp

## Other xp given during the quest

- 3 thieving in `[oploc1,cave_railings2]`
- 3 thieving in `[oploc1,cave_railings5]`
- 3 agility in `[oploc1,upass_pipe4]`
- 0 agility in `[oploc1,walkway_upass_narrow_mid_top]`
- 3 agility in `[oploc1,upass_pipe6]`

