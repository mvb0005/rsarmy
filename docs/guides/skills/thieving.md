# Thieving

> Generated from `skill_thieving` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `pickpocket` (12 rows)

| row | npc | level | experience | stun_ticks | stun_damage | success_chance | loot | pocket |
|---|---|---|---|---|---|---|---|---|
| `pickpocket_man` | Man | 1 | 8 | 8 | 1 | 180,240 | Coins,3,3,128 | man's pocket |
| `pickpocket_woman` | Woman | 1 | 8 | 8 | 1 | 180,240 | Coins,3,3,128 | woman's pocket |
| `pickpocket_farmer` | Farmer | 10 | 14.5 | 8 | 1 | 150,240 | Coins,9,9,123 | farmer's pocket |
| `pickpocket_warrior` | Warrior woman; Al-Kharid warrior | 25 | 26 | 8 | 2 | 100,240 | Coins,18,18,128 | warrior's pocket |
| `pickpocket_rogue` | Rogue | 32 | 36.5 | 8 | 2 | 74,240 | Coins,25,40,108; Air rune,8,8,8; Jug of wine,1,1,6; Lockpick,1,1,5; Iron dagger(p),1,1,1 | rogue's pocket |
| `pickpocket_guard` | Guard | 40 | 46.8 | 8 | 2 | 50,240 | Coins,30,30,128 | guard's pocket |
| `pickpocket_knight_of_ardougne` | Knight of Ardougne | 55 | 84.3 | 8 | 3 | 50,240 | Coins,50,50,128 | knight's pocket |
| `pickpocket_watchman` | Watchman | 65 | 137.5 | 8 | 3 | 15,160 | Coins,60,60,128; Bread,1,1,128 | watchman's pocket |
| `pickpocket_paladin` | Paladin | 70 | 151.8 | 8 | 3 | 50,150 | Coins,80,80,128; Chaos rune,2,2,128 | paladin's pocket |
| `pickpocket_gnome` | Gnome; Gnome child; Gnome woman | 75 | 198.3 | 8 | 1 | 8,120 | King worm,1,1,55; Coins,300,300,30; Swamp toad,1,1,28; Gold ore,1,1,8; Earth rune,1,1,5; Fire orb,1,1,2 | gnome's pocket |
| `pickpocket_hero` | Hero | 80 | 273.3 | 10 | 4 | 6,100 | Coins,200,300,105; Death rune,2,2,8; Jug of wine,1,1,6; Blood rune,1,1,5; Fire orb,1,1,2; Diamond,1,1,1; Gold ore,1,1,1 | hero's pocket |
| `pickpocket_viking` | Agnar; Freidir; Borrokar; Lanzig; Pontak; Freygerd; Lensa; Jennella; Sassilik; Inga | 45 | 65 | 8 | 2 | 40,240 | Coins,40,40,128 | Fremennik's pocket |

### `trapped_chest` (6 rows)

| row | loc | level | experience | respawn_ticks | loot | tele_coord |
|---|---|---|---|---|---|---|
| `trapped_chest_chest_10_coins` | Chest | 13 | 7.8 | 15 | Coins,10,10,128 |  |
| `trapped_chest_chest_nature_rune` | Chest | 28 | 25 | 30 | Nature rune,1,1,128; Coins,3,3,128 |  |
| `trapped_chest_chest_50_coins` | Chest | 43 | 125 | 150 | Coins,50,50,128 |  |
| `trapped_chest_chest_steel_arrowtips` | Chest | 47 | 150 | 250 | Steel arrowtips,5,5,128; Coins,20,20,128 |  |
| `trapped_chest_chest_blood_runes` | Chest | 59 | 250 | 400 | Blood rune,2,2,128; Coins,500,500,128 | 0_40_52_24_9 |
| `trapped_chest_chest_ardougne_castle` | Chest | 72 | 500 | 800 | Coins,1000,1000,128; Raw shark,1,1,128; Adamantite ore,1,1,128; Uncut sapphire,1,1,128 | 0_42_51_8_17 |

### `stealing` (9 rows)

