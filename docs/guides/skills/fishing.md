# Fishing

> Generated from `skill_fishing` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `fishing_equipment.struct` (7 rows)

| row | fish_equipment_failmessage | baitrequired | baitmessage |
|---|---|---|---|
| `fish_equipment_lobster_pot` | You need a lobster pot to catch lobsters. |  |  |
| `fish_equipment_net` | You need a net to catch these fish. |  |  |
| `fish_equipment_big_net` | You need a Big Net to catch these fish. |  |  |
| `fish_equipment_fishing_rod` | You need a Fishing Rod to bait these fish. | Fishing bait | fishing bait |
| `fish_equipment_fly_fishing_rod` | You need a fly fishing rod to lure these fish. | Feather | feathers |
| `fish_equipment_harpoon` | You need a harpoon to catch these fish. |  |  |
| `fish_equipment_karambwan_vessel` | You need a Karambwan vessel to fish here. |  |  |

### `fishing.struct` (15 rows)

| row | productexp | productmessage | success_low | success_high |
|---|---|---|---|---|
| `fishing_struct_shrimps` | 10 | You catch some shrimps. | 48 | 256 |
| `fishing_struct_anchovies` | 40 | You catch some anchovies. | 24 | 128 |
| `fishing_struct_sardine` | 20 | You catch a sardine. | 32 | 192 |
| `fishing_struct_herring` | 30 | You catch a herring. | 24 | 128 |
| `fishing_struct_trout` | 50 | You catch a trout. | 32 | 192 |
| `fishing_struct_salmon` | 70 | You catch a salmon. | 16 | 96 |
| `fishing_struct_pike` | 60 | You catch a pike. | 16 | 96 |
| `fishing_struct_tuna` | 80 | You catch a tuna. | 8 | 64 |
| `fishing_struct_lobster` | 90 | You catch a lobster. | 6 | 95 |
| `fishing_struct_swordfish` | 100 | You catch a swordfish. | 4 | 48 |
| `fishing_struct_shark` | 110 | You catch a shark! | 3 | 40 |
| `fishing_struct_lava_eel` | 60 | You catch a lava eel. | 16 | 96 |
| `fishing_struct_mort_slimey_eel` | 65 | You catch a slimey swamp eel. | 10 | 80 |
| `fishing_struct_mantaray` | 69 |  |  |  |
| `fishing_struct_seaturtle` | 57 |  |  |  |

## Level gates in scripts

