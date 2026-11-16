# Combat

> Generated from `skill_combat` by `bots/tools/gen-guides.py`. Do not hand-edit. Xp values are real xp (the scripts use tenths); the world runs at xpRate 1.

## Data tables

### `combat_style_table` (16 rows)

| row | damagestyle | damagetype |
|---|---|---|
| `weapon_2h_sword_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_defensive | ^slash_style; ^crush_style |
| `weapon_axe_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_defensive | ^slash_style; ^crush_style |
| `weapon_blunt_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_defensive | ^crush_style |
| `weapon_pickaxe_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_defensive | ^stab_style; ^crush_style |
| `weapon_scythe_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_defensive | ^slash_style; ^stab_style; ^crush_style |
| `weapon_slash_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_controlled; ^style_melee_defensive | ^slash_style; ^stab_style |
| `weapon_spear_table` | ^style_melee_controlled; ^style_melee_defensive | ^stab_style; ^slash_style; ^crush_style |
| `weapon_spiked_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_controlled; ^style_melee_defensive | ^crush_style; ^stab_style |
| `weapon_stab_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_defensive | ^stab_style; ^slash_style |
| `weapon_bow_table` | ^style_ranged_accurate; ^style_ranged_rapid; ^style_ranged_longrange | ^ranged_style |
| `weapon_crossbow_table` | ^style_ranged_accurate; ^style_ranged_rapid; ^style_ranged_longrange | ^ranged_style |
| `weapon_thrown_table` | ^style_ranged_accurate; ^style_ranged_rapid; ^style_ranged_longrange | ^ranged_style |
| `weapon_unarmed_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_defensive | ^crush_style |
| `weapon_staff_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_defensive | ^crush_style |
| `weapon_claws_table` | ^style_melee_accurate; ^style_melee_aggressive; ^style_melee_controlled; ^style_melee_defensive | ^slash_style; ^stab_style |
| `weapon_polearm_table` | ^style_melee_controlled; ^style_melee_aggressive; ^style_melee_defensive | ^stab_style; ^slash_style |

### `magic_spell_table` (35 rows)

