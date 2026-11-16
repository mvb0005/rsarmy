# Regicide

> Generated from `quests/quest_regicide` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%regicide_quest` (complete = `^regicide_complete` = 15) |
| quest points | 3 |
| journal title | Regicide |

## Requirements found in code

- `stat(agility) >= 56` in `[if_button,questlist:regicide]` (quests/quest_regicide/scripts/regicide_journal.rs2)
- `stat(crafting) >= 10` in `[if_button,questlist:regicide]` (quests/quest_regicide/scripts/regicide_journal.rs2)
- `stat(agility) < 45` in `[oploc1,regicide_logbalance3_start]` (quests/quest_regicide/scripts/quest_regicide.rs2)
- `stat(agility) < 56` in `[oploc1,_regicide_cross_over]` (quests/quest_regicide/scripts/quest_regicide.rs2)
- `stat(crafting) < 10` in `[oplocu,regicide_loom]` (quests/quest_regicide/scripts/quest_regicide.rs2)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%regicide_quest = ^regicide_not_started [0]`**

- King Lathas will send word when I can start this quest.
- I can start this quest by speaking to King Lathas in Ardougne Castle.
- This quest has the following requirements:
- Underground Pass
- Level 56 Agility
- Level 10 Crafting

**`%regicide_quest = ^regicide_complete [15]`**

- I have told King Lathas about Tyras's death. He thanked me and gave me lots of gold.
- I have been told my services will continue to be of use and word will be sent at the time.
- QUEST COMPLETE!

**`%regicide_quest > ^regicide_received_message [1]`**

- A courier has given me a message. I have been sent for by King Lathas. I must go to his castle in Ardougne.

**`%regicide_quest = ^regicide_received_message [1]`**

- (no new text)

**`%regicide_quest > ^regicide_spoken_lathas [2]`**

- King Lathas has asked me to re-enter the underground pass. Now that the Well of Voyage is repaired I'm to go to the realm beyond. Once there I must assassinate his brother. I'm told that a group of elves there will assist me.

**`%regicide_quest = ^regicide_spoken_lathas [2]`**

- (no new text)

**`%regicide_quest > ^regicide_spoken_scouts [3]`**

- I have met a elvish scout party, who said I should go see Lord Iorwerth. He can be found at his camp in the north west of the woodland.

**`%regicide_quest = ^regicide_spoken_scouts [3]`**

- (no new text)

**`%regicide_quest > ^regicide_spoken_iorwerth [4]`**

- Lord Iorwerth has offered the help of one of his trackers, who I'm to meet with at a camp Tyras recently abandoned. The abandoned camp is to the south east. Lord Iorwerth asked that I tell him of my findings.

**`%regicide_quest = ^regicide_spoken_iorwerth [4]`**

- (no new text)

**`%regicide_quest > ^regicide_shown_pendant [6]`**

- After proving that I was not a bandit the tracker has offered his help. He has told me to search the west side of the camp for any trace of Tyras's men.

**`%regicide_quest = ^regicide_shown_pendant [6]`**

- (no new text)

**`%regicide_quest = ^regicide_spoken_tracker [5]`**

- Lord Iorwerth has given me his pendant as proof that I am not the intruder that the tracker believes me to be.
- The tracker didn't trust me and asked for some proof that I had been sent by Lord Iorwerth.

**`%regicide_quest > ^regicide_found_footprints [7]`**

- I have found some tracks leading off into the undergrowth but I am unable to follow them.

**`%regicide_quest = ^regicide_found_footprints [7]`**

- (no new text)

**`%regicide_quest > ^regicide_spoken_tracker2 [8]`**

- I asked the tracker about the tracks, he told me of signs to look for and how to pass the dense woodland.

**`%regicide_quest = ^regicide_spoken_tracker2 [8]`**

- (no new text)

**`%regicide_quest > ^regicide_defeated_guard [9]`**

- Pushing my way through the undergrowth I encountered a soldier, one of King Tyras's men I guess.

**`%regicide_quest = ^regicide_defeated_guard [9]`**

- (no new text)

**`%regicide_quest > ^regicide_entered_camp [10]`**

- I have found the camp of King Tyras hidden in the woods The king is in his tent and is well guarded. I should go and tell Lord Iorwerth what I've found out.

**`%regicide_quest = ^regicide_entered_camp [10]`**