| check | trigger | file |
|---|---|---|
| `stat(fishing) < 5` | `[label,attempt_fish_karambwanji]` | skill_fishing/scripts/fishing_spots/tbwt.rs2 |
| `stat(fishing) < 5` | `[label,fish_karambwanji]` | skill_fishing/scripts/fishing_spots/tbwt.rs2 |
| `stat(fishing) < 5` | `[label,attempt_fish_sardine]` | skill_fishing/scripts/fishing_spots/saltfish.rs2 |
| `stat(fishing) < 5` | `[label,fish_sardine]` | skill_fishing/scripts/fishing_spots/saltfish.rs2 |
| `stat(fishing) >= 10` | `[label,attempt_fish_sardine]` | skill_fishing/scripts/fishing_spots/saltfish.rs2 |
| `stat(fishing) >= 10` | `[label,fish_sardine]` | skill_fishing/scripts/fishing_spots/saltfish.rs2 |
| `stat(fishing) >= 15` | `[label,attempt_fish_shrimp]` | skill_fishing/scripts/fishing_spots/saltfish.rs2 |
| `stat(fishing) >= 15` | `[label,fish_shrimp]` | skill_fishing/scripts/fishing_spots/saltfish.rs2 |
| `stat(fishing) < 16` | `[label,attempt_fish_mackerel]` | skill_fishing/scripts/fishing_spots/memberfish.rs2 |
| `stat(fishing) < 16` | `[label,fish_mackerel]` | skill_fishing/scripts/fishing_spots/memberfish.rs2 |
| `stat(fishing) < 20` | `[label,attempt_fish_trout_salmon]` | skill_fishing/scripts/fishing_spots/freshfish.rs2 |
| `stat(fishing) < 20` | `[label,fish_trout_salmon]` | skill_fishing/scripts/fishing_spots/freshfish.rs2 |
| `stat(fishing) < 20` | `[oploc1,loc_2027]` | skill_fishing/scripts/fishing_spots/waterfall.rs2 |
| `stat(fishing) < 20` | `[oploc3,loc_2027]` | skill_fishing/scripts/fishing_spots/waterfall.rs2 |
| `stat(fishing) < 25` | `[label,attempt_fish_pike]` | skill_fishing/scripts/fishing_spots/freshfish.rs2 |
| `stat(fishing) < 25` | `[label,fish_pike]` | skill_fishing/scripts/fishing_spots/freshfish.rs2 |
| `stat(fishing) < 25` | `[oploc2,loc_2027]` | skill_fishing/scripts/fishing_spots/waterfall.rs2 |
| `stat(fishing) < 25` | `[oploc4,loc_2027]` | skill_fishing/scripts/fishing_spots/waterfall.rs2 |
| `stat(fishing) < 28` | `[label,attempt_fish_slimey_eel]` | skill_fishing/scripts/fishing_spots/slimeyfish.rs2 |
| `stat(fishing) < 28` | `[label,fish_slimey_eel]` | skill_fishing/scripts/fishing_spots/slimeyfish.rs2 |
| `stat(fishing) >= 30` | `[label,fish_trout_salmon]` | skill_fishing/scripts/fishing_spots/freshfish.rs2 |
| `stat(fishing) >= 30` | `[oploc3,loc_2027]` | skill_fishing/scripts/fishing_spots/waterfall.rs2 |
| `stat(fishing) < 35` | `[label,attempt_fish_swordfish]` | skill_fishing/scripts/fishing_spots/rarefish.rs2 |
| `stat(fishing) < 35` | `[label,fish_swordfish]` | skill_fishing/scripts/fishing_spots/rarefish.rs2 |
| `stat(fishing) < 40` | `[label,attempt_fish_lobster]` | skill_fishing/scripts/fishing_spots/rarefish.rs2 |
| `stat(fishing) < 40` | `[label,fish_lobster]` | skill_fishing/scripts/fishing_spots/rarefish.rs2 |
| `stat(fishing) >= 50` | `[label,attempt_fish_swordfish]` | skill_fishing/scripts/fishing_spots/rarefish.rs2 |
| `stat(fishing) >= 50` | `[label,fish_swordfish]` | skill_fishing/scripts/fishing_spots/rarefish.rs2 |
| `stat(fishing) < 53` | `[proc,oil_rod_fishing_check_requirements]` | skill_fishing/scripts/fishing_spots/lavafish.rs2 |
| `stat(fishing) < 65` | `[label,attempt_fish_karambwan]` | skill_fishing/scripts/fishing_spots/tbwt.rs2 |
| `stat(fishing) < 68` | `[oploc1,loc_2025]` | skill_fishing/scripts/fishing_guild.rs2 |
| `stat(fishing) < 68` | `[opnpc1,master_fisher]` | skill_fishing/scripts/fishing_guild.rs2 |
| `stat(fishing) < 76` | `[label,attempt_fish_shark]` | skill_fishing/scripts/fishing_spots/memberfish.rs2 |
| `stat(fishing) < 76` | `[label,fish_shark]` | skill_fishing/scripts/fishing_spots/memberfish.rs2 |

## Fixed xp awards in this skill's scripts