| row | spell | spellcom | name | members | levelrequired | runesrequired | experience | maxhit | anim | staffanim | spotanim_origin | spotanim_proj | spotanim_target | sound_success | sound_fail | continue_by_autocast | freeze_time | stat_change | wornrequired | worn_reqmessage |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `magic_spell_wind_strike` | ^wind_strike | magic:wind_strike | Wind Strike | false | 1 | Mind rune,1,Air rune,1,null,null | 5.5 | 2 | human_caststrike | human_caststrike_staff | windstrike_casting | windstrike_travel,43,31,51,16,-5,64,10 | windstrike_impact,124 | wind_strike_all | wind_strike_fail | true |  |  |  |  |
| `magic_spell_water_strike` | ^water_strike | magic:water_strike | Water Strike | false | 5 | Mind rune,1,Water rune,1,Air rune,1 | 7.5 | 4 | human_caststrike | human_caststrike_staff | waterstrike_casting | waterstrike_travel,43,31,51,16,-5,64,10 | waterstrike_impact,124 | water_strike_all | water_strike_fail | true |  |  |  |  |
| `magic_spell_earth_strike` | ^earth_strike | magic:earth_strike | Earth Strike | false | 9 | Mind rune,1,Earth rune,2,Air rune,1 | 9.5 | 6 | human_caststrike | human_caststrike_staff | earthstrike_casting | earthstrike_travel,43,31,51,16,-5,64,10 | earthstrike_impact,124 | earth_strike_all | earth_strike_fail | true |  |  |  |  |
| `magic_spell_fire_strike` | ^fire_strike | magic:fire_strike | Fire Strike | false | 13 | Mind rune,1,Fire rune,3,Air rune,2 | 11.5 | 8 | human_caststrike | human_caststrike_staff | firestrike_casting | firestrike_travel,43,31,51,16,-5,64,10 | firestrike_impact,124 | fire_strike_all | fire_strike_fail | true |  |  |  |  |
| `magic_spell_wind_bolt` | ^wind_bolt | magic:wind_bolt | Wind Bolt | false | 17 | Chaos rune,1,Air rune,2,null,null | 13.5 | 9 | human_caststrike | human_caststrike_staff | windbolt_casting | windbolt_travel,43,31,51,16,-5,64,10 | windbolt_impact,124 | wind_bolt_all | wind_bolt_fail | true |  |  |  |  |
| `magic_spell_water_bolt` | ^water_bolt | magic:water_bolt | Water Bolt | false | 23 | Chaos rune,1,Water rune,2,Air rune,2 | 16.5 | 10 | human_caststrike | human_caststrike_staff | waterbolt_casting | waterbolt_travel,43,31,51,16,-5,64,10 | waterbolt_impact,124 | water_bolt_all | water_bolt_fail | true |  |  |  |  |
| `magic_spell_earth_bolt` | ^earth_bolt | magic:earth_bolt | Earth Bolt | false | 29 | Chaos rune,1,Earth rune,3,Air rune,2 | 19.5 | 11 | human_caststrike | human_caststrike_staff | earthbolt_casting | earthbolt_travel,43,31,51,16,-5,64,10 | earthbolt_impact,124 | earth_bolt_all | earth_bolt_fail | true |  |  |  |  |
| `magic_spell_fire_bolt` | ^fire_bolt | magic:fire_bolt | Fire Bolt | false | 35 | Chaos rune,1,Fire rune,4,Air rune,3 | 22.5 | 12 | human_caststrike | human_caststrike_staff | firebolt_casting | firebolt_travel,43,31,51,16,-5,64,10 | firebolt_impact,124 | fire_bolt_all | fire_bolt_fail | true |  |  |  |  |
| `magic_spell_wind_blast` | ^wind_blast | magic:wind_blast | Wind Blast | false | 41 | Death rune,1,Air rune,3,null,null | 25.5 | 13 | human_caststrike | human_caststrike_staff | windblast_casting | windblast_travel,43,31,51,16,-5,64,10 | windblast_impact,124 | wind_blast_all | wind_blast_fail | true |  |  |  |  |
| `magic_spell_water_blast` | ^water_blast | magic:water_blast | Water Blast | false | 47 | Death rune,1,Water rune,3,Air rune,3 | 28.5 | 14 | human_caststrike | human_caststrike_staff | waterblast_casting | waterblast_travel,43,31,51,16,-5,64,10 | waterblast_impact,124 | water_blast_all | water_blast_fail | true |  |  |  |  |
| `magic_spell_earth_blast` | ^earth_blast | magic:earth_blast | Earth Blast | false | 53 | Death rune,1,Earth rune,4,Air rune,3 | 31.5 | 15 | human_caststrike | human_caststrike_staff | earthblast_casting | earthblast_travel,43,31,51,16,-5,64,10 | earthblast_impact,124 | earth_blast_all | earth_blast_fail | true |  |  |  |  |
| `magic_spell_fire_blast` | ^fire_blast | magic:fire_blast | Fire Blast | false | 59 | Death rune,1,Fire rune,5,Air rune,4 | 34.5 | 16 | human_caststrike | human_caststrike_staff | fireblast_casting | fireblast_travel,43,31,51,16,-5,64,10 | fireblast_impact,124 | fire_blast_all | fire_blast_fail | true |  |  |  |  |
| `magic_spell_wind_wave` | ^wind_wave | magic:wind_wave | Wind Wave | true | 62 | Blood rune,1,Air rune,5,null,null | 36 | 17 | human_castwave | human_castwave_staff | windwave_casting | windwave_travel,43,31,51,16,-5,64,10 | windwave_impact,124 | wind_wave_all | wind_wave_fail | true |  |  |  |  |
| `magic_spell_water_wave` | ^water_wave | magic:water_wave | Water Wave | true | 65 | Blood rune,1,Water rune,7,Air rune,5 | 37.5 | 18 | human_castwave | human_castwave_staff | waterwave_casting | waterwave_travel,43,31,51,16,-5,64,10 | waterwave_impact,124 | water_wave_all | water_wave_fail | true |  |  |  |  |
| `magic_spell_earth_wave` | ^earth_wave | magic:earth_wave | Earth Wave | true | 70 | Blood rune,1,Earth rune,7,Air rune,5 | 40 | 19 | human_castwave | human_castwave_staff | earthwave_casting | earthwave_travel,43,31,51,16,-5,64,10 | earthwave_impact,124 | earth_wave_all | earth_wave_fail | true |  |  |  |  |
| `magic_spell_fire_wave` | ^fire_wave | magic:fire_wave | Fire Wave | true | 75 | Blood rune,1,Fire rune,7,Air rune,5 | 42.5 | 20 | human_castwave | human_castwave_staff | firewave_casting | firewave_travel,43,31,51,16,-5,64,10 | firewave_impact,124 | fire_wave_all | fire_wave_fail | true |  |  |  |  |
| `magic_spell_bind` | ^bind | magic:bind |  | false | 20 | Nature rune,2,Water rune,3,Earth rune,3 | 30 |  | human_castentangle | human_castentangle_staff | entangle_casting | entangle_travel,45,0,75,16,-24,64,10 | bind_impact,124 | bind_all |  | false | 8 |  |  |  |
| `magic_spell_snare` | ^snare | magic:snare |  | true | 50 | Nature rune,3,Water rune,4,Earth rune,4 | 60 | 2 | human_castentangle | human_castentangle_staff | entangle_casting | entangle_travel,45,0,75,16,-24,64,10 | snare_impact,124 | snare_all |  | false | 16 |  |  |  |
| `magic_spell_entangle` | ^entangle | magic:entangle |  | true | 79 | Nature rune,4,Water rune,5,Earth rune,5 | 89 | 5 | human_castentangle | human_castentangle_staff | entangle_casting | entangle_travel,45,0,75,16,-24,64,10 | entangle_impact,124 | entangle_all |  | false | 24 |  |  |  |
| `magic_spell_confuse` | ^confuse | magic:confuse |  | false | 3 | Body rune,1,Water rune,3,Earth rune,2 | 13 |  | human_castconfuse | human_castconfuse_staff | confuse_casting | confuse_travel,36,31,51,16,-5,64,10 | confuse_impact,124 | confuse_all |  | false |  | attack,-1,-5 |  |  |
| `magic_spell_weaken` | ^weaken | magic:weaken |  | false | 11 | Body rune,1,Water rune,3,Earth rune,2 | 21 |  | human_castweaken | human_castweaken_staff | weaken_casting | weaken_travel,36,31,51,16,-5,64,10 | weaken_impact,124 | weaken_all |  | false |  | strength,-1,-5 |  |  |
| `magic_spell_curse` | ^curse | magic:curse |  | false | 19 | Body rune,1,Water rune,2,Earth rune,3 | 29 |  | human_castcurse | human_castcurse_staff | curse_casting | curse_travel,43,31,51,16,-5,64,10 | curse_impact,124 | curse_all |  | false |  | defence,-1,-5 |  |  |
| `magic_spell_vulnerability` | ^vulnerability | magic:vulnerability |  | true | 66 | Soul rune,1,Water rune,5,Earth rune,5 | 76 |  | human_castcurse | human_castcurse_staff | vulnerability_casting | vulnerability_travel,36,31,51,16,-5,64,10 | vulnerability_impact,124 | vulnerability_all |  | false |  | defence,-1,-10 |  |  |
| `magic_spell_enfeeble` | ^enfeeble | magic:enfeeble |  | true | 73 | Soul rune,1,Water rune,8,Earth rune,8 | 83 |  | human_castenfeeble | human_castenfeeble_staff | enfeeble_casting | enfeeble_travel,36,31,51,16,-5,64,10 | enfeeble_impact,124 | enfeeble_all |  | false |  | strength,-1,-10 |  |  |
| `magic_spell_stun` | ^stun | magic:stun |  | true | 80 | Soul rune,1,Water rune,12,Earth rune,12 | 90 |  | human_caststun | human_caststun_staff | stun_casting | stun_travel,36,31,51,16,-5,64,10 | stun_impact,124 | stun_all |  | false |  | attack,-1,-10 |  |  |
| `magic_spell_crumble_undead` | ^crumble_undead | magic:crumble_undead |  | false | 39 | Chaos rune,1,Air rune,2,Earth rune,2 | 49 | 8 | human_castcrumbleundead | human_castcrumbleundead_staff | crumbleundead_casting | crumbleundead_travel,31,31,46,16,0,64,5 | crumbleundead_impact,124 | crumble_all |  | true |  |  |  |  |
| `magic_spell_saradomin_strike` | ^saradomin_strike | magic:saradomin_strike |  | true | 60 | Fire rune,2,Blood rune,2,Air rune,4 | 35 | 20 | human_casting |  |  |  | saradomin_lightning,128 | saradomin_strike | saradomin_strike_fail | true |  | prayer,-1,0 | Staff of saradomin | "You must be wielding the Staff of Saradomin to cast this spell." |
| `magic_spell_claws_of_guthix` | ^claws_of_guthix | magic:claws_of_guthix |  | true | 60 | Fire rune,1,Blood rune,2,Air rune,4 | 35 | 20 | human_casting |  |  |  | gunthix_claw,96 | claws_of_guthix | claws_of_guthix_fail | true |  | defence,-1,-5 | Staff of guthix | "You must be wielding the Staff of Guthix to cast this spell." |
| `magic_spell_flames_of_zamorak` | ^flames_of_zamorak | magic:flames_of_zamorak |  | true | 60 | Fire rune,4,Blood rune,2,Air rune,1 | 35 | 20 | human_casting |  |  |  | zamorak_flame,0 | flames_of_zamorak | flames_of_zamorak_fail | true |  | magic,-1,-5 | Staff of zamorak | "You must be wielding the Staff of Zamorak to cast this spell." |
| `magic_spell_iban_blast` | ^iban_blast | magic:iban_blast |  | true | 50 | Fire rune,5,Death rune,1,null,null | 30 | 25 | human_castibanblast |  | ibanblast_casting | ibanblast_travel,36,31,51,16,-5,64,10 | ibanblast_impact,124 | fire_wave_all | fire_wave_fail | true |  |  | Staff of iban | "You must wield Iban's staff to cast this spell." |
| `magic_spell_skeleton_mage` | ^skeleton_mage_attack |  |  |  | 0 |  |  |  | human_castweaken |  | weaken_casting | earthblast_travel,43,31,51,16,-5,64,10 | curse_impact,124 | undead_rot |  | false |  | attack,0,5; strength,0,5; defence,0,5 |  |  |
| `magic_spell_nezikchened` | ^nezikchened_mage_attack |  |  |  | 0 |  |  | 18 | demon_casting |  |  | nezik_flamestrike_travel,43,31,51,16,-5,64,10 | nezik_flamestrike,0 | earth_strike_all | earth_strike_fail | false |  |  |  |  |
| `magic_spell_saradomin_strike_npc` | ^saradomin_strike_npc |  |  |  | 0 |  |  | 20 | human_casting |  |  |  | saradomin_lightning,128 | saradomin_strike | saradomin_strike_fail | true |  |  |  |  |
| `magic_spell_claws_of_guthix_npc` | ^claws_of_guthix_npc |  |  |  | 0 |  |  | 20 | human_casting |  |  |  | gunthix_claw,96 | claws_of_guthix | claws_of_guthix_fail | true |  |  |  |  |
| `magic_spell_flames_of_zamorak_npc` | ^flames_of_zamorak_npc |  |  |  | 0 |  |  | 20 | human_casting |  |  |  | zamorak_flame,0 | flames_of_zamorak | flames_of_zamorak_fail | true |  |  |  |  |

## Level gates in scripts

| check | trigger | file |
|---|---|---|
| `stat(hitpoints) > 0` | `[proc,npc_default_damage]` | skill_combat/scripts/npc/npc_combat.rs2 |
| `stat(hitpoints) > 0` | `[queue,combat_damage_player]` | skill_combat/scripts/npc/npc_combat.rs2 |
| `stat(hitpoints) > 0` | `[queue,pvp_damage]` | skill_combat/scripts/pvp/pvp_combat.rs2 |
| `stat(hitpoints) < 1` | `[queue,poison_damage]` | skill_combat/scripts/poison.rs2 |