- (no new text)

**`%regicide_quest > ^regicide_spoken_iorwerth2 [11]`**

- Lord Iorwerth has given me a book. It may be of help. The book talks of things that go bang.
- The bomb was quite hard to make but I have it now. Now I just need a way to give Tyras my gift.

**`%regicide_quest = ^regicide_spoken_iorwerth2 [11]`**

- Lord Iorwerth has given me a book. It may be of help. The book talks of things that go bang but I don't know about this... I need to talk to a chemist.
- The chemist read the book and told me I need to make Naphta, Quicklime and Brimstone. The Chemist can remind me how to make these things.

**`%regicide_quest > ^regicide_killed_tyras [12]`**

- The catapult provided a great way to deliver my gift to King Tyras and no one is any the wiser it was me. I should tell Lord Iorwerth then return to King Lathas.

**`%regicide_quest = ^regicide_killed_tyras [12]`**

- (no new text)

**`%regicide_quest > ^regicide_reported_iorwerth [13]`**

- Lord Iorwerth has given me a message to carry to King Lathas. He also mentioned a pass over the mountains.

**`%regicide_quest = ^regicide_reported_iorwerth [13]`**

- (no new text)

**`%regicide_quest > ^regicide_spoken_arianwyn [14]`**

- (no new text)

**`%regicide_quest = ^regicide_spoken_arianwyn [14]`**