| xp | skill | trigger |
|---|---|---|
| 5 | fishing | `[label,attempt_fish_karambwanji]` (skill_fishing/scripts/fishing_spots/tbwt.rs2) |
| 10 | fishing | `[label,attempt_fish_karambwanji]` (skill_fishing/scripts/fishing_spots/tbwt.rs2) |
| 5 | fishing | `[label,fish_karambwanji]` (skill_fishing/scripts/fishing_spots/tbwt.rs2) |
| 10 | fishing | `[label,fish_karambwanji]` (skill_fishing/scripts/fishing_spots/tbwt.rs2) |
| 105 | fishing | `[label,attempt_fish_karambwan]` (skill_fishing/scripts/fishing_spots/tbwt.rs2) |
| 1 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |
| 0.1 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |
| 1 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |
| 20 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |
| 20 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |
| 10 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |
| 10 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |
| 45 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |
| 100 | fishing | `[proc,fish_roll_big_net]` (skill_fishing/scripts/fishing_spots/memberfish.rs2) |

## NPCs (map spawns)

| npc | name | count | top places |
|---|---|---|---|
| `0_40_53_rarefish` | Fishing spot | 11 | Fishing Guild (2599,3419) ×11 |
| `0_37_53_freshfish` | Fishing spot | 7 | 53 tiles from Tree Gnome Stronghold (2389,3423) ×2; 64 tiles from Tree Gnome Stronghold (2382,3414) ×1; 61 tiles from Tree Gnome Stronghold (2383,3418) ×1; 65 tiles from Tree Gnome Stronghold (2385,3410) ×1; +2 more places |
| `0_39_53_freshfish` | Fishing spot | 6 | 42 tiles from Combat Training Camp (2527,3412) ×2; Agility Training Area (2508,3421) ×1; 43 tiles from Combat Training Camp (2530,3412) ×1; Combat Training Camp (2534,3403) ×1; +1 more places |
| `0_40_53_memberfish` | Fishing spot | 6 | Fishing Guild (2601,3422) ×6 |
| `0_53_53_slimey_eel` | Fishing spot | 6 | Mort Myre Swamp (3424,3409) ×4; River Salve (3431,3415) ×2 |
| `0_53_51_slimey_eel` | Fishing spot | 6 | 51 tiles from Mort'ton (3440,3271) ×2; 54 tiles from Mort'ton (3437,3272) ×1; 52 tiles from Mort'ton (3439,3276) ×1; 48 tiles from Mort'ton (3443,3272) ×1; +1 more places |
| `0_38_49_freshfish` | Fishing spot | 5 | Observatory (2461,3150) ×5 |
| `0_35_50_freshfish` | Fishing spot | 5 | Tirannwn (2264,3258) ×3; 42 tiles from Tirannwn (2275,3240) ×1; 44 tiles from Tirannwn (2282,3248) ×1 |
| `0_54_53_slimey_eel` | Fishing spot | 5 | Morytania (3479,3434) ×5 |
| `0_42_55_freshfish` | Fishing spot | 4 | Sinclair Mansion (2714,3532) ×4 |
| `0_43_51_saltfish` | Fishing spot | 4 | Fishing Platform (2789,3273) ×4 |
| `0_44_52_freshfish` | Fishing spot | 4 | Entrana (2840,3356) ×4 |
| `0_44_52_saltfish` | Fishing spot | 4 | Dark Wizards' Tower (2875,3342) ×4 |
| `0_34_50_freshfish` | Fishing spot | 4 | Elf Camp (2210,3237) ×3; Tirannwn (2225,3243) ×1 |
| `0_41_57_rarefish` | Fishing spot | 4 | Rellekka (2639,3695) ×4 |
| `0_41_57_memberfish` | Fishing spot | 4 | Rellekka (2645,3708) ×3; 40 tiles from Rellekka (2645,3711) ×1 |
| `0_41_73_freshfish` | Fishing spot | 3 | 831 tiles from Agility Training Area (2668,4710) ×1; 827 tiles from Agility Training Area (2673,4708) ×1; 819 tiles from Agility Training Area (2679,4702) ×1 |
| `0_44_46_freshfish` | Fishing spot | 3 | Shilo Village (2855,2973) ×3 |
| `0_44_53_memberfish` | Fishing spot | 3 | Catherby (2846,3429) ×3 |
| `0_45_49_saltfish` | Fishing spot | 3 | 54 tiles from Rimmington (2924,3181) ×2; 56 tiles from Rimmington (2923,3179) ×1 |
| `0_45_49_rarefish` | Fishing spot | 3 | 55 tiles from Rimmington (2923,3180) ×1; 53 tiles from Rimmington (2925,3181) ×1; 54 tiles from Rimmington (2926,3179) ×1 |
| `0_45_152_lavafish` | Fishing spot | 3 | Dark Wizards' Tower (underground) (2889,9766) ×3 |
| `0_43_47_karambwanji` | Fishing spot | 3 | 47 tiles from Tai Bwo Wannai (2791,3019) ×1; 48 tiles from Cairn Isle (2801,3010) ×1; 46 tiles from Tai Bwo Wannai (2807,3021) ×1 |
| `0_33_51_memberfish` | Fishing spot | 3 | Elf Camp (2165,3266) ×2; 43 tiles from Elf Camp (2165,3286) ×1 |
| `0_41_57_saltfish` | Fishing spot | 3 | 40 tiles from Rellekka (2633,3690) ×2; Rellekka (2633,3687) ×1 |
| `0_40_52_freshfish` | Fishing spot | 2 | 42 tiles from Combat Training Camp (2561,3374) ×1; 47 tiles from Combat Training Camp (2566,3370) ×1 |
| `0_44_53_saltfish` | Fishing spot | 2 | Catherby (2836,3431) ×2 |
| `0_44_53_rarefish` | Fishing spot | 2 | Catherby (2844,3429) ×2 |
| `0_46_49_saltfish` | Fishing spot | 2 | 52 tiles from Rimmington (2986,3176) ×1; 73 tiles from Rimmington (2996,3158) ×1 |
| `0_48_50_saltfish` | Fishing spot | 2 | Market (3085,3230) ×2 |
| `0_48_53_freshfish` | Fishing spot | 2 | Cooks' Guild (3104,3424) ×2 |
| `0_50_50_freshfish` | Fishing spot | 2 | Lumbridge (3238,3252) ×2 |
| `0_51_49_saltfish` | Fishing spot | 2 | Al Kharid (3267,3148) ×2 |
| `0_45_48_karambwan` | Fishing spot | 2 | 71 tiles from Karamja (2899,3119) ×1; 806 tiles from Agility Training Area (2515,4591) ×1 |
| `general_karambwan` | Fishing spot | 2 | 79 tiles from Karamja (2912,3119) ×1; 799 tiles from Agility Training Area (2528,4591) ×1 |
| `0_41_53_compofishspot` | Fishing spot | 1 | Hemenster (2630,3435) ×1 |
| `0_41_53_sinisterfishspot` | Fishing spot | 1 | Hemenster (2637,3444) ×1 |
| `0_41_53_bigdavefishspot` | Fishing spot | 1 | Hemenster (2632,3425) ×1 |
| `0_41_53_joshuafishspot` | Fishing spot | 1 | Fishing Guild (2627,3415) ×1 |
| `0_47_57_saltfish` | Fishing spot | 1 | Bandit Camp (3050,3704) ×1 |
| `lubufu_karambwan` | Fishing spot | 1 | Brimhaven (2768,3165) ×1 |
| `master_fisher` | Master fisher | 1 | Fishing Guild (2611,3393) ×1 |
| `fishguildshop` | Roachey | 1 | Fishing Guild (2596,3400) ×1 |

## Other fishing xp sources (stat_advance calls outside this directory)

- `minigames/game_trawler`: 14 call(s)
- `_test/scripts`: 3 call(s)
- `quests/quest_viking`: 1 call(s)
- `quests/quest_tbwt`: 1 call(s)
- `quests/quest_itexam`: 1 call(s)
- `quests/quest_hero`: 1 call(s)
- `quests/quest_fishingcompo`: 1 call(s)
- `areas/area_karamja`: 1 call(s)
- `areas/area_ardougne_east`: 1 call(s)

