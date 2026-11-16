# Crafting

> Generated from `skill_crafting` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `gem_cutting_table` (8 rows)

| row | uncut_gem | cut_gem | level | experience | skill_anim | success_rate | level_fail_name | product_name |
|---|---|---|---|---|---|---|---|---|
| `diamond_cutting` | Uncut diamond | Diamond | 43 | 107.5 | human_diamondcutting |  |  |  |
| `emerald_cutting` | Uncut emerald | Emerald | 27 | 67.5 | human_emeraldcutting |  |  |  |
| `ruby_cutting` | Uncut ruby | Ruby | 34 | 85 | human_rubycutting |  |  |  |
| `sapphire_cutting` | Uncut sapphire | Sapphire | 20 | 50 | human_sapphirecutting |  |  |  |
| `opal_cutting` | Uncut opal | Opal | 1 | 15 | human_opalcutting | 128,250 |  |  |
| `red_topaz_cutting` | Uncut red topaz | Red topaz | 16 | 25 | human_redtopazcutting | 100,245 | red topaz | Red Topaz |
| `jade_cutting` | Uncut jade | Jade | 13 | 20 | human_jadecutting | 90,240 |  |  |
| `dragonstone_cutting` | Uncut dragonstone | Dragonstone | 55 | 137.5 | human_dragonstonecutting |  |  |  |

### `craft_leather_table` (20 rows)

| row | members | levelrequired | name | leather | product | productexp |
|---|---|---|---|---|---|---|
| `craft_leather_gloves` | false | 1 | a pair of Leather Gloves | Leather,1 | Leather gloves | 13.8 |
| `craft_leather_boots` | false | 7 | a pair of Leather Boots | Leather,1 | Leather boots | 16.3 |
| `craft_leather_vambraces` | false | 11 | a pair of Leather Vambraces | Leather,1 | Leather vambraces | 22 |
| `craft_dragonhide_vamb` | true | 57 | a pair of green Dragonhide Vambraces | Dragon leather,1 | Dragon vambraces | 62 |
| `craft_leather_chaps` | false | 18 | some Leather Chaps | Leather,1 | Leather chaps | 27 |
| `craft_dragonhide_chaps` | true | 60 | a pair of green Dragonhide Chaps | Dragon leather,2 | Dragonhide chaps | 124 |
| `craft_leather_body` | false | 14 | a Leather Body | Leather,1 | Leather body | 25 |
| `craft_hardleather_body` | false | 28 | a Hard Leather Body | Hard leather,1 | Hardleather body | 35 |
| `craft_dragonhide_body` | true | 63 | a green Dragonhide Body | Dragon leather,3 | Dragonhide body | 186 |
| `craft_leather_cowl` | false | 9 | a Leather Cowl | Leather,1 | Leather cowl | 18.5 |
| `craft_coif` | true | 38 | a Coif | Leather,1 | Coif | 37 |
| `craft_dragonhide_vamb_blue` | true | 66 | a pair of blue Dragonhide Vambraces | Dragon leather,1 | Dragon vambraces | 70 |
| `craft_dragonhide_vamb_red` | true | 73 | a pair of red Dragonhide Vambraces | Dragon leather,1 | Dragon vambraces | 78 |
| `craft_dragonhide_vamb_black` | true | 79 | a pair of black Dragonhide Vambraces | Dragon leather,1 | Dragon vambraces | 86 |
| `craft_dragonhide_chaps_blue` | true | 68 | a pair of blue Dragonhide Chaps | Dragon leather,2 | Dragonhide chaps | 140 |
| `craft_dragonhide_chaps_red` | true | 75 | a pair of red Dragonhide Chaps | Dragon leather,2 | Dragonhide chaps | 156 |
| `craft_dragonhide_chaps_black` | true | 82 | a pair of black Dragonhide Chaps | Dragon leather,2 | Dragonhide chaps | 172 |
| `craft_dragonhide_body_blue` | true | 71 | a blue Dragonhide Body | Dragon leather,3 | Dragonhide body | 210 |
| `craft_dragonhide_body_red` | true | 77 | a red Dragonhide Body | Dragon leather,3 | Dragonhide body | 234 |
| `craft_dragonhide_body_black` | true | 84 | a black Dragonhide Body | Dragon leather,3 | Dragonhide body | 258 |

