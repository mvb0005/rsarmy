# Mining

> Generated from `skill_mining` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `mining_table` (17 rows)

| row | rock | ore_name | rock_output | rock_level | rock_exp | rock_successchance | rock_respawnrate |
|---|---|---|---|---|---|---|---|
| `rune_essence_table` | Rune Essence | rune stones | Rune essence | 1 | 5 | 256,256 |  |
| `clay_rock_table` | Rocks | Clay | Clay | 1 | 5 | 128,400 | 6 |
| `copper_rock_table` | Rocks | copper | Copper ore | 1 | 17.5 | 128,400 | 10 |
| `tin_rock_table` | Rocks | tin | Tin ore | 1 | 17.5 | 128,400 | 10 |
| `iron_rock_table` | Rocks | iron | Iron ore | 15 | 35 | 96,350 | 20 |
| `coal_rock_table` | Rocks | Coal | Coal | 30 | 50 | 16,100 | 100 |
| `gold_rock_table` | Rocks | gold | Gold ore | 40 | 65 | 7,75 | 200 |
| `silver_rock_table` | Rocks | silver | Silver ore | 20 | 40 | 25,200 | 200 |
| `mithril_rock_table` | Rocks | mithril | Mithril ore | 55 | 80 | 5,50 | 400 |
| `adamantite_rock_table` | Rocks | adamantite | Adamantite ore | 70 | 95 | 2,25 | 800 |
| `runite_rock_table` | Rocks | runite | Runite ore | 85 | 125 | 1,18 | 2400 |
| `blurite_rock` | Rocks | blurite | Blurite ore | 10 | 17.5 | 95,350 | 80 |
| `gem_rock` | Rocks | gems |  | 40 | 65 | 28,70 | 200 |
| `desertrescue_rock` | Rocks. | Rock | Rock | 1 | 1 | 128,400 | 30 |
| `limestone_rock3` | Pile of Rock | Limestone | Limestone | 10 | 26.5 | 95,310 | 10 |
| `limestone_rock2` | Pile of Rock | Limestone | Limestone | 10 | 26.5 | 95,310 | 20 |
| `limestone_rock1` | Pile of Rock | Limestone | Limestone | 10 | 26.5 | 95,310 | 40 |

### `drop_table` (1 rows)

| row | total | drop |
|---|---|---|
| `gem_rock_table` | 128 | Uncut opal,1,60; Uncut jade,1,30; Uncut red topaz,1,15; Uncut sapphire,1,9; Uncut emerald,1,5; Uncut ruby,1,5; Uncut dia… |

## Level gates in scripts

| check | trigger | file |
|---|---|---|
| `stat(mining) >= 60` | `[label,dwarf_at_entrance]` | skill_mining/scripts/dwarf_mining_guild.rs2 |

## Where (map spawns of this skill's objects)

