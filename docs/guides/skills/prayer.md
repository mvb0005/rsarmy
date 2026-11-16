# Prayer

> Generated from `skill_prayer` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `prayers` (15 rows)

| row | prayer | prayer_deactivate | name | level | sound |
|---|---|---|---|---|---|
| `prayer_thick_skin` | ^prayer_thickskin | ^prayer_rockskin; ^prayer_steelskin | Thick Skin | 1 | thick_skin |
| `prayer_strength_burst` | ^prayer_strengthburst | ^prayer_superhumanstrength; ^prayer_ultimatestrength | Burst of Strength | 4 | strength_burst |
| `prayer_clarity` | ^prayer_clarity | ^prayer_improvedreflexes; ^prayer_incrediblereflexes | Clarity of Thought | 7 | clarity |
| `prayer_rock_skin` | ^prayer_rockskin | ^prayer_thickskin; ^prayer_steelskin | Rock Skin | 10 | rock_skin |
| `prayer_superhuman_strength` | ^prayer_superhumanstrength | ^prayer_strengthburst; ^prayer_ultimatestrength | Superhuman Strength | 13 | superhuman_strength |
| `prayer_improved_reflexes` | ^prayer_improvedreflexes | ^prayer_clarity; ^prayer_incrediblereflexes | Improved Reflexes | 16 | improved_reflexes |
| `prayer_rapid_restore` | ^prayer_rapidrestore |  | Rapid Restore | 19 | rapid_restore |
| `prayer_rapid_heal` | ^prayer_rapidheal |  | Rapid Heal | 22 | rapid_heal |
| `prayer_protect_item` | ^prayer_protectitems |  | Protect Item | 25 | protect_items |
| `prayer_steel_skin` | ^prayer_steelskin | ^prayer_thickskin; ^prayer_rockskin | Steel Skin | 28 | steel_skin |
| `prayer_ultimate_strength` | ^prayer_ultimatestrength | ^prayer_strengthburst; ^prayer_superhumanstrength | Ultimate Strength | 31 | ultimate_strength |
| `prayer_incredible_reflexes` | ^prayer_incrediblereflexes | ^prayer_clarity; ^prayer_improvedreflexes | Incredible Reflexes | 34 | incredible_reflexes |
| `prayer_protect_from_magic` | ^prayer_protectfrommagic | ^prayer_protectfrommissiles; ^prayer_protectfrommelee | Protect from Magic | 37 | protect_from_magic |
| `prayer_protect_from_missiles` | ^prayer_protectfrommissiles | ^prayer_protectfrommagic; ^prayer_protectfrommelee | Protect from Missiles | 40 | protect_from_missiles |
| `prayer_protect_from_melee` | ^prayer_protectfrommelee | ^prayer_protectfrommagic; ^prayer_protectfrommissiles | Protect from Melee | 43 | protect_from_melee |

## Level gates in scripts

| check | trigger | file |
|---|---|---|
| `stat(prayer) < 1` | `[proc,prayer_checks]` | skill_prayer/scripts/prayer.rs2 |

## Where (map spawns of this skill's objects)

| loc | name | count | top places |
|---|---|---|---|
| `altar` | Altar | 15 | 47 tiles from Fight Arena (2604,3208) ×2; 54 tiles from Duel Arena (3376,3285) ×1; Tutorial Island (3121,3106) ×1; Temple (3416,3488) ×1; +10 more places |
| `chaosaltar` | Chaos altar | 6 | 45 tiles from Underground Pass (underground) (2414,9680) ×1; 63 tiles from Champions' Guild (3259,3381) ×1; Chaos Temple (2932,3513) ×1; 73 tiles from The Forgotten Cemetery (2947,3820) ×1; +2 more places |
| `thrantaxaltar` | Chaos altar | 1 | Chaos Temple (3239,3608) ×1 |
| `guthix_altar` | Altar of Guthix | 1 | Druids' Circle (2925,3483) ×1 |

## Other prayer xp sources (stat_advance calls outside this directory)

- `minigames/game_mortton`: 1 call(s)
- `quests/quest_priest`: 1 call(s)
- `quests/quest_druidspirit`: 1 call(s)
- `quests/quest_priestperil`: 1 call(s)
- `quests/quest_grail`: 1 call(s)
- `_test/scripts`: 1 call(s)