### `dhide_interface_table` (4 rows)

| row | color | leather | interface_items |
|---|---|---|---|
| `green_dhide_interface_table` | Green | Dragon leather | Dragonhide body,Dragon vambraces,Dragonhide chaps |
| `blue_dhide_interface_table` | Blue | Dragon leather | Dragonhide body,Dragon vambraces,Dragonhide chaps |
| `red_dhide_interface_table` | Red | Dragon leather | Dragonhide body,Dragon vambraces,Dragonhide chaps |
| `black_dhide_interface_table` | Black | Dragon leather | Dragonhide body,Dragon vambraces,Dragonhide chaps |

### `gem.struct` (8 rows)

| row | levelfailure | productmessage | levelrequired | ingredient | productexp | product | skill_anim |
|---|---|---|---|---|---|---|---|
| `uncut_diamond` | You need a Crafting level of 43 to cut diamonds. | You cut the Diamond. | 43 | Uncut diamond | 107.5 | Diamond | human_diamondcutting |
| `uncut_ruby` | You need a Crafting level of 34 to cut rubies. | You cut the Ruby. | 34 | Uncut ruby | 85 | Ruby | human_rubycutting |
| `uncut_emerald` | You need a Crafting level of 27 to cut emeralds. | You cut the Emerald. | 27 | Uncut emerald | 67.5 | Emerald | human_emeraldcutting |
| `uncut_sapphire` | You need a Crafting level of 20 to cut sapphires. | You cut the Sapphire. | 20 | Uncut sapphire | 50 | Sapphire | human_sapphirecutting |
| `uncut_opal` | You need a Crafting level of 1 to cut opals. | You cut the Opal. | 1 | Uncut opal | 15 | Opal | human_opalcutting |
| `uncut_jade` | You need a Crafting level of 13 to cut jades. | You cut the Jade. | 13 | Uncut jade | 20 | Jade | human_jadecutting |
| `uncut_red_topaz` | You need a Crafting level of 16 to cut red topaz. | You cut the Red Topaz. | 16 | Uncut red topaz | 25 | Red topaz | human_redtopazcutting |
| `uncut_dragonstone` | You need a Crafting level of 55 to cut dragonstones. | You cut the Dragonstone. | 55 | Uncut dragonstone | 137.5 | Dragonstone | human_dragonstonecutting |

### `dye_cape.struct` (13 rows)

| row | color | product | cape | processmessage | ingredient | secondary_ingredient |
|---|---|---|---|---|---|---|
| `red_cape` | red | Cape |  |  |  |  |
| `black_cape` | black |  |  |  |  |  |
| `blue_cape` | blue | Cape |  |  |  |  |
| `yellow_cape` | yellow | Cape |  |  |  |  |
| `green_cape` | green | Cape |  |  |  |  |
| `purple_cape` | purple | Cape |  |  |  |  |
| `orange_cape` | Orange | Cape |  |  |  |  |
| `orange_dye` | Orange | Orange dye | Cape | an orange | Red dye | Yellow dye |
| `green_dye` | green | Green dye | Cape | a green | Blue dye | Yellow dye |
| `purple_dye` | purple | Purple dye | Cape | a purple | Red dye | Blue dye |
| `red_dye` | red | Red dye | Cape |  |  |  |
| `yellow_dye` | yellow | Yellow dye | Cape |  |  |  |
| `blue_dye` | blue | Blue dye | Cape |  |  |  |

### `studded.struct` (2 rows)

| row | levelfailure | productmessage | levelrequired | productexp | product | ingredient |
|---|---|---|---|---|---|---|
| `studded_body` | You need a Crafting level of 41 to make a studded body. | You make a studded body. | 41 | 40 | Studded body | Leather body |
| `studded_chaps` | You need a Crafting level of 44 to make studded chaps. | You make some studded chaps. | 44 | 42 | Studded chaps | Leather chaps |

### `spinning.struct` (2 rows)

| row | processmessage | productmessage | product | levelrequire | productexp | ingredient |
|---|---|---|---|---|---|---|
| `flax` | You spin the flax into a Bow String. | You make the flax into a bow string. | Bow string | 10 | 15 | Flax |
| `wool` | You spin the wool into a nice ball of wool. | You spin the wool into a nice ball of wool. | Ball of wool |  | 2.5 | Wool |