| loc | name | count | top places |
|---|---|---|---|
| `coalrock1` | Rocks | 136 | Coal Trucks (2574,3480) ×15; Grand Tree (underground) (2482,9916) ×9; Rellekka (2680,3706) ×5; Barbarian Village (3087,3431) ×4; +74 more places |
| `coalrock2` | Rocks | 92 | Crandor (2832,3294) ×8; Dark Knight Fortress (3015,3596) ×5; 48 tiles from Dark Knight Fortress (3010,3589) ×4; Cooks' Guild (underground) (3134,9872) ×3; +53 more places |
| `rocks2` | Rocks | 63 | Chaos Temple (3232,3611) ×7; Desert Mining Camp (underground) (3270,9414) ×6; Dig Site (3380,3386) ×4; River Lum (3179,3372) ×3; +37 more places |
| `ironrock1` | Rocks | 60 | Swamp (underground) (2435,9904) ×7; Rimmington (2968,3239) ×4; Cooks' Guild (underground) (3139,9875) ×3; Fight Arena (2625,3150) ×2; +35 more places |
| `rocks1` | Rocks | 56 | Desert Mining Camp (underground) (3267,9429) ×7; Demonic Ruins (3285,3879) ×4; East Ardougne (underground) (2582,9733) ×3; Dark Wizards' Tower (underground) (2917,9759) ×3; +36 more places |
| `ironrock2` | Rocks | 55 | Fight Arena (2625,3151) ×4; 45 tiles from Wilderness (3099,3766) ×3; Rimmington (2971,3237) ×2; Desert Mining Camp (3284,3015) ×2; +40 more places |
| `rocks3` | Rocks | 46 | Chaos Temple (3232,3607) ×16; Desert Mining Camp (underground) (3273,9421) ×5; East Ardougne (underground) (2582,9731) ×3; Dig Site (3383,3386) ×3; +17 more places |
| `tinrock2` | Rocks | 33 | River Lum (3172,3366) ×7; Desert Mining Camp (underground) (3291,9413) ×4; Dark Wizards' Tower (2905,3358) ×4; Fight Arena (2630,3148) ×3; +11 more places |
| `mithrilrock1` | Rocks | 33 | 59 tiles from Wilderness (3085,3765) ×5; Pirates' Hideout (3057,3944) ×2; 53 tiles from Desert Mining Camp (underground) (3318,9468) ×2; 50 tiles from Lumbridge Swamp (3243,3166) ×2; +19 more places |
| `mithrilrock2` | Rocks | 33 | Crandor (2819,3246) ×7; 60 tiles from Wilderness (3084,3764) ×3; Pirates' Hideout (3053,3942) ×2; 48 tiles from Desert Mining Camp (underground) (3317,9463) ×2; +18 more places |
| `copperrock1` | Rocks | 29 | Rimmington (2976,3247) ×4; Park (underground) (3024,9798) ×4; Desert Mining Camp (3299,3015) ×2; 76 tiles from Exam Centre (3286,3361) ×2; +14 more places |
| `tinrock1` | Rocks | 29 | Barbarian Village (3086,3416) ×5; Barbarian Village (underground) (3052,9813) ×5; 79 tiles from Kingdom Of Misthalin (3283,3365) ×3; Rimmington (2984,3237) ×2; +11 more places |
| `goldrock1` | Rocks | 26 | Crafting Guild (2938,3278) ×5; Grand Tree (underground) (2487,9910) ×4; Crandor (2861,3287) ×3; 64 tiles from Necromancer (2731,3225) ×2; +11 more places |
| `copperrock2` | Rocks | 24 | Park (underground) (3021,9801) ×4; Dwarven Mine (underground) (3030,9825) ×3; Desert Mining Camp (3301,3016) ×2; 47 tiles from Desert Mining Camp (underground) (3288,9469) ×2; +11 more places |
| `silverrock1` | Rocks | 23 | Exam Centre (underground) (3366,9749) ×5; Dig Site (underground) (3366,9813) ×5; Crafting Guild (2940,3286) ×3; Grand Tree (underground) (2447,9914) ×3; +7 more places |
| `adamantiterock2` | Rocks | 20 | Crandor (2836,3244) ×3; Grand Tree (underground) (2493,9908) ×3; Park (underground) (3035,9764) ×3; Karamja (2846,3035) ×2; +8 more places |
| `clayrock1` | Rocks | 19 | Grand Tree (underground) (2449,9907) ×5; Crafting Guild (2937,3284) ×3; Barbarian Village (underground) (3030,9809) ×3; Fight Arena (2629,3143) ×2; +5 more places |
| `goldrock2` | Rocks | 18 | Fishing Platform (underground) (2737,9683) ×4; 42 tiles from Brimhaven (2743,3152) ×2; 65 tiles from Necromancer (2732,3227) ×2; Crafting Guild (2938,3280) ×2; +8 more places |
| `adamantiterock1` | Rocks | 17 | Cooks' Guild (underground) (3138,9873) ×2; 49 tiles from Desert Mining Camp (underground) (3312,9467) ×2; Pirates' Hideout (3055,3944) ×1; 50 tiles from Desert Mining Camp (underground) (3313,9467) ×1; +11 more places |
| `loc_4027` | Pile of Rock | 15 | Arandar (2322,3268) ×7; 49 tiles from Temple (3372,3497) ×3; 52 tiles from Temple (3369,3499) ×1; 50 tiles from Temple (3371,3499) ×1; +3 more places |
| `clayrock2` | Rocks | 14 | Grand Tree (underground) (2447,9902) ×4; Crafting Guild (2938,3285) ×3; Rellekka (2680,3707) ×2; Rimmington (2987,3240) ×1; +4 more places |
| `silverrock2` | Rocks | 9 | River Lum (3176,3365) ×3; Crafting Guild (2940,3290) ×3; Edgeville (underground) (3137,9880) ×1; 41 tiles from Edgeville (underground) (3138,9879) ×1; +1 more places |
| `gemrock` | Rocks | 7 | Shilo Village (2820,2998) ×7 |
| `loc_4029` | Pile of Rock | 7 | Arandar (2322,3265) ×7 |
| `blankrunestone` | Rune Essence | 4 | 904 tiles from Agility Training Area (2891,4847) ×1; 869 tiles from Agility Training Area (2893,4812) ×1; 901 tiles from Agility Training Area (2925,4848) ×1; 867 tiles from Agility Training Area (2927,4814) ×1 |
| `bluriterock` | Rocks | 4 | 55 tiles from Port Sarim (underground) (3049,9566) ×1; 54 tiles from Wizards' Tower (underground) (3059,9564) ×1; 44 tiles from Port Sarim (underground) (3067,9581) ×1; 43 tiles from Port Sarim (underground) (3067,9582) ×1 |
| `loc_4028` | Pile of Rock | 4 | Arandar (2317,3266) ×4 |
| `runiterock1` | Rocks | 3 | Lava Maze (underground) (3046,10265) ×1; 42 tiles from Lava Maze (3059,3885) ×1; Druids' Circle (underground) (2941,9884) ×1 |
| `runiterock2` | Rocks | 2 | 40 tiles from Lava Maze (3060,3884) ×1; Druids' Circle (underground) (2937,9882) ×1 |

## Other mining xp sources (stat_advance calls outside this directory)

- `quests/quest_itexam`: 7 call(s)
- `quests/quest_elena`: 1 call(s)
- `quests/quest_doric`: 1 call(s)
- `quests/quest_legends`: 1 call(s)
- `quests/quest_hero`: 1 call(s)
- `_test/scripts`: 1 call(s)