- When returning home I met an elf who showed me the truth of who's side I really was on. I'm sure I'll be seeing him again.

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^regicide_not_started` | 0 |
| `^regicide_received_message` | 1 |
| `^regicide_spoken_lathas` | 2 |
| `^regicide_spoken_scouts` | 3 |
| `^regicide_spoken_iorwerth` | 4 |
| `^regicide_spoken_tracker` | 5 |
| `^regicide_shown_pendant` | 6 |
| `^regicide_found_footprints` | 7 |
| `^regicide_spoken_tracker2` | 8 |
| `^regicide_defeated_guard` | 9 |
| `^regicide_entered_camp` | 10 |
| `^regicide_spoken_iorwerth2` | 11 |
| `^regicide_killed_tyras` | 12 |
| `^regicide_reported_iorwerth` | 13 |
| `^regicide_spoken_arianwyn` | 14 |
| `^regicide_koftik_food` | 0 |
| `^regicide_down_well` | 1 |
| `^regicide_seen_guard` | 2 |
| `^regicide_given_rabbit` | 3 |
| `^regicide_chemist_chat` | 5 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `caveguide6` | Koftik | hide | 1195 tiles from Lighthouse (floor 1) (2012,4713) ×1 |
| `regicide_general_hining` | General Hining | hide | Tyras Camp (2187,3149) ×1 |
| `regicide_tyras_camp_guard` | Tyras guard | 110 | Tyras Camp (2188,3171) ×1 |
| `regicide_tyras_guard` | Tyras guard | 110 | Tyras Camp (2182,3147) ×4 |
| `regicide_tyras_camp_tent_guard` | Tyras guard | hide | Tyras Camp (2185,3144) ×1 |
| `regicide_kings_messenger` | Kings messenger | hide | not placed in maps (script-spawned) |
| `elf_city_guard` | Elven city guard | hide | 52 tiles from Arandar (2299,3329) ×1; Tirannwn (2242,3269) ×1 |
| `regicidegeneralshopkeeper` | Quartermaster | hide | Tyras Camp (2194,3140) ×1 |
| `lord_iorwerth` | Lord Iorwerth | hide | Elf Camp (2205,3252) ×1 |
| `regicide_old_camp_tracker` | Elf Tracker | hide | Isafdar (2257,3149) ×1 |
| `regicide_tyras_lazy_guard` | Tyras guard | hide | Tyras Camp (2181,3184) ×1 |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `overpass_gate_left` | Huge Gate | 58 tiles from Arandar (2384,3334) ×1 |
| `overpass_gate_right` | Huge Gate | 59 tiles from Arandar (2386,3334) ×1 |
| `regicide_fractionalizing_still` | Fractionalizing still | Rimmington (2927,3212) ×1 |
| `elf_city_gate_left` | City Gate | 56 tiles from Arandar (2295,3330) ×1; Tirannwn (2243,3274) ×1 |
| `elf_city_gate_right` | City Gate | 55 tiles from Arandar (2295,3328) ×1; Tirannwn (2241,3274) ×1 |
| `regicide_voyage_temple_well1` | Well | 1195 tiles from Lighthouse (floor 1) (2008,4711) ×1 |
| `regicide_voyage_temple_well2` | Well | 74 tiles from Arandar (underground) (2341,9622) ×1 |
| `regicide_voyage_temple_entrance` | Cave entrance | 75 tiles from Isafdar (2313,3215) ×1 |
| `regicide_voyage_temple_exit` | Cave Exit | 78 tiles from Arandar (underground) (2312,9623) ×1 |
| `regicide_trap_woodspring` | Sticks | Isafdar (2235,3181) ×2; Tyras Camp (2200,3169) ×1; +5 more places |
| `regicide_trap_tripwire` | Tripwire | Tyras Camp (2215,3154) ×1; 40 tiles from Isafdar (2220,3153) ×1; +5 more places |
| `regicide_pitfall_corner` | Leaves | Isafdar (2208,3202) ×12; Tirannwn (2276,3261) ×4 |
| `regicide_pitfall_side` | Leaves | Isafdar (2208,3203) ×12; Tirannwn (2276,3262) ×4 |
| `regicide_trap_hand_holds` | Protruding rocks | 47 tiles from Arandar (underground) (2313,9657) ×2; 40 tiles from Arandar (underground) (2336,9656) ×2; +8 more places |
| `regicide_logbalance1_start` | Log balance | Elf Camp (floor 1) (2197,3237) ×2 |
| `regicide_logbalance2_start` | Log balance | Tirannwn (floor 1) (2259,3250) ×2 |
| `regicide_logbalance3_start` | Log balance | 58 tiles from Tirannwn (floor 1) (2290,3233) ×1; 55 tiles from Tirannwn (floor 1) (2290,3238) ×1 |
| `regicide_old_camp_footprints` | Tracks | Isafdar (2240,3150) ×2 |
| `regicide_catapult` | Catapult | Tyras Camp (2185,3183) ×1; 941 tiles from Frozen Waste Plateau (2313,4591) ×1 |
| `regicide_tent_door` | Tent flap | Tyras Camp (2186,3144) ×1 |
| `regicide_tar_collection` | Tar | Poison Waste (2262,3127) ×3 |
| `regicide_loom` | Loom | Elf Camp (2198,3249) ×1 |
| `regicide_furnace` | Small furnace | Tyras Camp (2193,3146) ×1; 909 tiles from Frozen Waste Plateau (2320,4553) ×1 |

## Items the quest checks for or takes

- Ball of wool (`ball_of_wool`): taken, up to 4 at once
- Coal (`coal`): taken, up to 1 at once
- Cooked rabbit (`cooked_rabbit`): taken, up to 1 at once
- Limestone (`limestone`): taken, up to 1 at once
- Pot (`pot_empty`): taken, up to 1 at once
- Barrel (`regicide_barrel_empty`): taken, up to 1 at once
- Barrel bomb (`regicide_barrel_lid`): taken, up to 1 at once
- Barrel bomb (`regicide_barrel_lid_fused`): taken, up to 1 at once
- Barrel of naphtha (`regicide_barrel_naphtha`): taken, up to 1 at once
- Naphtha mix (`regicide_barrel_naphtha_quicklime_mix`): taken, up to 1 at once
- Naphtha mix (`regicide_barrel_naphtha_sulphar_mix`): taken, up to 1 at once
- Barrel of coal-tar (`regicide_barrel_tar`): taken, up to 1 at once
- Cloth (`regicide_cloth`): taken, up to 1 at once
- Crystal pendant (`regicide_crystal_pendant`): checked
- Iorwerths message (`regicide_iorwerth_message`): checked
- Quicklime (`regicide_quicklime`): taken, up to 1 at once
- Pot of quicklime (`regicide_quicklime_dust`): taken, up to 1 at once
- Ground sulphur (`regicide_sulphar_dust`): taken, up to 1 at once
- Clue scroll (`trail_clue_hard_riddle018`): checked
- Puzzle box (`trail_clue_hard_riddle018_puzzlebox`): taken, up to 1 at once

## Rewards (quest-complete block)

- 13750 agility xp
- 15000 × Coins