| row | loc | owner | guard | level | experience | respawn_ticks | loot | loot_total | stall |
|---|---|---|---|---|---|---|---|---|---|
| `stealing_bakery_stall` | Baker's stall | Baker | Guard | 5 | 16 | 8 | Cake,1,1,13,a cake; Bread,1,1,5,some bread; Chocolate slice,1,1,2,a chocolate slice | 20 | baker's stall |
| `stealing_tea_stall` | Tea stall | Tea seller |  | 5 | 16 | 16 | Cup of tea,1,1,128,a cup of tea | 128 | tea stall; a cup of tea |
| `stealing_silk_stall` | Silk stall | Silk merchant | Guard; Knight of Ardougne | 20 | 24 | 16 | Silk,1,1,128,a piece of silk | 128 | silk stall; some silk |
| `stealing_fur_stall` | Fur stall | Fur trader | Guard; Knight of Ardougne | 35 | 36 | 32 | Grey wolf fur,1,1,128,a piece of fur | 128 | fur stall; some fur |
| `stealing_silver_stall` | Silver stall | Silver merchant | Guard; Knight of Ardougne; Paladin | 50 | 54 | 100 | Silver ore,1,1,128,some silver | 128 | silver stall; some silver |
| `stealing_spice_stall` | Spice stall | Spice seller | Guard; Knight of Ardougne; Paladin | 65 | 81 | 166 | Spice,1,1,128,some spice | 128 | spice stall; some spice |
| `stealing_gem_stall` | Gem stall | Gem merchant | Guard; Knight of Ardougne; Paladin | 75 | 16 | 600 | Uncut sapphire,1,1,105,an uncut sapphire; Uncut emerald,1,1,17,an uncut emerald; Uncut ruby,1,1,5,an uncut ruby; Uncut d… | 128 | gem stall; a gem |
| `stealing_viking_fur_stall` | Fur stall | Fur trader | Market Guard | 35 | 36 | 32 | Grey wolf fur,1,1,128,a piece of fur | 128 | fur stall; some fur |
| `stealing_viking_fish_stall` | Fish stall | Fish monger | Market Guard | 42 | 42 | 32 | Raw lobster,1,1,1,a lobster; Raw tuna,1,1,5,a tuna; Raw salmon,1,1,14,a salmon | 20 | fish stall; some fish |

### `locked_door` (10 rows)

| row | loc | replacement | level | experience | door_successchance | mirror | gate | trap_successchance | tool | lock_inversed |
|---|---|---|---|---|---|---|---|---|---|---|
| `locked_door_loc_2550` | Door | loc_1532 | 1 | 3.8 | 32,250 |  |  |  |  |  |
| `locked_door_loc_2551` | Door | loc_1532 | 16 | 15 | 32,250 |  |  |  |  |  |
| `locked_door_east_ardy_sewer_gate_north` | Gate | loc_1562 | 31 | 25 | 16,100 | true | true |  |  |  |
| `locked_door_east_ardy_sewer_gate_south` | Gate | loc_1563 | 31 | 25 | 16,100 |  | true |  |  |  |
| `locked_door_loc_2554` | Door | loc_1532 | 46 | 37.5 | 8,75 |  |  | 220,280 |  |  |
| `locked_door_loc_2555` | Door | loc_1538 | 61 | 50 | 4,40 |  |  | 200,270 |  |  |
| `locked_door_loc_2556` | Door | loc_1538 | 13 | 15 | 4,40 |  |  | 32,250 |  |  |
| `locked_door_loc_2557` | Door | loc_1541 | 23 | 25 | 24,175 |  |  |  | Lockpick,Lockpick |  |
| `locked_door_loc_2558` | Door | loc_1532 | 39 | 35 | 12,87 |  |  |  | Lockpick,Lockpick | true |
| `locked_door_loc_2559` | Door | loc_1535 | 82 | 50 | 40,82 |  |  |  | Lockpick,Lockpick | true |

## Other thieving xp sources (stat_advance calls outside this directory)

- `quests/quest_upass`: 2 call(s)
- `_test/scripts`: 2 call(s)
- `quests/quest_viking`: 1 call(s)
- `quests/quest_totem`: 1 call(s)
- `quests/quest_hazeelcult`: 1 call(s)
- `quests/quest_arena`: 1 call(s)
- `quests/quest_desertrescue`: 1 call(s)
- `quests/quest_biohazard`: 1 call(s)
- `quests/quest_itexam`: 1 call(s)
- `quests/quest_legends`: 1 call(s)
- `areas/area_yanille`: 1 call(s)

