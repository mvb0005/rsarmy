# Legends Quest

> Generated from `quests/quest_legends` by `bots/tools/gen-guides.py`. Do not hand-edit.

| | |
|---|---|
| progress varp | `%legendsquest` (complete = `^legends_complete` = 75) |
| quest points | 4 |
| journal title | The Legends Quest |

## Requirements found in code

- `stat(magic) >= 56` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(mining) >= 52` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(agility) >= 50` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(crafting) >= 50` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(smithing) >= 50` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(strength) >= 50` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(thieving) >= 50` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(woodcutting) >= 50` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(herblore) >= 45` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(prayer) >= 42` in `[if_button,questlist:legends]` (quests/quest_legends/scripts/legends_journal.rs2)
- `stat(agility) < 50` in `[label,legends_search_rocks]` (quests/quest_legends/scripts/quest_legends.rs2)
- `stat(thieving) < 50` in `[label,search_outer_ancient_gate]` (quests/quest_legends/scripts/quest_legends.rs2)
- `stat(strength) < 50` in `[label,open_inner_ancient_gate]` (quests/quest_legends/scripts/quest_legends.rs2)
- `stat(mining) < 52` in `[oploc1,_boulder_legends]` (quests/quest_legends/scripts/quest_legends.rs2)
- `stat(herblore) < 45` in `[oplocu,fertilesoil]` (quests/quest_legends/scripts/quest_legends.rs2)
- `stat(woodcutting) < 50` in `[oplocu,fertilesoil]` (quests/quest_legends/scripts/quest_legends.rs2)
- `stat(smithing) < 50` in `[label,make_golden_bowl]` (quests/quest_legends/scripts/quest_legends.rs2)
- `stat(crafting) < 50` in `[oplocu,furnace_legendsquest]` (quests/quest_legends/scripts/quest_legends.rs2)
- `stat(prayer) < 42` in `[label,gujuo_bless_bowl]` (quests/quest_legends/scripts/gujuo.rs2)
- `stat(magic) < 10` in `[if_button,book4:com_1]` (quests/quest_legends/scripts/book_of_binding.rs2)
- `stat(prayer) < 10` in `[if_button,book4:com_1]` (quests/quest_legends/scripts/book_of_binding.rs2)
- reads other quests' progress: [waterfall](waterfall.md), [hero](hero.md), [zombiequeen](zombiequeen.md), [crest](crest.md) (often a prerequisite; check the journal)

## Journal by stage

What the quest journal adds at each value of the progress varp (lines repeated from earlier stages are dropped; inventory-dependent variants are merged).

**`%legendsquest = ^legends_complete [75]`**

- Radimus Erkle asked me to go to map the Kharazi Jungle. In addition, he asked me to meet with the tribe of the Kharazi Jungle and return with some sort of gift or token to display in the Legends Guild.
- Once I'd mapped the jungle I met up with a Kharazi tribe member called Gujuo, he told me that his tribe was scattered throughout the jungle. He asked me to make a new Yommi tree totem pole in order to gather the peoples of the Kharazi tribe together.
- In the process of getting a Yommi tree, I released a Shaman from being possessed by a Demon called Nezikchened. I managed to slay the demon eventually but he kept reappearing!
- I eventually managed to slay the demon and replace the evil totem pole with a good one. Gujuo managed to call all of his people together and they rewarded me for my efforts with a gilded totem pole which is now on display in the Legends Guild for all to see.
- Radimus Erkle granted me access to the Legends' Guild facilities.
- QUEST COMPLETE!

**`%legendsquest = ^legends_not_started [0]`**

- I can start this quest by speaking to Radimus Erkle in the
- Legends Guild, North East of Ardougne.
- To start this quest I need to complete the following:-
- 'Heroes Quest'
- 'Family Crest Quest'
- 'Shilo Village Quest'
- 'Underground Pass Quest'
- 'Waterfall Quest'
- And gain a total of 107 quest points.
- I have all required quests and quest points.
- To complete this quest I need:-
- Level 56 magic
- Level 52 mining
- Level 50 agility
- Level 50 crafting
- Level 50 smithing
- Level 50 strength
- Level 50 thieving
- Level 50 woodcutting
- Level 45 herblore
- Level 42 prayer
- I have all the necessary skills to complete this quest

**`%legendsquest >= ^legends_swung_bullroarer [4]`**

- Radimus Erkle asked me to map the Kharazi jungle and bring back a gift to display in the Legends Guild.

**`otherwise`**

- (no new text)

**`%legendsquest >= ^legends_mapped_jungle [2]`**

- I have mapped the Kharazi Jungle for Radimus Erkle.

**`otherwise`**

- To get in to the Kharazi Jungle I'll need-:
- An axe.
- A machette.
- The Radimus notes.
- To map the Kharazi Jungle I'll need:-.
- Papyrus
- Charcoal

**`%legendsquest >= ^legends_swung_bullroarer [4]`**

- A local forester took a copy of my Kharazi map and in return I got a bullroarer which I used to attract 'Gujuo'.

**`%legendsquest = ^legends_got_bullroarer [3]`**

- A local forester took a copy of my Kharazi map and in return I got a bullroarer which may attract a native.

**`%legendsquest = ^legends_mapped_jungle [2]`**

- I need to make friends with a native and bring back a gift which can be displayed in the Legends Guild.

**`%legendsquest > ^legends_accepted_rescue_ungadulu [5]`**

- I agreed to help Gujuo by freeing a Shaman. The shaman is in some caves in North West Kharazi.

**`%legendsquest = ^legends_accepted_rescue_ungadulu [5]`**

- I agreed to help Gujuo by releasing a Shaman who is being held in some caves in North West Kharazi.

**`%legendsquest = ^legends_swung_bullroarer [4]`**

- I've met 'Gujuo', a Kharazi Jungle native. Perhaps I can make friends with him?

**`%legendsquest = ^legends_got_bullroarer [3]`**

- (no new text)

**`%legendsquest >= ^legends_spoke_ungadulu [7]`**

- The Shaman Ungadulu is trapped in a flaming octagon.

**`%legendsquest = ^legends_found_entrance [6]`**

- I need to get some Yommi tree seeds from Ungadulu.

**`%legendsquest > ^legends_spoke_ungadulu [7]`**

- Ungadulu acted strange and mentioned sacred water.

**`%legendsquest = ^legends_spoke_ungadulu [7]`**

- Ungadulu is acting weird and talking a lot of nonsense, perhaps someone else can help me understand what he's talking about.

**`%legendsquest >= ^legends_summoned_nezikchened_fire [11]`**

- I used sacred water on flames to get into octagon.

**`%legendsquest >= ^legends_filled_bowl [10]`**

- Gujuo said I need a blessed vessel of sun metal.

**`%legendsquest = ^legends_asked_gujuo_holy_water [8]`**

- I have a blessed golden bowl, now I need some sacred water.
- I have a golden bowl, now it needs to be blessed.
- Gujuo mentioned a blessed vessel made from metal of the sun. Perhaps I can get some sacred water with this?

**`%legendsquest >= ^legends_summoned_nezikchened_fire [11]`**

- I used the book of binding on Ungadulu and a demon called Nezikchened appeared. I think that Ungadulu is possessed by this demon.

**`%legendsquest = ^legends_filled_bowl [10]`**

- I have some sacred water. Ungadulu mentioned that it may help me to get closer to him. I need get some Yommi tree seeds from Ungadulu.
- I found a 'book of binding' which may give some clue as to how I can release Ungadulu.

**`%legendsquest >= ^legends_defeated_nezikchened_fire [12]`**

- I used the book of binding to force the demon
- Nezikchened out of Ungadulu. I then slew the demon.

**`%legendsquest >= ^legends_summoned_nezikchened_fire [11]`**

- I need to release Ungadulu so that I can get some Yommi tree seeds from him.

**`%legendsquest >= ^legends_water_pool_dried_up [14]`**

- Ungadulu studies supernatural spirits!
- I used sacred water to germinate the Yommi tree seeds that Ungadulu gave me.

**`%legendsquest = ^legends_germinated_seeds [13]`**

- I have some germinated Yommi tree seeds. I just need to plant them now in some fertile soil.

**`%legendsquest = ^legends_defeated_nezikchened_fire [12]`**

- I have some Yommi tree seeds from Ungadulu. I need to germinate them with sacred water before planting them in fertile soil.
- I need to get some Yommi tree seeds from Ungadulu now that I have released him from his possession.

**`%legendsquest >= ^legends_enter_lower_dungeon [16]`**

- Gujuo said the sacred water source is in the Viyeldi caves.
- I had to make a bravery potion in order to enter the caves. The Viyeldi caves are under the caves where
- Ungadulu is.

**`%legendsquest = ^legends_talk_gujuo_pool [15]`**

- I have made a bravery potion in order to enter the caves.
- I need to find the Viyeldi caves and the source of the sacred water.
- I need to make the bravery potion using the Snake weed and Ardrigal I have.
- Gujuo said the Viyeldi caves might be the source of the sacred water. I need to make a bravery potion before I can enter.
- I need to collect:-
- I have snake weed.
- Snake weed
- I have Ardrigal.
- Ardrigal.

**`%legendsquest = ^legends_water_pool_dried_up [14]`**

- I need to get some more sacred water in order for the Yommi tree to grow.

**`%legendsquest = ^legends_crystal_pieces_smelted [17]`**

- I fixed chunks of crystal into dragon heart shape.

**`%legendsquest = ^legends_enter_lower_dungeon [16]`**

- I'm able to access the Viyeldi Caves. I need to find the source of sacred water, which may be protected.
- I've found some crystals, perhaps these will help?
- I've found a crystal, perhaps this will help?
- I've place some crystal chunks in a lava furnace.
- I've placed a crystal chunk in a lava furnace.

**`%legendsquest = ^legends_heart_in_recess [18]`**

- I made a glowing dragon heart stone from chunks of crystal which gave me access to a strange cave.

**`%legendsquest = ^legends_crystal_pieces_smelted [17]`**

- I have a glowing dragon heart crystal which might help me to gain access to the sacred water.
- I have a Dragon heart crystal which might help me to gain access to the sacred water.
- I've lost the dragon heart crystal. I should try to get more crystal chunks and make another dragon heart.
- I need to find the source of the sacred water.

**`%legendsquest = ^legends_pushed_boulder [19]`**

- A strange spirit seems to be guarding the sacred water.

**`%legendsquest = ^legends_heart_in_recess [18]`**

- I need to find the source of the sacred water and collect some so I can grow a Yommi tree.

**`%legendsquest >= ^legends_defeated_nezikchened_water [22] & testbit(%legends_bits, ^legends_killed_viyeldi [29]) = ^false [0]`**

- The spirit Echnid Zeikin gave me a dagger and asked me to kill Viyeldi. The Spirit turned out to be a demon in disguise. I wasn't tricked, though and I defeated the demon with Ungadulu's help.

**`%legendsquest >= ^legends_received_dagger [20]`**

- The spirit gave me a dagger and said I have to kill Viyeldi with it if I want to get some sacred water.

**`%legendsquest = ^legends_received_dagger [20] & testbit(%legends_bits, ^legends_killed_viyeldi [29]) = ^true [1]`**

- I killed Viyeldi with the black dagger and I returned it to the spirit, but it turned into the demon.
- I guess I'm going to have to defeat this demon.
- I've killed Viyeldi with a dagger the spirit gave me.

**`%legendsquest >= ^legends_defeated_nezikchened_water [22] & testbit(%legends_bits, ^legends_killed_viyeldi [29]) = ^true [1]`**

- I was tricked by the demon into killing Viyeldi but I managed to destroy the demon in the end.

**`%legendsquest = ^legends_received_dagger [20] & testbit(%legends_bits, ^legends_given_dagger [30]) = ^false [0]`**

- The Spirit said I should return the dagger to him.
- The Spirit said I should return the dagger to him once I had killed Viyeldi.
- I told Ungadulu about the spirit. Ungadulu may be able to help me.
- I have the dagger with which I killed Viyeldi.
- The spirit asked me to return this.
- I have a death dagger from the spirit, Echned Zekin, the spirit asked me to kill Viyeldi.

**`%legendsquest >= ^legends_spawned_nezikchened_final [32]`**

- I made a Yommi tree totem pole by growing a Yommi tree and watering it with sacred water.

**`%legendsquest = ^legends_collected_totem [30]`**

- I collected some sacred water in order to I made a totem pole from a Yommi tree.

**`%legendsquest = ^legends_sacred_water_collected [25]`**

- I now have some pure sacred water.

**`%legendsquest = ^legends_defeated_nezikchened_water [22]`**

- I found the source of the sacred water!

**`%legendsquest = ^legends_pushed_boulder [19] \| %legendsquest = ^legends_received_dagger [20]`**

- I need to find a way to get some sacred water.

**`%legendsquest >= ^legends_spawned_nezikchened_final [32]`**

- I used the totem pole on an evil totem pole and the demon
- Nezikchened appeared again.

**`%legendsquest = ^legends_collected_totem [30]`**

- I've got a Yommi tree totem pole, I need to place this somewhere so that Gujuo can gather his people together. Perhaps then I can make friends with the Kharazi tribe.

**`%legendsquest = ^legends_sacred_water_collected [25]`**

- I can now try to grow a Yommi tree in order to make a Yommi tree totem pole.

**`%legendsquest = ^legends_defeated_nezikchened_water [22]`**

- I need to collect some sacred water in order to grow a Yommi tree and make it into a totem pole.

**`%legendsquest >= ^legends_defeated_nezikchened_final [35]`**

- I fought Nezikchened and finally defeated him.
- Nezikchened appeared and summoned the Viyeldi fighters.
- I fought them all and eventually defeated Nezikchened.

**`%legendsquest = ^legends_spawned_nezikchened_final [32]`**

- I have to defeat the demon Nezikchened in order to replace the evil totem pole.
- I have to defeat the demon Nezikchened and the Viyeldi fighters in order to replace the evil totem pole.

**`%legendsquest >= ^legends_got_gilded_totem [45]`**

- I replaced the evil totem with the good one I made.

**`%legendsquest >= ^legends_defeated_nezikchened_final [35]`**

- I need to replace the evil totem pole with the one I made.
- I don't have a totem pole, I need to make a new one.

**`%legendsquest > ^legends_got_gilded_totem [45]`**

- After mapping the Kharazi Jungle for Radimus Erkle
- I freed the Kharazi tribe from the power a foul demon called Nezikchened.
- In return for this heroic action the Kharazi tribe presented me with a gilded totem pole.
- I've handed the totem pole and map over to Radimus.

**`%legendsquest = ^legends_got_gilded_totem [45]`**

- Gujuo gave me a fine gilded totem pole for freeing the
- Kharazi Jungle from Nezikchened's demonic power.
- The gilded totem pole will make a find addition to the Legends Guild.
- Perhaps Gujuo can call his people together now and I can make friends with the Kharazi Jungle tribe.
- four three two one sessions

**`$remaining = 1`**

- session four three two one sessions

**`$completed = 1`**

- session

**`%legendsquest > ^legends_returned_to_radimus [50]`**

- The gilded totem pole is on display in the Legends Guild for all to see.
- Radimus has given me <$training_completed> training <$session_completed> as reward.

**`%legendsquest = ^legends_returned_to_radimus [50]`**

- Radimus asked me to join him inside the Legends Guild to discuss my reward.

**`%legendsquest > ^legends_returned_to_radimus [50]`**

- Radimus Erkle, the Grand Vizier of the Legends Guild has offered me some training for completing the quest.
- I still have <$training_sessions> training <$session_left> with Radimus.

<details><summary>Stage constants</summary>

| constant | value |
|---|---|
| `^legends_not_started` | 0 |
| `^legends_started` | 1 |
| `^legends_mapped_jungle` | 2 |
| `^legends_got_bullroarer` | 3 |
| `^legends_swung_bullroarer` | 4 |
| `^legends_accepted_rescue_ungadulu` | 5 |
| `^legends_found_entrance` | 6 |
| `^legends_spoke_ungadulu` | 7 |
| `^legends_asked_gujuo_holy_water` | 8 |
| `^legends_filled_bowl` | 10 |
| `^legends_summoned_nezikchened_fire` | 11 |
| `^legends_defeated_nezikchened_fire` | 12 |
| `^legends_germinated_seeds` | 13 |
| `^legends_water_pool_dried_up` | 14 |
| `^legends_talk_gujuo_pool` | 15 |
| `^legends_enter_lower_dungeon` | 16 |
| `^legends_crystal_pieces_smelted` | 17 |
| `^legends_heart_in_recess` | 18 |
| `^legends_pushed_boulder` | 19 |
| `^legends_received_dagger` | 20 |
| `^legends_defeated_nezikchened_water` | 22 |
| `^legends_sacred_water_collected` | 25 |
| `^legends_collected_totem` | 30 |
| `^legends_spawned_nezikchened_final` | 32 |
| `^legends_defeated_nezikchened_final` | 35 |
| `^legends_replaced_totem` | 40 |
| `^legends_got_gilded_totem` | 45 |
| `^legends_returned_to_radimus` | 50 |
| `^legends_radimus_training_1` | 55 |
| `^legends_radimus_training_2` | 60 |
| `^legends_radimus_training_3` | 65 |
| `^legends_radimus_training_4` | 70 |
| `^legends_jungle_west_mapped` | 0 |
| `^legends_jungle_middle_mapped` | 1 |
| `^legends_jungle_east_mapped` | 2 |
| `^legends_entered_cavern` | 3 |
| `^legends_asked_ungadulu_where` | 4 |
| `^legends_asked_ungadulu_who` | 5 |
| `^legends_ungadulu_called_vacu` | 6 |
| `^legends_soul_rune_used` | 7 |
| `^legends_mind_rune_used` | 8 |
| `^legends_earth_rune_used` | 9 |
| `^legends_law_rune_1_used` | 10 |
| `^legends_law_rune_2_used` | 11 |
| `^legends_opal_used` | 12 |
| `^legends_jade_used` | 13 |
| `^legends_topaz_used` | 14 |
| `^legends_sapphire_used` | 15 |
| `^legends_diamond_used` | 16 |
| `^legends_ruby_used` | 17 |
| `^legends_emerald_used` | 18 |
| `^legends_golden_bowl_uses_start` | 19 |
| `^legends_golden_bowl_uses_end` | 23 |
| `^legends_tied_rope_winch` | 24 |
| `^legends_drank_bravery_potion` | 25 |
| `^legends_smelting_chunk` | 26 |
| `^legends_smelting_hunk` | 27 |
| `^legends_smelting_lump` | 28 |
| `^legends_killed_viyeldi` | 29 |
| `^legends_given_dagger` | 30 |
| `^legends_defeated_san_final` | 4 |
| `^legends_defeated_irvig_final` | 5 |
| `^legends_defeated_ranalph_final` | 6 |
| `^legends_all_gems_used` | 127 |
| `^legends_required_questpoints` | 107 |
| `^jungle_type_tree` | 0 |
| `^jungle_type_bush` | 1 |
| `^legends_opal_coord` | 0_43_145_12_29 |
| `^legends_jade_coord` | 0_43_145_19_23 |
| `^legends_topaz_coord` | 0_43_145_20_15 |
| `^legends_sapphire_coord` | 0_43_145_29_11 |
| `^legends_diamond_coord` | 0_43_145_22_7 |
| `^legends_ruby_coord` | 0_43_145_15_9 |
| `^legends_emerald_coord` | 0_43_145_5_17 |
| `^legends_guild_gate_west_coord` | 0_42_52_40_21 |
| `^legends_guild_gate_east_coord` | 0_42_52_41_21 |
| `^legends_guild_gate_dest_in_coord` | 0_42_52_40_22 |
| `^legends_guild_gate_dest_out_coord` | 0_42_52_41_20 |
| `^legends_gujuo_guide_coord` | 0_44_45_49_61 |

</details>

## NPCs

| npc | name | level | spawns |
|---|---|---|---|
| `radimus_erkle` | Radimus Erkle | hide | Legends' Guild (2724,3368) ×2 |
| `ungadulu_good` | Ungadulu | 70 | 52 tiles from Kharazi Jungle (underground) (2792,9327) ×1 |
| `ungadulu_bad` | Ungadulu | 169 | not placed in maps (script-spawned) |
| `jungleforester_m` | Jungle Forester | hide | Kharazi Jungle (2824,2940) ×2; Cairn Isle (2764,2944) ×1; 48 tiles from Cairn Isle (2798,2944) ×1 |
| `jungleforester_f` | Jungle Forester | hide | Kharazi Jungle (2817,2940) ×2; 93 tiles from Kharazi Jungle (2935,2945) ×1; Cairn Isle (2759,2944) ×1; 44 tiles from Cairn Isle (2792,2944) ×1 |
| `viyeldi` | Viyeldi | 79 | not placed in maps (script-spawned) |
| `san_tojalon` | San Tojalon | 106 | 978 tiles from Agility Training Area (2384,4706) ×2; 991 tiles from Agility Training Area (2394,4731) ×1; 983 tiles from Agility Training Area (2395,4721) ×1 |
| `irvig_senay` | Irvig Senay | 100 | 966 tiles from Agility Training Area (2401,4705) ×1; 969 tiles from Agility Training Area (2405,4712) ×1; 974 tiles from Agility Training Area (2412,4723) ×1; 979 tiles from Agility Training Area (2414,4731) ×1 |
| `echned_zekin` | Echned Zekin | 187 | not placed in maps (script-spawned) |
| `ranalph_devere` | Ranalph Devere | 92 | 957 tiles from Agility Training Area (2408,4698) ×1; 952 tiles from Agility Training Area (2417,4699) ×1; 949 tiles from Agility Training Area (2424,4701) ×1; 943 tiles from Agility Training Area (2428,4696) ×1 |
| `boulder_legends` | Boulder | hide | 974 tiles from Agility Training Area (2373,4692) ×1; 963 tiles from Agility Training Area (2386,4689) ×1; 951 tiles from Agility Training Area (2392,4678) ×1 |
| `gujuo` | Gujuo | hide | not placed in maps (script-spawned) |
| `nezikchened` | Nezikchened | 187 | not placed in maps (script-spawned) |

## Objects you interact with

| loc | name | where |
|---|---|---|
| `lgshamancaverock3` | Rocks | 47 tiles from Cairn Isle (2782,2935) ×1 |
| `lgshamancaverock1` | Mossy rock | 46 tiles from Cairn Isle (2781,2936) ×1 |
| `lgshamancaverock2` | Mossy rock | 46 tiles from Cairn Isle (2780,2935) ×1 |
| `shaman_entrance_caver` | Cave entrance | Cairn Isle (underground) (2773,9342) ×1 |
| `shaman_entrance_cavel` | Cave entrance | Cairn Isle (underground) (2772,9342) ×1 |
| `lqfirewall_straight` | Fire Wall | 47 tiles from Kharazi Jungle (underground) (2797,9325) ×4; 52 tiles from Cairn Isle (underground) (2788,9332) ×3; +7 more places |
| `lqfirewall_diagonal` | Fire Wall | 55 tiles from Cairn Isle (underground) (2787,9328) ×2; 53 tiles from Cairn Isle (underground) (2791,9333) ×2; +8 more places |
| `shaman_small_table` | Table | 50 tiles from Cairn Isle (underground) (2784,9333) ×1 |
| `shaman_crate` | Crate | 47 tiles from Kharazi Jungle (underground) (2797,9321) ×1 |
| `shaman_poor_bed` | Bed | 52 tiles from Cairn Isle (underground) (2782,9330) ×1 |
| `shaman_desk` | Desk | 50 tiles from Kharazi Jungle (underground) (2794,9327) ×1 |
| `shaman_bookcase` | Bookcase | 50 tiles from Cairn Isle (underground) (2795,9339) ×1 |
| `shaman_cave_crevice` | Crevice | 48 tiles from Kharazi Jungle (underground) (2799,9341) ×1 |
| `legends_cupboardopen` | Open Cupboard | script-spawned or not placed |
| `lglockpickgatebottoml` | Ancient Gate | Kharazi Jungle (underground) (2810,9332) ×1 |
| `lglockpickgatebottomr` | Ancient Gate | Kharazi Jungle (underground) (2809,9332) ×1 |
| `lgstrengthtrialgatel` | Ancient Gate | Kharazi Jungle (underground) (2810,9314) ×1 |
| `lgstrengthtrialgater` | Ancient Gate | Kharazi Jungle (underground) (2809,9314) ×1 |
| `crumbled_wall` | Jagged wall | 61 tiles from Kharazi Jungle (underground) (2789,9295) ×1; 60 tiles from Kharazi Jungle (underground) (2790,9296) ×1 |
| `lgancientwalldoor` | Marked wall | 70 tiles from Kharazi Jungle (underground) (2776,9303) ×1; 67 tiles from Kharazi Jungle (underground) (2779,9305) ×1 |
| `lg_gemplacerock` | Carved rock | 82 tiles from Cairn Isle (underground) (2757,9297) ×1; 70 tiles from Cairn Isle (underground) (2764,9309) ×1; +5 more places |
| `lg_dwarfremains` | Buried skeleton | 75 tiles from Kharazi Jungle (underground) (2779,9284) ×1 |
| `lgmagictrialgateclosed` | Ancient Gate | 66 tiles from Cairn Isle (underground) (2762,9313) ×1; 62 tiles from Cairn Isle (underground) (2762,9317) ×1 |
| `sacred_water` | Water Pool | Kharazi Jungle (2837,2915) ×1 |
| `sacred_water_polluted` | Polluted water | script-spawned or not placed |
| `tall_reeds` | Tall Reeds | Temple (3422,3491) ×7; Kharazi Jungle (2836,2916) ×2 |
| `fertilesoil` | Fertile Soil | Kharazi Jungle (2831,2921) ×2; 64 tiles from Cairn Isle (2778,2916) ×1; +3 more places |
| `yommitree_sapling` | Yommi tree sapling | script-spawned or not placed |
| `yommitree_adult` | Adult Yommi tree | script-spawned or not placed |
| `yommitree_felled` | Felled Yommi tree | script-spawned or not placed |
| `yommitree_trimmed` | Trimmed Yommi | script-spawned or not placed |
| `yommitree_totem` | Totem pole | script-spawned or not placed |
| `yommitree_saplingdead` | Dead Yommi sapling | script-spawned or not placed |
| `yommitree_adult_dead` | Dead Yommi | script-spawned or not placed |
| `yommitree_felled_rotten` | Rotten Yommi | script-spawned or not placed |
| `yommitree_trimmed_rotten` | Rotten Yommi tree | script-spawned or not placed |
| `yommitree_totem_rotten` | Rotten Totem pole | script-spawned or not placed |
| `lg_winchdown_norope` | Winch | 50 tiles from Cairn Isle (underground) (2759,9329) ×1 |
| `lg_winchdown_rope` | Winch | script-spawned or not placed |
| `lgclimbrope_viyeldicaves` | Climbing rope | 986 tiles from Agility Training Area (2377,4711) ×1 |
| `rocky_ledge` | Rocky Ledge | 991 tiles from Agility Training Area (2377,4717) ×1 |
| `rocky_ledge1` | Rocky Ledge | 999 tiles from Agility Training Area (2377,4728) ×1 |
| `rocky_ledge2` | Rocky Ledge | 997 tiles from Agility Training Area (2382,4729) ×1 |
| `viycaves_climbrock1` | Rocks | 993 tiles from Agility Training Area (2387,4728) ×1 |
| `viycaves_climbrock2` | Rocks | 988 tiles from Agility Training Area (2390,4724) ×1 |
| `viycaves_climbrock3` | Rocks | 983 tiles from Agility Training Area (2390,4718) ×1 |
| `furnace_legendsquest` | Furnace | 968 tiles from Agility Training Area (2426,4726) ×1 |
| `dragons_eye_rock` | Mossy rock | 969 tiles from Agility Training Area (2410,4715) ×1 |
| `heart_recess_empty` | Recess | 942 tiles from Agility Training Area (2422,4691) ×1 |
| `heart_recess_full` | Filled Recess | script-spawned or not placed |
| `legendsquest_force_barrier` | Shimmering field | 943 tiles from Agility Training Area (2420,4690) ×1; 942 tiles from Agility Training Area (2421,4690) ×1 |
| `kharazi_bamboo_tree_base_leafy` | Leafy Palm Tree | Kharazi Jungle (2817,2917) ×7; 69 tiles from Kharazi Jungle (2777,2906) ×1; +11 more places |
| `lg_ord_totem_pole` | Totem Pole | Kharazi Jungle (2852,2917) ×2; 108 tiles from Kharazi Jungle (2950,2901) ×1; +2 more places |
| `lg_totem_pole_good` | Totem Pole | script-spawned or not placed |
| `lg_totem_pole_legends` | Totem Pole | Legends' Guild (2729,3378) ×1 |
| `lgwaterpool` | Sacred water | script-spawned or not placed |
| `legendsguildgatel` | Gate | Legends' Guild (2728,3349) ×1 |
| `legendsguildgater` | Gate | Legends' Guild (2729,3349) ×1 |
| `skullcavebarrel` | Barrel | 54 tiles from Cairn Isle (underground) (2756,9325) ×1; 46 tiles from Cairn Isle (underground) (2756,9333) ×1; +8 more places |
| `legendsguilddoorl` | Legends Guild door | Legends' Guild (2728,3373) ×1 |
| `legendsguilddoorr` | Legends Guild door | Legends' Guild (2729,3373) ×1 |

## Items the quest checks for or takes

- Ardrigal (`ardrigal`): taken, up to 1 at once
- Ardrigal mixture (`ardrigal_sol`): taken, up to 1 at once
- Book of binding (`book_of_binding`): checked
- Bowl (`bowl_empty`): taken, up to 1 at once
- Bravery potion (`bravery_pot`): taken, up to 1 at once
- Bucket (`bucket_empty`): taken, up to 1 at once
- Charcoal (`charcoal`): taken, up to 1 at once
- Coins (`coins`): taken, up to 30 at once
- Black dagger (`deathdagger`): taken, up to 1 at once
- Glowing dagger (`deathdaggerdone`): taken, up to 1 at once
- Earth rune (`earthrune`): taken, up to 1 at once
- Gold bar (`gold_bar`): taken, up to 2 at once
- Gold bowl (`goldbowl_empty`): taken, up to 1 at once
- Golden bowl (`goldbowl_pure`): taken, up to 1 at once
- Golden bowl (`goldbowl_water`): taken, up to 1 at once
- Blessed gold bowl (`goldbowlbless_empty`): taken, up to 1 at once
- Golden bowl (`goldbowlbless_pure`): taken, up to 1 at once
- Golden bowl (`goldbowlbless_water`): taken, up to 1 at once
- Sketch (`goldbowlpic`): checked
- Hammer (`hammer`): checked
- Heart crystal (`heartcrystal`): taken, up to 1 at once
- Heart crystal (`heartcrystal_glow`): taken, up to 1 at once
- Chunk of crystal (`heartcrystal_sectiona`): checked
- Hunk of crystal (`heartcrystal_sectionb`): checked
- Lump of crystal (`heartcrystal_sectionc`): checked
- Holy force (`holyforce`): checked
- Jug (`jug_empty`): taken, up to 1 at once
- Law rune (`lawrune`): taken, up to 1 at once
- Lockpick (`lockpick`): taken, up to 1 at once
- Machete (`machette`): checked
- Mind rune (`mindrune`): taken, up to 1 at once
- Papyrus (`papyrus`): taken, up to 1 at once
- Hollow reed (`reed_hollow`): taken, up to 1 at once
- Rope (`rope`): taken, up to 1 at once
- Scrawled note (`scrawled_note1`): checked
- A scribbled note (`scrawled_note2`): checked
- Scrumpled note (`scrawled_note3`): checked
- Shamans tome (`shamans_tome`): checked
- Snake weed (`snake_weed`): taken, up to 1 at once
- Snakeweed mixture (`snakeweed_sol`): taken, up to 1 at once
- Soul rune (`soulrune`): taken, up to 1 at once
- Unpowered orb (`stafforb`): taken, up to 1 at once
- Radimus notes (`thkaramjamap`): taken, up to 1 at once
- Radimus notes (`thkaramjamapcomp`): taken, up to 1 at once
- Yommi totem (`thtotempole`): taken, up to 1 at once
- Gilded totem (`thtotempolegift`): taken, up to 1 at once
- Vial (`vial_empty`): taken, up to 1 at once
- Enchanted vial (`vial_enchanted`): taken, up to 1 at once
- Yommi tree seeds (`yommiseeds`): checked
- Yommi tree seeds (`yommiseeds_germ`): taken, up to 1 at once

## Rewards (quest-complete block)

- see journal; rewards are given outside the complete block

## Other xp given during the quest

- 10 thieving in `[label,search_outer_ancient_gate]`
- 35 mining in `[oploc1,_boulder_legends]`
- 30 smithing in `[label,make_golden_bowl]`
- `db_getfield($data, woodcutting_trees:productexp, 0` /10 woodcutting in `[label,chop_jungle]`

