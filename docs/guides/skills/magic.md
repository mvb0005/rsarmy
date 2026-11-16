# Magic

> Generated from `skill_magic` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `magic_spell_table` (22 rows)

| row | spell | members | levelrequired | runesrequired | experience | convertobj | additional_reqmessage | amulet_reqmessage | tele_coord | loc_type |
|---|---|---|---|---|---|---|---|---|---|---|
| `magic_spell_enchant_level1` | ^enchant_lvl1 | false | 7 | Water rune,1,Cosmic rune,1,null,null | 17.5 | Sapphire ring,Ring of recoil,human_cast_enchantring,enchant_ring,enchant_sapphire_ring; Sapphire amulet,Amulet of magic,… | "This spell can only be cast on Sapphire Amulets, Necklaces and Rings." | Sapphire amulet,You need to string the Sapphire Amulet before enchanting it. |  |  |
| `magic_spell_enchant_level2` | ^enchant_lvl2 | false | 27 | Air rune,3,Cosmic rune,1,null,null | 37 | Emerald ring,Ring of dueling(8),human_cast_enchantring,enchant_ring,enchant_emerald_ring; Emerald amulet,Amulet of defen… | This spell can only be cast on Emerald Amulets and Rings. | Emerald amulet,You need to string the Emerald Amulet before enchanting it. |  |  |
| `magic_spell_enchant_level3` | ^enchant_lvl3 | false | 49 | Fire rune,5,Cosmic rune,1,null,null | 59 | Ruby ring,Ring of forging,human_cast_enchantring,enchant_ring,enchant_ruby_ring; Ruby amulet,Amulet of strength,human_en… | This spell can only be cast on Ruby Amulets and Rings. | Ruby amulet,You need to string the Ruby Amulet before enchanting it. |  |  |
| `magic_spell_enchant_level4` | ^enchant_lvl4 | false | 57 | Earth rune,10,Cosmic rune,1,null,null | 67 | Diamond ring,Ring of life,human_cast_enchantring,enchant_ring,enchant_diamond_ring; Diamond amulet,Amulet of power,human… | This spell can only be cast on Diamond Amulets and Rings. | Diamond amulet,You need to string the Diamond Amulet before enchanting it. |  |  |
| `magic_spell_enchant_level5` | ^enchant_lvl5 | true | 68 | Earth rune,15,Water rune,15,Cosmic rune,1 | 78 | Dragonstone ring,Ring of wealth,human_cast_enchantring,enchant_ring,enchant_dragon_ring; Dragonstoneamulet,Amulet of glo… | This spell can only be cast on Dragonstone Amulets and Rings. | Dragonstoneamulet,You need to string the Dragonstone Amulet before enchanting it. |  |  |
| `magic_spell_teleport_varrock` | ^varrock_teleport | false | 25 | Fire rune,1,Air rune,3,Law rune,1 | 35 |  |  |  | 0_50_53_13_32 |  |
| `magic_spell_teleport_lumbridge` | ^lumbridge_teleport | false | 31 | Earth rune,1,Air rune,3,Law rune,1 | 41 |  |  |  | 0_50_50_21_18 |  |
| `magic_spell_teleport_falador` | ^falador_teleport | false | 37 | Water rune,1,Air rune,3,Law rune,1 | 48 |  |  |  | 0_46_52_21_50 |  |
| `magic_spell_teleport_camelot` | ^camelot_teleport | true | 45 | Air rune,5,Law rune,1,null,null | 55.5 |  |  |  | 0_43_54_5_22 |  |
| `magic_spell_teleport_ardougne` | ^ardougne_teleport | true | 51 | Water rune,2,Law rune,2,null,null | 61 |  |  |  | 0_41_51_37_37 |  |
| `magic_spell_teleport_watchtower` | ^watchtower_teleport | true | 58 | Earth rune,2,Law rune,2,null,null | 68 |  |  |  | 2_45_73_53_41 |  |
| `magic_spell_teleport_trollheim` | ^trollheim_teleport | true | 61 | Fire rune,2,Law rune,2,null,null | 68 |  |  |  | 0_45_57_10_31 |  |
| `magic_spell_charge_air_orb` | ^air_orb | true | 66 | Air rune,30,Cosmic rune,3,null,null | 76 | Unpowered orb,Air orb,human_castchargeorb,chargewindorb_casting,charge_air_orb |  |  |  | Obelisk of Air |
| `magic_spell_charge_water_orb` | ^water_orb | true | 56 | Water rune,30,Cosmic rune,3,null,null | 66 | Unpowered orb,Water orb,human_castchargeorb,chargewaterorb_casting,charge_water_orb |  |  |  | Obelisk of Water |
| `magic_spell_charge_earth_orb` | ^earth_orb | true | 60 | Earth rune,30,Cosmic rune,3,null,null | 70 | Unpowered orb,Earth orb,human_castchargeorb,chargeearthorb_casting,charge_earth_orb |  |  |  | Obelisk of Earth |
| `magic_spell_charge_fire_orb` | ^fire_orb | true | 63 | Fire rune,30,Cosmic rune,3,null,null | 73 | Unpowered orb,Fire orb,human_castchargeorb,chargefireorb_casting,charge_fire_orb |  |  |  | Obelisk of Fire |
| `magic_spell_low_alch` | ^lowlvl_alchemy | false | 21 | Nature rune,1,Fire rune,3,null,null | 31 |  |  |  |  |  |
| `magic_spell_high_alch` | ^highlvl_alchemy | false | 55 | Nature rune,1,Fire rune,5,null,null | 65 |  |  |  |  |  |
| `magic_spell_superheat` | ^superheat_item | false | 43 | Nature rune,1,Fire rune,4,null,null | 53 |  |  |  |  |  |
| `magic_spell_bones_to_bananas` | ^bones_to_bananas | false | 15 | Earth rune,2,Water rune,2,Nature rune,1 | 25 | null,Banana,human_castbonestobananas,bonestobananas_casting,bones_to_bananas_all |  |  |  |  |
| `magic_spell_telegrab` | ^telekinetic_grab | false | 33 | Air rune,1,Law rune,1,null,null | 43 |  |  |  |  |  |
| `magic_spell_charge` | ^charge | true | 80 | Fire rune,3,Blood rune,3,Air rune,3 | 180 |  |  |  |  |  |

### `magic_staff_table` (4 rows)

| row | staff | rune |
|---|---|---|
| `magic_staff_air` | Staff of air; Air battlestaff; Mystic air staff | Air rune |
| `magic_staff_water` | Staff of water; Water battlestaff; Mystic water staff | Water rune |
| `magic_staff_earth` | Staff of earth; Earth battlestaff; Mystic earth staff; Lava battlestaff; Mystic lava staff | Earth rune |
| `magic_staff_fire` | Staff of fire; Fire battlestaff; Mystic fire staff; Lava battlestaff; Mystic lava staff | Fire rune |

## Other magic xp sources (stat_advance calls outside this directory)

- `skill_combat/scripts`: 6 call(s)
- `_test/scripts`: 5 call(s)
- `quests/quest_hetty`: 1 call(s)
- `quests/quest_tbwt`: 1 call(s)
- `quests/quest_itwatchtower`: 1 call(s)
- `quests/quest_grandtree`: 1 call(s)
- `quests/quest_imp`: 1 call(s)
- `quests/quest_horror`: 1 call(s)

