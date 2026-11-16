# Fletching

> Generated from `skill_fletching` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `fletch_bow_table` (6 rows)

| row | log | shafts | objchoices | shortbow | longbow |
|---|---|---|---|---|---|
| `fletching_normal` | Logs | 15 | Shortbow,Longbow | Shortbow,5,50 | Longbow,10,100 |
| `fletching_oak` | Oak logs |  | Oak shortbow,Oak longbow | Oak shortbow,20,165 | Oak longbow,25,250 |
| `fletching_willow` | Willow logs |  | Willow shortbow,Willow longbow | Willow shortbow,35,333 | Willow longbow,40,415 |
| `fletching_maple` | Maple logs |  | Maple shortbow,Maple longbow | Maple shortbow,50,500 | Maple longbow,55,583 |
| `fletching_yew` | Yew logs |  | Yew shortbow,Yew longbow | Yew shortbow,65,675 | Yew longbow,70,750 |
| `fletching_magic` | Magic logs |  | Magic shortbow,Magic longbow | Magic shortbow,80,833 | Magic longbow,85,915 |

### `fletching_table` (30 rows)

| row | item | product | level | experience | skill_anim | skill_sound | metal |
|---|---|---|---|---|---|---|---|
| `fletching_opal_tips` | Opal | Opal bolttips,12 | 11 | 1.5 | human_opalcutting | Chisel |  |
| `fletching_oyster_pearl_tips` | Oyster pearl | Pearl bolttips,6 | 41 | 3.2 |  |  |  |
| `fletching_oyster_pearls_tips` | Oyster pearls | Pearl bolttips,24 | 41 | 3.2 |  |  |  |
| `fletching_opal_bolts` | Opal bolttips | Opal bolts,10 | 11 | 1.6 |  |  |  |
| `fletching_pearl_bolts` | Pearl bolttips | Pearl bolts,10 | 41 | 3.2 |  |  |  |
| `fletching_barb_bolts` | Barb bolttips | Barbed bolts,10 | 51 | 9.5 |  |  |  |
| `fletching_bronze_arrow` | Bronze arrowtips | Bronze arrow,15 | 1 | 1.3 |  |  | bronze |
| `fletching_iron_arrow` | Iron arrowtips | Iron arrow,15 | 15 | 2.5 |  |  | iron |
| `fletching_steel_arrow` | Steel arrowtips | Steel arrow,15 | 30 | 5 |  |  | steel |
| `fletching_mithril_arrow` | Mithril arrowtips | Mithril arrow,15 | 45 | 7.5 |  |  | mithril |
| `fletching_adamant_arrow` | Adamant arrowtips | Adamant arrow,15 | 60 | 10 |  |  | adamant |
| `fletching_rune_arrow` | Rune arrowtips | Rune arrow,15 | 75 | 12.5 |  |  | rune |
| `stringing_normal_shortbow` | Shortbow | Shortbow,1 | 5 | 5 |  |  |  |
| `stringing_normal_longbow` | Longbow | Longbow,1 | 10 | 10 |  |  |  |
| `stringing_oak_shortbow` | Oak shortbow | Oak shortbow,1 | 20 | 16.5 |  |  |  |
| `stringing_oak_longbow` | Oak longbow | Oak longbow,1 | 25 | 25 |  |  |  |
| `stringing_willow_shortbow` | Willow shortbow | Willow shortbow,1 | 35 | 33.2 |  |  |  |
| `stringing_willow_longbow` | Willow longbow | Willow longbow,1 | 40 | 41.5 |  |  |  |
| `stringing_maple_shortbow` | Maple shortbow | Maple shortbow,1 | 50 | 50 |  |  |  |
| `stringing_maple_longbow` | Maple longbow | Maple longbow,1 | 55 | 58.2 |  |  |  |
| `stringing_yew_shortbow` | Yew shortbow | Yew shortbow,1 | 65 | 67.5 |  |  |  |
| `stringing_yew_longbow` | Yew longbow | Yew longbow,1 | 70 | 75 |  |  |  |
| `stringing_magic_shortbow` | Magic shortbow | Magic shortbow,1 | 80 | 83.2 |  |  |  |
| `stringing_magic_longbow` | Magic longbow | Magic longbow,1 | 85 | 91.5 |  |  |  |
| `fletching_bronze_dart` | Bronze dart tip | Bronze dart,10 | 1 | 1.8 |  |  |  |
| `fletching_iron_dart` | Iron dart tip | Iron dart,10 | 22 | 3.8 |  |  |  |
| `fletching_steel_dart` | Steel dart tip | Steel dart,10 | 37 | 7.5 |  |  |  |
| `fletching_mithril_dart` | Mithril dart tip | Mithril dart,10 | 52 | 11.2 |  |  |  |
| `fletching_adamant_dart` | Adamant dart tip | Adamant dart,10 | 67 | 15 |  |  |  |
| `fletching_rune_dart` | Rune dart tip | Rune dart,10 | 81 | 18.8 |  |  |  |

## Level gates in scripts

| check | trigger | file |
|---|---|---|
| `stat(fletching) < 5` | `[label,make_ogre_shafts]` | skill_fletching/scripts/ogre_arrows.rs2 |
| `stat(fletching) < 5` | `[label,make_wolf_bone_tips]` | skill_fletching/scripts/ogre_arrows.rs2 |
| `stat(fletching) < 5` | `[label,make_ogre_headless_arrows]` | skill_fletching/scripts/ogre_arrows.rs2 |
| `stat(fletching) < 5` | `[label,make_ogre_arrows]` | skill_fletching/scripts/ogre_arrows.rs2 |

## Other fletching xp sources (stat_advance calls outside this directory)

- `quests/quest_viking`: 2 call(s)
- `quests/quest_ikov`: 2 call(s)
- `quests/quest_desertrescue`: 2 call(s)
- `quests/quest_chompybird`: 1 call(s)
- `_test/scripts`: 1 call(s)