### `battlestaves.struct` (4 rows)

| row | levelrequire | productexp | ingredient | product |
|---|---|---|---|---|
| `fire_orb` | 62 | 125 | Fire orb | Fire battlestaff |
| `water_orb` | 54 | 100 | Water orb | Water battlestaff |
| `air_orb` | 66 | 137.5 | Air orb | Air battlestaff |
| `earth_orb` | 58 | 112.5 | Earth orb | Earth battlestaff |

### `pottery.struct` (4 rows)

| row | processmessage | product | levelrequire | processexp | productexp | pottery_name |
|---|---|---|---|---|---|---|
| `soft_clay` | You now have some soft workable clay. |  |  |  |  |  |
| `unfired_pot` |  | Pot | 1 | 6.3 | 6.3 | pots |
| `unfired_piedish` |  | Pie dish | 7 | 15 | 10 | pie dishes |
| `unfired_bowl` |  | Bowl | 8 | 18 | 15 | bowls |

### `jewellery.struct` (23 rows)

| row | product | levelrequired | productexp | gem | strung | name | stringing_name | mould |
|---|---|---|---|---|---|---|---|---|
| `gold_ring` | Gold ring | 5 | 15 |  |  |  |  |  |
| `sapphire_ring` | Sapphire ring | 20 | 40 | Sapphire |  |  |  |  |
| `emerald_ring` | Emerald ring | 27 | 55 | Emerald |  |  |  |  |
| `ruby_ring` | Ruby ring | 34 | 70 | Ruby |  |  |  |  |
| `diamond_ring` | Diamond ring | 43 | 85 | Diamond |  |  |  |  |
| `dragonstone_ring` | Dragonstone ring | 55 | 100 | Dragonstone |  |  |  |  |
| `gold_necklace` | Gold necklace | 6 | 20 |  |  |  |  |  |
| `sapphire_necklace` | Sapphire necklace | 20 | 55 | Sapphire |  |  |  |  |
| `emerald_necklace` | Emerald necklace | 29 | 60 | Emerald |  |  |  |  |
| `ruby_necklace` | Ruby necklace | 40 | 75 | Ruby |  |  |  |  |
| `diamond_necklace` | Diamond necklace | 56 | 90 | Diamond |  |  |  |  |
| `dragonstone_necklace` | Dragon necklace | 72 | 105 | Dragonstone |  |  |  |  |
| `unstrung_gold_amulet` | Gold amulet | 8 | 30 |  | Gold amulet |  |  |  |
| `unstrung_sapphire_amulet` | Sapphire amulet | 24 | 65 | Sapphire | Sapphire amulet |  |  |  |
| `unstrung_emerald_amulet` | Emerald amulet | 31 | 70 | Emerald | Emerald amulet |  |  |  |
| `unstrung_ruby_amulet` | Ruby amulet | 50 | 85 | Ruby | Ruby amulet |  |  |  |
| `unstrung_diamond_amulet` | Diamond amulet | 70 | 100 | Diamond | Diamond amulet |  |  |  |
| `unstrung_dragonstone_amulet` | Dragonstoneamulet | 80 | 150 | Dragonstone | Dragonstoneamulet |  |  |  |
| `unstrung_symbol` | Unstrung symbol | 16 | 50 |  | Unblessed symbol | Holy Symbol of Saradomin | holy symbol | Holy mould |
| `unstrung_emblem` | Unstrung emblem | 17 | 50 |  | Unpowered symbol | Unholy Symbol of Zamorak | unholy symbol | Unholy mould |
| `perfect_ring` | 'perfect' ring | 34 | 70 | Ruby |  |  |  |  |
| `perfect_necklace` | 'perfect' necklace | 40 | 75 | Ruby |  |  |  |  |
| `silver_sickle` | Silver sickle | 18 | 50 |  |  | Silver sickle |  | Sickle mould |

### `glass.struct` (3 rows)

| row | productexp | product | productmessage | levelrequire |
|---|---|---|---|---|
| `beer_glass` | 17.5 | Beer glass | a beer glass |  |
| `vial_empty` | 35 | Vial | a vial | 33 |
| `stafforb` | 52.5 | Unpowered orb | an orb | 46 |

## Level gates in scripts

| check | trigger | file |
|---|---|---|
| `stat(crafting) < 1` | `[label,smelt_glass]` | skill_crafting/scripts/glass/glass.rs2 |
| `stat(crafting) < 15` | `[label,craft_snelm]` | skill_crafting/scripts/snelm/snelm.rs2 |
| `stat(crafting) < 40` | `[oploc1,crafting_guild_door]` | skill_crafting/scripts/crafting_guild/crafting_guild.rs2 |

## Fixed xp awards in this skill's scripts

| xp | skill | trigger |
|---|---|---|
| 2.5 | crafting | `[label,craft_capes]` (skill_crafting/scripts/dye_cape/dye_cape.rs2) |
| 2.5 | crafting | `[oplocu,_spinning_wheel]` (skill_crafting/scripts/spinning/spinning.rs2) |
| 32.5 | crafting | `[label,craft_snelm]` (skill_crafting/scripts/snelm/snelm.rs2) |
| 4 | crafting | `[label,string_amulet]` (skill_crafting/scripts/jewellery/stringing.rs2) |
| 20 | crafting | `[label,smelt_glass]` (skill_crafting/scripts/glass/glass.rs2) |

## Where (map spawns of this skill's objects)

| loc | name | count | top places |
|---|---|---|---|
| `flax` | Flax | 133 | Flax (2737,3440) ×48; Agility Training Area (2448,3408) ×27; Tree Gnome Stronghold (2406,3438) ×12; Sorcerers' Tower (2700,3396) ×3; +32 more places |
| `potterywheel` | Potter's Wheel | 11 | Crafting Guild (2935,3289) ×4; East Ardougne (2586,3327) ×4; Barbarian Village (3087,3409) ×2; Exam Centre (3358,3332) ×1 |
| `spinningwheel` | Spinning wheel | 9 | Agility Training Area (floor 1) (2475,3398) ×3; Crafting Guild (floor 1) (2934,3288) ×2; Barbarian Village (3081,3430) ×1; White Knights' Castle (2981,3314) ×1; +2 more places |
| `potteryoven` | Pottery Oven | 4 | Barbarian Village (3084,3407) ×1; Crafting Guild (2929,3292) ×1; Exam Centre (3359,3332) ×1; East Ardougne (2591,3325) ×1 |
| `sandpit` | Sand pit | 4 | Yanille (2542,3103) ×1; Lumbridge Swamp (underground) (3207,9562) ×1; 50 tiles from Entrana (2816,3341) ×1; 757 tiles from Agility Training Area (2926,4703) ×1 |
| `viking_spinningwheel` | Spinning wheel | 1 | 59 tiles from Rellekka (2617,3659) ×1 |
| `viking_potteryoven` | Pottery Oven | 1 | 59 tiles from Rellekka (2616,3662) ×1 |
| `viking_potterywheel` | Potter's Wheel | 1 | 56 tiles from Rellekka (2620,3659) ×1 |
| `crafting_guild_door` | Guild Door | 1 | Crafting Guild (2933,3289) ×1 |
| `viking_sandpit` | Sand pit | 1 | Rellekka (2667,3707) ×1 |

## NPCs (map spawns)

| npc | name | count | top places |
|---|---|---|---|
| `master_crafter` |  Master crafter | 3 | Crafting Guild (2931,3280) ×3 |

## Other crafting xp sources (stat_advance calls outside this directory)

- `quests/quest_zombiequeen`: 6 call(s)
- `quests/quest_mortton`: 3 call(s)
- `_test/scripts`: 3 call(s)
- `quests/quest_viking`: 2 call(s)
- `quests/quest_mcannon`: 2 call(s)
- `minigames/game_mortton`: 1 call(s)
- `minigames/game_trawler`: 1 call(s)
- `quests/quest_elemental_workshop`: 1 call(s)
- `quests/quest_murder`: 1 call(s)
- `quests/quest_gobdip`: 1 call(s)
- `quests/quest_sheep`: 1 call(s)
- `quests/quest_druidspirit`: 1 call(s)
- `quests/quest_itgronigen`: 1 call(s)
- `skill_fletching/scripts`: 1 call(s)

